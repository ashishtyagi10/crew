use std::ffi::OsStr;
use std::path::Path;

use portable_pty::CommandBuilder;

use super::*;

fn args(a: &[&str]) -> Vec<String> {
    a.iter().map(|s| s.to_string()).collect()
}

#[test]
fn a_zsh_gets_crews_zdotdir_and_hands_over_the_original() {
    let dir = Path::new("/c/si");
    let got = env_for("/bin/zsh", &args(&["-l"]), Some("/u/zd"), dir);
    assert_eq!(
        got,
        vec![
            ("ZDOTDIR", "/c/si".to_string()),
            ("CREW_ZSH_ZDOTDIR", "/u/zd".to_string())
        ]
    );
    // None of its own: the hand-back is empty, which the script reads as "unset".
    let got = env_for("zsh", &[], None, dir);
    assert_eq!(got[1], ("CREW_ZSH_ZDOTDIR", String::new()));
}

#[test]
fn nothing_for_other_shells_for_dash_c_or_a_zdotdir_already_ours() {
    let dir = Path::new("/c/si");
    for p in ["bash", "/bin/sh", "fish", "pwsh", "zshx", "/usr/bin/env"] {
        assert!(env_for(p, &[], None, dir).is_empty(), "{p}");
    }
    assert!(env_for("zsh", &args(&["-c", "ls"]), None, dir).is_empty());
    assert!(env_for("zsh", &[], Some("/c/si"), dir).is_empty());
}

#[test]
fn the_off_switch_and_other_programs_leave_the_command_alone() {
    let has = |c: &CommandBuilder| c.get_env("CREW_ZSH_ZDOTDIR").is_some();
    let (mut on, mut off, mut bash) = (
        CommandBuilder::new("zsh"),
        CommandBuilder::new("zsh"),
        CommandBuilder::new("bash"),
    );
    inject_if(true, &mut on, "zsh", &[]);
    inject_if(false, &mut off, "zsh", &[]);
    inject_if(true, &mut bash, "bash", &[]);
    assert!(has(&on) && !has(&off) && !has(&bash));
    assert_eq!(on.get_env("ZDOTDIR"), Some(dir().unwrap().as_os_str()));
}

#[test]
fn the_script_is_written_once_and_rewritten_when_it_differs() {
    let d = std::env::temp_dir().join(format!("crew-si-write-{}", std::process::id()));
    assert!(ensure(&d).is_some());
    let f = d.join(".zshenv");
    assert_eq!(std::fs::read_to_string(&f).unwrap(), ZSHENV);
    std::fs::write(&f, "stale").unwrap();
    assert!(ensure(&d).is_some());
    assert_eq!(std::fs::read_to_string(&f).unwrap(), ZSHENV);
    std::fs::remove_dir_all(&d).unwrap();
    let _ = OsStr::new("");
}
