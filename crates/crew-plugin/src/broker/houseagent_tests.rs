use super::super::registry::Registry;
use super::super::{specialists, testenv};
use super::*;

fn smith_of(model: &str, overrides: &[(&str, &str)]) -> Vec<Box<dyn Adapter>> {
    let overrides = overrides
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();
    let provider = Arc::new(crew_hive::MockProvider { reply: "hi".into() });
    let mut agents = Vec::new();
    fill(&mut agents, (provider, model.to_string()), &overrides);
    agents
}

#[test]
fn a_provider_with_nobody_on_the_roster_gets_smith() {
    let _env = testenv::mock("hi");
    assert_eq!(Registry::discover().names(), [NAME]);
    assert!(
        specialists::load().is_empty(),
        "smith is not a specialist this project invented"
    );
}

#[test]
fn a_saved_specialist_means_no_smith() {
    let _env = testenv::mock_with_specialists("hi", testenv::TRIO);
    assert_eq!(
        Registry::discover().names(),
        ["planner", "coder", "reviewer"]
    );
}

#[test]
fn without_a_provider_there_is_no_smith_to_run() {
    let _env = testenv::no_provider();
    // Whatever CLIs this machine has installed may be there; smith may not.
    let names = Registry::discover().names();
    assert!(!names.contains(&NAME.to_string()), "{names:?}");
}

#[test]
fn smith_runs_the_providers_model_unless_one_is_pinned() {
    assert_eq!(smith_of("m-1", &[])[0].model(), "m-1");
    assert_eq!(smith_of("m-1", &[(NAME, "m-2")])[0].model(), "m-2");
    assert_eq!(smith_of("m-1", &[("coder", "m-2")])[0].model(), "m-1");
}

#[test]
fn a_dial_to_smith_once_others_took_over_is_a_plain_message() {
    let to = |text: &str, names: &[&str]| {
        addressed(text.into(), || {
            names.iter().map(|n| n.to_string()).collect()
        })
    };
    assert_eq!(to("@smith fix the test", &["coder"]), "fix the test");
    assert_eq!(to("@Smith  fix it", &["coder"]), "fix it");
    // On the roster it is a dial, and nobody else's name is touched.
    let dial = "@smith fix the test";
    assert_eq!(to(dial, &[NAME]), dial);
    for kept in [
        "@smithy go",
        "@coder ask @smith why",
        "@smith",
        "fix @smith",
    ] {
        assert_eq!(to(kept, &["coder"]), kept);
    }
}

/// The name must be one a user can dial, and not one the pane or `crew exec`
/// reads as the harness talking: an answer under that name is never printed.
#[test]
fn the_name_can_be_dialled_and_is_not_the_harness() {
    assert_eq!(crew_hive::agentname::slug(NAME).as_deref(), Some(NAME));
    assert_eq!(crew_hive::agentname::role_clamp(ROLE), ROLE);
    assert!(!["agent smith", "crew", "system", "broker"].contains(&NAME));
}
