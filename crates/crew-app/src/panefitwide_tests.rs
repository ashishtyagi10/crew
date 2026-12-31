//! A neighbour opening or closing changes a terminal's width, and its text
//! wraps anew: the commands and pictures crew noted by line go with it.
use super::*;
use crate::pane::TermPane;
use crew_term::PtyTerm;
use std::time::{Duration, Instant};

const CELL: (f32, f32) = (8.0, 17.0);
const COMMANDS: usize = 12;

/// Twelve commands' worth of output, each two lines of a hundred columns, the
/// marks a shell sends round it, a picture under the fourth, then vim's screen.
const SHELL: &str = r#"
z=$(printf 'z%.0s' $(seq 90))
printf '\033]133;A\007$ \033]133;B\007'
for i in $(seq 12); do
  printf 'cmd%s\n\033]133;C\007first%s; %s\nmore%s; %s\n' $i $i $z $i $z
  [ $i = 4 ] && printf 'pic\033_Gf=24,s=1,v=1,a=T,c=4,r=2,C=1;yB4e\033\\\n'
  printf '\033]133;D;%s\007\033]133;A\007$ \033]133;B\007' $((i % 2))
done
printf ready
read x; printf '\033[?1049hvim'; read x; printf '\033[?1049lback'; cat"#;

fn term(p: &mut Pane) -> &mut TermPane {
    match &mut p.content {
        PaneContent::Terminal(t) => t,
        _ => unreachable!(),
    }
}

fn size(p: &mut Pane, w: f32) {
    let (x, y, h) = (0.0, 0.0, 400.0);
    relayout_one(p, Rect { x, y, w, h }, CELL.0, CELL.1);
}

