//! `/restore`'s half of resume (resume plan A6): a saved pane with a
//! resume comes back running its program, under the same wrapper
//! `crew pane run` uses, so the command's words arrive as positional
//! parameters, never as shell source, and a shell is left in the folder
//! when the program exits. The saver's half is [`crate::sessionresumepick`].
//!
//! Nothing runs on trust from the file. The saved command is judged again
//! under the rules in force now, with itself as the launch line: a flag
//! the user has since set to `drop` is dropped, one set to `refuse` (or
//! `[resume] enabled = false`) brings the pane back as a plain shell.
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use crew_term::OwnerLaunch;

use crate::app::CrewApp;
use crate::pane::PaneContent;
use crate::resumeconf::ResumeConfig;
use crate::resumepath::Host;
use crate::resumetrust::{judge_if, Ask, Reason};
use crate::sessionresume::SavedResume;
use crate::sessionsave::SavedPane;

/// How long after a resume a program reporting the very command it was
/// resumed with still counts as that resume: a crash in this window saves
/// it `tried`, so it can't loop across launches either.
pub(crate) const AGAIN: Duration = Duration::from_secs(60);

/// A pane `/restore` resumed, and the command it ran.
#[derive(Debug)]
pub(crate) struct Resumed {
    pub uid: u32,
    pub argv: Vec<String>,
    pub at: Instant,
}

impl Resumed {
    pub(crate) fn fresh(&self) -> bool {
        self.at.elapsed() < AGAIN
    }
}

/// What to run for `sr`, or why the pane opens as a plain shell instead.
/// `pane_dir` is the pane's own folder; `is_dir` checks one.
pub(crate) fn verdict(
    sr: &SavedResume,
    pane_dir: Option<&str>,
    cfg: &ResumeConfig,
    host: &Host,
    is_dir: impl Fn(&Path) -> bool,
) -> Result<Vec<String>, &'static str> {
    if sr.tried {
        return Err("tried");
    }
    if sr.cwd.as_deref().is_some_and(|c| !is_dir(Path::new(c))) {
        return Err("dir_gone");
    }
    let (Some(first), false) = (sr.argv.first(), sr.asked.is_empty()) else {
        return Err(Reason::NoRule.word());
    };
    // Crew rebuilt it from a launch checked at save time (identity, wrapper);
    // only the rules can have changed, so it stands in as crew's own launch.
    let launch = OwnerLaunch {
        argv: sr.argv.clone(),
        name: host.base(first),
        exe: sr.asked.first().filter(|a| host.absolute(a)).cloned(),
        cwd: sr.cwd.clone().or_else(|| pane_dir.map(String::from)),
        parent: None,
        first: true,
    };
    let ask = Ask {
        argv: &sr.asked,
        cwd: sr.cwd.as_deref(),
        launch: Some(&launch),
    };
    let rules = crate::resumecompile::rules(cfg, host);
    judge_if(cfg.enabled, &rules, &ask, host)
        .run
        .map_err(Reason::word)
}

/// The status line's tail: how many resumed, how many as shells and why.
pub(crate) fn summary(notes: &[&'static str]) -> String {
    let ran = notes.iter().filter(|w| **w == "resumed").count();
    let mut why: Vec<&str> = notes.iter().copied().filter(|w| *w != "resumed").collect();
    let shells = why.len();
    why.sort_unstable();
    why.dedup();
    match (ran, shells) {
        (0, 0) => String::new(),
        (r, 0) => format!(", {r} resumed"),
        (r, s) => format!(
            ", {r} resumed, {s} as shell{} ({})",
            if s == 1 { "" } else { "s" },
            why.join(", ")
        ),
    }
}

impl CrewApp {
    /// `/restore`: reopen the last run's panes. Each resume is marked tried
    /// in the file before any pane spawns, and the file is deleted only
    /// after this window's panes have.
    pub(crate) fn restore_session(&mut self) {
        self.restore_session_at(crate::sessionsave::path(), Self::restore_from);
    }

    /// [`Self::restore_session`] from `p`, with `replay` opening this
    /// window's panes (a test watches the file from inside it).
    pub(crate) fn restore_session_at(
        &mut self,
        p: Option<PathBuf>,
        replay: impl FnOnce(&mut Self, Vec<SavedPane>),
    ) {
        let panes = crate::sessiontried::take_at(p.clone());
        let any = !panes.is_empty();
        self.restore_hint = None;
        // A session can have been more than one WINDOW. This canvas takes the
        // first window's panes; the rest are handed to `canvas`, which is the
        // only thing that can make a window (see `crate::canvas`).
        let (mine, others) = crate::sessionrestore::split_windows(panes);
        self.pending_windows.extend(others);
        replay(self, mine);
        if let (true, Some(p)) = (any, p) {
            let _ = std::fs::remove_file(p);
        }
    }

    /// A saved shell pane: its program, when the saved resume still
    /// passes, else a plain shell in its folder, the reason noted.
    pub(crate) fn open_shell_saved(&mut self, sp: &SavedPane) {
        if let Some(sr) = &sp.resume {
            let host = Host::here();
            let judged = verdict(
                sr,
                sp.dir.as_deref(),
                &self.config.resume,
                &host,
                Path::is_dir,
            );
            match judged.map(|run| self.open_resumed(sp, sr, run, &host)) {
                Ok(true) => return,
                Ok(false) => self.restore_notes.push("spawn_failed"),
                Err(why) => self.restore_notes.push(why),
            }
        }
        self.spawn_new_pane();
    }

    fn open_resumed(
        &mut self,
        sp: &SavedPane,
        sr: &SavedResume,
        run: Vec<String>,
        host: &Host,
    ) -> bool {
        let aid = crate::panerun::nonce();
        let direct = cfg!(windows);
        let shell = crate::spawn::default_shell();
        let bash = crate::runpane::bash_path();
        let (program, args) = crate::panerun::run_command(&run, direct, false, &shell, bash, &aid);
        let label = sp.label.clone().unwrap_or_else(|| host.base(&run[0]));
        let cwd = sr.cwd.as_deref().or(sp.dir.as_deref()).map(PathBuf::from);
        let Ok(i) = self.open_terminal(&program, &args, label, cwd) else {
            return false;
        };
        let p = &mut self.panes[i];
        p.name = sp.name.clone();
        if let PaneContent::Terminal(t) = &mut p.content {
            match direct {
                true => t.pty.watch_exit(),
                false => t.pty.watch_run(aid),
            }
        }
        let uid = p.uid;
        self.focus_new_pane();
        self.resumed.retain(Resumed::fresh);
        self.resumed.push(Resumed {
            uid,
            argv: run,
            at: Instant::now(),
        });
        self.restore_notes.push("resumed");
        true
    }

    /// Whether pane `uid` was resumed with `argv` under a minute ago.
    pub(crate) fn resumed_again(&self, uid: u32, argv: &[String]) -> bool {
        self.resumed
            .iter()
            .any(|r| r.uid == uid && r.argv == argv && r.fresh())
    }
}

#[cfg(test)]
#[path = "sessionresumeopen_spawn_tests.rs"]
mod spawn_tests;
#[cfg(test)]
#[path = "sessionresumeopen_tests.rs"]
mod tests;
