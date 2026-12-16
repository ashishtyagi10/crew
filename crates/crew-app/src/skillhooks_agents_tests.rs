//! Each agent's hooks found by its own lead, and crew's hooks in Codex's
//! hooks.json (resume plan B4).
use super::*;
use crate::hookagent::Agent::Codex;

#[test]
fn every_command_is_found_again_by_its_lead() {
    for e in Claude.events() {
        assert!(is_crews(Claude, &entry(Claude, e)), "{e}");
    }
    let user = Json::Obj(vec![(
        "command".into(),
        Json::string("echo crew hook claude Stop"),
    )]);
    assert!(!is_crews(Claude, &user));
}

/// Codex's own hooks.json as found on this Mac: Rex's group, with its
/// `/bin/sh -c` wrapper and a `statusMessage`.
const CODEX_FIXTURE: &str = r#"{
  "hooks": {
    "SessionStart": [
      {
        "hooks": [
          {
            "type": "command",
            "command": "/bin/sh -c 'rex __internal session-start --agent codex 2>/dev/null || true'",
            "timeout": 5,
            "statusMessage": "Loading Rex terminal context"
          }
        ]
      }
    ]
  }
}
"#;

#[test]
fn codex_setup_adds_only_session_start_and_remove_gives_the_file_back() {
    let before = parse(CODEX_FIXTURE);
    assert_eq!(before.pretty(), CODEX_FIXTURE);
    let on = install(Codex, &before).unwrap();
    let text = on.pretty();
    assert!(
        text.contains("crew hook codex SessionStart 2>/dev/null || true"),
        "{text}"
    );
    assert!(!text.contains("SessionEnd"), "{text}");
    assert!(!text.contains("crew hook claude"), "{text}");
    assert_eq!(state(Codex, &on), Ok(HookState::Current));
    assert_eq!(state(Claude, &on), Ok(HookState::Missing));
    assert_eq!(install(Codex, &on).unwrap(), on, "twice is once");
    assert_eq!(strip(Codex, &on).unwrap().pretty(), CODEX_FIXTURE);
    // Removing claude's hooks leaves codex's alone.
    assert_eq!(strip(Claude, &on).unwrap(), on);
}

#[test]
fn each_agents_lead_finds_only_its_own_entries() {
    for e in Codex.events() {
        assert!(is_crews(Codex, &entry(Codex, e)), "{e}");
        assert!(!is_crews(Claude, &entry(Codex, e)), "{e}");
    }
    for e in Claude.events() {
        assert!(!is_crews(Codex, &entry(Claude, e)), "{e}");
    }
}
