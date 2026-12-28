pub(crate) mod arabic_shaping;
mod atlas;
mod font_descriptor;
mod font_face;
mod font_like;
mod font_renderer;
mod font_set;
mod glyph;
#[cfg(test)]
mod gpos_anchor;
mod text_render_settings;

pub use atlas::{FontAtlas, FontAtlasGlyph, FontAtlases};
pub use font_descriptor::FontDescriptor;
pub use font_face::{FontFace, FontFileData};
pub use font_like::{EvalParameters, FontLike, GlyphEvaluation, GlyphIdentity, GlyphResolution};
pub use font_renderer::FontRenderer;
pub use font_renderer::FontRendererGlyphSource;
pub use font_set::FontSet;
pub use glyph::Glyph;
pub use text_render_settings::TextRenderSettings;

use crate::font::glyph::GlyphRef;
use crate::string::WStr;
use gc_arena::{Collect, Gc, Mutation};
use ruffle_macros::Avm2Enum;
use ruffle_render::backend::RenderBackend;
use std::hash::{Hash, Hasher};
use swf::Twips;

pub use swf::TextGridFit;

#[derive(Clone, Eq, Collect, Debug)]
#[collect(require_static)]
pub struct FontQuery {
    pub font_type: FontType,
    pub name: String,
    pub lowercase_name: String,
    pub is_bold: bool,
    pub is_italic: bool,
}

impl FontQuery {
    pub fn new(font_type: FontType, name: String, is_bold: bool, is_italic: bool) -> Self {
        Self {
            font_type,
            lowercase_name: name.to_lowercase(),
            name,
            is_bold,
            is_italic,
        }
    }

    pub fn from_descriptor(font_type: FontType, descriptor: &FontDescriptor) -> Self {
        Self {
            font_type,
            name: descriptor.name().to_owned(),
            lowercase_name: descriptor.lowercase_name().to_owned(),
            is_bold: descriptor.bold(),
            is_italic: descriptor.italic(),
        }
    }
}

impl PartialEq for FontQuery {
    fn eq(&self, other: &Self) -> bool {
        self.font_type == other.font_type
            && self.lowercase_name == other.lowercase_name
            && self.is_bold == other.is_bold
            && self.is_italic == other.is_italic
    }
}

impl Hash for FontQuery {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.font_type.hash(state);
        self.lowercase_name.hash(state);
        self.is_bold.hash(state);
        self.is_italic.hash(state);
    }
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Collect)]
#[collect(require_static)]
pub enum DefaultFont {
    /// `_sans`, a Sans-Serif font (similar to Helvetica or Arial)
    Sans,

    /// `_serif`, a Serif font (similar to Times Roman)
    Serif,

    /// `_typewriter`, a Monospace font (similar to Courier)
    Typewriter,

    /// `_ゴシック`, a Japanese Gothic font
    JapaneseGothic,

    /// `_等幅`, a Japanese Gothic Mono font
    JapaneseGothicMono,

    /// `_明朝`, a Japanese Mincho font
    JapaneseMincho,
}

impl DefaultFont {
    pub fn from_name(name: &str) -> Option<Self> {
        Some(match name {
            "_serif" => DefaultFont::Serif,
            "_sans" => DefaultFont::Sans,
            "_typewriter" => DefaultFont::Typewriter,
            "_ゴシック" => DefaultFont::JapaneseGothic,
            "_等幅" => DefaultFont::JapaneseGothicMono,
            "_明朝" => DefaultFont::JapaneseMincho,
            _ => return None,
        })
    }
}

#[derive(Debug)]
pub(crate) enum GlyphSource {
    Memory {
        /// The list of glyphs defined in the font.
        /// Used directly by `DefineText` tags.
        glyphs: Vec<Glyph>,

        /// A map from a Unicode code point to glyph in the `glyphs` array.
        /// Used by `DefineEditText` tags.
        code_point_to_glyph: fnv::FnvHashMap<u16, usize>,

        /// Kerning information.
        /// Maps from a pair of unicode code points to horizontal offset value.
        kerning_pairs: fnv::FnvHashMap<(u16, u16), Twips>,

        metrics: FontMetrics,
    },
    FontFace {
        face: FontFace,
        metrics: FontMetrics,
    },
    ExternalRenderer(FontRendererGlyphSource),
    Empty,
}

