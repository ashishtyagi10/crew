//! Off-screen render of the turn bar on a busy crew pane: the ribbon (no
//! plan) and the stepper (a plan), on a glass page and a paper one.
//!
//! `#[ignore]`d (needs a GPU adapter, writes PNGs, sleeps ~5 s to let a
//! turn's phases fall on the real animation clock):
//! `CREW_SHOT_DIR=<dir> cargo test -p crew-app --bin crew turnbar_shot -- --ignored`
use crate::chat::ChatPane;
use crew_hive::tools::todowire::{Step, StepState};
use crew_hive::HiveEvent;
use crew_plugin::PluginEvent;

fn call(label: &str) -> PluginEvent {
    PluginEvent::Hive {
        event: HiveEvent::ToolCall {
            agent: crew_hive::AgentId::minted("claude"),
            label: label.into(),
            args: "{}".into(),
        },
    }
}

/// A turn some seconds in: thought, read, edited, now running — or, with
/// `tools` false, the commonest turn: thinking all the way.
fn busy_pane(tools: bool) -> ChatPane {
    let mut p = crate::chatshot_tests::live_pane();
    p.awaiting = true;
    p.track_turn();
    let nap = |ms| std::thread::sleep(std::time::Duration::from_millis(ms));
    nap(1_200);
    if !tools {
        nap(3_800);
        return p;
    }
    p.heard(&call("Read"));
    nap(1_500);
    p.heard(&call("Edit"));
    nap(900);
    p.heard(&call("Bash"));
    nap(1_400);
    p
}

#[test]
#[ignore = "needs a GPU adapter; writes PNGs"]
fn turnbar_shot() {
    let _a = crate::palette::test_guard();
    let _g = crate::app::theme_test_guard();
    let s = |text: &str, state| Step {
        text: text.into(),
        state,
    };
    for (name, id) in [
        ("turnbar-glass", crew_theme::ThemeId::GlassNight),
        ("turnbar-paper", crew_theme::ThemeId::PaperLight),
    ] {
        crew_theme::set_theme(id);
        crate::palette::set_accent(crew_theme::theme().accent_default);
        let thinking = busy_pane(false);
        crate::shotgpu_tests::shot_at(
            &format!("{name}-think"),
            700,
            760,
            13.0,
            "crew",
            |c, r, a| crate::chatview::art(&thinking, c, r, a),
        );
        let mut pane = busy_pane(true);
        for (suffix, plan) in [("", false), ("-plan", true)] {
            if plan {
                pane.checklist = vec![
                    s("read the failing test", StepState::Done),
                    s("find the root cause", StepState::Done),
                    s("fix it", StepState::Active),
                    s("re-run the suite", StepState::Pending),
                ];
            }
            let shot = crate::shotgpu_tests::shot_at(
                &format!("{name}{suffix}"),
                700,
                760,
                13.0,
                "crew",
                |cols, rows, aspect| crate::chatview::art(&pane, cols, rows, aspect),
            );
            if shot.is_none() {
                eprintln!("no GPU adapter — skipping (this is a skip, not a pass)");
                return;
            }
        }
    }
}
