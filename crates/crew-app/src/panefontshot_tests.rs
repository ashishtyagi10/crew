//! The shot: two shells side by side, the left one's text half again the
//! window's size (`/font pane`), so the eye can check what the tests say —
//! the cards match, only the text inside differs.
//!
//! `#[ignore]`d (needs a GPU adapter):
//! `cargo test -p crew-app --bin crew two_shells_two_sizes -- --ignored --test-threads=1`
use crate::app::CrewApp;
use crew_render::TextSize;
use crew_term::TermModel;

const TEXT: &[u8] = b"$ ls -la\r\ndrwxr-xr-x  12 crew  staff   384 Dec 12 src\r\n\
-rw-r--r--   1 crew  staff  4096 Dec 12 Cargo.toml\r\n$ echo the quick brown fox\r\n\
the quick brown fox\r\n$ ";

#[test]
#[ignore = "needs a GPU adapter"]
fn two_shells_two_sizes() {
    let _g = crate::app::theme_test_guard();
    let (w, h, font) = (1200u32, 500u32, 16.0f32);
    let px = crate::shotdraw_tests::draw(w, h, font, |cw, ch| {
        let mut app = CrewApp {
            geo_override: Some((cw, ch, w as f32, h as f32, 1.0)),
            ..Default::default()
        };
        let grid = crew_term::GridSize { cols: 40, rows: 10 };
        app.panes = (0..2)
            .map(|_| crate::pane::spawn_pane("sh", "sh", grid, None).unwrap())
            .collect();
        app.input.focused = false;
        super::set(app.panes[0].uid, Some(font * 1.5));
        let leading = ch / font;
        super::resolve(&app.panes, 1.0, |px| TextSize::measured(px, leading, 1.0));
        app.reconcile_grid();
        app.build_frame();
        for p in &mut app.panes {
            if let crate::pane::PaneContent::Terminal(t) = &mut p.content {
                t.cmd = None;
                t.pty.feed(TEXT);
            }
        }
        app.build_frame()
    });
    let Some(px) = px else {
        eprintln!("no GPU adapter — skipped");
        return;
    };
    crate::shotdraw_tests::write_png("pane_font_two_sizes", &px, w, h);
}
