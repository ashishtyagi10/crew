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
const MAX_PAYLOAD: usize = 4608;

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
    /// Which OSC that payload belongs to (7, 9, 99, 133 or 777).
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
    /// `cwd` changed since the last `take`.
    dirty: bool,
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
                _ => self.state = State::Ground,
            },
            State::Osc => match b {
                b';' => match std::str::from_utf8(&self.num)
                    .ok()
                    .and_then(|n| n.parse().ok())
                {
                    Some(n @ (7 | 9 | 99 | 133 | 777)) => {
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
                BEL => self.finish(),
                ESC => self.state = State::PayloadEsc,
                _ if self.buf.len() >= MAX_PAYLOAD => self.abort(),
                _ => self.buf.push(b),
            },
            State::PayloadEsc => {
                if b == b'\\' {
                    self.finish(); // ESC \ = ST terminates the payload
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

    fn finish(&mut self) {
        match self.which {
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
        if let Some(path) = parse_file_uri(&self.buf) {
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

/// Extract the filesystem path from an OSC 7 `file://<host>/<path>` payload,
/// percent-decoding it. `None` if it isn't a usable `file://` URI.
fn parse_file_uri(payload: &[u8]) -> Option<PathBuf> {
    let s = std::str::from_utf8(payload).ok()?;
    let rest = s.strip_prefix("file://")?;
    // After the scheme comes an optional host, then the absolute path beginning at
    // the first '/'. e.g. `file://host/Users/me` → `/Users/me`.
    let path = &rest[rest.find('/')?..];
    Some(PathBuf::from(percent_decode(path)))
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
#[path = "osc_tests.rs"]
mod tests;
#[cfg(test)]
mod osc9_tests {
    use super::*;

    fn fed(bytes: &[u8]) -> OscScanner {
        let mut s = OscScanner::default();
        s.feed(bytes);
        s
    }

    /// The iTerm2/ConEmu spelling: everything after `9;` is the message.
    #[test]
    fn osc_9_carries_a_notification_a_program_asked_for() {
        let mut s = fed(b"\x1b]9;build finished\x07");
        assert_eq!(
            s.take_notify(),
            Some((String::new(), "build finished".to_string(), false))
        );
        assert_eq!(s.take_notify(), None, "the same notification fired twice");
    }

    /// The other spelling, which is what most Linux tooling emits.
    #[test]
    fn osc_777_carries_a_title_and_a_body() {
        let mut s = fed(b"\x1b]777;notify;tests;42 passed\x1b\\");
        assert_eq!(
            s.take_notify(),
            Some(("tests".to_string(), "42 passed".to_string(), false))
        );
        // A title on its own is still worth showing.
        let mut only = fed(b"\x1b]777;notify;done\x07");
        assert_eq!(
            only.take_notify(),
            Some(("done".to_string(), String::new(), false))
        );
        // …and something that is not a notify request is not one.
        assert_eq!(fed(b"\x1b]777;other;x\x07").take_notify(), None);
    }

    /// An empty message is not a notification — a program clearing its own
    /// state must not put an empty toast on the canvas.
    #[test]
    fn an_empty_message_is_not_a_notification() {
        assert_eq!(fed(b"\x1b]9;\x07").take_notify(), None);
        assert_eq!(fed(b"\x1b]9;   \x07").take_notify(), None);
        assert_eq!(fed(b"\x1b]777;notify;;\x07").take_notify(), None);
    }

    /// `9;4` is progress, not a message — the two share an OSC number and
    /// telling them apart is the whole of this branch.
    #[test]
    fn osc_9_4_is_progress_rather_than_a_message() {
        let mut s = fed(b"\x1b]9;4;1;40\x07");
        assert_eq!(
            s.progress(),
            Some(Progress {
                percent: Some(40),
                alarm: false
            })
        );
        assert_eq!(s.take_notify(), None, "progress was shown as a toast");
    }

    #[test]
    fn every_state_in_the_ladder_reads_as_what_it_means() {
        // 3 = indeterminate: working, with no number to show.
        assert_eq!(
            fed(b"\x1b]9;4;3;0\x07").progress(),
            Some(Progress {
                percent: None,
                alarm: false
            })
        );
        // 2 = error, 4 = warning: both keep their percentage and raise it.
        for state in *b"24" {
            let seq = [b"\x1b]9;4;".as_slice(), &[state], b";80\x07"].concat();
            assert_eq!(
                fed(&seq).progress(),
                Some(Progress {
                    percent: Some(80),
                    alarm: true
                }),
                "state {}",
                state as char
            );
        }
        // 0 = remove: the bar goes away.
        assert_eq!(fed(b"\x1b]9;4;0;0\x07").progress(), None);
        let mut cleared = fed(b"\x1b]9;4;1;50\x07");
        cleared.feed(b"\x1b]9;4;0;0\x07");
        assert_eq!(cleared.progress(), None, "the bar outlived its program");
    }

    /// Out-of-range and malformed percentages must not panic or lie.
    #[test]
    fn a_nonsense_percentage_is_clamped_or_ignored() {
        assert_eq!(
            fed(b"\x1b]9;4;1;250\x07")
                .progress()
                .and_then(|p| p.percent),
            Some(100)
        );
        assert_eq!(fed(b"\x1b]9;4;1;abc\x07").progress(), None);
        assert_eq!(fed(b"\x1b]9;4;1\x07").progress(), None);
    }

    /// A sequence split across two reads is still one sequence — the whole
    /// reason this is a state machine and not a search.
    #[test]
    fn a_sequence_split_across_chunks_is_still_recognised() {
        let mut s = OscScanner::default();
        s.feed(b"\x1b]9;4;1;");
        s.feed(b"75\x07");
        assert_eq!(s.progress().and_then(|p| p.percent), Some(75));
    }

    /// The OSC 7 path still works — it shares every byte of this machine.
    #[test]
    fn the_working_directory_report_is_unaffected() {
        let mut s = fed(b"\x1b]7;file://host/tmp/x\x07");
        assert_eq!(
            s.take_cwd().as_deref(),
            Some(std::path::Path::new("/tmp/x"))
        );
    }
}
