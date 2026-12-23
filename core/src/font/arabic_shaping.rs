//! Contextual shaping for Arabic text.
//!
//! A classic text field draws the glyph of every character it is given, so an
//! Arabic letter is drawn in the isolated form the font maps it to and a word
//! comes out as a row of unconnected shapes. This module answers, for a string,
//! what each position draws instead: the presentation form its neighbours call
//! for, a ligature where two letters make one shape, or nothing at all where the
//! character carries no ink.
//!
//! The joining type of a letter is not a table of its own here; it follows from
//! the presentation forms the letter has. A letter with an initial or a medial
//! form joins on both sides, a letter with only an isolated and a final form
//! joins on its right side only, and a letter with no forms joins to nothing.
//! That is the contextual-form rule, and it keeps one table instead of two that
//! can disagree.
//!
//! The forms are the Unicode presentation forms, so a font that carries them
//! draws the right shapes; a font that does not falls back the same way it does
//! for any other missing glyph.

use crate::string::WStr;

/// The character each position of `text` draws, in text order.
///
/// `None` means the character keeps its place in the text but draws nothing: a
/// joining or direction control, or the alef of a lam + alef ligature, which
/// the lam has taken over.
pub fn shape(text: &WStr) -> Vec<Option<char>> {
    let chars: Vec<char> = text
        .chars()
        .map(|c| c.unwrap_or(char::REPLACEMENT_CHARACTER))
        .collect();

    shape_chars(&chars)
}

/// [`shape`] over characters rather than a [`WStr`].
pub fn shape_chars(chars: &[char]) -> Vec<Option<char>> {
    let joining: Vec<JoiningType> = chars.iter().map(|&c| joining_type(c)).collect();
    let mut glyphs: Vec<Option<char>> = chars
        .iter()
        .map(|&c| (!draws_nothing(c)).then_some(c))
        .collect();

    let mut index = 0;
    while index < chars.len() {
        let Some(forms) = forms(chars[index]) else {
            index += 1;
            continue;
        };

        // A letter only takes a joined form on a side it can join on: an alef
        // never joins the letter after it, whatever that letter is.
        let joins_before = joins_before(&joining, index) && joining[index].joins_backward();
        let next = next_base(&joining, index);
        let joins_after = next.is_some_and(|next| joining[next].joins_backward())
            && joining[index].joins_forward();

        if let Some(next) = next
            && joins_after
            && let Some(ligature) = ligature(chars[index], chars[next])
        {
            glyphs[index] = Some(if joins_before {
                ligature.final_form
            } else {
                ligature.isolated
            });
            glyphs[next] = None;
            index = next + 1;
            continue;
        }

        let form = match (joins_before, joins_after) {
            (true, true) => Form::Medial,
            (true, false) => Form::Final,
            (false, true) => Form::Initial,
            (false, false) => Form::Isolated,
        };
        glyphs[index] = forms.get(form);
        index += 1;
    }

    glyphs
}

/// Whether the character before `index` connects to it, skipping the marks that
/// take no part in joining.
fn joins_before(joining: &[JoiningType], index: usize) -> bool {
    joining[..index]
        .iter()
        .rev()
        .find(|t| **t != JoiningType::Transparent)
        .is_some_and(|t| t.joins_forward())
}

/// The next character after `index` that takes part in joining, skipping marks.
fn next_base(joining: &[JoiningType], index: usize) -> Option<usize> {
    (index + 1..joining.len()).find(|&i| joining[i] != JoiningType::Transparent)
}

/// Whether a character is a control that holds a place in the text but has no
/// ink of its own.
fn draws_nothing(c: char) -> bool {
    matches!(
        c,
        '\u{061C}' // ARABIC LETTER MARK
        | '\u{200C}' // ZERO WIDTH NON-JOINER
        | '\u{200D}' // ZERO WIDTH JOINER
        | '\u{200E}' // LEFT-TO-RIGHT MARK
        | '\u{200F}' // RIGHT-TO-LEFT MARK
        | '\u{202A}'..='\u{202E}' // LEFT-TO-RIGHT EMBEDDING .. RIGHT-TO-LEFT OVERRIDE
        | '\u{2066}'..='\u{2069}' // LEFT-TO-RIGHT ISOLATE .. POP DIRECTIONAL ISOLATE
        | '\u{FEFF}' // ZERO WIDTH NO-BREAK SPACE
    )
}

