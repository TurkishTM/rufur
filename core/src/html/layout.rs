//! Layout box structure
pub mod context;

use crate::config::ParagraphDirection;
use crate::drawing::Drawing;
use crate::font::arabic_shaping;
use crate::font::{DefaultFont, EvalParameters, Font, FontDescriptor, FontLike, FontSet, FontType};
use crate::html::dimensions::{BoxBounds, Position, Size};
use crate::html::layout::context::LayoutContext;
use crate::html::text_format::{FormatSpans, TextFormat, TextSpan};
use crate::html::wrap_line;
use crate::string::WStr;
use crate::tag_utils::SwfMovie;
use gc_arena::Collect;
use std::cmp::{Ordering, max, min};
use std::fmt::{Debug, Formatter};
use std::mem;
use std::ops::Range;
use std::slice::Iter;
use swf::{Rectangle, Twips};
use unicode_bidi::{Level, utf16::ParagraphBidiInfo};

#[derive(Clone)]
pub struct LayoutParams<'gc> {
    pub movie: SwfMovie<'gc>,
    pub is_input: bool,
    pub is_word_wrap: bool,
    pub font_type: FontType,
    pub paragraph_direction: ParagraphDirection,
}

/// Accumulates state while incrementally laying out a run of text.
pub struct LayoutBuilder<'a, 'gc> {
    context: &'a mut dyn LayoutContext<'gc>,

    /// The movie this layout context is pulling fonts from.
    movie: SwfMovie<'gc>,

    /// Whether user input is allowed.
    is_input: bool,

    /// Whether word wrap is enabled.
    is_word_wrap: bool,

    /// Type of the font used by the text field.
    font_type: FontType,

    /// Base paragraph direction for right-to-left device text shaping.
    paragraph_direction: ParagraphDirection,
    line_direction: ParagraphDirection,

    /// The position to put text into.
    ///
    /// We are laying out boxes so that the cursor is at their baseline.
    /// That way, they will be aligned properly when fixing up the line.
    ///
    /// This cursor does not take indents, left margins, or alignment into
    /// account. Its X coordinate is always relative to the start of the
    /// current line, not the left edge of the text field being laid out.
    cursor: Position<Twips>,

    /// The resolved font set to use when measuring text.
    font_set: Option<FontSet<'gc>>,

    /// The underlying bundle of text being formatted.
    text: &'a WStr,

    /// The highest font size observed within the current line.
    max_font_size: Twips,

    /// The highest ascent observed within the current line.
    max_ascent: Twips,

    /// The highest descent observed within the current line.
    max_descent: Twips,

    /// The highest leading observed within the current line.
    max_leading: Twips,

    /// The growing list of layout lines to return when layout has finished.
    lines: Vec<LayoutLine<'gc>>,

    /// Paint overrides within a shaped run, in logical UTF-16 order.
    colors: Vec<(Range<usize>, swf::Color)>,

    /// A counter used for indexing lines.
    /// Contains the index of the line currently being laid out.
    current_line_index: usize,

    /// A growing list of layout boxes that form the line currently being laid out.
    boxes: Vec<LayoutBox<'gc>>,

    /// The bounds of all laid-out text, excluding margins.
    ///
    /// None indicates that no bounds have yet to be calculated. If the layout
    /// ends without a line having been generated, the default bounding box
    /// should be used.
    bounds: Option<BoxBounds<Twips>>,

    /// Bounds used to calculate text metrics, i.e. its width and height.
    ///
    /// None indicates that no bounds have yet to be calculated. If the layout
    /// ends without a line having been generated, the default bounding box
    /// should be used.
    text_size_bounds: Option<BoxBounds<Twips>>,

    /// Whether we are laying out the first line of a paragraph.
    is_first_line: bool,

    /// Whether we encountered a line break of any kind during layout.
    ///
    /// Flash always applies at least one count of the line leading to the
    /// total text bounds of the laid-out text, even if there are no line
    /// breaks to host that leading. This flags that we need to add leading to
    /// the singular line if we have yet to process a newline.
    has_line_break: bool,

    /// The right margin of the first span in the current line.
    current_line_span: TextSpan,

    /// The total width of the text field being laid out.
    max_bounds: Twips,
}

impl<'a, 'gc> LayoutBuilder<'a, 'gc> {
    fn new(
        context: &'a mut dyn LayoutContext<'gc>,
        params: LayoutParams<'gc>,
        max_bounds: Twips,
        text: &'a WStr,
    ) -> Self {
        Self {
            context,
            movie: params.movie,
            cursor: Default::default(),
            font_set: None,
            text,
            max_font_size: Default::default(),
            max_ascent: Default::default(),
            max_descent: Default::default(),
            max_leading: Default::default(),
            lines: Vec::new(),
            colors: Vec::new(),
            current_line_index: 0,
            boxes: Vec::new(),
            bounds: None,
            text_size_bounds: None,
            is_first_line: true,
            has_line_break: false,
            current_line_span: Default::default(),
            max_bounds,
            is_input: params.is_input,
            is_word_wrap: params.is_word_wrap,
            font_type: params.font_type,
            paragraph_direction: params.paragraph_direction,
            line_direction: params.paragraph_direction,
        }
    }

    fn lay_out_spans(&mut self, fs: &'a FormatSpans) {
        let text = fs.displayed_text();
        let is_rtl = |i| {
            text.get(i)
                .and_then(|c| char::from_u32(u32::from(c)))
                .is_some_and(arabic_shaping::is_rtl_letter)
        };
        let mut spans = fs.iter_spans().peekable();
        while let Some((start, mut end, _, span)) = spans.next() {
            // A colour boundary inside a device-font word must not split its
            // joining context or reverse each piece separately. Keep the
            // original spans intact for getTextFormat and editing.
            if self.font_type.is_device() && span.image.is_none() && !span.style.underline {
                while let Some(&(next_start, next_end, _, next)) = spans.peek() {
                    if end == start
                        || next_start == next_end
                        || !is_rtl(end - 1)
                        || !is_rtl(next_start)
                        || !span.same_layout(next)
                    {
                        break;
                    }
                    if span.font.color != next.font.color {
                        self.colors.push((next_start..next_end, next.font.color));
                    }
                    end = next_end;
                    spans.next();
                }
            }
            self.lay_out_span(start, &text[start..end], span);
        }
    }

    fn lay_out_span(&mut self, span_start: usize, span_text: &'a WStr, span: &TextSpan) {
        let font_set = self.resolve_font(span);
        self.font_set = Some(font_set);
        self.newspan(span);

        for range in span_text.split_indices([b'\n', b'\r', b'\t']) {
            let slice_start = range.start;
            let text = &span_text[range];

            let delimiter = if slice_start > 0 {
                span_text
                    .get(slice_start - 1)
                    .and_then(|c| u8::try_from(c).ok())
            } else {
                None
            };

            match delimiter {
                Some(b'\n' | b'\r') => self.newline(span_start + slice_start - 1, span, true),
                Some(b'\t') => self.tab(),
                _ => {}
            }

            let start = span_start + slice_start;

            self.line_direction = span.direction.unwrap_or(self.paragraph_direction);
            let params = EvalParameters::from_span_with_direction(span, self.line_direction);
            let mut last_breakpoint = 0;

            if self.is_word_wrap {
                let (mut width, mut offset) = self.wrap_dimensions(span);

                loop {
                    let breakpoint = wrap_line(
                        &font_set,
                        &text[last_breakpoint..],
                        params,
                        width,
                        offset,
                        self.is_start_of_line(),
                        self.movie.version(),
                    );
                    let Some(breakpoint) = breakpoint else {
                        break;
                    };

                    let next_breakpoint = last_breakpoint + breakpoint;

                    if breakpoint == 0 {
                        if self.is_start_of_line() {
                            unreachable!(
                                "wrap_line is supposed to return nonzero if is_start_of_line"
                            );
                        }
                        self.newline(start + next_breakpoint, span, false);

                        let next_dim = self.wrap_dimensions(span);

                        width = next_dim.0;
                        offset = next_dim.1;

                        if last_breakpoint >= text.len() {
                            break;
                        } else {
                            continue;
                        }
                    }

                    self.append_text(
                        &text[last_breakpoint..next_breakpoint],
                        start + last_breakpoint,
                        start + next_breakpoint,
                        span,
                    );

                    last_breakpoint = next_breakpoint;
                    if last_breakpoint >= text.len() {
                        break;
                    }

                    self.newline(start + next_breakpoint, span, false);
                    let next_dim = self.wrap_dimensions(span);

                    width = next_dim.0;
                    offset = next_dim.1;
                }
            }

            let span_end = text.len();

            if last_breakpoint < span_end {
                self.append_text(
                    &text[last_breakpoint..span_end],
                    start + last_breakpoint,
                    start + span_end,
                    span,
                );
            }
        }
    }

    /// Calculate the line-to-line leading present on this line.
    fn line_leading_adjustment(&self) -> Twips {
        // Flash Player ignores font-provided leading.
        Twips::from_pixels(self.current_line_span.leading)
    }

    /// Determine the effective alignment mode for the current line of text.
    ///
    /// This function primarily exists to ensure all bulleted lists are
    /// left-aligned, as no other alignment is respected otherwise.
    fn effective_alignment(&self) -> swf::TextAlign {
        if self.current_line_span.bullet {
            swf::TextAlign::Left
        } else {
            self.current_line_span.align
        }
    }

