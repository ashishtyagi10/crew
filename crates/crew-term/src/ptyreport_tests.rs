use super::*;
use crate::model::GridSize;
use crate::{resume_report, ProgState, Resume};

fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs()
}

#[test]
fn split_takes_one_whole_7501_or_7577_sequence_only() {
    assert_eq!(
        split("\x1b]7501;state=done\x1b\\"),
        Some((Osc::Status, &b"state=done"[..], 2))
    );
    assert_eq!(
        split("\x1b]7577;pid=1\x07"),
        Some((Osc::Resume, &b"pid=1"[..], 1))
    );
    for bad in [
        "\x1b]7501;state=done",                 // no terminator
        "\x1b]52;c;aGk=\x07",                   // another OSC
        "\x1b]7501;state=done\x07\x1b]0;x\x07", // a second sequence
        "\x1b]7501;state=done\x1b[2J\x07",      // an escape inside
        "7501;state=done\x07",                  // no introducer
    ] {
        assert_eq!(split(bad), None, "{bad:?}");
    }
    let long = format!("\x1b]7501;state=done:msg={}\x07", "a".repeat(MAX_PAYLOAD));
    assert_eq!(split(&long), None);
}

#[cfg(unix)]
#[test]
fn a_status_report_sets_the_record_and_a_query_is_refused() {
    let mut term = PtyTerm::spawn(GridSize { cols: 40, rows: 10 }, "sh").unwrap();
    term.accept_report("\x1b]7501;state=working\x1b\\").unwrap();
    assert_eq!(
        term.status().get("").map(|r| r.state),
        Some(ProgState::Working)
    );
    assert!(term.accept_report("\x1b]7501;?\x1b\\").is_err());
    // Nothing owed to the program's input.
    assert_eq!(term.core.take_replies(), None);
    assert!(term
        .accept_report("\x1b]7501;state=nonsense\x1b\\")
        .is_err());
    assert!(term.accept_report("\x1b]0;title\x07").is_err());
}

/// The socket path is no weaker than the pty: only the pane's own token
/// signs, and the owner must be the pane's process or under it.
#[cfg(unix)]
#[test]
fn a_resume_report_needs_the_panes_token_and_an_owner_in_the_pane() {
    let mut term = PtyTerm::spawn(GridSize { cols: 40, rows: 10 }, "sh").unwrap();
    let pid = term.child.process_id().unwrap();
    let argv = vec!["claude".to_string(), "--resume".into(), "u-1".into()];
    let set = Resume::Set {
        argv: &argv,
        cwd: None,
    };

    let wrong = resume_report("not-the-token", pid, now(), set).unwrap();
    term.accept_report(&wrong).unwrap();
    assert!(term.resume_records().is_empty(), "a foreign token signed");

    let token = term.token.as_ref().unwrap().expose().to_string();
    let outside = resume_report(&token, std::process::id(), now(), set).unwrap();
    term.accept_report(&outside).unwrap();
    assert!(
        term.resume_records().is_empty(),
        "an owner outside the pane"
    );

    let good = resume_report(&token, pid, now(), set).unwrap();
    term.accept_report(&good).unwrap();
    let recs = term.resume_records();
    assert_eq!(recs.len(), 1);
    assert_eq!(recs[0].argv, argv);

    let clear = resume_report(&token, pid, now() + 1, Resume::Clear).unwrap();
    term.accept_report(&clear).unwrap();
    assert!(term.resume_records().is_empty(), "clear did not clear");
}
