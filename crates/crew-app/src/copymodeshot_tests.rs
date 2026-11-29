//! Copy mode as a window, dark and light: a selection under way, the caret
//! lit at its end, the legend over the pane's last row.
//!
//! `CREW_SHOT_DIR=<dir> cargo test -p crew-app --bin crew copy_mode_shot -- --ignored`
use crate::pane::PaneContent;
use crew_term::TermModel;
use crew_theme::ThemeId;
use winit::keyboard::{Key, ModifiersState};

const TEXT: &str = "\x1b[1;32m   Compiling\x1b[0m crew-app v0.30.32 (/Users/you/code/crew)\r\n\
     \x1b[1;33mwarning\x1b[0m: unused variable: `cols`\r\n\
     \x1b[1;31merror[E0433]\x1b[0m: cannot find `table` in `md`\r\n\
     \x1b[2m   --> crates/crew-app/src/md/fold.rs:25:28\x1b[0m\r\n\
     \x1b[1;31merror[E0599]\x1b[0m: no method named `fold` found\r\n\
     Error: 2 previous errors; 1 warning emitted\r\n\
     \x1b[32m   Finished\x1b[0m test profile in crew 4.2s\r\n\
     test result: ok. 4048 passed; 0 failed; 133 ignored\r\n\
     \x1b[32m\u{276f}\x1b[0m cargo test -p crew-app 2>&1 | grep error";

#[test]
#[ignore = "needs a GPU adapter; writes PNGs"]
fn copy_mode_shot() {
    let _a = crate::palette::test_guard();
    let _g = crate::appearanceguard::theme_test_guard();
    for id in [ThemeId::PaperDark, ThemeId::PaperLight, ThemeId::Porcelain] {
        let prep = |app: &mut crate::app::CrewApp| {
            app.panes.push(crate::glassworkshot_tests::shell());
            app.focused = 0;
            // Lay the window out first: the pane is resized to its card, and
            // a resize drops any selection made before it.
            app.build_frame();
            if let PaneContent::Terminal(t) = &mut app.panes[0].content {
                t.pty.feed(b"\x1b[2J\x1b[H");
                t.pty.feed(TEXT.as_bytes());
            }
            app.copy_mode_toggle();
            // Up to the first error, select its line and the next two words.
            for k in "kkkkkk0v".chars().chain("jjwwe".chars()) {
                let key = Key::Character(k.to_string().as_str().into());
                assert!(app.copy_mode_event(&key, true, ModifiersState::empty()));
            }
        };
        let name = format!("copymode-{}", id.as_str());
        let shot = crate::crtglassshot_tests::window_with(&name, id, 1.0, &[], &prep);
        if shot.is_none() {
            eprintln!("no GPU adapter - skipping (this is a skip, not a pass)");
            return;
        }
    }
    crate::palette::set_accent(crate::palette::DEFAULT_ACCENT);
}
