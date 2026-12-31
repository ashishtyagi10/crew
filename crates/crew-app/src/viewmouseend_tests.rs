//! How a held button ends in a viewer pane being edited: let go, taken away by
//! another press, or under a key.
use super::tests::{click, guards, point, press, selected, setup, PLAIN, SHIFT};

/// The markers wait for the release, which reaches the document through the
/// grid's own; so does a drag a program's press took away.
#[test]
fn letting_go_shows_the_markers() {
    let _g = guards();
    for dropped in [false, true] {
        let mut app = setup("intro\n\nplain **bold** tail\n", true);
        point(&mut app, "tail", 1);
        press(&mut app, PLAIN);
        point(&mut app, "plain bold tail", 0);
        match dropped {
            true => app.drop_drag(),
            false => drop(app.selection_release()),
        }
        point(&mut app, "plain **bold** tail", 0);
    }
}

/// Esc under a held button ends the drag: carried on, it became a selection
/// of screen cells, and letting go copied it.
#[test]
fn esc_under_the_button_ends_the_drag() {
    let _g = guards();
    let mut app = setup("alpha beta gamma delta\n", true);
    app.input.focused = false;
    point(&mut app, "beta", 0);
    press(&mut app, PLAIN);
    let esc = winit::keyboard::Key::Named(winit::keyboard::NamedKey::Escape);
    assert!(app.view_edit_input(&esc, true, PLAIN));
    point(&mut app, "gamma", 3);
    app.selection_drag();
    app.selection_release();
    assert!(app.cell_sel.is_none());
    assert_eq!(crate::sysclip::text().as_deref(), Some("untouched"));
}

/// A Shift+click is no click of a run: the next plain one starts its own.
#[test]
fn a_shift_click_breaks_the_run() {
    let _g = guards();
    let mut app = setup("alpha beta gamma delta\n", true);
    click(&mut app, "beta", 1, PLAIN);
    click(&mut app, "gamma", 1, SHIFT);
    click(&mut app, "beta", 1, PLAIN);
    assert_eq!(selected(&mut app), None);
}

/// A pane's half of the slip a double click forgives (`docwin::mouse` has the
/// window's): the first click showed the `**` and moved the text along.
#[test]
fn a_hand_that_slips_on_a_double_click_keeps_the_word() {
    let _g = guards();
    let mut app = setup("intro\n\nplain **bold** tail\n", true);
    point(&mut app, "tail", 0);
    press(&mut app, PLAIN);
    app.selection_release();
    press(&mut app, PLAIN);
    assert_eq!(selected(&mut app).as_deref(), Some("tail"));
    app.cursor.0 += 8.0;
    app.selection_drag();
    assert!(app.drag.is_some_and(|d| d.moved), "it did slip a cell");
    assert_eq!(selected(&mut app).as_deref(), Some("tail"));
}
