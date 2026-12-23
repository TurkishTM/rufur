use crate::font::arabic_shaping;
use crate::font::glyph::GlyphRef;
use crate::font::{Font, FontMetrics, FontType, Glyph};
use crate::html::TextSpan;
use crate::string::WStr;
use ruffle_render::transform::Transform;
use swf::Twips;

/// Parameters necessary to evaluate a font.
#[derive(Copy, Clone, Debug)]
pub struct EvalParameters {
    /// The height of each glyph, equivalent to a font size.
    pub height: Twips,

    /// Additional letter spacing to be added to or removed from each glyph
    /// after normal or kerned glyph advances are applied.
    pub letter_spacing: Twips,

    /// Whether to allow use of font-provided kerning metrics.
    ///
    /// Fonts can optionally add or remove additional spacing between specific
    /// pairs of letters, separate from the ordinary width between glyphs. This
    /// parameter allows enabling or disabling that feature.
    pub kerning: bool,

    /// The color to render the font with.
    pub color: swf::Color,
}

impl EvalParameters {
    /// Convert the formatting on a text span over to font evaluation
    /// parameters.
    pub fn from_span(span: &TextSpan) -> Self {
        let color = swf::Color::from_rgb(span.font.color.to_rgb(), 0xFF);
        Self {
            height: Twips::from_pixels(span.font.size),
            letter_spacing: Twips::from_pixels(span.font.letter_spacing),
            kerning: span.font.kerning,
            color,
        }
    }

    /// Get the height that the font would be evaluated at.
    pub fn height(&self) -> Twips {
        self.height
    }
}

pub struct GlyphResolution<'a, 'gc> {
    pub glyph: GlyphRef<'a>,
    pub font: Font<'gc>,
}

impl<'a, 'gc> GlyphResolution<'a, 'gc> {
    pub fn new(glyph: GlyphRef<'a>, font: Font<'gc>) -> Self {
        Self { glyph, font }
    }
}

