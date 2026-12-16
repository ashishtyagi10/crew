use super::*;

#[test]
fn an_empty_session_id_is_no_resume() {
    let p = plan(
        Agent::Claude,
        "SessionStart",
        &serde_json::json!({"session_id": ""}),
        "pane:1",
    );
    assert_eq!(p.resume, None);
    assert!(p.context.is_some());
}

#[test]
fn codex_session_end_never_clears_even_for_a_claude_quit_reason() {
    let quit = serde_json::json!({"reason": "prompt_input_exit"});
    assert_eq!(
        plan(Agent::Codex, "SessionEnd", &quit, "pane:1"),
        Plan::default()
    );
    assert_eq!(
        plan(Agent::Claude, "SessionEnd", &quit, "pane:1").resume,
        Some(Ask::Clear)
    );
}
