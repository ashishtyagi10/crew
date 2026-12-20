//! `sys:know` as the model meets it: listed with its schema, a read that
//! never asks, answering from the session's own graph.
use crate::broker::session::Session;
use crate::broker::tier::{tier_of, Tier};

#[test]
fn the_model_is_told_about_it_in_prose_and_in_schema() {
    let listed = crate::broker::systools::tools();
    let t = listed.iter().find(|t| t.name == "know").expect("listed");
    assert_eq!(t.server, "sys");
    for said in [
        "project memory",
        "issue, person, repo, file or topic",
        "Read-only",
    ] {
        assert!(t.description.contains(said), "{said}: {}", t.description);
    }
    assert_eq!(t.input_schema["properties"]["name"]["type"], "string");
    assert_eq!(t.input_schema["required"][0], "name");
    let surface = Session::new().tools_with_sys(true).unwrap();
    assert!(surface.hint().contains("sys:know"));
    assert!(surface
        .specs()
        .iter()
        .any(|s| s.server == "sys" && s.tool == "know"));
}

#[test]
fn it_is_a_read_that_needs_no_approval_and_survives_read_only_mode() {
    assert_eq!(tier_of("sys", "know"), Tier::Read);
    assert!(!tier_of("sys", "know").needs_approval());
    assert!(crate::broker::systools::read_only_block("know", true).is_none());
}

#[test]
fn a_call_through_the_session_surface_reads_its_graph() {
    let pane = Session::new();
    pane.recall
        .lock()
        .unwrap()
        .record("fix o/r#3 in nav.rs", "closed");
    let hop = pane.tools_with_sys(true).unwrap();
    let said = hop.call("sys", "know", r#"{"name": "o/r#3"}"#).unwrap();
    assert!(said.starts_with("issue o/r#3"), "{said}");
    assert_eq!(
        hop.call("sys", "know", r#"{"name": "zzz"}"#),
        Ok("nothing remembered about zzz; memory holds o/r#3".into())
    );
}
