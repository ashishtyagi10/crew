//! Clicks on a document being read, and what ends its selection.
use super::tests::*;
use crate::app::CrewApp;
use crate::viewmouse::tests::{click, guards, point, press, PLAIN, SHIFT};
use crate::viewpane::detect::Format;

#[test]
fn clicks_in_a_row_take_the_word_and_the_whole_wrapped_line() {
    let _g = guards();
    let long = format!("let words = \"{}\";", "abcdefg ".repeat(40));
    let mut app = setup(
        Format::Code { lang: "rust" },
        &format!("one\n{long}\nthree"),
    );
    click(&mut app, "words", 1, PLAIN);
    click(&mut app, "words", 1, PLAIN);
    assert_eq!(crate::sysclip::text().as_deref(), Some("words"));
    click(&mut app, "words", 1, PLAIN);
    assert_eq!(crate::sysclip::text().as_deref(), Some(long.as_str()));
    // Its continued rows are the same line, and no mark of the wrap is lit.
    assert!(lit(&app).len() > 1 && !lit(&app).concat().contains('\u{21aa}'));
}

/// Shift+click carries on from the mark; Shift+drag starts one of its own.
#[test]
fn a_shift_drag_starts_over_where_it_was_pressed() {
    let _g = guards();
    let mut app = code(30);
    click(&mut app, "row_001", 0, PLAIN);
    point(&mut app, "row_004", 0);
    press(&mut app, SHIFT);
    point(&mut app, "row_005", 6);
    app.selection_drag();
    app.selection_release();
    let want = "row_004 = 4;\nlet row_005";
    assert_eq!(crate::sysclip::text().as_deref(), Some(want));
}

/// A server's note is no line of the file, but its words can be had.
#[test]
fn a_double_click_on_a_servers_note_takes_its_word() {
    let _g = guards();
    let mut app = code(5);
    let at = |character| crew_lsp::Position { line: 1, character };
    let diag = crew_lsp::Diagnostic {
        range: crew_lsp::Range {
            start: at(0),
            end: at(3),
        },
        severity: crew_lsp::Severity::Error,
        message: "unexpected thing".into(),
        source: None,
    };
    view(&mut app).lsp = crate::viewpane::lspjob::Lsp::On(vec![diag]);
    click(&mut app, "unexpected", 1, PLAIN);
    click(&mut app, "unexpected", 1, PLAIN);
    assert_eq!(crate::sysclip::text().as_deref(), Some("unexpected"));
    click(&mut app, "unexpected", 1, PLAIN);
    let line = crate::sysclip::text().unwrap();
    assert!(line.ends_with("\u{2191} unexpected thing"), "{line:?}");
}

/// Under a short file there is no line to take.
#[test]
fn clicks_below_the_text_take_nothing() {
    let _g = guards();
    let mut app = code(3);
    let last = rows(&app) - 2.0;
    at(&mut app, 8.0, last);
    for _ in 0..3 {
        press(&mut app, PLAIN);
        app.selection_release();
    }
    assert_eq!(crate::sysclip::text().as_deref(), Some("untouched"));
}

/// A line number is the screen's: a double click on it still takes it.
#[test]
fn a_double_click_on_a_line_number_takes_the_number() {
    let _g = guards();
    let mut app = code(30);
    at(&mut app, 4.0, 4.0);
    press(&mut app, PLAIN);
    app.selection_release();
    press(&mut app, PLAIN);
    app.selection_release();
    assert_eq!(crate::sysclip::text().as_deref(), Some("5"));
    assert!(!app.panes[0].own_sel());
}

/// The heading kept over the first row, and the search's own row, are not
/// the lines under them.
#[test]
fn rows_drawn_over_the_document_are_not_it() {
    let _g = guards();
    let body: Vec<String> = (0..90).map(|i| format!("word{i:02} here\n")).collect();
    let mut app = setup(Format::Markdown, &format!("# Head\n\n{}", body.join("\n")));
    view(&mut app).scroll = 40;
    assert_eq!(app.panes[0].own_sel_reach(), None, "nothing is held");
    click(&mut app, "Head", 1, PLAIN);
    click(&mut app, "Head", 1, PLAIN);
    assert_eq!(crate::sysclip::text().as_deref(), Some("Head"));
    app.last_click = None;
    // Dragged off the heading, it is the text that is taken, from its first line.
    let (all, n) = (rows(&app), app.panes[0].grid.rows);
    at(&mut app, 3.0, 0.0);
    press(&mut app, PLAIN);
    at(&mut app, 39.0, 3.0);
    app.selection_drag();
    app.selection_release();
    assert!(
        app.cell_sel.is_none(),
        "no cells to be left behind by a scroll"
    );
    let got = crate::sysclip::text().unwrap();
    // Line 40, `word19`, is the one the heading hides.
    assert!(got.starts_with("\nword20"), "{got}");
    at(&mut app, 3.0, all - 2.0);
    press(&mut app, PLAIN);
    assert_eq!(app.panes[0].own_sel_reach(), Some((1, n)));
    at(&mut app, 3.0, 0.0);
    app.selection_drag();
    hold(&mut app, 1_000, 10);
    assert!(
        view(&mut app).scroll < 40,
        "on the heading it has left the text"
    );
    app.selection_release();
    let v = view(&mut app);
    v.search = Some(crate::viewpane::search::Search::new(
        "zzz".into(),
        Vec::new(),
    ));
    v.scroll = 0;
    click(&mut app, "/zzz", 1, PLAIN);
    click(&mut app, "/zzz", 1, PLAIN);
    assert_eq!(crate::sysclip::text().as_deref(), Some("/zzz"));
}

#[test]
fn one_selection_at_a_time_and_none_once_it_is_edited_or_copied() {
    let _g = guards();
    let mut app = code(30);
    let select = |app: &mut CrewApp| {
        click(app, "row_002", 0, PLAIN);
        click(app, "row_003", 6, SHIFT);
        assert!(text(app).is_some());
        app.last_click = None;
    };
    select(&mut app);
    app.input.focused = false;
    assert!(app.run_ctrl_key(crate::ctrlpane::CtrlKey::Copy));
    assert!(
        text(&app).is_none() && lit(&app).is_empty(),
        "Ctrl+C took it"
    );
    select(&mut app);
    let g = app.panes[0].grid;
    view(&mut app).edit_here(g.cols, g.rows);
    assert!(
        !app.panes[0].own_sel(),
        "editing has a selection of its own"
    );
    view(&mut app).stop_editing();
    select(&mut app);
    click(&mut app, "row_005", 0, PLAIN);
    assert!(text(&app).is_none(), "a plain click clears it");
    select(&mut app);
    app.drop_own_sels(Some(1));
    assert!(text(&app).is_none(), "a press in another pane clears it");
}
