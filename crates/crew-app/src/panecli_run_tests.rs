use super::*;
use crate::panecli::parse;
use crate::paneops::Place;

fn line(args: &[&str]) -> Line {
    parse(&args.iter().map(|s| s.to_string()).collect::<Vec<_>>()).unwrap()
}

/// After the command's first word, every word is the command's, options too.
#[test]
fn run_options_end_where_the_command_starts() {
    let l = line(&["run", "--tab", "--label", "srv", "ls", "--color", "-p", "x"]);
    assert_eq!(l.words, ["ls", "--color", "-p", "x"]);
    assert_eq!(
        (l.run.place, l.run.label.as_deref(), l.pane),
        (Place::Tab, Some("srv"), None)
    );
    let l = line(&["run", "--close", "--shell", "none", "--", "--weird"]);
    assert_eq!(l.words, ["--weird"]);
    assert!(l.run.close && l.run.direct);
}

#[test]
fn shell_takes_only_none() {
    let args: Vec<String> = ["run", "--shell", "bash", "ls"].map(String::from).to_vec();
    assert!(parse(&args).is_err());
}

#[test]
fn durations_read_as_written() {
    assert_eq!(duration_ms("500ms"), Ok(500));
    assert_eq!(duration_ms("30s"), Ok(30_000));
    assert_eq!(duration_ms("5m"), Ok(300_000));
    assert_eq!(duration_ms("2h"), Ok(7_200_000));
    assert_eq!(duration_ms("90"), Ok(90_000));
    assert!(duration_ms("soon").is_err() && duration_ms("").is_err());
}

/// `wait` never falls back to `$CREW_PANE`: that pane would wait on itself.
#[test]
fn wait_needs_its_pane_named() {
    assert_eq!(wait_target(&line(&["wait", "pane:3"])), Ok("pane:3".into()));
    assert_eq!(wait_target(&line(&["wait", "-p", "srv"])), Ok("srv".into()));
    assert!(wait_target(&line(&["wait"])).is_err());
    assert!(wait_target(&line(&["wait", "a", "b"])).is_err());
}

/// A relative `--cwd` is the CLI's own directory joined to it.
#[test]
fn run_sends_the_clis_directory() {
    let here = std::env::current_dir().unwrap();
    let s = spec(&line(&["run", "--cwd", "sub", "make"])).unwrap();
    assert_eq!(s.cwd, Some(here.join("sub").to_string_lossy().into_owned()));
    let s = spec(&line(&["run", "make"])).unwrap();
    assert_eq!(s.cwd, Some(here.to_string_lossy().into_owned()));
    assert!(spec(&line(&["run"])).is_err());
}

/// The command's code, modulo 256; a run with no code is a failure.
#[test]
fn ended_exits_with_the_code_modulo_256() {
    assert_eq!(ended("pane:1", Some(7), false), 7);
    assert_eq!(ended("pane:1", Some(256), false), 0);
    assert_eq!(ended("pane:1", Some(-1), false), 255);
    assert_eq!(ended("pane:1", None, false), 1);
}
