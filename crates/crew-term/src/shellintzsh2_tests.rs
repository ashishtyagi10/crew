//! Real zsh, the cases where crew must stay out of the way or survive the
//! user's options (see `shellint`).
use super::zsh_tests::{run_zsh, STD};
use crate::ShellMark::*;

/// A shell that already emits OSC 133 (p10k with TERM_SHELL_INTEGRATION and
/// friends put it in PS1): crew installs nothing, so a prompt gets exactly
/// one A and nothing is invented (no C, no D).
#[test]
fn a_shell_that_already_marks_gets_no_second_set() {
    let rc = "PS1=$'%{\\e]133;A\\a%}> %{\\e]133;B\\a%}'\n";
    let cmds = [
        ("echo hi\n", "hi"),
        ("false\n", ""),
        ("echo again\n", "again"),
    ];
    let Some((_, marks, _)) = run_zsh(None, "", rc, &cmds) else {
        return;
    };
    let n = |m| marks.iter().filter(|x| **x == m).count();
    assert_eq!(n(Prompt), 4, "one A per prompt (first + 3): {marks:?}");
    assert_eq!(n(OutputStart), 0, "no crew C: {marks:?}");
    assert!(
        !marks.iter().any(|m| matches!(m, Done(_))),
        "no crew D: {marks:?}"
    );
}

/// The user's `.zshenv` sets nounset and KSH_ARRAYS and aliases `print` to
/// something that fails: marks are still right and nothing is printed to the
/// terminal's error stream.
#[test]
fn marks_survive_nounset_ksh_arrays_and_an_aliased_print() {
    let env = "setopt nounset KSH_ARRAYS\nalias print=false\n";
    let Some((screen, marks, _)) = run_zsh(None, env, "", &STD) else {
        return;
    };
    assert!(
        !screen.contains("zsh:") && !screen.contains("not set"),
        "no error output: {screen}"
    );
    assert!(screen.contains("F=[_crew_si_boot]"), "{screen}");
    assert!(marks.contains(&Done(Some(1))), "{marks:?}");
    assert!(marks.contains(&Done(Some(0))), "{marks:?}");
    assert!(
        marks.contains(&OutputStart) && marks.first() == Some(&Prompt),
        "{marks:?}"
    );
}

/// An integration that marks from a function rather than PS1 (iTerm2's
/// `iterm2_precmd` here; the body is a stand-in): crew installs nothing.
#[test]
fn a_marking_function_in_the_users_shell_keeps_crew_out() {
    let rc = "iterm2_precmd() { :; }\n";
    let cmds = [("echo hi\n", "hi"), ("false\n", "")];
    let Some((_, marks, _)) = run_zsh(None, "", rc, &cmds) else {
        return;
    };
    assert!(marks.is_empty(), "crew emitted marks: {marks:?}");
}
