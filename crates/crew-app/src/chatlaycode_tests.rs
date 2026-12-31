//! What a selection copies where the layout put rows and cells of its own:
//! a code block's label and closing row, a heading's badge and rule, a tab.
use super::tests::{dragged, guards, told};
use crate::app::CrewApp;
use crate::gridmark::tests::{copied, drag, point, press, release, washed, PLAIN};
use crate::pane::PaneContent;

#[test]
fn a_block_dragged_from_its_label_to_its_closing_row_is_the_code_alone() {
    let _g = guards();
    let mut app = told("run:\n\n```sh\ncd crew\n\nls target\n```\n\nthen look");
    let (.., ch) = app.content_px(0).unwrap();
    point(&mut app, "cd crew", 0);
    app.cursor.1 -= ch;
    press(&mut app, PLAIN);
    point(&mut app, "ls target", 8);
    app.cursor.1 += ch;
    app.selection_drag();
    release(&mut app);
    // No line break at its end: a shell would run it as it is pasted.
    assert_eq!(copied(), "cd crew\n\nls target");
    assert_eq!(washed(&mut app), "cdcrewlstarget");
}

#[test]
fn a_block_copied_with_the_prose_around_it_brings_no_blank_lines_of_its_own() {
    let _g = guards();
    let text = "run:\n\n```sh\ncd crew\n```\n\nthen look";
    let want = "run:\n\ncd crew\n\nthen look";
    assert_eq!(dragged(text, "run:", "then look"), want);
}

#[test]
fn a_closing_row_with_the_caret_of_a_reply_on_it_is_still_no_line() {
    let _g = guards();
    let mut rows = crate::chatbody::body_lines("```sh\nls\n```", 20, (1, 2, 3), false);
    crate::chatreveal::push_caret(&mut rows, 1, 20);
    let none: Vec<bool> = rows.iter().map(super::no_line).collect();
    assert_eq!(none, [true, false, true]);
}

#[test]
fn a_tab_is_copied_as_a_tab() {
    let _g = guards();
    let code = "func f() {\n\treturn a\n\t\tb\tc\n}";
    let text = format!("top\n\n```go\n{code}\n```\n\nend.");
    assert_eq!(
        dragged(&text, "top", "end."),
        format!("top\n\n{code}\n\nend.")
    );
}

#[test]
fn an_accent_is_copied_with_its_letter_and_no_further() {
    let _g = guards();
    let text = "cafe\u{301} noir";
    assert_eq!(dragged(text, "caf", "noir"), text);
    let mut app = told(text);
    // From the space after it: the accent is the letter's.
    point(&mut app, "caf", 4);
    press(&mut app, PLAIN);
    point(&mut app, "noir", 3);
    app.selection_drag();
    release(&mut app);
    assert_eq!(copied(), " noir");
}

#[test]
fn a_heading_is_copied_without_its_badge_and_rule() {
    let _g = guards();
    let text = "top\n\n# Title\n\nend.";
    assert_eq!(dragged(text, "top", "end."), "top\n\nTitle\n\nend.");
}

#[test]
fn an_indent_is_lit_as_far_as_it_is_copied() {
    let _g = guards();
    let mut app = told("top\n\n```sh\n    cargo test\nls\n```\n\nend.");
    drag(&mut app, ("top", 0), ("end.", 3), PLAIN);
    let bg = crate::gridsel::wash();
    let lit = |app: &mut CrewApp, word: &str| {
        let text = app.pane_selection_text(0).unwrap();
        let want = text.lines().find(|l| l.contains(word)).unwrap().len();
        let PaneContent::Chat(c) = &app.panes[0].content else {
            unreachable!()
        };
        let g = app.panes[0].grid;
        let cells = crate::chatview::art(c, g.cols, g.rows, 2.0).0;
        let row = |r: u16| cells.iter().filter(move |x| x.row == r);
        let at = (0..g.rows)
            .find(|&r| row(r).map(|x| x.c).collect::<String>().contains(word))
            .unwrap();
        (row(at).filter(|x| x.bg == bg).count(), want)
    };
    assert_eq!(lit(&mut app, "cargo test"), (14, 14));
    assert_eq!(lit(&mut app, "ls"), (2, 2));
}