    /// FTE style spans are stored in logical order. Give each contiguous
    /// box its visual origin without changing the UTF-16 range it owns.
    fn position_fte_boxes(&mut self) {
        if self.font_type != FontType::EmbeddedCFF
            || self.boxes.len() < 2
            || self.current_line_span.direction.is_none()
        {
            return;
        }
        let start = self.boxes[0].start();
        let end = self.boxes.last().unwrap().end();
        if end <= start || self.boxes.iter().any(|b| b.end() <= b.start()) {
            return;
        }
        let units: Vec<_> = self.text[start..end].iter().collect();
        let base = if self.line_direction == ParagraphDirection::Rtl {
            Level::rtl()
        } else {
            Level::ltr()
        };
        let bidi = ParagraphBidiInfo::new(&units, Some(base));
        let levels = bidi.reordered_levels(0..units.len());
        let mut rank = vec![0; units.len()];
        for (x, i) in ParagraphBidiInfo::reorder_visual(&levels)
            .into_iter()
            .enumerate()
        {
            rank[i] = x;
        }
        let mut order: Vec<_> = (0..self.boxes.len()).collect();
        order.sort_by_cached_key(|&i| {
            let b = &self.boxes[i];
            rank[b.start() - start..b.end() - start]
                .iter()
                .min()
                .copied()
        });
        let mut x = self.boxes[0].bounds.offset_x();
        for i in order {
            let b = &mut self.boxes[i];
            let dx = x - b.bounds.offset_x();
            b.bounds += Position::from((dx, Twips::ZERO));
            x += b.bounds.width();
        }
    }

    /// Apply all indents and alignment to the current line, if necessary.
    ///
    /// The `only_line` parameter should be flagged if this is the only line in
    /// the layout operation (e.g. layout is ending and no newlines have been
    /// encountered yet).
    ///
    /// The `final_line_of_para` parameter should be flagged if this the final
    /// line in the paragraph or layout operation (e.g. it wasn't caused by an
    /// automatic newline and no more text is to be expected).
    ///
    /// The `text` parameter, if provided, consists of the master text slice,
    /// the current read index into that slice, and the current text span we
    /// are formatting. This is for empty line insertion; omitting this
    /// parameter will result in no empty lines being added.
    fn fixup_line(
        &mut self,
        last_line: bool,
        final_line_of_para: bool,
        end: usize,
        span: &TextSpan,
    ) {
        if self.boxes.is_empty() {
            self.append_text(WStr::empty(), end, end, span);
        }
        self.position_fte_boxes();
        let first_box = self
            .boxes
            .first()
            .expect("each line must have at least one box");
        let is_line_empty = first_box.start() == end;

        let mut line_size_bounds = None;
        let mut box_count: i32 = 0;
        for linebox in self.boxes.iter_mut() {
            let (text, _tf, font_set, params) =
                linebox.as_renderable_text(self.text).expect("text");

            // Flash ignores trailing spaces when aligning lines, so should we
            if self.movie.version() >= 8 && self.current_line_span.align != swf::TextAlign::Left {
                linebox.bounds = linebox
                    .bounds
                    .with_width(font_set.measure(text.trim_end(), params));
            }

            Self::extend_bounds(&mut line_size_bounds, linebox.bounds);

            box_count += 1;
        }

        let mut line_size_bounds = line_size_bounds.unwrap_or_default();

        let left_adjustment =
            Self::left_alignment_offset(&self.current_line_span, self.is_first_line);
        let right_adjustment = Twips::from_pixels(self.current_line_span.right_margin);

        let misalignment =
            self.max_bounds - left_adjustment - right_adjustment - line_size_bounds.width();
        let align_adjustment = max(
            match self.effective_alignment() {
                swf::TextAlign::Left | swf::TextAlign::Justify => Default::default(),
                swf::TextAlign::Center => (misalignment) / 2,
                swf::TextAlign::Right => misalignment,
            },
            Twips::ZERO,
        );
        let interim_adjustment = max(
            if !final_line_of_para && self.effective_alignment() == swf::TextAlign::Justify {
                misalignment / max(box_count.saturating_sub(1), 1)
            } else {
                Twips::ZERO
            },
            Twips::ZERO,
        );

        if self.current_line_span.bullet && self.is_first_line && box_count > 0 {
            self.append_bullet(&self.current_line_span.clone());
        }

        let baseline_adjustment = self.max_ascent;

        box_count = 0;
        for layout_box in self.boxes.iter_mut() {
            if layout_box.is_text_box() {
                let position = Position::from((
                    left_adjustment + align_adjustment + (interim_adjustment * box_count),
                    baseline_adjustment,
                ));
                layout_box.bounds += position;
            } else if layout_box.is_bullet() {
                let position = Position::from((Twips::ZERO, baseline_adjustment));
                layout_box.bounds += position;
            }

            box_count += 1;
        }

        line_size_bounds +=
            Position::from((left_adjustment + align_adjustment, baseline_adjustment));

        if self.current_line_index == 0 {
            // The very first line always gets the leading.
            line_size_bounds += Size::from((Twips::ZERO, self.max_leading));
        }

        if !self.is_input && is_line_empty && last_line {
            // For non-input fields, skip the last line if it's empty.
            // For input fields, we have to take the empty line into account,
            // otherwise it wouldn't be possible to click there to input text.
        } else {
            Self::extend_bounds(&mut self.text_size_bounds, line_size_bounds);
        }

        self.flush_line(end);
    }

    fn flush_line(&mut self, end: usize) {
        if self.boxes.is_empty() {
            return;
        }

        let mut boxes = mem::take(&mut self.boxes);
        let first_box = boxes.first().unwrap();
        let start = first_box.start();
        let bounds = boxes
            .iter()
            .filter(|b| b.is_text_box())
            .fold(first_box.bounds, |bounds, b| bounds + b.bounds);

        // Update last line's end position to take into account the delimiter.
        // It's easier to do it here, but maybe after some refactors this update
        // will not be needed, and the end position will be calculated correctly.
        if let Some(last_line) = self.lines.last_mut() {
            last_line.end = start;
        }

        if let Some(last_box) = boxes.last_mut() {
            last_box.last_in_line = true;
        }

        self.lines.push(LayoutLine {
            index: self.current_line_index,
            bounds,
            start,
            end,
            boxes,
            ascent: self.max_ascent,
            descent: self.max_descent,
            leading: self.max_leading,
        });
        self.current_line_index += 1;

        // Update layout bounds
        Self::extend_bounds(&mut self.bounds, bounds);
    }

    fn extend_bounds(bounds: &mut Option<BoxBounds<Twips>>, to_extend: BoxBounds<Twips>) {
        if let Some(b) = bounds {
            *b += to_extend;
        } else {
            *bounds = Some(to_extend);
        }
    }

    /// Adjust the text layout cursor down to the next line.
    ///
    /// This function will also adjust any layout boxes on the current line to
    /// their correct alignment and indentation.
    ///
    /// The `text`, `end`, and `span` parameters are for empty line insertion.
    /// `text` should be the text we are laying out, while `end` and `span` are
    /// the current positions into the text and format spans we are laying out.
    ///
    /// The parameter `end_of_para` specifies whether the line was the last line
    /// of the current paragraph (i.e. it contained an explicit newline).
    fn newline(&mut self, end: usize, span: &TextSpan, end_of_para: bool) {
        self.fixup_line(false, end_of_para, end, span);

        self.cursor.set_x(Twips::ZERO);
        self.cursor += (
            Twips::ZERO,
            self.max_ascent + self.max_descent + self.line_leading_adjustment(),
        )
            .into();

        self.is_first_line = end_of_para;
        self.has_line_break = true;

        let font_size = Twips::from_pixels(self.current_line_span.font.size);
        let metrics = self.font_set.unwrap().metrics();
        self.max_font_size = font_size;
        self.max_ascent = metrics.ascent(font_size);
        self.max_descent = metrics.descent(font_size);
        self.max_leading = Twips::from_pixels(span.leading);
    }

    /// Adjust the text layout cursor in response to a tab.
    ///
    /// Tabs can do two separate things in Flash, depending on whether
    /// tab stops have been manually determined. If they have been, then the
    /// text cursor goes to the next closest tab stop that has not yet been
    /// passed, or if no such stop exists, tabs do nothing. If no tab stops
    /// exist, then the cursor is advanced to some position modulo the natural
    /// tab index.
    fn tab(&mut self) {
        if self.current_line_span.tab_stops.is_empty() {
            let modulo_factor = Twips::from_pixels(self.current_line_span.font.size * 2.7);
            let stop_modulo_tab =
                ((self.cursor.x().get() / modulo_factor.get()) + 1) * modulo_factor.get();
            self.cursor.set_x(Twips::new(stop_modulo_tab));
        } else {
            for stop in self.current_line_span.tab_stops.iter() {
                let twips_stop = Twips::from_pixels(*stop);
                if twips_stop > self.cursor.x() {
                    self.cursor.set_x(twips_stop);
                    break;
                }
            }
        }
    }

