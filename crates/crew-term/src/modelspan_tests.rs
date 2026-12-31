//! Where a command's output starts and ends, on real bytes. Lines count from
//! 0; the shell's prompt is one row, `$ `.
use super::super::modelcopy_tests::{lines, run, term, A, B, C, D};
use crate::{GridSize, HeadlessTerm, TermModel};

/// A prompt, then `cmd` typed and entered, its `C` sent; nothing printed yet.
fn entered(t: &mut HeadlessTerm, cmd: &str) {
    t.feed(format!("{A}$ {B}{cmd}\r\n{C}").as_bytes());
}

/// `(start, end, text)` of the command that prints `out`, noticed only after
/// all of it is there, with the prompt back in the same read.
fn late(t: &mut HeadlessTerm, out: &str) -> (u64, u64, Option<String>) {
    t.feed(out.as_bytes());
    let from = t.core.output_start(true);
    t.feed(format!("{D}{A}$ {B}").as_bytes());
    let to = t.core.output_end(from);
    (from, to, t.core.output_text(from, to))
}

#[test]
fn a_fresh_screen_counts_from_the_cursor_not_from_its_bottom() {
    let mut t = term(40, 10);
    entered(&mut t, "make");
    assert_eq!(late(&mut t, "a\r\nb\r\n"), (1, 3, Some("a\nb".into())));
}

#[test]
fn a_full_screen_and_a_long_history_change_nothing() {
    let mut t = term(40, 10);
    t.feed(lines(100, "old ").as_bytes());
    entered(&mut t, "make");
    let (from, to, text) = late(&mut t, &lines(30, "n "));
    assert_eq!((from, to), (101, 131));
    let text = text.unwrap();
    assert!(text.starts_with("n 1\nn 2\n") && text.ends_with("\nn 30"));
}

#[test]
fn after_a_clear_the_lines_are_the_new_ones() {
    for clear in ["\x1b[H\x1b[2J", "\x1b[H\x1b[2J\x1b[3J"] {
        let mut t = term(40, 10);
        t.feed(lines(100, "old ").as_bytes());
        t.feed(clear.as_bytes());
        entered(&mut t, "make");
        let (from, to, text) = late(&mut t, "a\r\nb\r\n");
        assert_eq!((to - from, text.as_deref()), (2, Some("a\nb")));
    }
}

#[test]
fn without_marks_the_cursor_is_all_there_is() {
    let mut t = term(40, 10);
    t.feed(b"$ make\r\n");
    let from = t.core.output_start(true);
    t.feed(b"a\r\nb\r\n$ ");
    let to = t.core.output_end(from);
    assert_eq!((from, to), (1, 3), "the prompt's own row is not output");
    assert_eq!(t.core.output_text(from, to).as_deref(), Some("a\nb"));
}

/// `make` hands the foreground to `cc`: the open `C` is make's.
#[test]
fn a_program_another_one_started_begins_where_the_cursor_is() {
    let mut t = term(40, 10);
    entered(&mut t, "make");
    t.feed(b"cc a.c\r\ncc b.c\r\n");
    assert_eq!(t.core.output_start(true), 1);
    assert_eq!(t.core.output_start(false), 3);
}

/// Once something closed the `C`, it says nothing about what runs next (a
/// prompt hook's own program).
#[test]
fn a_mark_that_was_closed_starts_nothing() {
    let mut t = term(40, 10);
    entered(&mut t, "ls");
    t.feed(format!("a\r\n{D}").as_bytes());
    assert_eq!(t.core.output_start(true), 2);
}

#[test]
fn the_first_mark_after_it_ends_it_however_much_came_in_the_same_read() {
    let mut t = term(40, 10);
    entered(&mut t, "make");
    let from = t.core.output_start(true);
    let quick = run("ls", "x\r\ny\r\n");
    t.feed(format!("a\r\n{D}{A}$ {B}{quick}").as_bytes());
    let to = t.core.output_end(from);
    assert_eq!((from, to), (1, 2));
    assert_eq!(t.core.output_text(from, to).as_deref(), Some("a"));
}

#[test]
fn a_last_line_with_no_newline_is_kept_and_the_prompt_behind_it_is_not() {
    let mut t = term(40, 10);
    entered(&mut t, "printf ab");
    assert_eq!(late(&mut t, "long\r\nab"), (1, 3, Some("long\nab".into())));
    // The mark's column cuts its own row, not another one asked for.
    assert_eq!(t.core.output_text(1, 2).as_deref(), Some("long"));
}

#[test]
fn a_command_that_printed_nothing_covers_no_line() {
    let mut t = term(40, 10);
    entered(&mut t, "true");
    assert_eq!(late(&mut t, ""), (1, 1, Some(String::new())));
}

#[test]
fn lines_the_scrollback_threw_away_are_missing_not_replaced() {
    let mut t = term(40, 10);
    t.core.set_scrollback(5);
    entered(&mut t, "make");
    let (from, to, text) = late(&mut t, &lines(30, "n "));
    assert_eq!((from, to), (1, 31), "the numbers outlive the lines");
    let text = text.unwrap();
    assert!(!text.contains("n 9\n") && text.ends_with("n 30"), "{text}");
    t.feed(lines(40, "later ").as_bytes());
    assert_eq!(t.core.output_text(from, to), None);
}

/// vim: its cursor is on another screen. The shell's marks still say where it
/// began; with none, its span must hold nothing rather than the history.
#[test]
fn a_full_screen_program_is_never_given_the_rows_above_it() {
    let mut t = term(40, 10);
    entered(&mut t, "vim");
    t.feed(b"\x1b[?1049h\x1b[3;1Hhello");
    assert_eq!(t.core.output_start(true), 1);
    let mut t = term(40, 10);
    t.feed(lines(100, "old ").as_bytes());
    t.feed(b"$ vim\r\n\x1b[?1049h\x1b[1;1Hhello");
    let from = t.core.output_start(true);
    assert_eq!((from, t.core.unwritten_line()), (101, 101));
    t.feed(b"\x1b[?1049l$ ");
    assert_eq!(t.core.output_end(from), 101, "the history is not vim's");
    // A shell inside a full-screen program (tmux): its mark is on that screen.
    let mut t = term(40, 10);
    t.feed(format!("$ tmux\r\n\x1b[?1049h\x1b[3;1H$ make\r\n{C}").as_bytes());
    assert_eq!(t.core.output_start(true), 1);
}

/// The width changed while it ran: the text was rewrapped, and the mark went
/// with its line.
#[test]
fn a_mark_from_another_width_is_where_its_line_went() {
    let mut t = term(40, 10);
    t.feed("x".repeat(60).as_bytes());
    t.feed(b"\r\n");
    entered(&mut t, "make");
    let was = t.core.output_start(true);
    t.feed(b"building\r\n");
    t.resize(GridSize { cols: 80, rows: 10 });
    assert_eq!((was, t.core.output_start(true)), (3, 2));
}

/// A synchronized update held the cursor back when the mark came.
#[test]
fn a_mark_whose_cursor_was_held_back_is_not_used() {
    let mut t = term(40, 10);
    t.feed(format!("$ make\r\n\x1b[?2026ha\r\n{C}b\r\n\x1b[?2026l").as_bytes());
    assert_eq!(t.core.output_start(true), 3);
}

#[test]
fn the_unwritten_line_is_the_cursors_until_something_is_on_it() {
    let mut t = term(40, 10);
    t.feed(b"a\r\n");
    assert_eq!(t.core.unwritten_line(), 1);
    t.feed(b"b");
    assert_eq!(t.core.unwritten_line(), 2);
}
