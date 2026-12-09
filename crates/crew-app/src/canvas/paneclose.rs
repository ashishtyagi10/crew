//! `crew pane close` and `crew pane focus`: the two acts that reach past one
//! window. Close finds every pane it was given before closing any (closing
//! shifts positions), and focus may have to bring another window forward.
use crate::ipc_types::Reply;
use crate::pane::PaneContent;

use super::Crew;

impl Crew {
    /// Close `first` and every pane `also` names: all or none. No busy
    /// confirm, unlike Cmd+W (a script asked for it); unsaved edits in a
    /// viewer refuse the whole close, since a second close would drop them.
    pub(super) fn serve_close(&mut self, first: Option<&str>, also: &[String]) -> Reply {
        let mut found: Vec<(usize, u32)> = Vec::new();
        for addr in std::iter::once(first).chain(also.iter().map(|a| Some(a.as_str()))) {
            let (w, i) = match self.locate(addr) {
                Ok(hit) => hit,
                Err(no) => return no,
            };
            let p = &self.canvases[w].panes[i];
            if matches!(&p.content, PaneContent::View(v) if v.dirty) {
                let id = crate::paneaddr::format(p.uid);
                return Reply::Failed {
                    message: format!("{id} has unsaved changes: save or close it in crew"),
                };
            }
            if !found.iter().any(|&(_, u)| u == p.uid) {
                found.push((w, p.uid));
            }
        }
        let mut kept = Vec::new();
        for &(w, uid) in &found {
            let c = &mut self.canvases[w];
            if let Some(i) = c.panes.iter().position(|p| p.uid == uid) {
                c.close_pane(i);
            }
            if c.panes.iter().any(|p| p.uid == uid) {
                kept.push(crate::paneaddr::format(uid));
            }
            c.redraw();
        }
        match kept.is_empty() {
            true => Reply::Done {
                pane: found
                    .iter()
                    .map(|&(_, u)| crate::paneaddr::format(u))
                    .collect::<Vec<_>>()
                    .join(" "),
            },
            false => Reply::Failed {
                message: format!("{} did not close", kept.join(" ")),
            },
        }
    }

    /// Bring `addr`'s pane forward: its window raised, its tab on, out of
    /// the nav if minimized, and the keyboard on it.
    pub(super) fn serve_focus(&mut self, addr: Option<&str>) -> Reply {
        let (w, i) = match self.locate(addr) {
            Ok(hit) => hit,
            Err(no) => return no,
        };
        self.active = w;
        let c = &mut self.canvases[w];
        c.focused = i;
        c.input.focused = false;
        c.reconcile_grid();
        if let Some(win) = &c.window {
            win.focus_window();
        }
        c.redraw();
        Reply::Done {
            pane: crate::paneaddr::format(c.panes[i].uid),
        }
    }
}

#[cfg(test)]
#[path = "paneclose_tests.rs"]
mod tests;
