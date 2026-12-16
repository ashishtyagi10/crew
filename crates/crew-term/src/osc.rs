//! Incremental sniffer for the OSC sequences the parser we use ignores.
//!
//! The ones that matter, none of which reaches vte/alacritty (OSC 99 is `osc99`):
//!
//! * **OSC 7** — the working-directory report shells emit on each prompt
//!   (`ESC ] 7 ; file://<host><path> ST`).
//! * **OSC 9** — a program asking for a **notification** (`ESC ] 9 ; text ST`,
//!   iTerm2/ConEmu), or reporting **progress** in the ConEmu/Windows Terminal
//!   form `ESC ] 9 ; 4 ; <state> ; <percent> ST`.
//! * **OSC 777** — the other notification spelling
//!   (`ESC ] 777 ; notify ; <title> ; <body> ST`), which is what most Linux
//!   tooling emits.
//! * **OSC 133** — the semantic prompt marks (FinalTerm's, which every shell
//!   integration since has spoken): `A` a prompt begins, `B` the command line
//!   begins, `C` its output begins, `D ; <code>` it finished with that exit
//!   status.
//!
//! OSC 133 is the one thing crew genuinely cannot derive. It already knows
//! where a command's output begins and ends by watching the foreground
//! process (see `cmdspan`), to one-second granularity and with no shell
//! configuration at all — but a process it never saw start tells it nothing
//! about how the command ENDED, and no amount of polling recovers an exit
//! status. So this is used as an upgrade rather than a requirement: a shell
//! that says `D;1` gets its failure marked, and one that says nothing keeps
//! exactly the blocks it had before.
//!
//! It is one small state machine, so a sequence split across `feed()` chunks
//! is still recognised, and it stays allocation-free until a real payload
//! lands.
#[cfg(test)] // borrowed paths: the peek helper and its tests only
use std::path::Path;
use std::path::PathBuf;

/// Cap on one payload, against an unterminated sequence growing without bound: room for
/// kitty's largest OSC 99 chunk (4096 base64 chars) plus its metadata.
pub(crate) const MAX_PAYLOAD: usize = 4608;

/// OSC 7577 bodies held between reads (a headless model never drains).
const MAX_RESUME: usize = 16;

const ESC: u8 = 0x1b;
const BEL: u8 = 0x07;

#[derive(Default)]
enum State {
    /// Outside any escape sequence.
    #[default]
    Ground,
    /// Saw `ESC`.
    Esc,
    /// Saw `ESC ]` — collecting the OSC number up to `;`.
    Osc,
    /// An OSC we don't care about — draining to its terminator.
    Skip,
    /// Saw `ESC` while skipping (maybe `ST` = `ESC \`).
    SkipEsc,
    /// A payload we care about — collecting until the terminator.
    Payload,
    /// Saw `ESC` inside the payload (maybe `ST` = `ESC \`).
    PayloadEsc,
}

/// A semantic mark a shell integration emitted (OSC 133).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ShellMark {
    /// `A` — a new prompt is being drawn. Whatever was running is over, even
    /// if the shell never said so.
    Prompt,
    /// `C` — the command's output starts here.
    OutputStart,
    /// `D ; <code>` — the command finished. `None` when the shell reported no
    /// status, which some do on an interrupted line.
    Done(Option<i32>),
}

impl ShellMark {
    /// Parse an OSC 133 payload (`A`, `B`, `C`, `D;1`, sometimes with extra
    /// `;key=value` parameters after it). `None` for `B` and for anything
    /// unrecognised: `B` says the command LINE starts, which is where the
    /// user is typing, and crew has nothing to do with that.
    fn parse(rest: &str) -> Option<ShellMark> {
        let mut parts = rest.split(';');
        Some(match parts.next()?.trim() {
            "A" => ShellMark::Prompt,
            "C" => ShellMark::OutputStart,
            "D" => ShellMark::Done(parts.next().and_then(|c| c.trim().parse().ok())),
            _ => return None,
        })
    }
}

/// Most marks queued between drains. A shell emits a handful per command;
/// this only has to survive a burst of replayed scrollback.
const MAX_MARKS: usize = 64;

pub use crate::oscprogress::Progress;

#[derive(Default)]
pub(crate) struct OscScanner {
    state: State,
    /// OSC number digits collected in `Osc`.
    num: Vec<u8>,
    /// Payload collected in `Payload`.
    buf: Vec<u8>,
    /// Which OSC that payload belongs to (7, 9, 99, 133, 777 or 7501).
    which: u16,
    /// OSC 99 chunk state and query replies (`osc99`).
    pub(crate) osc99: crate::osc99::Osc99,
    /// A notification a program asked for: `(title, body, only_unfocused)`.
    notify: Option<(String, String, bool)>,
    /// Latest progress report.
    progress: Option<Progress>,
    /// Semantic marks since the last drain.
    marks: Vec<ShellMark>,
    /// Marks (`A`..`D`) ever seen: `feed` compares it byte by byte to say
    /// WHERE in a chunk each began (the queue is capped). `cut`: the latest.
    seq: u64,
    cut: Option<Cut>,
    /// Command (`C`, `D`) marks ever seen (`modelkitty`).
    commands: u64,
    /// The latest reported directory.
    cwd: Option<PathBuf>,
    /// The host that report named (`file://<host>/...`), as the program sent it — possibly
    /// empty. A shell over ssh reports the far machine's name here.
    host: Option<String>,
    /// `cwd` changed since the last `take`.
    dirty: bool,
    /// Program status records (OSC 7501).
    pub(crate) status: crate::progstatus::StatusSet,
    /// A `crew pane run` pane's report ([`crate::runmark`]).
    pub(crate) run: crate::runmark::RunWatch,
    /// OSC 7577 bodies not yet checked: the token lives on the pane, so
    /// `PtyTerm` checks them ([`crate::osc7577`]). Past the cap the oldest
    /// drops, which is the spec's "not received": ignored.
    resume: Vec<Vec<u8>>,
}

