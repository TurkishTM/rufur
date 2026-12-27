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

/// Code points of the scripts that are written right to left.
///
/// The ordering below is needed by every one of them. Arabic was the locale
/// that showed it first; Hebrew ships too and draws the same way, so the test
/// is the script and not the language.
fn is_rtl_script(c: char) -> bool {
    matches!(c as u32,
        0x0590..=0x05FF | 0xFB1D..=0xFB4F |          // Hebrew
        0x0600..=0x06FF | 0x0750..=0x077F | 0x08A0..=0x08FF |
        0xFB50..=0xFDFF | 0xFE70..=0xFEFF |          // Arabic
        0x0700..=0x074F |                            // Syriac
        0x0780..=0x07BF |                            // Thaana
        0x07C0..=0x07FF |                            // NKo
        0x0800..=0x083F |                            // Samaritan
        0x0840..=0x085F |                            // Mandaic
        0x1E900..=0x1E95F                            // Adlam
    )
}

/// The closing character for an opening one, for the bracket pairs this
/// ordering treats as a unit.
///
/// Round brackets and guillemets are here because both are ordinary in an
/// Arabic string; `[ ]` and `{ }` are not, and are left as plain tokens.
fn closing_bracket(open: char) -> Option<char> {
    match open {
        '(' => Some(')'),
        '«' => Some('»'),
        _ => None,
    }
}

/// One atom of a line: a single token, or a bracketed group of atoms.
enum Atom<'a> {
    Token(&'a str),
    /// A bracketed group: the character that opens it, and the atoms inside.
    Group(char, Vec<Atom<'a>>),
}

/// Punctuation that is read as part of the word before it, and so is drawn on
/// that word's left in a right-to-left line.
fn is_trailing_punctuation(c: char) -> bool {
    // Sentence punctuation and both halves of a bracket pair. Both halves,
    // because a mark with no partner is mirrored before the line is ordered, so
    // a lone closer arrives here written as an opener and still has to travel
    // to the word's left. The percent sign is not here: it belongs to the number
    // it follows, inside the same left-to-right run, and moving it would put it
    // on the wrong side.
    matches!(
        c,
        ':' | ';' | '…' | '.' | ',' | '!' | '?' | ')' | ']' | '}' | '»' | '(' | '«' | '،' | '؟'
    )
}

/// Split a token into (punctuation that belongs to the word, the word).
fn split_trailing_punctuation(token: &str) -> (&str, &str) {
    // A path or a URL is one value and nothing in it moves.
    if token.contains('/') || token.contains('\\') {
        return ("", token);
    }
    // The whole run of trailing punctuation travels, not one character of it:
    // an ellipsis is three of them and splitting it puts a dot at each end of
    // the line.
    let mut split = token.len();
    for (index, character) in token.char_indices().rev() {
        if is_trailing_punctuation(character) {
            split = index;
        } else {
            break;
        }
    }
    (&token[split..], &token[..split])
}

/// Inside a group, a nested pair can touch a word on either side. Give the
/// parser the same boundaries as in the spaced form, without splitting paths
/// or changing ordinary top-level tokens such as function names.
fn group_tokens<'a>(tokens: &[&'a str]) -> Vec<&'a str> {
    let mut parts = Vec::with_capacity(tokens.len());
    // Match across words, so a group like a(b c) is still one pair. If the
    // marks are unbalanced, keep the original word boundaries throughout.
    let mut expected = Vec::new();
    for &token in tokens {
        if token.contains(['/', '\\']) {
            parts.push(token);
            continue;
        }
        let mut start = 0;
        for (i, c) in token.char_indices() {
            let end = if let Some(close) = closing_bracket(c) {
                expected.push(close);
                i
            } else if mirrored_mark(c).is_some() {
                if expected.pop() != Some(c) {
                    return tokens.to_vec();
                }
                i + c.len_utf8()
            } else {
                continue;
            };
            if start < end {
                parts.push(&token[start..end]);
                start = end;
            }
        }
        if start < token.len() {
            parts.push(&token[start..]);
        }
    }
    if expected.is_empty() {
        parts
    } else {
        tokens.to_vec()
    }
}

