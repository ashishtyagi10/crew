//! A shell on another machine says so in its legend: `build-box: app · cargo`.
//!
//! OSC 7 has always carried the host (`file://<host>/<dir>`); crew read the directory and
//! dropped the rest, so a pane ssh'd into a server looked exactly like one on this Mac — the
//! folder names are often the same. The legend now leads with the host whenever it is not this
//! machine. A local shell reports this machine's own name, `localhost` or nothing: no badge.
//!
//! The host is text a program wrote, so it is cleaned as a record's message is
//! ([`crate::panerecord::shown`]: no control, bidi or zero-width characters) and capped.
use crate::pane::{dir_label, Pane, TermPane};

/// The most of a host name the legend gives up its columns to.
pub(crate) const MAX: usize = 24;

/// `host` as the legend's badge, or `None` when it names this machine or nothing. The machine
/// is matched on its first label, in any case: prompts report it short (`%m`, `hostname -s`)
/// or whole (`$HOST`: `mbp.local`, or the full name a company network hands out), while
/// `local` comes from the system in whichever form it keeps.
pub(crate) fn remote_of(host: &str, local: &str) -> Option<String> {
    let clean: String = crate::panerecord::shown(host)
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect();
    let plain = |h: &str| h.split('.').next().unwrap_or(h).to_ascii_lowercase();
    if clean.is_empty() || clean.eq_ignore_ascii_case("localhost") || plain(&clean) == plain(local)
    {
        return None;
    }
    Some(match clean.chars().count() > MAX {
        true => clean.chars().take(MAX - 1).chain(['\u{2026}']).collect(),
        false => clean,
    })
}

/// This machine's name, read once.
fn local() -> &'static str {
    static LOCAL: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    LOCAL.get_or_init(|| sysinfo::System::host_name().unwrap_or_default())
}

/// A terminal's legend: the folder, plus the foreground command when one is running
/// (`crew · claude`), led by the host when the shell is on another machine. The folder wins
/// over an OSC title.
pub(crate) fn term_title(p: &Pane, t: &TermPane) -> String {
    let dir = p.dir.as_deref().and_then(dir_label);
    let base = match (dir, t.cmd.as_deref()) {
        (Some(dir), Some(cmd)) => format!("{dir} \u{b7} {cmd}"),
        (Some(dir), None) => dir,
        (None, Some(cmd)) => cmd.to_string(),
        (None, None) => match t.pty.title() {
            ti if ti.is_empty() => "shell".into(),
            ti => ti,
        },
    };
    match t.pty.host().and_then(|h| remote_of(h, local())) {
        Some(host) => format!("{host}: {base}"),
        None => base,
    }
}

#[cfg(test)]
#[path = "panehost_tests.rs"]
mod tests;
