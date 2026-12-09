//! `crew pane send|keys|capture|…`: find the pane across every window, then
//! hand the act to its canvas ([`crate::panedo`]); close and focus are
//! the crew's own ([`super::paneclose`]).
use crate::ipc_types::Reply;
use crate::paneops::PaneAct;

use super::Crew;

impl Crew {
    /// Answer one `Request::Pane`.
    pub(super) fn serve_pane(&mut self, pane: Option<&str>, act: PaneAct) -> Reply {
        match act {
            PaneAct::Close { also } => return self.serve_close(pane, &also),
            PaneAct::Focus => return self.serve_focus(pane),
            _ => {}
        }
        match (self.locate(pane), act) {
            (Ok((w, i)), act) => self.canvases[w].pane_act(i, act),
            // With no pane named and none focused, a run opens in the
            // window last used.
            (Err(_), PaneAct::Run(spec)) if pane.is_none() => {
                let w = self.active.min(self.canvases.len().saturating_sub(1));
                match self.canvases.get_mut(w) {
                    Some(c) => c.pane_run(None, spec),
                    None => Reply::Failed {
                        message: "no window is open".into(),
                    },
                }
            }
            // A run pane that closed still has its code.
            (Err(no), PaneAct::Wait) => {
                let uid = pane.and_then(crate::paneaddr::parse);
                let kept = uid.and_then(|u| self.canvases.iter().find_map(|c| c.runs.get(u)));
                match (kept, uid) {
                    (Some(code), Some(u)) => Reply::Ended {
                        pane: crate::paneaddr::format(u),
                        code,
                    },
                    _ => no,
                }
            }
            (Err(no), _) => no,
        }
    }

    /// The one pane `addr` names, as `(window, pane)`. `None` is the focused
    /// pane of the window last used. A window prefix (`w1p0`) looks in that
    /// window only; anything else looks in every window, refusing an address
    /// that more than one pane answers to.
    pub(super) fn locate(&self, addr: Option<&str>) -> Result<(usize, usize), Reply> {
        let no = |message: String, candidates: Vec<String>| Reply::NoPane {
            message,
            candidates,
        };
        let Some(addr) = addr else {
            let c = self.canvases.get(self.active);
            return match c.filter(|c| c.focused < c.panes.len()) {
                Some(c) => Ok((self.active, c.focused)),
                None => Err(no("no pane is focused".into(), Vec::new())),
            };
        };
        let hits = match crate::askroute::split_window(addr) {
            (Some(w), rest) => match self.canvases.get(w) {
                Some(c) => crate::paneaddr::find_across(&[&c.panes], rest)
                    .into_iter()
                    .map(|(_, i)| (w, i))
                    .collect(),
                None => Vec::new(),
            },
            (None, _) => {
                let windows: Vec<&[crate::pane::Pane]> =
                    self.canvases.iter().map(|c| c.panes.as_slice()).collect();
                crate::paneaddr::find_across(&windows, addr)
            }
        };
        match hits.as_slice() {
            [] => Err(no(format!("no pane `{addr}`"), Vec::new())),
            [one] => Ok(*one),
            many => {
                let ids: Vec<String> = many
                    .iter()
                    .map(|&(w, i)| crate::paneaddr::format(self.canvases[w].panes[i].uid))
                    .collect();
                let message = format!("`{addr}` names {} panes; use an id", ids.len());
                Err(no(message, ids))
            }
        }
    }
}

#[cfg(test)]
#[path = "paneserve_tests.rs"]
pub(super) mod tests;

#[cfg(all(test, unix))]
#[path = "paneact_tests.rs"]
mod act_tests;

#[cfg(all(test, unix))]
#[path = "panerun_tests.rs"]
mod run_tests;

#[cfg(all(test, unix))]
#[path = "panels_tests.rs"]
mod ls_tests;

#[cfg(all(test, unix))]
#[path = "panerunplace_tests.rs"]
mod place_tests;

#[cfg(all(test, unix))]
#[path = "panerunstatus_tests.rs"]
mod run_status_tests;

#[cfg(test)]
#[path = "events_tests.rs"]
mod event_tests;
