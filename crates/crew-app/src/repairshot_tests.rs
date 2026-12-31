//! A failing check and the pass crew takes at it, as the transcript shows them (`broker::repairmade`).
use crate::chatlayout::Message;
use crate::chatshot_tests::live_pane;
use crate::shotgpu_tests::shot_at;

const RECEIPT: &str =
    "task #3: 1 file changed (+4 \u{2212}1): ~ crates/crew-theme/src/lib.rs\n```diff\n-    (r, g, b)\n+    (b, g, r)\n```";

fn smith(text: &str) -> Message {
    Message {
        sender: "agent smith".into(),
        text: text.into(),
        ts: String::new(),
        meta: String::new(),
        usage: None,
        expanded: false,
    }
}

/// A check that failed, and the pass crew took at it: the turn's receipt, the pass's answer, and
/// the pass's own receipt with the second verdict in it.
///
/// `CREW_SHOT_DIR=<dir> cargo test -p crew-app --bin crew repair_pass_shot -- --ignored`
#[test]
#[ignore = "needs a GPU adapter; writes PNGs"]
fn repair_pass_shot() {
    let _a = crate::palette::test_guard();
    let _g = crate::app::theme_test_guard();
    let made = "task #3 repair pass \u{b7} 1 file changed (+1 \u{2212}1): ~ crates/crew-theme/src/ratio.rs\n```diff\n-    a\n+    b\n```";
    for (name, id) in [
        ("repair-light", crew_theme::ThemeId::PaperLight),
        ("repair-glass-night", crew_theme::ThemeId::GlassNight),
    ] {
        crew_theme::set_theme(id);
        crate::palette::set_accent(crew_theme::theme().accent_default);
        let mut p = live_pane();
        p.messages.truncate(1);
        p.messages.push(smith(RECEIPT));
        for note in [
            "check: cargo test \u{2014} FAILED\ntest ratio_is_symmetric ... FAILED",
            "taking one pass at it \u{2014} say \u{201c}don't fix it yourself\u{201d} to stop this",
        ] {
            assert!(p.file_in_receipt("agent smith", note));
        }
        p.messages.push(Message {
            sender: "coder \u{2192} user".into(),
            ..smith("The ratio divided by the darker channel. It now takes the lighter one first.")
        });
        p.messages.push(smith(made));
        let green = "check: cargo test \u{2014} passed after one pass";
        assert!(p.file_in_receipt("agent smith", green));
        for w in [470, 700] {
            let shot = format!("{name}-{w}");
            if shot_at(&shot, w, 640, 13.0, "crew", |cols, rows, aspect| {
                crate::chatview::art(&p, cols, rows, aspect)
            })
            .is_none()
            {
                eprintln!("no GPU adapter \u{2014} skipping (this is a skip, not a pass)");
                return;
            }
        }
    }
    crate::palette::set_accent(crate::palette::DEFAULT_ACCENT);
}

/// A check killed at its limit, and one the user stopped with what the turn's own runs prove under
/// it: in the receipt, and no pass after either.
///
/// `CREW_SHOT_DIR=<dir> cargo test -p crew-app --bin crew unfinished_check_shot -- --ignored`
#[test]
#[ignore = "needs a GPU adapter; writes PNGs"]
fn unfinished_check_shot() {
    let _a = crate::palette::test_guard();
    let _g = crate::app::theme_test_guard();
    let late = "check: cargo test (from AGENTS.md) \u{2014} did not finish\n\
                timed out after 120s; command killed \u{2014} raise it with CREW_SYS_TIMEOUT_MS; it had printed:\n\
                test wire::reads_a_frame ... ok\n\
                test wire::reads_two ... ok\n\
                test pool::drains_on_drop has been running for over 60 seconds";
    let stopped = "check: cargo test (from AGENTS.md) \u{2014} stopped";
    let proof = "! not checked: nothing was built or tested after the last edit";
    let (light, night) = (
        crew_theme::ThemeId::PaperLight,
        crew_theme::ThemeId::GlassNight,
    );
    for (name, id, said) in [
        ("late-light", light, &[late][..]),
        ("late-glass-night", night, &[late]),
        ("stopped-light", light, &[stopped, proof]),
        ("stopped-glass-night", night, &[stopped, proof]),
    ] {
        crew_theme::set_theme(id);
        crate::palette::set_accent(crew_theme::theme().accent_default);
        let mut p = live_pane();
        p.messages.truncate(1);
        p.messages.push(smith(RECEIPT));
        for line in said {
            assert!(p.file_in_receipt("agent smith", line));
        }
        for w in [470, 700] {
            let draw = |cols, rows, aspect| crate::chatview::art(&p, cols, rows, aspect);
            if shot_at(&format!("{name}-{w}"), w, 640, 13.0, "crew", draw).is_none() {
                eprintln!("no GPU adapter \u{2014} skipping (this is a skip, not a pass)");
                return;
            }
        }
    }
    crate::palette::set_accent(crate::palette::DEFAULT_ACCENT);
}
