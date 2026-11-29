//! A new `@project` todo runs itself: the half that owns panes.
//!
//! The in-app composer queues the row ([`CrewApp::queue_todo_run`]); the
//! poll tick, which already wakes the event loop every `POLL_MS`, drains
//! the queue ([`CrewApp::tick_todo_auto`]) so nothing needs its own timer.
//! The queue lives in memory on the app and is never rebuilt from the store:
//! a restart forgets it, which is the point — see [`crate::todopane::autoadd`].
use std::collections::BTreeSet;

use crate::app::CrewApp;
use crate::applog::LogLevel;
use crate::todoauto::{self, Facts, Ready};
use crate::todopane::item::TodoItem;
use crate::todopane::store;

/// Whether `me`'s project has a run still at work: some other row of the
/// same project (names compare without case, as the resolver does) whose
/// run pane is among the `busy` labels.
pub(crate) fn project_busy(items: &[TodoItem], me: &TodoItem, busy: &BTreeSet<String>) -> bool {
    let Some(p) = me.project.as_deref() else {
        return false;
    };
    items.iter().any(|o| {
        o.id != me.id
            && o.project
                .as_deref()
                .is_some_and(|q| q.eq_ignore_ascii_case(p))
            && o.run.as_ref().is_some_and(|r| busy.contains(&r.pane))
    })
}

impl CrewApp {
    /// Queue row `id`, to run once its issue number is known.
    pub(crate) fn queue_todo_run(&mut self, id: u64) {
        if !self.todo_auto.iter().any(|&(i, _)| i == id) {
            self.todo_auto.push((id, crate::chattime::unix_now_ms()));
        }
    }

    /// Run whatever is ready, one row per project per tick. Returns whether
    /// anything started (a repaint is due). Idle, it costs one length check.
    pub(crate) fn tick_todo_auto(&mut self) -> bool {
        if self.todo_auto.is_empty() {
            return false;
        }
        let now = crate::chattime::unix_now_ms();
        let items = store::snapshot();
        let sync_off = crate::ghissues::is_off();
        let busy = self.busy_labels();
        let mut started: Vec<String> = Vec::new();
        let mut keep = Vec::new();
        for (id, since) in std::mem::take(&mut self.todo_auto) {
            let it = items.iter().find(|it| it.id == id);
            let project = it.and_then(|it| it.project.clone());
            let held = started.iter().any(|s| {
                project
                    .as_deref()
                    .is_some_and(|p| s.eq_ignore_ascii_case(p))
            });
            let facts = Facts {
                runnable: it.is_some_and(|it| !it.done) && project.is_some(),
                has_issue: it.is_some_and(|it| it.issue.is_some()),
                sync_off,
                waited_ms: now.saturating_sub(since),
                project_busy: held || it.is_some_and(|it| project_busy(&items, it, &busy)),
            };
            match todoauto::ready(&facts) {
                Ready::Drop => {}
                Ready::Wait => keep.push((id, since)),
                Ready::Run => {
                    started.extend(project);
                    self.run_todo_quietly(id);
                }
            }
        }
        self.todo_auto = keep;
        !started.is_empty()
    }

    /// A run nobody asked for in words must not steal the keyboard: the user
    /// is typing the next todo. The pane opens and the focus goes back.
    fn run_todo_quietly(&mut self, id: u64) {
        let (focused, bar) = (self.focused, self.input.focused);
        self.run_todo_as(id, true);
        if focused < self.panes.len() {
            self.focused = focused;
            self.input.focused = bar;
        }
    }

    /// The auto path met a project crew cannot place. It does not ask, since
    /// the user may be anywhere: it says how to bind it and lets the row go.
    pub(crate) fn auto_run_needs_dir(&mut self, project: &str) {
        let line = format!(
            "@{project} \u{b7} no directory, so it did not auto-run \u{b7} /todo project {project} <dir>, then r on the row"
        );
        self.log_line(LogLevel::Info, &line);
        self.set_status(line);
    }

    /// `/todo auto [on|off]`: the switch, kept.
    pub(crate) fn todo_auto_command(&mut self, on: bool) {
        todoauto::set_off(!on);
        self.set_status(if on {
            "todo auto-run: a new @project todo starts an agent once its issue is filed"
        } else {
            "todo auto-run: off \u{b7} a trailing & or r still runs a todo"
        });
    }
}

#[cfg(test)]
#[path = "todoautorun_tests.rs"]
mod tests;
