use super::*;

fn opts(verb: Verb) -> Opts {
    Opts {
        verb,
        agent: Agent::Claude,
        project: false,
        dry_run: false,
        force: false,
    }
}

#[test]
fn the_account_folder_honours_claude_config_dir_and_project_finds_the_repo() {
    let home = Path::new("/h");
    assert_eq!(
        account(Agent::Claude, None, Some(home)).unwrap().settings,
        Path::new("/h/.claude/settings.json")
    );
    assert_eq!(
        account(Agent::Claude, Some(""), Some(home))
            .unwrap()
            .settings,
        Path::new("/h/.claude/settings.json")
    );
    let t = account(Agent::Claude, Some("/c"), Some(home)).unwrap();
    assert_eq!(t.skill_md(), Path::new("/c/skills/crew-panes/SKILL.md"));
    assert_eq!(account(Agent::Claude, None, None), None);
    let d = tempfile::tempdir().unwrap();
    let sub = d.path().join("repo/src/deep");
    std::fs::create_dir_all(&sub).unwrap();
    assert_eq!(project(Agent::Claude, &sub), None);
    std::fs::create_dir_all(d.path().join("repo/.git")).unwrap();
    assert_eq!(
        project(Agent::Claude, &sub).unwrap().settings,
        d.path().join("repo/.claude/settings.json")
    );
}

#[test]
fn flags_parse_per_verb() {
    let a = |v: &[&str]| parse(&v.iter().map(|s| s.to_string()).collect::<Vec<_>>());
    assert_eq!(
        a(&[
            "setup",
            "--project",
            "--dry-run",
            "--force",
            "--agent",
            "claude"
        ]),
        Ok(Opts {
            verb: Verb::Setup,
            agent: Agent::Claude,
            project: true,
            dry_run: true,
            force: true
        })
    );
    assert_eq!(a(&["remove", "--agent=claude"]), Ok(opts(Verb::Remove)));
    assert!(a(&["status", "--dry-run"]).is_err());
    assert_eq!(
        a(&["setup", "--agent", "codex"]).map(|o| o.agent),
        Ok(Agent::Codex)
    );
    assert_eq!(
        a(&["status", "--agent=codex"]).map(|o| o.agent),
        Ok(Agent::Codex)
    );
    assert!(a(&["setup", "--agent=x"]).is_err());
}

#[test]
fn codex_skills_go_under_agents_whatever_codex_home_says() {
    let home = Path::new("/h");
    let t = account(Agent::Codex, None, Some(home)).unwrap();
    assert_eq!(t.agent, Agent::Codex);
    assert_eq!(
        t.skill_md(),
        Path::new("/h/.agents/skills/crew-panes/SKILL.md")
    );
    assert_eq!(t.settings, Path::new("/h/.codex/hooks.json"));
    let t = account(Agent::Codex, Some("/ch"), Some(home)).unwrap();
    assert_eq!(t.settings, Path::new("/ch/hooks.json"));
    assert_eq!(
        t.skill_md(),
        Path::new("/h/.agents/skills/crew-panes/SKILL.md")
    );
    assert_eq!(account(Agent::Codex, Some("/ch"), None), None);
    let d = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(d.path().join("r/.git")).unwrap();
    let t = project(Agent::Codex, &d.path().join("r")).unwrap();
    assert_eq!(t.settings, d.path().join("r/.codex/hooks.json"));
    assert_eq!(
        t.skill_md(),
        d.path().join("r/.agents/skills/crew-panes/SKILL.md")
    );
}
