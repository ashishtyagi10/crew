//! Where a byte stream stops: the sequence it leaves unfinished.
//!
//! The parser holds those bytes without having applied them, so a snapshot
//! must carry them after itself, or the rest of the sequence prints as text
//! on the screen that attached. Fed every byte the core is fed, chunk by
//! chunk, so it costs the unfinished sequence and never the stream so far.
//!
//! Known limit: a character broken off by an ESC that is the very last byte
//! read. The core still owes its `\u{FFFD}` then, and the tail holds only the
//! ESC, so a client attaching at that byte misses one replacement mark.
//! And a malformed stream the parser and the picture scanner read apart: a
//! control or a second introducer between an ESC and its `_` or `]`, or a
//! picture inside an unfinished sequence. A client that attaches right there
//! may miss output up to the next ST or BEL.

/// The most of one unfinished sequence that is kept. Only a control string
/// (a picture, a clipboard) grows this long; past it the middle of the
/// string is lost to a client that attaches just then, never the state: it
/// is still inside the string, and the string still ends where it ends (the
/// ESC of its ST is kept past the cap).
pub(crate) const TAIL_CAP: usize = 1 << 20;

#[derive(Clone, Copy, Default, PartialEq)]
enum St {
    #[default]
    Ground,
    Esc,
    /// An escape with an intermediate byte: a charset, `ESC # 8`.
    Inter,
    Csi,
    Osc,
    /// A DCS up to the byte that says whose it is.
    Dcs,
    DcsData,
    /// SOS, PM and a sixel: only an ST ends one.
    Pm,
    /// An APC or an iTerm2 picture. `crate::graphics` cuts these out before
    /// the parser and ends them by its own rules: at an ST or a BEL only.
    Picture,
    PictureEsc,
    /// An ESC inside a string: the first half of its ST, or a new escape.
    StrEsc,
    Utf8,
}

/// How an iTerm2 picture starts; any other OSC is the parser's.
const ITERM: &[u8] = b"\x1b]1337;File=";

/// The bytes at the end of the stream that start a sequence not yet finished
/// (an escape, a control string, a UTF-8 character), by the parser's (vte's)
/// own rules.
#[derive(Default)]
pub struct Tail {
    st: St,
    held: Vec<u8>,
}

impl Tail {
    pub fn feed(&mut self, bytes: &[u8]) {
        let mut rest = bytes;
        while !rest.is_empty() {
            if self.st == St::Ground {
                // Plain text is most of any stream: skip it in one stride.
                let plain = |b: &u8| *b != 0x1b && *b < 0x80;
                let n = rest.iter().take_while(|b| plain(b)).count();
                rest = &rest[n..];
                if rest.is_empty() {
                    return;
                }
            }
            self.byte(rest[0]);
            rest = &rest[1..];
        }
    }

    /// What the parser holds unapplied. Empty at ground.
    pub fn bytes(&self) -> &[u8] {
        &self.held
    }

    fn byte(&mut self, b: u8) {
        match (self.st, b) {
            (St::Ground | St::Utf8, _) => self.text(b),
            (St::StrEsc, b'\\') => self.ground(),
            // Not an ST: the ESC ended the string and opened this escape.
            (St::StrEsc, _) => {
                self.open();
                self.byte(b);
            }
            (St::PictureEsc, b'\\') | (St::Picture, 0x07) => self.ground(),
            (St::Picture, 0x1b) => self.hold(St::PictureEsc, b),
            (St::Picture | St::PictureEsc, _) => self.hold(St::Picture, b),
            // CAN and SUB cancel whatever else is open.
            (_, 0x18 | 0x1a) => self.ground(),
            // The string is kept until the next byte says which ESC this is:
            // crew's own scanners apply theirs at the ST, not at the ESC.
            (St::Osc | St::Dcs | St::DcsData | St::Pm, 0x1b) => self.hold(St::StrEsc, b),
            (_, 0x1b) => self.open(),
            (St::Osc, 0x07) | (St::DcsData, 0x9c) => self.ground(),
            // A header of digits and `;`, then `q`, is a sixel: like the
            // other pictures it is cut out before the parser.
            (St::Dcs, 0x40..=0x7e) => {
                let digits = |b: &u8| b.is_ascii_digit() || *b == b';';
                let sixel = b == b'q' && self.held[2..].iter().all(digits);
                self.hold(if sixel { St::Pm } else { St::DcsData }, b);
            }
            (St::Osc | St::Dcs | St::DcsData | St::Pm, _) => {
                self.hold(self.st, b);
                if self.held == ITERM {
                    self.st = St::Picture;
                }
            }
            // A control inside an escape acts at once, so it is already on
            // the screen; the rest of these the parser ignores.
            (St::Esc | St::Inter | St::Csi, 0x00..=0x1f | 0x7f..) => {}
            (St::Esc, b'[') => self.hold(St::Csi, b),
            (St::Esc, b']') => self.hold(St::Osc, b),
            (St::Esc, b'P') => self.hold(St::Dcs, b),
            (St::Esc, b'X' | b'^') => self.hold(St::Pm, b),
            (St::Esc, b'_') => self.hold(St::Picture, b),
            (St::Esc | St::Inter, 0x20..=0x2f) => self.hold(St::Inter, b),
            (St::Esc | St::Inter, _) => self.ground(),
            (St::Csi, 0x40..) => self.ground(),
            (St::Csi, _) => self.hold(St::Csi, b),
        }
    }

    /// A byte at ground or inside a character.
    fn text(&mut self, b: u8) {
        if b == 0x1b {
            return self.open();
        }
        self.held.push(b);
        match std::str::from_utf8(&self.held) {
            Err(e) if e.error_len().is_none() => self.st = St::Utf8,
            Ok(_) => self.ground(),
            // The character broke off before `b`, which starts afresh.
            Err(_) => {
                let broken = self.held.len() > 1;
                self.ground();
                if broken {
                    self.text(b);
                }
            }
        }
    }

    fn ground(&mut self) {
        self.st = St::Ground;
        self.held.clear();
    }

    fn open(&mut self) {
        self.held.clear();
        self.hold(St::Esc, 0x1b);
    }

    fn hold(&mut self, st: St, b: u8) {
        self.st = st;
        self.held.truncate(TAIL_CAP);
        let st_begins = matches!(st, St::StrEsc | St::PictureEsc);
        if self.held.len() < TAIL_CAP || st_begins {
            self.held.push(b);
        }
    }
}

#[cfg(test)]
#[path = "modelsnapscan_tests.rs"]
mod tests;
