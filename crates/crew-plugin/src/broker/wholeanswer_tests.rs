use super::{fan, swarm};
use crate::PluginEvent;

const CUT: &str = "Reading it:\n\nstopped \u{2014} the model's next reply failed: 429";

fn parts(of: &[(&str, &str)]) -> Vec<(String, String)> {
    of.iter().map(|(n, t)| ((*n).into(), (*t).into())).collect()
}

fn said(ev: PluginEvent) -> (String, bool) {
    match ev {
        PluginEvent::Answer { text, whole, .. } => (text, whole),
        other => panic!("not an answer: {other:?}"),
    }
}

#[test]
fn several_parts_stand_under_their_names_and_one_stands_alone() {
    let two = parts(&[("Read the API", "3 calls\n"), ("Read the docs", "2 calls")]);
    let text = "## Read the API\n3 calls\n\n## Read the docs\n2 calls";
    assert_eq!(said(swarm(&two, false)), (text.into(), true));
    assert_eq!(said(fan(&two)), (text.into(), true));
    assert_eq!(said(fan(&two[..1])), ("3 calls".into(), true));
}

/// A script reads this one, so no part is cut to a prompt's budget.
#[test]
fn a_long_part_is_whole() {
    let long = "word ".repeat(20_000);
    let (text, _) = said(swarm(&parts(&[("a", &long), ("b", "x")]), false));
    assert!(text.contains(long.trim()), "{} chars", text.len());
}

#[test]
fn a_lost_worker_or_a_part_that_is_no_answer_is_not_the_whole() {
    let two = parts(&[("a", "3 calls"), ("b", "2 calls")]);
    assert!(!said(swarm(&two, true)).1);
    let (text, whole) = said(swarm(&parts(&[("a", "3 calls"), ("b", CUT)]), false));
    assert!(!whole && text.contains("3 calls"), "{text}");
    assert!(!said(swarm(&parts(&[("a", " "), ("b", "")]), false)).1);
}

/// The call a worker's answer never ran is smith's row already.
#[test]
fn a_workers_not_run_note_is_not_its_words() {
    let left = "3 calls\n@tool sys:read_file {\"path\":\"a.rs\"}";
    let (kept, note) = crew_hive::tools::not_run(left);
    let noted = format!("{kept}\n\n{}", note.expect("a call was left"));
    assert!(noted.contains("not run"), "{noted}");
    let (text, _) = said(swarm(&parts(&[("a", &noted), ("b", "x")]), false));
    assert_eq!(text, "## a\n3 calls\n\n## b\nx");
}

#[test]
fn a_fan_is_answered_by_whoever_answered() {
    let one = parts(&[("a", CUT), ("b", "2 calls")]);
    assert_eq!(said(fan(&one)), ("2 calls".into(), true));
    assert_eq!(said(fan(&parts(&[("a", CUT)]))), (CUT.into(), false));
    assert_eq!(said(fan(&[])), (String::new(), false));
}
