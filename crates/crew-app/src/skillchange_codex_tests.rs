//! `crew skill setup --agent codex` on disk (resume plan B4).
use super::*;

#[test]
fn codex_setup_writes_agents_skill_and_hooks_json_then_remove_gives_them_back() {
    let d = tempfile::tempdir().unwrap();
    let t = Target::codex(&d.path().join(".agents"), &d.path().join(".codex"));
    let rex = r#"{"hooks": {"SessionStart": [{"hooks": [{"type": "command", "command": "/bin/sh -c 'rex __internal session-start --agent codex 2>/dev/null || true'", "timeout": 5, "statusMessage": "Loading Rex terminal context"}]}]}}"#;
    std::fs::create_dir_all(t.settings.parent().unwrap()).unwrap();
    std::fs::write(&t.settings, rex).unwrap();
    let o = Opts {
        agent: Agent::Codex,
        ..opts(Verb::Setup)
    };
    let (out, code) = run(&t, o);
    assert_eq!(code, 0, "{out}");
    assert!(
        out.contains("/hooks"),
        "the Codex trust step is named: {out}"
    );
    assert_eq!(read(&t.skill_md()), skillstub::text());
    let hooks = read(&t.settings);
    assert!(hooks.contains("crew hook codex SessionStart"), "{hooks}");
    assert!(!hooks.contains("crew hook claude"), "{hooks}");
    assert!(hooks.contains("Loading Rex terminal context"), "{hooks}");
    let (out, code) = run(
        &t,
        Opts {
            verb: Verb::Status,
            ..o
        },
    );
    assert_eq!((code, out.matches("current").count()), (0, 2), "{out}");
    let (out, code) = run(
        &t,
        Opts {
            verb: Verb::Remove,
            ..o
        },
    );
    assert_eq!(code, 0, "{out}");
    assert_eq!(
        crate::skilljson::Json::parse(&read(&t.settings)).unwrap(),
        crate::skilljson::Json::parse(rex).unwrap()
    );
    assert!(!t.dir.exists());
}