    /// Enter a new span.
    fn newspan(&mut self, first_span: &TextSpan) {
        let font_size = Twips::from_pixels(first_span.font.size);
        let metrics = self.font_set.unwrap().metrics();
        let ascent = metrics.ascent(font_size);
        let descent = metrics.descent(font_size);
        let leading = Twips::from_pixels(first_span.leading);
        if self.is_start_of_line() {
            self.current_line_span = first_span.clone();
            self.max_font_size = font_size;
            self.max_ascent = ascent;
            self.max_descent = descent;
            self.max_leading = leading;
        } else {
            self.max_font_size = self.max_font_size.max(font_size);
            self.max_ascent = self.max_ascent.max(ascent);
            self.max_descent = self.max_descent.max(descent);
            self.max_leading = self.max_leading.max(leading);
        }
    }

    fn resolve_font(&mut self, span: &TextSpan) -> FontSet<'gc> {
        fn new_empty_font<'gc>(
            context: &mut dyn LayoutContext<'gc>,
            span: &TextSpan,
            font_type: FontType,
        ) -> FontSet<'gc> {
            let descriptor = FontDescriptor::from_parts(
                &span.font.face.to_utf8_lossy(),
                span.style.bold,
                span.style.italic,
            );
            let font = Font::empty_font(context.gc(), descriptor, font_type);
            FontSet::from_one_font(context.gc(), font)
        }

        fn describe_font(span: &TextSpan) -> String {
            let bold_suffix = if span.style.bold { ", bold" } else { "" };
            let italic_suffix = if span.style.italic { ", italic" } else { "" };
            format!(
                "{}{}{}",
                span.font.face.to_utf8_lossy(),
                bold_suffix,
                italic_suffix
            )
        }

        let font_name = span.font.face.to_utf8_lossy();

        // Note that the SWF can still contain a DefineFont tag with no glyphs/layout info in this case (see #451).
        // In an ideal world, device fonts would search for a matching font on the system and render it in some way.
        if self.font_type.is_embedded()
            && let Some(font) = self
                .context
                .get_embedded_font_by_name(
                    &font_name,
                    self.font_type,
                    span.style.bold,
                    span.style.italic,
                    Some(self.movie),
                )
                .filter(|f| f.has_glyphs())
        {
            return FontSet::from_one_font(self.context.gc(), font);
        }
        // TODO: If set to use embedded fonts and we couldn't find any matching font, show nothing
        // However - at time of writing, we don't support DefineFont4. If we matched this behaviour,
        // then a bunch of SWFs would just show no text suddenly.
        // return new_empty_font(self.context, span, self.font_type);

        // Specifying multiple font names is supported only for device fonts.
        let font_names: Vec<&str> = font_name.split(",").collect();
        let is_font_list = font_names.len() > 1;
        for font_name in &font_names {
            // Flash only trims whitespace around commas in a font-family list; a
            // single font name is looked up as-is, so we must not trim it.
            let font_name = if is_font_list {
                font_name.trim()
            } else {
                *font_name
            };

            // Check if the font name is one of the known default fonts.
            if let Some(default_font) = DefaultFont::from_name(font_name) {
                let fonts =
                    self.context
                        .default_font(default_font, span.style.bold, span.style.italic);
                if let Some(font_sort) = FontSet::from_fonts(self.context.gc(), &fonts) {
                    return font_sort;
                } else {
                    let font_desc = describe_font(span);
                    tracing::error!(
                        "Known default device font not found: {font_desc}, text will be missing"
                    );
                    return new_empty_font(self.context, span, self.font_type);
                }
            }

            let fonts = self.context.get_or_sort_device_fonts(
                font_name,
                span.style.bold,
                span.style.italic,
            );
            if let Some(font_sort) = FontSet::from_fonts(self.context.gc(), &fonts) {
                return font_sort;
            }
        }

        // TODO We fall back to the default font based on the first font in the list.
        //   This is mainly to preserve old behavior, that might change when we
        //   implement a proper fallback.
        let font_name = font_names.first().copied().unwrap_or("");

        // TODO: handle multiple fonts for a definition, each covering different sets of glyphs

        // At this point, the font name was neither one of the default
        // fonts nor matched any device font. We explicitly handle some of the
        // well-known aliases for the default fonts for better compatibility
        // with devices that don't have those fonts installed. As a last resort
        // we fall back to using sans (like Flash).
        let default_font = match font_name {
            "Times New Roman" => DefaultFont::Serif,
            "Arial" => DefaultFont::Sans,
            "Consolas" => DefaultFont::Typewriter,
            "Courier" => DefaultFont::Typewriter,
            "Courier New" => DefaultFont::Typewriter,
            "NSimSun" => DefaultFont::Typewriter,
            _ => {
                if font_name.contains("Ming") || font_name.contains('明') {
                    DefaultFont::JapaneseMincho
                } else {
                    DefaultFont::Sans
                }
            }
        };

        let fonts = self
            .context
            .default_font(default_font, span.style.bold, span.style.italic);
        if let Some(font_sort) = FontSet::from_fonts(self.context.gc(), &fonts) {
            font_sort
        } else {
            let font_desc = describe_font(span);
            tracing::error!(
                "Fallback font not found ({default_font:?}) for: {font_desc}, text will be missing"
            );
            new_empty_font(self.context, span, self.font_type)
        }
    }

    /// Append text to the current line of the ongoing layout operation.
    ///
    /// The text given may or may not be separated into fragments, depending on
    /// what the layout calls for.
    fn append_text(&mut self, text: &'a WStr, start: usize, end: usize, span: &TextSpan) {
        let empty = start == end;
        if !empty && self.effective_alignment() == swf::TextAlign::Justify {
            for range in text.split_indices(b' ') {
                let word_start = range.start;
                let word_end = min(range.end + 1, text.len());

                if word_start == word_end {
                    // Do not append empty boxes
                    continue;
                }

                self.append_text_fragment(
                    &text[word_start..word_end],
                    start + word_start,
                    start + word_end,
                    span,
                );
            }
        } else {
            self.append_text_fragment(text, start, end, span);
        }
    }

    /// Append text fragments to the current line of the given layout context.
    ///
    /// This function bypasses the text fragmentation necessary for justify to
    /// work, and it should only be called internally.
    fn append_text_fragment(&mut self, text: &'a WStr, start: usize, end: usize, span: &TextSpan) {
        let font_set = self.font_set.expect("text fragment requires a font");
        let params = EvalParameters::from_span_with_direction(span, self.line_direction);
        let metrics = font_set.metrics();
        let ascent = metrics.ascent(params.height());
        let descent = metrics.descent(params.height());
        let box_origin = self.cursor - (Twips::ZERO, ascent).into();

        let mut new_box =
            LayoutBox::from_text(text, start, end, font_set, span, self.line_direction);
        let text_width = new_box.text_width();
        new_box.bounds = BoxBounds::from_position_and_size(
            box_origin,
            Size::from((text_width, ascent + descent)),
        );

        self.cursor += (text_width, Twips::ZERO).into();
        self.append_box(new_box);
    }

    /// Append a bullet to the start of the current line.
    ///
    /// The bullet will always be placed at the start of the current line. It
    /// should be appended after line fixup has completed, but before the text
    /// cursor is moved down.
    fn append_bullet(&mut self, span: &TextSpan) {
        let bullet_font = self.resolve_font(span);
        let mut bullet_cursor = self.cursor;

        bullet_cursor.set_x(
            Twips::from_pixels(18.0)
                + Self::left_alignment_offset_without_bullet(span, self.is_first_line),
        );

        let params = EvalParameters::from_span(span);
        let metrics = bullet_font.metrics();
        let ascent = metrics.ascent(params.height());
        let descent = metrics.descent(params.height());
        let bullet = WStr::from_units(&[0x2022u16]);
        let text_width = bullet_font.measure(bullet, params);
        let box_origin = bullet_cursor - (Twips::ZERO, ascent).into();

        let pos = self.last_box_end_position();
        let mut new_bullet = LayoutBox::from_bullet(pos, bullet_font, span);
        new_bullet.bounds = BoxBounds::from_position_and_size(
            box_origin,
            Size::from((text_width, ascent + descent)),
        );

        self.append_box(new_bullet);
    }

    fn last_box_end_position(&self) -> usize {
        self.boxes.last().map(|b| b.end()).unwrap_or(0)
    }

    /// Add a box to the current line of text.
    ///
    /// The box should have been positioned according to the current cursor
    /// position. It will be adjusted some time later to properly position it
    /// within the current layout box.
    fn append_box(&mut self, to_append: LayoutBox<'gc>) {
        self.boxes.push(to_append);
    }

    /// Calculate the left-align offset of a given line of text given the span
    /// active at the start of the line and if we're at the start of a
    /// paragraph.
    fn left_alignment_offset_without_bullet(span: &TextSpan, is_first_line: bool) -> Twips {
        if is_first_line {
            Twips::from_pixels(span.left_margin + span.block_indent + span.indent)
        } else {
            Twips::from_pixels(span.left_margin + span.block_indent)
        }
        .max(Twips::ZERO)
    }

    /// Calculate the left-align offset of a given line of text given the span
    /// active at the start of the line and if we're at the start of a
    /// paragraph.
    fn left_alignment_offset(span: &TextSpan, is_first_line: bool) -> Twips {
        if span.bullet {
            if is_first_line {
                Twips::from_pixels(36.0 + span.left_margin + span.block_indent + span.indent)
            } else {
                Twips::from_pixels(36.0 + span.left_margin + span.block_indent)
            }
        } else {
            Self::left_alignment_offset_without_bullet(span, is_first_line)
        }
    }

    /// Calculate the left and right bounds of a wrapping operation based on
    /// the current state of the layout operation.
    ///
    /// This function yields both a remaining line width and an offset into
    /// that line. Those should be passed as the `width` and `offset`
    /// parameters of `Font.wrap_line`.
    ///
    /// Offsets returned by this function should not be considered final;
    fn wrap_dimensions(&self, current_span: &TextSpan) -> (Twips, Twips) {
        let width = self.max_bounds - Twips::from_pixels(self.current_line_span.right_margin);
        let offset = Self::left_alignment_offset(current_span, self.is_first_line);

        (width, offset + self.cursor.x())
    }

    /// Destroy the layout context, returning the newly constructed layout list.
    fn end_layout(mut self, fs: &'a FormatSpans) -> Layout<'gc> {
        let last_span = fs.last_span().expect("At least one span should be present");
        self.fixup_line(true, true, fs.displayed_text().len(), last_span);

        let text_size = self.text_size_bounds.unwrap_or_default();
        Layout {
            bounds: self.bounds.unwrap_or_default(),
            text_size: Size::from((text_size.width(), text_size.height())),
            lines: self.lines,
            colors: self.colors,
        }
    }

    fn is_start_of_line(&self) -> bool {
        self.boxes.is_empty()
    }
}

