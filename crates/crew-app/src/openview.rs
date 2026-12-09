//! `/view <path>` (alias `/md`): opens a file in the file-viewer
//! pane (`viewpane::ViewPane`) — code, markdown, CSV, diffs, and more, one
//! rung per format. See `viewpane::detect` for the format ladder.
use crate::app::{CrewApp, FALLBACK_SIZE};
use crate::pane::{Pane, PaneContent};
use crate::spawn::PLACEHOLDER_RECT;

impl CrewApp {
    /// Open `path` in the viewer, focused, in a tab of its own: a file is
    /// read over the whole window, and the panes it was opened from are one
    /// tab away, exactly as they were. Closing it comes back to them.
    pub(crate) fn open_view(&mut self, path: &str) {
        self.open_view_in(path, true, true);
    }

    /// The same viewer in the tab on screen — a restore puts a saved viewer
    /// back in the tab it was in, not a new one.
    pub(crate) fn open_view_here(&mut self, path: &str) {
        self.open_view_in(path, false, true);
    }

    /// [`Self::open_view`] for a file the user picked (Cmd+P, Enter in Far): ready to type in.
    pub(crate) fn open_to_edit(&mut self, path: &str) {
        let before = self.panes.len();
        self.open_view(path);
        self.edit_on_load_since(before);
    }

    /// Mark the viewer opened since there were `before` panes as opened to edit.
    pub(crate) fn edit_on_load_since(&mut self, before: usize) {
        if self.panes.len() > before {
            if let Some(PaneContent::View(v)) = self.panes.last_mut().map(|p| &mut p.content) {
                v.edit_on_load = true;
            }
        }
    }

    /// A saved viewer put back (session restore, undo-close), here and NOT
    /// noted as viewed: reopening the grid is not reading those files again,
    /// and noting each would reorder the recent list into pane order.
    pub(crate) fn reopen_view(&mut self, path: &str) {
        self.open_view_in(path, false, false);
    }

    /// Open `path` in the viewer, focused (a viewer is zoomed by kind). An
    /// empty path is a usage hint; a path that does not resolve to a file
    /// reports why in the status bar rather than opening an empty pane.
    ///
    /// On the winit thread this makes the `is_file` check (as
    /// `clickopen::open_path_token` does) and, when `note`, the recent list's
    /// canonicalize (plus its one read of the list, the first time). The
    /// list's write and every byte of the file go to workers
    /// (`viewrecent::save`, `viewpane::load`).
    fn open_view_in(&mut self, path: &str, own_tab: bool, note: bool) {
        let path = path.trim();
        if path.is_empty() {
            self.set_status("usage: /view <path>");
            return;
        }
        let resolved = crate::pathexpand::expand_path(&self.cwd, path);
        if !resolved.is_file() {
            self.set_status(format!("view: not a file: {path}"));
            return;
        }
        if own_tab {
            self.own_tab();
        }
        let grid = self
            .renderer
            .as_ref()
            .map(Self::current_grid)
            .unwrap_or(FALLBACK_SIZE);
        self.panes.push(Pane {
            glide: crate::glide::Glide::default(),
            content: PaneContent::View(if note {
                crate::viewrecent::open(resolved)
            } else {
                crate::viewpane::ViewPane::open(resolved)
            }),
            grid,
            rect: PLACEHOLDER_RECT,
            label: None,
            name: None,
            dir: None,
            activity: false,
            bell: false,
            hidden: false,
            attention: None,
            born_ms: crate::anim::now_ms(),
            uid: crate::paneaddr::next_uid(),
            zoom: None,
            tab: 0,
        });
        self.focus_new_pane();
        self.redraw();
    }

    /// Mark the viewer `open_view` just pushed as ephemeral (Fix 4): opened
    /// on a SYNTHETIC temp file rather than something the user asked to
    /// view, so `session_panes`/`had_restorable` should act as if it were
    /// never there. Shared by `spawn_about_pane` and
    /// `askbar::absorb_explain_result`, the only two callers that write a
    /// temp file before handing it to `open_view`.
    ///
    /// `before` is `self.panes.len()` captured right before the `open_view`
    /// call: `open_view` can fail without pushing a pane (a race between the
    /// write and its own `is_file` check, astronomically unlikely but not
    /// impossible), and without this guard that would mark whatever pane
    /// happened to be LAST — a real, user-opened viewer — ephemeral instead.
    /// Ask the viewer that was just opened to land on line `n` once its text
    /// arrives. No-op when the last pane is not a viewer — `open_view`
    /// refuses non-files, and a refused open must not scroll something else.
    pub(crate) fn goto_last_view(&mut self, n: usize) {
        if let Some(PaneContent::View(v)) = self.panes.last_mut().map(|p| &mut p.content) {
            v.goto = Some(n);
        }
    }

    /// Name the viewer that was just opened, so its card's legend reads as
    /// what it IS rather than as the temp file it happens to live in.
    /// `/out`, `/diff` and `/about` all hand the viewer a generated path;
    /// without this the legend is `crew-out-3-cargo.log`.
    pub(crate) fn name_last_view(&mut self, name: &str) {
        if let Some(p) = self.panes.last_mut() {
            if matches!(p.content, PaneContent::View(_)) {
                p.name = Some(name.to_string());
            }
        }
    }

    pub(crate) fn mark_last_view_ephemeral(&mut self, before: usize) {
        if self.panes.len() <= before {
            return;
        }
        if let Some(Pane {
            content: PaneContent::View(v),
            ..
        }) = self.panes.last_mut()
        {
            v.ephemeral = true;
            crate::viewrecent::forget(&v.path); // not a file anybody chose
        }
    }
}

#[path = "openabout.rs"]
mod about;

#[cfg(test)]
#[path = "openview_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "viewpane/open_tests.rs"]
mod open_tests;

impl CrewApp {
    /// `/log` — this session's full activity trail in the file viewer (the
    /// sidebar LOG shows only a 5-line tail). `r` in the viewer re-reads,
    /// so it doubles as a poor man's tail -f.
    /// `/blame` — ask who last touched each line of the file in the focused
    /// viewer, or put the column away again.
    ///
    /// A toggle rather than a mode: the gutter is the answer to a question
    /// that was asked, and a permanent blame column is a permanent third of
    /// the pane spent on history nobody is currently reading. Asking again
    /// while it is showing turns it off; asking while it is *loading* is
    /// ignored, since the read is already on its way.
    pub(crate) fn blame_command(&mut self) {
        use crate::viewpane::blamejob::Blame;
        let Some(crate::pane::PaneContent::View(v)) =
            self.panes.get_mut(self.focused).map(|p| &mut p.content)
        else {
            self.set_status("blame: open a file with /view first");
            return;
        };
        match &v.blame {
            Blame::Loading(_) => self.set_status("still reading the blame\u{2026}"),
            Blame::On(_) => {
                v.blame = Blame::Off;
                v.cache.replace(None);
                self.set_status("blame off");
            }
            Blame::Off => {
                let path = v.path.clone();
                v.blame = Blame::start(path);
                self.set_status("reading the blame\u{2026}");
            }
        }
        self.redraw();
    }

    pub(crate) fn open_log(&mut self) {
        match crate::activitylog::path().filter(|p| p.is_file()) {
            Some(p) => self.open_view(&p.to_string_lossy()),
            None => self.set_status("no activity logged yet this session"),
        }
    }
}
