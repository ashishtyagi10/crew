use super::*;
use crate::resumeconf::ResumeConfig;
use crate::resumetrust::fixture::{host, launch, rules_of, U};
use crew_term::OwnerLaunch;

pub(crate) const PID: u32 = 4242;
/// The OS's start time of [`PID`], in seconds.
pub(crate) const START: u64 = 1_800_000_000;
/// An absolute folder on this OS (`/…` is relative to a drive on Windows).
/// Forward slashes: [`body`] puts it into JSON unescaped.
pub(crate) const CWD: &str = if cfg!(windows) {
    "C:/Users/me/my.app_x y"
} else {
    "/Users/me/my.app_x y"
};

/// Claude Code's folder under a temp dir: a session file for [`PID`] with
/// `body`, and the transcript of session [`U`] in [`CWD`]'s project.
pub(crate) fn root_with(body: &str) -> tempfile::TempDir {
    let d = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(d.path().join("sessions")).unwrap();
    std::fs::write(d.path().join(format!("sessions/{PID}.json")), body).unwrap();
    let proj = d.path().join("projects").join(slug(CWD));
    std::fs::create_dir_all(&proj).unwrap();
    std::fs::write(proj.join(format!("{U}.jsonl")), "{}\n").unwrap();
    d
}

/// A session file as Claude Code 2.1.348 writes it (fields seen on this
/// Mac, values made up), started `ms` after [`START`].
pub(crate) fn body(pid: u32, ms: i64, id: &str, cwd: &str) -> String {
    let at = START as i64 * 1000 + ms;
    format!(
        r#"{{"pid":{pid},"sessionId":"{id}","cwd":"{cwd}","startedAt":{at},
        "procStart":"Wed Dec 16 09:22:43 2026","version":"2.1.348",
        "kind":"interactive","entrypoint":"cli","status":"idle"}}"#
    )
}

pub(crate) fn good() -> String {
    body(PID, 765, U, CWD)
}

#[test]
fn the_slug_is_claude_codes_folder_name() {
    assert_eq!(slug("/Users/me/my.app_x y"), "-Users-me-my-app-x-y");
    // A folder name seen in this Mac's ~/.claude/projects.
    assert_eq!(
        slug("/private/tmp/claude-501/-Users-atyagi-code-crew/0beb230b/scratchpad"),
        "-private-tmp-claude-501--Users-atyagi-code-crew-0beb230b-scratchpad"
    );
}

#[test]
fn the_file_named_after_the_pid_gives_its_session() {
    let d = root_with(&good());
    assert_eq!(
        find(d.path(), PID, START),
        Some((U.to_string(), CWD.to_string()))
    );
}

/// A file left by an earlier process with the same pid, a file that names
/// another pid, and a start time that does not match all find nothing.
#[test]
fn another_process_s_file_finds_nothing() {
    let d = root_with(&body(PID + 1, 0, U, CWD));
    assert_eq!(find(d.path(), PID, START), None);
    let d = root_with(&body(PID, -3_000, U, CWD));
    assert_eq!(find(d.path(), PID, START), None);
    let d = root_with(&good());
    assert_eq!(find(d.path(), PID + 1, START), None);
}

/// A slow start is not another process: Claude Code writes its file once
/// it is up, after the OS's start time.
#[test]
fn a_file_written_later_than_the_start_is_this_process_s() {
    for ms in [-1_500, 3_500, 60_000] {
        let d = root_with(&body(PID, ms, U, CWD));
        assert!(find(d.path(), PID, START).is_some(), "{ms}");
    }
}

#[test]
fn an_odd_id_or_folder_finds_nothing() {
    for (id, cwd) in [
        ("../../etc/passwd", CWD),
        ("not-a-uuid", CWD),
        (U, "Users/me/my.app_x y"),
    ] {
        let d = root_with(&body(PID, 0, id, cwd));
        // Its transcript exists too, so only the id check can refuse it.
        let proj = d.path().join("projects").join(slug(CWD));
        std::fs::write(proj.join(format!("{id}.jsonl")), "{}\n").ok();
        assert_eq!(find(d.path(), PID, START), None, "{id} {cwd}");
    }
    for bad in ["", "[]", "{\"pid\":4242}", "not json"] {
        let d = root_with(bad);
        assert_eq!(find(d.path(), PID, START), None, "{bad}");
    }
}

/// A session with no message yet has no transcript, and `--resume` of it
/// would fail: nothing is found.
#[test]
fn a_session_with_no_transcript_finds_nothing() {
    let d = root_with(&good());
    std::fs::remove_dir_all(d.path().join("projects")).unwrap();
    assert_eq!(find(d.path(), PID, START), None);
}

#[test]
fn an_oversized_file_is_not_read() {
    let pad = " ".repeat(MAX_BYTES as usize);
    let d = root_with(&format!("{}{pad}", good()));
    assert_eq!(find(d.path(), PID, START), None);
}

pub(crate) fn owner(l: OwnerLaunch) -> ForegroundOwner {
    ForegroundOwner {
        pid: PID,
        start: START,
        launch: l,
    }
}

#[test]
fn only_a_process_named_claude_is_looked_up() {
    let d = root_with(&good());
    let f = resume_of(d.path(), owner(launch(&["claude", "--model", "opus"]))).unwrap();
    assert_eq!(f.asked(), ["claude", "--resume", U]);
    assert_eq!(f.cwd, CWD);
    let mut vim = launch(&["vim"]);
    vim.name = "vim".into();
    assert_eq!(resume_of(d.path(), owner(vim)), None);
}

/// The session goes through the claude rule with the process's own launch
/// line, as a hook's report would: its flags come back, and a claude under
/// a wrapper is not resumed.
#[test]
fn a_found_session_is_judged_by_the_trust_rules() {
    let d = root_with(&good());
    let rules = rules_of(&ResumeConfig::default());
    let f = resume_of(d.path(), owner(launch(&["claude", "--model", "opus"]))).unwrap();
    let c = crate::sessionresumepick::file_cand(&f, true, &rules, &host());
    assert_eq!(c.run.unwrap(), ["claude", "--resume", U, "--model", "opus"]);
    assert_eq!(c.cwd.as_deref(), Some(CWD));

    let mut wrapped = launch(&["claude"]);
    wrapped.parent = Some("sandbox-exec".into());
    let f = resume_of(d.path(), owner(wrapped)).unwrap();
    let c = crate::sessionresumepick::file_cand(&f, true, &rules, &host());
    assert_eq!(c.run, Err(crate::resumetrust::Reason::Wrapped));

    let f = resume_of(d.path(), owner(launch(&["claude"]))).unwrap();
    let c = crate::sessionresumepick::file_cand(&f, false, &rules, &host());
    assert!(c.run.is_err(), "resume off runs nothing");
}
