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
//! (base64, chunked before OR after encoding — the spec says a terminal takes
//! both — padding optional) and the `p=?` query. `p=close` with an id drops
//! that id's unfinished pieces; icons, buttons, `alive` and every other kind
//! or key are ignored and touch nothing. Advertised: `a=focus` only (a click on
//! the toast focuses the pane, but clicks are not routed back to the
//! program, so `report` is NOT claimed) and `o=always,unfocused`; `u` and
//! `o=invisible` are read as nothing (always shown). Like OSC 9/777 it makes a toast, a LOG line, a pane
//! marker and, with the window unfocused, a Dock bounce; it makes NO OS
//! banner (`osnotify` banners only finished commands and agent turns).

use base64::Engine;

/// Notifications that may be half-delivered at once. A program that opens
/// ids and never finishes them must not grow this without bound.
const MAX_PENDING: usize = 8;
/// Most text kept per half of one notification across its chunks.
const MAX_TEXT: usize = 16 * 1024;

/// What `p=?` answers with: only what is implemented.
const CAPS: &str = "a=focus:o=always,unfocused:p=title,body,?";

/// Base64 that takes padding or none: an after-encoding chunk ends anywhere.
const B64: base64::engine::GeneralPurpose = base64::engine::GeneralPurpose::new(
    &base64::alphabet::STANDARD,
    base64::engine::GeneralPurposeConfig::new()
        .with_decode_padding_mode(base64::engine::DecodePaddingMode::Indifferent),
);

#[derive(Default)]
struct Pending {
    id: String,
    /// Raw bytes, decoded to text once at the end: a chunk may split a character.
    title: Vec<u8>,
    body: Vec<u8>,
    /// Base64 characters past the last whole 4-char group, owed to the next chunk.
    carry: [String; 2],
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
                let to = if id.is_empty() {
                    String::new()
                } else {
                    format!("i={id}:")
                };
                self.replies
                    .push_str(&format!("\x1b]99;{to}p=?;{CAPS}\x1b\\"));
                None
            }
            "title" | "body" => self.add(id, kind == "body", payload, b64, done, quiet),
            // A cancel names what it cancels; without an id it would wipe every anonymous one.
            "close" if !id.is_empty() => {
                self.pending.retain(|p| p.id != id);
                None
            }
            _ => None, // icons, buttons, `alive`…: not ours, and they touch nothing
        }
    }

    fn add(
        &mut self,
        id: String,
        body: bool,
        payload: &str,
        b64: bool,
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
        let bytes = if b64 {
            // Whole 4-char groups now; the rest waits for the next chunk (or the end).
            let carry = &mut slot.carry[usize::from(body)];
            carry.push_str(payload.trim());
            let keep = if done {
                carry.len()
            } else {
                carry.len() / 4 * 4
            };
            let now: String = carry.drain(..keep).collect();
            B64.decode(now).unwrap_or_default()
        } else {
            payload.as_bytes().to_vec()
        };
        let half = if body {
            &mut slot.body
        } else {
            &mut slot.title
        };
        let room = MAX_TEXT.saturating_sub(half.len());
        half.extend_from_slice(&bytes[..room.min(bytes.len())]);
        if !done {
            return None;
        }
        let p = self.pending.remove(at);
        let (title, body) = (text(&p.title), text(&p.body));
        (!title.trim().is_empty() || !body.trim().is_empty()).then_some((title, body, p.quiet))
    }
}

/// The bytes as text for a toast: invalid UTF-8 replaced, and no control
/// character but a newline (plain text carries no C0, says the spec; a `\r` or
/// `\x08` would redraw the LOG line it lands in).
fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes)
        .chars()
        .filter(|c| !c.is_control() || *c == '\n')
        .collect()
}

#[cfg(test)]
#[path = "osc99_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "osc99frame_tests.rs"]
mod frame_tests;
