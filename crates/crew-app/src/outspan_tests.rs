//! `/out`, the ticks and the failed mark on a real terminal, driven by the
//! steps the poll and the read tick take: on a screen that is not full, one
//! just cleared, and one that is.
use crate::app::CrewApp;
use crate::fixwithsmith::tests::bare_app;
use crate::pane::{PaneContent, TermPane};
use crew_term::TermModel;

fn term(app: &mut CrewApp) -> &mut TermPane {
    match &mut app.panes[0].content {
        PaneContent::Terminal(t) => t,
        _ => unreachable!(),
    }
}

/// Bytes arrive and the read tick hears the marks in them.
fn read(app: &mut CrewApp, bytes: &str) {
    let t = term(app);
    t.pty.feed(bytes.as_bytes());
    crate::shellmarks::drain(t, 1, &mut Vec::new());
}

/// The poll sees `name` in the foreground.
fn seen(app: &mut CrewApp, name: &str) {
    let t = term(app);
    t.command_started(name.into(), 0);
    t.cmd = Some(name.into());
}

/// `line` run at a marked prompt. The poll notices after `early` is printed;
/// `rest`, the end and the next prompt then come in one read.
fn ran(app: &mut CrewApp, line: &str, early: &str, rest: &str, code: i32) {
    read(
        app,
        &format!("\x1b]133;A\x07$ \x1b]133;B\x07{line}\r\n\x1b]133;C\x07{early}"),
    );
    seen(app, line);
    read(app, &format!("{rest}\x1b]133;D;{code}\x07\x1b]133;A\x07$ "));
    let t = term(app);
    t.shell_back(1);
    t.cmd = None;
}

fn out(app: &mut CrewApp, n: usize) -> Result<String, String> {
    app.nth_output(n).map(|(_, body)| body)
}

/// Commands' first rows on the live screen, and the failed ones among them.
fn marked(app: &mut CrewApp) -> (Vec<u16>, Vec<u16>) {
    let rows = app.panes[0].grid.rows;
    let t = term(app);
    (
        crate::failmark::starts(t, rows),
        crate::failmark::rows(t, rows),
    )
}

fn fill(app: &mut CrewApp) {
    let old: String = (0..100).map(|i| format!("old {i}\r\n")).collect();
    read(app, &old);
}

#[test]
fn a_pane_that_has_not_filled_up_gives_each_command_its_own_output() {
    let mut app = bare_app();
    assert_eq!(
        out(&mut app, 0),
        Err("nothing has run in this pane yet".into())
    );
    ran(&mut app, "make", "one\r\ntwo\r\n", "three\r\n", 0);
    ran(&mut app, "test", "", "boom\r\n", 3);
    assert_eq!(out(&mut app, 0), Ok("boom".into()));
    assert_eq!(out(&mut app, 1), Ok("one\ntwo\nthree".into()));
    assert_eq!(app.failure_of(0).expect("exit 3").output, "boom");
    assert_eq!(marked(&mut app), (vec![1, 5], vec![5]), "on the border too");
}

#[test]
fn a_full_screen_gives_the_output_and_not_the_prompt() {
    let mut app = bare_app();
    fill(&mut app);
    ran(&mut app, "make", "one\r\n", "two\r\n", 4);
    assert_eq!(out(&mut app, 0), Ok("one\ntwo".into()));
    assert_eq!(app.failure_of(0).expect("exit 4").output, "one\ntwo");
    let rows = app.panes[0].grid.rows;
    assert_eq!(
        marked(&mut app).1,
        [rows - 3],
        "its first row, not its last"
    );
}

#[test]
fn after_a_clear_nothing_of_the_old_screen_is_quoted() {
    let mut app = bare_app();
    fill(&mut app);
    read(&mut app, "\x1b[H\x1b[2J\x1b[3J");
    ran(&mut app, "make", "a\r\n", "b\r\n", 5);
    assert_eq!(out(&mut app, 0), Ok("a\nb".into()));
    assert_eq!(marked(&mut app), (vec![1], vec![1]));
}