impl GlyphSource {
    pub fn get_by_index(&self, index: usize) -> Option<GlyphRef<'_>> {
        match self {
            GlyphSource::Memory { glyphs, .. } => glyphs.get(index).map(GlyphRef::Direct),
            GlyphSource::FontFace { .. } => None, // Unsupported.
            GlyphSource::ExternalRenderer(_) => None, // Unsupported.
            GlyphSource::Empty => None,
        }
    }

    pub fn get_by_code_point(&self, code_point: char) -> Option<GlyphRef<'_>> {
        match self {
            GlyphSource::Memory {
                glyphs,
                code_point_to_glyph,
                ..
            } => {
                // TODO: Properly handle UTF-16/out-of-bounds code points.
                let code_point = code_point as u16;
                if let Some(index) = code_point_to_glyph.get(&code_point) {
                    glyphs.get(*index).map(GlyphRef::Direct)
                } else {
                    None
                }
            }
            GlyphSource::FontFace { face, .. } => face.get_glyph(code_point).map(GlyphRef::Direct),
            GlyphSource::ExternalRenderer(glyph_source) => {
                glyph_source.get_by_code_point(code_point)
            }
            GlyphSource::Empty => None,
        }
    }

    pub fn get_by_code_point_with_id(
        &self,
        code_point: char,
    ) -> Option<(GlyphRef<'_>, Option<ttf_parser::GlyphId>)> {
        match self {
            GlyphSource::FontFace { face, .. } => face
                .get_glyph_with_id(code_point)
                .map(|(glyph_id, glyph)| (GlyphRef::Direct(glyph), Some(glyph_id))),
            _ => self
                .get_by_code_point(code_point)
                .map(|glyph| (glyph, None)),
        }
    }

    pub fn has_kerning_info(&self) -> bool {
        match self {
            GlyphSource::Memory { kerning_pairs, .. } => !kerning_pairs.is_empty(),
            GlyphSource::FontFace { face, .. } => face.has_kerning_info(),
            GlyphSource::ExternalRenderer(glyph_source) => {
                glyph_source.font_renderer().has_kerning_info()
            }
            GlyphSource::Empty => false,
        }
    }

    pub fn get_kerning_offset(&self, left: char, right: char) -> Twips {
        match self {
            GlyphSource::Memory { kerning_pairs, .. } => {
                // TODO: Properly handle UTF-16/out-of-bounds code points.
                let left_code_point = left as u16;
                let right_code_point = right as u16;
                kerning_pairs
                    .get(&(left_code_point, right_code_point))
                    .cloned()
                    .unwrap_or_default()
            }
            GlyphSource::FontFace { face, .. } => face.get_kerning_offset(left, right),
            GlyphSource::ExternalRenderer(glyph_source) => {
                glyph_source.get_kerning_offset(left, right)
            }
            GlyphSource::Empty => Twips::ZERO,
        }
    }

    pub fn metrics(&self) -> FontMetrics {
        match self {
            GlyphSource::Memory { metrics, .. } => *metrics,
            GlyphSource::FontFace { metrics, .. } => *metrics,
            GlyphSource::ExternalRenderer(glyph_source) => {
                glyph_source.font_renderer().get_font_metrics()
            }
            GlyphSource::Empty => FontMetrics::ZERO,
        }
    }

    pub fn scale(&self) -> f32 {
        match self {
            GlyphSource::ExternalRenderer(glyph_source) => glyph_source.font_renderer().scale(),
            GlyphSource::Memory { metrics, .. } | GlyphSource::FontFace { metrics, .. } => {
                metrics.scale
            }
            GlyphSource::Empty => 1.0,
        }
    }

    pub fn sweep_caches(&self) {
        if let GlyphSource::ExternalRenderer(glyph_source) = self {
            glyph_source.sweep_caches(false);
        }
    }
}

#[derive(Debug, Clone, Copy, Eq, PartialEq, Collect, Hash, Avm2Enum)]
#[collect(require_static)]
pub enum FontType {
    #[avm2_variant("embedded")]
    Embedded,
    #[avm2_variant("embeddedCFF")]
    EmbeddedCFF,
    #[avm2_variant("device")]
    Device,
}

