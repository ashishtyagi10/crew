//! Fork, app side: open the pane `chatfork` prepared a conversation for.
use crate::app::CrewApp;
use crate::chatfork::Fork;
use crate::pane::PaneContent;

/// Marks the new pane's broker as a fork, so it leaves the project's session
/// log to the pane still writing it (`broker::forkseed`).
pub(crate) const FORK_ENV: &str = "CREW_FORK_PANE";

impl CrewApp {
    /// A fork of pane `from`: a new agent smith pane beside it (it joins the
    /// tab on screen like any new pane). It carries no routing label: `"crew"`
    /// is how `/model`, focus and session save find THE agent smith pane, and
    /// a second pane answering to it would take those over — so a restart
    /// does not reopen a fork.
    pub(crate) fn fork_chat_pane(&mut self, seed: Fork, from: usize) {
        let src = self
            .panes
            .get(from)
            .and_then(|p| p.name.clone())
            .unwrap_or_else(|| "agent smith".into());
        // A fork of a fork is still "· fork", not "· fork · fork".
        let src = src.trim_end_matches(" \u{b7} fork").to_string();
        // It starts in the mode its source is in: a fork of an "ask first" pane must not run
        // on auto (the configured default is what a NEW pane gets).
        let mode = match self.panes.get(from).map(|p| &p.content) {
            Some(PaneContent::Chat(c)) => Some(c.approval_mode),
            _ => None,
        };
        let before = self.panes.len();
        self.spawn_plugin_pane(
            &Self::crew_broker_cmd(),
            &["--broker-plugin".to_string()],
            (Some(format!("{src} \u{b7} fork")), None),
            &[(FORK_ENV.to_string(), "1".to_string())],
        );
        if self.panes.len() == before {
            return; // the spawn said why
        }
        if let Some(PaneContent::Chat(c)) = self.panes.last_mut().map(|p| &mut p.content) {
            if let Some(mode) = mode {
                c.start_in(mode);
            }
            c.adopt_fork(seed, &src);
        }
    }
}
