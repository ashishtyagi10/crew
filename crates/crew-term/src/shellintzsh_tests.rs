//! Real zsh under crew's injected ZDOTDIR (see `shellint`).
use std::path::Path;
use std::time::{Duration, Instant};

use super::*;

fn args(a: &[&str]) -> Vec<String> {
    a.iter().map(|s| s.to_string()).collect()
}

/// Real zsh in a real pty, in a throwaway HOME whose rc files stand in for a
/// user with starship: the user's files must both run, ZDOTDIR must come back,
/// and crew must RECORD the marks (the model's own, not just their bytes).
#[cfg(unix)]
fn run_zsh(orig_zdotdir: Option<&str>) -> Option<(String, Vec<crate::ShellMark>, String)> {
    use crate::{GridSize, PtyTerm, TermModel};
    use std::io::Write;
    if !Path::new("/bin/zsh").exists() {
        return None;
    }
    let home = std::env::temp_dir().join(format!(
        "crew-si-home-{}-{}",
        std::process::id(),
        orig_zdotdir.is_some()
    ));
    let rc = orig_zdotdir.map_or(home.clone(), |z| home.join(z));
    std::fs::create_dir_all(&rc).unwrap();
    std::fs::write(rc.join(".zshenv"), "export MARK_ENV=1\n").unwrap();
    // A starship stand-in: its own precmd() that runs commands (resetting $?),
    // and a prompt it owns.
    std::fs::write(
        rc.join(".zshrc"),
        "export MARK_RC=1\nMARK_P=0\nPS1='%# '\nprecmd() { MARK_P=$((MARK_P+1)); true; }\nMARK_F=\"[${precmd_functions[*]}]\"\n",
    )
    .unwrap();
    let zd = orig_zdotdir.map(|z| home.join(z).to_string_lossy().into_owned());
    let zd = zd.as_deref().unwrap_or("");
    let env = [("HOME", home.to_str().unwrap()), ("ZDOTDIR", zd)];
    let mut term = PtyTerm::spawn_with_env(
        GridSize {
            cols: 100,
            rows: 30,
        },
        "/bin/zsh",
        &args(&["-i"]),
        Some(&home),
        &env,
    )
    .unwrap();
    let mut w = term.writer();
    let text = |t: &PtyTerm| {
        let mut cs = t.cells(true);
        cs.sort_by_key(|c| (c.row, c.col));
        cs.iter().map(|c| c.c).collect::<String>()
    };
    let (mut marks, mut last) = (Vec::new(), String::new());
    let mut send = |term: &mut PtyTerm, line: &str, want: &str| {
        w.write_all(line.as_bytes()).unwrap();
        w.flush().unwrap();
        let end = Instant::now() + Duration::from_secs(8);
        while Instant::now() < end && !text(term).contains(want) {
            term.try_read();
            marks.extend(term.take_shell());
            std::thread::sleep(Duration::from_millis(20));
        }
        std::thread::sleep(Duration::from_millis(300));
        term.try_read();
        marks.extend(term.take_shell());
        last = text(term);
    };
    send(
        &mut term,
        "echo E=$MARK_ENV R=$MARK_RC Z=${ZDOTDIR-UNSET}\n",
        "Z=",
    );
    send(&mut term, "false\n", "");
    send(&mut term, "\n", ""); // a bare Enter ran nothing
    send(&mut term, "echo F=$MARK_F\n", "F=[");
    send(&mut term, "echo P=$MARK_P\n", "P=");
    let out = format!("{:?}", term.command_output());
    let _ = std::fs::remove_dir_all(&home);
    Some((last, marks, out))
}

#[cfg(unix)]
fn assert_run(orig: Option<&str>, zdotdir_shown: &str) {
    use crate::ShellMark::*;
    let Some((screen, marks, out)) = run_zsh(orig) else {
        return;
    };
    assert!(
        screen.contains(&format!("E=1R=1Z={zdotdir_shown}")),
        "user files ran, ZDOTDIR handed back: {screen}"
    );
    assert!(
        screen.contains("F=[_crew_si_boot]"),
        "only the one-shot waits while .zshrc runs: {screen}"
    );
    assert!(marks.contains(&Prompt), "A: {marks:?}");
    assert!(marks.contains(&OutputStart), "C: {marks:?}");
    assert!(
        marks.contains(&Done(Some(1))),
        "D;1 after `false` despite the user's precmd(): {marks:?}"
    );
    assert!(marks.contains(&Done(Some(0))), "D;0 after echo: {marks:?}");
    let n = |m| marks.iter().filter(|x| **x == m).count();
    assert_eq!(
        n(Done(Some(1))) + n(Done(Some(0))),
        n(OutputStart),
        "one D per C, none for the first prompt: {marks:?}"
    );
    assert_eq!(marks.first(), Some(&Prompt), "{marks:?}");
    assert!(
        screen.contains("P=4") || screen.contains("P=5"),
        "the user's own precmd still ran each prompt: {screen}"
    );
    assert!(
        out.contains("P=") && out.contains("echo"),
        "copy-last-output works: {out}"
    );
}

#[cfg(unix)]
#[test]
fn real_zsh_records_marks_beside_the_users_own_rc() {
    assert_run(None, "UNSET");
}

#[cfg(unix)]
#[test]
fn real_zsh_gets_a_users_own_zdotdir_back() {
    assert_run(Some("zd"), "/");
}

/// `zsh -c` under our ZDOTDIR (a script, an agent CLI) still gets the user's
/// `.zshenv` and its own ZDOTDIR, and hooks nothing.
#[cfg(unix)]
#[test]
fn a_non_interactive_zsh_gets_the_users_env_and_no_hooks() {
    if !Path::new("/bin/zsh").exists() {
        return;
    }
    let home = std::env::temp_dir().join(format!("crew-si-ni-{}", std::process::id()));
    std::fs::create_dir_all(&home).unwrap();
    std::fs::write(home.join(".zshenv"), "export MARK_ENV=1\n").unwrap();
    let dir = dir().unwrap();
    ensure(&dir).unwrap();
    let out = std::process::Command::new("/bin/zsh")
        .args([
            "-c",
            "print \"E=$MARK_ENV Z=${ZDOTDIR-UNSET} F=[${precmd_functions[*]}]\"",
        ])
        .env("HOME", &home)
        .env("ZDOTDIR", &dir)
        .env("CREW_ZSH_ZDOTDIR", "")
        .output()
        .unwrap();
    let out = String::from_utf8_lossy(&out.stdout);
    assert_eq!(out.trim(), "E=1 Z=UNSET F=[]");
    std::fs::remove_dir_all(&home).unwrap();
}
