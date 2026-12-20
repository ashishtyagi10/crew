//! [`super`] on a real pty: a stand-in `claude` (a C sleep built with `cc`,
//! the linker Rust already needs on unix; macOS kills a copied `/bin/sleep`
//! and a symlink runs under the name `sleep`) started from an interactive
//! zsh (bash where there is none), so the pane has a real foreground process.
use std::path::Path;
use std::time::{Duration, Instant};

use super::tests::{root_with, CWD};
use super::*;
use crate::pane::{Pane, PaneContent, TermPane};
use crate::resumeconf::ResumeConfig;
use crate::resumetrust::fixture::U;

fn term(p: &mut Pane) -> &mut TermPane {
    match &mut p.content {
        PaneContent::Terminal(t) => t,
        _ => unreachable!(),
    }
}

/// Type `line` into the pane's shell and read until `ready` (or 5 s).
fn type_until(p: &mut Pane, line: &str, ready: impl Fn(&TermPane) -> bool) {
    use std::io::Write;
    let t = term(p);
    t.input.write_all(line.as_bytes()).unwrap();
    t.input.flush().unwrap();
    let end = Instant::now() + Duration::from_secs(5);
    while !ready(t) && Instant::now() < end {
        t.pty.try_read();
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(ready(t), "never ready after typing {line:?}");
}

/// When `pid` started, as the OS says.
fn start_of(pid: u32) -> u64 {
    use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System};
    let mut sys = System::new();
    let id = Pid::from_u32(pid);
    sys.refresh_processes_specifics(
        ProcessesToUpdate::Some(&[id]),
        true,
        ProcessRefreshKind::nothing(),
    );
    sys.process(id).unwrap().start_time()
}

/// Claude Code's session file for `pid` in `root`, naming session [`U`].
fn write_session(root: &Path, pid: u32) {
    let at = start_of(pid) * 1000 + 500;
    let body = format!(r#"{{"pid":{pid},"sessionId":"{U}","cwd":"{CWD}","startedAt":{at}}}"#);
    std::fs::write(root.join(format!("sessions/{pid}.json")), body).unwrap();
}

/// The stand-in, and a pane with an interactive shell to start it from.
fn setup() -> (tempfile::TempDir, std::path::PathBuf, Pane) {
    let d = root_with("{}");
    let claude = d.path().join("claude");
    let src = d.path().join("stub.c");
    let code = "#include <stdlib.h>\n#include <unistd.h>\n\
                int main(int c, char **v) { sleep(c > 1 ? atoi(v[1]) : 30); return 0; }\n";
    std::fs::write(&src, code).unwrap();
    let built = std::process::Command::new("cc")
        .arg("-o")
        .arg(&claude)
        .arg(&src)
        .status()
        .unwrap();
    assert!(built.success(), "cc failed");
    // Linux runners have no zsh; bash without its rc files is as bare.
    let (sh, argv) = if Path::new("/bin/zsh").exists() {
        ("/bin/zsh", vec!["-f", "-i"])
    } else {
        ("/bin/bash", vec!["--norc", "--noprofile", "-i"])
    };
    let argv: Vec<String> = argv.into_iter().map(String::from).collect();
    let p = crate::panerecord::tests::live_as(sh, &argv, |_| true);
    (d, claude, p)
}

/// The whole path: the foreground claude is vetted, its file read, and a
/// cached owner that is no longer the foreground one is not kept.
#[cfg(unix)]
#[test]
fn the_foreground_claude_s_file_is_found() {
    let (d, claude, mut p) = setup();
    type_until(&mut p, &format!("{} 30\n", claude.display()), |t| {
        t.pty.foreground_pid().is_some()
    });
    let t = term(&mut p);
    let fg = t.pty.foreground_pid().unwrap();
    write_session(d.path(), fg);
    t.cmd = Some("claude".into());
    refresh(t, true, Some(d.path()));
    let f = t.claude_file.clone().expect("found");
    assert_eq!((f.owner.pid, f.id.as_str()), (fg, U));

    // A cached owner that is not the foreground process (this test, also
    // a live process with a session file) gives way to the foreground one.
    let me = std::process::id();
    write_session(d.path(), me);
    let mut stale = f.clone();
    stale.owner.pid = me;
    stale.owner.start = start_of(me);
    std::fs::remove_file(d.path().join(format!("sessions/{fg}.json"))).unwrap();
    t.claude_file = Some(stale);
    refresh(t, true, Some(d.path()));
    assert_eq!(t.claude_file, None, "the foreground claude has no file now");
}

/// A pane whose shell signed a report keeps the report: it is what the
/// cards list and the saver keeps, and the refresh finds nothing.
#[cfg(unix)]
#[test]
fn a_report_wins_over_a_found_session() {
    let (d, claude, mut p) = setup();
    // In zsh `$$:time` is `$$` with the `:t` modifier: brace it.
    let sign =
        crate::paneresumecards::tests::signer("bnZpbQ,LXY", "L3RtcC9hIGI=").replace("$$:", "${$}:");
    type_until(&mut p, &format!("{sign}; {} 30\n", claude.display()), |t| {
        t.pty.resume_records().len() == 1 && t.pty.foreground_pid().is_some()
    });
    let t = term(&mut p);
    let fg = t.pty.foreground_pid().unwrap();
    write_session(d.path(), fg);
    t.cmd = Some("claude".into());
    refresh(t, true, Some(d.path()));
    assert_eq!(t.claude_file, None, "a report always wins");

    let owner = t.pty.foreground_owner().unwrap();
    t.claude_file = Some(resume_of(d.path(), owner).unwrap());
    let cards = crate::paneresumecards::cards(&mut p, &ResumeConfig::default());
    assert_eq!(cards.len(), 1);
    assert!(!cards[0].from_file);
    assert_eq!(cards[0].argv, ["nvim", "-v"]);
    let mut app = crate::app::CrewApp::default();
    app.panes.push(p);
    assert_eq!(app.resume_picks(), vec![None], "nvim has no rule: a shell");
}
