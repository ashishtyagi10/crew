//! The mouse on a document being edited, over the cells it is drawn in.
use super::*;
use crate::docwin::keys::Edit;
use crate::viewpane::caret::Step;
use crate::viewpane::detect::Format;
use crate::viewpane::load::Loaded;
use crate::viewpane::LoadState;

const COLS: u16 = 60;

pub(crate) fn doc(text: &str) -> ViewPane {
    let mut p = ViewPane::open(std::env::temp_dir().join("mousesel.md"));
    p.state = LoadState::Ready {
        format: Format::Markdown,
        loaded: Loaded {
            text: text.into(),
            truncated: None,
            meta: None,
            image: None,
        },
    };
    p.start_editing(COLS);
    p
}

pub(super) fn rows(p: &ViewPane, cols: u16) -> Vec<String> {
    let cache = p.lines_for(cols);
    let text = |l: &CardLine| l.iter().map(|c| c.c).collect();
    cache.lines.iter().map(text).collect()
}

/// The cell `word` starts at on screen; every glyph in these is one wide.
pub(crate) fn cell(p: &ViewPane, word: &str) -> (usize, u16) {
    let rows = rows(p, COLS);
    let hit = rows.iter().enumerate().find_map(|(r, l)| {
        let at = l.find(word)?;
        Some((r - p.scroll, l[..at].chars().count() as u16))
    });
    hit.unwrap_or_else(|| panic!("{word:?} is not drawn: {rows:#?}"))
}

pub(super) fn right((row, col): (usize, u16), n: u16) -> (usize, u16) {
    (row, col + n)
}

pub(super) fn drag(p: &mut ViewPane, from: (usize, u16), to: (usize, u16)) -> String {
    p.mouse_press(from, false, COLS);
    p.mouse_drag(to, Grain::Cell, COLS);
    p.mouse_settle(COLS, 20);
    p.selected_text().unwrap_or_default()
}

const BOLD: &str = "intro\n\nplain **bold** tail\n";

#[test]
fn a_drag_takes_what_it_was_drawn_over_and_no_hidden_marker() {
    for (from, to) in [(0, 4), (4, 0)] {
        let mut p = doc(BOLD);
        let at = cell(&p, "bold");
        assert_eq!(drag(&mut p, right(at, from), right(at, to)), "bold");
    }
    let mut p = doc(BOLD);
    let (from, to) = (cell(&p, "plain"), cell(&p, "tail"));
    assert_eq!(drag(&mut p, from, right(to, 4)), "plain **bold** tail");
}

/// Turned round, the end the press made is where the press was, not short of
/// the marker the way back left out.
#[test]
fn a_drag_that_turns_round_still_starts_at_the_press() {
    let mut p = doc(BOLD);
    let at = right(cell(&p, "bold"), 4);
    p.mouse_press(at, false, COLS);
    p.mouse_drag(right(at, 0).min((at.0, at.1 - 4)), Grain::Cell, COLS);
    assert_eq!(p.selected_text().as_deref(), Some("bold"));
    p.mouse_drag(right(at, 5), Grain::Cell, COLS);
    assert_eq!(p.selected_text().as_deref(), Some(" tail"));
    p.mouse_drag(at, Grain::Cell, COLS);
    assert_eq!(p.selected_text(), None, "back where it began");
}

#[test]
fn the_markers_wait_for_the_button_to_come_up() {
    let mut p = doc(BOLD);
    let at = cell(&p, "tail");
    p.mouse_press(at, false, COLS);
    p.mouse_drag(right(at, 2), Grain::Cell, COLS);
    assert_eq!(cell(&p, "tail"), at, "the text stood still under the hand");
    p.mouse_settle(COLS, 20);
    assert_eq!(cell(&p, "**bold** tail").0, at.0, "shown, on the same row");
    assert_eq!(p.selected_text().as_deref(), Some("ta"));
}

/// A key typed under a held button acts on the document as it is edited.
#[test]
fn a_key_under_the_button_shows_them_too() {
    let mut p = doc(BOLD);
    let at = cell(&p, "tail");
    p.mouse_press(at, false, COLS);
    p.apply_edit(Edit::Move(Step::Right), COLS, 20);
    assert!(!p.mouse_held);
    cell(&p, "**bold** tail");
}

/// The first click showed the block's markers, so the second is over other
/// text: it takes the word the first one was on.
#[test]
fn a_double_click_takes_the_word_that_was_clicked() {
    let mut p = doc(BOLD);
    let at = right(cell(&p, "tail"), 1);
    p.mouse_press(at, false, COLS);
    p.mouse_settle(COLS, 20);
    assert_ne!(right(cell(&p, "tail"), 1), at);
    p.mouse_run(Grain::Word, COLS);
    assert_eq!(p.selected_text().as_deref(), Some("tail"));
    let at = cell(&p, "bold");
    p.mouse_press(at, false, COLS);
    p.mouse_run(Grain::Word, COLS);
    assert_eq!(p.selected_text().as_deref(), Some("bold"), "no `**`");
}

#[test]
fn a_widened_drag_goes_by_words_and_keeps_the_first() {
    let mut p = doc("one two three four\n");
    let (two, three) = (cell(&p, "two"), cell(&p, "three"));
    p.mouse_press(right(three, 2), false, COLS);
    p.mouse_run(Grain::Word, COLS);
    p.mouse_drag(right(two, 1), Grain::Word, COLS);
    assert_eq!(p.selected_text().as_deref(), Some("two three"));
    p.mouse_drag(right(three, 7), Grain::Word, COLS);
    assert_eq!(p.selected_text().as_deref(), Some("three four"));
}

#[test]
fn a_triple_click_takes_the_line_and_leaves_its_newline() {
    let mut p = doc("# Title\n\nbody text\n");
    let at = cell(&p, "Title");
    p.mouse_press(at, false, COLS);
    p.mouse_run(Grain::Line, COLS);
    assert_eq!(p.selected_text().as_deref(), Some("# Title"));
    p.insert("New", COLS, 20);
    assert_eq!(p.source_str(), Some("New\n\nbody text\n"));
}

#[test]
fn shift_carries_the_selection_and_its_first_end_stays() {
    let mut p = doc("one two three four\n");
    let (two, three, four) = (cell(&p, "two"), cell(&p, "three"), cell(&p, "four"));
    p.mouse_press(three, false, COLS);
    p.mouse_settle(COLS, 20);
    for (to, want) in [
        (right(four, 4), "three four"),
        (two, "two "),
        (four, "three "),
    ] {
        p.mouse_press(to, true, COLS);
        p.mouse_settle(COLS, 20);
        assert_eq!(p.selected_text().as_deref(), Some(want));
    }
    p.mouse_press(two, false, COLS);
    assert_eq!(p.selected_text(), None, "a plain click puts it down");
    // From where a Shift+arrow began, not from where it got to.
    p.apply_edit(Edit::Select(Step::Right), COLS, 20);
    p.mouse_press(three, true, COLS);
    assert_eq!(p.selected_text().as_deref(), Some("two "));
}
