//! `@claude`, `@codex` and `@opencode` through the real broker, for each kind of requester a host
//! can name. Each is a program with tools of its own that crew does not see, so a phone or a
//! schedule could have one run any command, though crew's own `sys:run` was refused to it.
#![cfg(unix)]
mod common;
use common::{messages, run_broker_paced, unique_dir, PluginEvent};

/// A stand-in that writes down what it was started with, and answers.
fn fake(dir: &std::path::Path, name: &str) {
    use std::os::unix::fs::PermissionsExt;
    let at = dir.join(name);
    let log = dir.join("started.log");
    let answer = match name {
        "claude" => {
            r#"{"type":"result","subtype":"success","is_error":false,"result":"fake answer\n@done","session_id":"s","usage":{}}"#
        }
        "opencode" => r#"{"type":"text","text":"fake answer\n@done"}"#,
        _ => "fake answer",
    };
    let script = format!(
        "#!/bin/sh\nprintf '%s\\n' \"$* env=$OPENCODE_CONFIG_CONTENT\" >> '{}'\nprintf '%s\\n' '{answer}'\n",
        log.display()
    );
    std::fs::write(&at, script).unwrap();
    std::fs::set_permissions(&at, std::fs::Permissions::from_mode(0o755)).unwrap();
}

/// `@to hello` for `who`, with a stand-in for `agent`: what that was started with, and everything
/// said, and the agents on hand. `@own` is a manifest's agent, whose command is `codex`.
fn send(who: Option<&str>, agent: &str, to: &str) -> (String, String, Vec<String>) {
    let d = unique_dir("remotecli");
    fake(&d, agent);
    let manifests = d.join(".crew/agents");
    std::fs::create_dir_all(&manifests).unwrap();
    let own = r#"{"name":"own","command":"codex","args":["exec","{}"]}"#;
    std::fs::write(manifests.join("own.json"), own).unwrap();
    let home = d.to_str().unwrap();
    let path = format!("{home}:/usr/bin:/bin");
    let mut env = vec![
        ("HOME", home),
        ("XDG_CONFIG_HOME", home),
        ("PATH", path.as_str()),
    ];
    env.extend(who.map(|w| ("CREW_REQUESTER", w)));
    let line = serde_json::json!({"type": "send", "channel": "crew", "text": format!("@{to} hello"), "seq": 7});
    let ev = run_broker_paced(
        &d,
        &env,
        &[(r#"{"type":"hello","v":1}"#, 0), (&line.to_string(), 1_500)],
    );
    let said: Vec<String> = messages(&ev).into_iter().map(|(_, t)| t).collect();
    let started = std::fs::read_to_string(d.join("started.log")).unwrap_or_default();
    let on_hand = ev.iter().rev().find_map(|e| match e {
        PluginEvent::Roster { agents, .. } => Some(agents.iter().map(|a| a.name.clone()).collect()),
        _ => None,
    });
    (started, said.join("\n"), on_hand.unwrap_or_default())
}

/// What only a locked run is started with.
const LOCKS: [(&str, &str); 3] = [
    ("claude", "--tools Read,Grep,Glob --strict-mcp-config"),
    ("codex", "--sandbox read-only --ignore-rules"),
    ("opencode", r#""*":"deny""#),
];

#[test]
fn a_cli_keeps_its_hands_for_the_pane_and_only_reads_for_anyone_else() {
    std::thread::scope(|s| {
        for (agent, lock) in LOCKS {
            for who in [None, Some("pane")] {
                s.spawn(move || {
                    let (started, said, _) = send(who, agent, agent);
                    assert!(started.contains("hello"), "{agent} {who:?}: {said}");
                    assert!(!started.contains(lock), "{agent} {who:?}: {started}");
                    assert!(!started.contains("Nobody is at"), "{agent}: {started}");
                    assert!(said.contains("fake answer"), "{agent} {who:?}: {said}");
                });
            }
            for who in ["channel:telegram:42", "trigger:w1", "chanel:x"] {
                s.spawn(move || {
                    let (started, said, _) = send(Some(who), agent, agent);
                    assert!(started.contains("hello"), "{agent} {who}: {said}");
                    assert!(started.contains(lock), "{agent} {who}: {started}");
                    assert!(started.contains("Nobody is at"), "{agent}: {started}");
                    // The way left to change a file is crew's own tool, behind its gate.
                    assert!(started.contains("- sys:edit "), "{agent} {who}: {started}");
                    assert!(said.contains("fake answer"), "{agent} {who}: {said}");
                });
            }
        }
    });
}

#[test]
fn a_manifests_own_command_is_not_started_for_a_schedule_and_the_answer_says_so() {
    let (started, said, on_hand) = send(Some("trigger:w1"), "codex", "own");
    // Whoever is first is dialled when nobody was picked.
    assert_eq!(on_hand, ["codex", "own"]);
    // Crew asks codex by itself whether it is signed in; that is not the task.
    assert!(!started.contains("hello"), "it was started: {started}");
    assert!(said.contains("@own did not run"), "{said}");
    let (started, said, on_hand) = send(None, "codex", "own");
    assert_eq!(on_hand, ["own", "codex"]);
    assert!(started.contains("hello"), "{said}");
}
