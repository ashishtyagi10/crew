//! Secure input follows a real pane's password read, only while crew has focus, edges only.
use super::{wanted, CALLS};
use crate::pointer::prog::app_tests::{app_with, term_pane};
use std::time::{Duration, Instant};

#[test]
fn only_a_focused_window_with_a_password_read_wants_it() {
    assert!(wanted(Some(true), true));
    assert!(
        wanted(None, true),
        "a window that just opened has the focus"
    );
    assert!(
        !wanted(Some(false), true),
        "in the background other apps' hotkeys must work"
    );
    assert!(!wanted(Some(true), false));
}

fn calls() -> Vec<bool> {
    CALLS.with(|c| c.borrow().clone())
}

/// Run `check` every 20 ms for up to 5 s until the hold is `want`.
fn settles(app: &mut crate::app::CrewApp, want: bool) -> bool {
    let deadline = Instant::now() + Duration::from_secs(5);
    while Instant::now() < deadline {
        app.secure_input_check();
        if app.secure_input == want {
            return true;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    false
}

fn type_in(app: &mut crate::app::CrewApp, bytes: &[u8]) {
    use std::io::Write;
    let crate::pane::PaneContent::Terminal(t) = &mut app.panes[0].content else {
        unreachable!("a terminal pane")
    };
    t.input.write_all(bytes).unwrap();
    t.input.flush().unwrap();
}

/// `stty -echo; sleep` in a real `/bin/sh` is the shape `sudo` leaves: on once, off once on
/// blur, on again on focus, off once the read is over; repeated checks call nothing.
#[test]
fn a_password_read_holds_it_and_each_edge_calls_once() {
    CALLS.with(|c| c.borrow_mut().clear());
    let mut app = app_with(vec![term_pane(None)], false, 0);
    app.win_focus = Some(true);
    type_in(&mut app, b"stty -echo; sleep 30\n");
    assert!(settles(&mut app, true), "the password read turns it on");
    app.secure_input_check();
    app.secure_input_check();
    assert_eq!(calls(), vec![true], "a steady state makes no call");
    app.win_focus = Some(false);
    app.secure_input_check();
    assert!(!app.secure_input);
    app.win_focus = Some(true);
    app.secure_input_check();
    assert_eq!(
        calls(),
        vec![true, false, true],
        "blur lets go, focus takes it back"
    );
    // Ctrl+C ends the read; the shell turns echo back on for its own prompt.
    type_in(&mut app, b"\x03stty echo; sleep 30\n");
    assert!(settles(&mut app, false), "the read is over");
    assert_eq!(calls(), vec![true, false, true, false]);
}
