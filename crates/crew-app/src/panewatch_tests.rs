use super::*;
use crate::pane::PaneContent;
use crate::panewait::Runs;
use crew_term::GridSize;

pub(crate) const GRID: GridSize = GridSize { cols: 80, rows: 24 };

fn far(name: &str) -> Pane {
    Pane {
        name: Some(name.to_string()),
        ..crate::testpane::blank(
            PaneContent::Far(crate::farpane::FarPane::new(std::env::temp_dir())),
            GRID,
        )
    }
}

/// Observe one window's `panes` with nothing focused.
pub(crate) fn look(w: &mut Watch, panes: &mut [Pane], mono: u64) -> Vec<(u32, Kind)> {
    let runs = Runs::default();
    w.observe(
        &mut [View {
            panes,
            focused: None,
            runs: &runs,
        }],
        mono,
    )
}

/// Close the middle of three panes: the close names its uid, the one that
/// was second, not whatever now stands at index 1.
#[test]
fn closing_the_middle_pane_reports_its_own_uid() {
    let mut panes = vec![far("a"), far("b"), far("c")];
    let uids: Vec<u32> = panes.iter().map(|p| p.uid).collect();
    let mut w = Watch::default();
    let opened = look(&mut w, &mut panes, 0);
    assert_eq!(opened.iter().map(|(u, _)| *u).collect::<Vec<_>>(), uids);
    panes.remove(1);
    let closed = look(&mut w, &mut panes, 0);
    let label = Some("b".to_string());
    let kind = "far".to_string();
    assert_eq!(closed, vec![(uids[1], Kind::PaneClosed { label, kind })]);
}

/// A pane carried to another window is neither closed nor opened.
#[test]
fn a_pane_moving_windows_is_not_news() {
    let mut a = vec![far("a"), far("b")];
    let mut b = Vec::new();
    let runs = Runs::default();
    let mut w = Watch::default();
    let both = |w: &mut Watch, a: &mut Vec<Pane>, b: &mut Vec<Pane>| {
        let mut v = [
            View {
                panes: a,
                focused: None,
                runs: &runs,
            },
            View {
                panes: b,
                focused: None,
                runs: &runs,
            },
        ];
        w.observe(&mut v, 0)
    };
    assert_eq!(both(&mut w, &mut a, &mut b).len(), 2);
    b.push(a.remove(1));
    assert_eq!(both(&mut w, &mut a, &mut b), vec![]);
}

#[test]
fn a_rename_and_a_state_move_are_reported_once() {
    let mut panes = vec![far("a")];
    let uid = panes[0].uid;
    let mut w = Watch::default();
    look(&mut w, &mut panes, 0);
    panes[0].name = Some("b\x1b[2J".into());
    panes[0].dir = Some("/tmp/x".into());
    crate::attention::raise(&mut panes[0], crate::notify::NotifyKind::Failed, 0);
    let title = "b[2J".to_string();
    let to = "failed".to_string();
    let from = "idle".to_string();
    assert_eq!(
        look(&mut w, &mut panes, 0),
        vec![
            (uid, Kind::TitleChanged { title }),
            (
                uid,
                Kind::CwdChanged {
                    cwd: "/tmp/x".into()
                }
            ),
            (uid, Kind::StateChanged { from, to }),
        ]
    );
    assert_eq!(look(&mut w, &mut panes, 0), vec![]);
}

/// Focus moves are reported when the focused pane changes, not every tick.
#[test]
fn focus_is_reported_on_the_move() {
    let mut panes = vec![far("a"), far("b")];
    let ub = panes[1].uid;
    let runs = Runs::default();
    let mut w = Watch::default();
    let at = |w: &mut Watch, panes: &mut Vec<Pane>, f: usize| {
        let mut v = [View {
            panes,
            focused: Some(f),
            runs: &runs,
        }];
        w.observe(&mut v, 0)
    };
    at(&mut w, &mut panes, 0);
    assert_eq!(at(&mut w, &mut panes, 1), vec![(ub, Kind::FocusChanged)]);
    assert_eq!(at(&mut w, &mut panes, 1), vec![]);
}

/// A `--close` run pane can close in the tick its code lands: the code kept
/// for `wait` is reported before the close.
#[test]
fn a_run_pane_gone_before_its_end_was_seen_reports_the_kept_code() {
    let mut panes = vec![far("run")];
    let uid = panes[0].uid;
    let mut w = Watch::default();
    look(&mut w, &mut panes, 0);
    let mut runs = Runs::default();
    runs.keep(uid, Some(7));
    let mut none: Vec<Pane> = Vec::new();
    let mut v = [View {
        panes: &mut none,
        focused: None,
        runs: &runs,
    }];
    let got = w.observe(&mut v, 0);
    let kinds: Vec<&Kind> = got.iter().map(|(_, k)| k).collect();
    assert!(
        matches!(
            kinds[..],
            [Kind::RunFinished { code: Some(7) }, Kind::PaneClosed { .. }]
        ),
        "{kinds:?}"
    );
}
