//! `!cmd` — a shell command the person runs from the agent composer, as in
//! Claude Code's bash mode. They typed it, so no approval gate asks (the
//! read-only `CREW_SYS_MODE` still holds); it runs on a thread of its own,
//! bounded like `sys:run`, so the pane can still be answered; and its output
//! is shown and kept in the thread, so the next message can say "fix that".
//!
//! That holds for the pane alone. `crew daemon` hands a broker what a phone or
//! a schedule said, word for word, so for them the line is refused ([`refused`]).
use std::sync::Arc;

use super::approval::Requester;
use crate::PluginEvent;

/// Who the output is from, on its card.
pub(crate) const SENDER: &str = "shell";

/// The command in a `!cmd` line, or `None` — a bare `!` is a message, and so is a
/// line that starts with a markdown picture.
pub fn command(line: &str) -> Option<&str> {
    line.strip_prefix('!')
        .filter(|c| !is_picture(c))
        .map(str::trim)
        .filter(|c| !c.is_empty())
}

/// `[alt](…`, what follows the `!` of a picture. Not the `[` alone: `![ -f x ]` is a shell's own
/// test, negated.
fn is_picture(rest: &str) -> bool {
    rest.strip_prefix('[')
        .and_then(|r| r.split_once("]("))
        .is_some_and(|(alt, _)| !alt.contains(['\n', ']']))
}

/// Why `who` may not run a `!cmd`, or `None` for a person at the pane. Nothing here can ask
/// them first, and what they get is no less than a model's `sys:run` for them: refused too.
pub(super) fn refused(who: &Requester) -> Option<&'static str> {
    (!who.is_present_human()).then_some(
        "that did not run: a line that starts with `!` is a shell command, and crew runs one \
         only when it is typed in its own window, not from a message or a schedule",
    )
}

/// Keep a refusal where the gate keeps its own, so `tools` on the phone lists it.
pub(super) fn note_refusal(who: &Requester, cmd: &str) {
    use super::ledger::{default_path, Ledger, Record};
    let cmd: String = cmd.chars().take(160).collect();
    let r = Record::decided(
        "sys:run",
        super::tier::Tier::Irreversible,
        who,
        "deny",
        &format!("!{cmd}"),
    );
    // As for any call: a ledger that cannot be written stops nothing.
    let _ = Ledger::at(default_path()).append(&r.with_outcome("denied"));
}

/// Run `cmd` on a thread of its own; its card goes out through `emit`, then the end of
/// send `seq` (`inline::ended`), and the exchange joins `thread`.
pub(crate) fn spawn(
    cmd: String,
    seq: u64,
    thread: super::thread::SharedThread,
    emit: Arc<dyn Fn(PluginEvent) + Send + Sync>,
) {
    std::thread::spawn(move || {
        let output = match super::systools::read_only() {
            true => {
                Err("blocked \u{2014} CREW_SYS_MODE=readonly (CREW_SYS_MODE=full allows it)".into())
            }
            false => super::sysrun::run(&cmd),
        };
        let ok = output
            .as_ref()
            .is_ok_and(|text| !super::runfit::failed(text));
        let (card, kept) = card(&cmd, output);
        super::thread::lock(&thread).record(&format!("!{cmd}"), &kept);
        emit(super::relay::msg(SENDER, card));
        if let Some(end) = super::inline::ended(seq, ok, kept) {
            emit(end);
        }
    });
}

/// The card the pane shows, and what the thread keeps of it.
fn card(cmd: &str, output: Result<String, String>) -> (String, String) {
    let body = match output {
        Ok(text) if text.trim().is_empty() => "(no output)".to_string(),
        Ok(text) => text,
        Err(why) if super::runlate::is_late(&why) => why,
        Err(why) => format!("did not run: {why}"),
    };
    let fence = match body.contains("```") {
        true => "~~~",
        false => "```",
    };
    (
        format!("$ {cmd}\n{fence}\n{}\n{fence}", body.trim_end()),
        body,
    )
}

#[cfg(test)]
#[path = "bang_tests.rs"]
mod tests;
