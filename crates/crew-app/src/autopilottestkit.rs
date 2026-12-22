//! What the autopilot tests share: an agent pane on a real pty whose input
//! is captured, an app around it with autopilot on, and a clock to tick it.
#![cfg_attr(not(unix), allow(dead_code, unused_imports))]
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::app::CrewApp;
use crate::autopilot::{Autopilot, Decider, AWAY_AFTER_MS};
use crate::pane::{Pane, PaneContent, TermPane};
use crew_term::{GridSize, PtyTerm};

/// What a pane's program is sent, captured instead of written to its pty.
#[derive(Clone, Default)]
pub(crate) struct Sink(pub(crate) Arc<Mutex<Vec<u8>>>);

impl std::io::Write for Sink {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(b);
        Ok(b.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// An agent pane showing `script`'s screen, its input captured by `sink`.
pub(crate) fn agent_pane(script: &str, sink: &Sink) -> Pane {
    let grid = GridSize { cols: 80, rows: 24 };
    let pty = PtyTerm::spawn_in(grid, "/bin/sh", &["-c".into(), script.into()], None).unwrap();
    let t = TermPane {
        pty,
        input: Box::new(sink.clone()),
        cmd: Some("claude".into()),
        cmd_since: None,
        tail: Default::default(),
        read_at: 0,
        spans: Default::default(),
        trail: Default::default(),
        find: None,
        copy: None,
        claude_file: None,
        images: Default::default(),
    };
    crate::testpane::blank(PaneContent::Terminal(Box::new(t)), grid)
}

/// An app whose one agent pane runs `script` (which titles itself `asked`
/// once drawn), with autopilot on and `decider` deciding.
pub(crate) fn app_showing(script: &str, sink: &Sink, decider: Decider) -> CrewApp {
    let mut app = CrewApp::default();
    app.config.notify = false;
    app.panes.push(agent_pane(script, sink));
    let uid = app.panes[0].uid;
    app.autopilot
        .panes
        .insert(uid, Autopilot::new("make the tests pass"));
    app.autopilot.decider = Some(decider);
    let deadline = Instant::now() + Duration::from_secs(8);
    let PaneContent::Terminal(t) = &mut app.panes[0].content else {
        unreachable!()
    };
    while t.pty.title() != "asked" {
        assert!(Instant::now() < deadline, "the dialog never drew");
        t.pty.try_read();
        std::thread::sleep(Duration::from_millis(10));
    }
    app
}

/// Tick once a second (on the app's clock) from well after the last input,
/// letting the decider's thread land between ticks.
pub(crate) fn run(app: &mut CrewApp, ticks: u64) {
    let start = AWAY_AFTER_MS * 10;
    for s in 0..ticks {
        app.tick_blocked(start + s * 1_000);
        std::thread::sleep(Duration::from_millis(30));
    }
}

pub(crate) fn says(reply: &'static str) -> Decider {
    Arc::new(move |_| reply.to_string())
}

pub(crate) fn typed(sink: &Sink) -> Vec<u8> {
    sink.0.lock().unwrap().clone()
}

/// Claude Code asking to run `cmd`, drawn as 2.1.354 draws it.
pub(crate) fn dialog(cmd: &str) -> String {
    let (top, rule) = ("\u{2500}".repeat(78), "\u{254c}".repeat(78));
    let lines = [
        top,
        " Bash command".to_string(),
        " Run it".into(),
        String::new(),
        rule.clone(),
        format!(" {cmd}"),
        rule,
        String::new(),
        " Do you want to proceed?".into(),
        " \u{276f} 1. Yes".into(),
        "   2. Yes, and always allow access to tmp/".into(),
        "   3. No".into(),
    ];
    let body: String = lines.iter().map(|l| format!("{l}\\r\\n")).collect();
    format!("printf '{body}\\033]2;asked\\007'; sleep 30")
}

/// A screen captured from a real agent (`testdata/autopilot/<name>.txt`).
pub(crate) fn captured(name: &str) -> Vec<String> {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/src/testdata/autopilot");
    let text = std::fs::read_to_string(format!("{dir}/{name}.txt")).expect(name);
    text.lines().map(str::to_string).collect()
}
