//! Claude Code's permission dialogs, read from what it really draws
//! (captured live from 2.1.354, `testdata/autopilot/`):
//!
//! ```text
//! ─────────────────────────────
//!  Bash command
//!  Run the test suite            ← written by the agent: never read
//! ╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌
//!  cargo test --quiet            ← what would run; `│ ` leads several rows
//! ╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌
//!
//!  Do you want to proceed?
//! ```
//!
//! The agent chooses the description and the command's text, so either may be
//! written to look like the dialog around it. Only the exact shape is read;
//! one rule or row too many and the dialog is unreadable.

/// Which dialog is up, and what it would allow; `None` inside is a dialog
/// that cannot be read for sure.
pub(crate) enum Dialog {
    Command(Option<String>),
    Edit(Option<String>),
}

/// The dialog on `rows` (the whole screen), if it is one read here.
pub(crate) fn read(rows: &[String], cols: u16) -> Option<Dialog> {
    let rows: Vec<&str> = rows.iter().map(|r| r.trim()).collect();
    let top = rows.iter().rposition(|r| is_rule(r, '─'))?;
    let (heading, body) = rows[top + 1..].split_first()?;
    let is = |w: &str| *heading == w || heading.starts_with(&format!("{w} · "));
    // A row that nearly fills the pane may have been cut or wrapped.
    let fits = |s: &str| s.chars().count() + 4 < cols as usize && !s.contains('…');
    if is("Bash command") {
        return Some(Dialog::Command(command(body, fits)));
    }
    let edit = ["Edit file", "Create file", "Overwrite file"];
    (edit.iter().any(|w| is(w))).then(|| Dialog::Edit(edited(body, fits)))
}

/// A row that is all `c`, long enough to be a dialog's rule.
fn is_rule(row: &str, c: char) -> bool {
    row.chars().count() >= 20 && row.chars().all(|x| x == c)
}

fn command(body: &[&str], fits: impl Fn(&str) -> bool) -> Option<String> {
    let rules: Vec<usize> = (0..body.len()).filter(|&i| is_rule(body[i], '╌')).collect();
    let &[from, to] = rules.as_slice() else {
        return None;
    };
    // A note between the rule and the question ("Runs in …") changes what
    // the command means.
    if body[to + 1..].iter().find(|r| !r.is_empty()) != Some(&"Do you want to proceed?") {
        return None;
    }
    let cmd = &body[from + 1..to];
    if !cmd.iter().all(|r| fits(r)) {
        return None;
    }
    if let [one] = cmd {
        return (!one.is_empty() && !one.starts_with('│')).then(|| one.to_string());
    }
    // A second space after the bar is a long line wrapped at a space (or an
    // indented one): where the line ends is not on screen.
    let lines = cmd.iter().map(|r| {
        let line = r.strip_prefix('│')?;
        let line = line.strip_prefix(' ').unwrap_or(line);
        (!line.starts_with(' ')).then_some(line)
    });
    let lines: Option<Vec<&str>> = lines.collect();
    lines.filter(|l| !l.is_empty()).map(|l| l.join("\n"))
}

/// The path on the row under the heading: the question names only the
/// file's base name, and `~/.zshrc` would read as `.zshrc`.
fn edited(body: &[&str], fits: impl Fn(&str) -> bool) -> Option<String> {
    const LEADS: &[&str] = &[
        "Do you want to make this edit to ",
        "Do you want to create ",
        "Do you want to overwrite ",
    ];
    let path = *body.first()?;
    let last = body.iter().rposition(|r| is_rule(r, '╌'))?;
    let question = body[last + 1..].iter().find(|r| !r.is_empty())?;
    let name = LEADS.iter().find_map(|l| question.strip_prefix(l))?;
    let name = name.strip_suffix('?')?;
    let base = path.rsplit('/').next()?;
    (!name.is_empty() && base == name && fits(path)).then(|| path.to_string())
}

#[cfg(test)]
#[path = "autopilotdialog_tests.rs"]
mod tests;