impl FontType {
    pub fn is_device(self) -> bool {
        self == Self::Device
    }

    pub fn is_embedded(self) -> bool {
        self != Self::Device
    }
}

#[derive(Debug, Clone, Copy)]
pub struct FontMetrics {
    /// The scaling applied to the font height to render at the proper size.
    /// This depends on the DefineFont tag version.
    pub scale: f32,

    /// The distance from the top of each glyph to the baseline of the font, in
    /// EM-square coordinates.
    pub ascent: i32,

    /// The distance from the baseline of the font to the bottom of each glyph,
    /// in EM-square coordinates.
    pub descent: i32,

    /// The distance between the bottom of any one glyph and the top of
    /// another, in EM-square coordinates.
    #[allow(dead_code)] // Web build falsely claims it's unused
    pub leading: i16,
}

impl FontMetrics {
    /// Zero metrics, used when e.g. there's no font.
    pub const ZERO: FontMetrics = Self {
        scale: 1.0,
        ascent: 0,
        descent: 0,
        leading: 0,
    };

    /// Get the baseline (ascent) from the top of the glyph at a given height.
    #[must_use]
    pub fn ascent(&self, height: Twips) -> Twips {
        let scale = height.get() as f32 / self.scale;
        Twips::new((self.ascent as f32 * scale) as i32)
    }

    /// Get the descent from the baseline to the bottom of the glyph at a given height.
    #[must_use]
    pub fn descent(&self, height: Twips) -> Twips {
        let scale = height.get() as f32 / self.scale;
        Twips::new((self.descent as f32 * scale) as i32)
    }

    /// Return the leading for this font at a given height.
    #[allow(dead_code)] // TODO Do we need this method at all?
    #[must_use]
    pub fn leading(&self, height: Twips) -> Twips {
        let scale = height.get() as f32 / self.scale;
        Twips::new((self.leading as f32 * scale) as i32)
    }
}

#[derive(Debug, Clone, Collect, Copy)]
#[collect(no_drop)]
pub struct Font<'gc>(Gc<'gc, FontData>);

#[derive(Debug, Collect)]
#[collect(require_static)]
struct FontData {
    glyphs: GlyphSource,

    /// The identity of the font.
    #[collect(require_static)]
    descriptor: FontDescriptor,

    font_type: FontType,

    /// Whether this font has a layout defined.
    ///
    /// Fonts without a layout are used only to describe a font,
    /// not to provide glyphs.
    has_layout: bool,

    /// Whether this font was defined by `DefineFont`, which has no style
    /// flags. Its bold and italic flags come from `DefineFontInfo` instead.
    is_define_font_1: bool,
}

impl<'gc> Font<'gc> {
    pub fn from_font_file(
        gc_context: &Mutation<'gc>,
        descriptor: FontDescriptor,
        data: FontFileData,
        font_index: u32,
        font_type: FontType,
    ) -> Result<Font<'gc>, ttf_parser::FaceParsingError> {
        let face = FontFace::new(data, font_index)?;
        let metrics = face.metrics();

