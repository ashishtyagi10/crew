//! Selecting in a transcript, through the calls the mouse events and the poll
//! tick make, at words found in the built frame.
use crate::app::CrewApp;
use crate::chat::ChatPane;
use crate::chatmsgs::tests::msg;
use crate::gridmark::tests::PLAIN;
use crate::gridmark::tests::{copied, point, press, release, washed, with};
use crate::motion::{set_level, MotionLevel};
use crate::pane::PaneContent;
use crate::pointer::prog::app_tests::app_with;

pub(super) fn guards() -> impl Sized {
    let g = (
        crate::app::theme_test_guard(),
        crate::linkhover::test_guard(),
    );
    set_level(MotionLevel::Off);
    g
}

/// `para 00 end` to `para {n-1} end`, a blank line between.
pub(super) fn paras(tag: &str, n: usize) -> String {
    let all: Vec<String> = (0..n).map(|i| format!("{tag} {i:02} end")).collect();
    all.join("\n\n")
}

pub(super) fn setup() -> CrewApp {
    setup_beside(Vec::new())
}

/// [`setup`], with `more` panes beside the chat.
pub(super) fn setup_beside(more: Vec<crate::pane::Pane>) -> CrewApp {
    let mut chat = crate::chat::tests::pane();
    chat.push_capped(msg("user", "tell me"));
    chat.push_capped(msg("coder", &paras("para", 60)));
    let alone = more.is_empty();
    let panes = std::iter::once(with(PaneContent::Chat(chat))).chain(more);
    let mut app = app_with(panes.collect(), alone, 0);
    crate::sysclip::put("untouched".into());
    app.build_frame();
    app
}

pub(super) fn chat(app: &mut CrewApp) -> &mut ChatPane {
    match &mut app.panes[0].content {
        PaneContent::Chat(c) => c,
        _ => unreachable!(),
    }
}

/// The pointer `rows` rows from the pane's first, a few columns in.
pub(super) fn at_row(app: &mut CrewApp, row: f32) {
    let (x, y, cw, ch) = app.content_px(0).unwrap();
    app.cursor = (x + cw * 6.5, y + ch * (row + 0.5));
}

/// Poll ticks 16 ms apart; how many changed something.
pub(super) fn ticks(app: &mut CrewApp, from: u64, n: u64) -> usize {
    (0..n).filter(|t| app.drag_tick(from + t * 16)).count()
}

pub(super) fn named(text: &str) -> Vec<&str> {
    text.lines().filter(|l| !l.is_empty()).collect()
}

#[test]
fn a_drag_held_over_the_header_takes_the_reply_from_its_first_line() {
    let _g = guards();
    let mut app = setup();
    let rows = usize::from(app.panes[0].grid.rows);
    point(&mut app, "para 59 end", 10);
    press(&mut app, PLAIN);
    at_row(&mut app, 0.0);
    app.selection_drag();
    assert!(ticks(&mut app, 1_000, 900) > 3);
    let top = chat(&mut app).scroll;
    assert_eq!(ticks(&mut app, 90_000, 20), 0, "nothing above the first");
    assert_eq!(chat(&mut app).scroll, top);
    release(&mut app);
    let text = copied();
    let lines = named(&text);
    assert_eq!(lines.last(), Some(&" para 59 end"));
    for i in 0..60 {
        let want = format!("para {i:02} end");
        assert!(lines.iter().any(|l| l.trim() == want), "{want} in {text:?}");
    }
    assert!(text.lines().count() > 2 * rows, "far more than one screen");
    let first = text.lines().next().unwrap_or_default();
    assert!(
        first.contains("user"),
        "all of the very first line: {first:?}"
    );
    // Lit is what is on screen of what was copied.
    let lit = washed(&mut app);
    assert!(
        lit.contains("para03end") && !lit.contains("para59"),
        "{lit}"
    );
}

#[test]
fn held_over_the_composer_it_follows_the_text_down_and_stops_at_its_end() {
    let _g = guards();
    let mut app = setup();
    app.panes[0].glide.scroll.stop();
    crate::scroll::scroll_pane(&mut app.panes[0], 40);
    let from = (0..60).map(|i| format!("para {i:02} end"));
    let shown = crate::chatplace::placed_lines(chat(&mut app), 60, 24);
    let text: Vec<String> = shown
        .iter()
        .map(|(_, l)| l.iter().map(|c| c.c).collect())
        .collect();
    let first = from
        .clone()
        .find(|p| text.iter().any(|t| t.contains(p)))
        .unwrap();
    point(&mut app, &first, 0);
    press(&mut app, PLAIN);
    let last = f32::from(app.panes[0].grid.rows) - 1.0;
    at_row(&mut app, last);
    app.selection_drag();
    assert!(ticks(&mut app, 1_000, 600) > 3);
    assert_eq!(chat(&mut app).scroll, 0, "the live bottom");
    release(&mut app);
    let text = copied();
    assert!(text.starts_with(&first), "{text:?}");
    assert!(text.ends_with("para 59 end"), "the whole of the last line");
}

#[test]
fn inside_the_transcript_a_held_drag_scrolls_nothing() {
    let _g = guards();
    let mut app = setup();
    crate::scroll::scroll_pane(&mut app.panes[0], 20);
    let back = chat(&mut app).scroll;
    at_row(&mut app, 4.0);
    press(&mut app, PLAIN);
    // The transcript's own first row, under the header.
    at_row(&mut app, 1.0);
    app.selection_drag();
    assert_eq!(ticks(&mut app, 1_000, 60), 0);
    assert_eq!(chat(&mut app).scroll, back);
}

#[test]
fn a_short_transcript_sits_on_the_composer_and_a_popup_keeps_its_rows() {
    let _g = guards();
    let mut app = setup();
    let c = chat(&mut app);
    c.messages.clear();
    c.push_capped(msg("coder", "alpha beta"));
    let g = app.panes[0].grid;
    // Pulled past its first line it takes that whole.
    point(&mut app, "beta", 3);
    press(&mut app, PLAIN);
    at_row(&mut app, 2.0);
    app.selection_drag();
    release(&mut app);
    let text = copied();
    assert!(
        text.starts_with('\u{258d}') && text.ends_with("alpha beta"),
        "{text:?}"
    );
    let c = chat(&mut app);
    let (top, rows) = c.sel_rows(g).expect("a transcript");
    let last = (0, top + rows - 1);
    c.find = Some(crate::chatfind::ChatFind {
        query: "beta".into(),
        ..Default::default()
    });
    assert!(!c.sel_press(last, g), "by cells under a popup");
    c.find = None;
    assert!(c.sel_press(last, g));
}