/// Construct a new layout from text spans.
pub fn lower_from_text_spans<'gc>(
    fs: &FormatSpans,
    context: &mut dyn LayoutContext<'gc>,
    params: LayoutParams<'gc>,
    requested_width: Option<Twips>,
) -> Layout<'gc> {
    let requested_width = requested_width.unwrap_or_else(|| {
        // When we don't know the width of the text field, we have to lay out
        // text two times: the first time to calculate the proper width, and
        // the second time to lay out text knowing the proper width.
        let layout = lower_from_text_spans_known_width(fs, context, params.clone(), Twips::ZERO);
        let max_width = layout
            .lines()
            .iter()
            .map(|line| line.bounds().width())
            .max();
        max_width.unwrap_or_default()
    });
    lower_from_text_spans_known_width(fs, context, params, requested_width)
}

fn lower_from_text_spans_known_width<'gc>(
    fs: &FormatSpans,
    context: &mut dyn LayoutContext<'gc>,
    params: LayoutParams<'gc>,
    bounds: Twips,
) -> Layout<'gc> {
    let mut builder = LayoutBuilder::new(context, params, bounds, fs.displayed_text());
    builder.lay_out_spans(fs);
    builder.end_layout(fs)
}

/// A `Layout` represents a fully laid-out text field.
/// It consists of [`LayoutLine`]s.
#[derive(Clone, Debug, Collect, Default)]
#[collect(no_drop)]
pub struct Layout<'gc> {
    #[collect(require_static)]
    bounds: BoxBounds<Twips>,

    #[collect(require_static)]
    text_size: Size<Twips>,

    lines: Vec<LayoutLine<'gc>>,
    #[collect(require_static)]
    colors: Vec<(Range<usize>, swf::Color)>,
}

impl<'gc> Layout<'gc> {
    /// Glyphs arrive in visual order. Their offsets still index the logical text.
    pub fn color_override(&self, pos: usize) -> Option<swf::Color> {
        let index = self.colors.partition_point(|(range, _)| range.end <= pos);
        let (range, color) = self.colors.get(index)?;
        // TextFormat.color stores RGB only. Use the same opaque alpha as
        // EvalParameters::from_span, even when ActionScript passed 0x00RRGGBB.
        range
            .contains(&pos)
            .then(|| swf::Color::from_rgb(color.to_rgb(), 0xFF))
    }

    /// Bounds of this layout, i.e. a union of bounds of all layout boxes.
    pub fn bounds(&self) -> BoxBounds<Twips> {
        self.bounds
    }

    /// Text size of this layout.
    pub fn text_size(&self) -> Size<Twips> {
        self.text_size
    }

    pub fn lines(&self) -> &Vec<LayoutLine<'gc>> {
        &self.lines
    }

    pub fn boxes_iter(&self) -> LayoutBoxIter<'_, 'gc> {
        LayoutBoxIter {
            lines_iter: self.lines.iter(),
            boxes_iter: None,
        }
    }

    pub fn find_line_index_by_position(&self, position: usize) -> Option<usize> {
        let result = self.lines.binary_search_by(|probe| {
            if probe.end <= position {
                Ordering::Less
            } else if position < probe.start {
                Ordering::Greater
            } else {
                Ordering::Equal
            }
        });
        result.ok()
    }

    /// Returns the index of the line which is
    /// positioned at the given y coordinate.
    ///
    /// If the coordinate is at line leading, the line above is returned.
    /// If the coordinate is above all lines, [`Result::Err`] is returned
    /// with the index of the first line.
    /// If the coordinate is below all lines, [`Result::Err`] is returned
    /// with the index of the last line.
    pub fn find_line_index_by_y(&self, y: Twips) -> Result<usize, usize> {
        let lines_len = self.lines.len();
        if y < Twips::ZERO || lines_len == 0 {
            return Err(0);
        }

        let result = self.lines.binary_search_by(|probe| {
            let bounds = probe.bounds();
            if bounds.extent_y() + probe.leading() <= y {
                Ordering::Less
            } else if y < bounds.offset_y() {
                Ordering::Greater
            } else {
                Ordering::Equal
            }
        });
        let line = result.unwrap_or_else(|i| i);
        let max_line = lines_len.saturating_sub(1);
        if line <= max_line {
            Ok(line)
        } else {
            Err(max_line)
        }
    }

    /// Returns char bounds of the given char relative to this layout.
    pub fn char_bounds(&self, position: usize) -> Option<Rectangle<Twips>> {
        let line_index = self.find_line_index_by_position(position)?;
        let line = self.lines.get(line_index)?;
        line.char_bounds(position)
    }
}

/// A `LayoutLine` represents a single line of text.
/// It consists of [`LayoutBox`]es.
#[derive(Clone, Debug, Collect)]
#[collect(no_drop)]
pub struct LayoutLine<'gc> {
    /// Zero-based index of the line in the text.
    #[collect(require_static)]
    index: usize,

    /// Line bounds.
    ///
    /// They represent the area where this line is drawn.
    /// Their height will be equal to the largest character
    /// height (ascent + descent) on this line, leading is not included.
    #[collect(require_static)]
    bounds: BoxBounds<Twips>,

    /// The start position of the line (inclusive).
    start: usize,

    /// The end position of the line (exclusive).
    /// This position includes the line delimiter.
    end: usize,

    /// The highest ascent observed within this line.
    #[collect(require_static)]
    ascent: Twips,

    /// The highest descent observed within this line.
    #[collect(require_static)]
    descent: Twips,

    /// The highest leading observed within this line.
    #[collect(require_static)]
    leading: Twips,

    /// Layout boxes contained within this line.
    boxes: Vec<LayoutBox<'gc>>,
}

impl<'gc> LayoutLine<'gc> {
    pub fn index(&self) -> usize {
        self.index
    }

    pub fn bounds(&self) -> BoxBounds<Twips> {
        self.bounds
    }

    pub fn start(&self) -> usize {
        self.start
    }

    pub fn end(&self) -> usize {
        self.end
    }

    pub fn ascent(&self) -> Twips {
        self.ascent
    }

    pub fn descent(&self) -> Twips {
        self.descent
    }

    pub fn leading(&self) -> Twips {
        self.leading
    }

    pub fn len(&self) -> usize {
        self.end() - self.start()
    }

    pub fn text_range(&self) -> Range<usize> {
        self.start..self.end
    }

    pub fn offset_y(&self) -> Twips {
        self.bounds().offset_y()
    }

    pub fn extent_y(&self) -> Twips {
        self.bounds().extent_y()
    }

    pub fn boxes_iter(&self) -> Iter<'_, LayoutBox<'gc>> {
        self.boxes.iter()
    }

    pub fn find_box_index_by_position(&self, position: usize) -> Option<usize> {
        let result = self.boxes.binary_search_by(|probe| {
            if probe.end() <= position {
                Ordering::Less
            } else if position < probe.start() {
                Ordering::Greater
            } else {
                Ordering::Equal
            }
        });
        result.ok()
    }

    /// Returns x-axis char bounds of the given char relative to the whole layout.
    pub fn char_x_bounds(&self, position: usize) -> Option<(Twips, Twips)> {
        let box_index = self.find_box_index_by_position(position)?;
        let layout_box = self.boxes.get(box_index)?;
        let (start, mut end) = layout_box.char_x_bounds(position)?;

        // If we're getting bounds of a space in justified text,
        // we have to take into account that the character is stretched,
        // and its bounds will end where the next character starts.
        // If it's not a space or the text is not justified, it won't change the value.
        // TODO [KJ] We need to test this behavior with letter spacing or kerning enabled.
        if layout_box.end() == position + 1
            && let Some(next_box) = self.boxes.get(box_index + 1)
            && let Some(next_start) = next_box.char_x_bounds(position + 1).map(|(s, _)| s)
        {
            end = next_start;
        }

        Some((start, end))
    }

    /// Returns char bounds of the given char relative to the whole layout.
    pub fn char_bounds(&self, position: usize) -> Option<Rectangle<Twips>> {
        let (x_min, x_max) = self.char_x_bounds(position)?;
        let line_bounds = self.bounds();
        Some(Rectangle {
            x_min,
            x_max,
            y_min: line_bounds.offset_y(),
            y_max: line_bounds.extent_y(),
        })
    }
}

