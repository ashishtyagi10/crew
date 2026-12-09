//! `crew pane label`: what a label may be, and setting one.
//!
//! A label is an address ([`crate::paneaddr::find_across`]), so one that is
//! spelled like another kind of address is refused: `pane:3` could never be
//! reached by its label (the uid wins), and `p0` or `w1p0` would quietly take
//! over a position that scripts use.
use crate::app::CrewApp;
use crate::ipc_types::Reply;

/// The longest label, in characters.
pub(crate) const MAX: usize = 64;

/// Whether `text` may be a label (`None`, taking it off, always may).
pub(crate) fn check(text: Option<&str>) -> Result<(), String> {
    let Some(t) = text else {
        return Ok(());
    };
    if t.trim().is_empty() {
        return Err("a label needs some text".into());
    }
    if t.chars().any(char::is_control) {
        return Err("a label cannot hold control characters".into());
    }
    if t.chars().count() > MAX {
        return Err(format!("a label is at most {MAX} characters"));
    }
    if address_like(t) {
        return Err(format!(
            "`{t}` is spelled like a pane address (pane:N, pN, wNpN)"
        ));
    }
    Ok(())
}

/// `pane:N`, `pN` or `wNpN`, any case: what [`crate::paneaddr`] reads as
/// something other than a label.
fn address_like(t: &str) -> bool {
    let low = t.to_ascii_lowercase();
    if crate::paneaddr::parse(&low).is_some() {
        return true;
    }
    let (_, rest) = crate::askroute::split_window(&low);
    rest.strip_prefix('p')
        .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
}

impl CrewApp {
    /// Set pane `i`'s label. Its `/name`, when it has one, still titles it.
    pub(crate) fn pane_label(&mut self, i: usize, text: Option<String>) -> Reply {
        if let Err(message) = check(text.as_deref()) {
            return Reply::Failed { message };
        }
        let Some(p) = self.panes.get_mut(i) else {
            return Reply::Failed {
                message: "the pane closed".into(),
            };
        };
        p.label = text;
        let pane = crate::paneaddr::format(p.uid);
        self.redraw();
        Reply::Done { pane }
    }
}

#[cfg(test)]
#[path = "panelabel_tests.rs"]
mod tests;