/// Whether a character is a mark that sits on a letter without affecting which
/// shapes join.
fn is_transparent(c: char) -> bool {
    matches!(
        c,
        '\u{0610}'..='\u{061A}'
            | '\u{064B}'..='\u{065F}'
            | '\u{0670}'
            | '\u{06D6}'..='\u{06DC}'
            | '\u{06DF}'..='\u{06E4}'
            | '\u{06E7}'..='\u{06E8}'
            | '\u{06EA}'..='\u{06ED}'
            | '\u{08D3}'..='\u{08FF}'
    )
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum JoiningType {
    /// Connects to neither neighbour.
    NonJoining,
    /// Connects to the character before it only.
    Right,
    /// Connects to both neighbours.
    Dual,
    /// Connects to both neighbours and draws nothing (the zero width joiner),
    /// or draws itself and connects on both sides (tatweel).
    JoinCausing,
    /// A mark, which takes no part in joining.
    Transparent,
}

impl JoiningType {
    /// Whether a letter of this type connects to the character after it.
    fn joins_forward(self) -> bool {
        matches!(self, Self::Dual | Self::JoinCausing)
    }

    /// Whether a letter of this type connects to the character before it.
    fn joins_backward(self) -> bool {
        matches!(self, Self::Right | Self::Dual | Self::JoinCausing)
    }
}

/// The joining type of a character, which follows from the forms it has.
fn joining_type(c: char) -> JoiningType {
    match c {
        // Tatweel draws itself and joins on both sides; the zero width joiner
        // joins on both sides and draws nothing.
        '\u{0640}' | '\u{200D}' => JoiningType::JoinCausing,
        // The zero width non-joiner connects to nothing and breaks a join.
        '\u{200C}' => JoiningType::NonJoining,
        _ if is_transparent(c) => JoiningType::Transparent,
        _ => match forms(c) {
            Some(forms) if forms.initial != '\0' || forms.medial != '\0' => JoiningType::Dual,
            Some(forms) if forms.final_form != '\0' => JoiningType::Right,
            _ => JoiningType::NonJoining,
        },
    }
}

#[derive(Clone, Copy)]
enum Form {
    Isolated,
    Final,
    Initial,
    Medial,
}

/// The presentation forms of one letter.
///
/// A form the letter does not have is `'\0'`.
#[derive(Clone, Copy, Debug)]
struct Forms {
    base: char,
    isolated: char,
    final_form: char,
    initial: char,
    medial: char,
}

impl Forms {
    fn get(&self, form: Form) -> Option<char> {
        let preferred = match form {
            Form::Isolated => [self.isolated, '\0', '\0', '\0'],
            Form::Final => [self.final_form, self.isolated, '\0', '\0'],
            Form::Initial => [self.initial, self.final_form, self.isolated, '\0'],
            Form::Medial => [self.medial, self.initial, self.final_form, self.isolated],
        };

        preferred.into_iter().find(|&c| c != '\0')
    }
}

fn forms(c: char) -> Option<&'static Forms> {
    FORMS
        .binary_search_by_key(&c, |forms| forms.base)
        .ok()
        .map(|index| &FORMS[index])
}

/// A lam + alef ligature.
struct Ligature {
    isolated: char,
    final_form: char,
}

/// The ligature two letters make, if they make one.
fn ligature(first: char, second: char) -> Option<Ligature> {
    if first != '\u{0644}' {
        return None;
    }

    let (isolated, final_form) = match second {
        '\u{0622}' => ('\u{FEF5}', '\u{FEF6}'), // alef with madda above
        '\u{0623}' => ('\u{FEF7}', '\u{FEF8}'), // alef with hamza above
        '\u{0625}' => ('\u{FEF9}', '\u{FEFA}'), // alef with hamza below
        '\u{0627}' => ('\u{FEFB}', '\u{FEFC}'), // alef
        _ => return None,
    };

    Some(Ligature {
        isolated,
        final_form,
    })
}

