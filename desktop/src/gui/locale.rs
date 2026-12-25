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
    let localized = text(locale, id).into_owned();
    if !is_rtl(locale) {
        return localized;
    }
    let mut words: Vec<&str> = localized.split_whitespace().collect();
    words.reverse();
    words.join(" ")
}

/// Whether the given locale is written right to left.
///
/// This is the single place the app decides that, so the layout mirrors below
/// can all be gated on one answer instead of testing language codes by hand.
pub fn is_rtl(locale: &LanguageIdentifier) -> bool {
    locale.character_direction() == unic_langid::CharacterDirection::RTL
}

pub fn text<'a>(locale: &LanguageIdentifier, id: &'a str) -> Cow<'a, str> {
    let text = TEXTS
        .try_lookup(locale, id)
        .map(Cow::Owned)
        .unwrap_or_else(|| {
            tracing::error!("Unknown desktop text id '{id}'");
            Cow::Owned(id.to_string())
        });
    reorder_bidi(locale, text)
}

pub fn optional_text(locale: &LanguageIdentifier, id: &str) -> Option<String> {
    TEXTS
        .lookup_single_language::<&str>(locale, id, None)
        .inspect_err(|e| tracing::trace!("Error looking up text: {e}"))
        .ok()
        .map(|s| s)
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
    text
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
        // between runs instead.
        let parts: Vec<&str> = runs.iter().map(|run| text[run.clone()].trim()).collect();
        reordered_text.push_str(&parts.join(" "));
    }

    if level.is_rtl() {
        // Arabic letterforms fill the em box, so the stock space advance (4 px
        // at the UI font size) reads as no gap at all next to letter gaps of
        // 1-3 px. Use a double space: both are real, breakable spaces, so
        // wrapping still works, and the gap comes out at 8 px, which is wider
        // than the widest letter gap by a clear margin.
        return reordered_text.replace(' ', "  ").into();
    }

    reordered_text.into()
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
