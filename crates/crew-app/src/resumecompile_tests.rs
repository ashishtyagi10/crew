use super::*;

fn host() -> Host {
    Host {
        home: Some("/Users/me".into()),
        windows: false,
    }
}

fn names(cfg: &ResumeConfig) -> Vec<String> {
    rules(cfg, &host()).into_iter().map(|r| r.name).collect()
}

fn from(toml: &str) -> ResumeConfig {
    #[derive(serde::Deserialize)]
    struct File {
        resume: ResumeConfig,
    }
    toml::from_str::<File>(toml).expect("toml").resume
}

#[test]
fn the_built_in_rules_compile_whole() {
    let (rules, warn) = compile_all(&ResumeConfig::default(), &host());
    assert!(warn.is_empty(), "{warn:?}");
    let claude = rules.iter().find(|r| r.name == "claude").expect("claude");
    let flags = claude.flags.as_ref().expect("claude reads its flags");
    let keep = flags.values().filter(|f| f.action == Action::Keep).count();
    let drop = flags.values().filter(|f| f.action == Action::Drop).count();
    assert_eq!((keep, drop), (45, 14));
    assert_eq!(
        flags["--model"],
        Flag {
            action: Action::Keep,
            arity: Arity::One
        }
    );
    assert_eq!(
        flags["-r"],
        Flag {
            action: Action::Drop,
            arity: Arity::Optional
        }
    );
    let codex = rules.iter().find(|r| r.name == "codex").expect("codex");
    assert_eq!(codex.flags, None);
    assert_eq!(
        codex.args,
        vec![Matcher::Lit(vec!["resume".into()]), Matcher::Uuid]
    );
}

#[test]
fn a_change_lays_over_a_built_in_rule_flag_by_flag() {
    let cfg = from(
        "[resume.trust.claude]\ndir = [\"~/code\"]\n[resume.trust.claude.flags]\n\"--model\" = \"drop\"\n\"--x\" = { action = \"keep\", values = \"many\" }\n",
    );
    let r = rules(&cfg, &host())
        .into_iter()
        .find(|r| r.name == "claude")
        .unwrap();
    let flags = r.flags.unwrap();
    assert_eq!(flags["--model"].action, Action::Drop);
    assert_eq!(
        flags["--model"].arity,
        Arity::One,
        "a bare action keeps the value count, as in Rex"
    );
    assert_eq!(
        flags["--x"],
        Flag {
            action: Action::Keep,
            arity: Arity::Many
        }
    );
    assert_eq!(flags["--verbose"].action, Action::Keep, "the rest stay");
    assert_eq!(r.dir, vec!["/Users/me/code".to_string()]);
}

#[test]
fn a_whole_rule_replaces_a_built_in_one_and_defaults_off_drops_them() {
    let cfg = from("[resume.trust.claude]\ncommand = [\"claude\", \"--resume\", \"<id>\"]\n");
    let r = rules(&cfg, &host())
        .into_iter()
        .find(|r| r.name == "claude")
        .unwrap();
    assert_eq!((r.args[1].clone(), r.flags), (Matcher::Id, None));
    let off = from("[resume]\ndefaults = false\n[resume.trust.vim]\ncommand = [[\"vim\", \"nvim\"], \"-S\", \"<under:~/s>\"]\n");
    assert_eq!(names(&off), vec!["vim".to_string()]);
    let vim = &rules(&off, &host())[0];
    assert_eq!(vim.program, vec!["vim".to_string(), "nvim".into()]);
    assert_eq!(vim.args[1], Matcher::Under("/Users/me/s".into()));
}

#[test]
fn a_rule_with_a_mistake_is_left_out() {
    for (bad, why) in [
        ("[resume.trust.x]\ncommand = [\"x\", \"<uid>\"]\n", "unknown matcher"),
        ("[resume.trust.x]\ncommand = [\"./x\"]\n", "relative program"),
        ("[resume.trust.x]\ncommand = [\"~/bin/x\"]\n", "home program"),
        ("[resume.trust.x]\ncommand = []\n", "empty"),
        ("[resume.trust.x]\ncommand = [\"x\"]\ndir = [\"code\"]\n", "relative dir"),
        ("[resume.trust.x]\ncommand = [\"x\"]\nexcept = [\"run\"]\n", "except without flags"),
        ("[resume.trust.x]\ncommand = [\"x\"]\nflags = { \"-y\" = { action = \"keep\", values = 2 } }\n", "values 2"),
        ("[resume.trust.x]\ncommand = [\"x\"]\nflags = { \"-y\" = \"maybe\" }\n", "action"),
        ("[resume.trust.x]\ncommand = [\"x\"]\nflags = { \"y\" = \"keep\" }\n", "not a flag"),
        ("[resume.trust.x]\ndir = [\"/a\"]\n", "change to no built-in"),
    ] {
        let cfg = from(bad);
        let (rules, warn) = compile_all(&cfg, &host());
        assert!(!rules.iter().any(|r| r.name == "x"), "{why}");
        assert_eq!(warn.len(), 1, "{why}: {warn:?}");
    }
    let broke = from("[resume.trust.claude.flags]\n\"--model\" = \"maybe\"\n");
    assert_eq!(
        names(&broke),
        vec!["codex".to_string()],
        "the whole built-in rule goes"
    );
}

/// `"--model" = "drop"` must still swallow its value: else `claude --model
/// mcp` reads `mcp` as a subcommand and `--model=opus` as a value given to
/// a flag that takes none.
#[test]
fn dropping_a_valued_flag_still_reads_past_its_value() {
    let cfg =
        from("[resume.trust.claude.flags]\n\"--model\" = \"drop\"\n\"--session-id\" = \"keep\"\n");
    let rules = rules(&cfg, &host());
    let claude = rules.iter().find(|r| r.name == "claude").unwrap();
    let flags = claude.flags.as_ref().unwrap();
    let args = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    let kept = |v: &[&str]| crate::resumeflags::kept(&args(v), flags, &claude.except);
    assert_eq!(kept(&["--model", "mcp"]), Ok(vec![]));
    assert_eq!(kept(&["--model=opus"]), Ok(vec![]));
    assert_eq!(
        kept(&["--session-id", "x"]),
        Ok(args(&["--session-id", "x"]))
    );
}
