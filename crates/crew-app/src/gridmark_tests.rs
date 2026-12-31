//! Shift+click in panes made of screen cells, through the calls the mouse
//! events make and in their order, at words found in the built frame.
use crate::app::CrewApp;
use crate::chatmsgs::tests::msg;
use crate::pane::{Pane, PaneContent};
use crate::pointer::prog::app_tests::{app_with, term_pane};
use winit::keyboard::ModifiersState;

pub(crate) const PLAIN: ModifiersState = ModifiersState::empty();
pub(crate) const SHIFT: ModifiersState = ModifiersState::SHIFT;

pub(crate) fn with(content: PaneContent) -> Pane {
    let mut p = term_pane(None);
    p.content = content;
    p
}

pub(crate) fn chat_pane() -> Pane {
    let mut chat = crate::chat::tests::pane();
    chat.push_capped(msg("coder", "alpha beta gamma delta\n\nsecond line here"));
    let lines: Vec<String> = (1..=14).map(|n| format!("folded{n} row")).collect();
    chat.push_capped(msg("crew", &lines.join("\n")));
    with(PaneContent::Chat(chat))
}

pub(crate) fn chat() -> CrewApp {
    let app = app_with(vec![chat_pane()], true, 0);
    crate::sysclip::put("untouched".into());
    app
}

pub(crate) fn say(app: &mut CrewApp, text: &str) {
    let PaneContent::Chat(c) = &mut app.panes[0].content else {
        unreachable!()
    };
    c.push_capped(msg("coder", text));
}

pub(crate) fn expanded(app: &CrewApp) -> bool {
    match &app.panes[0].content {
        PaneContent::Chat(c) => c.messages[1].expanded,
        _ => unreachable!(),
    }
}

/// Put the pointer on the `nth` glyph of `word`, where the frame drew it.
pub(crate) fn point(app: &mut CrewApp, word: &str, nth: usize) {
    let scenes = app.build_frame();
    let (cw, ch) = (8.0, 17.0);
    let hit = scenes.iter().find_map(|s| {
        let mut cells: Vec<_> = s.cells.iter().map(|c| (c.row, c.col, c.c)).collect();
        cells.sort_unstable();
        let text: Vec<char> = cells.iter().map(|c| c.2).collect();
        let want: Vec<char> = word.chars().collect();
        let i = text.windows(want.len()).position(|w| w == want)?;
        let (row, col, _) = cells[i + nth];
        Some((
            s.x + cw * (f32::from(col) + 0.5),
            s.y + ch * (f32::from(row) + 0.5),
        ))
    });
    app.cursor = hit.unwrap_or_else(|| panic!("no scene shows {word:?}"));
    app.cursor_in = true;
}

/// A left press where the pointer is, as `events.rs` makes it.
pub(crate) fn press(app: &mut CrewApp, mods: ModifiersState) {
    app.mods = mods.into();
    // Shift goes down first, and the pane with the keys hears it.
    let grid = app.panes[0].grid;
    let shift = winit::keyboard::Key::Named(winit::keyboard::NamedKey::Shift);
    match &mut app.panes[0].content {
        PaneContent::Chat(c) if mods == SHIFT => {
            c.on_typed(
                crate::chatkeys::chat_key(&shift, true, true, false),
                ".".as_ref(),
            );
        }
        PaneContent::Inbox(p) if mods == SHIFT => drop(p.press(&shift, grid.cols, grid.rows)),
        _ => {}
    }
    if app.inbox_click_at_cursor() {
        return;
    }
    let fold_armed = app.plan_press_at_cursor() || app.fold_press_at_cursor();
    if let Some(i) = app.selection_press() {
        app.click_gesture(i, fold_armed);
        app.card_press(i);
    }
}

pub(crate) fn release(app: &mut CrewApp) {
    let dragged = app.selection_release();
    let swapped = app.card_drop();
    app.click_release(dragged || swapped);
}

pub(crate) fn click(app: &mut CrewApp, word: &str, nth: usize, mods: ModifiersState) {
    point(app, word, nth);
    press(app, mods);
    release(app);
}

pub(crate) fn drag(
    app: &mut CrewApp,
    from: (&str, usize),
    to: (&str, usize),
    mods: ModifiersState,
) {
    point(app, from.0, from.1);
    press(app, mods);
    point(app, to.0, to.1);
    app.selection_drag();
    release(app);
}

pub(crate) fn selected(app: &CrewApp) -> Option<String> {
    app.pane_selection_text(0)
}

pub(crate) fn copied() -> String {
    crate::sysclip::text().unwrap_or_default()
}

/// The glyphs the frame washes in the selection colour, in reading order.
pub(crate) fn washed(app: &mut CrewApp) -> String {
    let wash = crate::gridsel::wash();
    let scenes = app.build_frame();
    let cells = scenes.iter().flat_map(|s| s.cells.iter());
    let mut lit: Vec<_> = cells
        .filter(|c| c.bg == wash && c.c != ' ')
        .map(|c| (c.row, c.col, c.c))
        .collect();
    lit.sort_unstable();
    lit.into_iter().map(|c| c.2).collect()
}

#[test]
fn a_click_then_a_shift_click_selects_what_lies_between() {
    let _g = crate::app::theme_test_guard();
    let _h = crate::linkhover::test_guard();
    let mut app = chat();
    click(&mut app, "beta", 0, PLAIN);
    assert_eq!((selected(&app), washed(&mut app)), (None, String::new()));
    assert_eq!(copied(), "untouched");
    click(&mut app, "gamma", 4, SHIFT);
    assert_eq!(copied(), "beta gamma");
    assert_eq!(
        washed(&mut app),
        "betagamma",
        "what is lit is what is copied"
    );
    // Again, the other way: it still runs from the first click.
    click(&mut app, "alpha", 0, SHIFT);
    assert_eq!(copied(), "alpha b");
    click(&mut app, "second", 5, SHIFT);
    let text = copied();
    assert!(
        text.starts_with("beta gamma delta\n") && text.ends_with("second"),
        "{text:?}"
    );
}

#[test]
fn a_double_clicks_words_stay_whole_either_way_and_a_triples_lines() {
    let _g = crate::app::theme_test_guard();
    let _h = crate::linkhover::test_guard();
    let mut app = chat();
    drag(&mut app, ("beta", 0), ("beta", 3), PLAIN);
    click(&mut app, "gamma", 4, SHIFT);
    assert_eq!(copied(), "beta gamma", "a drag is carried on");
    click(&mut app, "beta", 1, PLAIN);
    click(&mut app, "beta", 1, PLAIN);
    assert_eq!(copied(), "beta");
    click(&mut app, "gamma", 2, SHIFT);
    assert_eq!(copied(), "beta gamma");
    click(&mut app, "alpha", 2, SHIFT);
    assert_eq!(copied(), "alpha beta", "the first word is not lost");
    for _ in 0..3 {
        click(&mut app, "gamma", 1, PLAIN);
    }
    click(&mut app, "second", 2, SHIFT);
    let text = copied();
    assert!(
        text.contains("alpha beta gamma delta") && text.contains("second line here"),
        "{text:?}"
    );
}

#[test]
fn a_shift_drag_starts_a_selection_of_its_own_and_is_extended_next() {
    let _g = crate::app::theme_test_guard();
    let _h = crate::linkhover::test_guard();
    let mut app = chat();
    click(&mut app, "alpha", 0, PLAIN);
    drag(&mut app, ("gamma", 0), ("gamma", 4), SHIFT);
    assert_eq!(copied(), "gamma");
    click(&mut app, "delta", 4, SHIFT);
    assert_eq!(copied(), "gamma delta");
}