pub trait FontLike<'gc> {
    /// Resolve a glyph for a char.
    ///
    /// The resolution contains information about the glyph and the font that
    /// provided the glyph.
    fn resolve_glyph(&self, c: char) -> Option<GlyphResolution<'_, 'gc>>;

    /// Returns whether this font contains kerning information.
    fn has_kerning_info(&self) -> bool;

    /// Given a pair of characters, applies the offset that should be applied
    /// to the advance value between these two characters.
    /// Returns 0 twips if no kerning offset exists between these two characters.
    fn get_kerning_offset(&self, left: char, right: char) -> Twips;

    fn metrics(&self) -> FontMetrics;

    fn scale(&self) -> f32;

    fn font_type(&self) -> FontType;

    /// Evaluate this font against a particular string on a glyph-by-glyph
    /// basis.
    ///
    /// This function takes the text string to evaluate against, the base
    /// transform to start from, the height of each glyph, and produces a list
    /// of transforms and glyphs which will be consumed by the `glyph_func`
    /// closure. This corresponds to the series of drawing operations necessary
    /// to render the text on a single horizontal line.
    ///
    /// It's guaranteed that this function will iterate over all characters
    /// from the text, irrespectively of whether they have a glyph or not.
    ///
    /// The character at each position is drawn as it is, so a letter that takes
    /// a different shape next to its neighbours is drawn in the shape its font
    /// maps the character to. This is what measurement wants: the width of the
    /// text as written, not as drawn. Use [`FontLike::evaluate_shaped`] to draw.
    fn evaluate(
        &self,
        text: &WStr, // TODO: take an `IntoIterator<Item=char>`, to not depend on string representation?
        params: EvalParameters,
        glyph_func: impl FnMut(usize, &Transform, GlyphRef, Twips, Twips),
    ) {
        self.evaluate_glyphs(
            text.char_indices().map(|(pos, c)| {
                let c = c.unwrap_or(char::REPLACEMENT_CHARACTER);
                (pos, c, Some(c))
            }),
            params,
            glyph_func,
        );
    }

    /// Evaluate this font against shaped text, for drawing.
    ///
    /// Each position draws the character [`arabic_shaping::shape`] gives it, so
    /// an Arabic letter is drawn in the form its neighbours call for, a lam and
    /// an alef are drawn as one shape, and a control that carries no ink draws
    /// nothing while keeping its place in the text.
    ///
    /// Positions are the same offsets [`FontLike::evaluate`] reports, and a
    /// position that draws nothing reports the character that is there.
    fn evaluate_shaped(
        &self,
        text: &WStr,
        params: EvalParameters,
        glyph_func: impl FnMut(usize, &Transform, GlyphRef, Twips, Twips),
    ) {
        let chars = text.char_indices().zip(arabic_shaping::shape(text)).map(
            |((pos, character), drawn)| {
                (pos, character.unwrap_or(char::REPLACEMENT_CHARACTER), drawn)
            },
        );

        self.evaluate_glyphs(chars, params, glyph_func);
    }

    /// The glyph-by-glyph evaluation behind [`FontLike::evaluate`] and
    /// [`FontLike::evaluate_shaped`].
    ///
    /// Each item is the position of a character in the text, the character
    /// itself, and the character to draw for it, or `None` for a position that
    /// draws nothing and takes up no room.
    fn evaluate_glyphs(
        &self,
        chars: impl Iterator<Item = (usize, char, Option<char>)>,
        params: EvalParameters,
        mut glyph_func: impl FnMut(usize, &Transform, GlyphRef, Twips, Twips),
    ) {
        let mut transform: Transform = Default::default();
        transform.color_transform.set_mult_color(params.color);

        let baseline = self.metrics().ascent(params.height);

        // TODO [KJ] I'm not sure whether we should iterate over characters here or over code units.
        //   I suspect Flash Player does not support full UTF-16 when displaying and laying out text.
        let mut chars = chars.peekable();

        let kerning_enabled =
            self.has_kerning_info() && (self.font_type().is_device() || params.kerning);

        let mut x = Twips::ZERO;
        while let Some((pos, character, drawn)) = chars.next() {
            let Some(drawn) = drawn else {
                // Nothing to draw: a joining control, or the half of a ligature
                // the other letter took over. The position stays in the text
                // and takes up no room.
                glyph_func(
                    pos,
                    &transform,
                    Glyph::empty(character).as_ref(),
                    Twips::ZERO,
                    x,
                );
                continue;
            };

            // A font that does not carry the presentation forms still has the
            // letter itself, and drawing that beats drawing nothing.
            let resolution = self.resolve_glyph(drawn).or_else(|| {
                (drawn != character)
                    .then(|| self.resolve_glyph(character))
                    .flatten()
            });

            if let Some(resolution) = resolution {
                let glyph = resolution.glyph;
                let scale = params.height.get() as f32 / resolution.font.scale();
                let mut advance = glyph.advance();
                if kerning_enabled {
                    let next_char = chars.peek().and_then(|&(_, _, drawn)| drawn);
                    let kerning = next_char
                        .map(|ch| self.get_kerning_offset(drawn, ch))
                        .unwrap_or_default();
                    advance += kerning;
                }
                let twips_advance = if self.font_type() == FontType::Device {
                    let unspaced_advance =
                        round_to_pixel(Twips::new((advance.get() as f32 * scale) as i32));
                    let spaced_advance =
                        unspaced_advance + params.letter_spacing.round_to_pixel_ties_even();
                    if spaced_advance > Twips::ZERO {
                        spaced_advance
                    } else {
                        unspaced_advance
                    }
                } else {
                    Twips::new((advance.get() as f32 * scale) as i32) + params.letter_spacing
                };

                transform.matrix.a = scale;
                transform.matrix.d = scale;
                transform.matrix.ty = if glyph.rendered_at_baseline() {
                    baseline
                } else {
                    Twips::ZERO
                };

                glyph_func(pos, &transform, glyph, twips_advance, x);

                // Step horizontally.
                transform.matrix.tx += twips_advance;
                x += twips_advance;
            } else {
                // No glyph, zero advance.  This makes it possible to use this method for purposes
                // other than rendering the font, e.g. measurement, iterating over characters.
                glyph_func(
                    pos,
                    &transform,
                    Glyph::empty(character).as_ref(),
                    Twips::ZERO,
                    x,
                );
            }
        }
    }

    /// Measure a particular string's width.
    fn measure(&self, text: &WStr, params: EvalParameters) -> Twips {
        let mut width = Twips::ZERO;

        self.evaluate(text, params, |_pos, _transform, _glyph, advance, x| {
            width = width.max(x + advance);
        });

        width
    }
}

fn round_to_pixel(t: Twips) -> Twips {
    Twips::from_pixels(t.to_pixels().round())
}