/// A `LayoutBox` represents a single content box within a layout.
///
/// The content of each box is determined by [`LayoutContent`].
#[derive(Clone, Debug, Collect)]
#[collect(no_drop)]
pub struct LayoutBox<'gc> {
    /// Outer bounds of this layout box.
    ///
    /// The width of those bounds is equal to the width of the glyphs inside,
    /// whereas the height is equal to the font height (ascent + descent).
    ///
    /// TODO Currently, only text boxes have meaningful bounds.
    #[collect(require_static)]
    bounds: BoxBounds<Twips>,

    /// What content is contained by the content box.
    content: LayoutContent<'gc>,

    last_in_line: bool,
}

/// Represents different content modes of a given `LayoutBox`.
///
/// Currently, a `LayoutBox` can contain `Text`, `Bullet`s, or a `Drawing`.
#[derive(Clone, Collect)]
#[collect(no_drop)]
pub enum LayoutContent<'gc> {
    /// A layout box containing some part of a text span.
    ///
    /// The text is assumed to be pulled from the same `FormatSpans` that
    /// generated this layout box.
    Text {
        /// The start position of the text to render (inclusive).
        start: usize,

        /// The end position of the text to render (exclusive).
        end: usize,

        /// The formatting options for the text box.
        #[collect(require_static)]
        text_format: TextFormat,

        /// The font set that was resolved at the time of layout for this text.
        font_set: FontSet<'gc>,

        /// All parameters used to evaluate the font at the time of layout for
        /// this text.
        #[collect(require_static)]
        params: EvalParameters,

        /// List of end positions (relative to this box) for each character.
        ///
        /// By having this here, we do not have to reevaluate the font
        /// each time we want to get the position of a character,
        /// and we can use this data along with layout box bounds to
        /// calculate character bounds.
        ///
        /// For instance, for the text "hello", this field may contain:
        ///
        /// ```text
        /// [100, 200, 250, 300, 400]
        /// ```
        #[collect(require_static)]
        char_end_pos: Vec<Twips>,

        /// Where each character's cell starts, relative to this box, in the
        /// order the characters are drawn.
        ///
        /// The drawing path shapes right-to-left device text and draws it from
        /// right to left, so a character's place on the line is not its logical
        /// position: in "سلام" the last character is drawn first, at the left.
        /// Character bounds, the caret and hit testing all read this, so they
        /// agree with each other and with what is drawn.
        #[collect(require_static)]
        char_x: Vec<Twips>,

        /// Whether each character is drawn right-to-left, read from the order
        /// the characters are drawn in.
        char_rtl: Vec<bool>,

        /// The code unit each character starts at, counted in the whole text rather than in the
        /// slice this box was built from.
        ///
        /// Everything outside this box counts in UTF-16 code units: `start` and `end` are code
        /// units, and so is every position a caller hands back in. The tables beside this field
        /// are indexed by character, and the two are the same number only while the text holds
        /// no surrogate pair, so the conversion goes through [`code_unit_at`] and
        /// [`char_index_at`] rather than by subtraction.
        #[collect(require_static)]
        char_offsets: Vec<usize>,

        /// Whether this text should be underlined.
        underline: bool,
    },

    /// A layout box containing a bullet.
    ///
    /// This is almost identical to `Text`, but the text contents are assumed
    /// to be U+2022.
    Bullet {
        /// The position of the bullet.
        position: usize,

        /// The formatting options for the text box.
        #[collect(require_static)]
        text_format: TextFormat,

        /// The font set that was resolved at the time of layout for this text.
        font_set: FontSet<'gc>,

        /// All parameters used to evaluate the font at the time of layout for
        /// this text.
        #[collect(require_static)]
        params: EvalParameters,
    },

    /// A layout box containing a drawing.
    ///
    /// The drawing will be rendered with its origin at the position of the
    /// layout box's bounds. The size of those bounds do not affect the
    /// rendering of the drawing.
    Drawing {
        /// The position of the drawing in text.
        position: usize,

        #[collect(require_static)]
        drawing: Drawing,
    },
}

impl Debug for LayoutContent<'_> {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            LayoutContent::Text { start, end, .. } => f
                .debug_struct("Text")
                .field("start", start)
                .field("end", end)
                .finish(),
            LayoutContent::Bullet { position, .. } => f
                .debug_struct("Bullet")
                .field("position", position)
                .finish(),
            LayoutContent::Drawing { position, .. } => f
                .debug_struct("Drawing")
                .field("position", position)
                .finish(),
        }
    }
}

impl<'gc> LayoutBox<'gc> {
    /// Construct a text box for a text node.
    pub fn from_text(
        text: &WStr,
        start: usize,
        end: usize,
        font_set: FontSet<'gc>,
        span: &TextSpan,
        paragraph_direction: ParagraphDirection,
    ) -> Self {
        let params = EvalParameters::from_span_with_direction(span, paragraph_direction);

        // The callback order and its `x` are visual, and a character absorbed
        // into a ligature reports no advance, so both vectors below are filled
        // by logical position and read in the order they are needed.
        // The slice's own offsets, which is what the callback below reports: the text handed to a
        // box starts at zero even when the box starts in the middle of the field, so these are
        // relative to the slice.
        let offsets: Vec<usize> = text.char_indices().map(|(pos, _)| pos).collect();
        // The same offsets in the whole text, which is the unit every position outside this box
        // is counted in. `start` is absolute, so adding it here is what makes the two agree.
        let char_offsets: Vec<usize> = offsets.iter().map(|pos| pos + start).collect();
        let mut advances = vec![Twips::ZERO; offsets.len()];
        let mut char_x = vec![Twips::ZERO; offsets.len()];
        font_set.evaluate(text, params, |pos, _, _, advance, x| {
            if let Ok(index) = offsets.binary_search(&pos) {
                advances[index] = advance;
                char_x[index] = x;
            }
        });

        let mut char_end_pos = Vec::with_capacity(advances.len());
        let mut logical_x = Twips::ZERO;
        for advance in &advances {
            logical_x += *advance;
            char_end_pos.push(logical_x);
        }
        // TODO: this runs the shaping pass a second time, because the font layer
        // shapes the same text again to draw it. Layout runs on a text change or
        // a reflow rather than per frame, so it is not paid for per frame; if it
        // ever shows up in a profile, hand the levels back through `evaluate`'s
        // callback instead.
        //
        // An odd level is drawn right to left. Reading the level keeps
        // the answer to the character's own run, which positions alone cannot
        // say at a run edge - a single right-to-left letter between two Latin
        // ones occupies the same span either way.
        // Match FontLike::evaluate. Embedded glyphs are drawn in logical order,
        // so their leading edges stay on the left even for Arabic characters.
        let mut char_rtl = vec![false; offsets.len()];
        if font_set.font_type().is_device() {
            let text_chars: Vec<char> = text
                .chars()
                .map(|c| c.unwrap_or(char::REPLACEMENT_CHARACTER))
                .collect();
            if let Some(display) = arabic_shaping::shape_for_display_with_direction(
                &text_chars,
                params.paragraph_direction,
            ) && display.levels.len() == char_rtl.len()
            {
                for (rtl, level) in char_rtl.iter_mut().zip(display.levels) {
                    *rtl = level % 2 == 1;
                }
            }
        }

        Self {
            bounds: Default::default(),
            content: LayoutContent::Text {
                start,
                end,
                text_format: span.get_text_format(),
                font_set,
                params,
                char_end_pos,
                char_x,
                char_rtl,
                char_offsets,
                underline: span.style.underline,
            },
            last_in_line: false,
        }
    }

    /// Construct a bullet.
    pub fn from_bullet(position: usize, font_set: FontSet<'gc>, span: &TextSpan) -> Self {
        let params = EvalParameters::from_span(span);

        Self {
            bounds: Default::default(),
            content: LayoutContent::Bullet {
                position,
                text_format: span.get_text_format(),
                font_set,
                params,
            },
            last_in_line: false,
        }
    }

    /// Construct a drawing.
    ///
    /// TODO It's currently unused, but will be useful when adding support for
    /// images embedded in HTML.
    #[allow(unused)]
    pub fn from_drawing(position: usize, drawing: Drawing) -> Self {
        Self {
            bounds: Default::default(),
            content: LayoutContent::Drawing { position, drawing },
            last_in_line: false,
        }
    }

    pub fn bounds(&self) -> BoxBounds<Twips> {
        self.bounds
    }