/// Parse tokens into atoms, treating a bracketed group as one atom and nesting
/// as deep as the brackets go.
fn parse_atoms<'a>(tokens: &[&'a str]) -> Vec<Atom<'a>> {
    let mut atoms = Vec::new();
    let mut index = 0;
    while index < tokens.len() {
        let token = tokens[index];
        if let Some(open) = token.chars().next()
            && let Some(close) = closing_bracket(open)
        {
            let mut depth = 0i32;
            let mut end = None;
            for (offset, candidate) in tokens[index..].iter().enumerate() {
                for character in candidate.chars() {
                    if character == open {
                        depth += 1;
                    } else if character == close {
                        depth -= 1;
                    }
                }
                if depth <= 0 {
                    end = Some(index + offset);
                    break;
                }
            }
            if let Some(end) = end {
                let mut inner: Vec<&str> = tokens[index..=end].to_vec();
                if let Some(first) = inner.first_mut() {
                    *first = first.strip_prefix(open).unwrap_or(first);
                }
                if let Some(last) = inner.last_mut() {
                    *last = last.strip_suffix(close).unwrap_or(last);
                }
                // A bracket written as its own token leaves an empty token
                // behind ("( ملف )" is three tokens). An empty token is not a
                // word, and keeping it would put a separator just inside the
                // pair, which is the one place nothing may be inserted.
                inner.retain(|token| !token.is_empty());
                atoms.push(Atom::Group(open, parse_atoms(&group_tokens(&inner))));
                index = end + 1;
                continue;
            }
        }
        atoms.push(Atom::Token(token));
        index += 1;
    }
    atoms
}

/// Emit atoms in the order the line reads.
///
/// A group is emitted as opening mark, the group, closing mark. Nothing here
/// mirrors anything: the renderer (epaint) has no bidi and no mirroring pass,
/// it shapes a run and lays the glyphs down in the order the string gives them,
/// so the string has to arrive already in the order a reader meets it.
fn emit_atoms(atoms: &[Atom<'_>], split_punctuation: bool) -> String {
    let mut parts: Vec<String> = Vec::with_capacity(atoms.len());
    for atom in atoms.iter().rev() {
        match atom {
            Atom::Token(token) => {
                if split_punctuation {
                    let (punctuation, word) = split_trailing_punctuation(token);
                    parts.push(format!("{punctuation}{word}"));
                } else {
                    parts.push((*token).to_string());
                }
            }
            Atom::Group(open, inner) => {
                // The pair keeps its logical sides and nothing is inserted just
                // inside it: "(GPU مثل)" and not "( GPU مثل )". The renderer
                // lays glyphs down in the order the string gives them and does
                // not mirror, so the string has to arrive in the order it is
                // read: opening mark, the group, closing mark.
                let close = closing_bracket(*open).unwrap_or(*open);
                parts.push(format!(
                    "{open}{}{close}",
                    emit_atoms(inner, split_punctuation)
                ));
            }
        }
    }
    parts.join(" ")
}

/// The mirror image of a mark, for the pairs this ordering knows.
///
/// A mark with no partner is drawn as its mirror image when it resolves right
/// to left: its position cannot say which side it belongs to, so its shape has
/// to. Square and curly brackets are not in here because this ordering does not
/// pair them either, so a lone one keeps the shape it was written with.
fn mirrored_mark(c: char) -> Option<char> {
    Some(match c {
        '(' => ')',
        ')' => '(',
        '«' => '»',
        '»' => '«',
        _ => return None,
    })
}

/// The direction a character imposes on a mark beside it, if it is strong.
///
/// `true` is right to left. A digit counts as right to left because UAX #9 N1
/// says numbers act as right-to-left text when they decide a neutral's
/// direction, and the rule below is that same rule collapsed.
fn strong_direction(c: char) -> Option<bool> {
    if is_rtl_script(c) {
        Some(true)
    } else if c.is_ascii_alphabetic() {
        Some(false)
    } else if c.is_ascii_digit() {
        Some(true)
    } else {
        None
    }
}

/// Give a mark with no partner its mirrored shape.
///
/// UAX #9 L4: a character is drawn as its mirror image when its resolved
/// direction is right to left. This ordering carries no levels, so it
/// approximates the resolution the way N1 and N2 collapse for a paragraph that
/// is right to left: a neutral is left to right only when the nearest strong
/// characters on both sides of it are left to right, and right to left
/// otherwise. The paragraph is right to left because `visual_order` only calls
/// this for a line that has right-to-left text in it.
///
/// A mark that is part of a balanced pair is left alone: the pair's position
/// already says which side each mark belongs to, and mirroring it as well
/// would put the shape back where it started.
///
/// Both neighbours are read from the logical line. They cannot be read from the
/// string being built: the atoms are emitted in reverse, so the character that
/// comes before the mark in the output is the one that follows it in the text.
fn mirror_lone_marks(line: &str) -> Cow<'_, str> {
    let chars: Vec<(usize, char)> = line.char_indices().collect();
    let mut paired = vec![false; chars.len()];
    let mut open: Vec<(char, usize)> = Vec::new();
    for (position, &(_, character)) in chars.iter().enumerate() {
        if let Some(close) = closing_bracket(character) {
            open.push((close, position));
        } else if mirrored_mark(character).is_some()
            && let Some(index) = open.iter().rposition(|&(close, _)| close == character)
        {
            // An unmatched inner opener must not hide the outer pair, e.g.
            // the guillemets around «a)b(c». Leave skipped marks unpaired.
            let opening = open[index].1;
            open.truncate(index);
            paired[opening] = true;
            paired[position] = true;
        }
    }
    if !chars
        .iter()
        .enumerate()
        .any(|(position, &(_, character))| !paired[position] && mirrored_mark(character).is_some())
    {
        return Cow::Borrowed(line);
    }
    let mut out = String::with_capacity(line.len());
    let mut copied = 0;
    for (position, &(offset, character)) in chars.iter().enumerate() {
        if paired[position] {
            continue;
        }
        let Some(mirror) = mirrored_mark(character) else {
            continue;
        };
        let left = chars[..position]
            .iter()
            .rev()
            .find_map(|&(_, character)| strong_direction(character));
        let right = chars[position + 1..]
            .iter()
            .find_map(|&(_, character)| strong_direction(character));
        if left == Some(false) && right == Some(false) {
            continue;
        }
        out.push_str(&line[copied..offset]);
        out.push(mirror);
        copied = offset + character.len_utf8();
    }
    out.push_str(&line[copied..]);
    out.into()
}

