//! The messages' text joined into one task, and clipped.
use serde_json::{json, Value};

use super::*;

fn text(t: &str) -> Value {
    json!({"role": "user", "content": {"type": "text", "text": t}})
}

#[test]
fn messages_join_into_one_text_and_other_content_is_described() {
    let image = json!({"role": "user", "content": {"type": "image", "mimeType": "image/png", "data": "AAAA"}});
    let asst = json!({"role": "assistant", "content": {"type": "text", "text": "Understood."}});
    let t = join(&[text("Be brief."), asst, image, text("  ")]);
    assert_eq!(t, "Be brief.\n\nUnderstood.\n\n[image image/png, 3 B]");
}

#[test]
fn a_long_prompt_is_clipped_to_the_resource_cap() {
    let t = join(&[text(&"x".repeat(20_000))]);
    assert!(t.chars().count() < 6_200, "{}", t.chars().count());
    assert!(t.chars().count() < 20_000 && t.starts_with("xxx") && t.ends_with("xxx"));
    assert_eq!(
        t,
        crew_hive::clip_middle(&"x".repeat(20_000), 6_000),
        "the cap read_resource uses"
    );
}
