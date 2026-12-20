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

/// How many cards' top borders read `word` in the frame the app builds now.
fn borders_saying(app: &mut crate::app::CrewApp, word: &str) -> usize {
    let frame = app.build_frame();
    frame
        .iter()
        .filter(|s| {
            let mut row: Vec<_> = s.cells.iter().filter(|c| c.row == 0).collect();
            row.sort_by_key(|c| c.col);
            row.iter().map(|c| c.c).collect::<String>().contains(word)
        })
        .count()
}

fn border_says(app: &mut crate::app::CrewApp, word: &str) -> bool {
    borders_saying(app, word) > 0
}

/// The card says `secure` exactly while the hold is on — taken, let go on blur, back on focus,
/// gone once the read ends — through the same frame the window draws.
#[test]
fn the_card_says_secure_while_the_hold_is_on() {
    let _g = crate::app::theme_test_guard();
    let mut app = app_with(vec![term_pane(None)], false, 0);
    app.win_focus = Some(true);
    assert!(
        !border_says(&mut app, "secure"),
        "a shell prompt is not a password"
    );
    type_in(&mut app, b"stty -echo; sleep 30\n");
    assert!(settles(&mut app, true));
    assert!(border_says(&mut app, "secure"), "the held pane says so");
    // The input bar taking the keys does not let go of the hold, so the card keeps saying it.
    app.input.focused = true;
    assert!(
        border_says(&mut app, "secure"),
        "the hold, not the key focus, decides"
    );
    app.input.focused = false;
    app.win_focus = Some(false);
    app.secure_input_check();
    assert!(
        !border_says(&mut app, "secure"),
        "blur lets go, and the badge with it"
    );
    app.win_focus = Some(true);
    type_in(&mut app, b"\x03stty echo; sleep 30\n");
    assert!(settles(&mut app, false));
    assert!(!border_says(&mut app, "secure"), "the read is over");
}

/// Two panes: only the focused, holding one says it, and a zoomed card (an index-rebased
/// slice) says it too.
#[test]
fn only_the_holding_pane_says_secure_in_the_grid_and_zoomed() {
    let _g = crate::app::theme_test_guard();
    let mut app = app_with(vec![term_pane(None), term_pane(None)], false, 0);
    app.win_focus = Some(true);
    app.secure_input = true; // the hold `secure_input_check` decides, read by the draw
    let says = |app: &mut crate::app::CrewApp| borders_saying(app, "secure");
    assert_eq!(says(&mut app), 1, "one card, the focused one");
    app.focused = 1;
    assert_eq!(says(&mut app), 1);
    app.panes[1].zoom = Some(true);
    assert!(
        app.zoomed_pane() == Some(1),
        "fixture: pane 1 has the screen"
    );
    assert_eq!(says(&mut app), 1, "the zoomed card says it");
    app.secure_input = false;
    assert_eq!(says(&mut app), 0);
}

/// The badge as the window draws it, opaque and on glass; the glass one also composited over
/// a lavender desktop, where bright words on sheer glass are the hard case.
/// `CREW_SHOT_DIR=<dir> cargo test -p crew-app --bin crew secure_badge_shot -- --ignored`
#[test]
#[ignore = "needs a GPU adapter; writes PNGs"]
fn secure_badge_shot() {
    use crew_theme::ThemeId;
    let _g = crate::app::theme_test_guard();
    let hold = |app: &mut crate::app::CrewApp| app.secure_input = true;
    for (id, opacity) in [(ThemeId::GlassNight, 0.6), (ThemeId::NeonDark, 1.0)] {
        let name = format!("secure-{}", id.as_str());
        let cmds = ["/far", "/far"];
        let Some(px) = crate::crtglassshot_tests::window_with(&name, id, opacity, &cmds, &hold)
        else {
            eprintln!("no GPU adapter — skipping (this is a skip, not a pass)");
            return;
        };
        let (w, h) = (1280, 720);
        let lav = px
            .chunks(4)
            .flat_map(|p| {
                let a = f32::from(p[3]) / 255.0;
                let mix = |c: u8, d: f32| (f32::from(c) * a + d * (1.0 - a)) as u8;
                [mix(p[0], 200.0), mix(p[1], 180.0), mix(p[2], 230.0), 255]
            })
            .collect::<Vec<u8>>();
        crate::shotdraw_tests::write_png(&format!("{name}-lavender"), &lav, w, h);
    }
}
