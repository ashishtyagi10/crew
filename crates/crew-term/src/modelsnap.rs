//! A `TermCore` written back out as VT bytes, so a fresh core of the same
//! size fed them holds the same screen, scrollback, cursor and modes: what
//! the pane server (`docs/plan/pane-server.md`) sends a GUI that attaches to
//! a pane it did not watch start. Needs the vendored alacritty's read-only
//! accessors (inactive grid, region, tabs, charset, title and kitty stacks).
use super::*;
use alacritty_terminal::term::cell::{Cell, Flags};
use alacritty_terminal::vte::ansi::Color;

/// The attach snapshot's byte budget. Set by TIME, not size (user,
/// 2026-12-16): a fresh core takes about 30 ms per MB to feed, whatever the
/// content, so this keeps an attach near 150 ms on the worst stream (a colour
/// change on every cell); the release test `snapshot_cap_feed_time` measures it.
pub const SNAPSHOT_CAP: usize = 4 << 20;

/// A snapshot and how many of the oldest scrollback rows the cap left out.
/// The count travels beside the bytes (on the server's frame), never as a
/// line drawn into the grid.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Snapshot {
    pub bytes: Vec<u8>,
    pub trimmed: usize,
}

impl HeadlessTerm {
    /// This terminal as bytes for a fresh core: see [`TermCore::snapshot`].
    pub fn snapshot(&mut self, cap: usize, tail: &[u8]) -> Snapshot {
        self.core.snapshot(cap, tail)
    }
}

impl TermCore {
    /// The one way to take a snapshot, so no caller forgets a step:
    /// 1. a held synchronized update is applied first — its frame is in the
    ///    parser, not the grid, and would be lost;
    /// 2. the state goes out, keeping as much of the newest scrollback as fits
    ///    in `cap` bytes (the screens and modes always go);
    /// 3. `tail`, what [`Tail`] says the parser holds unapplied (a cut
    ///    inside an escape or a UTF-8 character), goes last, so the fresh
    ///    core's parser is left exactly where this one is.
    pub(crate) fn snapshot(&mut self, cap: usize, tail: &[u8]) -> Snapshot {
        self.parser.stop_sync(&mut self.term);
        let fixed = self.write_state(&grid::History::none(self.primary())).len();
        let history = grid::History::newest(self.primary(), cap.saturating_sub(fixed + tail.len()));
        let trimmed = history.trimmed;
        let mut bytes = self.write_state(&history);
        bytes.extend_from_slice(tail);
        Snapshot { bytes, trimmed }
    }

    /// Start over from a snapshot of a terminal of `size`: a fresh core, since
    /// this one may have stopped inside a sequence. The app's scrollback, cell
    /// size, run watch and blink stay; what the program told crew beside the
    /// screen (its folder, status, prompt marks) is not in a snapshot, and goes.
    /// So does the count of lines: the new ones are numbered after all the old
    /// ones, so a number the app still holds names a line that is gone, never
    /// some other line. (The reset a snapshot begins with drops the pictures.)
    pub(crate) fn restart(&mut self, size: GridSize, snapshot: &[u8]) {
        let was = std::mem::replace(self, TermCore::new(size));
        self.evicted = was.shell_lines();
        self.osc7.run = was.osc7.run;
        self.cursor_lit = was.cursor_lit;
        self.set_cell_px(was.cell_px.0, was.cell_px.1);
        self.set_scrollback(was.history_cap);
        self.feed(snapshot);
    }

    /// The primary grid: the one under the alt screen while that is up.
    fn primary(&self) -> &alacritty_terminal::grid::Grid<Cell> {
        match self.term.mode().contains(TermMode::ALT_SCREEN) {
            true => self.term.inactive_grid(),
            false => self.term.grid(),
        }
    }
}

/// The attributes a cell's SGR sets (not its shape: wide, wrap).
const STYLE: Flags = Flags::BOLD
    .union(Flags::DIM)
    .union(Flags::ITALIC)
    .union(Flags::ALL_UNDERLINES)
    .union(Flags::INVERSE)
    .union(Flags::HIDDEN)
    .union(Flags::STRIKEOUT);

type Pen = (Color, Color, Flags, Option<Color>, Option<(String, String)>);

fn pen_of(c: &Cell) -> Pen {
    let link = c
        .hyperlink()
        .map(|h| (h.id().to_string(), h.uri().to_string()));
    (c.fg, c.bg, c.flags & STYLE, c.underline_color(), link)
}

fn plain() -> Pen {
    pen_of(&Cell::default())
}

/// One colour, exactly: a name stays a name and an index an index.
fn color(o: &mut String, c: Color, ext: u8, base: u8) {
    match c {
        Color::Spec(r) => o.push_str(&format!(";{ext}:2::{}:{}:{}", r.r, r.g, r.b)),
        Color::Indexed(i) => o.push_str(&format!(";{ext}:5:{i}")),
        Color::Named(n) if (n as usize) < 8 => {
            o.push_str(&format!(";{}", base as usize + n as usize))
        }
        Color::Named(n) if (n as usize) < 16 => {
            o.push_str(&format!(";{}", base as usize + 60 + n as usize - 8))
        }
        Color::Named(_) => {}
    }
}

/// The SGR (and OSC 8) that takes the pen from `from` to `to`.
fn pen(o: &mut String, from: &Pen, to: &Pen) {
    if (from.0, from.1, from.2, from.3) != (to.0, to.1, to.2, to.3) {
        o.push_str("\x1b[0");
        for (f, code) in [
            (Flags::BOLD, "1"),
            (Flags::DIM, "2"),
            (Flags::ITALIC, "3"),
            (Flags::UNDERLINE, "4"),
            (Flags::DOUBLE_UNDERLINE, "4:2"),
            (Flags::UNDERCURL, "4:3"),
            (Flags::DOTTED_UNDERLINE, "4:4"),
            (Flags::DASHED_UNDERLINE, "4:5"),
            (Flags::INVERSE, "7"),
            (Flags::HIDDEN, "8"),
            (Flags::STRIKEOUT, "9"),
        ] {
            if to.2.contains(f) {
                o.push(';');
                o.push_str(code);
            }
        }
        color(o, to.0, 38, 30);
        color(o, to.1, 48, 40);
        if let Some(u) = to.3 {
            color(o, u, 58, 0);
        }
        o.push('m');
    }
    if from.4 != to.4 {
        match &to.4 {
            Some((id, uri)) => o.push_str(&format!("\x1b]8;id={id};{uri}\x1b\\")),
            None => o.push_str("\x1b]8;;\x1b\\"),
        }
    }
}

#[path = "modelsnapgrid.rs"]
mod grid;
#[path = "modelsnapscan.rs"]
mod scan;
#[path = "modelsnapstate.rs"]
mod state;
pub use scan::Tail;

#[cfg(test)]
#[path = "modelsnapcap_tests.rs"]
mod cap_tests;
#[cfg(test)]
#[path = "modelsnapcut_tests.rs"]
mod cut_tests;
#[cfg(test)]
#[path = "modelsnapdump.rs"]
mod dump;
#[cfg(test)]
#[path = "modelsnap_tests.rs"]
mod tests;
#[cfg(test)]
#[path = "modelsnaptime_tests.rs"]
mod time_tests;
