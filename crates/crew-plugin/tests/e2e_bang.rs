//! `!cmd` through the real broker binary, for each kind of requester a host can name. A daemon
//! hands a broker what a phone or a schedule said, word for word, so a line that starts with `!`
//! used to be a shell command from anyone who could write to it.
mod common;
use common::{messages, run_broker_paced, unique_dir, PluginEvent};

/// `text` sent to a broker working for `who` (`None`: nobody was named, as a pane's is).
/// Whether `ran.txt` was made, everything said after the banner, and what the ledger holds.
fn send(who: Option<&str>, text: &str) -> (bool, Vec<PluginEvent>, String) {
    let d = unique_dir("bang");
    let home = d.to_str().unwrap();
    let mut env = vec![
        ("CREW_BROKER_MOCK_REPLY", "hello from the mock\n@done"),
        // The ledger lives under it; the developer's own is not a test's to write.
        ("HOME", home),
        ("XDG_CONFIG_HOME", home),
        ("PATH", "/usr/bin:/bin"),
    ];
    env.extend(who.map(|w| ("CREW_REQUESTER", w)));
    let line = serde_json::json!({"type": "send", "channel": "crew", "text": text, "seq": 7});
    // The command runs on a thread the broker does not wait for when its input ends.
    let ev = run_broker_paced(&d, &env, &[(&line.to_string(), 1_000)]);
    let made = d.join("ran.txt");
    let end = std::time::Instant::now() + std::time::Duration::from_secs(2);
    while !made.exists() && std::time::Instant::now() < end {
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    let ledger = ["crew", "Library/Application Support/crew"]
        .map(|p| std::fs::read_to_string(d.join(p).join("ledger.jsonl")).unwrap_or_default());
    (made.exists(), ev, ledger.concat())
}

/// Without this, the refusals below could pass because nothing ever ran.
#[cfg(unix)]
#[test]
fn a_shell_line_from_the_pane_runs() {
    for who in [None, Some("pane")] {
        let (ran, ..) = send(who, "!touch ran.txt");
        assert!(ran, "{who:?}");
    }
}

/// Unix only: Windows' config folder does not follow `HOME`, so there the refusals would be
/// written to the developer's own ledger. `bang::refused` is tested everywhere.
#[cfg(unix)]
#[test]
fn a_shell_line_from_anyone_else_does_not_run_and_says_so() {
    // At once: each waits out the time a command would have had to run in.
    std::thread::scope(|s| {
        for who in ["channel:telegram:42", "trigger:w1", "chanel:telegram:42"] {
            s.spawn(move || refused(who));
        }
    });
}

#[cfg(unix)]
fn refused(who: &str) {
    let (ran, ev, ledger) = send(Some(who), "!touch ran.txt");
    assert!(!ran, "{who} ran a shell command");
    // A phone is sent the messages and nothing else.
    let said = messages(&ev);
    assert!(
        said.iter()
            .any(|(_, t)| t.contains("typed in its own window")),
        "{who}: {said:?}"
    );
    let end = ev.iter().find_map(|e| match e {
        PluginEvent::Answered { seq: 7, ok, .. } => Some(*ok),
        _ => None,
    });
    assert_eq!(end, Some(false), "{who}: a host that waits is told");
    assert!(
        ledger.contains(who.split(':').next_back().unwrap())
            && ledger.contains("!touch ran.txt")
            && ledger.contains("denied"),
        "{who}: {ledger}"
    );
}

/// `![` is also how `[ -f x ]` is negated in a shell, so only a whole picture is one.
#[test]
fn a_message_that_starts_with_a_picture_is_a_message() {
    let (_, ev, _) = send(None, "![shot](a.png) what is wrong here?");
    let said = messages(&ev);
    assert!(said.iter().all(|(s, _)| s != "shell"), "{said:?}");
    assert!(
        said.iter().any(|(_, t)| t.contains("hello from the mock")),
        "{said:?}"
    );
}