/// Which mark ended at a cut offset.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Cut {
    /// `A`: the prompt is about to be drawn.
    Prompt,
    /// `B`: the prompt is drawn, the command line starts here.
    Begin,
    /// `C`: the command's output starts here.
    Output,
    /// `D`: the command finished, before the shell's precmd runs.
    Done,
}

impl OscScanner {
    pub(crate) fn has_resume(&self) -> bool {
        !self.resume.is_empty()
    }

    /// OSC 7577 bodies since the last call, oldest first.
    pub(crate) fn take_resume(&mut self) -> Vec<Vec<u8>> {
        std::mem::take(&mut self.resume)
    }

    /// The host the latest OSC 7 named, `None` before any report.
    pub(crate) fn host(&self) -> Option<&str> {
        self.host.as_deref()
    }

    /// The reported directory if it changed since the last call, else `None`.
    pub(crate) fn take_cwd(&mut self) -> Option<PathBuf> {
        if self.dirty {
            self.dirty = false;
            self.cwd.clone()
        } else {
            None
        }
    }

    /// Command (`C` / `D`) marks ever seen.
    pub(crate) fn commands(&self) -> u64 {
        self.commands
    }

    /// The semantic marks seen since the last call, oldest first.
    pub(crate) fn take_shell(&mut self) -> Vec<ShellMark> {
        std::mem::take(&mut self.marks)
    }

    /// Scan a chunk of raw PTY output, updating the cwd when a complete OSC 7
    /// report is seen. Returns the offset just past each OSC 133 mark that
    /// ended in this chunk, so the caller can act at that exact byte
    /// (`modelprompt`: a prompt drawn on a dead program's alternate screen;
    /// a dead program's pushed titles; `markpos`: where the cursor was).
    pub(crate) fn feed(&mut self, bytes: &[u8]) -> Vec<(usize, Cut)> {
        let mut ends = Vec::new();
        for (i, &b) in bytes.iter().enumerate() {
            let seq = self.seq;
            self.step(b);
            if let Some(cut) = self.cut.filter(|_| self.seq != seq) {
                ends.push((i + 1, cut));
            }
        }
        ends
    }

    fn step(&mut self, b: u8) {
        match self.state {
            State::Ground => {
                if b == ESC {
                    self.state = State::Esc;
                }
            }
            State::Esc => match b {
                b']' => {
                    self.num.clear();
                    self.state = State::Osc;
                }
                ESC => {} // back-to-back ESC: stay primed
                b'c' => {
                    self.status.reset(); // RIS
                    self.state = State::Ground;
                }
                _ => self.state = State::Ground,
            },
            State::Osc => match b {
                b';' => match std::str::from_utf8(&self.num)
                    .ok()
                    .and_then(|n| n.parse().ok())
                {
                    Some(n @ (7 | 9 | 99 | 133 | 777 | 7501 | 7577)) => {
                        self.which = n;
                        self.buf.clear();
                        self.state = State::Payload;
                    }
                    _ => self.state = State::Skip,
                },
                BEL => self.state = State::Ground, // OSC with no payload
                ESC => self.state = State::SkipEsc,
                // Bail on an absurdly long "number" rather than buffer forever.
                _ if self.num.len() >= 8 => self.state = State::Skip,
                _ => self.num.push(b),
            },
            State::Skip => match b {
                BEL => self.state = State::Ground,
                ESC => self.state = State::SkipEsc,
                _ => {}
            },
            State::SkipEsc => self.state = State::Ground, // ESC \ (or resync)
            State::Payload => match b {
                BEL => self.finish(1),
                ESC => self.state = State::PayloadEsc,
                _ if self.buf.len() >= MAX_PAYLOAD => self.abort(),
                _ => self.buf.push(b),
            },
            State::PayloadEsc => {
                if b == b'\\' {
                    self.finish(2); // ESC \ = ST terminates the payload
                } else {
                    self.abort();
                }
            }
        }
    }

    fn abort(&mut self) {
        self.buf.clear();
        self.state = State::Ground;
    }