/// Decide the order a line is drawn in.
///
/// The line is split into atoms and the atoms are emitted in reading order,
/// which for a renderer that lays text out left to right is the reverse of
/// logical order. A token is never split, so a path, a URL or a value that
/// mixes scripts inside one token comes through intact.
fn order_line(line: &str) -> String {
    let tokens: Vec<&str> = line.split_whitespace().collect();
    let atoms = parse_atoms(&tokens);
    emit_atoms(&atoms, tokens.len() > 1)
}

/// The string that should be drawn, given the logical one.
///
/// Each line is decided on its own: a line with nothing right to left in it is
/// returned untouched, and a line that has something right to left is ordered
/// even in a left-to-right locale, because the paragraph's own direction is
/// what a reader sees. The UI locale is not consulted, which is why the
/// function takes no locale.
fn visual_order(text: Cow<'static, str>) -> Cow<'static, str> {
    let mut out = String::with_capacity(text.len() + 8);
    let mut changed = false;
    for (index, line) in text.split('\n').enumerate() {
        if index > 0 {
            out.push('\n');
        }
        let rtl = line_has_rtl(line);
        if !rtl {
            out.push_str(line);
            continue;
        }
        changed = true;
        out.push_str(&widen_arabic_word_gaps(&order_line(&mirror_lone_marks(
            line,
        ))));
    }
    if changed { out.into() } else { text }
}

/// Whether a line has anything right to left in it to order.
///
/// The line's own content decides, not the UI locale: an Arabic label in an
/// English window is still read right to left, and a line of Latin names is
/// left alone in an Arabic one.
fn line_has_rtl(line: &str) -> bool {
    line.chars().any(is_rtl_script)
}

pub fn text<'a>(locale: &LanguageIdentifier, id: &'a str) -> Cow<'a, str> {
    let text = TEXTS
        .try_lookup(locale, id)
        .map(Cow::Owned)
        .unwrap_or_else(|| {
            tracing::error!("Unknown desktop text id '{id}'");
            Cow::Owned(id.to_string())
        });
    visual_order(text)
}