        Ok(Font(Gc::new(
            gc_context,
            FontData {
                glyphs: GlyphSource::FontFace { metrics, face },
                descriptor,
                font_type,
                has_layout: true,
                is_define_font_1: false,
            },
        )))
    }

    pub fn from_font1_tag(
        gc_context: &Mutation<'gc>,
        renderer: &mut dyn RenderBackend,
        tag: swf::Font1,
    ) -> Font<'gc> {
        let glyphs: Vec<_> = tag
            .glyphs
            .into_iter()
            .map(|shape_records| {
                let glyph = Glyph::from_swf(
                    '\0',
                    swf::Glyph {
                        shape_records,
                        code: 0,
                        advance: 0,
                        bounds: None,
                    },
                );
                glyph.glyph_render_data(renderer);
                glyph
            })
            .collect();

        Font(Gc::new(
            gc_context,
            FontData {
                glyphs: if glyphs.is_empty() {
                    GlyphSource::Empty
                } else {
                    GlyphSource::Memory {
                        glyphs,
                        code_point_to_glyph: fnv::FnvHashMap::default(),
                        kerning_pairs: fnv::FnvHashMap::default(),
                        metrics: FontMetrics {
                            scale: 1024.0, // Use same scale as DefineFont2
                            ..FontMetrics::ZERO
                        },
                    }
                },
                descriptor: FontDescriptor::from_parts("", false, false),
                font_type: FontType::Embedded,
                has_layout: false,
                is_define_font_1: true,
            },
        ))
    }

    /// Applies a `DefineFontInfo` code table to this font.
    ///
    /// `DefineFont` (v1) stores no character code per glyph; the codes arrive
    /// in the `DefineFontInfo` tag that follows it, one per glyph in glyph
    /// order. `FontData` sits in a `Gc` with no interior mutability, so the
    /// glyphs are cloned into a new font: a large font roughly doubles its
    /// glyph memory until the old copy is collected.
    ///
    /// Returns `self` unchanged for a font with no glyph list to map, and
    /// ignores table entries past the last glyph.
    pub fn with_code_table(self, gc_context: &Mutation<'gc>, code_table: &[u16]) -> Font<'gc> {
        let GlyphSource::Memory {
            glyphs,
            kerning_pairs,
            metrics,
            ..
        } = &self.0.glyphs
        else {
            return self;
        };

        let code_point_to_glyph = code_table
            .iter()
            .enumerate()
            .filter(|(index, _)| *index < glyphs.len())
            .map(|(index, code_point)| (*code_point, index))
            .collect();

        Font(Gc::new(
            gc_context,
            FontData {
                glyphs: GlyphSource::Memory {
                    glyphs: glyphs.clone(),
                    code_point_to_glyph,
                    kerning_pairs: kerning_pairs.clone(),
                    metrics: *metrics,
                },
                descriptor: self.0.descriptor.clone(),
                font_type: self.0.font_type,
                has_layout: self.0.has_layout,
                is_define_font_1: self.0.is_define_font_1,
            },
        ))
    }

    pub fn from_font2_tag(
        gc_context: &Mutation<'gc>,
        renderer: &mut dyn RenderBackend,
        tag: swf::Font2,
        encoding: &'static swf::Encoding,
        font_type: FontType,
    ) -> Font<'gc> {
        let mut code_point_to_glyph = fnv::FnvHashMap::default();

        let descriptor = FontDescriptor::from_font2_tag(&tag, encoding);
        let (ascent, descent, leading) = if let Some(layout) = &tag.layout {
            (layout.ascent as i32, layout.descent as i32, layout.leading)
        } else {
            (0, 0, 0)
        };

        let glyphs: Vec<Glyph> = tag
            .glyphs
            .into_iter()
            .enumerate()
            .map(|(index, swf_glyph)| {
                let code = swf_glyph.code;
                // TODO: Flash doesn't care whether it's a surrogate code point or not.
                //   We should probably rethink using Rust's char for Flash characters.
                let character = char::from_u32(code as u32).unwrap_or(char::REPLACEMENT_CHARACTER);
                code_point_to_glyph.insert(code, index);

                let glyph = Glyph::from_swf(character, swf_glyph);

                // Eager-load ASCII characters.
                if code < 128 {
                    glyph.glyph_render_data(renderer);
                }

                glyph
            })
            .collect();

        let kerning_pairs: fnv::FnvHashMap<(u16, u16), Twips> = if let Some(layout) = &tag.layout {
            layout
                .kerning
                .iter()
                .map(|kerning| ((kerning.left_code, kerning.right_code), kerning.adjustment))
                .collect()
        } else {
            fnv::FnvHashMap::default()
        };

        // DefineFont3 stores coordinates at 20x the scale of DefineFont2.
        // (SWF19 p.164)
        let scale = if tag.version >= 3 { 20480.0 } else { 1024.0 };
        Font(Gc::new(
            gc_context,
            FontData {
                glyphs: if glyphs.is_empty() {
                    GlyphSource::Empty
                } else {
                    GlyphSource::Memory {
                        glyphs,
                        code_point_to_glyph,
                        kerning_pairs,
                        metrics: FontMetrics {
                            scale,
                            ascent,
                            descent,
                            leading,
                        },
                    }
                },
                descriptor,
                font_type,
                has_layout: tag.layout.is_some(),
                is_define_font_1: false,
            },
        ))
    }

    pub fn from_font4_tag(
        gc_context: &Mutation<'gc>,
        tag: swf::Font4,
        encoding: &'static swf::Encoding,
    ) -> Result<Font<'gc>, ttf_parser::FaceParsingError> {
        let name = tag.name.to_str_lossy(encoding);
        let descriptor = FontDescriptor::from_parts(&name, tag.is_bold, tag.is_italic);

        if let Some(bytes) = tag.data {
            Font::from_font_file(
                gc_context,
                descriptor,
                // TODO remove when https://github.com/rust-lang/rust-clippy/issues/15252 is fixed
                #[expect(clippy::unnecessary_to_owned)]
                FontFileData::new(bytes.to_vec()),
                0,
                FontType::EmbeddedCFF,
            )
        } else {
            Ok(Self::empty_font(
                gc_context,
                descriptor,
                FontType::EmbeddedCFF,
            ))
        }
    }

    pub fn from_renderer(
        gc_context: &Mutation<'gc>,
        descriptor: FontDescriptor,
        font_renderer: Box<dyn FontRenderer>,
    ) -> Self {
        Font(Gc::new(
            gc_context,
            FontData {
                glyphs: GlyphSource::ExternalRenderer(FontRendererGlyphSource::new(font_renderer)),
                descriptor,
                font_type: FontType::Device,
                has_layout: true,
                is_define_font_1: false,
            },
        ))
    }

    pub fn empty_font(
        gc_context: &Mutation<'gc>,
        descriptor: FontDescriptor,
        font_type: FontType,
    ) -> Font<'gc> {
        Font(Gc::new(
            gc_context,
            FontData {
                glyphs: GlyphSource::Empty,
                descriptor,
                font_type,
                has_layout: true,
                is_define_font_1: false,
            },
        ))
    }

    pub fn as_ptr(self) -> *const () {
        Gc::as_ptr(self.0).cast()
    }

    #[cfg(feature = "egui")]
    pub(crate) fn glyph_source(&self) -> &GlyphSource {
        &self.0.glyphs
    }

    /// Returns whether this font contains glyph shapes.
    /// If not, this font should be rendered as a device font.
    pub fn has_glyphs(self) -> bool {
        !matches!(self.0.glyphs, GlyphSource::Empty)
    }

    /// Returns a glyph entry by index.
    /// Used by `Text` display objects.
    pub fn get_glyph(&self, i: usize) -> Option<GlyphRef<'_>> {
        self.0.glyphs.get_by_index(i)
    }

    /// Returns a glyph entry by character.
    /// Used by `EditText` display objects.
    pub fn get_glyph_for_char(&self, c: char) -> Option<GlyphRef<'_>> {
        self.0.glyphs.get_by_code_point(c)
    }

    pub(crate) fn resolve_glyph_for_char(&self, c: char) -> Option<GlyphResolution<'_, 'gc>> {
        let (glyph, glyph_id) = self.0.glyphs.get_by_code_point_with_id(c)?;
        Some(GlyphResolution::with_identity(glyph, *self, c, glyph_id))
    }

    /// Determine if this font contains all the glyphs within a given string.
    pub fn has_glyphs_for_str(self, target_str: &WStr) -> bool {
        for character in target_str.chars() {
            let c = character.unwrap_or(char::REPLACEMENT_CHARACTER);
            if self.get_glyph_for_char(c).is_none() {
                return false;
            }
        }

        true
    }

    pub fn descriptor(&self) -> &FontDescriptor {
        &self.0.descriptor
    }

    pub fn has_layout(self) -> bool {
        self.0.has_layout
    }

    pub fn is_define_font_1(self) -> bool {
        self.0.is_define_font_1
    }

    pub fn sweep_caches(&self) {
        self.0.glyphs.sweep_caches();
    }
}