/// The presentation forms of the letters in the Arabic blocks, sorted by base
/// character so that [`forms`] can search them.
///
/// Taken from the Unicode character database: every character named
/// `ARABIC LETTER <letter> <form> FORM` is the form of that letter, and a
/// letter with no forms is a letter that does not join.
#[rustfmt::skip]
const FORMS: &[Forms] = &[
    Forms { base: '\u{0621}', isolated: '\u{FE80}', final_form: '\u{0000}', initial: '\u{0000}', medial: '\u{0000}' }, // HAMZA
    Forms { base: '\u{0622}', isolated: '\u{FE81}', final_form: '\u{FE82}', initial: '\u{0000}', medial: '\u{0000}' }, // ALEF WITH MADDA ABOVE
    Forms { base: '\u{0623}', isolated: '\u{FE83}', final_form: '\u{FE84}', initial: '\u{0000}', medial: '\u{0000}' }, // ALEF WITH HAMZA ABOVE
    Forms { base: '\u{0624}', isolated: '\u{FE85}', final_form: '\u{FE86}', initial: '\u{0000}', medial: '\u{0000}' }, // WAW WITH HAMZA ABOVE
    Forms { base: '\u{0625}', isolated: '\u{FE87}', final_form: '\u{FE88}', initial: '\u{0000}', medial: '\u{0000}' }, // ALEF WITH HAMZA BELOW
    Forms { base: '\u{0626}', isolated: '\u{FE89}', final_form: '\u{FE8A}', initial: '\u{FE8B}', medial: '\u{FE8C}' }, // YEH WITH HAMZA ABOVE
    Forms { base: '\u{0627}', isolated: '\u{FE8D}', final_form: '\u{FE8E}', initial: '\u{0000}', medial: '\u{0000}' }, // ALEF
    Forms { base: '\u{0628}', isolated: '\u{FE8F}', final_form: '\u{FE90}', initial: '\u{FE91}', medial: '\u{FE92}' }, // BEH
    Forms { base: '\u{0629}', isolated: '\u{FE93}', final_form: '\u{FE94}', initial: '\u{0000}', medial: '\u{0000}' }, // TEH MARBUTA
    Forms { base: '\u{062A}', isolated: '\u{FE95}', final_form: '\u{FE96}', initial: '\u{FE97}', medial: '\u{FE98}' }, // TEH
    Forms { base: '\u{062B}', isolated: '\u{FE99}', final_form: '\u{FE9A}', initial: '\u{FE9B}', medial: '\u{FE9C}' }, // THEH
    Forms { base: '\u{062C}', isolated: '\u{FE9D}', final_form: '\u{FE9E}', initial: '\u{FE9F}', medial: '\u{FEA0}' }, // JEEM
    Forms { base: '\u{062D}', isolated: '\u{FEA1}', final_form: '\u{FEA2}', initial: '\u{FEA3}', medial: '\u{FEA4}' }, // HAH
    Forms { base: '\u{062E}', isolated: '\u{FEA5}', final_form: '\u{FEA6}', initial: '\u{FEA7}', medial: '\u{FEA8}' }, // KHAH
    Forms { base: '\u{062F}', isolated: '\u{FEA9}', final_form: '\u{FEAA}', initial: '\u{0000}', medial: '\u{0000}' }, // DAL
    Forms { base: '\u{0630}', isolated: '\u{FEAB}', final_form: '\u{FEAC}', initial: '\u{0000}', medial: '\u{0000}' }, // THAL
    Forms { base: '\u{0631}', isolated: '\u{FEAD}', final_form: '\u{FEAE}', initial: '\u{0000}', medial: '\u{0000}' }, // REH
    Forms { base: '\u{0632}', isolated: '\u{FEAF}', final_form: '\u{FEB0}', initial: '\u{0000}', medial: '\u{0000}' }, // ZAIN
    Forms { base: '\u{0633}', isolated: '\u{FEB1}', final_form: '\u{FEB2}', initial: '\u{FEB3}', medial: '\u{FEB4}' }, // SEEN
    Forms { base: '\u{0634}', isolated: '\u{FEB5}', final_form: '\u{FEB6}', initial: '\u{FEB7}', medial: '\u{FEB8}' }, // SHEEN
    Forms { base: '\u{0635}', isolated: '\u{FEB9}', final_form: '\u{FEBA}', initial: '\u{FEBB}', medial: '\u{FEBC}' }, // SAD
    Forms { base: '\u{0636}', isolated: '\u{FEBD}', final_form: '\u{FEBE}', initial: '\u{FEBF}', medial: '\u{FEC0}' }, // DAD
    Forms { base: '\u{0637}', isolated: '\u{FEC1}', final_form: '\u{FEC2}', initial: '\u{FEC3}', medial: '\u{FEC4}' }, // TAH
    Forms { base: '\u{0638}', isolated: '\u{FEC5}', final_form: '\u{FEC6}', initial: '\u{FEC7}', medial: '\u{FEC8}' }, // ZAH
    Forms { base: '\u{0639}', isolated: '\u{FEC9}', final_form: '\u{FECA}', initial: '\u{FECB}', medial: '\u{FECC}' }, // AIN
    Forms { base: '\u{063A}', isolated: '\u{FECD}', final_form: '\u{FECE}', initial: '\u{FECF}', medial: '\u{FED0}' }, // GHAIN
    Forms { base: '\u{0641}', isolated: '\u{FED1}', final_form: '\u{FED2}', initial: '\u{FED3}', medial: '\u{FED4}' }, // FEH
    Forms { base: '\u{0642}', isolated: '\u{FED5}', final_form: '\u{FED6}', initial: '\u{FED7}', medial: '\u{FED8}' }, // QAF
    Forms { base: '\u{0643}', isolated: '\u{FED9}', final_form: '\u{FEDA}', initial: '\u{FEDB}', medial: '\u{FEDC}' }, // KAF
    Forms { base: '\u{0644}', isolated: '\u{FEDD}', final_form: '\u{FEDE}', initial: '\u{FEDF}', medial: '\u{FEE0}' }, // LAM
    Forms { base: '\u{0645}', isolated: '\u{FEE1}', final_form: '\u{FEE2}', initial: '\u{FEE3}', medial: '\u{FEE4}' }, // MEEM
    Forms { base: '\u{0646}', isolated: '\u{FEE5}', final_form: '\u{FEE6}', initial: '\u{FEE7}', medial: '\u{FEE8}' }, // NOON
    Forms { base: '\u{0647}', isolated: '\u{FEE9}', final_form: '\u{FEEA}', initial: '\u{FEEB}', medial: '\u{FEEC}' }, // HEH
    Forms { base: '\u{0648}', isolated: '\u{FEED}', final_form: '\u{FEEE}', initial: '\u{0000}', medial: '\u{0000}' }, // WAW
    Forms { base: '\u{0649}', isolated: '\u{FEEF}', final_form: '\u{FEF0}', initial: '\u{FBE8}', medial: '\u{FBE9}' }, // ALEF MAKSURA
    Forms { base: '\u{064A}', isolated: '\u{FEF1}', final_form: '\u{FEF2}', initial: '\u{FEF3}', medial: '\u{FEF4}' }, // YEH
    Forms { base: '\u{0671}', isolated: '\u{FB50}', final_form: '\u{FB51}', initial: '\u{0000}', medial: '\u{0000}' }, // ALEF WASLA
    Forms { base: '\u{0677}', isolated: '\u{FBDD}', final_form: '\u{0000}', initial: '\u{0000}', medial: '\u{0000}' }, // U WITH HAMZA ABOVE
    Forms { base: '\u{0679}', isolated: '\u{FB66}', final_form: '\u{FB67}', initial: '\u{FB68}', medial: '\u{FB69}' }, // TTEH
    Forms { base: '\u{067A}', isolated: '\u{FB5E}', final_form: '\u{FB5F}', initial: '\u{FB60}', medial: '\u{FB61}' }, // TTEHEH
    Forms { base: '\u{067B}', isolated: '\u{FB52}', final_form: '\u{FB53}', initial: '\u{FB54}', medial: '\u{FB55}' }, // BEEH
    Forms { base: '\u{067E}', isolated: '\u{FB56}', final_form: '\u{FB57}', initial: '\u{FB58}', medial: '\u{FB59}' }, // PEH
    Forms { base: '\u{067F}', isolated: '\u{FB62}', final_form: '\u{FB63}', initial: '\u{FB64}', medial: '\u{FB65}' }, // TEHEH
    Forms { base: '\u{0680}', isolated: '\u{FB5A}', final_form: '\u{FB5B}', initial: '\u{FB5C}', medial: '\u{FB5D}' }, // BEHEH
    Forms { base: '\u{0683}', isolated: '\u{FB76}', final_form: '\u{FB77}', initial: '\u{FB78}', medial: '\u{FB79}' }, // NYEH
    Forms { base: '\u{0684}', isolated: '\u{FB72}', final_form: '\u{FB73}', initial: '\u{FB74}', medial: '\u{FB75}' }, // DYEH
    Forms { base: '\u{0686}', isolated: '\u{FB7A}', final_form: '\u{FB7B}', initial: '\u{FB7C}', medial: '\u{FB7D}' }, // TCHEH
    Forms { base: '\u{0687}', isolated: '\u{FB7E}', final_form: '\u{FB7F}', initial: '\u{FB80}', medial: '\u{FB81}' }, // TCHEHEH
    Forms { base: '\u{0688}', isolated: '\u{FB88}', final_form: '\u{FB89}', initial: '\u{0000}', medial: '\u{0000}' }, // DDAL
    Forms { base: '\u{068C}', isolated: '\u{FB84}', final_form: '\u{FB85}', initial: '\u{0000}', medial: '\u{0000}' }, // DAHAL
    Forms { base: '\u{068D}', isolated: '\u{FB82}', final_form: '\u{FB83}', initial: '\u{0000}', medial: '\u{0000}' }, // DDAHAL
    Forms { base: '\u{068E}', isolated: '\u{FB86}', final_form: '\u{FB87}', initial: '\u{0000}', medial: '\u{0000}' }, // DUL
    Forms { base: '\u{0691}', isolated: '\u{FB8C}', final_form: '\u{FB8D}', initial: '\u{0000}', medial: '\u{0000}' }, // RREH
    Forms { base: '\u{0698}', isolated: '\u{FB8A}', final_form: '\u{FB8B}', initial: '\u{0000}', medial: '\u{0000}' }, // JEH
    Forms { base: '\u{06A4}', isolated: '\u{FB6A}', final_form: '\u{FB6B}', initial: '\u{FB6C}', medial: '\u{FB6D}' }, // VEH
    Forms { base: '\u{06A6}', isolated: '\u{FB6E}', final_form: '\u{FB6F}', initial: '\u{FB70}', medial: '\u{FB71}' }, // PEHEH
    Forms { base: '\u{06A9}', isolated: '\u{FB8E}', final_form: '\u{FB8F}', initial: '\u{FB90}', medial: '\u{FB91}' }, // KEHEH
    Forms { base: '\u{06AD}', isolated: '\u{FBD3}', final_form: '\u{FBD4}', initial: '\u{FBD5}', medial: '\u{FBD6}' }, // NG
    Forms { base: '\u{06AF}', isolated: '\u{FB92}', final_form: '\u{FB93}', initial: '\u{FB94}', medial: '\u{FB95}' }, // GAF
    Forms { base: '\u{06B1}', isolated: '\u{FB9A}', final_form: '\u{FB9B}', initial: '\u{FB9C}', medial: '\u{FB9D}' }, // NGOEH
    Forms { base: '\u{06B3}', isolated: '\u{FB96}', final_form: '\u{FB97}', initial: '\u{FB98}', medial: '\u{FB99}' }, // GUEH
    Forms { base: '\u{06BA}', isolated: '\u{FB9E}', final_form: '\u{FB9F}', initial: '\u{0000}', medial: '\u{0000}' }, // NOON GHUNNA
    Forms { base: '\u{06BB}', isolated: '\u{FBA0}', final_form: '\u{FBA1}', initial: '\u{FBA2}', medial: '\u{FBA3}' }, // RNOON
    Forms { base: '\u{06BE}', isolated: '\u{FBAA}', final_form: '\u{FBAB}', initial: '\u{FBAC}', medial: '\u{FBAD}' }, // HEH DOACHASHMEE
    Forms { base: '\u{06C0}', isolated: '\u{FBA4}', final_form: '\u{FBA5}', initial: '\u{0000}', medial: '\u{0000}' }, // HEH WITH YEH ABOVE
    Forms { base: '\u{06C1}', isolated: '\u{FBA6}', final_form: '\u{FBA7}', initial: '\u{FBA8}', medial: '\u{FBA9}' }, // HEH GOAL
    Forms { base: '\u{06C5}', isolated: '\u{FBE0}', final_form: '\u{FBE1}', initial: '\u{0000}', medial: '\u{0000}' }, // KIRGHIZ OE
    Forms { base: '\u{06C6}', isolated: '\u{FBD9}', final_form: '\u{FBDA}', initial: '\u{0000}', medial: '\u{0000}' }, // OE
    Forms { base: '\u{06C7}', isolated: '\u{FBD7}', final_form: '\u{FBD8}', initial: '\u{0000}', medial: '\u{0000}' }, // U
    Forms { base: '\u{06C8}', isolated: '\u{FBDB}', final_form: '\u{FBDC}', initial: '\u{0000}', medial: '\u{0000}' }, // YU
    Forms { base: '\u{06C9}', isolated: '\u{FBE2}', final_form: '\u{FBE3}', initial: '\u{0000}', medial: '\u{0000}' }, // KIRGHIZ YU
    Forms { base: '\u{06CB}', isolated: '\u{FBDE}', final_form: '\u{FBDF}', initial: '\u{0000}', medial: '\u{0000}' }, // VE
    Forms { base: '\u{06CC}', isolated: '\u{FBFC}', final_form: '\u{FBFD}', initial: '\u{FBFE}', medial: '\u{FBFF}' }, // FARSI YEH
    Forms { base: '\u{06D0}', isolated: '\u{FBE4}', final_form: '\u{FBE5}', initial: '\u{FBE6}', medial: '\u{FBE7}' }, // E
    Forms { base: '\u{06D2}', isolated: '\u{FBAE}', final_form: '\u{FBAF}', initial: '\u{0000}', medial: '\u{0000}' }, // YEH BARREE
    Forms { base: '\u{06D3}', isolated: '\u{FBB0}', final_form: '\u{FBB1}', initial: '\u{0000}', medial: '\u{0000}' }, // YEH BARREE WITH HAMZA ABOVE
];

