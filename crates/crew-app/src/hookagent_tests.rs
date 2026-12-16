use super::*;

#[test]
fn each_agent_reports_its_own_resume_command() {
    let id = "019c2602-26ca-7ea2-aa86-a30784c7c342";
    assert_eq!(
        Agent::Claude.resume_argv(id),
        ["claude", "--resume", id].map(String::from)
    );
    assert_eq!(
        Agent::Codex.resume_argv(id),
        ["codex", "resume", id].map(String::from)
    );
}

#[test]
fn codex_hooks_only_the_start() {
    assert_eq!(Agent::Codex.events(), ["SessionStart"]);
    assert_eq!(Agent::Claude.events(), ["SessionStart", "SessionEnd"]);
}

#[test]
fn owner_names_match_the_program_only() {
    assert!(Agent::Codex.owns("codex"));
    assert!(Agent::Codex.owns("codex.exe"));
    assert!(Agent::Codex.owns("Codex.EXE"));
    assert!(!Agent::Codex.owns("claude"));
    assert!(!Agent::Codex.owns("node"));
    assert!(!Agent::Codex.owns("codex-helper"));
    assert!(Agent::Claude.owns("claude"));
    assert!(!Agent::Claude.owns("claudex"));
    assert_eq!(Agent::parse("codex"), Some(Agent::Codex));
    assert_eq!(Agent::parse("x"), None);
}
