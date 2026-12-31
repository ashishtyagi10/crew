//! What a selection in a transcript copies: the message's lines, whatever
//! the pane's width made of them.
use super::{unwrapped, Lay};
use crate::app::CrewApp;
use crate::chatmsgs::tests::msg;
use crate::gridmark::tests::{click, copied, drag, point, press, release, washed, with, PLAIN};
use crate::pane::PaneContent;
use crate::pointer::prog::app_tests::app_with;

const PROSE: &str = "Alpha wraps because it is a good deal longer than any pane this \
narrow could hold on one row, so it goes on and on until it gets to its omega.";
const CODE: &str = "    cargo test --workspace --no-fail-fast --package crew-app --package \
crew-term -- --nocapture --test-threads 1  # done";

pub(super) fn guards() -> impl Sized {
    let g = (
        crate::app::theme_test_guard(),
        crate::linkhover::test_guard(),
    );
    crate::motion::set_level(crate::motion::MotionLevel::Off);
    g
}

/// A window with one chat, narrow enough to wrap, that was told `text`.
pub(super) fn told(text: &str) -> CrewApp {
    let mut chat = crate::chat::tests::pane();
    chat.push_capped(msg("coder", text));
    let beside = (0..2).map(|_| with(PaneContent::Chat(crate::chat::tests::pane())));
    let panes = std::iter::once(with(PaneContent::Chat(chat))).chain(beside);
    let mut app = app_with(panes.collect(), false, 0);
    crate::sysclip::put("untouched".into());
    app.build_frame();
    app
}

/// `text` dragged over from the start of `from` to the end of `to`.
pub(super) fn dragged(text: &str, from: &str, to: &str) -> String {
    let mut app = told(text);
    let end = to.chars().count() - 1;
    drag(&mut app, (from, 0), (to, end), PLAIN);
    copied()
}

#[test]
fn a_wrapped_paragraph_is_copied_as_the_one_line_it_is() {
    let _g = guards();
    assert_eq!(dragged(PROSE, "Alpha", "omega."), PROSE);
    let two = format!("{PROSE}\nBeta is next.\n\nGamma ends.");
    assert_eq!(
        dragged(&two, "Alpha", "Gamma ends."),
        two,
        "its own breaks stay"
    );
}

#[test]
fn a_command_too_long_for_the_pane_is_copied_ready_to_run() {
    let _g = guards();
    let text = format!("run:\n\n```sh\ncd crew\n{CODE}\nls\n```\n\nthen look");
    let want = format!("cd crew\n{CODE}\nls");
    let got = dragged(&text, "cd crew", "ls ");
    assert_eq!(got, want);
}

#[test]
fn a_list_and_a_quote_lose_the_indent_of_the_wrap_and_keep_their_marks() {
    let _g = guards();
    let list = dragged(&format!("top\n\n- {PROSE}\n- Beta"), "top", "Beta");
    let lines: Vec<&str> = list.lines().collect();
    assert_eq!(lines.len(), 4, "{list}");
    assert!(lines[2].ends_with(PROSE), "{list}");
    assert_eq!(lines[2].chars().count(), PROSE.len() + 2, "{list}");
    let quote = dragged(&format!("top\n\n> {PROSE}\n\nend."), "top", "end.");
    let lines: Vec<&str> = quote.lines().collect();
    assert_eq!(lines.len(), 5, "{quote}");
    assert!(lines[2].ends_with(PROSE), "{quote}");
}

#[test]
fn raw_text_keeps_its_indent_and_loses_the_wrap() {
    let _g = guards();
    let mut app = told(&format!("one\n{CODE}\nend."));
    let PaneContent::Chat(c) = &mut app.panes[0].content else {
        unreachable!()
    };
    c.show_source = true;
    app.build_frame();
    drag(&mut app, ("one", 0), ("end.", 3), PLAIN);
    assert_eq!(copied(), format!("one\n{CODE}\nend."));
}

#[test]
fn what_is_lit_is_what_is_copied() {
    let _g = guards();
    let mut app = told(&format!("top\n\n```sh\n{CODE}\n```\n\nend."));
    drag(&mut app, ("top", 0), ("end.", 3), PLAIN);
    let bare = |s: &str| s.split_whitespace().collect::<String>();
    assert_eq!(washed(&mut app), bare(&copied()));
    let none = |c: char| !copied().contains(c);
    assert!(none('\u{21aa}') && none('\u{2590}'), "{}", copied());
}

