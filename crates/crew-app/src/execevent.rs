//! `crew exec`: what ONE broker event means for a headless run. Pure — no I/O, no clock — so
//! the mapping that decides the exit code is unit-tested without a broker.
use crew_plugin::{PluginCommand, PluginEvent};

/// Exit codes of `crew exec`, named so the docs, the help and the tests say the same thing.
pub(crate) const EXIT_OK: i32 = 0;
pub(crate) const EXIT_FAILED: i32 = 1;
pub(crate) const EXIT_USAGE: i32 = 2;
pub(crate) const EXIT_REFUSED: i32 = 3;
pub(crate) const EXIT_CHECK: i32 = 4;

/// What the driver should do after one event: lines for stderr, and maybe one command to send.
#[derive(Default, Debug)]
pub(crate) struct Reaction {
    pub log: Vec<String>,
    pub reply: Option<PluginCommand>,
}

/// The run so far. The answer is the LAST reply the task produced (a swarm's merge step speaks
/// last), because stdout must hold exactly one thing a script can use; when no one reply is the
/// answer (a fan, a swarm nobody merged) the broker says what is (`PluginEvent::Answer`).
pub(crate) struct Run {
    /// `--yes`: answer approvals with allow instead of deny.
    pub allow: bool,
    pub answer: Option<String>,
    /// An approval was asked and (without `--yes`) refused: exit 3, not a mystery failure.
    pub refused: bool,
    pub errors: Vec<String>,
    /// The last reply was an error, a stop or cut short, not an answer; a later one clears it.
    failed: bool,
    /// The project's own check failed the last time it ran to its end.
    check_failed: bool,
    task: Option<u64>,
    pub done: bool,
}

impl Run {
    pub fn new(allow: bool) -> Self {
        Run {
            allow,
            answer: None,
            refused: false,
            errors: Vec::new(),
            failed: false,
            check_failed: false,
            task: None,
            done: false,
        }
    }

    /// Fold one event in.
    pub fn absorb(&mut self, ev: PluginEvent) -> Reaction {
        let mut r = Reaction::default();
        match ev {
            // Ours is the first task the broker announces; its end is the run's end.
            // `seq` 1 is the one Send exec makes, so a task some other door started is not ours.
            PluginEvent::Task {
                id, running, seq, ..
            } => {
                if running && self.task.is_none() && seq == 1 {
                    self.task = Some(id);
                } else if !running && self.task == Some(id) {
                    self.done = true;
                }
            }
            PluginEvent::Message {
                sender, text, meta, ..
            } if meta.starts_with("task:") => {
                if sender == "agent smith" {
                    r.log.push(text); // routing / plan notes: progress, not the answer
                } else if crew_plugin::metatag::has(&meta, crew_plugin::metatag::SUB) {
                    // One sub-agent's card, "not the answer to the user" (metatag::SUB).
                    r.log.push(format!("[{sender}] {}", said(&text)));
                } else {
                    // A provider that refused comes as a reply too (`[error] HTTP 400 …`), and
                    // so does what an agent had written when its model died or was stopped after
                    // a tool ran: on stdout with exit 0 a script took it for the answer.
                    self.failed = crew_plugin::unanswered(&text);
                    r.log.push(format!("[{sender}] {}", said(&text)));
                    if !self.failed {
                        self.answer = Some(text);
                    }
                }
            }
            // In place of the last card, one worker's part. With a part missing there is no answer
            // for stdout; what finished was only named by its first line, so stderr gets all of it.
            // No task tag: the repair pass's own swarm, not ours.
            PluginEvent::Answer { text, whole, meta } if meta.starts_with("task:") => {
                self.failed = !whole;
                if !whole && !text.is_empty() {
                    r.log.push(format!("not the whole answer:\n{text}"));
                }
                self.answer = whole.then_some(text);
            }
            // How the task ended: the broker says it in smith's bare words, with no task tag — the
            // changed-files receipt, the check's verdict, a `✗` line, a hook's refusal. This broker
            // runs one task, so what smith says between its start and its end is about it. The banner
            // comes before the start, and the repair pass's own reply is not smith's: neither is ours.
            PluginEvent::Message {
                sender, text, meta, ..
            } if meta.is_empty() && sender == "agent smith" && self.task.is_some() => {
                // A failure or a stop is said ONLY here, never as an `Error` event; missing it
                // exits 0 on a partial answer.
                if ended_badly(&text) {
                    self.errors.push(first_line(&text).to_string());
                }
                // The last verdict decides: the repair pass may have turned a failure green.
                if let Some(ok) = crew_plugin::check_verdict(&text) {
                    self.check_failed = !ok;
                }
                r.log.extend(crew_plugin::log_note(&text));
            }
            PluginEvent::Hive {
                event: crew_hive::HiveEvent::ToolCall { label, args, .. },
            } => r.log.push(format!("tool {label} {}", clip(&args, 100))),
            PluginEvent::Status { message, .. } => r.log.push(message),
            PluginEvent::Error { message } => {
                r.log.push(format!("error: {message}"));
                self.errors.push(message);
            }
            PluginEvent::Approval {
                id, tool, question, ..
            } => {
                if !self.allow {
                    self.refused = true;
                }
                let verdict = if self.allow {
                    "allowed"
                } else {
                    "refused (pass --yes)"
                };
                r.log.push(format!(
                    "approval {verdict}: {tool}: {}",
                    first_line(&question)
                ));
                r.reply = Some(PluginCommand::Approve {
                    id,
                    granted: self.allow,
                    hunks: None,
                });
            }
            _ => {}
        }
        r
    }

    /// The exit code once the run is over. A refused approval outranks a failure: it is the
    /// cause, and the one a script can act on (re-run with `--yes`). A failing check comes last:
    /// the task did answer, and a check that was red before it counts the same, on a retry too.
    pub fn exit_code(&self) -> i32 {
        if self.refused {
            EXIT_REFUSED
        } else if self.failed || !self.errors.is_empty() || self.answer.is_none() {
            EXIT_FAILED
        } else if self.check_failed {
            EXIT_CHECK
        } else {
            EXIT_OK
        }
    }
}

/// Smith's end-of-task words for a failure or a stop (`broker::stdio`, `receipt::headline`).
fn ended_badly(text: &str) -> bool {
    let head = first_line(text);
    head.starts_with('\u{2717}')
        || head.strip_prefix("task #").is_some_and(|r| {
            let r = r.trim_start_matches(|c: char| c.is_ascii_digit());
            r.starts_with(" failed \u{b7}") || r.starts_with(" stopped \u{b7}")
        })
}

/// A reply as stderr names it: its first line, or all of a cut one, whose reason is its LAST line.
fn said(text: &str) -> &str {
    match crew_plugin::cut_short(text) {
        true => text,
        false => first_line(text),
    }
}

fn first_line(s: &str) -> &str {
    s.lines().next().unwrap_or("")
}

fn clip(s: &str, max: usize) -> String {
    let one = s.replace('\n', " ");
    match one.char_indices().nth(max) {
        Some((i, _)) => format!("{}\u{2026}", &one[..i]),
        None => one,
    }
}

#[cfg(test)]
#[path = "execevent_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "execend_tests.rs"]
mod end_tests;
