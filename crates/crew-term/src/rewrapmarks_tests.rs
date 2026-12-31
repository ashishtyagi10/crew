//! The shell's marks and the pictures after a change of width.
use super::*;
use crate::{GridSize, HeadlessTerm, OutputErr, TermModel};

const A: &str = "\x1b]133;A\x07";
const B: &str = "\x1b]133;B\x07";
const C: &str = "\x1b]133;C\x07";
const D: &str = "\x1b]133;D;0\x07";

fn at(cols: u16, rows: u16) -> GridSize {
    GridSize { cols, rows }
}

/// `n` commands, each printing three lines of 60 columns: they wrap in a
/// narrower pane, and every command after them moves down.
fn shell(n: usize) -> HeadlessTerm {
    let mut t = HeadlessTerm::new(at(100, 12));
    t.feed(format!("{A}$ {B}").as_bytes());
    for i in 0..n {
        let line = format!("out{i} {}\r\n", "z".repeat(60));
        t.feed(format!("cmd{i}\r\n{C}{}{D}{A}$ {B}", line.repeat(3)).as_bytes());
    }
    t
}

fn said(t: &HeadlessTerm) -> (String, String) {
    let o = t.command_output().expect("output to copy");
    (o.command, o.text)
}

#[test]
fn the_last_output_is_the_same_text_at_every_width() {
    let mut t = shell(20);
    let was = said(&t);
    assert_eq!(was.1.lines().count(), 3);
    for cols in [45, 100, 7, 61, 200, 100] {
        t.resize(at(cols, 12));
        assert_eq!(said(&t), was, "at {cols}");
    }
}

/// The scrollback is full, and a narrower pane throws lines away.
#[test]
fn a_full_scrollback_still_knows_its_lines() {
    let mut t = shell(0);
    t.set_scrollback(50);
    t.feed(&[b"old\r\n".repeat(200), b"$ ".to_vec()].concat());
    let line = format!("{}\r\n", "z".repeat(60));
    t.feed(format!("ls\r\n{C}{}{D}{A}$ {B}", line.repeat(20)).as_bytes());
    let was = said(&t);
    t.resize(at(45, 12));
    assert_eq!(t.history_lines(), 50);
    assert_eq!(said(&t), was);
    // Six rows a line: 120 rows of output, of which 62 are still held.
    t.resize(at(10, 12));
    let o = t.command_output().unwrap();
    assert!(o.dropped > 0 && o.text.ends_with("zzz"), "{o:?}");
}

/// The width changed under vim: its shell is as it was when it is back.
#[test]
fn a_pane_resized_under_a_full_screen_program_copies_after_it() {
    let mut t = shell(20);
    let was = said(&t);
    t.feed(b"\x1b[?1049hvim");
    t.resize(at(45, 9));
    let (cols, from) = (t.core.term.columns(), t.core.cursor_line());
    t.feed(b"\x1b[?1049l");
    assert_eq!((cols, from), (45, t.core.cursor_line()), "the shell's line");
    assert_eq!(said(&t), was);
}

/// No newline at the end, so the prompt shares the row: it is not output, on
/// one row or, in a narrower pane, on two.
#[test]
fn a_prompt_on_the_outputs_row_stays_out_of_it() {
    let mut t = HeadlessTerm::new(at(60, 9));
    let out = "o".repeat(30);
    t.feed(format!("$ {B}x\r\n{C}{out}{D}{A}{} $ {B}", "p".repeat(20)).as_bytes());
    let to = t.core.output_end(1);
    assert_eq!(t.core.output_text(1, to), Some(out.clone()));
    for cols in [30, 60, 20, 45] {
        t.resize(at(cols, 9));
        let map = t.take_rewrap().unwrap();
        assert_eq!(said(&t).1, out, "at {cols}");
        if cols == 30 {
            let (from, to) = (map.line(1), map.end(2));
            assert_eq!(t.core.output_text(from, to), Some(out.clone()));
        }
    }
}

/// Rows under the cursor are cut off by a shorter pane: nothing to copy, and
/// not the text of whatever is on those lines now.
#[test]
fn output_that_was_cut_off_is_not_made_up() {
    let mut t = shell(1);
    t.feed(b"\x1b[H");
    t.resize(at(45, 2));
    t.resize(at(45, 12));
    assert_eq!(t.command_output(), Err(OutputErr::Resized));
}

/// A click on the command being typed still finds where it began.
#[test]
fn option_click_works_after_the_pane_narrowed() {
    let mut t = HeadlessTerm::new(at(60, 9));
    t.feed(format!("{}\r\n$ {B}echo {}", "z".repeat(50), "w".repeat(30)).as_bytes());
    t.resize(at(30, 9));
    // z z / "$ echo www…" / "www…": the cursor is 7 columns into row 3.
    assert_eq!(t.prompt_click(2, 2), Some(-35));
}

/// A picture nobody collected yet goes where its line went.
#[test]
fn a_picture_waiting_for_the_app_moves_with_its_line() {
    let mut t = HeadlessTerm::new(at(60, 9));
    let png = "\x1b_Gf=24,s=1,v=1,a=T,c=2,r=1;AAAA\x1b\\";
    t.feed(format!("{}\r\nhere {png}", "z".repeat(50)).as_bytes());
    t.resize(at(20, 9));
    let p = &t.take_images()[0];
    assert_eq!((p.line, p.col), (3, 5));
}
