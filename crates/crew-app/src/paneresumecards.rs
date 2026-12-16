//! `crew pane resume`: the OSC 7577 records a pane holds (resume plan A4),
//! as wire cards and as the lines the text form prints. Each is a request
//! a program made; the trust rules (A5, `resumetrust`) say whether it would
//! run and what would.
use crate::claudesessionfile::FileResume;
use crate::ipc_types::{Reply, ResumeCard};
use crate::pane::{Pane, PaneContent};
use crate::resumeconf::ResumeConfig;
use crate::resumepath::Host;
use crate::resumerule::Rule;
use crate::resumetrust::{judge_if, Ask};

/// Every record of `p`, owners checked first so a program that exited over
/// 2 s ago is not listed; none for a pane that is not a terminal.
pub(crate) fn cards(p: &mut Pane, cfg: &ResumeConfig) -> Vec<ResumeCard> {
    let PaneContent::Terminal(t) = &mut p.content else {
        return Vec::new();
    };
    t.pty.sweep_resume();
    let host = Host::here();
    let rules = crate::resumecompile::rules(cfg, &host);
    if let Some(f) = t
        .claude_file
        .as_ref()
        .filter(|_| t.pty.resume_records().is_empty())
    {
        return vec![file_card(f, cfg, &rules, &host)];
    }
    t.pty
        .resume_records()
        .into_iter()
        .map(|r| {
            let ask = Ask {
                argv: &r.argv,
                cwd: r.cwd.as_deref(),
                launch: t.pty.resume_launch(r.pid),
            };
            let j = judge_if(cfg.enabled, &rules, &ask, &host);
            ResumeCard {
                owner: r.pid,
                program: r.argv.first().cloned().unwrap_or_default(),
                argv: r.argv.clone(),
                cwd: r.cwd.clone(),
                exited: t.pty.resume_exited(r.pid),
                rule: j.rule,
                trusted: j.run.is_ok(),
                untrusted_reason: j.run.as_ref().err().map(|e| e.word().to_string()),
                run: j.run.unwrap_or_default(),
                from_file: false,
            }
        })
        .collect()
}

/// The card for a session read from Claude Code's own files: its owner is
/// the pane's live foreground `claude`.
fn file_card(f: &FileResume, cfg: &ResumeConfig, rules: &[Rule], host: &Host) -> ResumeCard {
    let c = crate::sessionresumepick::file_cand(f, cfg.enabled, rules, host);
    ResumeCard {
        owner: f.owner.pid,
        program: "claude".into(),
        argv: c.asked,
        cwd: c.cwd,
        exited: false,
        rule: c.rule,
        trusted: c.run.is_ok(),
        untrusted_reason: c.run.as_ref().err().map(|e| e.word().to_string()),
        run: c.run.unwrap_or_default(),
        from_file: true,
    }
}

/// The reply to `PaneAct::Resume` for `p`.
pub(crate) fn reply(p: &mut Pane, cfg: &ResumeConfig) -> Reply {
    Reply::Resume {
        pane: crate::paneaddr::format(p.uid),
        records: cards(p, cfg),
        warnings: crate::resumecompile::compile_all(cfg, &Host::here()).1,
    }
}

/// One line per record: owner, `live`, `exited` or `file` (read from
/// Claude Code's session files, not reported), the folder (`-` when the
/// program named none), the command reported, then the verdict (`trusted`
/// or the reason it is not) and what would run (`-` when nothing would),
/// each word quoted for `sh` when it has to be.
pub(crate) fn lines(records: &[ResumeCard]) -> String {
    let mut out = String::new();
    let words = |v: &[String]| v.iter().map(|a| quoted(a)).collect::<Vec<_>>().join(" ");
    for r in records {
        let state = match (r.from_file, r.exited) {
            (true, _) => "file",
            (false, true) => "exited",
            (false, false) => "live",
        };
        let cwd = r.cwd.as_deref().map_or_else(|| "-".into(), quoted);
        let verdict = match (r.trusted, &r.untrusted_reason) {
            (true, _) => "trusted",
            (false, Some(why)) => why.as_str(),
            (false, None) => "untrusted",
        };
        let run = if r.run.is_empty() {
            "-".to_string()
        } else {
            words(&r.run)
        };
        out.push_str(&format!(
            "{}\t{state}\t{cwd}\t{}\t{verdict}\t{run}\n",
            r.owner,
            words(&r.argv)
        ));
    }
    out
}

/// `word` as `sh` reads it back as one word: bare when that is safe,
/// else in single quotes.
fn quoted(word: &str) -> String {
    let plain = |c: char| c.is_ascii_alphanumeric() || "-_./=:,+@%".contains(c);
    if !word.is_empty() && word.chars().all(plain) {
        word.to_string()
    } else {
        format!("'{}'", word.replace('\'', "'\\''"))
    }
}

#[cfg(test)]
#[path = "paneresumecards_tests.rs"]
pub(crate) mod tests;