impl<'gc> FontLike<'gc> for Font<'gc> {
    fn resolve_glyph(&self, c: char) -> Option<GlyphResolution<'_, 'gc>> {
        self.resolve_glyph_for_char(c)
    }

    fn has_kerning_info(&self) -> bool {
        self.0.glyphs.has_kerning_info()
    }

    fn get_kerning_offset(&self, left: char, right: char) -> Twips {
        self.0.glyphs.get_kerning_offset(left, right)
    }

    fn metrics(&self) -> FontMetrics {
        self.0.glyphs.metrics()
    }

    fn scale(&self) -> f32 {
        self.0.glyphs.scale()
    }

    fn font_type(&self) -> FontType {
        self.0.font_type
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gc_arena::{Arena, Static};
    use ruffle_render::backend::ViewportDimensions;
    use ruffle_render::backend::null::NullRenderer;

    /// A `DefineFont` (v1) font: `count` glyphs and no character codes, which
    /// is all the tag itself carries.
    fn font1(id: u16, count: usize) -> swf::Font1 {
        swf::Font1 {
            id,
            glyphs: vec![Vec::new(); count],
        }
    }

    fn renderer() -> NullRenderer {
        NullRenderer::new(ViewportDimensions {
            width: 100,
            height: 80,
            scale_factor: 1.0,
        })
    }

    /// Identity of the glyph a character resolves to, for comparing two of
    /// them without depending on glyph internals.
    fn glyph_ptr(font: &Font<'_>, c: char) -> Option<*const Glyph> {
        match font.get_glyph_for_char(c)? {
            GlyphRef::Direct(glyph) => Some(glyph as *const Glyph),
            GlyphRef::Ref(glyph) => Some(&*glyph as *const Glyph),
        }
    }

    #[test]
    fn code_table_maps_characters_to_font1_glyphs() {
        let _arena: Arena<Static<()>> = Arena::new(|gc_context| {
            let mut renderer = renderer();
            let font = Font::from_font1_tag(gc_context, &mut renderer, font1(7, 2));

            // Without the table nothing resolves, which is what drops the text
            // from layout.
            assert!(font.get_glyph_for_char('A').is_none());
            assert!(font.get_glyph_for_char('B').is_none());

            let font = font.with_code_table(gc_context, &[b'A'.into(), b'B'.into()]);

            assert!(font.get_glyph_for_char('A').is_some());
            assert!(font.get_glyph_for_char('B').is_some());
            // Each code names its own glyph, in glyph order.
            assert_ne!(glyph_ptr(&font, 'A'), glyph_ptr(&font, 'B'));
            assert_eq!(glyph_ptr(&font, 'A'), glyph_ptr(&font, 'A'));
            // A character the table does not name still resolves to nothing.
            assert!(font.get_glyph_for_char('C').is_none());
            // The rest of the font is untouched.
            assert_eq!(font.descriptor().name(), "");
            assert!(!font.has_layout());
            assert!(font.is_define_font_1());
            assert!(font.get_glyph(0).is_some());
            assert!(font.get_glyph(1).is_some());
            assert!(font.get_glyph(2).is_none());
            Static(())
        });
    }

    #[test]
    fn code_table_entries_past_the_last_glyph_are_ignored() {
        let _arena: Arena<Static<()>> = Arena::new(|gc_context| {
            let mut renderer = renderer();
            let font = Font::from_font1_tag(gc_context, &mut renderer, font1(9, 1));

            let font = font.with_code_table(gc_context, &[b'A'.into(), b'B'.into()]);

            assert!(font.get_glyph_for_char('A').is_some());
            // Only one glyph exists, so the second code names no glyph.
            assert!(font.get_glyph_for_char('B').is_none());
            Static(())
        });
    }

    #[test]
    fn empty_code_table_leaves_a_font1_unmapped() {
        let _arena: Arena<Static<()>> = Arena::new(|gc_context| {
            let mut renderer = renderer();
            let font = Font::from_font1_tag(gc_context, &mut renderer, font1(11, 2));

            let font = font.with_code_table(gc_context, &[]);

            assert!(font.get_glyph_for_char('A').is_none());
            assert!(font.get_glyph(0).is_some());
            Static(())
        });
    }

    #[test]
    fn code_table_does_not_touch_a_font_without_glyphs() {
        let _arena: Arena<Static<()>> = Arena::new(|gc_context| {
            let font = Font::empty_font(
                gc_context,
                FontDescriptor::from_parts("Empty", false, false),
                FontType::Embedded,
            );

            let font = font.with_code_table(gc_context, &[b'A'.into()]);

            assert!(!font.has_glyphs());
            assert!(font.get_glyph_for_char('A').is_none());
            Static(())
        });
    }
}
