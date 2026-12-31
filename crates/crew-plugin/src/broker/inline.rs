//! What a Send is answered with at once, on the stdin loop, with no task: `/stop`, `/clear`, a
//! `#note`, a quick command, `!cmd`. The pane reads the message as it comes; a host that waits
//! for ONE answer (`crew exec`) cannot, since no [`PluginEvent::Task`] says when it is over and
//! smith's bare words are the banner's too. So the end is said as well, with everything that was
//! said ([`PluginEvent::Answered`]).
use std::sync::Arc;

use super::relay::msg;
use super::session::Session;
use super::tasks::Tasks;
use crate::PluginEvent;

/// Nothing was done, and why: a command crew does not have, a target that does not exist. An
/// error so a handler can end on it; [`settle`] shows it as smith's words, as it always was.
#[derive(Debug)]
pub(crate) struct Refused(pub String);

impl std::fmt::Display for Refused {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Refused {}

/// End a handler on [`Refused`].
pub(crate) fn refuse(why: impl Into<String>) -> anyhow::Result<()> {
    Err(Refused(why.into()).into())
}

/// Say a refusal, and whether the thing was done. Any other error is the host's pipe: passed on.
pub(crate) fn settle(
    res: anyhow::Result<()>,
    emit: &mut dyn FnMut(PluginEvent) -> anyhow::Result<()>,
) -> anyhow::Result<bool> {
    let Err(e) = res else { return Ok(true) };
    let why = e.downcast::<Refused>()?;
    emit(msg("agent smith", why.0))?;
    Ok(false)
}

type Emit = Arc<dyn Fn(PluginEvent) -> anyhow::Result<()> + Send + Sync>;

/// Answer `trimmed` here if it needs no task. `false`: it does, and nothing was said.
pub(super) fn answered(
    trimmed: &str,
    seq: u64,
    session: &mut Session,
    tasks: &Tasks,
    emit: &Emit,
) -> anyhow::Result<bool> {
    if let Some(cmd) = super::bang::command(trimmed) {
        let who = super::approval::Requester::from_env();
        if let Some(why) = super::bang::refused(&who) {
            super::bang::note_refusal(&who, cmd);
            emit(msg("agent smith", why))?;
            ended(seq, false, why.into()).map_or(Ok(()), |ev| emit(ev))?;
            return Ok(true);
        }
        // It says its own end, from its own thread.
        let to_pane = Arc::clone(emit);
        super::bang::spawn(
            cmd.to_string(),
            seq,
            Arc::clone(&session.thread),
            Arc::new(move |ev| {
                let _ = to_pane(ev);
            }),
        );
        return Ok(true);
    }
    let mut said: Vec<String> = Vec::new();
    let mut say = |ev: PluginEvent| {
        said.extend(words(&ev));
        emit(ev)
    };
    let Some(res) = at_once(trimmed, session, tasks, &mut say) else {
        return Ok(false);
    };
    let ok = settle(res, &mut say)?;
    ended(seq, ok, said.join("\n\n")).map_or(Ok(()), |ev| emit(ev))?;
    Ok(true)
}

/// The end of send `seq`, to emit. A host that numbers nothing (0) waits for nothing.
pub(super) fn ended(seq: u64, ok: bool, text: String) -> Option<PluginEvent> {
    (seq != 0).then_some(PluginEvent::Answered { seq, ok, text })
}

/// What an event says in words; `/logout`'s picker is its rows.
fn words(ev: &PluginEvent) -> Option<String> {
    match ev {
        PluginEvent::Message { text, .. } => Some(text.clone()),
        PluginEvent::SignOut { options } => {
            let names: Vec<&str> = options.iter().map(|o| o.name.as_str()).collect();
            Some(format!(
                "signed in: {} \u{2014} /logout <name> picks one",
                names.join(", ")
            ))
        }
        _ => None,
    }
}

/// The answer to `trimmed`, or `None` when it is work for a task.
fn at_once(
    trimmed: &str,
    session: &mut Session,
    tasks: &Tasks,
    emit: &mut dyn FnMut(PluginEvent) -> anyhow::Result<()>,
) -> Option<anyhow::Result<()>> {
    // /stop [#N] — cancel one task or all.
    if trimmed == "/stop" || trimmed.starts_with("/stop ") {
        return Some(stop(trimmed["/stop".len()..].trim(), session, tasks, emit));
    }
    // /clear — a fresh conversation, as Claude Code's: anything running
    // stops, and the thread, a pending plan, a proposed correction and
    // anything typed into a run are forgotten. The pane clears its own transcript (`chatslash`).
    if trimmed == "/clear" {
        fresh_start(session);
        let m = match tasks.cancel_all() {
            0 => "a fresh start \u{2014} the conversation so far is forgotten".to_string(),
            n => format!(
                "a fresh start \u{2014} {} stopped, the conversation forgotten",
                super::wording::count(n, "task")
            ),
        };
        let plan = emit(PluginEvent::Plan { pending: false });
        return Some(plan.and_then(|()| emit(msg("agent smith", m))));
    }
    // `#note` — remember a standing preference (à la Claude Code's # memory):
    // appended to ./.crew/memory.md and prepended to every task from now on.
    // Answered inline; nothing dials an agent.
    if let Some(note) = note(trimmed) {
        return Some(match super::memory::remember(note) {
            Ok(done) => emit(msg("agent smith", done)),
            Err(why) => refuse(why),
        });
    }
    // Quick constructs never dial an agent (see `is_quick`'s exclusion
    // list), so a no-op tick emitter is correct here, not a shortcut.
    super::commands::is_quick(trimmed)
        .then(|| super::commands::answer(session, trimmed, &super::tick::noop_tick_emit(), emit))
}

/// The note in a `#note` line. ONE line: a markdown document starts with `# Title`, and a task
/// pasted or piped in as one was saved whole as a note, and never run.
fn note(trimmed: &str) -> Option<&str> {
    trimmed.strip_prefix('#').filter(|n| !n.contains('\n'))
}

fn stop(
    arg: &str,
    session: &Session,
    tasks: &Tasks,
    emit: &mut dyn FnMut(PluginEvent) -> anyhow::Result<()>,
) -> anyhow::Result<()> {
    if arg.is_empty() {
        super::thread::forget(&session.thread); // a fresh start, not a follow-up
        super::steer::clear(); // nor does a cancelled run take what was typed into it
        let m = match tasks.cancel_all() {
            0 => "nothing is running".to_string(),
            n => format!("stopping {}\u{2026}", super::wording::count(n, "task")),
        };
        return emit(msg("agent smith", m));
    }
    match arg.trim_start_matches('#').parse::<u64>() {
        Ok(id) if tasks.cancel(id) => {
            emit(msg("agent smith", format!("stopping task #{id}\u{2026}")))
        }
        Ok(id) => refuse(format!("no task #{id}")),
        Err(_) => refuse("usage: /stop [#n]"),
    }
}

/// What `/clear` forgets besides the running tasks: the thread, typed-in steers,
/// a pending plan or PR, a correction waiting for "keep", the decisions note:
/// a fresh conversation must not answer the old one's question.
fn fresh_start(session: &Session) {
    super::thread::forget(&session.thread);
    super::steer::clear();
    *session.plan.lock().unwrap_or_else(|e| e.into_inner()) = None;
    super::gitpr::drop_pr(session);
    super::recall::lock(&session.recall).drop_proposed();
    session.decisions.clear();
}

#[cfg(test)]
#[path = "inline_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "inlineclear_tests.rs"]
mod clear_tests;
