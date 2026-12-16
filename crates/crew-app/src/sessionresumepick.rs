//! The saver's half of resume (resume plan A6): which of a pane's OSC 7577
//! records the session file keeps, and in what form. `/restore`'s half is
//! [`crate::sessionresumeopen`].
//!
//! A pane can hold records from more than one program — an agent and a
//! tool it started, say. The OUTERMOST owner speaks for the pane: the
//! program the user started is the one that comes back. If the rules do
//! not trust it, the pane saves as a plain shell; a trusted descendant
//! never stands in for it, since that would bring back a different program
//! than the one the pane was running.
use std::hash::{Hash, Hasher};

use crew_term::PtyTerm;

use crate::app::CrewApp;
use crate::claudesessionfile::FileResume;
use crate::pane::{Pane, PaneContent, TermPane};
use crate::resumepath::Host;
use crate::resumerule::Rule;
use crate::resumetrust::{judge_if, Ask, Reason};
use crate::sessionresume::SavedResume;

/// One record of a pane, judged by the rules in force.
#[derive(Debug)]
pub(crate) struct Cand {
    /// Sorts an ancestor before its descendants: its owner's start time
    /// (a process starts no earlier than its parent), then `false` for the
    /// pane's first process, then the pid.
    pub order: (u64, bool, u32),
    pub rule: Option<String>,
    pub run: Result<Vec<String>, Reason>,
    /// The report's own words.
    pub asked: Vec<String>,
    /// The folder the report named, else the one its owner ran in.
    pub cwd: Option<String>,
}

/// [`Cand::order`] for an owner that started at `start` (unknown sorts
/// last), is the pane's first process or not, and has `pid`.
pub(crate) fn order(start: Option<u64>, first: bool, pid: u32) -> (u64, bool, u32) {
    (start.unwrap_or(u64::MAX), !first, pid)
}

/// What a pane saves from its records: the outermost owner's command as
/// the rules rebuilt it, or nothing when the rules do not trust that one.
pub(crate) fn choose(cands: Vec<Cand>) -> Option<SavedResume> {
    let top = cands.into_iter().min_by_key(|c| c.order)?;
    Some(SavedResume {
        argv: top.run.ok()?,
        asked: top.asked,
        cwd: top.cwd,
        rule: top.rule.unwrap_or_default(),
        tried: false,
    })
}

/// Every record `pty` holds, judged.
pub(crate) fn candidates(pty: &PtyTerm, enabled: bool, rules: &[Rule], host: &Host) -> Vec<Cand> {
    pty.resume_records()
        .into_iter()
        .map(|r| {
            let launch = pty.resume_launch(r.pid);
            let ask = Ask {
                argv: &r.argv,
                cwd: r.cwd.as_deref(),
                launch,
            };
            let j = judge_if(enabled, rules, &ask, host);
            let first = launch.is_some_and(|l| l.first);
            Cand {
                order: order(pty.resume_start(r.pid), first, r.pid),
                rule: j.rule,
                run: j.run,
                asked: r.argv.clone(),
                cwd: r.cwd.clone().or_else(|| launch.and_then(|l| l.cwd.clone())),
            }
        })
        .collect()
}

/// The session Claude Code's own files name for a pane's foreground
/// `claude` (resume plan A7), judged as a report of `claude --resume <id>`
/// from that process would be.
pub(crate) fn file_cand(f: &FileResume, enabled: bool, rules: &[Rule], host: &Host) -> Cand {
    let asked = f.asked();
    let ask = Ask {
        argv: &asked,
        cwd: Some(&f.cwd),
        launch: Some(&f.owner.launch),
    };
    let j = judge_if(enabled, rules, &ask, host);
    Cand {
        order: order(Some(f.owner.start), f.owner.launch.first, f.owner.pid),
        rule: j.rule,
        run: j.run,
        asked,
        cwd: Some(f.cwd.clone()),
    }
}

/// A pane's candidates: its records, else the session Claude Code's files
/// name (only ever set for a pane with no record).
fn pane_cands(t: &TermPane, enabled: bool, rules: &[Rule], host: &Host) -> Vec<Cand> {
    match &t.claude_file {
        Some(f) if t.pty.resume_records().is_empty() => vec![file_cand(f, enabled, rules, host)],
        _ => candidates(&t.pty, enabled, rules, host),
    }
}

/// Whether `p` is a terminal holding any record, or a found Claude session.
fn holds(p: &Pane) -> bool {
    matches!(&p.content, PaneContent::Terminal(t)
        if !t.pty.resume_records().is_empty() || t.claude_file.is_some())
}

/// What a save would record about `p`'s resume state, hashed for the
/// autosave signature: a record accepted, changed or dropped is a change
/// worth writing before a crash, and so is a resumed program's first
/// minute ending (its `tried` mark comes off).
pub(crate) fn signature(app: &CrewApp, p: &Pane, h: &mut impl Hasher) {
    if let PaneContent::Terminal(t) = &p.content {
        for r in t.pty.resume_records() {
            (r.pid, &r.argv, &r.cwd).hash(h);
        }
        if let Some(f) = &t.claude_file {
            (f.owner.pid, f.owner.start, &f.id, &f.cwd).hash(h);
        }
        app.resumed
            .iter()
            .any(|r| r.uid == p.uid && r.fresh())
            .hash(h);
    }
}

impl CrewApp {
    /// Each pane's resume, by pane index. The rules are compiled only when
    /// some pane holds a record, which most saves never see.
    pub(crate) fn resume_picks(&self) -> Vec<Option<SavedResume>> {
        if !self.panes.iter().any(holds) {
            return vec![None; self.panes.len()];
        }
        let cfg = &self.config.resume;
        let host = Host::here();
        let rules = crate::resumecompile::rules(cfg, &host);
        self.panes
            .iter()
            .map(|p| {
                let PaneContent::Terminal(t) = &p.content else {
                    return None;
                };
                let mut sr = choose(pane_cands(t, cfg.enabled, &rules, &host))?;
                sr.tried = self.resumed_again(p.uid, &sr.argv);
                Some(sr)
            })
            .collect()
    }

    /// Drop each record whose owner has been gone for its linger, so a
    /// save never keeps a program that ended a while ago. The 1 s poll does
    /// the same; this closes the gap before a save.
    pub(crate) fn sweep_resumes(&mut self) {
        for p in &mut self.panes {
            if let PaneContent::Terminal(t) = &mut p.content {
                t.pty.sweep_resume();
            }
        }
    }
}

#[cfg(test)]
#[path = "sessionresumepick_tests.rs"]
mod tests;
