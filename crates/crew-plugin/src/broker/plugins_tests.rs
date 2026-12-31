use super::*;
use crate::broker::approval::Requester;

fn manifest(name: &str, command: &str, args: &[&str], role: &str) -> Manifest {
    Manifest {
        name: name.into(),
        command: command.into(),
        args: args.iter().map(|s| s.to_string()).collect(),
        role: role.into(),
    }
}

fn tmpdir(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!(
        "crew-plugins-{tag}-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

#[test]
fn from_manifest_normalizes_name_and_keeps_role() {
    let a = from_manifest(manifest("My Agent", "sh", &["-c", "{}"], "greps fast")).unwrap();
    assert_eq!(a.name(), "my-agent");
    assert_eq!(a.role(), "greps fast");
}

#[test]
fn from_manifest_appends_missing_placeholder() {
    // Names below `agentname::slug`'s 2-char floor are rejected, so these use
    // two-char names — the point of the test is the placeholder, not naming.
    let a = from_manifest(manifest("ax", "prog", &["run"], "")).unwrap();
    assert_eq!(a.cli.args, vec!["run", "{}"]);
    let b = from_manifest(manifest("ay", "prog", &["--msg", "{}"], "")).unwrap();
    assert_eq!(b.cli.args, vec!["--msg", "{}"]);
}

#[test]
fn from_manifest_rejects_blank_name_or_command() {
    assert!(from_manifest(manifest("  ", "prog", &[], "")).is_none());
    assert!(from_manifest(manifest("x", "  ", &[], "")).is_none());
}

#[test]
fn plugin_agent_probe_and_call_use_the_cli() {
    let a = from_manifest(manifest(
        "echoer",
        "sh",
        &["-c", "printf %s \"$0\"", "{}"],
        "",
    ))
    .unwrap();
    assert!(a.probe());
    assert_eq!(
        a.call("hi", std::time::Duration::from_secs(5)).unwrap(),
        "hi"
    );
}

#[test]
fn load_dir_reads_sorted_json_and_skips_garbage() {
    let d = tmpdir("loaddir");
    std::fs::write(
        d.join("b.json"),
        r#"{"name":"beta","command":"sh","role":"second"}"#,
    )
    .unwrap();
    std::fs::write(d.join("a.json"), r#"{"name":"alpha","command":"sh"}"#).unwrap();
    std::fs::write(d.join("bad.json"), "not json").unwrap();
    std::fs::write(d.join("note.md"), "ignored").unwrap();
    let agents = load_dir(&d);
    let names: Vec<&str> = agents.iter().map(|a| a.name()).collect();
    assert_eq!(names, vec!["alpha", "beta"]);
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn load_dir_sees_manifests_added_after_a_previous_scan() {
    // Hot-reload contract: manifests re-read the directory on every message,
    // so a plugin agent added while crew runs joins the roster without a
    // restart.
    // Names below `agentname::slug`'s 2-char floor are rejected, so these use
    // two-char names — the point of the test is the re-scan, not naming.
    let d = tmpdir("fresh");
    std::fs::write(d.join("a.json"), r#"{"name":"aa","command":"sh"}"#).unwrap();
    assert_eq!(load_dir(&d).len(), 1);
    std::fs::write(d.join("b.json"), r#"{"name":"bb","command":"sh"}"#).unwrap();
    let names: Vec<String> = load_dir(&d).iter().map(|p| p.name().to_string()).collect();
    assert_eq!(names, vec!["aa", "bb"]);
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn load_dir_of_missing_path_is_empty() {
    assert!(load_dir(Path::new("/nonexistent/xyz")).is_empty());
}

#[test]
fn append_skips_taken_names_and_uninstalled_commands() {
    struct Stub;
    impl Adapter for Stub {
        fn name(&self) -> &str {
            "taken"
        }
        fn probe(&self) -> bool {
            true
        }
        fn call(&self, _b: &str, _t: std::time::Duration) -> Result<String, String> {
            Ok(String::new())
        }
    }
    let mut agents: Vec<Box<dyn Adapter>> = vec![Box::new(Stub)];
    let shadow = from_manifest(manifest("Taken", "sh", &[], "")).unwrap();
    let missing = from_manifest(manifest("ghost", "no-such-binary-xyz", &[], "")).unwrap();
    let ok = from_manifest(manifest("fine", "sh", &[], "")).unwrap();
    append_from(
        vec![shadow, missing, ok],
        &mut agents,
        &Requester::LocalPane,
    );
    let names: Vec<&str> = agents.iter().map(|a| a.name()).collect();
    assert_eq!(names, vec!["taken", "fine"]);
}

/// A manifest that will not parse is REPORTED — the file and serde's why —
/// while the rest of the directory still loads. It used to vanish.
#[test]
fn a_malformed_manifest_is_reported_and_the_rest_still_load() {
    let d = tmpdir("malformed");
    std::fs::write(
        d.join("good.json"),
        r#"{"name": "goodbot", "command": "sh", "args": ["-c", "{}"]}"#,
    )
    .unwrap();
    std::fs::write(d.join("bad.json"), r#"{"name": "badbot", "command": }"#).unwrap();
    let mut errs = Vec::new();
    let loaded = load_dir_with(&d, &mut |e| errs.push(e));
    assert_eq!(
        loaded.iter().map(|a| a.name()).collect::<Vec<_>>(),
        ["goodbot"]
    );
    assert_eq!(errs.len(), 1, "{errs:?}");
    let want = format!("agent manifest {}: ", d.join("bad.json").display());
    assert!(errs[0].starts_with(&want), "{}", errs[0]);
    assert!(
        errs[0].contains("expected value"),
        "serde's why: {}",
        errs[0]
    );
}

/// The program is the manifest author's, so crew cannot say what it does: started for the person at
/// the pane, and for nobody else.
#[cfg(unix)]
#[test]
fn a_manifests_agent_starts_for_the_pane_and_for_nobody_else() {
    let reply = |who: &str| {
        let mut agents: Vec<Box<dyn Adapter>> = Vec::new();
        let p = from_manifest(manifest("fine", "echo", &["{}"], "")).unwrap();
        append_from(vec![p], &mut agents, &Requester::parse(who));
        assert_eq!(agents[0].name(), "fine", "listed either way");
        agents[0].call("hi", std::time::Duration::from_secs(5))
    };
    assert_eq!(reply("pane").unwrap().trim(), "hi");
    for who in ["channel:telegram:42", "trigger:w1"] {
        assert!(reply(who).unwrap_err().contains("did not run"), "{who}");
    }
}