#[cfg(test)]
mod tests {
    use super::{shape, shape_chars};
    use crate::string::WString;

    /// The characters a string draws, with `0` standing for a position that
    /// draws nothing.
    fn codes(input: &str) -> Vec<u16> {
        shape_chars(&input.chars().collect::<Vec<_>>())
            .into_iter()
            .map(|glyph| glyph.map_or(0, |c| c as u16))
            .collect()
    }

    #[test]
    fn a_letter_on_its_own_takes_the_isolated_form() {
        assert_eq!(codes("\u{0628}"), vec![0xFE8F]);
    }

    #[test]
    fn joined_letters_take_the_form_their_neighbours_call_for() {
        // beh + alef + beh: initial, final, isolated.
        assert_eq!(
            codes("\u{0628}\u{0627}\u{0628}"),
            vec![0xFE91, 0xFE8E, 0xFE8F]
        );
    }

    #[test]
    fn a_zero_width_non_joiner_keeps_its_place_and_draws_nothing() {
        // beh + ZWNJ + alef: the non-joiner breaks the join and draws no glyph.
        // Read right to left (as Arabic is drawn) this is alef then beh.
        assert_eq!(codes("\u{0628}\u{200C}\u{0627}"), vec![0xFE8F, 0, 0xFE8D]);
    }

