use fluent_templates::fluent_bundle::FluentValue;
use fluent_templates::{Loader, static_loader};
use std::borrow::Cow;
use std::collections::HashMap;
use unic_langid::LanguageIdentifier;

static_loader! {
    static TEXTS = {
        locales: "./assets/texts",
        fallback_language: "en-US"
    };
}

/// Text for a window title.
///
/// egui's window title bar lays its atoms out left to right, unlike a label,
/// so the run order `text()` produces is not enough there: the words have to
/// be emitted in the order the title bar will draw them, which for a
/// right-to-left locale is the reverse of the logical order.
pub fn title_text(locale: &LanguageIdentifier, id: &str) -> String {
    // The title bar draws its text through the same left-to-right layout as a
    // label, and text() already hands it the visual word order, so there is
    // nothing extra to do here. This stays as a named entry point because
    // callers ask for a title, not because a title needs different handling.
    text(locale, id).into_owned()
}

/// Whether the given locale is written right to left.
///
/// This is the single place the app decides that, so the layout mirrors below
/// can all be gated on one answer instead of testing language codes by hand.
pub fn is_rtl(locale: &LanguageIdentifier) -> bool {
    locale.character_direction() == unic_langid::CharacterDirection::RTL
}

/// Arabic-script code points. A run of anything else inside a translated
/// string is what the shaper can strand at the wrong end of the line.
fn is_arabic(c: char) -> bool {
    matches!(c as u32,
        0x0600..=0x06FF | 0x0750..=0x077F | 0x08A0..=0x08FF |
        0xFB50..=0xFDFF | 0xFE70..=0xFEFF)
}

fn has_latin(s: &str) -> bool {
    s.chars().any(|c| c.is_ascii_alphanumeric())
}

/// Wrap the parts of a right-to-left string that are not Arabic in bidi
/// isolates (U+2068 FSI, U+2069 PDI).
///
/// epaint lays out one text buffer with one direction guess, so a Latin run
/// inside an Arabic string gets stranded at the wrong end and a parenthesised
/// group is torn apart: "مرتفع (مثل GPU)" came out as "( مثل ) مرتفع GPU".
/// An isolate marks the run as self-contained, and unicode-bidi (which does the
/// reordering here) keeps it in one piece and in place. Parentheses go inside
/// the isolate with their contents so the pair is never split.
///
/// Strings that are all one direction are returned untouched.
fn isolate_latin_runs(text: Cow<'static, str>) -> Cow<'static, str> {
    let s = text.as_ref();
    if !s.chars().any(is_arabic) || !has_latin(s) {
        return text;
    }

    let chars: Vec<char> = s.chars().collect();
    let mut out = String::with_capacity(s.len() + 8);
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == '(' {
            // A parenthetical that carries Latin text is isolated whole.
            if let Some(end) = (i + 1..chars.len()).find(|&j| chars[j] == ')') {
                let group: String = chars[i..=end].iter().collect();
                if has_latin(&group) {
                    out.push('\u{2068}');
                    out.push_str(&group);
                    out.push('\u{2069}');
                    i = end + 1;
                    continue;
                }
            }
            out.push(c);
            i += 1;
            continue;
        }
        if c.is_ascii_alphanumeric() {
            let start = i;
            while i < chars.len()
                && (chars[i].is_ascii_alphanumeric() || matches!(chars[i], '.' | '_' | '-'))
            {
                i += 1;
            }
            out.push('\u{2068}');
            out.extend(&chars[start..i]);
            out.push('\u{2069}');
            continue;
        }
        out.push(c);
        i += 1;
    }
    Cow::Owned(out)
}

pub fn text<'a>(locale: &LanguageIdentifier, id: &'a str) -> Cow<'a, str> {
    let text = TEXTS
        .try_lookup(locale, id)
        .map(Cow::Owned)
        .unwrap_or_else(|| {
            tracing::error!("Unknown desktop text id '{id}'");
            Cow::Owned(id.to_string())
        });
    let text = isolate_latin_runs(text);
    reorder_bidi(locale, text)
}

pub fn optional_text(locale: &LanguageIdentifier, id: &str) -> Option<String> {
    TEXTS
        .lookup_single_language::<&str>(locale, id, None)
        .inspect_err(|e| tracing::trace!("Error looking up text: {e}"))
        .ok()
        // The same ordering every other label gets: this returns text that is
        // drawn, so it has to be in visual order like the rest.
        .map(|s| isolate_latin_runs(Cow::Owned(s)))
        .map(|s| reorder_bidi(locale, s).into_owned())
}

pub fn available_languages() -> Vec<&'static LanguageIdentifier> {
    let mut result: Vec<_> = TEXTS.locales().collect();
    result.sort();
    result
}

