//! A window narrowed until a shell's card has no room for its text. The
//! core cannot hold a wide character in one column: printing one panicked,
//! and shrinking a pane that already showed one never returned.
//!
//! Each test asks for the size BEFORE any wide text is on screen, so a lost
//! floor fails here instead of hanging the suite.
use super::term_pane;
use crate::app::CrewApp;
use crate::pane::PaneContent;
use crew_term::TermModel;

const CELL: (f32, f32) = (8.0, 17.0);

fn app_with_a_shell() -> CrewApp {
    let mut app = CrewApp::default();
    app.config.show_nav = true;
    app.config.nav_collapsed = false;
    app.panes = vec![term_pane()];
    app.input.focused = false;
    app
}

/// Draw a frame with the window `w` px wide; the shell's columns after it.
fn at_width(app: &mut CrewApp, w: f32) -> u16 {
    app.geo_override = Some((CELL.0, CELL.1, w, 720.0, 1.0));
    app.reconcile_grid();
    // Already in its tile: the card is at its size on this frame, no glide.
    let (_, placed) = app.placed_grid().expect("a frame");
    app.panes[0].rect = placed.full[0].1;
    app.build_frame();
    app.panes[0].grid.cols
}

fn show(app: &mut CrewApp, text: &str) {
    let PaneContent::Terminal(t) = &mut app.panes[0].content else {
        panic!("a shell pane");
    };
    std::io::Write::write_all(&mut t.input, text.as_bytes()).unwrap();
    let till = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while !t.pty.last_line().is_some_and(|l| l.contains("end")) {
        assert!(std::time::Instant::now() < till, "cat never echoed");
        t.pty.try_read();
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}

#[test]
fn a_window_narrower_than_its_nav_keeps_a_shell_with_wide_text() {
    let _g = crate::appearanceguard::theme_test_guard();
    let mut app = app_with_a_shell();
    assert!(at_width(&mut app, 1280.0) > 40);
    for w in [180.0, 100.0, 1.0] {
        assert!(at_width(&mut app, w) >= 2, "floor lost at {w}");
    }
    at_width(&mut app, 1280.0);
    show(&mut app, "日本語 👍 end");
    for w in [180.0, 100.0, 1.0] {
        assert_eq!(at_width(&mut app, w), 2, "at {w}");
    }
    assert!(at_width(&mut app, 1280.0) > 40);
    let PaneContent::Terminal(t) = &app.panes[0].content else {
        panic!("a shell pane");
    };
    let (text, _) = t.pty.buffer_text(crew_term::TextRead {
        history: true,
        unwrap: true,
        cap: 100,
    });
    assert!(text.contains("日本語 👍 end"), "{text:?}");
}
