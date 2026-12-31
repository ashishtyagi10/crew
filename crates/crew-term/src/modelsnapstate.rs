//! The order a snapshot is written in, and the term-wide state (modes,
//! region, tabs, stacks, palette, titles).
use super::grid::{cursor_out, grid_out, History};
use super::*;
use alacritty_terminal::vte::ansi::{CursorShape, KeyboardModes};

/// `CSI > flags u` for each entry, oldest first.
fn push_kitty(o: &mut String, stack: &[KeyboardModes]) {
    for m in stack {
        o.push_str(&format!("\x1b[>{}u", m.bits()));
    }
}

/// DECSET/DECRST pairs crew reproduces (mouse modes are exclusive in
/// alacritty, so every reset goes out before any set).
const PRIVATE: [(TermMode, u16); 12] = [
    (TermMode::SHOW_CURSOR, 25),
    (TermMode::APP_CURSOR, 1),
    (TermMode::LINE_WRAP, 7),
    (TermMode::FOCUS_IN_OUT, 1004),
    (TermMode::ALTERNATE_SCROLL, 1007),
    (TermMode::URGENCY_HINTS, 1042),
    (TermMode::BRACKETED_PASTE, 2004),
    (TermMode::MOUSE_REPORT_CLICK, 1000),
    (TermMode::MOUSE_DRAG, 1002),
    (TermMode::MOUSE_MOTION, 1003),
    (TermMode::UTF8_MOUSE, 1005),
    (TermMode::SGR_MOUSE, 1006),
];

impl TermCore {
    /// This terminal as VT bytes a fresh core of the same size can be fed,
    /// with `history` standing for the primary scrollback.
    pub(super) fn write_state(&self, history: &History) -> Vec<u8> {
        let t = &self.term;
        let mode = *t.mode();
        let alt = mode.contains(TermMode::ALT_SCREEN);
        let (here, there) = t.keyboard_mode_stacks();
        let (prim_kitty, alt_kitty) = if alt { (there, here) } else { (here, there) };
        let mut o = String::from("\x1bc");
        // The alt screen's kitty stack, while the primary is up: a visit
        // before anything is drawn (alacritty knows only 1049; the saved
        // cursor it clobbers is set later).
        if !alt && !alt_kitty.is_empty() {
            o.push_str("\x1b[?1049h");
            push_kitty(&mut o, alt_kitty);
            o.push_str("\x1b[?1049l");
        }
        let colors = t.colors();
        for i in 0..259 {
            if let Some(c) = colors[i] {
                let rgb = format!("rgb:{:02x}/{:02x}/{:02x}", c.r, c.g, c.b);
                match i {
                    256 => o.push_str(&format!("\x1b]10;{rgb}\x1b\\")),
                    257 => o.push_str(&format!("\x1b]11;{rgb}\x1b\\")),
                    258 => o.push_str(&format!("\x1b]12;{rgb}\x1b\\")),
                    _ => o.push_str(&format!("\x1b]4;{i};{rgb}\x1b\\")),
                }
            }
        }
        // A `None` entry can only be pushed while no title was ever set:
        // leading ones go first; a later one comes back as "" (a known gap).
        for title in t.title_stack() {
            match title {
                None => o.push_str("\x1b[22t"),
                Some(x) => o.push_str(&format!("\x1b]2;{x}\x1b\\\x1b[22t")),
            }
        }
        let title = self.title();
        if !title.is_empty() {
            o.push_str(&format!("\x1b]2;{title}\x1b\\"));
        }
        let primary = self.primary();
        grid_out(&mut o, primary, history);
        push_kitty(&mut o, prim_kitty);
        if alt {
            cursor_out(&mut o, primary, &primary.saved_cursor, 0);
            o.push_str("\x1b[?1049h\x1b[H");
            grid_out(&mut o, t.grid(), &History::none(t.grid()));
            push_kitty(&mut o, alt_kitty);
        }
        let g = t.grid();
        let tabs = t.tab_stops();
        if tabs.iter().enumerate().any(|(i, &s)| s != (i % 8 == 0)) {
            o.push_str("\x1b[3g");
            for (i, _) in tabs.iter().enumerate().filter(|(_, &s)| s) {
                o.push_str(&format!("\x1b[{}G\x1bH", i + 1));
            }
        }
        let region = t.scroll_region().clone();
        if region.start.0 != 0 || region.end.0 as usize != g.screen_lines() {
            o.push_str(&format!("\x1b[{};{}r", region.start.0 + 1, region.end.0));
        }
        cursor_out(&mut o, g, &g.saved_cursor, 0);
        o.push_str("\x1b7");
        for (_, n) in PRIVATE.iter().filter(|(m, _)| !mode.contains(*m)) {
            o.push_str(&format!("\x1b[?{n}l"));
        }
        for (_, n) in PRIVATE.iter().filter(|(m, _)| mode.contains(*m)) {
            o.push_str(&format!("\x1b[?{n}h"));
        }
        o.push_str(if mode.contains(TermMode::LINE_FEED_NEW_LINE) {
            "\x1b[20h"
        } else {
            "\x1b[20l"
        });
        o.push_str(if mode.contains(TermMode::APP_KEYPAD) {
            "\x1b="
        } else {
            "\x1b>"
        });
        if t.modify_other_keys() > 0 {
            o.push_str(&format!("\x1b[>4;{}m", t.modify_other_keys()));
        }
        if self.scheme.enabled() {
            o.push_str("\x1b[?2031h");
        }
        if self.scheme.inband() {
            o.push_str("\x1b[?2048h");
        }
        if self.pixel.on() {
            o.push_str("\x1b[?1016h");
        }
        if let Some(p) = self.pointer.name() {
            o.push_str(&format!("\x1b]22;{p}\x1b\\"));
        }
        let mut top = 0;
        if mode.contains(TermMode::ORIGIN) {
            o.push_str("\x1b[?6h");
            top = region.start.0;
        }
        cursor_out(&mut o, g, &g.cursor, top);
        // Last: everything above is written with these two off (`grid::marks_out`; a pending
        // wrap writes its character again, which insert mode would move the row for).
        if mode.contains(TermMode::INSERT) {
            o.push_str("\x1b[4h");
        }
        if mode.contains(TermMode::GRAPHEME_CLUSTERS) {
            o.push_str("\x1b[?2027h");
        }
        let active = t.active_charset();
        let si = matches!(active, alacritty_terminal::vte::ansi::CharsetIndex::G0);
        o.push(if si { '\x0f' } else { '\x0e' });
        let style = t.cursor_style();
        if style != Config::default().default_cursor_style {
            let n = match style.shape {
                CursorShape::Underline => 3,
                CursorShape::Beam => 5,
                _ => 1,
            } + u8::from(!style.blinking);
            o.push_str(&format!("\x1b[{n} q"));
        }
        o.into_bytes()
    }
}