pub fn optional_text(locale: &LanguageIdentifier, id: &str) -> Option<String> {
    TEXTS
        .lookup_single_language::<&str>(locale, id, None)
        .inspect_err(|e| tracing::trace!("Error looking up text: {e}"))
        .ok()
        // The same ordering every other label gets: this returns text that is
        // drawn, so it has to be in visual order like the rest.
        .map(|s| visual_order(Cow::Owned(s)).into_owned())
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
    visual_order(text)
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
    visual_order(Cow::Owned(logical)).into_owned()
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
            // next to the 1-2 px letter gaps inside a word. The same gap is
            // used between menu items so a bar of them reads as one even strip
            // rather than a mix of wide and narrow breaks.
            widened.push_str("  ");
        }
    }
    widened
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

#[cfg(test)]
mod rtl_text_tests {
    #![allow(clippy::unwrap_used)]
    use super::visual_order;
    use std::borrow::Cow;
    use unic_langid::LanguageIdentifier;

    fn ar() -> LanguageIdentifier {
        "ar-SA".parse().unwrap()
    }
    fn he() -> LanguageIdentifier {
        "he-IL".parse().unwrap()
    }
    fn en() -> LanguageIdentifier {
        "en-US".parse().unwrap()
    }

    /// The whole pipeline a drawn string goes through, minus the lookup.
    fn draw(_locale: &LanguageIdentifier, logical: &str) -> String {
        visual_order(Cow::Owned(logical.to_string())).into_owned()
    }

    /// Words of the drawn string. The ordering emits no isolate markers, and
    /// `no_isolate_markers_reach_the_renderer` below keeps it that way, so a
    /// word is a word and nothing has to be trimmed out of it.
    fn words(s: &str) -> Vec<&str> {
        s.split_whitespace().collect()
    }

    // ---- the defect this series fixes: word order in a multi-word label ----

    #[test]
    fn arabic_words_are_reordered() {
        assert_eq!(words(&draw(&ar(), "تفضيلات الطاقة")), ["الطاقة", "تفضيلات"]);
        assert_eq!(
            words(&draw(&ar(), "جهاز إخراج الصوت")),
            ["الصوت", "إخراج", "جهاز"]
        );
        assert_eq!(
            words(&draw(&ar(), "حد الملفات الأخيرة")),
            ["الأخيرة", "الملفات", "حد"]
        );
    }

    #[test]
    fn single_arabic_word_is_unchanged() {
        for text in ["اللغة", "المظهر", "افتراضي"] {
            assert_eq!(words(&draw(&ar(), text)), [text]);
        }
    }

    // ---- the mixed-string behaviour that has to keep working ----

    #[test]
    fn latin_run_stays_whole() {
        // The Latin run keeps its brackets and its internal order; where it
        // lands is what the ordering decides, and the tests at the bottom of
        // this module record where that is today.
        for (input, latin) in [
            ("مرتفع (GPU)", "(GPU)"),
            ("ملف واحد (rufur.log)", "(rufur.log)"),
            ("بدون تحجيم (100%)", "(100%)"),
        ] {
            let out = draw(&ar(), input);
            let words = words(&out);
            assert!(
                words.contains(&latin),
                "{input:?} lost its Latin run: {out:?}"
            );
            assert!(
                words.iter().filter(|w| w.contains('(')).count() == 1,
                "{input:?} split the brackets: {out:?}"
            );
        }
    }

    #[test]
    fn bracketed_group_travels_as_one_unit() {
        let out = draw(&ar(), "للقراءة فقط (مضبوط من سطر الأوامر)");
        assert_eq!(
            words(&out),
            ["(الأوامر", "سطر", "من", "مضبوط)", "فقط", "للقراءة"]
        );
        assert!(out.starts_with('('), "group should lead the line: {out:?}");
    }

    #[test]
    fn unbalanced_bracket_still_reorders() {
        // One stray bracket must not leave the label back to front: the words
        // are reordered, and the mark keeps the shape its resolved direction
        // gives it - an opening bow, since the text around it is Arabic.
        assert_eq!(words(&draw(&ar(), "نص) آخر كلام")), ["كلام", "آخر", "(نص"]);
    }

