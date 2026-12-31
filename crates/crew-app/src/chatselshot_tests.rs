//! What a selection lights in a transcript, looked at: the text and its
//! marks, not the margin, a code field's padding or a wrapped row's indent.
use crate::chatmsgs::tests::msg;
use crate::shotgpu_tests::shot_at;

const REPLY: &str = "# Gate\n\nThe gate runs the whole workspace, and one flaky test is enough to stop it, \
so run the slow half on its own first:\n\n- the app's own tests, which are most of them and take \
the longest\n- the broker's\n\n```sh\n    cargo test --workspace --no-fail-fast --package crew-app \
-- --nocapture\nls target\n```\n\n> A gate that is red for no reason is soon a gate nobody reads.\n\nThen push.";

/// `CREW_SHOT_DIR=<dir> cargo test -p crew-app --bin crew chat_selection_shot -- --ignored`
#[test]
#[ignore = "needs a GPU adapter; writes PNGs"]
fn chat_selection_shot() {
    let _a = crate::palette::test_guard();
    let _g = crate::app::theme_test_guard();
    crate::motion::set_level(crate::motion::MotionLevel::Off);
    for (name, id) in [
        ("sel-light", crew_theme::ThemeId::PaperLight),
        ("sel-glass-night", crew_theme::ThemeId::GlassNight),
    ] {
        crew_theme::set_theme(id);
        crate::palette::set_accent(crew_theme::theme().accent_default);
        let mut p = crate::chat::tests::pane();
        p.push_capped(msg("user", "how do I run the gate?"));
        p.push_capped(msg("coder", REPLY));
        let drawn = shot_at(name, 470, 640, 13.0, "crew", |cols, rows, aspect| {
            let g = crew_term::GridSize { cols, rows };
            let (top, n) = p.sel_rows(g).expect("a transcript");
            // From the first line of the reply to its last.
            let first = (top..top + n).find(|&r| {
                p.sel_press((1, r), g);
                p.sel_run((1, r), g, crate::gridmark::Grain::Line);
                p.sel_text(cols)
                    .is_some_and(|t| t.trim_start().starts_with("Gate"))
            });
            p.sel_press((1, first.expect("the reply")), g);
            p.sel_to((cols - 1, top + n - 1), g);
            p.sel_release(cols);
            eprintln!("--- copied\n{}\n---", p.sel_text(cols).unwrap_or_default());
            crate::chatview::art(&p, cols, rows, aspect)
        });
        if drawn.is_none() {
            eprintln!("no GPU adapter \u{2014} skipping (this is a skip, not a pass)");
            return;
        }
    }
    crate::palette::set_accent(crate::palette::DEFAULT_ACCENT);
}