/// bash over ssh, fish 3: no marks. The poll's two sightings are all there
/// is, and they are the cursor's rows.
#[test]
fn a_shell_without_marks_has_its_output_too() {
    let mut app = bare_app();
    read(&mut app, "$ make\r\n");
    seen(&mut app, "make");
    read(&mut app, "one\r\ntwo\r\n$ ");
    term(&mut app).shell_back(1);
    assert_eq!(out(&mut app, 0), Ok("one\ntwo".into()));
}

#[test]
fn a_command_still_running_shows_what_it_has_printed_so_far() {
    let mut app = bare_app();
    ran(&mut app, "make", "", "old\r\n", 0);
    read(&mut app, "serve\r\n\x1b]133;C\x07");
    seen(&mut app, "serve");
    assert_eq!(out(&mut app, 0), Ok("old".into()), "nothing of its own yet");
    read(&mut app, "listening\r\nGET /");
    assert_eq!(out(&mut app, 0), Ok("listening\nGET /".into()));
    // It hands the foreground on: the open mark is still its own.
    read(&mut app, "\r\n");
    seen(&mut app, "worker");
    read(&mut app, "ready");
    assert_eq!(out(&mut app, 0), Ok("ready".into()));
}

/// vim in a fresh pane: its rows carry the numbers of the lines it covers,
/// and none of them is where a command began.
#[test]
fn a_full_screen_program_wears_no_marks_and_is_not_output() {
    let mut app = bare_app();
    ran(&mut app, "make", "", "boom\r\n", 2);
    let before = marked(&mut app);
    assert_eq!(before, (vec![1], vec![1]));
    read(
        &mut app,
        "vim\r\n\x1b]133;C\x07\x1b[?1049h\x1b[1;1Htext\r\nmore",
    );
    seen(&mut app, "vim");
    assert_eq!(marked(&mut app), (vec![], vec![]));
    let said = out(&mut app, 1).expect_err("the screen is vim's");
    assert!(said.contains("full-screen"), "{said}");
    read(&mut app, "\x1b[?1049l\x1b]133;D;0\x07\x1b]133;A\x07$ ");
    assert_eq!(marked(&mut app).1, before.1, "back with the shell");
    assert_eq!(out(&mut app, 0), Ok("boom".into()), "vim printed nothing");
}

#[test]
fn output_the_scrollback_dropped_is_said_to_be_gone() {
    let mut app = bare_app();
    term(&mut app).pty.set_scrollback(10);
    ran(&mut app, "make", "", "one\r\n", 0);
    fill(&mut app);
    assert_eq!(
        out(&mut app, 0),
        Err("make's output is gone from scrollback".into())
    );
}

/// The failed mark in a fresh pane, clicked where it is drawn.
#[test]
fn the_failed_mark_of_a_fresh_pane_answers_a_click() {
    let mut app = bare_app();
    ran(&mut app, "make", "", "boom\r\n", 2);
    app.build_frame();
    let rect = app.pane_hit_rects()[0].1;
    let (cw, ch) = crate::fixwithsmith::tests::CELL;
    let dy = crate::panefit::slack(rect, cw, ch).1 / ch;
    let y = rect.y + (crate::cardmarks::row_y(1, dy) + 0.5) * ch;
    app.cursor = (rect.x + cw / 2.0, y);
    assert_eq!(app.failed_mark_at_cursor(), Some((0, 1)));
}

/// `CREW_SHOT_DIR=<dir> cargo test -p crew-app --bin crew fresh_pane_marks_shot -- --ignored`
#[test]
#[ignore = "needs a GPU adapter, writes a PNG"]
fn fresh_pane_marks_shot() {
    let _g = crate::app::theme_test_guard();
    let prep = |app: &mut CrewApp| {
        let tab = app.panes[1].tab;
        app.panes = vec![bare_app().panes.remove(0)];
        (app.panes[0].tab, app.focused, app.focus_prev) = (tab, 0, 0);
        ran(app, "cargo build", "Compiling crew\r\n", "Finished\r\n", 0);
        ran(
            app,
            "cargo test",
            "running 1 test\r\n",
            "error: nope\r\n",
            101,
        );
    };
    let id = crew_theme::ThemeId::PaperLight;
    crate::crtglassshot_tests::window_with("freshmarks", id, 1.0, &["/far", "/far"], &prep);
}
