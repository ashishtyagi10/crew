//! `crew hook codex` (resume plan B4), with the claude tests' fakes.
use super::*;

#[test]
fn codex_session_start_signs_codex_resume_for_the_codex_above() {
    let id = "019c2602-26ca-7ea2-aa86-a30784c7c342";
    let stdin = format!(r#"{{"session_id":"{id}","cwd":"/work","source":"startup","model":"m"}}"#);
    let mut f = fake(&stdin);
    let a = vec!["codex".to_string(), "SessionStart".to_string()];
    let out = hook(&a, &in_crew(), &mut f);
    assert!(out.contains("crew pane pane:7"), "{out}");
    let argv = ["codex", "resume", id].map(String::from);
    let want = resume_report(
        TOKEN,
        OWNER,
        NOW,
        Resume::Set {
            argv: &argv,
            cwd: Some("/work"),
        },
    )
    .unwrap();
    assert_eq!(seqs(&f), [want]);
    assert_eq!(f.asked, [Agent::Codex], "the owner must be a codex process");
    // Codex's SessionEnd reason is always `other`: nothing to send.
    let mut f = fake(r#"{"reason":"other"}"#);
    let a = vec!["codex".to_string(), "SessionEnd".to_string()];
    assert_eq!(hook(&a, &in_crew(), &mut f), "");
    assert!(f.sent.is_empty());
}
