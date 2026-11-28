//! What `read_resource` hands back: blobs, errors, clipping, several contents.
#![cfg(unix)]
use serde_json::json;

use super::*;

#[test]
fn read_describes_a_blob_and_names_an_image() {
    let bin = ok(
        3,
        json!({"contents": [{"uri": "a", "mimeType": "application/pdf", "blob": "AAAAAAAA"}]}),
    );
    let img = ok(
        4,
        json!({"contents": [{"uri": "b", "mimeType": "image/png", "blob": "AAAAAAAA"}]}),
    );
    let mut h = host("blob", json!({"resources": {}}), vec![bin, img]);
    let a = h.call("docs", "read_resource", r#"{"uri":"a"}"#).unwrap();
    assert_eq!(a, "binary application/pdf, 6 bytes \u{2014} not shown");
    let b = h.call("docs", "read_resource", r#"{"uri":"b"}"#).unwrap();
    assert_eq!(b, "[image image/png, 6 B]");
}

#[test]
fn an_unknown_uri_is_a_tool_error() {
    let e = json!({"jsonrpc": "2.0", "id": 3, "error": {"code": -32002, "message": "Resource not found"}});
    let mut h = host("nf", json!({"resources": {}}), vec![e]);
    let err = h
        .call("docs", "read_resource", r#"{"uri":"nope"}"#)
        .unwrap_err();
    assert!(err.contains("Resource not found"), "{err}");
}

#[test]
fn a_huge_resource_is_clipped() {
    let big = "x".repeat(50_000);
    let r = ok(3, json!({"contents": [{"uri": "u", "text": big}]}));
    let mut h = host("big", json!({"resources": {}}), vec![r]);
    let out = h.call("docs", "read_resource", r#"{"uri":"u"}"#).unwrap();
    assert!(out.len() < 7_000, "{}", out.len());
    assert!(
        out.contains("cut") || out.contains('\u{2026}'),
        "says it was cut"
    );
}

#[test]
fn several_contents_are_labelled_by_uri() {
    let r = ok(
        3,
        json!({"contents": [{"uri": "a", "text": "1"}, {"uri": "b", "text": "2"}]}),
    );
    let mut h = host("multi", json!({"resources": {}}), vec![r]);
    let out = h.call("docs", "read_resource", r#"{"uri":"a"}"#).unwrap();
    assert_eq!(out, "[a]\n1\n\n[b]\n2");
}
