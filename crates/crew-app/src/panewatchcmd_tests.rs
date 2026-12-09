//! The command edges [`crate::panewatch`] reports, on a real shell pane.
use super::*;
use crate::panewatch::tests::{look, GRID};
use crate::panewatch::Watch;

fn shell() -> Pane {
    crate::pane::spawn_pane("/bin/sh", "/bin/sh", GRID, None).unwrap()
}

fn spans(p: &mut Pane) -> &mut crate::cmdspan::Spans {
    match &mut p.content {
        PaneContent::Terminal(t) => &mut t.spans,
        _ => unreachable!(),
    }
}

fn finished(evs: &[(u32, Kind)]) -> Vec<Option<i32>> {
    let code = |k: &Kind| match k {
        Kind::CommandFinished { code, .. } => Some(*code),
        _ => None,
    };
    evs.iter().filter_map(|(_, k)| code(k)).collect()
}

/// With shell integration the `D` and the poll both see a command end:
/// one `command_finished`, carrying the code.
#[test]
fn a_command_finishes_once_with_its_code() {
    let mut panes = vec![shell()];
    let mut w = Watch::default();
    look(&mut w, &mut panes, 0);
    spans(&mut panes[0]).started("cargo".into(), 0, 1000);
    let started = look(&mut w, &mut panes, 1000);
    let cmd = "cargo".to_string();
    assert!(started.contains(&(panes[0].uid, Kind::CommandStarted { cmd })));
    spans(&mut panes[0]).finished(Some(1), 5, 2000);
    let mut all = look(&mut w, &mut panes, 2000);
    spans(&mut panes[0]).close_at(6, 3000); // the poll, a second later
    all.extend(look(&mut w, &mut panes, 9000));
    assert_eq!(finished(&all), vec![Some(1)]);
}

/// A span the poll closed waits a moment for the shell's code, then is
/// reported without one.
#[test]
fn a_silent_shell_reports_after_the_grace() {
    let mut panes = vec![shell()];
    let mut w = Watch::default();
    look(&mut w, &mut panes, 0);
    spans(&mut panes[0]).started("make".into(), 0, 1000);
    spans(&mut panes[0]).close_at(4, 2000);
    assert_eq!(finished(&look(&mut w, &mut panes, 2100)), vec![]);
    let late = look(&mut w, &mut panes, 2000 + CODE_GRACE_MS);
    assert_eq!(finished(&late), vec![None]);
}

/// Commands run before the watcher first saw the pane are history.
#[test]
fn spans_before_the_first_look_are_not_replayed() {
    let mut panes = vec![shell()];
    spans(&mut panes[0]).started("ls".into(), 0, 10);
    spans(&mut panes[0]).finished(Some(0), 1, 20);
    let mut w = Watch::default();
    let first = look(&mut w, &mut panes, 5000);
    assert_eq!(first.len(), 1, "only pane_opened: {first:?}");
}

/// A `D` for a command too fast for the poll (no span of its own) is still
/// reported, with its code; one that lands on a span is left to the span.
#[test]
fn a_fast_commands_done_is_reported_by_its_mark() {
    let mut p = shell();
    let uid = p.uid;
    let mut notes = Vec::new();
    let PaneContent::Terminal(t) = &mut p.content else {
        unreachable!()
    };
    t.spans.started("cargo".into(), 0, 10);
    crate::paneevents::done_mark(t, Some(0), (3, 20), uid, &mut notes);
    assert_eq!(notes, vec![], "the span carries this one");
    crate::paneevents::done_mark(t, Some(1), (4, 30), uid, &mut notes);
    let fast = Kind::CommandFinished {
        cmd: None,
        code: Some(1),
    };
    assert_eq!(notes, vec![(uid, fast)]);
}
