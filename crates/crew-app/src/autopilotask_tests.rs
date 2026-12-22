use super::*;

fn rows(lines: &[&str]) -> Vec<String> {
    lines.iter().map(|s| s.to_string()).collect()
}

/// Codex's exec approval (openai/codex `approval_modal_exec.snap`).
const CODEX_EXEC: &[&str] = &[
    "  Would you like to run the following command?",
    "",
    "  $ echo hello world",
    "",
    "› 1. Yes, proceed (y)",
    "  3. No, and tell Codex what to do differently (esc)",
    "",
    "  Press enter to confirm or esc to cancel",
];

#[test]
fn a_codex_command_is_read() {
    assert_eq!(
        of(&rows(CODEX_EXEC), 80),
        Ask::Command("echo hello world".into())
    );
}

#[test]
fn a_command_that_fills_the_row_may_have_wrapped() {
    assert_eq!(of(&rows(CODEX_EXEC), 20), Ask::Opaque);
}

#[test]
fn a_permission_it_cannot_read_is_opaque() {
    let r = rows(&[
        " Fetch",
        " https://example.com",
        " Do you want to allow Claude to fetch this content?",
        " ❯ 1. Yes",
    ]);
    assert_eq!(of(&r, 80), Ask::Opaque);
    let r = rows(&[
        "  Would you like to make the following edits?",
        "  └ README.md (+1 -0)",
        "› 1. Yes",
    ]);
    assert_eq!(of(&r, 80), Ask::Opaque);
}

#[test]
fn a_plain_question_is_a_question() {
    let r = rows(&[
        " Which test framework should I use?",
        " ❯ 1. vitest",
        "   2. jest",
    ]);
    assert_eq!(of(&r, 80), Ask::Question);
}

#[test]
fn secrets_are_never_typed() {
    for bottom in [
        "[sudo] password for me:",
        "Enter passphrase for key '/x/id_ed25519':",
        "Verification code:",
    ] {
        let r = rows(&["Do you want to proceed? (y/n) y", bottom]);
        assert_eq!(of(&r, 80), Ask::Secret, "{bottom}");
    }
}
