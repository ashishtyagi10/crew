//! The two redraw registries a crew pane can land in: busy (`pane_animating`,
//! 15 fps) and ambient (`pane_breathing` → `CrewApp::ambient_breath`, 6 fps).
//! An idle connected pane's breathing dot must be the second, never the first.
use super::*;
use crate::app::CrewApp;
use crate::chat::ChatPane;
use crate::motion::{set_level, MotionLevel};
use crew_plugin::Plugin;

fn chat_pane(connected: bool) -> Pane {
    // An idle child stands in for the broker; only pane state is under test.
    let plugin = Plugin::spawn("sh", &["-c".to_string(), "cat >/dev/null".to_string()]).unwrap();
    let mut chat = ChatPane::new(plugin, "crew".into());
    chat.connected = connected;
    Pane {
        glide: crate::glide::Glide::default(),
        content: PaneContent::Chat(chat),
        grid: crew_term::GridSize { cols: 80, rows: 24 },
        rect: crate::layout::Rect {
            x: 0.0,
            y: 0.0,
            w: 0.0,
            h: 0.0,
        },
        label: Some("crew".into()),
        name: None,
        dir: None,
        activity: false,
        bell: false,
        hidden: false,
        attention: None,
        born_ms: 0,
        uid: crate::paneaddr::next_uid(),
        zoom: None,
        tab: 0,
    }
}

#[test]
fn an_idle_connected_crew_pane_breathes_ambiently_not_busily() {
    let _g = crate::app::motion_test_guard();
    set_level(MotionLevel::Full);
    let mut app = CrewApp {
        win_focus: None,
        ..Default::default()
    };
    app.panes.push(chat_pane(true));
    assert!(
        !pane_animating(&app.panes[0]),
        "idle must NOT sit in the busy branch (15 fps)"
    );
    assert!(pane_breathing(&app.panes[0]));
    assert!(app.ambient_breath(), "…but does register ambiently (6 fps)");

    app.win_focus = Some(false);
    assert!(!app.ambient_breath(), "no repaint for a window nobody sees");
    app.win_focus = Some(true);
    assert!(app.ambient_breath());

    set_level(MotionLevel::Off);
    assert!(!app.ambient_breath(), "Off is static: no ambient frames");
    set_level(MotionLevel::Full);
}

#[test]
fn only_a_connected_visible_idle_pane_breathes() {
    let _g = crate::app::motion_test_guard();
    set_level(MotionLevel::Full);
    assert!(
        !pane_breathing(&chat_pane(false)),
        "connecting: the hollow dot is still"
    );
    let mut hidden = chat_pane(true);
    hidden.hidden = true;
    assert!(
        !pane_breathing(&hidden),
        "minimised to the nav: nothing to draw"
    );
    let mut busy = chat_pane(true);
    if let PaneContent::Chat(c) = &mut busy.content {
        c.awaiting = true;
    }
    assert!(pane_animating(&busy), "busy IS the busy branch");
    assert!(
        !pane_breathing(&busy),
        "and never the ambient one at the same time"
    );
}

/// On main the busy branch knew nothing of the chrome: a queued hourglass
/// or a popped pill drew one frame and froze. Each registers now — and only
/// while it moves: an idle pane with no queue, no run and no pulse is quiet.
#[test]
fn chrome_motion_registers_with_the_busy_branch_only_while_it_moves() {
    let _g = crate::app::motion_test_guard();
    set_level(MotionLevel::Full);
    let mut p = chat_pane(true);
    assert!(!pane_animating(&p), "idle: no queue, no motion, no pulse");
    let PaneContent::Chat(c) = &mut p.content else {
        unreachable!()
    };
    c.queued.push_back("later".into());
    assert!(pane_animating(&p), "a queued hourglass turns");
    let PaneContent::Chat(c) = &mut p.content else {
        unreachable!()
    };
    c.queued.clear();
    assert!(!pane_animating(&p), "drained: quiet again");

    let now = crate::anim::now_ms();
    let PaneContent::Chat(c) = &p.content else {
        unreachable!()
    };
    c.pill_pop.observe(1, now);
    assert!(c.chrome_animating(now), "a popped pill asks for frames");
    assert!(
        !c.chrome_animating(now + crate::chatpop::POP_MS),
        "and stops asking once the pop has landed"
    );
    set_level(MotionLevel::Off);
    let PaneContent::Chat(c) = &mut p.content else {
        unreachable!()
    };
    c.queued.push_back("later".into());
    assert!(!c.chrome_animating(now), "Off: the glass stands, no frames");
    set_level(MotionLevel::Full);
}

/// The busy sheen crosses once, upper left to lower right, then rests: it
/// never runs backwards (a bounce read as a scanner, not as light).
#[test]
fn the_sheen_crosses_once_then_rests() {
    let pass: Vec<f32> = (0..SCAN_MS).step_by(50).map(sheen).collect();
    let moving: Vec<f32> = pass.iter().copied().filter(|p| *p >= 0.0).collect();
    assert!(moving.windows(2).all(|w| w[1] > w[0]), "one way only");
    assert!(moving[0] == 0.0 && *moving.last().unwrap() > 0.9);
    let resting = pass.len() - moving.len();
    assert!(
        resting * 3 > pass.len(),
        "a real rest between passes: {resting} of {}",
        pass.len()
    );
    assert_eq!(sheen(SCAN_MS), 0.0, "and the next pass starts over");
}

/// Motion Off costs no frames: a working pane's sweep, sheen and spinner all
/// hold still there, so the 15 fps it asked for drew the same frame over and
/// over. Off asks for one frame a second instead — its clocks — and Full
/// still animates the work.
#[test]
fn at_off_a_working_pane_asks_only_for_its_clock_once_a_second() {
    let _g = crate::app::motion_test_guard();
    let mut app = CrewApp::default();
    app.panes.push(chat_pane(true));
    if let PaneContent::Chat(c) = &mut app.panes[0].content {
        c.awaiting = true;
    }
    let now = 50_000;
    set_level(MotionLevel::Full);
    assert!(app.wants_animation_frame(now), "Full: the work animates");
    assert!(!app.clock_tick(now), "…and those frames carry the clock");

    set_level(MotionLevel::Off);
    assert!(
        !app.wants_animation_frame(now),
        "Off: nothing on a busy pane moves, so no animation frame"
    );
    assert!(app.clock_tick(now), "but its clock is owed this second");
    assert!(!app.clock_tick(now + 400), "once, not every tick");
    assert!(app.clock_tick(now + 1_000), "and again the next second");

    if let PaneContent::Chat(c) = &mut app.panes[0].content {
        c.awaiting = false;
    }
    assert!(
        !app.clock_tick(now + 5_000),
        "idle at Off: no clock, no frame"
    );
    set_level(MotionLevel::Full);
}