    #[test]
    fn a_direction_mark_wraps_a_word_without_drawing() {
        // RLM + heh lam alef + RLM: heh initial, lam + alef ligature, no boxes.
        assert_eq!(
            codes("\u{200F}\u{0647}\u{0644}\u{0627}\u{200F}"),
            vec![0, 0xFEEB, 0xFEFC, 0, 0]
        );
    }

    #[test]
    fn an_isolate_wraps_a_word_without_drawing() {
        assert_eq!(
            codes("\u{2066}\u{0647}\u{0644}\u{0627}\u{2069}"),
            vec![0, 0xFEEB, 0xFEFC, 0, 0]
        );
    }

    #[test]
    fn persian_letters_join_and_the_non_joiner_disappears_from_the_ink() {
        // meem + farsi yeh + ZWNJ + khah + waw + alef + heh + meem.
        assert_eq!(
            codes("\u{0645}\u{06CC}\u{200C}\u{062E}\u{0648}\u{0627}\u{0647}\u{0645}"),
            vec![0xFEE3, 0xFBFD, 0, 0xFEA7, 0xFEEE, 0xFE8D, 0xFEEB, 0xFEE2]
        );
    }

    #[test]
    fn lam_and_alef_become_one_shape() {
        // On its own: the isolated ligature, and the alef draws nothing.
        assert_eq!(codes("\u{0644}\u{0627}"), vec![0xFEFB, 0]);
        // After a letter that joins: the final ligature.
        assert_eq!(codes("\u{0628}\u{0644}\u{0627}"), vec![0xFE91, 0xFEFC, 0]);
        // The three alef variants with a hamza or a madda have their own shapes.
        assert_eq!(codes("\u{0644}\u{0623}"), vec![0xFEF7, 0]);
        assert_eq!(codes("\u{0644}\u{0625}"), vec![0xFEF9, 0]);
        assert_eq!(codes("\u{0644}\u{0622}"), vec![0xFEF5, 0]);
        // A mark between them stays where it was.
        assert_eq!(codes("\u{0644}\u{064E}\u{0627}"), vec![0xFEFB, 0x064E, 0]);
        // The alef takes no room, and a letter after it does not join to it.
        assert_eq!(codes("\u{0644}\u{0627}\u{0628}"), vec![0xFEFB, 0, 0xFE8F]);
        assert_eq!(
            codes("\u{0628}\u{0644}\u{0627}\u{0628}"),
            vec![0xFE91, 0xFEFC, 0, 0xFE8F]
        );
        assert_eq!(
            codes("\u{0644}\u{0644}\u{0627}\u{0628}"),
            vec![0xFEDF, 0xFEFC, 0, 0xFE8F]
        );
    }

