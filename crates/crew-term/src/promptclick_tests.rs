//! The click lands where it was aimed, and nowhere it has no meaning.
use super::plan;
use crate::{GridSize, HeadlessTerm, TermModel};

/// A prompt `$ ` (marked A, B) with `echo hello` typed after it.
fn typed(cols: u16, line: &[u8]) -> HeadlessTerm {
    let mut t = HeadlessTerm::new(GridSize { cols, rows: 6 });
    t.feed(b"\x1b]133;A\x07$ \x1b]133;B\x07");
    t.feed(line);
    t
}

#[test]
fn a_click_on_the_typed_line_moves_the_cursor_there() {
    let mut t = typed(40, b"echo hello");
    // `$ ` takes columns 0-1; `echo hello` 2-11; the cursor is at 12.
    assert_eq!(t.prompt_click(4, 0), Some(-8), "onto the `h` of echo");
    assert_eq!(t.prompt_click(30, 0), Some(0), "past the end: the end");
    t.feed(b"\x1b[5D"); // the user arrowed back to column 7
    assert_eq!(t.prompt_click(11, 0), Some(4));
}

#[test]
fn the_prompt_and_the_lines_below_are_not_the_input() {
    let t = typed(40, b"echo hello");
    assert_eq!(t.prompt_click(0, 0), None, "on the prompt itself");
    assert_eq!(t.prompt_click(4, 2), None, "below the input");
}

#[test]
fn a_soft_wrapped_command_is_one_line() {
    // 10 columns: `$ ` then 14 chars wrap onto row 1, cursor at (6, 1).
    let t = typed(10, b"abcdefghijklmn");
    assert_eq!(t.prompt_click(3, 1), Some(-3));
    assert_eq!(t.prompt_click(2, 0), Some(-14), "the first typed char");
}

#[test]
fn no_mark_or_a_full_screen_program_means_no_answer() {
    let mut t = HeadlessTerm::new(GridSize { cols: 40, rows: 6 });
    t.feed(b"$ echo hello");
    assert_eq!(t.prompt_click(4, 0), None, "no shell integration");
    let mut t = typed(40, b"vim");
    t.feed(b"\x1b[?1049h");
    assert_eq!(t.prompt_click(1, 0), None, "alternate screen");
    let mut t = typed(40, b"ls");
    t.feed(b"\r\n\x1b]133;C\x07");
    assert_eq!(t.prompt_click(1, 0), None, "the command is running");
}

#[test]
fn the_plan_counts_across_wraps_and_refuses_hard_breaks() {
    let b = (100, 2);
    assert_eq!(plan(b, (101, 3), (100, 5), (101, 3), 10), Some(-8));
    assert_eq!(plan(b, (100, 4), (99, 5), (100, 9), 10), None, "above");
    assert_eq!(
        plan(b, (102, 2), (100, 5), (100, 9), 10),
        None,
        "a hard break"
    );
    // Spaces typed past the last character: the cursor is still on the input.
    assert_eq!(plan(b, (100, 9), (100, 4), (100, 6), 10), Some(-5));
}