pub fn text_with_args(
    locale: &LanguageIdentifier,
    id: &'static str,
    args: &HashMap<Cow<'static, str>, FluentValue>,
) -> Cow<'static, str> {
    let text = TEXTS
        .try_lookup_with_args(locale, id, args)
        .map(Cow::Owned)
        .unwrap_or_else(|| {
            tracing::error!("Unknown desktop text id '{id}'");
            Cow::Borrowed(id)
        });
    // Same as text(): this string is drawn, so it needs the same ordering.
    let text = isolate_latin_runs(text);
    reorder_bidi(locale, text)
}

/// Put the words of a right-to-left run in the order the line reads.
///
/// The renderer lays a run out left to right, so the words have to be handed
/// over back to front. A bracketed group travels as one unit: reversing its
/// words one at a time would leave "(" glued to one word and ")" to another and
/// the pair would end up split across the line, which is how
/// "للقراءة فقط (محدد من سطر الأوامر)" came out as
/// "الأوامر) سطر من (محدد فقط للقراءة". The brackets stay on the outside of the
/// group and its words are reversed inside them.
fn visual_word_order(part: &str) -> String {
    let mut units: Vec<Vec<&str>> = Vec::new();
    let mut open: Option<Vec<&str>> = None;
    for token in part.split_whitespace() {
        match open.as_mut() {
            Some(group) => {
                group.push(token);
                if token.ends_with(')') {
                    units.push(open.take().expect("group is open"));
                }
            }
            None if token.starts_with('(') && !token.ends_with(')') => open = Some(vec![token]),
            None => units.push(vec![token]),
        }
    }
    if let Some(group) = open {
        units.push(group);
    }
    units.reverse();

    let mut out = String::with_capacity(part.len() + 4);
    for unit in units {
        if !out.is_empty() {
            out.push(' ');
        }
        let bracketed = unit.len() > 1 || unit[0].starts_with('(');
        if bracketed {
            out.push('(');
        }
        let words: Vec<&str> = unit
            .iter()
            .map(|word| word.trim_matches(|c| c == '(' || c == ')'))
            .filter(|word| !word.is_empty())
            .collect();
        for (index, word) in words.iter().rev().enumerate() {
            if index > 0 {
                out.push(' ');
            }
            out.push_str(word);
        }
        if bracketed {
            out.push(')');
        }
    }
    out
}

