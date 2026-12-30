use super::{next_run, Click, DOUBLE_CLICK, MAX_RUN};
use std::time::{Duration, Instant};

const AT: (u16, u16) = (5, 2);

/// A press on pane `pane` at [`AT`], the `run`th of its run.
fn click(at: Instant, pane: usize, run: u8) -> Click {
    Click {
        at,
        pane,
        cell: Some(AT),
        run,
    }
}

/// The run a press now on pane 0, `cell`, reaches after a first click at [`AT`].
fn second(cell: Option<(u16, u16)>, shift: bool) -> u8 {
    let t = Instant::now();
    let now = Click {
        cell,
        ..click(t, 0, 1)
    };
    next_run(Some(click(t, 0, 1)), now, shift)
}

#[test]
fn a_first_click_starts_the_run() {
    assert_eq!(next_run(None, click(Instant::now(), 0, 1), false), 1);
}

#[test]
fn clicks_in_quick_succession_widen_the_run() {
    let t = Instant::now();
    let next = |run| next_run(Some(click(t, 0, run)), click(t, 0, 1), false);
    assert_eq!(next(1), 2, "word");
    assert_eq!(next(2), 3, "line");
    // A hand resting on the button must not leave the widest gesture
    // latched: the fourth click is a fresh single click.
    assert_eq!(next(MAX_RUN), 1);
}

/// Two quick clicks in different places used to select the word under the
/// second, whatever lay between them.
#[test]
fn only_a_click_on_the_same_spot_goes_on_with_the_run() {
    assert_eq!(second(Some((6, 3)), false), 2, "a hand slips a cell");
    assert_eq!(second(Some((7, 2)), false), 1);
    assert_eq!(second(Some((5, 4)), false), 1);
    assert_eq!(second(None, false), 1, "the border is another spot");
    assert_eq!(second(Some(AT), true), 2, "Shift+double-click");
    assert_eq!(second(Some((6, 2)), true), 1, "Shift+click one along");
}

#[test]
fn two_clicks_on_the_border_are_a_double_click() {
    let t = Instant::now();
    let border = Click {
        cell: None,
        ..click(t, 0, 1)
    };
    assert_eq!(next_run(Some(border), border, false), 2);
}

#[test]
fn a_click_on_another_pane_starts_its_own_run() {
    let t = Instant::now();
    assert_eq!(next_run(Some(click(t, 0, 1)), click(t, 1, 1), false), 1);
}

#[test]
fn a_slow_second_click_is_a_new_single_click() {
    let now = Instant::now();
    let then = now - DOUBLE_CLICK - Duration::from_millis(1);
    assert_eq!(
        next_run(Some(click(then, 0, 1)), click(now, 0, 1), false),
        1
    );
}