    #[test]
    fn every_control_draws_nothing_and_breaks_the_join() {
        for control in [
            '\u{061C}', '\u{200C}', '\u{200E}', '\u{200F}', '\u{202A}', '\u{202B}', '\u{202C}',
            '\u{202D}', '\u{202E}', '\u{2066}', '\u{2067}', '\u{2068}', '\u{2069}', '\u{FEFF}',
        ] {
            let input = format!("\u{0628}{control}\u{0627}");
            assert_eq!(codes(&input), vec![0xFE8F, 0, 0xFE8D], "{control:?}");
        }

        // The zero width joiner draws nothing but still joins both sides.
        assert_eq!(codes("\u{0628}\u{200D}\u{0627}"), vec![0xFE91, 0, 0xFE8E]);
    }

    #[test]
    fn tatweel_joins_both_sides_and_draws_itself() {
        assert_eq!(
            codes("\u{0628}\u{0640}\u{0627}"),
            vec![0xFE91, 0x0640, 0xFE8E]
        );
    }

    #[test]
    fn marks_are_transparent() {
        // A fatha between beh and alef does not stop them joining.
        assert_eq!(
            codes("\u{0628}\u{064E}\u{0627}"),
            vec![0xFE91, 0x064E, 0xFE8E]
        );
        // A mark on a letter on its own.
        assert_eq!(codes("\u{0628}\u{064E}"), vec![0xFE8F, 0x064E]);
    }