    pub fn content(&self) -> &LayoutContent<'gc> {
        &self.content
    }

    pub fn is_link(&self) -> bool {
        match &self.content {
            LayoutContent::Text {
                text_format: TextFormat { url: Some(url), .. },
                ..
            } => !url.is_empty(),
            LayoutContent::Bullet {
                text_format: TextFormat { url: Some(url), .. },
                ..
            } => !url.is_empty(),
            _ => false,
        }
    }

    /// Returns a reference to the text this box contains, as well as font
    /// rendering parameters, if the layout box has any.
    pub fn as_renderable_text<'a>(
        &self,
        text: &'a WStr,
    ) -> Option<(&'a WStr, &TextFormat, FontSet<'gc>, EvalParameters)> {
        match &self.content {
            LayoutContent::Text {
                start,
                end,
                text_format,
                font_set,
                params,
                ..
            } => Some((text.slice(*start..*end)?, text_format, *font_set, *params)),
            LayoutContent::Bullet {
                text_format,
                font_set,
                params,
                ..
            } => Some((
                WStr::from_units(&[0x2022u16]),
                text_format,
                *font_set,
                *params,
            )),
            LayoutContent::Drawing { .. } => None,
        }
    }

    /// Returns a reference to the drawing this box contains, if it has one.
    pub fn as_renderable_drawing(&self) -> Option<&Drawing> {
        match &self.content {
            LayoutContent::Text { .. } => None,
            LayoutContent::Bullet { .. } => None,
            LayoutContent::Drawing { drawing, .. } => Some(drawing),
        }
    }

    pub fn is_text_box(&self) -> bool {
        matches!(&self.content, LayoutContent::Text { .. })
    }

    pub fn is_bullet(&self) -> bool {
        matches!(&self.content, LayoutContent::Bullet { .. })
    }

    pub fn is_last_in_line(&self) -> bool {
        self.last_in_line
    }

    pub fn start(&self) -> usize {
        match &self.content {
            LayoutContent::Text { start, .. } => *start,
            LayoutContent::Bullet { position, .. } => *position,
            LayoutContent::Drawing { position, .. } => *position,
        }
    }

    pub fn end(&self) -> usize {
        match &self.content {
            LayoutContent::Text { end, .. } => *end,
            LayoutContent::Bullet { position, .. } => *position,
            LayoutContent::Drawing { position, .. } => *position,
        }
    }

    pub fn text_range(&self) -> Range<usize> {
        self.start()..self.end()
    }

    pub fn text_width(&self) -> Twips {
        match &self.content {
            LayoutContent::Text { char_end_pos, .. } => {
                char_end_pos.last().copied().unwrap_or_default()
            }
            _ => Twips::ZERO,
        }
    }

    /// The width of the character at the given logical position.
    fn char_advance(&self, relative_position: usize) -> Option<Twips> {
        let LayoutContent::Text { char_end_pos, .. } = &self.content else {
            return None;
        };
        let end = *char_end_pos.get(relative_position)?;
        let start = if relative_position == 0 {
            Twips::ZERO
        } else {
            *char_end_pos.get(relative_position - 1)?
        };
        Some(end - start)
    }

    /// Where the character at the given logical position starts, relative to the box.
    pub fn char_start_x(&self, relative_position: usize) -> Option<Twips> {
        let LayoutContent::Text { char_x, .. } = &self.content else {
            return None;
        };
        char_x.get(relative_position).copied()
    }

    /// Return x-axis char bounds of the given char relative to the whole layout.
    pub fn char_x_bounds(&self, position: usize) -> Option<(Twips, Twips)> {
        let LayoutContent::Text { char_offsets, .. } = &self.content else {
            return None;
        };
        let relative_position = char_index_at(char_offsets, position)?;
        let start = self.char_start_x(relative_position)?;
        let advance = self.char_advance(relative_position)?;
        let origin_x = self.bounds().origin().x();
        Some((origin_x + start, origin_x + start + advance))
    }

    /// Where the caret sits for a logical position, relative to the box.
    ///
    /// `position` counts from the start of the field, in the same UTF-16 code units as
    /// [`Self::char_x_bounds`] and [`Self::index_at_x`]: the position tables this reads are
    /// built from the box's `start`, so a box-relative index names no character in any box
    /// but the first. A position at or past the box's end is the end of the line.
    ///
    /// The caret sits on the edge of a character's cell that faces the boundary: the right
    /// edge of the character before it, or the left edge of the character after it,
    /// whichever way the text runs.
    pub fn caret_x(&self, position: usize) -> Option<Twips> {
        let LayoutContent::Text {
            char_x, char_rtl, ..
        } = &self.content
        else {
            return None;
        };
        let advances = self.char_advances();
        let LayoutContent::Text { char_offsets, .. } = &self.content else {
            return None;
        };
        let relative_position = if position >= self.end() {
            char_x.len()
        } else {
            char_index_at(char_offsets, position)?
        };
        caret_x_from(char_x, &advances, char_rtl, relative_position)
    }

    /// The logical boundary nearest a point, measured from the box's origin.
    ///
    /// The characters are walked in the order they are drawn, so a click on a
    /// right-to-left run lands on the character drawn there. The answer is one
    /// of the positions [`Self::caret_x`] reports, so a click and the caret it
    /// produces always agree.
    pub fn index_at_x(&self, x: Twips) -> Option<usize> {
        let LayoutContent::Text {
            char_x, char_rtl, ..
        } = &self.content
        else {
            return None;
        };
        let advances = self.char_advances();
        let LayoutContent::Text { char_offsets, .. } = &self.content else {
            return None;
        };
        index_at_x_from(char_x, &advances, char_rtl, x)
            .map(|index| code_unit_at(char_offsets, self.end(), index))
    }

    /// How far the caret moves past each character, in the logical order.
    fn char_advances(&self) -> Vec<Twips> {
        let length = match &self.content {
            LayoutContent::Text { char_x, .. } => char_x.len(),
            _ => return Vec::new(),
        };
        (0..length)
            .map(|index| self.char_advance(index).unwrap_or_default())
            .collect()
    }
}

/// The code unit a character index inside a box starts at.
///
/// The tables a box keeps are indexed by character; every position the rest of the player uses is
/// a UTF-16 code unit. They are the same number only while the text holds no surrogate pair, so a
/// character index is turned into a code unit here and never by adding the box's start.
fn code_unit_at(char_offsets: &[usize], end: usize, index: usize) -> usize {
    char_offsets.get(index).copied().unwrap_or(end)
}

/// The character index a code unit position falls on, inside a box.
fn char_index_at(char_offsets: &[usize], position: usize) -> Option<usize> {
    char_offsets.binary_search(&position).ok()
}

/// Where the caret for a position in the text is drawn.
///
/// The caret sits on the leading edge of the character that follows it: the left
/// edge in a left-to-right run, the right edge in a right-to-left one. At the end
/// of the text it sits on the trailing edge of the last character.
fn caret_x_from(
    char_x: &[Twips],
    advances: &[Twips],
    char_rtl: &[bool],
    position: usize,
) -> Option<Twips> {
    let length = char_x.len();
    if length == 0 || advances.len() != length || char_rtl.len() != length {
        return None;
    }
    if position >= length {
        let last = length - 1;
        let start = char_x[last];
        return Some(if char_rtl[last] {
            start
        } else {
            start + advances[last]
        });
    }
    let start = char_x[position];
    Some(if char_rtl[position] {
        start + advances[position]
    } else {
        start
    })
}

/// The position a click belongs to.
///
/// Inside a character's cell the answer is the boundary the point is on: the
/// left edge in the left half of the cell, the right edge in the right half.
/// The boundary is a place, not a number, and the position whose caret is drawn
/// there is the answer, so a click and the caret it produces always agree.
///
/// Two positions can share one caret, when a character has been absorbed into
/// the glyph beside it, and then the shared edge is both the trailing side of
/// one character and the leading side of the other. Clicking left of the shared
/// edge is clicking past the character drawn there, so the later position wins;
/// clicking right of it is clicking before that character, so the earlier one
/// does.
///
/// A point past either end of the text has no cell under it and takes the
/// nearest caret instead.
fn index_at_x_from(
    char_x: &[Twips],
    advances: &[Twips],
    char_rtl: &[bool],
    x: Twips,
) -> Option<usize> {
    let length = char_x.len();
    if length == 0 || advances.len() != length || char_rtl.len() != length {
        return None;
    }

    // A font with no advances leaves no geometry to read: every character is
    // drawn in the same place, so every point is past the text and the caret
    // goes to its end. Without this, every caret edge collapses to one x, every
    // position is equally near the click, and the tie-break picks the start of
    // the text - which is where typed characters would then be inserted.
    if advances.iter().all(|advance| *advance <= Twips::ZERO) {
        return Some(length);
    }

    let caret_at = |position: usize| caret_x_from(char_x, advances, char_rtl, position);
    let positions_at = |edge: Twips| -> Vec<usize> {
        (0..=length)
            .filter(|&position| caret_at(position) == Some(edge))
            .collect()
    };

    // Among positions drawn at the same place, the one nearest the character
    // that was clicked is the answer: with the alef absorbed into the lam-alef,
    // three positions can share one caret, and only the character under the
    // pointer says which of them the click meant.
    let nearest_to = |x: Twips, clicked: Option<usize>, positions: Vec<usize>| -> Option<usize> {
        let mut best: Option<(Twips, usize, usize)> = None;
        for position in positions {
            let Some(edge) = caret_at(position) else {
                continue;
            };
            let distance = if edge > x { edge - x } else { x - edge };
            let from_clicked = match clicked {
                Some(clicked) => position.abs_diff(clicked),
                None => 0,
            };
            let candidate = (distance, from_clicked, position);
            match best {
                Some((nearest, _, _)) if nearest < distance => {}
                Some((nearest, from, _)) if nearest == distance && from <= from_clicked => {}
                _ => best = Some(candidate),
            }
        }
        best.map(|(_, _, position)| position)
    };

    let cell = (0..length).find(|&index| {
        advances[index] > Twips::ZERO && char_x[index] <= x && x < char_x[index] + advances[index]
    });

    // A point past the ends of the text has no cell under it, and takes the
    // nearest caret: the end of a left-to-right line, the start of a
    // right-to-left one.
    let Some(cell) = cell else {
        return nearest_to(x, None, (0..=length).collect());
    };

    let start = char_x[cell];
    let middle = start + advances[cell] / 2;
    let edge = if x < middle {
        start
    } else {
        start + advances[cell]
    };

    let positions = positions_at(edge);
    if positions.is_empty() {
        // The edge of a cell is not always a place a caret is drawn: the
        // characters either side of it need not be neighbours in the text.
        return nearest_to(x, Some(cell), (0..=length).collect());
    }
    nearest_to(x, Some(cell), positions)
}

