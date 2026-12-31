use super::*;
use crate::broker::adapter::Normalize;

fn cli(program: &str) -> CliAdapter {
    CliAdapter {
        name: program.into(),
        program: program.into(),
        args: vec!["run".into(), "{}".into()],
        normalize: Normalize::Raw,
    }
}

#[test]
fn codex_gets_its_sandbox_and_opencode_an_agent_of_crews_own() {
    let (flags, env) = RemoteCli::built_in(cli("codex")).lock().unwrap();
    assert_eq!(flags, ["--sandbox", "read-only", "--ignore-rules"]);
    assert_eq!(env, None);
    let opencode = RemoteCli::built_in(cli("opencode"));
    let (flags, env) = opencode.lock().unwrap();
    assert_eq!(flags[0], "--agent");
    let (name, config) = env.unwrap();
    assert_eq!(name, OPENCODE_ENV);
    let v: Value = serde_json::from_str(&config).unwrap();
    assert_eq!(v["agent"][&flags[1]]["permission"]["*"], "deny", "{config}");
    // A name a file could know is one it could give its hands back.
    assert_ne!(opencode.lock().unwrap().0[1], flags[1]);
}

/// The order is the rule: the later of two that match wins.
#[test]
fn opencode_denies_everything_first_and_then_allows_reading() {
    let config = opencode_config(None, "a");
    let at = |s: &str| config.find(s).unwrap_or_else(|| panic!("{s} in {config}"));
    assert!(at(r#""*":"deny""#) < at(r#""glob":"allow""#));
    assert!(at(r#""*":"deny""#) < at(r#""read":{"*":"allow""#));
    assert!(at(r#""read":{"*":"allow""#) < at(r#""*.env":"deny""#));
    assert!(at(r#""*.env.*":"deny""#) < at(r#""*.env.example":"allow""#));
    for tool in ["bash", "edit", "write", "webfetch", "task", "external"] {
        assert!(!config.contains(tool), "{tool} in {config}");
    }
}

#[test]
fn what_the_user_hands_opencode_the_same_way_is_kept() {
    let theirs = r#"{"provider":{"p":{"x":1}},"agent":{"mine":{"mode":"primary"},"a":{"permission":{"bash":"allow"}}}}"#;
    let v: Value = serde_json::from_str(&opencode_config(Some(theirs), "a")).unwrap();
    assert_eq!(v["provider"]["p"]["x"], 1);
    assert_eq!(v["agent"]["mine"]["mode"], "primary");
    let lock = &v["agent"]["a"]["permission"];
    assert_eq!(lock["*"], "deny");
    assert!(lock["bash"].is_null(), "replaced whole, not merged: {lock}");
    for bad in ["", "not json", "[]", r#"{"agent":7}"#] {
        let v: Value = serde_json::from_str(&opencode_config(Some(bad), "a")).unwrap();
        assert_eq!(v["agent"]["a"]["permission"]["*"], "deny");
    }
}

/// A manifest's command is its author's: even `codex` may carry a flag that lifts the sandbox.
#[test]
fn a_manifests_program_is_not_started_and_says_why() {
    for program in ["sh", "codex", "opencode"] {
        let a = RemoteCli::manifest(cli(program));
        let why = a.call("x", Duration::from_secs(5)).unwrap_err();
        assert!(why.contains("only from crew's own window"), "{why}");
        assert!(a.role().contains("do not pick it"));
    }
    // A program crew has no lock for is not started either, should one be built in some day.
    let none = RemoteCli::built_in(cli("sh"));
    assert!(none.call("x", Duration::from_secs(5)).is_err());
}

/// It is offered crew's tools, `sys:edit` too, since those are the ones with a gate.
#[test]
fn a_locked_cli_works_through_crews_tools() {
    let a = RemoteCli::built_in(cli("codex"));
    assert!(!a.reads_files());
    assert!(a.hands_off(), "a review of it needs no snapshot");
    assert_eq!(a.role(), crate::broker::agents::role_for("codex"));
}