    #[test]
    fn presentation_forms_are_left_alone() {
        // Shaped text shaped again is the same text.
        assert_eq!(codes("\u{FEFB}"), vec![0xFEFB]);
        assert_eq!(codes("\u{FE91}\u{FE8E}"), vec![0xFE91, 0xFE8E]);
    }

    #[test]
    fn non_arabic_text_is_unchanged() {
        let shaped = |input: &str| shape_chars(&input.chars().collect::<Vec<_>>());

        assert_eq!(
            shaped("Hello, world! 123"),
            "Hello, world! 123".chars().map(Some).collect::<Vec<_>>()
        );
        assert_eq!(
            shaped("\u{4F60}\u{597D}\u{4E16}\u{754C}"),
            vec![
                Some('\u{4F60}'),
                Some('\u{597D}'),
                Some('\u{4E16}'),
                Some('\u{754C}')
            ]
        );
        // Digits in the Arabic-Indic range are not letters and do not join.
        assert_eq!(
            shaped("\u{0663}\u{0662}\u{0661}"),
            vec![Some('\u{0663}'), Some('\u{0662}'), Some('\u{0661}')]
        );
    }

    #[test]
    fn shaping_a_wstr_gives_the_same_answer() {
        let text = WString::from_utf8("\u{0628}\u{0627}\u{0628}");
        let shaped: Vec<Option<char>> = shape(&text).into_iter().collect();
        assert_eq!(
            shaped,
            vec![Some('\u{FE91}'), Some('\u{FE8E}'), Some('\u{FE8F}')]
        );
    }