/// One line built from several translated pieces.
///
/// The pieces are looked up without any ordering, joined in the order they
/// read, and the line is ordered once. Ordering each piece on its own and then
/// gluing them together puts the piece that belongs at the end of the line at
/// the start instead: "طريقة الإدخال" and "(تجريبي)" each came out right alone,
/// and the row that joins them drew the parenthesis at the far right.
pub fn line_text(locale: &LanguageIdentifier, ids: &[&'static str]) -> String {
    let logical = ids
        .iter()
        .map(|id| {
            TEXTS.try_lookup(locale, id).unwrap_or_else(|| {
                tracing::error!("Unknown desktop text id '{id}'");
                (*id).to_string()
            })
        })
        .collect::<Vec<_>>()
        .join(" ");
    let isolated = isolate_latin_runs(Cow::Owned(logical));
    reorder_bidi(locale, isolated).into_owned()
}

/// Reorder BiDi text so that RTL text runs are reversed.
/// The default direction is based on the locale.
///
/// TODO This is stupid, but it at least allows people to read RTL languages
///   somewhat correctly. Remove it when egui starts supporting RTL scripts.
fn reorder_bidi(locale: &LanguageIdentifier, text: Cow<'static, str>) -> Cow<'static, str> {
    let level = if locale.character_direction() == unic_langid::CharacterDirection::RTL {
        unicode_bidi::Level::rtl()
    } else {
        unicode_bidi::Level::ltr()
    };

    let bidi_info = unicode_bidi::BidiInfo::new(&text, Some(level));
    if !unicode_bidi::level::has_rtl(&bidi_info.levels) {
        // Fast path: no RTL text = no reordering
        return text;
    }

    // At this point we know something has to be reversed.
    let mut reordered_text = String::with_capacity(text.len());
    for para in &bidi_info.paragraphs {
        let (levels, runs) = bidi_info.visual_runs(para, para.range.clone());
        // Runs are emitted in visual order, but each run keeps its logical
        // character order: the shaper (harfrust, via epaint) applies the Arabic
        // joining rules and returns glyphs in visual order itself. Reversing
        // the characters here would shape the reversed string.
        //
        // A run carries the whitespace on its own side, so emitting the runs in
        // visual order drags that whitespace to the wrong end and welds the
        // words together ("التنقيحأدوات"). Trim each run and put one space
        // between runs instead, except where that space would land inside a
        // bracket: "(مثل GPU)" must not become "( مثل GPU )".
        for run in &runs {
            let part = text[run.clone()].trim();
            if part.is_empty() {
                continue;
            }
            // A right-to-left run that holds several words still comes out in
            // logical order, because epaint lays a run out left to right and
            // the run is the unit it reorders. The words therefore have to be
            // handed over in the order the line reads, or every multi-word
            // Arabic label shows its words back to front. A run that carries an
            // isolate is left alone: isolate_latin_runs built it and it already
            // has its own order. So is a run whose brackets do not pair up
            // inside it, which happens when a parenthetical spans two runs.
            let balanced = part.matches('(').count() == part.matches(')').count();
            let reversed;
            let part = if levels.get(run.start).is_some_and(|level| level.is_rtl())
                && !part.contains('\u{2068}')
                && !part.contains('\u{2069}')
                && balanced
            {
                reversed = visual_word_order(part);
                reversed.as_str()
            } else {
                part
            };
            // Never put a space between a bracket and the Latin run it holds:
            // in visual order the closing bracket comes before its contents,
            // so "(مثل GPU)" would otherwise come out as "( مثل GPU )".
            let bracket_before_latin = reordered_text.ends_with(')')
                && part.starts_with(|c: char| c.is_ascii_alphanumeric());
            let latin_before_bracket = reordered_text
                .ends_with(|c: char| c.is_ascii_alphanumeric())
                && part.starts_with('(');
            let needs_space =
                !reordered_text.is_empty() && !bracket_before_latin && !latin_before_bracket;
            if needs_space {
                reordered_text.push(' ');
            }
            reordered_text.push_str(part);
        }
    }

    if level.is_rtl() {
        return widen_arabic_word_gaps(&reordered_text).into();
    }

    reordered_text.into()
}

/// Whether the character belongs to an Arabic script block.
fn is_arabic_letter(c: char) -> bool {
    matches!(
        c as u32,
        0x0600..=0x06FF | 0x0750..=0x077F | 0x08A0..=0x08FF | 0xFB50..=0xFDFF | 0xFE70..=0xFEFF
    )
}

/// Open the word gap between two Arabic words.
///
/// Arabic letterforms fill the em box, so the stock space advance (4 px at the
/// UI font size) reads as no gap at all next to letter gaps of 1-3 px and two
/// words come out welded. Only a space with Arabic letters on both sides is
/// widened: a space inside a Latin fragment of an Arabic string, or one that is
/// already part of a run of spaces, is left exactly as it is.
fn widen_arabic_word_gaps(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut widened = String::with_capacity(text.len() + 8);
    for (index, &character) in chars.iter().enumerate() {
        widened.push(character);
        if character != ' ' {
            continue;
        }
        let previous = index.checked_sub(1).and_then(|i| chars.get(i)).copied();
        let next = chars.get(index + 1).copied();
        // Leave a space that already belongs to a run of two or more alone.
        if previous == Some(' ') || next == Some(' ') {
            continue;
        }
        if let (Some(previous), Some(next)) = (previous, next)
            && is_arabic_letter(previous)
            && is_arabic_letter(next)
        {
            // Two more spaces on top of the one already emitted: the measured
            // gap comes out at 9-10 px, wide enough to read as a word break
            // next to the 1-2 px letter gaps inside a word. The menu bar uses
            // the same order of gap between two menus, so the bar reads as one
            // even strip: Ali asked for the same space after every word and
            // between every item.
            widened.push_str("  ");
        }
    }
    widened
}

/// Mirror the given character.
///
/// It's used as a very simple alternative to glyph mirroring, which we do not
/// support yet and allows basic characters to be rendered properly in RTL.
#[allow(dead_code)]
fn mirror_char(c: char) -> char {
    match c {
        '(' => ')',
        ')' => '(',
        '[' => ']',
        ']' => '[',
        '{' => '}',
        '}' => '{',
        '<' => '>',
        '>' => '<',
        _ => c,
    }
}

pub enum LocalizableText {
    NonLocalizedText(Cow<'static, str>),
    LocalizedText(&'static str),
}

impl LocalizableText {
    pub fn localize(&self, locale: &LanguageIdentifier) -> Cow<'_, str> {
        match self {
            LocalizableText::NonLocalizedText(Cow::Borrowed(text)) => Cow::Borrowed(text),
            LocalizableText::NonLocalizedText(Cow::Owned(text)) => Cow::Borrowed(text),
            LocalizableText::LocalizedText(id) => text(locale, id),
        }
    }
}
#[cfg(test)]
mod word_gap_tests {
    use super::widen_arabic_word_gaps;

    #[test]
    fn arabic_word_gap_is_widened() {
        assert_eq!(widen_arabic_word_gaps("أدوات التنقيح"), "أدوات   التنقيح");
    }

    #[test]
    fn latin_list_is_untouched() {
        let list = "default, external_video, fontconfig, freetype, lzma";
        assert_eq!(widen_arabic_word_gaps(list), list);
    }

    #[test]
    fn mixed_and_paths_are_untouched() {
        for text in [
            "الإعدادات C:\\Users\\Ali",
            "/home/ali/My Documents/رُفر.swf",
            "الإصدار 0.8.0",
        ] {
            assert_eq!(widen_arabic_word_gaps(text), text);
        }
    }

    #[test]
    fn existing_double_space_stays_double() {
        assert_eq!(widen_arabic_word_gaps("أدوات  التنقيح"), "أدوات  التنقيح");
    }
}