#[test]
fn a_triple_click_takes_the_whole_of_a_wrapped_line() {
    let _g = guards();
    let mut app = told(&format!("one\n{PROSE}\nend."));
    // From its last row, and from its first.
    for word in ["omega.", "Alpha"] {
        // Off the last run: a press here would be a fourth of it.
        click(&mut app, "end.", 0, PLAIN);
        for _ in 0..3 {
            click(&mut app, word, 1, PLAIN);
        }
        assert_eq!(copied(), PROSE, "{word}");
    }
}

#[test]
fn a_line_drag_up_onto_a_blank_row_keeps_the_line_it_began_on() {
    let _g = guards();
    let mut app = told("zulu");
    let PaneContent::Chat(c) = &mut app.panes[0].content else {
        unreachable!()
    };
    c.push_capped(msg("planner", PROSE));
    app.build_frame();
    click(&mut app, "Alpha", 1, PLAIN);
    click(&mut app, "Alpha", 1, PLAIN);
    press(&mut app, PLAIN);
    point(&mut app, "Alpha", 1);
    let (.., ch) = app.content_px(0).unwrap();
    // Over the card's header, on the gap between the two cards.
    app.cursor.1 -= 2.0 * ch;
    app.selection_drag();
    release(&mut app);
    let text = copied();
    assert!(text.ends_with(PROSE), "{text:?}");
    assert!(!text.contains("zulu"), "{text:?}");
}

#[test]
fn wide_characters_and_cards_with_a_wrap_of_their_own_are_one_line_too() {
    let _g = guards();
    // No space to break at: cut by display width, twice over.
    let wide = "\u{65e5}\u{672c}\u{8a9e}".repeat(20);
    let text = format!("top\n{wide}\nend.");
    assert_eq!(dragged(&text, "top", "end."), text);
    let swarm = "swarm \u{b7} 1 task \u{b7} 1 done\n 1 \u{2713} coder  ".to_string() + PROSE;
    let got = dragged(&swarm, "swarm", "omega.");
    assert_eq!(got.lines().count(), 2, "{got}");
    assert!(got.ends_with(PROSE), "{got}");
    let review = crate::reviewshot_tests::REVIEW;
    let rows = crate::chatbody::body_lines(review, 40, (1, 2, 3), false);
    let on = rows.iter().filter(|r| super::goes_on(r).is_some()).count();
    let told = rows.iter().map(|r| {
        let cols = super::text_cols(r);
        let text = r.iter().zip(cols).filter(|(_, c)| c.is_some());
        let text: String = text.map(|(c, _)| c.c).collect();
        (super::goes_on(r), text.trim_end().to_string())
    });
    let text = unwrapped(told);
    assert!(on > 0);
    let one = |l: &str| l.contains("swaps r and b, so every derived ink is wrong on a warm page");
    assert!(text.lines().any(one), "{text}");
}

#[test]
fn the_trunk_of_a_thread_is_not_text() {
    let _g = guards();
    let mut line = crate::chatbody::body_lines("ab", 20, (1, 2, 3), false).remove(0);
    crate::chattrunk::hang(std::slice::from_mut(&mut line));
    assert_eq!(super::text_cols(&line), [None, Some(1), Some(2)]);
}

#[test]
fn the_blanks_a_wrap_took_come_back_once() {
    let on = |s: &str| match Lay::on(&s.chars().collect::<Vec<_>>()) {
        Lay::On(n) => Some(usize::from(n)),
        _ => None,
    };
    let join =
        |rows: &[(Option<usize>, &str)]| unwrapped(rows.iter().map(|(on, s)| (*on, s.to_string())));
    assert_eq!(join(&[(None, "a"), (on("a  "), "b")]), "a  b");
    assert_eq!(join(&[(None, "a"), (on("a"), "b")]), "ab", "cut in a word");
    // A row of nothing but blanks is counted by the row after it.
    let blank = [(None, "a"), (on("a "), ""), (on("a     "), "b")];
    assert_eq!(join(&blank), "a     b");
    assert_eq!(join(&[(None, "a"), (on("a "), ""), (None, "b")]), "a\nb");
    // A selection begun on the second row has nothing to join it to.
    assert_eq!(join(&[(on("a "), "b"), (None, "c")]), "b\nc");
}
