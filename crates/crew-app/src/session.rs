use crew_term::{GridSize, RenderCell};
use winit::event::KeyEvent;
use winit::keyboard::{Key, NamedKey};

#[cfg(test)]
use crate::layout::Rect;

/// Return the index of the first rect that contains physical pixel `(x, y)`.
#[cfg(test)]
pub fn pane_at(rects: &[Rect], x: f32, y: f32) -> Option<usize> {
    rects
        .iter()
        .position(|r| x >= r.x && x < r.x + r.w && y >= r.y && y < r.y + r.h)
}

/// Compute the terminal grid size that fits in `width x height` pixels given
/// the font cell dimensions.  Each dimension is clamped to a minimum of 1.
pub fn grid_for(width: u32, height: u32, cell_w: f32, cell_h: f32) -> GridSize {
    let cols = ((width as f32 / cell_w).floor() as u16).max(1);
    let rows = ((height as f32 / cell_h).floor() as u16).max(1);
    GridSize { cols, rows }
}

/// Map a winit key press event to the bytes that should be sent to the PTY.
/// `m` is the live modifier state (Ctrl+letter control codes, Shift+Tab
/// "backtab", Option-word motion); `modes`, the program's DECCKM and whether
/// it holds the alternate screen (`keyenc`).
pub fn key_to_bytes(
    event: &KeyEvent,
    m: crate::keyenc::Mods,
    modes: crew_term::InputModes,
) -> Option<Vec<u8>> {
    if !event.state.is_pressed() {
        return None;
    }
    let (ctrl, shift) = (m.ctrl, m.shift);
    if let Key::Named(n) = &event.logical_key {
        return crate::keyenc::named(*n, m, modes.app_cursor, modes.alt_screen)
            .or_else(|| named_bytes_shift(*n, shift));
    }
    typed_bytes(&event.logical_key, event.text.as_deref(), ctrl)
}

/// The bytes a printable key types. `text` is what winit says the press
/// produced, a dead key's accent folded in; `logical` need not carry it. On
/// X11 and Wayland the logical key is the keysym (`e`) and only `text` holds
/// xkb's composed `é`, so ´ then e sent `e`; on Windows the two differ when
/// the accent cannot combine (`´x`). A lone dead key (`Key::Dead`) has
/// nothing to type yet. On a Mac `text` is the logical key itself and the
/// composed letter arrives as an IME commit (`composeinput`). Ctrl keeps the
/// keycap: its control code is the letter's, not the text's.
pub(crate) fn typed_bytes(logical: &Key, text: Option<&str>, ctrl: bool) -> Option<Vec<u8>> {
    let Key::Character(s) = logical else {
        return None;
    };
    // Ctrl+<letter/@-_> → the ASCII control code (Ctrl+C = 0x03, etc.).
    if ctrl {
        let code = s.chars().next().and_then(ctrl_byte);
        return Some(code.map_or_else(|| s.as_bytes().to_vec(), |b| vec![b]));
    }
    let printable = |t: &&str| !t.is_empty() && !t.chars().any(char::is_control);
    Some(text.filter(printable).unwrap_or(s).as_bytes().to_vec())
}

/// Named-key bytes honouring Shift: Shift+Tab is backtab (CSI Z), and Shift+Enter
/// is a line feed (0x0a) rather than carriage-return (0x0d) — the de-facto
/// terminal convention for a soft return, so agent CLIs (Claude/codex) and
/// editors insert a newline instead of submitting. Otherwise the plain mapping.
pub(crate) fn named_bytes_shift(n: NamedKey, shift: bool) -> Option<Vec<u8>> {
    if shift {
        match n {
            NamedKey::Tab => return Some(b"\x1b[Z".to_vec()),
            NamedKey::Enter => return Some(b"\n".to_vec()),
            _ => {}
        }
    }
    named_bytes(n)
}

/// Bytes for a named key: control chars and xterm escape sequences for the
/// navigation/editing keys so TUI programs (editors, the Claude CLI, …) work.
fn named_bytes(n: NamedKey) -> Option<Vec<u8>> {
    let bytes: &[u8] = match n {
        NamedKey::Enter => b"\r",
        NamedKey::Backspace => &[0x7f],
        NamedKey::Tab => b"\t",
        NamedKey::Escape => &[0x1b],
        NamedKey::Space => b" ",
        NamedKey::ArrowUp => b"\x1b[A",
        NamedKey::ArrowDown => b"\x1b[B",
        NamedKey::ArrowRight => b"\x1b[C",
        NamedKey::ArrowLeft => b"\x1b[D",
        NamedKey::Home => b"\x1b[H",
        NamedKey::End => b"\x1b[F",
        NamedKey::PageUp => b"\x1b[5~",
        NamedKey::PageDown => b"\x1b[6~",
        NamedKey::Delete => b"\x1b[3~",
        NamedKey::Insert => b"\x1b[2~",
        _ => return None,
    };
    Some(bytes.to_vec())
}

/// The ASCII control byte for a Ctrl+`c` chord (`Ctrl+C` → 0x03), or `None` if
/// `c` has no control mapping. The digits and `/` follow xterm's table, since
/// the keys that type NUL, ESC and FS…US need Shift on most layouts: Ctrl+2 is
/// NUL (tmux/emacs set-mark), Ctrl+3…7 are ESC, FS, GS, RS, US, Ctrl+8 is DEL,
/// and Ctrl+/ is US (emacs/nano undo). They sent the bare digit or slash.
pub(crate) fn ctrl_byte(c: char) -> Option<u8> {
    match c {
        '2' => return Some(0),
        '3'..='7' => return Some(c as u8 - b'3' + 0x1b),
        '8' => return Some(0x7f),
        '/' => return Some(0x1f),
        _ => {}
    }
    let up = c.to_ascii_uppercase();
    (up.is_ascii() && ('@'..='_').contains(&up)).then_some((up as u8) & 0x1f)
}

/// Prepare clipboard `text` for writing to a PTY: control characters out,
/// newlines normalized to `\r`, and wrapped in bracketed-paste markers when
/// the program enabled that mode (so a multi-line paste isn't executed
/// line-by-line).
///
/// A paste is words, never keys: an `ESC [201~` inside it closed the bracket
/// early and everything after it ran as typed — the one paste crew does not
/// hold for a second look (`pastesafe`), since bracketed paste is on. Only
/// tab and the line breaks survive, as xterm and kitty strip the rest.
pub fn wrap_paste(text: &str, bracketed: bool) -> Vec<u8> {
    let words: String = text
        .chars()
        .filter(|&c| matches!(c, '\t' | '\n' | '\r') || !c.is_control())
        .collect();
    let body = words.replace("\r\n", "\r").replace('\n', "\r");
    if bracketed {
        let mut out = b"\x1b[200~".to_vec();
        out.extend_from_slice(body.as_bytes());
        out.extend_from_slice(b"\x1b[201~");
        out
    } else {
        body.into_bytes()
    }
}

/// Map `crew_term::RenderCell` slices to `crew_render::CellView` — field-for-field.
pub fn to_cellviews(cells: &[RenderCell]) -> Vec<crew_render::CellView> {
    cells
        .iter()
        .map(|c| crew_render::CellView {
            col: c.col,
            row: c.row,
            c: c.c,
            fg: c.fg,
            bg: c.bg,
            bold: c.bold,
            italic: c.italic,
            deco: c.deco,
            cursor: c.cursor,
            // A terminal's own highlights are bands: SGR has no "mark".
            mark: false,
            marks: c.marks,
        })
        .collect()
}

#[cfg(test)]
#[path = "session_tests.rs"]
mod tests;
