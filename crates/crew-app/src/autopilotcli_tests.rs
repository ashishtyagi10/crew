#![cfg_attr(not(unix), allow(dead_code, unused_imports))]
use super::*;
use crate::autopilottestkit::{agent_pane, Sink};

fn line(args: &[&str]) -> Line {
    let args: Vec<String> = ["autopilot"]
        .iter()
        .chain(args)
        .map(|s| s.to_string())
        .collect();
    crate::panecli::parse(&args).unwrap()
}

fn act_of(args: &[&str]) -> Result<(Option<String>, AutoAct), String> {
    act(&line(args), Some("pane:9".into()))
}

#[test]
fn on_and_off_need_the_pane_named_status_does_not() {
    let on = AutoAct::On {
        goal: "make the tests pass".into(),
    };
    assert_eq!(
        act_of(&["-p", "p0", "make", "the", "tests", "pass"]),
        Ok((Some("p0".into()), on))
    );
    assert_eq!(
        act_of(&["-p", "p0", "--off"]),
        Ok((Some("p0".into()), AutoAct::Off))
    );
    assert!(act_of(&["--off"]).is_err(), "off of $CREW_PANE by default");
    assert!(
        act_of(&["make", "it", "so"]).is_err(),
        "on for $CREW_PANE by default"
    );
    assert!(act_of(&["-p", "p0", "--off", "goal"]).is_err());
    assert_eq!(act_of(&[]), Ok((Some("pane:9".into()), AutoAct::Status)));
    assert_eq!(act_of(&["p1"]), Ok((Some("p1".into()), AutoAct::Status)));
    assert_eq!(
        act_of(&["-p", "p1"]),
        Ok((Some("p1".into()), AutoAct::Status))
    );
}

#[cfg(unix)]
#[test]
fn a_script_turns_it_on_reads_it_and_turns_it_off() {
    let mut app = CrewApp::default();
    app.panes.push(agent_pane("sleep 30", &Sink::default()));
    let uid = app.panes[0].uid;
    let on = AutoAct::On {
        goal: " ship it ".into(),
    };
    let Reply::Autopilot { card: Some(c), .. } = app.pane_autopilot(0, on) else {
        panic!("on")
    };
    assert_eq!((c.goal.as_str(), c.answers), ("ship it", 0));
    assert!(app.autopilot.panes.contains_key(&uid));
    let r = app.pane_autopilot(0, AutoAct::Status);
    assert!(matches!(r, Reply::Autopilot { card: Some(_), .. }), "{r:?}");
    let r = app.pane_autopilot(0, AutoAct::Off);
    assert!(matches!(r, Reply::Autopilot { card: None, .. }), "{r:?}");
    assert!(app.autopilot.panes.is_empty());
    assert!(app.autopilot.retired.contains_key(&uid), "its log is kept");
}

#[test]
fn only_a_terminal_gets_one() {
    let mut app = CrewApp::default();
    let grid = crew_term::GridSize { cols: 80, rows: 24 };
    let chat = crate::pane::PaneContent::Todo(crate::todopane::TodoPane::new());
    app.panes.push(crate::testpane::blank(chat, grid));
    let on = AutoAct::On { goal: "x".into() };
    assert!(matches!(app.pane_autopilot(0, on), Reply::Failed { .. }));
    assert!(app.autopilot.panes.is_empty());
}

#[test]
fn status_of_an_off_pane_exits_one_and_on_off_exit_zero() {
    let off = outcome("pane:3", None, &line(&["p3"]));
    assert_eq!(off, ("pane:3 autopilot off\n".into(), 1));
    assert_eq!(outcome("pane:3", None, &line(&["-p", "p3", "--off"])).1, 0);
    let c = AutopilotCard {
        goal: "ship".into(),
        paused: None,
        answers: 2,
        log: vec!["10:00:00  a question \u{2192} pressed 1".into()],
    };
    let (out, code) = outcome("pane:3", Some(c.clone()), &line(&["p3"]));
    assert_eq!(code, 0);
    assert!(
        out.starts_with("pane:3 autopilot on \u{b7} 2 answers \u{b7} goal: ship\n"),
        "{out}"
    );
    assert!(out.contains("  10:00:00  a question"), "{out}");
    let (json, _) = outcome("pane:3", Some(c), &line(&["p3", "--json"]));
    let v: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert_eq!(v["autopilot"]["answers"], 2);
}
