use super::*;
use crate::resumeconf::ResumeConfig;

/// `sh` signing a report for pid `$$` with the pane's token: `argv` and
/// `cwd` are base64 lists, already encoded.
#[cfg(unix)]
pub(crate) fn signer(argv: &str, cwd: &str) -> String {
    format!(
        r#"B="pid=$$:time=$(date +%s):argv={argv}:cwd={cwd}"; M=$(printf '%s:%s' "$B" "$OSC7577_TOKEN" | shasum -a 256 | cut -c1-64); printf '\033]7577;%s:mac=%s\033\\' "$B" "$M""#
    )
}

/// The pane's first process reports, then keeps running: one live record,
/// words intact, folder with a space in it.
#[cfg(unix)]
#[test]
fn a_live_owner_lists_its_command() {
    // nvim -v, in "/tmp/a b"
    let script = format!("{}; sleep 30", signer("bnZpbQ,LXY", "L3RtcC9hIGI="));
    let mut p = crate::panerecord::tests::live(&script, |t| t.pty.resume_records().len() == 1);
    let got = cards(&mut p, &ResumeConfig::default());
    assert_eq!(got.len(), 1);
    let r = &got[0];
    assert!(r.owner > 0 && !r.exited);
    assert_eq!(
        (r.program.as_str(), r.argv.clone()),
        ("nvim", vec!["nvim".into(), "-v".into()])
    );
    assert_eq!(r.cwd.as_deref(), Some("/tmp/a b"));
    let line = lines(&got);
    assert_eq!(
        (r.rule.as_deref(), r.trusted, r.untrusted_reason.as_deref()),
        (None, false, Some("no_rule")),
        "no rule names nvim"
    );
    assert_eq!(
        line,
        format!("{}\tlive\t'/tmp/a b'\tnvim -v\tno_rule\t-\n", r.owner)
    );
}

/// A child that reports and exits: listed as exited, gone 2 s later, while
/// the pane's own shell is still running.
#[cfg(unix)]
#[test]
fn an_exited_owner_lingers_then_goes() {
    let child = signer("bnZpbQ", "Lw==").replace('\'', r"'\''");
    let script = format!("sh -c '{child}; sleep 30'; sleep 30");
    let mut p = crate::panerecord::tests::live(&script, |t| t.pty.resume_records().len() == 1);
    let owner = cards(&mut p, &ResumeConfig::default())[0].owner;
    assert!(
        !cards(&mut p, &ResumeConfig::default())[0].exited,
        "the child is still running"
    );
    // SAFETY: kill(2) on the pid this test's own child reported.
    unsafe { libc::kill(owner as i32, libc::SIGKILL) };
    let end = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while !cards(&mut p, &ResumeConfig::default())
        .first()
        .is_some_and(|r| r.exited)
    {
        assert!(std::time::Instant::now() < end, "never seen exited");
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    std::thread::sleep(std::time::Duration::from_millis(2100));
    assert!(
        cards(&mut p, &ResumeConfig::default()).is_empty(),
        "the record outlived its owner"
    );
}

#[test]
fn words_come_back_as_one_word_each() {
    let card = ResumeCard {
        owner: 7,
        program: "claude".into(),
        argv: vec!["claude".into(), "it's".into(), String::new(), "a;b".into()],
        cwd: None,
        exited: true,
        untrusted_reason: Some("no_rule".into()),
        ..ResumeCard::default()
    };
    assert_eq!(
        lines(&[card]),
        "7\texited\t-\tclaude 'it'\\''s' '' 'a;b'\tno_rule\t-\n"
    );
}

/// A pane that is not a terminal has no programs, so no records.
#[test]
fn a_pane_that_is_not_a_terminal_has_none() {
    let mut p = crate::testpane::blank(
        PaneContent::Far(crate::farpane::FarPane::new(std::env::temp_dir())),
        crew_term::GridSize { cols: 80, rows: 24 },
    );
    assert!(cards(&mut p, &ResumeConfig::default()).is_empty());
}

/// `crew pane resume [PANE] [--json]` asks for one pane's records, and the
/// text and JSON forms both carry them.
#[test]
fn the_cli_asks_for_one_pane_and_prints_its_records() {
    use crate::ipc_types::{Request, PROTOCOL_V};
    use crate::paneops::PaneAct;
    let words = |a: &[&str]| a.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    let line = |a: &[&str]| crate::panecli::parse(&words(a)).unwrap();
    let req = crate::panecli_req::request(&line(&["resume", "pane:4"])).unwrap();
    let want = Request::Pane {
        v: PROTOCOL_V,
        pane: Some("pane:4".into()),
        act: PaneAct::Resume,
    };
    assert_eq!(req, want);
    assert!(crate::panecli_req::request(&line(&["resume", "p0", "p1"])).is_err());
    let card = ResumeCard {
        owner: 7,
        program: "nvim".into(),
        argv: vec!["nvim".into()],
        cwd: None,
        exited: false,
        rule: Some("vim".into()),
        trusted: true,
        untrusted_reason: None,
        run: vec!["nvim".into(), "-S".into(), "a b.vim".into()],
        from_file: false,
    };
    let reply = |records| Reply::Resume {
        pane: "pane:4".into(),
        records,
        warnings: vec!["resume.trust.x: an empty command".into()],
    };
    let out = |r, a: &[&str]| crate::panecli::outcome(Ok(r), &line(a));
    assert_eq!(
        out(reply(vec![card.clone()]), &["resume"]),
        (
            "warning: resume.trust.x: an empty command\n7\tlive\t-\tnvim\ttrusted\tnvim -S 'a b.vim'\n"
                .to_string(),
            0
        )
    );
    let (json, code) = out(reply(vec![card]), &["resume", "--json"]);
    assert_eq!(code, 0);
    assert!(json.contains(r#""owner":7"#) && json.contains(r#""pane":"pane:4""#));
    assert!(json.contains(r#""trusted":true"#) && json.contains(r#""rule":"vim""#));
    assert!(json.contains(r#""warnings":["resume.trust.x: an empty command"]"#));
}

/// A session read from Claude Code's files says so in the state column.
#[test]
fn a_session_from_claude_s_files_shows_as_file() {
    let card = ResumeCard {
        owner: 7,
        program: "claude".into(),
        argv: vec!["claude".into(), "--resume".into(), "u".into()],
        trusted: true,
        run: vec!["claude".into(), "--resume".into(), "u".into()],
        from_file: true,
        ..ResumeCard::default()
    };
    assert_eq!(
        lines(&[card]),
        "7\tfile\t-\tclaude --resume u\ttrusted\tclaude --resume u\n"
    );
}
