//! The words of a notification a program asked for (OSC 9, 777 or 99).
//!
//! One function, shared by the poll loop and its test, so that a test can
//! prove every spelling lands in the same notification path.

/// Either spelling can leave one half empty; what reaches the message is
/// whichever half the program filled in, or `title: body` when both are.
pub(crate) fn text(head: &str, body: &str) -> String {
    match (head.trim().is_empty(), body.trim().is_empty()) {
        (false, false) => format!("{}: {}", head.trim(), body.trim()),
        (true, _) => body.trim().to_string(),
        (_, true) => head.trim().to_string(),
    }
}

/// Whether to show it: an `o=unfocused` request is held back only while the
/// user is looking at that very pane (the window focused, `None` = not told
/// yet = focused, as everywhere else, and the pane the focused one).
pub(crate) fn wanted(only_unfocused: bool, pane_focused: bool, win_focus: Option<bool>) -> bool {
    !(only_unfocused && pane_focused && win_focus.unwrap_or(true))
}

#[cfg(test)]
#[path = "askednote_tests.rs"]
mod tests;