pub struct LayoutMetrics {
    pub ascent: Twips,
    pub descent: Twips,
    pub leading: Twips,

    pub width: Twips,
    pub height: Twips,

    pub x: Twips,
}

pub struct LayoutBoxIter<'layout, 'gc> {
    lines_iter: Iter<'layout, LayoutLine<'gc>>,
    boxes_iter: Option<Iter<'layout, LayoutBox<'gc>>>,
}

impl<'layout, 'gc> Iterator for LayoutBoxIter<'layout, 'gc> {
    type Item = &'layout LayoutBox<'gc>;

    fn next(&mut self) -> Option<Self::Item> {
        loop {
            if let Some(boxes_iter) = self.boxes_iter.as_mut()
                && let Some(next) = boxes_iter.next()
            {
                return Some(next);
            }

            if let Some(next_line) = self.lines_iter.next() {
                self.boxes_iter = Some(next_line.boxes_iter());
            } else {
                self.boxes_iter = None;
                // No more lines
                return None;
            }
        }
    }
}

#[cfg(test)]
mod caret_tests {
    use super::*;

    /// The fixture numbers are pixels, the same unit [`click`] takes, so a
    /// click cannot drift from the character it is compared with.
    fn twips(values: &[i32]) -> Vec<Twips> {
        values
            .iter()
            .copied()
            .map(|value| Twips::from_pixels(value as f64))
            .collect()
    }

    /// "ab " and then a right-to-left word drawn from its right edge inwards.
    fn mixed() -> (Vec<Twips>, Vec<Twips>, Vec<bool>) {
        let char_x = twips(&[2, 7, 12, 25, 20, 15, 10]);
        let advances = twips(&[5, 5, 5, 5, 5, 5, 5]);
        let char_rtl = vec![false, false, false, true, true, true, true];
        (char_x, advances, char_rtl)
    }

    #[test]
    fn the_caret_at_a_run_edge_is_on_the_side_its_run_starts_from() {
        let (char_x, advances, char_rtl) = mixed();
        // The first character of the right-to-left word starts at 25 and is drawn
        // to the left of it, so its caret is at 30: the outer edge of the run.
        assert_eq!(
            caret_x_from(&char_x, &advances, &char_rtl, 3),
            Some(Twips::from_pixels(30.0))
        );
        // The space before it belongs to the left-to-right run.
        assert_eq!(
            caret_x_from(&char_x, &advances, &char_rtl, 2),
            Some(Twips::from_pixels(12.0))
        );
        assert_eq!(
            caret_x_from(&char_x, &advances, &char_rtl, 7),
            Some(Twips::from_pixels(10.0))
        );
    }

    /// The word as the fixture draws it: meem at 2, lam-alef at 7, alef
    /// absorbed, seen at 12.
    fn word() -> (Vec<Twips>, Vec<Twips>, Vec<bool>) {
        let char_x = twips(&[12, 7, 7, 2]);
        let advances = twips(&[5, 5, 0, 5]);
        let char_rtl = vec![true, true, true, true];
        (char_x, advances, char_rtl)
    }

    fn click(char_x: &[Twips], advances: &[Twips], char_rtl: &[bool], x: f64) -> Option<usize> {
        index_at_x_from(char_x, advances, char_rtl, Twips::from_pixels(x))
    }

    #[test]
    fn the_word_gives_the_agreed_caret_table() {
        let (char_x, advances, char_rtl) = word();
        let edges: Vec<Twips> = (0..=4)
            .map(|position| caret_x_from(&char_x, &advances, &char_rtl, position).unwrap())
            .collect();
        assert_eq!(edges, twips(&[17, 12, 7, 7, 2]));

        assert_eq!(click(&char_x, &advances, &char_rtl, 0.0), Some(4));
        assert_eq!(click(&char_x, &advances, &char_rtl, 3.0), Some(4));
        assert_eq!(click(&char_x, &advances, &char_rtl, 6.0), Some(3));
        assert_eq!(click(&char_x, &advances, &char_rtl, 8.0), Some(2));
        assert_eq!(click(&char_x, &advances, &char_rtl, 13.0), Some(1));
        assert_eq!(click(&char_x, &advances, &char_rtl, 16.0), Some(0));
        assert_eq!(click(&char_x, &advances, &char_rtl, 100.0), Some(0));
    }

    #[test]
    fn the_mixed_line_gives_the_agreed_caret_table() {
        // "ab " then the word drawn from its right edge: the word starts at 17,
        // not 12, and its first character is drawn furthest right.
        // Cells: a 2..7, b 7..12, space 12..17, seen 17..22, lam 22..27, alef
        // absorbed at 22, meem 27..32.
        let char_x = twips(&[2, 7, 12, 27, 22, 22, 17]);
        let advances = twips(&[5, 5, 5, 5, 5, 0, 5]);
        let char_rtl = vec![false, false, false, true, true, true, true];
        let edges: Vec<Twips> = (0..=7)
            .map(|position| caret_x_from(&char_x, &advances, &char_rtl, position).unwrap())
            .collect();
        assert_eq!(edges, twips(&[2, 7, 12, 32, 27, 22, 22, 17]));

        assert_eq!(click(&char_x, &advances, &char_rtl, 0.0), Some(0));
        assert_eq!(click(&char_x, &advances, &char_rtl, 3.0), Some(0));
        assert_eq!(click(&char_x, &advances, &char_rtl, 4.5), Some(1));
        assert_eq!(click(&char_x, &advances, &char_rtl, 10.0), Some(2));
        assert_eq!(click(&char_x, &advances, &char_rtl, 16.0), Some(7));
        assert_eq!(click(&char_x, &advances, &char_rtl, 18.0), Some(7));
        assert_eq!(click(&char_x, &advances, &char_rtl, 20.0), Some(6));
        assert_eq!(click(&char_x, &advances, &char_rtl, 25.0), Some(4));
        assert_eq!(click(&char_x, &advances, &char_rtl, 29.5), Some(3));
        assert_eq!(click(&char_x, &advances, &char_rtl, 100.0), Some(3));
    }

    #[test]
    fn a_shared_caret_goes_to_the_position_nearest_the_clicked_character() {
        // "ab " then the word drawn 17..32, then " cd": the alef absorbed into
        // the lam-alef leaves positions 5 and 6 both drawn at 22, and the space
        // that follows the run starts at 32, where the seen's caret already is.
        let char_x = twips(&[2, 7, 12, 27, 22, 22, 17, 32, 37, 42]);
        let advances = twips(&[5, 5, 5, 5, 5, 0, 5, 5, 5, 5]);
        let char_rtl = vec![
            false, false, false, true, true, true, true, false, false, false,
        ];
        let edges: Vec<Twips> = (0..=10)
            .map(|position| caret_x_from(&char_x, &advances, &char_rtl, position).unwrap())
            .collect();
        assert_eq!(edges, twips(&[2, 7, 12, 32, 27, 22, 22, 32, 37, 42, 47]));

        // Inside the meem, whose own left edge carries no caret: the nearest
        // caret is shared by the alef and the meem, and the click is on the
        // meem, so the answer is the position before it.
        assert_eq!(click(&char_x, &advances, &char_rtl, 18.0), Some(6));
        // Left of that shared caret, inside the lam: the position nearest the
        // lam.
        assert_eq!(click(&char_x, &advances, &char_rtl, 23.0), Some(5));
        // The other shared caret, where the run meets the space: right of it is
        // the space, left of it is the seen.
        assert_eq!(click(&char_x, &advances, &char_rtl, 30.0), Some(3));
        assert_eq!(click(&char_x, &advances, &char_rtl, 34.0), Some(7));
        assert_eq!(click(&char_x, &advances, &char_rtl, 8.0), Some(1));
        assert_eq!(click(&char_x, &advances, &char_rtl, 100.0), Some(10));
    }

    #[test]
    fn a_font_with_no_advances_puts_the_caret_at_the_end() {
        // Every character at x=0 with no advance, as a device font that measures
        // as zero does: there is no geometry to read, and the caret belongs
        // after the last character.
        let char_x = twips(&[0, 0, 0, 0]);
        let advances = twips(&[0, 0, 0, 0]);
        let char_rtl = vec![false, false, false, false];
        assert_eq!(click(&char_x, &advances, &char_rtl, 0.0), Some(4));
        assert_eq!(click(&char_x, &advances, &char_rtl, 398.0), Some(4));
    }

    #[test]
    fn latin_text_keeps_its_ends() {
        let char_x = twips(&[2, 7, 12, 17]);
        let advances = twips(&[5, 5, 5, 5]);
        let char_rtl = vec![false, false, false, false];
        assert_eq!(click(&char_x, &advances, &char_rtl, 3.0), Some(0));
        assert_eq!(click(&char_x, &advances, &char_rtl, 14.0), Some(2));
        assert_eq!(click(&char_x, &advances, &char_rtl, 100.0), Some(4));
    }
}
#[cfg(test)]
mod shaped_walk_tests {
    use super::Layout;
    use crate::config::ParagraphDirection;
    use crate::font::EvalParameters;
    use crate::font::{Font, FontLike, FontType};
    use crate::string::WStr;
    use gc_arena::{Arena, Static};
    use ruffle_render::backend::ViewportDimensions;
    use ruffle_render::backend::null::NullRenderer;
    use swf::Twips;