    /// `term`: the terminator's length (BEL 1, `ESC \\` 2).
    fn finish(&mut self, term: usize) {
        match self.which {
            7501 => self.status.accept(&self.buf, term),
            7577 => {
                // Full: the oldest goes, since the newest may be the final `clear`.
                if self.resume.len() >= MAX_RESUME {
                    self.resume.remove(0);
                }
                self.resume.push(self.buf.clone());
            }
            7 => self.finish_cwd(),
            9 => self.finish_osc9(),
            133 => self.finish_osc133(),
            99 => self.notify = self.osc99.accept(&self.buf).or(self.notify.take()),
            _ => self.finish_osc777(),
        }
        self.buf.clear();
        self.state = State::Ground;
    }

    fn finish_cwd(&mut self) {
        if let Some((host, path)) = parse_file_uri(&self.buf) {
            self.host = Some(host);
            if self.cwd.as_deref() != Some(path.as_path()) {
                self.cwd = Some(path);
                self.dirty = true;
            }
        }
    }

    /// A semantic prompt mark. Queued rather than applied: the buffer's line
    /// count is what a mark MEANS, and only the caller knows that.
    fn finish_osc133(&mut self) {
        let Ok(rest) = std::str::from_utf8(&self.buf) else {
            return;
        };
        // A run's own report is no command of the shell's: no cut, no mark.
        if self.run.see(rest) {
            return;
        }
        // `B` is a cut only: nothing downstream of `take_shell` wants it.
        self.cut = match rest.split(';').next().map(str::trim) {
            Some("A") => Some(Cut::Prompt),
            Some("B") => Some(Cut::Begin),
            Some("C") => Some(Cut::Output),
            Some("D") => Some(Cut::Done),
            _ => None,
        };
        self.seq += u64::from(self.cut.is_some());
        if let Some(mark) = ShellMark::parse(rest) {
            self.commands += u64::from(matches!(mark, ShellMark::OutputStart | ShellMark::Done(_)));
            if mark == ShellMark::Prompt {
                self.status.prompt();
            }
            self.marks.push(mark);
            // A shell replaying a long scrollback can emit hundreds of these
            // before anyone drains them; keep the newest.
            while self.marks.len() > MAX_MARKS {
                self.marks.remove(0);
            }
        }
    }

    /// `9 ; 4 ; state ; percent` is progress; anything else under 9 is the
    /// notification text a program wants shown.
    fn finish_osc9(&mut self) {
        let Ok(text) = std::str::from_utf8(&self.buf) else {
            return;
        };
        match text.strip_prefix("4;") {
            Some(rest) => self.progress = Progress::parse(rest),
            None if !text.trim().is_empty() => {
                self.notify = Some((String::new(), text.to_string(), false))
            }
            None => {}
        }
    }

    /// `777 ; notify ; title ; body` — the body is optional, and a title on
    /// its own is still a notification worth showing.
    fn finish_osc777(&mut self) {
        let Ok(text) = std::str::from_utf8(&self.buf) else {
            return;
        };
        let Some(rest) = text.strip_prefix("notify;") else {
            return;
        };
        let (title, body) = rest.split_once(';').unwrap_or((rest, ""));
        if !title.trim().is_empty() || !body.trim().is_empty() {
            self.notify = Some((title.to_string(), body.to_string(), false));
        }
    }

    /// A notification a program asked for, once.
    pub(crate) fn take_notify(&mut self) -> Option<(String, String, bool)> {
        self.notify.take()
    }

    /// The program's latest progress report, or `None` when it has none.
    pub(crate) fn progress(&self) -> Option<Progress> {
        self.progress
    }
}

/// Extract the host and the filesystem path from an OSC 7 `file://<host>/<path>`
/// payload, percent-decoding both. `None` if it isn't a usable `file://` URI.
fn parse_file_uri(payload: &[u8]) -> Option<(String, PathBuf)> {
    let s = std::str::from_utf8(payload).ok()?;
    let rest = s.strip_prefix("file://")?;
    // After the scheme comes an optional host, then the absolute path beginning at
    // the first '/'. e.g. `file://host/Users/me` → `("host", "/Users/me")`.
    let slash = rest.find('/')?;
    let path = &rest[slash..];
    Some((
        percent_decode(&rest[..slash]),
        PathBuf::from(percent_decode(path)),
    ))
}

/// Minimal percent-decoding (`%20` → space, etc.). Leaves malformed escapes as-is.
fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            let hi = (bytes[i + 1] as char).to_digit(16);
            let lo = (bytes[i + 2] as char).to_digit(16);
            if let (Some(hi), Some(lo)) = (hi, lo) {
                out.push((hi * 16 + lo) as u8);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(test)]
impl OscScanner {
    /// Peek the current cwd without clearing the dirty flag (test helper).
    /// `cfg(test)` rather than `allow(dead_code)`: it is not code that happens
    /// to be unused, it is code that exists only for the tests, and the
    /// stricter gate says so and keeps it out of the shipped binary.
    fn cwd(&self) -> Option<&Path> {
        self.cwd.as_deref()
    }
}

#[cfg(test)]
#[path = "osc9_tests.rs"]
mod osc9_tests;
#[cfg(test)]
#[path = "osc_tests.rs"]
mod tests;
