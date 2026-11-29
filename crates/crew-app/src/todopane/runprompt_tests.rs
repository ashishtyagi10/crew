use super::prompt;
use crate::todopane::agentpick::Agent;
use crate::todopane::item::TodoIssue;

fn issue(n: u64) -> TodoIssue {
    TodoIssue {
        repo: "acme/widgets".into(),
        number: n,
        url: format!("https://github.com/acme/widgets/issues/{n}"),
        ..Default::default()
    }
}

#[test]
fn without_an_issue_the_title_is_the_prompt_verbatim() {
    assert_eq!(prompt("fix the flaky test", None), "fix the flaky test");
    assert_eq!(
        prompt("fix it", Some(&TodoIssue::default())),
        "fix it",
        "an issue with no number is no issue"
    );
}

#[test]
fn with_an_issue_the_prompt_names_it_and_asks_for_fixes() {
    let p = prompt("fix the flaky test", Some(&issue(42)));
    assert!(p.starts_with("fix the flaky test\n\n"), "{p}");
    assert!(p.contains("issue #42 in acme/widgets"), "{p}");
    assert!(
        p.contains("https://github.com/acme/widgets/issues/42"),
        "{p}"
    );
    assert!(p.contains("`Fixes #42`"), "{p}");
    assert!(p.contains("pull request"), "{p}");
}

/// The hand-off: the argv a CLI agent is started with carries the prompt.
#[test]
fn the_agents_argv_carries_the_fixes_line() {
    let p = prompt("fix it", Some(&issue(7)));
    let (bin, args) = Agent::Claude.invocation(&p).unwrap();
    assert_eq!(bin, "claude");
    assert!(args[0].contains("Fixes #7"), "{args:?}");
    let (_, args) = Agent::Opencode.invocation(&p).unwrap();
    assert!(args[1].contains("Fixes #7"), "{args:?}");
}
