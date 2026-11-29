//! Which adds in the todo pane start a run by themselves.
//!
//! Only the in-app composer decides this, at the moment a NEW row is
//! added. The store is never scanned: a backlog row, a Reminders import or
//! a `crew todo add` from another process must not run, or one agent
//! could file a todo that spawns the next agent without a human in the loop.
//! A trailing `&` still means "run this" and outranks the switch.

/// What Enter on a draft asks the app to do with the row it just wrote.
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub(crate) enum Add {
    /// Nothing: a plain todo.
    Nothing,
    /// Run it now, as `r` would (a `&` on an edit, or on a row with no project,
    /// so the usual "no @project" explanation still appears).
    Run,
    /// Queue it: it runs once its GitHub issue number is known.
    Queue,
}

/// `is_new` is a row minted by this Enter (not an edit); `off` is
/// `/todo auto off`.
pub(crate) fn decide(is_new: bool, has_project: bool, amp: bool, off: bool) -> Add {
    match (is_new && has_project, amp) {
        (true, true) => Add::Queue,
        (true, false) if !off => Add::Queue,
        (_, true) => Add::Run,
        _ => Add::Nothing,
    }
}

#[cfg(test)]
#[path = "autoadd_tests.rs"]
mod tests;
