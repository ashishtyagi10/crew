//! Which files are somebody's to write only from the pane. Each test stands in a folder of its
//! own; the last one asks about the real home and changes nothing.
use super::*;

/// A home with a project, crew's settings and a notes folder in it.
struct Fix(PathBuf);

impl Fix {
    fn new(tag: &str) -> Self {
        let d = std::env::temp_dir().join(format!("crew-trust-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        for sub in [
            "home/proj/src",
            "home/proj/.git",
            "home/notes",
            "home/conf/crew",
            "srv",
        ] {
            std::fs::create_dir_all(d.join(sub)).unwrap();
        }
        Self(d)
    }
    fn at(&self, cwd: &str) -> Places {
        Places {
            cwd: self.0.join(cwd),
            home: Some(self.0.join("home")),
            config: Some(self.0.join("home/conf/crew")),
        }
    }
    /// The words in `paths` that are refused, from `cwd`; `H` and `S` stand for home and `/srv`.
    fn refused<'a>(&self, cwd: &str, paths: &[&'a str]) -> Vec<&'a str> {
        let full = |p: &str| match p.split_once('/') {
            Some(("H", rest)) => self.0.join("home").join(rest),
            Some(("S", rest)) => self.0.join("srv").join(rest),
            _ => PathBuf::from(p),
        };
        let at = self.at(cwd);
        let hit = |p: &&&str| at.trusted(&full(p));
        paths.iter().filter(hit).copied().collect()
    }
}

impl Drop for Fix {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

const STEERS: &[&str] = &[
    ".crew/check",
    ".CREW/Check",
    "./src/../.crew/check",
    "nope/../.crew/check",
    ".crew/skills/x.md",
    ".git/config",
    "vendor/lib/.git/hooks/pre-commit",
    ".claude/settings.json",
    ".codex/config.toml",
    ".agents/skills/x/SKILL.md",
    ".mcp.json",
    ".opencode/plugin/x.js",
    "sub/opencode.json",
    "opencode.jsonc",
    "AGENTS.md",
    "sub/claude.md",
    "GEMINI.md",
    "agent\u{17f}.md",
    ".crew./check",
    "H/conf/crew/hooks.json",
    "H/CONF/crew/new/dir.json",
    "H/.zshrc",
    "H/.config/fish/config.fish",
    "H/.ssh/authorized_keys",
    "H/Library/LaunchAgents/x.plist",
    "H/AppData/Roaming/Microsoft/x.cmd",
    "H/Documents/PowerShell/profile.ps1",
    ".husky/pre-commit",
    ".githooks/pre-push",
    "S/other/.git/config",
];

const PLAIN: &[&str] = &[
    "b.txt",
    "src/main.rs",
    "docs/agents.md.txt",
    "AGENTS.md/notes.txt",
    ".gitignore",
    ".github/workflows/ci.yml",
    ".crewrc",
    "docs/opencode.md",
    "crew/check",
    "H/notes/today.md",
    "H/conf/other.toml",
    "H/Library/Notes/x.md",
    "H/Documents/x.md",
    "S/data/x.csv",
];

#[test]
fn what_runs_or_steers_is_refused_and_the_rest_is_not() {
    let f = Fix::new("table");
    assert_eq!(f.refused("home/proj", STEERS), STEERS);
    assert_eq!(f.refused("home/proj", PLAIN), [""; 0]);
}

/// A daemon started by launchd stands in `/`, one started by hand anywhere: home's hidden files
/// are no project's just because crew stands there.
#[test]
fn standing_in_home_or_above_it_gives_nothing_away() {
    let f = Fix::new("above");
    for cwd in ["home", "", "srv"] {
        let bad = ["H/.zshrc", "H/proj/.crew/check", "H/conf/crew/hooks.json"];
        assert_eq!(f.refused(cwd, &bad), bad, "from {cwd:?}");
        assert_eq!(f.refused(cwd, &["H/proj/a.rs"]), [""; 0], "from {cwd:?}");
    }
    assert_eq!(f.refused("home", &[".zshrc", ".crew/check"]).len(), 2);
}

/// Git obeys the `config` of any folder that looks like a repository, whatever it is called.
#[test]
fn a_git_folder_by_another_name_is_refused_and_none_can_be_made() {
    let f = Fix::new("bare");
    let made = ["S/HEAD", "sub/head"];
    assert_eq!(f.refused("home/proj", &made), made);
    assert_eq!(f.refused("home/proj", &["S/config", "S/refs/x"]), [""; 0]);
    for sub in ["objects", "refs"] {
        std::fs::create_dir_all(f.0.join("srv").join(sub)).unwrap();
    }
    std::fs::write(f.0.join("srv/HEAD"), "").unwrap();
    let bad = ["S/config", "S/hooks/pre-commit"];
    assert_eq!(f.refused("home/proj", &bad), bad);
}

/// A worktree under `~/.claude` is a project like any other, its own settings still settings.
#[test]
fn a_project_in_a_hidden_folder_can_be_worked_on() {
    let f = Fix::new("hidden");
    std::fs::create_dir_all(f.0.join("home/.claude/worktrees/a/src")).unwrap();
    let cwd = "home/.claude/worktrees/a";
    // Not a repository: a hidden folder of home, and no more than that.
    assert_eq!(f.refused(cwd, &["src/new.rs"]), ["src/new.rs"]);
    std::fs::write(f.0.join(cwd).join(".git"), "gitdir: x").unwrap();
    assert_eq!(f.refused(cwd, &["src/new.rs", "README.md"]), [""; 0]);
    let src = "home/.claude/worktrees/a/src";
    assert_eq!(f.refused(src, &["../README.md"]), [""; 0]);
    // Home as a repository of dotfiles does not make its hidden files a project's.
    std::fs::create_dir_all(f.0.join("home/.git")).unwrap();
    assert_eq!(f.refused("home/notes", &["H/.zshrc"]), ["H/.zshrc"]);
    let bad = [".crew/check", "../b/x.rs", "H/.zshrc"];
    assert_eq!(f.refused(cwd, &bad), bad);
}

/// A working directory that was deleted: nothing can be told, so nothing is waved through.
#[test]
fn a_place_that_cannot_be_told_is_refused() {
    let f = Fix::new("gone");
    let places = Places {
        cwd: PathBuf::new(),
        ..f.at("home/proj")
    };
    assert!(places.trusted(Path::new("no-such-dir-here/b.txt")));
}

#[test]
fn only_writes_by_someone_not_at_the_pane_are_judged() {
    let phone = Requester::Channel("telegram:1".into());
    let args = r#"{"path": ".crew/check", "content": "x"}"#;
    for name in ["sys:write_file", "sys:edit"] {
        // The tool trims what `str::trim` trims, a no-break space too.
        for args in [args.to_string(), format!("\u{a0}{args}")] {
            let why = refused(&phone, name, &args).expect(name);
            assert!(why.contains(".crew/check") && why.contains(name), "{why}");
        }
        assert_eq!(refused(&Requester::LocalPane, name, args), None);
    }
    assert!(refused(&Requester::Trigger("w1".into()), "sys:edit", args).is_some());
    assert_eq!(refused(&phone, "sys:read_file", args), None);
}

#[path = "trustlink_tests.rs"]
mod links;