    /// A `DefineFont2` with one glyph per character, each carrying the advance given, so the
    /// shaped walk has real geometry to lay out. A `DefineFont1` cannot do this: its glyphs
    /// carry no advance at all, and every position would sit at zero.
    fn font_with(glyphs: &[(u16, u16)]) -> swf::Font2<'static> {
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
        }
    }

    #[test]
    fn span_colors_are_opaque_and_follow_logical_offsets() {
        let red = swf::Color::from_rgb(0xCC4400, 0);
        let layout = Layout {
            colors: vec![(1..2, red), (3..5, swf::Color::BLACK)],
            ..Layout::default()
        };
        // A right-to-left walk visits the logical end first.
        assert_eq!(layout.color_override(5), None);
        assert_eq!(layout.color_override(4), Some(swf::Color::BLACK));
        assert_eq!(layout.color_override(3), Some(swf::Color::BLACK));
        assert_eq!(layout.color_override(2), None);
        assert_eq!(
            layout.color_override(1),
            Some(swf::Color::from_rgb(0xCC4400, 255))
        );
        assert_eq!(layout.color_override(0), None);
    }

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

    /// One pass of the shaped walk: the logical position, the pen x and the character drawn,
    /// for every glyph it draws.
    fn walk(font: Font<'_>, text: &WStr) -> Vec<(usize, i32, char)> {
        let mut drawn = Vec::new();
        font.evaluate(text, params(), |pos, _, glyph, _advance, x| {
            drawn.push((pos, x.get(), glyph.character()));
        });
        drawn
    }

    /// The advance the shaped walk reports, by logical position.
    fn advances(font: Font<'_>, text: &WStr) -> Vec<(usize, i32)> {
        let mut out = Vec::new();
        font.evaluate(text, params(), |pos, _, _, advance, _| {
            out.push((pos, advance.get()));
        });
        out
    }

    /// The same device font the assertions below use: seen, lam, meem and the presentation forms
    /// the shaping pass asks for. The alef has no glyph of its own, so a lam-alef pair really is
    /// absorbed rather than falling back to a separate alef glyph.
    fn device_font<'gc>(
        gc_context: &gc_arena::Mutation<'gc>,
        renderer: &mut NullRenderer,
    ) -> Font<'gc> {
        Font::from_font2_tag(
            gc_context,
            renderer,
            font_with(&[
                (0x0633, 300),
                (0x0644, 300),
                (0x0645, 300),
                (0xFEB3, 300),
                (0xFEFC, 300),
                (0xFEE1, 300),
            ]),
            swf::UTF_8,
            FontType::Device,
        )
    }

    #[test]
    fn the_walk_reports_utf16_offsets() {
        // The layout fills its character table by looking each reported position up in the
        // text's code-unit offsets with a binary search. A code-point index reported here would
        // miss every entry after a surrogate pair, the geometry would be zero from there on,
        // and the drawing would still agree with itself.
        let _arena: Arena<Static<()>> = Arena::new(|gc_context| {
            let mut renderer = renderer();
            let font = device_font(gc_context, &mut renderer);
            // A non-BMP character, a space, then the Arabic word: seven code units in all.
            let text =
                WStr::from_units(&[0xD83Du16, 0xDE00, 0x0020, 0x0633, 0x0644, 0x0627, 0x0645]);
            assert_eq!(text.len(), 7);

            let mut positions: Vec<usize> = walk(font, text)
                .into_iter()
                .map(|(pos, _, _)| pos)
                .collect();
            positions.sort_unstable();
            // One entry per character, at the code unit it starts at: the emoji starts at 0 and
            // the second half of its surrogate pair starts nothing, so position 1 is absent and
            // the layout's offsets are built the same way. The Arabic reports 3, 4, 5 and 6,
            // not 2, 3, 4 and 5, which is the line the binary search lives or dies on.
            assert_eq!(positions, vec![0, 2, 3, 4, 5, 6]);
            Static(())
        });
    }

    #[test]
    fn the_drawn_pen_x_is_the_layout_char_x() {
        let _arena: Arena<Static<()>> = Arena::new(|gc_context| {
            let mut renderer = renderer();
            // Seen, lam, alef and meem, and the presentation forms the shaping pass asks for.
            // The alef is absorbed into the lam-alef, so it takes no advance.
            let font = device_font(gc_context, &mut renderer);
            let text = WStr::from_units(&[0x0633u16, 0x0644, 0x0627, 0x0645]);

            let first = walk(font, text);
            let second = walk(font, text);

            // The two passes agree, position for position and glyph for glyph.
            assert_eq!(first, second);

            // And they agree with the recorded reference, so this cannot pass on zeros or on an
            // empty vector.
            assert_eq!(
                first,
                vec![
                    (3, 0, '\u{FEE1}'),
                    (2, 300, '\u{0627}'),
                    (1, 300, '\u{FEFC}'),
                    (0, 600, '\u{FEB3}'),
                ]
            );

            // The absorbed alef draws the text's own character, takes no advance, and sits at
            // the lam-alef's pen position: that is what "merged into its neighbour" means here.
            let alef = first.iter().find(|(pos, _, _)| *pos == 2).unwrap();
            let lam_alef = first.iter().find(|(pos, _, _)| *pos == 1).unwrap();
            assert_eq!(alef.1, lam_alef.1);
            assert_eq!(
                advances(font, text)
                    .iter()
                    .find(|(pos, _)| *pos == 2)
                    .unwrap()
                    .1,
                0
            );

            // The case is not trivial: one drawn entry per character, the absorbed alef present
            // with no advance, and the advances adding up to the width the text draws at.
            let drawn = advances(font, text);
            assert_eq!(drawn.len(), text.len());
            assert!(drawn.iter().any(|&(_, advance)| advance == 0));
            let total: i32 = drawn.iter().map(|&(_, advance)| advance).sum();
            assert!(total > 0);
            assert_eq!(total, 900);
            Static(())
        });
    }
}

#[cfg(test)]
mod code_unit_tests {
    use super::{char_index_at, code_unit_at};

    /// `\u{1F600}aسلام`: the emoji takes two code units, so the characters start at 0, 2, 3, 4,
    /// 5 and 6, and the text is seven code units long.
    const EMOJI: [usize; 6] = [0, 2, 3, 4, 5, 6];
    const EMOJI_END: usize = 7;

    #[test]
    fn a_position_past_a_surrogate_pair_is_a_code_unit_not_a_character_index() {
        // The fourth character starts at code unit 4. Adding a character index to the box's
        // start, which is what this replaced, reports 3 for it and is short by one for every
        // position after each astral character in the field.
        assert_eq!(code_unit_at(&EMOJI, EMOJI_END, 3), 4);
        assert_ne!(code_unit_at(&EMOJI, EMOJI_END, 3), 3);

        // The end of the text is the end of the box, not the number of characters in it.
        assert_eq!(code_unit_at(&EMOJI, EMOJI_END, 6), EMOJI_END);
        assert_eq!(code_unit_at(&EMOJI, EMOJI_END, 99), EMOJI_END);

        // And back: a code unit names the character that starts there, and a code unit inside
        // the surrogate pair names none.
        assert_eq!(char_index_at(&EMOJI, 4), Some(3));
        assert_eq!(char_index_at(&EMOJI, 1), None);
    }

    #[test]
    fn without_surrogates_the_two_are_the_same_number() {
        // Every position maps to itself, which is why the conflation went unnoticed until a
        // field held a character outside the basic plane.
        let plain = [0, 1, 2, 3];
        for index in 0..plain.len() {
            assert_eq!(code_unit_at(&plain, 4, index), index);
            assert_eq!(char_index_at(&plain, index), Some(index));
        }
    }

    /// A box that starts partway into the field. Its positions count from the field's start,
    /// so its first character is not zero, and a reader that forgets the box's start finds
    /// nothing. Building the table from the box's own `char_indices` is what went wrong: every
    /// box after the first was off by its start.
    #[test]
    fn a_box_after_the_first_counts_from_the_field_not_from_itself() {
        const START: usize = 4;
        // An emoji and a letter, so the box mixes a two-unit character with a one-unit one.
        let offsets: Vec<usize> = [0, 2, 3].iter().map(|position| position + START).collect();
        let end = START + 4;

        assert_eq!(offsets, [4, 6, 7]);
        assert_eq!(char_index_at(&offsets, 4), Some(0));
        assert_eq!(char_index_at(&offsets, 6), Some(1));
        assert_eq!(char_index_at(&offsets, 7), Some(2));
        assert_eq!(code_unit_at(&offsets, end, 2), 7);
        assert_eq!(code_unit_at(&offsets, end, 3), end);

        // The box-relative indexes 0, 1 and 2 are not positions in this table, which is what
        // makes the conversion at the caller load-bearing rather than a tidy-up.
        assert_eq!(char_index_at(&offsets, 0), None);
        assert_eq!(char_index_at(&offsets, 1), None);
        assert_eq!(char_index_at(&offsets, 2), None);
    }
}