fn wait(p: &mut Pane, done: &str) {
    let until = Instant::now() + Duration::from_secs(10);
    let t = term(p);
    while !t.pty.last_line().is_some_and(|l| l.contains(done)) {
        assert!(Instant::now() < until, "no {done:?}");
        let _ = t.pty.try_read();
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// The pane after its twelve commands, with a span for each as the poll and
/// the marks would have made it, and the picture landed.
fn pane() -> Pane {
    let mut p = super::tests::term_pane();
    let args = ["-c".to_string(), SHELL.to_string()];
    let pty = PtyTerm::spawn_in(p.grid, "/bin/sh", &args, Some(&std::env::temp_dir())).unwrap();
    let t = term(&mut p);
    t.input = pty.writer();
    t.pty = pty;
    size(&mut p, 1000.0);
    wait(&mut p, "ready");
    let t = term(&mut p);
    let lines = t.pty.lines_seen();
    for i in 1..=COMMANDS {
        let from = (0..lines)
            .find(|&l| starts(t, l, &format!("first{i};")))
            .expect("the output is there");
        t.spans.started(format!("cmd{i}"), from, 0);
        let end = t.pty.output_end(from);
        t.spans.close_at(end, 1);
    }
    t.images.sync(t.pty.take_image_wipes(), t.pty.take_images());
    let until = Instant::now() + Duration::from_secs(10);
    while t.images.loading() {
        assert!(Instant::now() < until, "the picture never landed");
        t.images.poll();
    }
    p
}

fn starts(t: &TermPane, line: usize, with: &str) -> bool {
    let text = t.pty.output_text(line, line + 1);
    text.is_some_and(|l| l.starts_with(with))
}

/// How many of `spans` begin on their command's first line and read back as
/// its whole output and nothing else.
fn right(t: &TermPane, spans: &[crate::cmdspan::Span]) -> usize {
    let z = "z".repeat(90);
    let ok = |s: &&crate::cmdspan::Span| {
        let i = &s.name[3..];
        let pic = if i == "4" { "\npic" } else { "" };
        let all = format!("first{i}; {z}\nmore{i}; {z}{pic}");
        starts(t, s.from, &format!("first{i};")) && t.span_text(s) == Some(all)
    };
    spans.iter().filter(ok).count()
}

/// The picture's top row on screen with the `pic` line scrolled to the top.
fn picture_off(t: &mut TermPane) -> Option<i64> {
    let lines = t.pty.lines_seen();
    let line = (0..lines).find(|&l| starts(t, l, "pic")).unwrap();
    let (screen, rows) = (t.pty.screen_line(), 200);
    let off = (screen as usize).saturating_sub(line) + 100;
    let paint = t.images.paint(screen, off, 200, rows, 2.0);
    let top = paint.iter().map(|p| p.y).fold(f32::MAX, f32::min);
    (!paint.is_empty()).then(|| top.round() as i64 - 100)
}

#[test]
fn a_neighbour_opening_leaves_every_command_on_its_own_lines() {
    let mut p = pane();
    let was: Vec<_> = term(&mut p).spans.0.clone();
    assert_eq!(right(term(&mut p), &was), COMMANDS);
    assert_eq!(picture_off(term(&mut p)), Some(0));
    for w in [500.0, 330.0, 1000.0, 240.0] {
        size(&mut p, w);
        let t = term(&mut p);
        let stale = right(t, &was);
        eprintln!("{w} px: {stale} of {COMMANDS} by the old numbers");
        assert_eq!(right(t, &t.spans.0), COMMANDS, "{w} px");
        assert_eq!(picture_off(t), Some(0), "{w} px");
        assert!(t.pty.command_output().is_ok(), "{w} px");
        assert!(w == 1000.0 || stale < COMMANDS / 2, "{w} px: no rewrap");
    }
}

/// Under vim the shell's screen is out of sight, and is rewrapped all the same.
#[test]
fn and_so_does_one_opening_while_vim_is_up() {
    let mut p = pane();
    let _ = term(&mut p).input.write_all(b"\n");
    wait(&mut p, "vim");
    size(&mut p, 500.0);
    size(&mut p, 330.0);
    let _ = term(&mut p).input.write_all(b"\n");
    wait(&mut p, "back");
    let t = term(&mut p);
    t.images.sync(t.pty.take_image_wipes(), t.pty.take_images());
    assert_eq!(right(t, &t.spans.0), COMMANDS);
    assert_eq!(picture_off(t), Some(0));
}

/// The jump and the failed mark read the spans: they point at the text too.
#[test]
fn a_jump_and_a_failed_mark_land_on_the_command() {
    let mut p = pane();
    for (i, s) in term(&mut p).spans.0.iter_mut().enumerate() {
        s.exit = Some((i as i32 + 1) % 2);
    }
    size(&mut p, 500.0);
    let rows = p.grid.rows;
    let t = term(&mut p);
    let line = t.spans.0[4].from;
    let up = t.pty.screen_line() as usize - line;
    t.pty.scroll(up as i32);
    let marked = crate::failmark::in_view(t, rows);
    assert_eq!((marked[0].0, marked[0].1.name.as_str()), (0, "cmd5"));
    let cells = t.pty.cells(false);
    let top: String = cells.iter().filter(|c| c.row == 0).map(|c| c.c).collect();
    assert!(top.starts_with("first5;"), "{top}");
}

/// `clear` was read but not yet applied to the picture on screen when the pane
/// got wider: it is said in the old line numbers, and has to be applied first.
#[test]
fn a_clear_just_before_the_resize_still_takes_the_picture() {
    // Ten long lines over it: far more rows in the narrow pane than the wide.
    const PIC: &str = r"for i in $(seq 10); do printf '%0200d\n' $i; done
        printf 'pic\033_Gf=24,s=1,v=1,a=T,c=4,r=2,C=1;yB4e\033\\ready'
        read x; printf '\033[H\033[2Jclear'; cat";
    let mut p = super::tests::term_pane();
    let args = ["-c".to_string(), PIC.to_string()];
    let pty = PtyTerm::spawn_in(p.grid, "/bin/sh", &args, Some(&std::env::temp_dir())).unwrap();
    let t = term(&mut p);
    t.input = pty.writer();
    t.pty = pty;
    size(&mut p, 240.0);
    wait(&mut p, "ready");
    let t = term(&mut p);
    t.images.sync(t.pty.take_image_wipes(), t.pty.take_images());
    assert!(t.images.loading(), "it was placed");
    let _ = t.input.write_all(b"\n");
    wait(&mut p, "clear");
    size(&mut p, 1000.0);
    let t = term(&mut p);
    t.images.sync(t.pty.take_image_wipes(), t.pty.take_images());
    assert!(!t.images.loading(), "cleared away");
}

/// Output that ends inside a row (the prompt goes on in it) keeps that row
/// when a wider pane joins it to the one above.
#[test]
fn a_span_whose_last_row_was_joined_still_has_it() {
    use crew_term::TermModel;
    let grid = |cols| crew_term::GridSize { cols, rows: 9 };
    let mut t = crew_term::HeadlessTerm::new(grid(20));
    t.feed(&b"o".repeat(30));
    let mut s = crate::cmdspan::Spans::default();
    s.started("printf".into(), 0, 0);
    s.close_at(1, 1);
    t.resize(grid(80));
    s.rewrapped(&t.take_rewrap().unwrap());
    assert_eq!((s.0[0].from, s.0[0].to), (0, Some(1)));
}
