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
    fn evaluate(
        &self,
        text: &WStr, // TODO: take an `IntoIterator<Item=char>`, to not depend on string representation?
        params: EvalParameters,
        glyph_func: impl FnMut(usize, &Transform, GlyphRef, Twips, Twips),
    ) {
        self.evaluate_with(text, params, true, glyph_func)
    }

    /// The body of [`Self::evaluate`].
    ///
    /// `shape` enables the display-time shaping and reordering of right-to-left device text.
    #[doc(hidden)]
    fn evaluate_with(
        &self,
        text: &WStr,
        params: EvalParameters,
        shape: bool,
        mut glyph_func: impl FnMut(usize, &Transform, GlyphRef, Twips, Twips),
    ) {
        let mut transform: Transform = Default::default();
        transform.color_transform.set_mult_color(params.color);

        let baseline = self.metrics().ascent(params.height);

        let kerning_enabled =
            self.has_kerning_info() && (self.font_type().is_device() || params.kerning);

        let mut x = Twips::ZERO;

        // Draws (or measures) one character at the current position.
        //  - `pos` is the logical position in `text`, reported to `glyph_func`.
        //  - `c` is the character to draw: normally the text's own character, or its contextual
        //    presentation form when Arabic text is shaped for display.
        //  - `original` is the text's own character, used if the font has no glyph for `c`.
        //  - `absorbed` marks a character that takes no space and draws nothing: either one merged
        //    into its neighbour (lam-alef ligature) or one of the six control characters the
        //    shaping pass already drops (U+200B, U+200C, U+200D, U+200E, U+200F, U+FEFF).
        let mut step =
            |pos: usize, c: char, original: char, next_char: Option<char>, absorbed: bool| {
                let resolution = if absorbed {
                    None
                } else {
                    self.resolve_glyph(c)
                        .or_else(|| self.resolve_glyph(original))
                };
                if let Some(resolution) = resolution {
                    let glyph = resolution.glyph;
                    let scale = params.height.get() as f32 / resolution.font.scale();
                    let mut advance = glyph.advance();
                    if kerning_enabled {
                        let kerning = next_char
                            .map(|ch| self.get_kerning_offset(c, ch))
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
                        Glyph::empty(original).as_ref(),
                        Twips::ZERO,
                        x,
                    );
                }
            };

        // TODO [KJ] I'm not sure whether we should iterate over characters here or over code units.
        //   I suspect Flash Player does not support full UTF-16 when displaying and laying out text.
        let chars = || {
            text.char_indices()
                .map(|(pos, c)| (pos, c.unwrap_or(char::REPLACEMENT_CHARACTER)))
        };

        // Device text containing Arabic or Hebrew is shaped and reordered for display: the glyph
        // pipeline below only knows how to draw one character after another, left to right.
        // Positions reported to `glyph_func` stay logical.
        if shape
            && self.font_type().is_device()
            && chars().any(|(_, c)| arabic_shaping::is_rtl_letter(c))
        {
            let logical: Vec<(usize, char)> = chars().collect();
            let text_chars: Vec<char> = logical.iter().map(|&(_, c)| c).collect();
            if let Some(display) = arabic_shaping::shape_for_display(&text_chars) {
                let order = &display.visual_order;
                for (k, &i) in order.iter().enumerate() {
                    let (pos, original) = logical[i];
                    let next_char = order.get(k + 1).and_then(|&j| display.glyph_chars[j]);
                    match display.glyph_chars[i] {
                        Some(c) => step(pos, c, original, next_char, false),
                        None => step(pos, original, original, None, true),
                    }
                }
                return;
            }
        }

        let mut char_indices = chars().peekable();
        while let Some((pos, c)) = char_indices.next() {
            let next_char = char_indices.peek().map(|(_, ch)| *ch);
            step(
                pos,
                c,
                c,
                next_char,
                arabic_shaping::is_dropped_formatting_control(c as u32),
            );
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

#[cfg(test)]
mod tests {
    use super::{EvalParameters, FontLike};
    use crate::font::{Font, FontType};
    use crate::string::WStr;
    use gc_arena::{Arena, Mutation, Static};
    use ruffle_render::backend::ViewportDimensions;
    use ruffle_render::backend::null::NullRenderer;
    use swf::Twips;

    fn renderer() -> NullRenderer {
        NullRenderer::new(ViewportDimensions {
            width: 100,
            height: 80,
            scale_factor: 1.0,
        })
    }

    fn params() -> EvalParameters {
        EvalParameters {
            height: Twips::new(1024),
            letter_spacing: Twips::ZERO,
            kerning: false,
            color: swf::Color::from_rgb(0, 255),
        }
    }

    /// An embedded font with one glyph per code point, each `advance` units wide.
    ///
    /// Control characters are given glyphs of their own on purpose: a font that does not map
    /// them cannot show the difference this test is about.
    fn embedded_font<'gc>(
        gc_context: &Mutation<'gc>,
        renderer: &mut NullRenderer,
        glyphs: &[(u16, u16)],
        font_type: FontType,
    ) -> Font<'gc> {
        Font::from_font2_tag(
            gc_context,
            renderer,
            swf::Font2 {
                version: 2,
                id: 1,
                name: swf::SwfStr::from_bytes(b"Test"),
                language: swf::Language::Unknown,
                layout: None,
                glyphs: glyphs
                    .iter()
                    .map(|&(code, advance)| swf::Glyph {
                        shape_records: Vec::new(),
                        code,
                        advance,
                        bounds: None,
                    })
                    .collect(),
                flags: swf::FontFlag::empty(),
            },
            swf::UTF_8,
            font_type,
        )
    }

    #[test]
    fn a_control_character_measures_nothing_on_the_embedded_path() {
        // An embedded font never enters the shaping pass, so every character of the text is
        // looked up in the font. A font that maps a formatting control draws its glyph and
        // takes its advance, which is the box the issue reports: three letters measured 120 px
        // instead of 90 px.
        let _arena: Arena<Static<()>> = Arena::new(|gc_context| {
            let mut renderer = renderer();
            let font = embedded_font(
                gc_context,
                &mut renderer,
                &[(0x0628, 500), (0x200B, 500), (0x0627, 500), (0x00AD, 500)],
                FontType::Embedded,
            );

            // Seen, ZWSP, alef. The control has a glyph of its own here and would measure 500
            // before the change, so the width below is what pins it.
            let text = WStr::from_units(&[0x0628u16, 0x200B, 0x0627]);
            assert_eq!(font.measure(text, params()), Twips::new(1000));

            // The same width as the two letters with no control between them.
            let plain = WStr::from_units(&[0x0628u16, 0x0627]);
            assert_eq!(font.measure(plain, params()), Twips::new(1000));

            // A character just outside the set still draws and still takes its advance, so
            // widening `is_dropped_formatting_control` to include it fails here instead of silently stopping the
            // drawing. U+00AD is the nearest neighbour: a formatting control by any other name,
            // and not one this pass drops.
            let soft_hyphen = WStr::from_units(&[0x0628u16, 0x00AD, 0x0627]);
            assert_eq!(font.measure(soft_hyphen, params()), Twips::new(1500));

            // The loop that drops them is the shared unshaped loop, not the shaping pass, so
            // it also covers device text that holds no right-to-left letter: `ab` ZWNJ `cd`
            // took the control's advance before this change and takes nothing now.
            let device = embedded_font(
                gc_context,
                &mut renderer,
                &[
                    (0x0061, 500),
                    (0x0062, 500),
                    (0x0063, 500),
                    (0x0064, 500),
                    (0x200C, 500),
                ],
                FontType::Device,
            );
            let joined = WStr::from_units(&[0x0061u16, 0x0062, 0x200C, 0x0063, 0x0064]);
            let unjoined = WStr::from_units(&[0x0061u16, 0x0062, 0x0063, 0x0064]);
            // Equal widths: the control contributes nothing. Before the change the joined form
            // was wider by the control's advance, which is the stroke that used to be drawn.
            assert_eq!(
                device.measure(joined, params()),
                device.measure(unjoined, params())
            );

            // The control still reports its own logical position, with no advance and the next
            // letter at the pen position the control found.
            let mut walk = Vec::new();
            font.evaluate(text, params(), |pos, _, glyph, advance, x| {
                walk.push((pos, x.get(), advance.get(), glyph.character()));
            });
            assert_eq!(
                walk,
                vec![
                    (0, 0, 500, '\u{0628}'),
                    (1, 500, 0, '\u{200B}'),
                    (2, 500, 500, '\u{0627}'),
                ]
            );

            Static(())
        });
    }
}
