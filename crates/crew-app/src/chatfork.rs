//! Fork: on the rewind list (Ctrl+B), `f` opens a NEW pane whose conversation
//! is this one's up to, not including, the highlighted message — that message
//! waiting in its composer to be edited and sent. Claude Code's `/branch` and
//! Codex's fork, as a key on a list that already exists rather than a command.
//!
//! This pane is not touched, and no file moves: both panes share the working
//! tree, which is why the new pane says so. Rewind cuts IN PLACE and puts
//! files back; a fork only copies the conversation.
//!
//! WHY the transcript slice and the turns come from ONE cut: the rewind
//! module's rule is that what the user reads and what the model remembers
//! must be the same conversation. `cut_index` is the very cut `rewind_done`
//! makes, and both the copied transcript and the seed turns are read off
//! `messages[..cut]`, so they cannot disagree about where the fork starts.
//!
//! The seed is rebuilt from the transcript, not read from this pane's broker:
//! that broker keeps six turns and forgets them on `/stop`, and a copy of its
//! thread would be a second source of truth. The new broker records the turns
//! through the thread's own `record`, so the same caps apply.
use crew_plugin::PluginCommand;

use crate::chat::ChatPane;
use crate::chatcard::{is_system_voice, is_tool_card};
use crate::chatkeys::ChatAction;
use crate::chatlayout::Message;
use crate::chatrewind::shown;

/// Turns sent to the new broker — more than its thread keeps (`thread::TURNS_MAX`), which trims.
const TURNS: usize = 8;
/// Chars of one side of a turn on the wire.
const SIDE: usize = 4000;

/// What a fork carries from the pane it was made in.
pub(crate) struct Fork {
    /// The transcript before the cut.
    pub messages: Vec<Message>,
    /// What the broker is told it said, oldest first: (asked, answered).
    pub turns: Vec<(String, String)>,
    /// The picked message, for the new composer.
    pub text: String,
}

fn copy(m: &Message) -> Message {
    Message {
        sender: m.sender.clone(),
        text: m.text.clone(),
        ts: m.ts.clone(),
        meta: m.meta.clone(),
        usage: m.usage,
        expanded: false,
    }
}

fn clip(s: &str) -> String {
    s.chars().take(SIDE).collect()
}

impl ChatPane {
    /// Where the user message stamped `ts` sits in the transcript, or `None`
    /// when it has been folded away. Shared by rewind and fork: the first
    /// message of a folded transcript is the fold marker's neighbour, and
    /// cutting at it would leave nothing to say what came before.
    pub(crate) fn cut_index(&self, ts: &str) -> Option<usize> {
        let at = self
            .messages
            .iter()
            .rposition(|x| x.sender == "user" && x.ts == ts);
        at.filter(|&i| i > 0 || self.folded == 0)
    }

    /// `f` on the list's row `sel`: the fork of the conversation before it.
    pub(crate) fn fork_pick(&mut self, sel: usize) -> Option<ChatAction> {
        self.rewind.sel = None;
        let m = self.rewind.picks().get(sel).map(|m| (*m).clone())?;
        let Some(cut) = self.cut_index(&m.ts) else {
            self.push_note("fork: that message has scrolled out of this pane".into());
            return None;
        };
        let before = &self.messages[..cut];
        Some(ChatAction::Fork(Box::new(Fork {
            messages: before.iter().map(copy).collect(),
            turns: self.turns_before(cut),
            text: m.text,
        })))
    }

    /// The exchanges in `messages[..cut]` that were tasks: a message of yours
    /// the broker started a task for, with what answered it before your next
    /// message (one reply as it is, several under their names, as the broker
    /// records a fan). A slash command answered inline is not a turn.
    fn turns_before(&self, cut: usize) -> Vec<(String, String)> {
        let msgs = &self.messages[..cut];
        let tasks: std::collections::HashSet<&str> = self
            .rewind
            .marks
            .iter()
            .filter(|m| m.task.is_some())
            .map(|m| m.ts.as_str())
            .collect();
        let mut turns = Vec::new();
        for (i, u) in msgs.iter().enumerate() {
            if u.sender != "user" || !tasks.contains(u.ts.as_str()) {
                continue;
            }
            let replies: Vec<&Message> = msgs[i + 1..]
                .iter()
                .take_while(|m| m.sender != "user")
                .filter(|m| !is_system_voice(&m.sender) && !is_tool_card(m)) // the answer, as the broker keeps it
                .filter(|m| !m.text.trim().is_empty())
                .collect();
            let answered = match replies.as_slice() {
                [] => continue,
                [one] => one.text.clone(),
                many => many
                    .iter()
                    .map(|m| format!("{}: {}", m.sender, m.text))
                    .collect::<Vec<_>>()
                    .join("\n\n"),
            };
            turns.push((clip(&u.text), clip(&answered)));
        }
        turns.drain(..turns.len().saturating_sub(TURNS));
        turns
    }

    /// This is the NEW pane: take the copied transcript, tell the broker what
    /// it remembers, put the message in the composer, and say what a fork is.
    /// `messages` is set directly, never through `push_capped`: that would
    /// make marks for messages whose task numbers belong to another broker.
    pub(crate) fn adopt_fork(&mut self, f: Fork, from: &str) {
        let note = format!(
            "forked from {from} before \u{201c}{}\u{201d} \u{2014} same files; this pane's replies start here",
            shown(&f.text)
        );
        let _ = self.plugin.send(&PluginCommand::Fork { turns: f.turns });
        self.messages = f.messages;
        self.input = f.text;
        self.caret_back = 0;
        self.push_note(note);
    }
}
