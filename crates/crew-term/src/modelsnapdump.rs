//! Tests only: everything a snapshot must carry, dumped as text so two
//! cores can be compared: every cell (glyph, colours, flags, zero-width marks,
//! underline colour, link) of the primary screen with its scrollback and of
//! the alt screen when it is up, both cursors, modes, region, tabs,
//! charsets, kitty stacks, palette, titles, and crew's own sniffer state.
use std::fmt::Write;

use super::*;
use alacritty_terminal::grid::{Dimensions, Grid};
use alacritty_terminal::index::{Column, Line};
use alacritty_terminal::term::cell::Cell;

fn grid_dump(s: &mut String, name: &str, g: &Grid<Cell>) {
    let _ = writeln!(
        s,
        "{name}: history {} cursor {:?}",
        g.history_size(),
        g.cursor
    );
    let _ = writeln!(s, "{name}: saved {:?}", g.saved_cursor);
    for l in -(g.history_size() as i32)..g.screen_lines() as i32 {
        let row = &g[Line(l)];
        for j in 0..g.columns() {
            let c = &row[Column(j)];
            if *c != Cell::default() {
                let _ = writeln!(s, "{name} {l},{j}: {c:?}");
            }
        }
    }
}

impl TermCore {
    pub(crate) fn snap_state(&self) -> String {
        let t = &self.term;
        let mode = *t.mode() & !TermMode::VI;
        let alt = mode.contains(TermMode::ALT_SCREEN);
        let mut s = String::new();
        let _ = writeln!(s, "mode {mode:?}");
        if alt {
            grid_dump(&mut s, "primary", t.inactive_grid());
            grid_dump(&mut s, "alt", t.grid());
        } else {
            grid_dump(&mut s, "primary", t.grid());
        }
        let (here, there) = t.keyboard_mode_stacks();
        let _ = writeln!(s, "kitty {here:?} other {there:?}");
        let _ = writeln!(s, "other keys {}", t.modify_other_keys());
        let _ = writeln!(s, "region {:?}", t.scroll_region());
        let _ = writeln!(s, "tabs {:?}", t.tab_stops());
        let _ = writeln!(s, "charset {:?}", t.active_charset());
        let _ = writeln!(s, "titles {:?} {:?}", t.title_stack(), self.title());
        let colors: Vec<_> = (0..259).map(|i| t.colors()[i]).collect();
        let _ = writeln!(s, "colors {colors:?}");
        let _ = writeln!(s, "style {:?}", t.cursor_style());
        let _ = writeln!(
            s,
            "crew 2031 {} 2048 {} 1016 {} pointer {:?}",
            self.scheme.enabled(),
            self.scheme.inband(),
            self.pixel.on(),
            self.pointer.name()
        );
        // Anonymous links get ids from a process-wide counter: only the
        // grouping matters, and two cores in one process never agree.
        let mut out = String::with_capacity(s.len());
        for (i, part) in s.split("_alacritty").enumerate() {
            if i > 0 {
                out.push_str("N_alacritty");
            }
            let keep = part.trim_end_matches(|c: char| c.is_ascii_digit());
            out.push_str(if i + 1 < s.split("_alacritty").count() {
                keep
            } else {
                part
            });
        }
        out
    }
}

impl crate::HeadlessTerm {
    /// [`TermCore::snap_state`].
    pub(crate) fn snap_state(&self) -> String {
        self.core.snap_state()
    }
}
