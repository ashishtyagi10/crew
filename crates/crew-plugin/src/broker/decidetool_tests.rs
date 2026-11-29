//! `sys:decide` as the model meets it: it is listed with its schema, it never
//! asks, it files and retires through the session's own tool surface, and the
//! note outlives the task that wrote it.
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

use super::*;
use crate::broker::session::Session;
use crate::broker::tier::{tier_of, Tier};

#[test]
fn the_model_is_told_about_it_in_prose_and_in_schema() {
    let listed = crate::broker::systools::tools();
    let t = listed.iter().find(|t| t.name == "decide").expect("listed");
    assert_eq!(t.server, "sys");
    let hint = crate::broker::toolcall::hint_for(&listed);
    assert!(hint.contains("sys:decide"), "{hint}");
    for said in [
        "user stated",
        "you settled",
        "outlives compaction",
        "never progress",
    ] {
        assert!(t.description.contains(said), "{said}: {}", t.description);
    }
    let props = &t.input_schema["properties"];
    assert_eq!(props["text"]["type"], "string");
    assert_eq!(props["drop"]["type"], "integer");
    assert!(props["text"]["description"]
        .as_str()
        .unwrap()
        .contains("never progress"));
    // Neither argument is required alone: a call may file, retire, or both.
    assert!(t.input_schema.get("required").is_none());
    let surface = Session::new().tools_with_sys(true).unwrap();
    assert!(surface.hint().contains("sys:decide"));
    assert!(surface
        .specs()
        .iter()
        .any(|s| s.server == "sys" && s.tool == "decide"));
}

#[test]
fn it_is_a_read_that_needs_no_approval_and_is_never_answered_from_a_cache() {
    assert_eq!(tier_of("sys", "decide"), Tier::Read);
    assert!(!tier_of("sys", "decide").needs_approval());
    let surface = Session::new().tools_with_sys(true).unwrap();
    assert!(!surface.repeatable("sys", "decide"));
    // Read-only mode keeps it: it changes nothing but the session's own note.
    assert!(crate::broker::systools::read_only_block("decide", true).is_none());
}

#[test]
fn filing_and_retiring_go_through_the_session_surface() {
    let pane = Session::new();
    let task = pane.snapshot_with_cancel(Arc::new(AtomicBool::new(false)));
    let hop = task.tools_with_sys(true).unwrap();
    assert_eq!(
        hop.call(
            "sys",
            "decide",
            r#"{"text": "use parking_lot, not std Mutex"}"#
        ),
        Ok("noted (1 decision)".into())
    );
    hop.call("sys", "decide", r#"{"text": "the API returns cents"}"#)
        .unwrap();
    let said = hop
        .call(
            "sys",
            "decide",
            r#"{"drop": 1, "text": "money is integer cents"}"#,
        )
        .unwrap();
    assert!(said.starts_with("dropped 1: use parking_lot"), "{said}");
    assert!(said.ends_with("noted (2 decisions)"), "{said}");
    // The note belongs to the pane's session: the next task still holds it.
    let next = pane.snapshot_with_cancel(Arc::new(AtomicBool::new(false)));
    assert_eq!(
        next.decisions.block(),
        format!(
            "{}\n1. the API returns cents\n2. money is integer cents",
            super::super::block::HEADER
        )
    );
}

#[test]
fn a_call_that_says_nothing_or_is_not_json_is_an_error_the_agent_reads() {
    let d = Decisions::default();
    assert!(call(&d, "{}").unwrap_err().contains("\"text\""));
    assert!(call(&d, "").is_err());
    assert!(call(&d, "not json").unwrap_err().contains("not valid JSON"));
    assert!(call(&d, r#"{"drop": 4}"#)
        .unwrap_err()
        .contains("there are 0"));
    assert!(d.items().is_empty());
}
