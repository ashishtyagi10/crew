//! Whether a task's last reply ANSWERED it, read off the events the pane gets.
//!
//! A model that dies after a tool ran does not fail its task: the relay keeps what the agent had
//! written as the reply and the construct returns `Ok`. So the receipt of an edit nobody finished
//! was headed `task #3: 1 file changed`, word for word a finished turn's, while `crew exec`
//! called the same run a failure. Both ask here now.
use std::cell::Cell;

use crate::PluginEvent;

/// How the card of a swarm worker whose model failed opens (`swarmmsg`); the reason follows.
pub(super) const WORKER_FAILED: &str = "\u{2717} failed: ";

/// Whether `text` stands where an answer should and is none: an agent's call that failed
/// (`[error] …`) or a thread cut at a limit (`[stopped] …`), both the relay's words
/// (`relay::hop_text`), a swarm worker that failed, what an agent had written when its turn was cut
/// (`cut_short`), or a reply the token ceiling cut before a word, from a call no harness ran (a
/// swarm's closing answer).
pub fn unanswered(text: &str) -> bool {
    text.starts_with("[error] ")
        || text.starts_with("[stopped] ")
        || text.starts_with(WORKER_FAILED)
        || super::toolround::cut_short(text)
        || crew_hive::provider::cutoff::unsaid(text)
}

/// How the last reply of a running task stands. The last one decides: a revision or a peer that
/// answers after a cut reply has finished the task (a swarm's closing answer after a worker
/// failed too: it names what is missing), and one that is cut after a whole reply has not.
#[derive(Default)]
pub(crate) struct LastReply(Cell<bool>);

impl LastReply {
    /// Take in one event. Smith's own notes are not replies, and neither is one sub-agent's card
    /// in a larger turn (`metatag::SUB`): a fan is nothing but those, and a swarm nobody merged
    /// ends on one worker's, so both say how they stand themselves (`wholeanswer`).
    pub(crate) fn hear(&self, ev: &PluginEvent) {
        match ev {
            PluginEvent::Message {
                sender, text, meta, ..
            } if sender != "agent smith" && !crate::metatag::has(meta, crate::metatag::SUB) => {
                self.0.set(unanswered(text));
            }
            PluginEvent::Answer { whole, .. } => self.0.set(!whole),
            _ => {}
        }
    }

    /// What heads the task's receipt (`receipt::headline`): `ending`, the task's own error or
    /// stop, else `failed` when its last reply was no answer. For the receipt alone: that reply
    /// says why in its own card, so a `✗` line would be a second telling.
    pub(crate) fn heads<'a>(&self, ending: Option<&'a str>) -> Option<&'a str> {
        ending.or(self.0.get().then_some("failed"))
    }
}

/// Run `work`, handing its events on to `emit`, and fail it when its last reply was no answer. For
/// a run whose caller only gets a `Result` (the repair pass): a model that died in the middle of
/// it is an `Ok` too.
pub(crate) fn answered(
    emit: &mut dyn FnMut(PluginEvent) -> anyhow::Result<()>,
    work: impl FnOnce(&mut dyn FnMut(PluginEvent) -> anyhow::Result<()>) -> anyhow::Result<()>,
) -> anyhow::Result<()> {
    let last = LastReply::default();
    work(&mut |ev| {
        last.hear(&ev);
        emit(ev)
    })?;
    anyhow::ensure!(last.heads(None).is_none(), "it ended with no answer");
    Ok(())
}

#[cfg(test)]
#[path = "turnend_tests.rs"]
mod tests;
