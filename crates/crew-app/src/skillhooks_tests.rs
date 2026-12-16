use super::*;
use crate::hookagent::Agent::Claude;
use crate::skillhookstate::{state, HookState};

/// A settings file shaped like a real one: other hooks (Rex's among them),
/// `permissions`, keys out of alphabetical order, a float and unicode.
pub(crate) const FIXTURE: &str = r#"{
  "env": {
    "COLORTERM": "truecolor"
  },
  "permissions": {
    "allow": [
      "Bash(git status:*)"
    ],
    "deny": []
  },
  "hooks": {
    "PreToolUse": [
      {
        "matcher": "Skill",
        "hooks": [
          {
            "type": "command",
            "command": "bash ~/.claude/statusline-command.sh --hook"
          }
        ]
      }
    ],
    "UserPromptSubmit": [
      {
        "hooks": [
          {
            "type": "command",
            "command": "bash ~/.claude/statusline-command.sh --hook"
          }
        ]
      }
    ],
    "SessionStart": [
      {
        "hooks": [
          {
            "type": "command",
            "command": "/bin/sh -c 'rex __internal session-start --agent claude 2>/dev/null || true'",
            "timeout": 5
          }
        ]
      }
    ]
  },
  "statusLine": {
    "type": "command",
    "padding": 0.5
  },
  "theme": "dark — ünïcode",
  "autoCompactEnabled": true
}
"#;

fn parse(t: &str) -> Json {
    Json::parse(t).unwrap()
}

fn keys(j: &Json) -> Vec<&str> {
    match j {
        Json::Obj(kv) => kv.iter().map(|(k, _)| k.as_str()).collect(),
        _ => vec![],
    }
}

#[test]
fn the_fixture_prints_back_byte_for_byte() {
    // The round trips below compare text, so the printer must not be what
    // changes it.
    assert_eq!(parse(FIXTURE).pretty(), FIXTURE);
}

#[test]
fn setup_then_remove_gives_back_the_same_file() {
    let before = parse(FIXTURE);
    let after = strip(Claude, &install(Claude, &before).unwrap()).unwrap();
    assert_eq!(after, before);
    assert_eq!(after.pretty(), FIXTURE);
    // From a file with no hooks at all, remove takes the key away again.
    let bare = parse("{\n  \"b\": 1,\n  \"a\": 2\n}\n");
    assert_eq!(
        strip(Claude, &install(Claude, &bare).unwrap())
            .unwrap()
            .pretty(),
        bare.pretty()
    );
}

#[test]
fn setup_keeps_key_order_and_the_users_groups() {
    let j = install(Claude, &parse(FIXTURE)).unwrap();
    assert_eq!(keys(&j), keys(&parse(FIXTURE)));
    let hooks = j.get("hooks").unwrap();
    assert_eq!(
        keys(hooks),
        [
            "PreToolUse",
            "UserPromptSubmit",
            "SessionStart",
            "SessionEnd"
        ]
    );
    // crew's group comes after the user's, which is untouched.
    let Some(Json::Arr(groups)) = hooks.get("SessionStart") else {
        panic!()
    };
    assert_eq!(groups.len(), 2);
    let Some(Json::Arr(orig)) = parse(FIXTURE)
        .get("hooks")
        .unwrap()
        .get("SessionStart")
        .cloned()
    else {
        panic!()
    };
    assert_eq!(groups[0], orig[0]);
    assert_eq!(
        groups[1],
        Json::Obj(vec![(
            "hooks".into(),
            Json::Arr(vec![entry(Claude, "SessionStart")])
        )])
    );
}

#[test]
fn setup_twice_is_setup_once() {
    let once = install(Claude, &parse(FIXTURE)).unwrap();
    assert_eq!(install(Claude, &once).unwrap(), once);
}

#[test]
fn state_counts_only_crews_hooks_and_wants_all_of_them_exact() {
    assert_eq!(state(Claude, &parse(FIXTURE)), Ok(HookState::Missing));
    assert_eq!(state(Claude, &parse("{}")), Ok(HookState::Missing));
    let on = install(Claude, &parse(FIXTURE)).unwrap();
    assert_eq!(state(Claude, &on), Ok(HookState::Current));
    // An older crew's timeout, or one event short, is outdated.
    let stop = "\"crew hook claude SessionEnd 2>/dev/null || true\",\n            \"timeout\": ";
    let old = on
        .pretty()
        .replace(&format!("{stop}5"), &format!("{stop}9"));
    assert_ne!(old, on.pretty(), "the fixture edit must land");
    assert_eq!(state(Claude, &parse(&old)), Ok(HookState::Outdated));
    let short = on
        .pretty()
        .replace("crew hook claude SessionEnd 2>/dev/null || true", "true");
    assert_eq!(state(Claude, &parse(&short)), Ok(HookState::Outdated));
    // A doubled crew hook is not current either.
    let doubled = parse(&on.pretty().replace(
        "crew hook claude SessionEnd 2>/dev/null || true",
        "crew hook claude SessionStart 2>/dev/null || true",
    ));
    assert_eq!(state(Claude, &doubled), Ok(HookState::Outdated));
}

#[test]
fn remove_leaves_what_it_did_not_empty() {
    for t in [
        "{\"hooks\": {}}",
        "{\"hooks\": {\"Stop\": []}}",
        "{\"x\": [1, 2.5, null]}",
    ] {
        assert_eq!(strip(Claude, &parse(t)).unwrap(), parse(t), "{t}");
    }
    // A user hook sharing a group with crew's keeps the group.
    let shared = r#"{"hooks": {"Stop": [{"hooks": [
        {"type": "command", "command": "crew hook claude Stop 2>/dev/null || true"},
        {"type": "command", "command": "say done"}]}]}}"#;
    let want = r#"{"hooks": {"Stop": [{"hooks": [{"type": "command", "command": "say done"}]}]}}"#;
    assert_eq!(strip(Claude, &parse(shared)).unwrap(), parse(want));
}

#[test]
fn a_file_of_another_shape_is_refused() {
    for t in ["[]", "3", "{\"hooks\": []}", "{\"hooks\": \"x\"}"] {
        assert!(install(Claude, &parse(t)).is_err(), "{t}");
        assert!(strip(Claude, &parse(t)).is_err(), "{t}");
        assert!(state(Claude, &parse(t)).is_err(), "{t}");
    }
    assert!(install(Claude, &parse("{\"hooks\": {\"SessionEnd\": {}}}")).is_err());
}

#[path = "skillhooks_agents_tests.rs"]
mod agents;