    // The characters arabic-reshaper 3.1.0 produces for each input with its
    // discretionary ligatures off, so only the contextual forms remain, and
    // with its joining controls removed from the output (this module keeps
    // their place and draws nothing, which is the same picture).
    // Inputs that put lam before an alef are covered by the ligature tests.
    #[rustfmt::skip]
    const REFERENCE: &[(&str, &[u16])] = &[
        ("مرحبا", &[0xFEE3, 0xFEAE, 0xFEA3, 0xFE92, 0xFE8E]),
        ("العربية", &[0xFE8D, 0xFEDF, 0xFECC, 0xFEAE, 0xFE91, 0xFEF4, 0xFE94]),
        ("كتاب", &[0xFEDB, 0xFE98, 0xFE8E, 0xFE8F]),
        ("مدرسة", &[0xFEE3, 0xFEAA, 0xFEAD, 0xFEB3, 0xFE94]),
        ("شكرا", &[0xFEB7, 0xFEDC, 0xFEAE, 0xFE8D]),
        ("قُرْآن", &[0xFED7, 0x064F, 0xFEAE, 0x0652, 0xFE81, 0xFEE5]),
        ("مُحَمَّد", &[0xFEE3, 0x064F, 0xFEA4, 0x064E, 0xFEE4, 0x064E, 0x0651, 0xFEAA]),
        ("إِنَّ", &[0xFE87, 0x0650, 0xFEE5, 0x064E, 0x0651]),
        ("يَتَكَلَّمُ", &[0xFEF3, 0x064E, 0xFE98, 0x064E, 0xFEDC, 0x064E, 0xFEE0, 0x064E, 0x0651, 0xFEE2, 0x064F]),
        ("اللّٰه", &[0xFE8D, 0xFEDF, 0xFEE0, 0x0651, 0x0670, 0xFEEA]),
        ("می‌خواهم", &[0xFEE3, 0xFBFD, 0xFEA7, 0xFEEE, 0xFE8D, 0xFEEB, 0xFEE2]),
        ("کتاب", &[0xFB90, 0xFE98, 0xFE8E, 0xFE8F]),
        ("پاکستان", &[0xFB58, 0xFE8E, 0xFB90, 0xFEB4, 0xFE98, 0xFE8E, 0xFEE5]),
        ("گل", &[0xFB94, 0xFEDE]),
        ("چای", &[0xFB7C, 0xFE8E, 0xFBFC]),
        ("ہوں", &[0xFBA8, 0xFEEE, 0xFB9E]),
        ("ٹھیک", &[0xFB68, 0xFBAD, 0xFBFF, 0xFB8F]),
        ("ژاکت", &[0xFB8A, 0xFE8D, 0xFB90, 0xFE96]),
        ("٠١٢٣٤٥٦٧٨٩", &[0x0660, 0x0661, 0x0662, 0x0663, 0x0664, 0x0665, 0x0666, 0x0667, 0x0668, 0x0669]),
        ("٣٢١", &[0x0663, 0x0662, 0x0661]),
        ("abc 123", &[0x0061, 0x0062, 0x0063, 0x0020, 0x0031, 0x0032, 0x0033]),
        ("abc باب 123", &[0x0061, 0x0062, 0x0063, 0x0020, 0xFE91, 0xFE8E, 0xFE8F, 0x0020, 0x0031, 0x0032, 0x0033]),
        ("ء", &[0xFE80]),
        ("ب", &[0xFE8F]),
        ("لل", &[0xFEDF, 0xFEDE]),
        ("تتت", &[0xFE97, 0xFE98, 0xFE96]),
        ("سسس", &[0xFEB3, 0xFEB4, 0xFEB2]),
        ("ىىى", &[0xFBE8, 0xFBE9, 0xFEF0]),
        ("ییی", &[0xFBFE, 0xFBFF, 0xFBFD]),
        ("ککک", &[0xFB90, 0xFB91, 0xFB8F]),
        ("بَابٌ", &[0xFE91, 0x064E, 0xFE8E, 0xFE8F, 0x064C]),
        ("بَّ", &[0xFE8F, 0x064E, 0x0651]),
        ("ءء", &[0xFE80, 0xFE80]),
        ("ب‌ا", &[0xFE8F, 0xFE8D]),
        ("ب‍ا", &[0xFE91, 0xFE8E]),
        ("بـا", &[0xFE91, 0x0640, 0xFE8E]),
        ("عليكم", &[0xFECB, 0xFEE0, 0xFEF4, 0xFEDC, 0xFEE2]),
        ("الرحمن", &[0xFE8D, 0xFEDF, 0xFEAE, 0xFEA3, 0xFEE4, 0xFEE6]),
        ("الرحيم", &[0xFE8D, 0xFEDF, 0xFEAE, 0xFEA3, 0xFEF4, 0xFEE2]),
        ("سيارة", &[0xFEB3, 0xFEF4, 0xFE8E, 0xFEAD, 0xFE93]),
        ("مفتاح", &[0xFEE3, 0xFED4, 0xFE98, 0xFE8E, 0xFEA1]),
        ("استخدام", &[0xFE8D, 0xFEB3, 0xFE98, 0xFEA8, 0xFEAA, 0xFE8D, 0xFEE1]),
        ("جمهورية", &[0xFE9F, 0xFEE4, 0xFEEC, 0xFEEE, 0xFEAD, 0xFEF3, 0xFE94]),
        ("شمس", &[0xFEB7, 0xFEE4, 0xFEB2]),
        ("نور", &[0xFEE7, 0xFEEE, 0xFEAD]),
    ];

    #[test]
    fn contextual_forms_match_the_reference() {
        for (input, expected) in REFERENCE {
            let drawn: Vec<u16> = codes(input).into_iter().filter(|&c| c != 0).collect();
            assert_eq!(&drawn, expected, "{input:?}");
        }
    }

    #[test]
    fn shaping_twice_changes_nothing() {
        let inputs = REFERENCE.iter().map(|(input, _)| *input).chain([
            "\u{0644}\u{0627}",
            "\u{0628}\u{0644}\u{0627}",
            "\u{0644}\u{064E}\u{0627}",
            "\u{200F}\u{0647}\u{0644}\u{0627}\u{200F}",
            "\u{0628}\u{200C}\u{0627}",
        ]);

        for input in inputs {
            let once: Vec<char> = shape_chars(&input.chars().collect::<Vec<_>>())
                .into_iter()
                .flatten()
                .collect();
            let twice: Vec<Option<char>> = shape_chars(&once);

            assert!(
                twice.iter().all(Option::is_some),
                "{input:?} shaped twice drew nothing where it drew something"
            );
            assert_eq!(
                twice.into_iter().flatten().collect::<Vec<char>>(),
                once,
                "{input:?}"
            );
        }
    }
}
