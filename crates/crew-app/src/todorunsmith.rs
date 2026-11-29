//! The smith rung of a todo run: see [`crate::todorun`].
use std::path::Path;

use crate::app::CrewApp;
use crate::todoauto::RunOutcome;

impl CrewApp {
    /// The smith rung: a fresh agent smith pane is started IN `dir` (the
    /// broker's working directory is the bar's, so the bar moves there,
    /// as `cd` would); an open idle one is told where to work in words,
    /// because a broker's directory is fixed at its spawn; a busy one is
    /// refused aloud (or, auto, retried by the queue).
    pub(crate) fn run_in_smith(&mut self, task: &str, dir: &Path, auto: bool) -> RunOutcome {
        let crew = self
            .panes
            .iter()
            .position(|p| p.label.as_deref() == Some("crew"));
        let text = match crew {
            Some(i) => {
                if let crate::pane::PaneContent::Chat(c) = &self.panes[i].content {
                    if c.is_busy() {
                        // The auto queue retries and says so once itself.
                        if !auto {
                            self.set_status_err("agent smith is busy — run with #claude, or wait");
                        }
                        return RunOutcome::Busy;
                    }
                }
                format!("in {}: {task}", dir.display())
            }
            None => {
                self.cwd = dir.to_path_buf();
                self.spawn_crew_pane();
                task.to_string()
            }
        };
        let i = self
            .panes
            .iter()
            .position(|p| p.label.as_deref() == Some("crew"));
        let Some(i) = i else {
            return RunOutcome::Dropped; // the spawn failed and said so in the status
        };
        if let crate::pane::PaneContent::Chat(c) = &mut self.panes[i].content {
            c.submit_command(text);
        }
        self.focused = i;
        self.input.focused = false;
        RunOutcome::Started
    }
}
