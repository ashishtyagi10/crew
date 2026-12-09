//! OSC 9 / 777 notifications and 9;4 progress (split from `osc`).
use super::*;

fn fed(bytes: &[u8]) -> OscScanner {
    let mut s = OscScanner::default();
    s.feed(bytes);
    s
}

/// The iTerm2/ConEmu spelling: everything after `9;` is the message.
#[test]
fn osc_9_carries_a_notification_a_program_asked_for() {
    let mut s = fed(b"\x1b]9;build finished\x07");
    assert_eq!(
        s.take_notify(),
        Some((String::new(), "build finished".to_string(), false))
    );
    assert_eq!(s.take_notify(), None, "the same notification fired twice");
}

/// The other spelling, which is what most Linux tooling emits.
#[test]
fn osc_777_carries_a_title_and_a_body() {
    let mut s = fed(b"\x1b]777;notify;tests;42 passed\x1b\\");
    assert_eq!(
        s.take_notify(),
        Some(("tests".to_string(), "42 passed".to_string(), false))
    );
    // A title on its own is still worth showing.
    let mut only = fed(b"\x1b]777;notify;done\x07");
    assert_eq!(
        only.take_notify(),
        Some(("done".to_string(), String::new(), false))
    );
    // …and something that is not a notify request is not one.
    assert_eq!(fed(b"\x1b]777;other;x\x07").take_notify(), None);
}

/// An empty message is not a notification — a program clearing its own
/// state must not put an empty toast on the canvas.
#[test]
fn an_empty_message_is_not_a_notification() {
    assert_eq!(fed(b"\x1b]9;\x07").take_notify(), None);
    assert_eq!(fed(b"\x1b]9;   \x07").take_notify(), None);
    assert_eq!(fed(b"\x1b]777;notify;;\x07").take_notify(), None);
}

/// `9;4` is progress, not a message — the two share an OSC number and
/// telling them apart is the whole of this branch.
#[test]
fn osc_9_4_is_progress_rather_than_a_message() {
    let mut s = fed(b"\x1b]9;4;1;40\x07");
    assert_eq!(
        s.progress(),
        Some(Progress {
            percent: Some(40),
            alarm: false
        })
    );
    assert_eq!(s.take_notify(), None, "progress was shown as a toast");
}

#[test]
fn every_state_in_the_ladder_reads_as_what_it_means() {
    // 3 = indeterminate: working, with no number to show.
    assert_eq!(
        fed(b"\x1b]9;4;3;0\x07").progress(),
        Some(Progress {
            percent: None,
            alarm: false
        })
    );
    // 2 = error, 4 = warning: both keep their percentage and raise it.
    for state in *b"24" {
        let seq = [b"\x1b]9;4;".as_slice(), &[state], b";80\x07"].concat();
        assert_eq!(
            fed(&seq).progress(),
            Some(Progress {
                percent: Some(80),
                alarm: true
            }),
            "state {}",
            state as char
        );
    }
    // 0 = remove: the bar goes away.
    assert_eq!(fed(b"\x1b]9;4;0;0\x07").progress(), None);
    let mut cleared = fed(b"\x1b]9;4;1;50\x07");
    cleared.feed(b"\x1b]9;4;0;0\x07");
    assert_eq!(cleared.progress(), None, "the bar outlived its program");
}

/// Out-of-range and malformed percentages must not panic or lie.
#[test]
fn a_nonsense_percentage_is_clamped_or_ignored() {
    assert_eq!(
        fed(b"\x1b]9;4;1;250\x07")
            .progress()
            .and_then(|p| p.percent),
        Some(100)
    );
    assert_eq!(fed(b"\x1b]9;4;1;abc\x07").progress(), None);
    assert_eq!(fed(b"\x1b]9;4;1\x07").progress(), None);
}

/// A sequence split across two reads is still one sequence — the whole
/// reason this is a state machine and not a search.
#[test]
fn a_sequence_split_across_chunks_is_still_recognised() {
    let mut s = OscScanner::default();
    s.feed(b"\x1b]9;4;1;");
    s.feed(b"75\x07");
    assert_eq!(s.progress().and_then(|p| p.percent), Some(75));
}

/// The OSC 7 path still works — it shares every byte of this machine.
#[test]
fn the_working_directory_report_is_unaffected() {
    let mut s = fed(b"\x1b]7;file://host/tmp/x\x07");
    assert_eq!(
        s.take_cwd().as_deref(),
        Some(std::path::Path::new("/tmp/x"))
    );
}
