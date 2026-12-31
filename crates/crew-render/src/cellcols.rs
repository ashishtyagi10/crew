//! How many columns a cell takes: one function for the fills, the rules, the
//! text layout and the runs, so none of them disagrees about where a row's
//! next cell starts.
use crew_theme::marks::Marks;
use unicode_width::UnicodeWidthChar;

/// Two for a full-width character, and for one the terminal gave a second
/// column (`⚠️` under mode 2027: the character alone is one), else one.
pub(crate) fn cell_cols(c: char, marks: &Marks) -> u16 {
    match marks.is_wide() || UnicodeWidthChar::width(c) == Some(2) {
        true => 2,
        false => 1,
    }
}

/// One of the letters flags are spelt with: `🇮🇳` is two, a cell each.
fn is_flag_letter(c: char) -> bool {
    ('\u{1f1e6}'..='\u{1f1ff}').contains(&c)
}

fn is_tone(c: char) -> bool {
    ('\u{1f3fb}'..='\u{1f3ff}').contains(&c)
}

/// Whether the cell holds an emoji of several characters, or a piece of one:
/// a skin tone or the cell `next` to one, half a flag, or a character with a
/// joiner, a tone, the emoji variation selector or a keycap on it. The font
/// draws neighbouring pieces as one picture, and `1️⃣` two cells wide in the
/// one it was given, so none of them is laid out with the text around it. Not
/// the marks crew draws itself (`▶`), which are one cell with the selector or
/// without, unless the terminal gave the cell two.
pub(crate) fn is_emoji(c: char, marks: &Marks, next: Option<char>) -> bool {
    if c.is_ascii() && marks.is_empty() {
        return false;
    }
    if is_tone(c) || is_flag_letter(c) || !c.is_ascii() && next.is_some_and(is_tone) {
        return true;
    }
    let piece = |m| matches!(m, '\u{fe0f}' | '\u{200d}' | '\u{20e3}') || is_tone(m);
    marks.chars().any(piece) && (marks.is_wide() || crate::boxglyph::synth(c, 8, 16, 0).is_none())
}

/// Whether `c` in the next cell is more of the emoji `text` holds so far: a
/// tone, what follows a joiner, or a flag's second letter.
pub(crate) fn goes_on(text: &str, c: char) -> bool {
    let mut back = text.chars().rev();
    match back.next() {
        Some('\u{200d}') => !c.is_ascii(),
        Some(l) if is_flag_letter(l) => is_flag_letter(c) && back.next().is_none(),
        Some(l) => is_tone(c) && !is_tone(l),
        None => false,
    }
}

#[cfg(test)]
#[path = "cellcols_tests.rs"]
mod tests;
