//! The words an agent is handed for a todo, built in one place so `r`, a
//! trailing `&` and the auto-run all say the same thing.
//!
//! The title alone loses the link back: the sync files a GitHub issue for
//! every `@project` todo, and a pull request that does not name it leaves
//! the issue open after the fix merges. Telling the agent the issue number
//! and asking for `Fixes #N` in the PR description lets the merge close it,
//! which the sync then ticks back onto the todo.
use super::item::TodoIssue;

/// The opening prompt for a todo. Without an issue (the sync is off, the
/// project is no GitHub checkout, `gh` failed) it is the title verbatim.
pub(crate) fn prompt(title: &str, issue: Option<&TodoIssue>) -> String {
    let Some(i) = issue.filter(|i| i.number > 0) else {
        return title.to_string();
    };
    let n = i.number;
    format!(
        "{title}\n\nThis is GitHub issue #{n} in {} ({}). When the fix is done, open a pull \
         request whose description includes `Fixes #{n}`, so merging it closes the issue.",
        i.repo, i.url
    )
}

#[cfg(test)]
#[path = "runprompt_tests.rs"]
mod tests;
