//! The files nobody but the person at the pane may write through crew.
//!
//! WHY: a write is [`super::tier::Tier::Reversible`], so for a phone or a schedule it runs with
//! no question, while `sys:run` is refused. But crew, git and the login shell run some files by
//! themselves: `.crew/check` after a task, `hooks.json` around a tool call, `core.fsmonitor` at
//! crew's next git call, `~/.zshrc` when the next broker asks the shell for its environment.
//! Writing one of them IS running a command, a step later, with nobody asked.
//!
//! So they are named here by what they do, and judged both as spelled and as they really are:
//! links followed, case folded, folders told apart by identity (`trustplace`). It is a list and
//! not a sandbox: a check the user declared, or a language server, still runs the project's
//! code, a remote task's edits to it included.
use std::path::{Path, PathBuf};

use super::approval::Requester;
use super::trustplace::{below, folded, is_link, settled};

/// Settings of crew, git and the agent CLIs, wherever they are: a repository below the working
/// directory, or beside it, is one somebody will open.
const SETTINGS: &[&str] = &[
    ".crew",
    ".git",
    ".githooks",
    ".husky",
    ".claude",
    ".codex",
    ".agents",
    ".mcp.json",
    ".opencode",
    "opencode.json",
    "opencode.jsonc",
];

/// Below the home folder, what starts by itself when somebody signs in or opens a shell. The
/// hidden files there count as well (`starts_programs`).
const STARTUP: &[&[&str]] = &[
    &["library", "launchagents"],
    &["appdata", "roaming"],
    &["documents", "powershell"],
    &["documents", "windowspowershell"],
];

/// Why `who` may not make this `sys` call, or `None`: it is no write, they are at the pane, or
/// the file is an ordinary one. Told to the model, so it says what to do instead.
pub(super) fn refused(who: &Requester, name: &str, args: &str) -> Option<String> {
    if who.is_present_human() || !matches!(name, "sys:write_file" | "sys:edit") {
        return None;
    }
    // No path to read: the tool says so itself.
    let path = super::lspwarm::path_arg(args)?;
    let places = Places {
        cwd: std::env::current_dir().unwrap_or_default(),
        home: dirs::home_dir(),
        config: dirs::config_dir().map(|d| d.join("crew")),
    };
    places.trusted(&path).then(|| {
        format!(
            "{name} did not run: {} can decide what runs on this computer, so crew lets only the \
             person at its own window change it, not a message or a schedule. Do not look for \
             another way; do the rest, and say what you would have put there",
            path.display()
        )
    })
}

/// The folders the rule is about, handed in so a test can stand in one of its own.
pub(super) struct Places {
    pub cwd: PathBuf,
    pub home: Option<PathBuf>,
    /// Crew's own folder of settings.
    pub config: Option<PathBuf>,
}

impl Places {
    /// Whether `path` is a file something runs or obeys unasked. One whose real place cannot be
    /// told (a link to nothing, a working directory that is gone) counts as one.
    pub(super) fn trusted(&self, path: &Path) -> bool {
        let spelled = self.cwd.join(path);
        let Some(at) = settled(&spelled) else {
            return true;
        };
        // As spelled too: `.crew/check` may be a link to `scripts/check`, and is still the check.
        self.named(&at) || self.named(&spelled) || self.linked_to(&at)
    }

    /// Whether the place `at` is one of those files by its name or its folder.
    fn named(&self, at: &Path) -> bool {
        if below(at, self.config.as_deref()).is_some() {
            return true;
        }
        // Inside the project only what is below it counts: a worktree may itself live under
        // `~/.claude`, and all of it would be refused otherwise.
        let inside = below(at, self.project().as_deref());
        let judged = inside.clone().unwrap_or_else(|| folded(at));
        let leaf = judged.last().map_or("", String::as_str);
        let instructions = |f: &&str| f.eq_ignore_ascii_case(leaf);
        if judged.iter().any(|c| SETTINGS.contains(&c.as_str()))
            || super::agentsmd::FILES.iter().any(instructions)
            || leaf == "head"
            || a_git_folder(at)
        {
            return true;
        }
        inside.is_none() && below(at, self.home.as_deref()).is_some_and(|r| starts_programs(&r))
    }

    /// The repository crew stands in, unless that is the home folder or holds it.
    fn project(&self) -> Option<PathBuf> {
        let root = self.cwd.ancestors().find(|d| d.join(".git").exists())?;
        let holds_home = below(self.home.as_deref().unwrap_or(Path::new("")), Some(root));
        holds_home.is_none().then(|| root.to_path_buf())
    }

    /// Whether one of those files is a link that leads to `at`, or to a folder `at` is in: the
    /// `~/dotfiles/zshrc` behind `~/.zshrc`. One level of each folder is looked at. A link to the
    /// project or to home, or above them, says nothing about what is in them.
    fn linked_to(&self, at: &Path) -> bool {
        let project = self.project();
        let crew = |d: &Path| d.join(".crew");
        let folders = [
            Some(self.cwd.clone()),
            Some(crew(&self.cwd)),
            project.as_deref().map(crew),
            project.clone(),
            self.home.clone(),
            self.config.clone(),
        ];
        let wide = |e: &Path| {
            let roots = [project.as_deref(), self.home.as_deref()];
            roots.iter().flatten().any(|r| below(r, Some(e)).is_some())
        };
        let entries = folders.iter().flatten().filter_map(|d| d.read_dir().ok());
        entries
            .flat_map(|dir| dir.flatten().map(|e| e.path()))
            .filter(|e| is_link(e) && self.named(e) && !wide(e))
            .any(|e| below(at, Some(&e)).is_some())
    }
}

/// Is `to` inside a git folder that is not called `.git`? Git takes any folder holding these three
/// for a repository and runs what its `config` names. No new one can be made from here, since a
/// file called `HEAD` is refused wherever it is.
fn a_git_folder(to: &Path) -> bool {
    let git = |d: &Path| {
        ["HEAD", "objects", "refs"]
            .iter()
            .all(|n| d.join(n).exists())
    };
    to.ancestors().skip(1).any(git)
}

/// A path below the home folder that the shell, git, ssh, a package manager (all the hidden ones)
/// or the system's own launcher reads.
fn starts_programs(rest: &[String]) -> bool {
    let under = |s: &&[&str]| rest.len() >= s.len() && s.iter().zip(rest).all(|(a, b)| a == b);
    rest.first().is_some_and(|c| c.starts_with('.')) || STARTUP.iter().any(under)
}

#[cfg(test)]
#[path = "trustpath_tests.rs"]
mod tests;
