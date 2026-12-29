use crate::config::ParagraphDirection;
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

    /// Base paragraph direction for right-to-left device text shaping.
    pub paragraph_direction: ParagraphDirection,
}

impl EvalParameters {
    /// Convert the formatting on a text span over to font evaluation
    /// parameters.
    pub fn from_span(span: &TextSpan) -> Self {
        Self::from_span_with_direction(span, ParagraphDirection::Auto)
    }

    /// Convert the formatting on a text span over to font evaluation
    /// parameters with an explicit base paragraph direction.
    pub fn from_span_with_direction(
        span: &TextSpan,
        paragraph_direction: ParagraphDirection,
    ) -> Self {
        let color = swf::Color::from_rgb(span.font.color.to_rgb(), 0xFF);
        Self {
            height: Twips::from_pixels(span.font.size),
            letter_spacing: Twips::from_pixels(span.font.letter_spacing),
            kerning: span.font.kerning,
            color,
            paragraph_direction,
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
    pub glyph_id: Option<ttf_parser::GlyphId>,
    pub resolved_character: Option<char>,
}

impl<'a, 'gc> GlyphResolution<'a, 'gc> {
    pub fn new(glyph: GlyphRef<'a>, font: Font<'gc>) -> Self {
        Self {
            glyph,
            font,
            glyph_id: None,
            resolved_character: None,
        }
    }

    pub(crate) fn with_identity(
        glyph: GlyphRef<'a>,
        font: Font<'gc>,
        resolved_character: char,
        glyph_id: Option<ttf_parser::GlyphId>,
    ) -> Self {
        Self {
            glyph,
            font,
            glyph_id,
            resolved_character: Some(resolved_character),
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct GlyphIdentity<'gc> {
    pub font: Font<'gc>,
    pub glyph_id: Option<ttf_parser::GlyphId>,
    pub resolved_character: char,
}

pub struct GlyphEvaluation<'a, 'gc> {
    pub position: usize,
    pub original_character: char,
    pub mark_base_position: Option<usize>,
    pub transform: &'a Transform,
    pub glyph: GlyphRef<'a>,
    pub identity: Option<GlyphIdentity<'gc>>,
    pub advance: Twips,
    pub x: Twips,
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
        mut glyph_func: impl FnMut(usize, &Transform, GlyphRef, Twips, Twips),
    ) {
        self.evaluate_with_metadata(text, params, true, |evaluation| {
            glyph_func(
                evaluation.position,
                evaluation.transform,
                evaluation.glyph,
                evaluation.advance,
                evaluation.x,
            )
        })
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
        self.evaluate_with_metadata(text, params, shape, |evaluation| {
            glyph_func(
                evaluation.position,
                evaluation.transform,
                evaluation.glyph,
                evaluation.advance,
                evaluation.x,
            )
        });
    }

    /// Evaluate text while retaining each glyph's identity and logical cluster metadata.
    #[doc(hidden)]
    fn evaluate_with_metadata(
        &self,
        text: &WStr,
        params: EvalParameters,
        shape: bool,
        mut glyph_func: impl FnMut(GlyphEvaluation<'_, 'gc>),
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
        let mut step = |pos: usize,
                        c: char,
                        original: char,
                        next_char: Option<char>,
                        absorbed: bool,
                        mark_base_position: Option<usize>| {
            let resolution = if absorbed {
                None
            } else if let Some(resolution) = self.resolve_glyph(c) {
                Some((resolution, c))
            } else {
                self.resolve_glyph(original)
                    .map(|resolution| (resolution, original))
            };
            if let Some((resolution, resolved_character)) = resolution {
                let glyph = resolution.glyph;
                let identity = Some(GlyphIdentity {
                    font: resolution.font,
                    glyph_id: resolution.glyph_id,
                    resolved_character,
                });
                let scale = params.height.get() as f32 / resolution.font.scale();
                let mut advance = glyph.advance();
                if kerning_enabled {
                    // In unshaped text the next slot can still contain a dropped control.
                    // Its pair adjustment would otherwise widen or shrink this glyph.
                    let kerning = next_char
                        .filter(|&ch| !arabic_shaping::is_dropped_formatting_control(ch as u32))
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

                glyph_func(GlyphEvaluation {
                    position: pos,
                    original_character: original,
                    mark_base_position,
                    transform: &transform,
                    glyph,
                    identity,
                    advance: twips_advance,
                    x,
                });

                // Step horizontally.
                transform.matrix.tx += twips_advance;
                x += twips_advance;
            } else {
                // No glyph, zero advance.  This makes it possible to use this method for purposes
                // other than rendering the font, e.g. measurement, iterating over characters.
                glyph_func(GlyphEvaluation {
                    position: pos,
                    original_character: original,
                    mark_base_position,
                    transform: &transform,
                    glyph: Glyph::empty(original).as_ref(),
                    identity: None,
                    advance: Twips::ZERO,
                    x,
                });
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
            && chars().any(|(_, c)| arabic_shaping::needs_bidi(c, params.paragraph_direction))
        {
            let logical: Vec<(usize, char)> = chars().collect();
            let text_chars: Vec<char> = logical.iter().map(|&(_, c)| c).collect();
            if let Some(display) = arabic_shaping::shape_for_display_with_direction(
                &text_chars,
                params.paragraph_direction,
            ) {
                let order = &display.visual_order;
                for (k, &i) in order.iter().enumerate() {
                    let (pos, original) = logical[i];
                    let next_char = order.get(k + 1).and_then(|&j| display.glyph_chars[j]);
                    match display.glyph_chars[i] {
                        Some(c) => step(
                            pos,
                            c,
                            original,
                            next_char,
                            false,
                            display.mark_base[i].map(|base| logical[base].0),
                        ),
                        None => step(pos, original, original, None, true, None),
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
                arabic_shaping::is_dropped_formatting_control(c as u32)
                    || arabic_shaping::is_directional_control(c),
                None,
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
    use crate::config::ParagraphDirection;
    use crate::font::{Font, FontDescriptor, FontFileData, FontSet, FontType};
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
            paragraph_direction: ParagraphDirection::Auto,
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

    fn ttf_font<'gc>(gc_context: &Mutation<'gc>) -> Font<'gc> {
        const FONT_DATA: &[u8] = include_bytes!(
            "../../../tests/tests/swfs/fonts/device_font_arabic_shaping/TestArabic.ttf"
        );
        Font::from_font_file(
            gc_context,
            FontDescriptor::from_parts("TestArabic", false, false),
            FontFileData::new(FONT_DATA),
            0,
            FontType::Device,
        )
        .unwrap()
    }

    #[test]
    fn ttf_glyph_resolution_retains_its_face_glyph_id() {
        const FONT_DATA: &[u8] = include_bytes!(
            "../../../tests/tests/swfs/fonts/device_font_arabic_shaping/TestArabic.ttf"
        );
        let expected_glyph_id = ttf_parser::Face::parse(FONT_DATA, 0)
            .unwrap()
            .glyph_index('A')
            .unwrap();

        let _arena: Arena<Static<()>> = Arena::new(|gc_context| {
            let font = ttf_font(gc_context);
            let resolution = font.resolve_glyph('A').unwrap();

            assert_eq!(resolution.glyph_id, Some(expected_glyph_id));
            assert_eq!(resolution.resolved_character, Some('A'));
            assert_eq!(resolution.font.as_ptr(), font.as_ptr());
            Static(())
        });
    }

    #[test]
    fn non_ttf_glyph_resolution_has_no_glyph_id() {
        let _arena: Arena<Static<()>> = Arena::new(|gc_context| {
            let mut renderer = renderer();
            let font = embedded_font(
                gc_context,
                &mut renderer,
                &[(u16::from(b'A'), 500)],
                FontType::Device,
            );
            let resolution = font.resolve_glyph('A').unwrap();

            assert_eq!(resolution.glyph_id, None);
            assert_eq!(resolution.resolved_character, Some('A'));
            Static(())
        });
    }

    #[test]
    fn fallback_resolution_keeps_the_font_that_supplied_the_glyph() {
        let _arena: Arena<Static<()>> = Arena::new(|gc_context| {
            let mut renderer = renderer();
            let main_font = embedded_font(
                gc_context,
                &mut renderer,
                &[(u16::from(b'Z'), 500)],
                FontType::Device,
            );
            let fallback_font = ttf_font(gc_context);
            let fonts = [main_font, fallback_font];
            let font_set = FontSet::from_fonts(gc_context, &fonts).unwrap();
            let resolution = font_set.resolve_glyph('A').unwrap();

            assert_eq!(resolution.font.as_ptr(), fallback_font.as_ptr());
            assert!(resolution.glyph_id.is_some());
            assert_eq!(resolution.resolved_character, Some('A'));
            Static(())
        });
    }

    #[test]
    fn glyph_ids_from_distinct_font_instances_remain_font_scoped() {
        let _arena: Arena<Static<()>> = Arena::new(|gc_context| {
            let first_font = ttf_font(gc_context);
            let second_font = ttf_font(gc_context);
            let first = first_font.resolve_glyph('A').unwrap();
            let second = second_font.resolve_glyph('A').unwrap();

            assert_eq!(first.glyph_id, second.glyph_id);
            assert_ne!(first.font.as_ptr(), second.font.as_ptr());
            Static(())
        });
    }

    #[test]
    fn evaluation_reports_the_character_that_actually_resolved() {
        let _arena: Arena<Static<()>> = Arena::new(|gc_context| {
            let mut renderer = renderer();
            let original_only_font = embedded_font(
                gc_context,
                &mut renderer,
                &[(0x0628, 500)],
                FontType::Device,
            );
            let original_text = WStr::from_units(&[0x0628u16]);
            let mut original_identity = None;
            original_only_font.evaluate_with_metadata(
                original_text,
                params(),
                true,
                |evaluation| {
                    original_identity = evaluation.identity.map(|identity| {
                        (evaluation.original_character, identity.resolved_character)
                    });
                },
            );
            assert_eq!(original_identity, Some(('\u{0628}', '\u{0628}')));

            let ttf_font = ttf_font(gc_context);
            let mut shaped_identity = None;
            ttf_font.evaluate_with_metadata(original_text, params(), true, |evaluation| {
                shaped_identity = evaluation
                    .identity
                    .map(|identity| (evaluation.original_character, identity.resolved_character));
            });
            assert_eq!(shaped_identity, Some(('\u{0628}', '\u{fe8f}')));
            Static(())
        });
    }

    #[test]
    fn evaluation_keeps_mark_base_positions_logical_in_rtl_order() {
        let _arena: Arena<Static<()>> = Arena::new(|gc_context| {
            let font = ttf_font(gc_context);
            let text = WStr::from_units(&[0x0628u16, 0x064E, 0x064F]);
            let mut visits = Vec::new();

            font.evaluate_with_metadata(text, params(), true, |evaluation| {
                visits.push((evaluation.position, evaluation.mark_base_position));
            });

            assert_eq!(visits, vec![(2, Some(0)), (1, Some(0)), (0, None)]);
            Static(())
        });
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

    #[test]
    fn device_font_respects_explicit_paragraph_direction() {
        let _arena: Arena<Static<()>> = Arena::new(|gc_context| {
            let font = ttf_font(gc_context);
            // "A سلام": Latin first, Arabic second.
            let text = WStr::from_units(&[0x0041u16, 0x0020, 0x0633, 0x0644, 0x0627, 0x0645]);

            let mut auto_positions = Vec::new();
            font.evaluate(text, params(), |pos, _, _, _, x| {
                auto_positions.push((pos, x.get()));
            });

            let mut rtl_params = params();
            rtl_params.paragraph_direction = ParagraphDirection::Rtl;
            let mut rtl_positions = Vec::new();
            font.evaluate(text, rtl_params, |pos, _, _, _, x| {
                rtl_positions.push((pos, x.get()));
            });

            // Under Auto, 'A' (pos 0) is leftmost (x == 0) and the Arabic letters sit to its right.
            let auto_a_x = auto_positions.iter().find(|&&(p, _)| p == 0).unwrap().1;
            let auto_seen_x = auto_positions.iter().find(|&&(p, _)| p == 2).unwrap().1;
            assert_eq!(auto_a_x, 0);
            assert!(auto_seen_x > auto_a_x);

            // Under Rtl, the Arabic letters sit to the left and 'A' sits rightmost.
            let rtl_a_x = rtl_positions.iter().find(|&&(p, _)| p == 0).unwrap().1;
            let rtl_seen_x = rtl_positions.iter().find(|&&(p, _)| p == 2).unwrap().1;
            let rtl_meem_x = rtl_positions.iter().find(|&&(p, _)| p == 5).unwrap().1;
            assert_eq!(rtl_meem_x, 0);
            assert!(rtl_seen_x > rtl_meem_x);
            assert!(rtl_a_x > rtl_seen_x);

            Static(())
        });
    }
}
