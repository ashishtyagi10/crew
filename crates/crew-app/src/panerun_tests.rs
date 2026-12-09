use super::*;

fn argv(words: &[&str]) -> Vec<String> {
    words.iter().map(|s| s.to_string()).collect()
}

/// argv follows the script as positional words, never inside it.
#[test]
fn the_wrapper_passes_argv_after_its_script() {
    let a = argv(&["grep", "a b", "$(x)"]);
    let (prog, args) = run_command(&a, false, false, "/bin/zsh", Some("/bin/bash"), "n1");
    assert_eq!(prog, "/bin/bash");
    assert_eq!(
        &args[2..],
        &argv(&["crew-run", "/bin/zsh", "n1", "grep", "a b", "$(x)"])
    );
    assert!(!args[1].contains("grep") && !args[1].contains("zsh"));
    assert!(args[1].starts_with("s=$1; a=$2; shift 2; set -m; "));
    assert!(args[1].ends_with("exec \"$s\""), "{}", args[1]);
}

#[test]
fn close_exits_with_the_code_and_no_bash_means_no_job_control() {
    let (prog, args) = run_command(&argv(&["true"]), false, true, "/bin/zsh", None, "n");
    assert_eq!(prog, "/bin/sh");
    assert!(!args[1].contains("set -m"));
    assert!(args[1].ends_with("exit \"$c\""), "{}", args[1]);
}

#[test]
fn a_direct_run_spawns_argv_itself() {
    let (prog, args) = run_command(&argv(&["make", "-j4"]), true, false, "/bin/zsh", None, "n");
    assert_eq!((prog.as_str(), args), ("make", argv(&["-j4"])));
}

/// Neither wrapper says `working` while its command runs: a record would
/// outrank the screen, so a todo-run agent sitting on a question would read
/// "working" and never take the focus (the plan's "wrapper never claims
/// working"). Both wrappers, the question on screen, the command still up.
#[cfg(unix)]
#[test]
fn no_wrapper_claims_working_over_a_question() {
    use crate::panerecord::tests::{live_as, screen_has, ticked, QUESTION};
    use crate::panestate::{state_of, EntryState};
    let body = format!("{QUESTION}; sleep 30");
    let bash = crate::runpane::bash_path();
    let (_, prog, script) = crate::runpane::run_parts(&body, "/bin/sh", bash);
    let wrappers = [
        run_command(
            &argv(&["sh", "-c", &body]),
            false,
            true,
            "/bin/sh",
            bash,
            "n1",
        ),
        (prog, vec!["-c".to_string(), script]),
    ];
    for (prog, args) in wrappers {
        let p = live_as(&prog, &args, |t| screen_has(t, "proceed?"));
        let app = ticked(p);
        assert_eq!(
            state_of(&app.panes[1], 10_000),
            EntryState::Waiting,
            "{args:?}"
        );
    }
}

/// The `/run` and todo-run wrapper, on a real pty: `true` leaves `done`
/// under `crew.run`, `false` leaves `error`, then the shell takes over.
#[cfg(unix)]
#[test]
fn the_run_wrapper_says_how_its_command_ended() {
    use crew_term::ProgState;
    let Some(bash) = crate::runpane::bash_path() else {
        return; // the wrapper reports only under bash
    };
    for (body, want) in [("true", ProgState::Done), ("false", ProgState::Error)] {
        let (_, program, script) = crate::runpane::run_parts(body, "/bin/sh", Some(bash));
        let args = ["-c".to_string(), script];
        let p = crate::panerecord::tests::live_as(&program, &args, |t| !t.pty.status().is_empty());
        let crate::pane::PaneContent::Terminal(t) = &p.content else {
            unreachable!()
        };
        let got = t.pty.status().get(RUN_ID).map(|r| r.state);
        assert_eq!(got, Some(want), "{body}");
    }
}
