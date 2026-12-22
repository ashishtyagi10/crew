//! Carrying out one `crew pane` act on a pane of this window (step 4 of
//! docs/plan/pane-control.md). [`crate::canvas`] finds the pane; this acts.
use std::io::Write;

use crew_term::OutputErr;

use crate::app::CrewApp;
use crate::ipc_types::Reply;
use crate::pane::{PaneContent, TermPane};
use crate::paneops::{CaptureWhat, PaneAct};

impl CrewApp {
    /// Do `act` on pane `i`, which the caller found.
    pub(crate) fn pane_act(&mut self, i: usize, act: PaneAct) -> Reply {
        match act {
            PaneAct::Run(spec) => return self.pane_run(Some(i), spec),
            PaneAct::Wait => return self.pane_wait(i),
            PaneAct::Label { text } => return self.pane_label(i, text),
            PaneAct::Autopilot(act) => return self.pane_autopilot(i, act),
            PaneAct::Status => {
                return match self.panes.get(i) {
                    Some(p) => crate::panestatuscards::reply(p),
                    None => failed("the pane closed".into()),
                }
            }
            PaneAct::Resume => {
                return match self.panes.get_mut(i) {
                    Some(p) => crate::paneresumecards::reply(p, &self.config.resume),
                    None => failed("the pane closed".into()),
                }
            }
            // The crew acts on these, across its windows (`canvas::paneclose`).
            PaneAct::Close { .. } | PaneAct::Focus => {
                return failed("close and focus are the crew's to do".into())
            }
            _ => {}
        }
        let Some(pane) = self.panes.get_mut(i) else {
            return failed("the pane closed".into());
        };
        let id = crate::paneaddr::format(pane.uid);
        let PaneContent::Terminal(t) = &mut pane.content else {
            return failed(format!("{id} is not a terminal pane"));
        };
        match act {
            PaneAct::Send { text, submit } => {
                let bytes = match submit {
                    // One paste, then Enter: a multi-line prompt is not
                    // submitted line by line.
                    true => {
                        let mut b = crate::session::wrap_paste(&text, t.pty.bracketed_paste());
                        b.push(b'\r');
                        b
                    }
                    false => text.into_bytes(),
                };
                write(t, &bytes, id)
            }
            PaneAct::Keys { keys } => {
                // Every name first: a bad one types nothing at all.
                let chords: Result<Vec<_>, String> =
                    keys.iter().map(|k| crate::panekeys::parse(k)).collect();
                let chords = match chords {
                    Ok(c) => c,
                    Err(why) => return failed(why),
                };
                let modes = t.pty.input_modes();
                let bytes: Vec<u8> = chords
                    .iter()
                    .flat_map(|c| crate::panekeys::bytes(c, modes))
                    .collect();
                write(t, &bytes, id)
            }
            PaneAct::Capture { what, unwrap } => capture(t, what, unwrap, id),
            // Not someone coming back to the pane: no acknowledge.
            PaneAct::Report { seq } => match t.pty.accept_report(&seq) {
                Ok(()) => Reply::Done { pane: id },
                Err(why) => failed(format!("{id}: {why}")),
            },
            PaneAct::Run(_)
            | PaneAct::Wait
            | PaneAct::Label { .. }
            | PaneAct::Autopilot(_)
            | PaneAct::Status
            | PaneAct::Resume
            | PaneAct::Close { .. }
            | PaneAct::Focus => unreachable!("answered above"),
        }
    }
}

fn failed(message: String) -> Reply {
    Reply::Failed { message }
}

/// Write `bytes` to the pane's program. Typing into a pane is someone
/// coming back to it, as a key in the focused pane is: its `done`/`error`
/// are seen. Otherwise a script that starts an agent in a finished run pane
/// would leave it reading "done" while the agent sat on a prompt.
fn write(t: &mut TermPane, bytes: &[u8], pane: String) -> Reply {
    match t.input.write_all(bytes).and_then(|_| t.input.flush()) {
        Ok(()) => {
            t.pty.status_acknowledge();
            Reply::Done { pane }
        }
        Err(e) => failed(format!("could not write to {pane}: {e}")),
    }
}

/// Read the pane's text, in place: the screen is the live one even when
/// the user has scrolled up, and nothing scrolls under them.
fn capture(t: &mut TermPane, what: CaptureWhat, unwrap: bool, pane: String) -> Reply {
    let history = match what {
        CaptureWhat::Screen => false,
        CaptureWhat::Scrollback => true,
        CaptureWhat::LastCommand => return last_command(t, pane),
    };
    let cap = crate::dump::MAX_LINES;
    let (text, dropped) = t.pty.buffer_text(crew_term::TextRead {
        history,
        unwrap,
        cap,
    });
    Reply::Text {
        pane,
        text,
        dropped,
    }
}

/// The last command's output, as the shell's marks cut it.
fn last_command(t: &TermPane, pane: String) -> Reply {
    match t.pty.command_output() {
        Ok(o) => Reply::Text {
            pane,
            text: o.text,
            dropped: o.dropped as usize,
        },
        Err(OutputErr::Nothing(_)) => Reply::Text {
            pane,
            text: String::new(),
            dropped: 0,
        },
        Err(e) => failed(no_output(&e)),
    }
}

/// Why the last command's output cannot be read, in a CLI's words.
fn no_output(e: &OutputErr) -> String {
    match e {
        OutputErr::NoMarks => "no finished command: the shell has no crew integration".into(),
        OutputErr::AltScreen => "a full-screen program is up, so the buffer is not a log".into(),
        OutputErr::Resized => "the pane was resized since, and its lines were rewrapped".into(),
        OutputErr::Unsure => "a screen update hid where the output ended".into(),
        OutputErr::Gone(c) => format!("`{c}`'s output is gone from the scrollback"),
        OutputErr::Nothing(c) => format!("`{c}` printed nothing"),
    }
}