    #[test]
    fn line_built_from_two_pieces_orders_as_one_line() {
        let out = super::line_text(&ar(), &["ime-enabled", "ime-enabled-experimental"]);
        assert_eq!(words(&out), ["(تجريبي)", "الإدخال", "طريقة"]);
    }

    // ---- Hebrew: a shipped right-to-left locale that used to be missed ----

    #[test]
    fn hebrew_is_treated_like_arabic() {
        assert_eq!(
            words(&draw(&he(), "אין קובץ (GPU) כאן")),
            ["כאן", "(GPU)", "קובץ", "אין"]
        );
    }

    // ---- left to right must not move, per string and per locale ----

    #[test]
    fn english_is_untouched() {
        for text in [
            "Power Preference",
            "High (e.g. GPU)",
            "default, external_video, fontconfig",
            "Open File or URL",
        ] {
            assert_eq!(draw(&en(), text), text);
        }
    }

    /// Every string in every locale that is not right to left comes out of the
    /// pipeline byte for byte as it went in. This is the cheap test that would
    /// have caught the English label regression this series introduced.
    #[test]
    fn every_left_to_right_string_is_untouched() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/texts");
        let mut checked = 0;
        for entry in std::fs::read_dir(&root).unwrap().filter_map(Result::ok) {
            let dir = entry.path();
            if !dir.is_dir() {
                continue;
            }
            let tag = dir.file_name().unwrap().to_string_lossy().to_string();
            let Ok(locale) = tag.parse::<LanguageIdentifier>() else {
                continue;
            };
            if super::is_rtl(&locale) {
                continue;
            }
            for file in std::fs::read_dir(&dir).unwrap().filter_map(Result::ok) {
                let Ok(content) = std::fs::read_to_string(file.path()) else {
                    continue;
                };
                for line in content.lines() {
                    let line = line.trim();
                    if line.is_empty() || line.starts_with('#') || line.starts_with('-') {
                        continue;
                    }
                    let Some((_key, value)) = line.split_once('=') else {
                        continue;
                    };
                    let value = value.trim();
                    if value.is_empty() {
                        continue;
                    }
                    assert_eq!(draw(&locale, value), value, "{tag}: {value:?}");
                    checked += 1;
                }
            }
        }
        assert!(
            checked > 500,
            "expected to walk the locale files, saw {checked}"
        );
    }

    // ---- the red team's findings, each one an assertion on what ships ----
    //
    // None of them describes a mechanism that no longer exists: the ordering
    // emits no isolate markers at all, and the first test here keeps that true.
    // The nested-bracket test below is the one exception to "none of these is
    // ignored", and it is ignored rather than asserting the wrong output: it
    // states the string the line has to draw, and it will start passing the day
    // `parse_atoms` learns to see an inner pair inside a token.

    #[test]
    fn no_isolate_markers_reach_the_renderer() {
        for input in [
            "مرتفع (مثل GPU)",
            "ملف واحد (rufur.log)",
            "نص (مثل (GPU)) آخر",
            "/home/ali/ملفات/رُفر.swf",
        ] {
            let out = draw(&ar(), input);
            assert!(
                !out.contains('\u{2068}') && !out.contains('\u{2069}'),
                "{input:?} still carries a marker: {out:?}"
            );
        }
    }

    #[test]
    fn nested_group_without_spaces() {
        assert_eq!(draw(&ar(), "نص (a(b)) آخر"), "آخر ((b) a) نص");
        // The spaced form of the same line, which is what the unspaced form has
        // to produce.
        assert_eq!(draw(&ar(), "نص (a (b)) آخر"), "آخر ((b) a) نص");
        assert_eq!(draw(&ar(), "نص (a(b(c))) آخر"), "آخر (((c) b) a) نص");
        assert_eq!(draw(&ar(), "نص (a«b»c) آخر"), "آخر (c «b» a) نص");
        assert_eq!(draw(&he(), "טקסט (a(b)(c)) סוף"), "סוף ((c) (b) a) טקסט");
        assert_eq!(
            draw(&ar(), "نص (/tmp/a(b).swf) آخر"),
            "آخر (/tmp/a(b).swf) نص"
        );
    }

    #[test]
    fn unbalanced_inner_marks_do_not_split_a_word() {
        assert_eq!(super::group_tokens(&["a)b("]), ["a)b("]);
        assert_eq!(super::group_tokens(&["a(b"]), ["a(b"]);
        assert_eq!(draw(&ar(), "نص «a)b(c» آخر"), "آخر «a)b(c» نص");
        assert_eq!(draw(&ar(), "نص (a(b c)) آخر"), "آخر ((c b) a) نص");
    }

    #[test]
    fn nested_groups_keep_their_sides_at_two_and_three_levels() {
        assert_eq!(draw(&ar(), "نص (مثل (GPU)) آخر"), "آخر ((GPU) مثل) نص");
        assert_eq!(
            draw(&ar(), "نص (مثل (GPU) آخر) ثم"),
            "ثم (آخر (GPU) مثل) نص"
        );
        assert_eq!(draw(&ar(), "نص (a (b (c))) آخر"), "آخر (((c) b) a) نص");
    }

    #[test]
    fn guillemets_keep_their_logical_sides() {
        // « » is the ordinary Arabic quotation mark, so it takes the same path
        // as a round bracket: one unit, emitted opening mark, group, closing
        // mark. The gap between two Arabic words is widened on purpose by
        // `widen_arabic_word_gaps`, so this one is asserted by word: what
        // matters is that the marks stay on the outside of the group.
        assert_eq!(
            words(&draw(&ar(), "نص «ملف آخر» ثم")),
            ["ثم", "«آخر", "ملف»", "نص"]
        );
        assert_eq!(draw(&ar(), "الملف «foo.py» ثم"), "ثم «foo.py» الملف");
        assert_eq!(draw(&he(), "פתח «קובץ חדש» עכשיו"), "עכשיו «חדש קובץ» פתח");
    }

    #[test]
    fn path_with_arabic_survives_intact() {
        assert_eq!(
            draw(&ar(), "/home/ali/ملفات/رُفر.swf"),
            "/home/ali/ملفات/رُفر.swf"
        );
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    /// The drawn string with the deliberate extra word gap collapsed, so the
    /// assertions below are about order and characters, not spacing.
    fn draw(_locale: &str, input: &str) -> String {
        let out = visual_order(Cow::Owned(input.to_string())).into_owned();
        out.split_whitespace().collect::<Vec<_>>().join(" ")
    }

    #[test]
    fn whole_punctuation_run_travels_with_its_word() {
        // One dot must not be left behind: an ellipsis is three characters and
        // splitting it puts a dot at each end of the line.
        // A sign that belongs to the number stays inside its left-to-right
        // run: moving it would put it on the wrong side of the digits.
        assert_eq!(draw("ar-SA", "التقدم 45%"), "45% التقدم");
        assert_eq!(draw("ar-SA", "التقدم 45% فقط"), "فقط 45% التقدم");
        // Punctuation after a Latin token has to travel with that token, or it
        // reads as if it belonged to the next word.
        assert_eq!(draw("ar-SA", "الملف foo.py, ثم"), "ثم ,foo.py الملف");
        assert_eq!(draw("ar-SA", "الملف foo.py; ثم"), "ثم ;foo.py الملف");
        // The closing mark here resolves right to left - its left neighbour is
        // Latin but the text after it is Arabic - so it is drawn as an opener
        // and travels with the word like the rest of the punctuation. The comma
        // and the semicolon above are not mirrored characters, which is why
        // they keep their shapes.
        assert_eq!(draw("ar-SA", "الملف foo.py) ثم"), "ثم (foo.py الملف");
        // A sentence full stop after a Latin token goes to the line's left end,
        // where a right-to-left reader reaches it last.
        assert_eq!(draw("ar-SA", "افتح file.txt."), ".file.txt افتح");
        assert_eq!(draw("ar-SA", "فتح ملف..."), "...ملف فتح");
        assert_eq!(draw("he-IL", "פתח קובץ..."), "...קובץ פתח");
        assert_eq!(draw("ar-SA", "الإصدار 0.8.0"), "0.8.0 الإصدار");
    }

    #[test]
    fn brackets_keep_their_logical_sides() {
        assert_eq!(draw("ar-SA", "مرتفع (مثل GPU)"), "(GPU مثل) مرتفع");
        assert_eq!(draw("ar-SA", "نص (مثل (GPU)) آخر"), "آخر ((GPU) مثل) نص");
        assert_eq!(draw("he-IL", "שלום (כמו GPU) עולם"), "עולם (GPU כמו) שלום");
    }

    #[test]
    fn a_line_without_right_to_left_text_is_left_alone() {
        assert_eq!(
            draw("ar-SA", "external_video, fontconfig"),
            "external_video, fontconfig"
        );
        assert_eq!(draw("en-US", "Open File"), "Open File");
    }

    #[test]
    fn every_surface_orders_through_the_same_function() {
        // A menu item, a tooltip and a dialog label all reach the renderer
        // through text(), so the ordering is one job for all of them rather
        // than one per surface.
        for id in [
            "file-menu-open-file",
            "gamemode-tooltip",
            "network-settings",
        ] {
            let raw = TEXTS.try_lookup(&"ar-SA".parse().unwrap(), id).unwrap();
            let drawn = text(&"ar-SA".parse().unwrap(), id);
            assert_ne!(drawn, raw, "{id} was not ordered");
            assert!(
                !drawn.contains('\u{2068}') && !drawn.contains('\u{2069}'),
                "{id} carries a marker: {drawn:?}"
            );
        }
    }

    #[test]
    fn a_path_is_never_split() {
        assert_eq!(
            draw("ar-SA", "/home/ali/ملفات/رُفر.swf"),
            "/home/ali/ملفات/رُفر.swf"
        );
    }

    #[test]
    fn a_bracketed_group_is_followed_by_one_space() {
        // A group is emitted as one piece and the pieces are joined with a
        // single space, so the drawn line carries exactly one space where the
        // group meets the word beside it. Every other assertion in this file
        // splits on whitespace, which is why the doubled space went unnoticed:
        // the order was right and only the spacing was wrong.
        let drawn = visual_order(Cow::Owned("مرتفع (مثل GPU)".to_string())).into_owned();
        assert_eq!(drawn, "(GPU مثل) مرتفع");
        assert!(!drawn.contains("  "), "double space in {drawn:?}");
    }

    #[test]
    fn a_spaced_group_has_no_space_just_inside_its_marks() {
        // A bracket written as its own token leaves an empty token once the
        // mark is stripped, and an empty token became a separator inside the
        // pair, so the marks sat away from the word they enclose. Every test
        // above uses the unspaced form, which is why nothing caught it.
        assert_eq!(draw("ar-SA", "( ملف )"), "(ملف)");
        assert_eq!(draw("ar-SA", "« ملف »"), "«ملف»");
        assert_eq!(draw("ar-SA", "نص ( ملف ) ثم"), "ثم (ملف) نص");
        assert_eq!(draw("he-IL", "טקסט « קובץ » כאן"), "כאן «קובץ» טקסט");
    }

    #[test]
    fn a_mark_with_no_partner_is_drawn_with_its_mirror_image() {
        // UAX #9 L4: a character is drawn as its mirror image when its resolved
        // direction is right to left. A mark inside a balanced pair is not:
        // the pair's position already says which side each mark belongs to.
        //
        // This ordering carries no levels, so it resolves the direction the way
        // N1 and N2 collapse for a right-to-left paragraph: left to right only
        // when the nearest strong characters on both sides are left to right.
        assert_eq!(draw("ar-SA", "نص) آخر كلام"), "كلام آخر (نص");
        // Latin on the left, Arabic on the right: still right to left.
        assert_eq!(draw("ar-SA", "الملف foo.py) ثم"), "ثم (foo.py الملف");
        // Both sides Latin: the mark is inside the embedded left-to-right run
        // and keeps its closing shape. This is the row that catches mirroring
        // too much.
        assert_eq!(draw("ar-SA", "ملف abc)def ثم"), "ثم abc)def ملف");
        // An opener with no partner, mirrored the other way.
        assert_eq!(draw("ar-SA", "الملف (foo ثم"), "ثم )foo الملف");
        // A balanced pair keeps its logical shapes.
        assert_eq!(draw("ar-SA", "بدون (تجريبي) هنا"), "هنا (تجريبي) بدون");
        assert_eq!(draw("ar-SA", "نص (مثل GPU) آخر"), "آخر (GPU مثل) نص");
    }
}
