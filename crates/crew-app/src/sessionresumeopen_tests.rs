use super::*;
use crate::resumetrust::fixture::{host, s, U};

/// What crew saved for a claude started as `claude --model opus …` that
/// reported `claude --resume U`: the rebuilt command, and the report.
fn saved(run: &[&str]) -> SavedResume {
    SavedResume {
        argv: s(run),
        asked: s(&["claude", "--resume", U]),
        rule: "claude".into(),
        ..Default::default()
    }
}

fn judged(sr: &SavedResume, cfg: &ResumeConfig) -> Result<Vec<String>, &'static str> {
    verdict(sr, Some("/w"), cfg, &host(), |_| true)
}

/// The saved command, judged again as its own launch line, comes back as
/// itself: the rule's own words are skipped, not doubled.
#[test]
fn a_saved_command_judged_again_is_itself() {
    let run = ["claude", "--resume", U, "--model", "opus", "--verbose"];
    assert_eq!(judged(&saved(&run), &ResumeConfig::default()), Ok(s(&run)));
}

/// Rules changed since the save take effect at `/restore`.
#[test]
fn rules_changed_since_the_save_decide() {
    let skip = crate::resumeconf::SKIP_PERMISSIONS;
    let sr = saved(&["claude", "--resume", U, skip, "--model", "opus"]);
    let mut cfg = ResumeConfig::default();
    assert_eq!(judged(&sr, &cfg), Ok(sr.argv.clone()));
    cfg.set_skip_permissions("drop");
    assert_eq!(
        judged(&sr, &cfg),
        Ok(s(&["claude", "--resume", U, "--model", "opus"]))
    );
    cfg.set_skip_permissions("refuse");
    assert_eq!(judged(&sr, &cfg), Err("flag_not_listed"));
    cfg = ResumeConfig {
        enabled: false,
        ..Default::default()
    };
    assert_eq!(judged(&sr, &cfg), Err("resume_off"));
}

/// A rule's `dir` is checked against the pane's folder when the program
/// named none.
#[test]
fn a_rule_s_dir_is_checked_against_the_pane_s_folder() {
    let mut cfg = ResumeConfig::default();
    cfg.trust
        .insert("claude".into(), toml::from_str("dir = \"/w\"").unwrap());
    let sr = saved(&["claude", "--resume", U]);
    let at = |dir| verdict(&sr, Some(dir), &cfg, &host(), |_| true);
    assert_eq!(at("/w/app"), Ok(sr.argv.clone()));
    assert_eq!(at("/elsewhere"), Err("dir_not_allowed"));
}

#[test]
fn tried_gone_or_unreported_commands_open_as_shells() {
    let cfg = ResumeConfig::default();
    let tried = SavedResume {
        tried: true,
        ..saved(&["claude", "--resume", U])
    };
    assert_eq!(judged(&tried, &cfg), Err("tried"));
    let gone = SavedResume {
        cwd: Some("/nowhere".into()),
        ..saved(&["claude", "--resume", U])
    };
    let only = |p: &Path| p != Path::new("/nowhere");
    assert_eq!(verdict(&gone, None, &cfg, &host(), only), Err("dir_gone"));
    // A file from before `asked` was saved: nothing to judge, so no run.
    let old = SavedResume {
        asked: Vec::new(),
        ..saved(&["claude", "--resume", U])
    };
    assert_eq!(judged(&old, &cfg), Err("no_rule"));
}

#[test]
fn the_status_tail_counts_and_names_reasons() {
    assert_eq!(summary(&[]), "");
    assert_eq!(summary(&["resumed", "resumed"]), ", 2 resumed");
    assert_eq!(
        summary(&["tried", "resumed", "dir_gone", "tried"]),
        ", 1 resumed, 3 as shells (dir_gone, tried)"
    );
}

/// `/restore` from a file: the file says `tried` (and is still there)
/// while the panes open, and is gone once they have.
#[test]
fn restore_marks_the_file_before_replaying_and_deletes_it_after() {
    let p = std::env::temp_dir().join(format!("crew-restore-at-{}.toml", std::process::id()));
    let pane = SavedPane {
        resume: Some(saved(&["claude", "--resume", U])),
        ..SavedPane::shell(std::env::temp_dir().to_string_lossy().into_owned())
    };
    crate::sessionsave::save_at(Some(p.clone()), vec![pane]);
    let mut app = CrewApp::default();
    let mut seen = None;
    app.restore_session_at(Some(p.clone()), |_, mine| {
        let file = crate::sessionsave::load_at(Some(p.clone()));
        let marked = file
            .iter()
            .all(|sp| sp.resume.as_ref().is_some_and(|r| r.tried));
        seen = Some((file.len(), marked, mine.len()));
    });
    assert_eq!(seen, Some((1, true, 1)));
    assert!(!p.exists());
}
