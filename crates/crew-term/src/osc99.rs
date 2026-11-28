//! OSC 99, kitty's desktop-notification protocol, as a pure parser.
//!
//! `ESC ] 99 ; <metadata> ; <payload> ST`, metadata being `:`-joined `key=value`
//! pairs. It is a new SOURCE for the notification crew already raises for
//! OSC 9 / 777, not a new notifier: a finished one comes out as the same
//! `(title, body)` pair, so toast, LOG, OS banner and click-to-focus are
//! shared. The framing (terminators, split chunks, the payload cap) is the
//! sniffer's; this module only reads one complete sequence's body.
//!
//! `o=unfocused` is honoured by the app (the third element of the pair-plus-flag
//! this returns): shown only when the pane is not the focused one in a
//! focused window.
//!
//! Supported: `i` (id), `d` (chunking: `d=0` holds the pieces, the next
//! `d=1` with that id ends it), `p=title|body` (default title), `e=1`
//! (base64 payload) and the `p=?` query. `p=close`, `alive`, icons, buttons
//! and every other key are ignored. Advertised: `a=focus` only (a click on
//! the toast's click focuses the pane, but clicks are not routed back to the
//! program, so `report` is NOT claimed), `o=always,unfocused` and `u=0,1,2`
//! (accepted, ignored). Like OSC 9/777 it makes a toast, a LOG line, a pane
//! marker and, with the window unfocused, a Dock bounce; it makes NO OS
//! banner (`osnotify` banners only finished commands and agent turns).

use base64::Engine;

/// Notifications that may be half-delivered at once. A program that opens
/// ids and never finishes them must not grow this without bound.
const MAX_PENDING: usize = 8;
/// Most text kept per half of one notification across its chunks.
const MAX_TEXT: usize = 16 * 1024;

/// What `p=?` answers with: only what is implemented.
const CAPS: &str = "a=focus:o=always,unfocused:p=title,body,?:u=0,1,2";

#[derive(Default)]
struct Pending {
    id: String,
    title: String,
    body: String,
    /// `o=unfocused` seen on any chunk.
    quiet: bool,
}

#[derive(Default)]
pub(crate) struct Osc99 {
    /// Unfinished notifications, oldest first.
    pending: Vec<Pending>,
    /// Query replies owed to the program.
    replies: String,
}

impl Osc99 {
    /// Bytes owed to the program (answers to `p=?`), drained.
    pub(crate) fn take_replies(&mut self) -> String {
        std::mem::take(&mut self.replies)
    }

    /// One complete sequence body (`metadata;payload`). `Some((title, body))`
    /// when it finished a notification.
    pub(crate) fn accept(&mut self, raw: &[u8]) -> Option<(String, String, bool)> {
        let raw = std::str::from_utf8(raw).ok()?;
        let (meta, payload) = raw.split_once(';').unwrap_or((raw, ""));
        let (mut id, mut kind, mut done, mut b64, mut quiet) = ("", "title", true, false, false);
        for (k, v) in meta.split(':').filter_map(|kv| kv.split_once('=')) {
            match k {
                "i" => id = v,
                "p" => kind = v,
                "d" => done = v != "0",
                "e" => b64 = v == "1",
                "o" => quiet = v == "unfocused",
                _ => {} // a, o, u, n, f, t, w…: not ours, never an error
            }
        }
        // The id is echoed into a reply, so only the spec's alphabet goes out.
        let id: String = id
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || "_-+.".contains(*c))
            .take(64)
            .collect();
        match kind {
            "?" => {
                self.replies
                    .push_str(&format!("\x1b]99;i={id}:p=?;{CAPS}\x1b\\"));
                None
            }
            "title" | "body" => {
                let text = if b64 {
                    let bytes = base64::engine::general_purpose::STANDARD
                        .decode(payload.trim())
                        .ok()?;
                    String::from_utf8(bytes).ok()?
                } else {
                    payload.to_string()
                };
                self.add(id, kind == "body", &text, done, quiet)
            }
            // `close` and the rest: nothing to dismiss, and nothing pending
            // may be left to leak into the next notification.
            _ => {
                self.pending.retain(|p| p.id != id);
                None
            }
        }
    }

    fn add(
        &mut self,
        id: String,
        body: bool,
        text: &str,
        done: bool,
        quiet: bool,
    ) -> Option<(String, String, bool)> {
        let at = match self.pending.iter().position(|p| p.id == id) {
            Some(at) => at,
            None => {
                if self.pending.len() >= MAX_PENDING {
                    self.pending.remove(0);
                }
                self.pending.push(Pending {
                    id,
                    ..Pending::default()
                });
                self.pending.len() - 1
            }
        };
        let slot = &mut self.pending[at];
        slot.quiet |= quiet;
        let half = if body {
            &mut slot.body
        } else {
            &mut slot.title
        };
        let room = MAX_TEXT.saturating_sub(half.len());
        let cut = (0..=room.min(text.len()))
            .rev()
            .find(|&n| text.is_char_boundary(n));
        half.push_str(&text[..cut.unwrap_or(0)]);
        if !done {
            return None;
        }
        let p = self.pending.remove(at);
        (!p.title.trim().is_empty() || !p.body.trim().is_empty())
            .then_some((p.title, p.body, p.quiet))
    }
}

#[cfg(test)]
#[path = "osc99_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "osc99frame_tests.rs"]
mod frame_tests;
