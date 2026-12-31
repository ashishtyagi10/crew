//! Events for a document window: the same keys the viewer pane answers, plus
//! the three a window has that a tile does not — resize, close, and redraw.
use winit::event::{MouseScrollDelta, WindowEvent};
use winit::event_loop::ActiveEventLoop;
use winit::window::WindowId;

use super::keys::edit_key;
use crate::app::CrewApp;
use crate::viewpane::EditDone;
use crate::viewpane::ViewAction;

impl CrewApp {
    /// Open `path` in a window of its own. Returns whether one appeared.
    pub(crate) fn open_doc_window(&mut self, event_loop: &ActiveEventLoop, path: &str) -> bool {
        let resolved = crate::pathexpand::expand_path(&self.cwd, path);
        if !resolved.is_file() {
            self.set_status(format!("view: not a file: {path}"));
            return false;
        }
        // Already open in a window: raise that one rather than stacking a
        // second copy of the same document on top of it.
        if let Some(d) = self.docs.iter().find(|d| d.view.path == resolved) {
            d.window.focus_window();
            return true;
        }
        let size = self.config.font_size;
        match super::DocWindow::open(event_loop, resolved, size) {
            Some(d) => {
                d.window.request_redraw();
                self.docs.push(d);
                true
            }
            None => {
                self.set_status("could not open a window for it");
                false
            }
        }
    }

    /// Ask for `path` in a window of its own, on the next tick. The file is
    /// checked HERE so a typo answers in the status bar where it was typed,
    /// rather than silently doing nothing a tick later.
    pub(crate) fn queue_doc_window(&mut self, path: &str) {
        let resolved = crate::pathexpand::expand_path(&self.cwd, path);
        match resolved.is_file() {
            true => self.pending_docs.push(resolved),
            false => self.set_status(format!("doc: not a file: {path}")),
        }
    }

    /// Whether `id` belongs to a document window (and so the main window's
    /// event path must not see this event at all).
    pub(crate) fn is_doc_window(&self, id: WindowId) -> bool {
        self.docs.iter().any(|d| d.id() == id)
    }

    /// Handle one event for the document window `id`.
    pub(crate) fn doc_window_event(&mut self, id: WindowId, event: WindowEvent) {
        // A document window keeps its own modifier state: it is a separate
        // surface, and the grid's `ModifiersChanged` never reaches it.
        if let WindowEvent::ModifiersChanged(m) = &event {
            if let Some(d) = self.docs.iter_mut().find(|d| d.id() == id) {
                d.mods = m.state();
            }
            return;
        }
        let Some(i) = self.docs.iter().position(|d| d.id() == id) else {
            return;
        };
        let mut close = false;
        let mut save = false;
        let mut reread = false;
        let mut copy: Option<String> = None;
        let mut refused = false;
        let mut paste = false;
        let mut claimed = false;
        let mut edit: Option<std::path::PathBuf> = None;
        let mut external: Option<std::path::PathBuf> = None;
        let mods = self.docs[i].mods;
        {
            let d = &mut self.docs[i];
            match event {
                WindowEvent::CloseRequested => close = true,
                WindowEvent::Resized(size) => {
                    d.renderer.resize(size.width, size.height);
                    d.refit();
                    d.window.request_redraw();
                }
                WindowEvent::ScaleFactorChanged { .. } => {
                    let (w, h) = (d.window.inner_size().width, d.window.inner_size().height);
                    d.renderer.resize(w, h);
                    d.refit();
                    d.window.request_redraw();
                }
                WindowEvent::RedrawRequested => d.draw(),
                WindowEvent::CursorMoved { position, .. } => {
                    d.pointer = (position.x as f32, position.y as f32);
                    let at = d.cell_near(d.pointer);
                    if d.mouse.moved(&mut d.view, at, d.grid.cols) {
                        d.window.request_redraw();
                    }
                }
                WindowEvent::MouseInput {
                    state: winit::event::ElementState::Pressed,
                    button: winit::event::MouseButton::Left,
                    ..
                } => {
                    // A click means "put the cursor here": the pointer's
                    // pixels, over the frame's one-cell ring, in cells.
                    // Shift carries the selection to it (see `mouse`).
                    if let Some(at) = d.cell_at(d.pointer) {
                        let shift = mods.shift_key();
                        d.mouse.press(&mut d.view, at, shift, d.grid.cols);
                        d.window.request_redraw();
                    }
                }
                WindowEvent::MouseInput {
                    state: winit::event::ElementState::Released,
                    button: winit::event::MouseButton::Left,
                    ..
                } => {
                    d.mouse.release(&mut d.view, d.grid.cols, d.grid.rows);
                    d.window.request_redraw();
                }
                WindowEvent::Focused(false) => {
                    d.mouse.release(&mut d.view, d.grid.cols, d.grid.rows);
                    d.window.request_redraw();
                }
                WindowEvent::MouseWheel { delta, .. } => {
                    // A document scrolls by lines whichever way the mouse
                    // reports; a trackpad's pixel delta is divided by the cell
                    // height, exactly as the pane path does it.
                    let lines = match delta {
                        MouseScrollDelta::LineDelta(_, y) => y,
                        MouseScrollDelta::PixelDelta(p) => {
                            p.y as f32 / d.renderer.cell_size().1.max(1.0)
                        }
                    };
                    d.view.scroll_wheel(d.grid.cols, d.grid.rows, lines as i32);
                    d.window.request_redraw();
                }
                WindowEvent::KeyboardInput { event: k, .. } => {
                    let (cols, rows) = (d.grid.cols, d.grid.rows);
                    d.hint = None;
                    // An open URL field has the keys first: it is a field, and
                    // Esc closing the window out from under one would be the
                    // one keystroke that loses what was typed.
                    if d.link_field_key(&k.logical_key, k.state.is_pressed(), cols, rows) {
                        return;
                    }
                    // While there is a caret this window is an EDITOR, and
                    // the keys mean what they mean in one: the arrows move
                    // the cursor rather than scrolling, and a letter is a
                    // letter rather than a viewer command.
                    if d.view.caret.is_some() {
                        if let Some(e) = edit_key(&k, mods, rows) {
                            if e.changes_text() {
                                d.warned = false;
                            }
                            match d.view.apply_edit(e, cols, rows) {
                                EditDone::Save => save = true,
                                EditDone::Reload => reread = true,
                                EditDone::Copy(text) => copy = Some(text),
                                EditDone::Paste => paste = true,
                                EditDone::Refused => refused = true,
                                EditDone::Link => d.open_link_field(cols, rows),
                                EditDone::Drawn => {}
                            }
                            // Claimed: an editing key never also reaches the viewer's own
                            // letters (`s` would toggle the source, `r` re-read).
                            d.window.request_redraw();
                            claimed = true;
                        }
                    }
                    let action = match claimed {
                        true => None,
                        false => d.view.on_key(&k, cols, rows, false),
                    };
                    match action {
                        Some(ViewAction::Close) => close = true,
                        Some(ViewAction::Edit(p)) => edit = Some(p),
                        Some(ViewAction::OpenExternal(p)) => external = Some(p),
                        // Already in a window; `w` there is a no-op rather
                        // than a second copy of the same document.
                        Some(
                            ViewAction::Reload
                            | ViewAction::PopOut(_)
                            | ViewAction::Editing
                            | ViewAction::NoEdit(_),
                        )
                        | None => {}
                    }
                    d.window.request_redraw();
                }
                _ => {}
            }
        }
        if paste {
            // The clipboard is read HERE rather than in the match above: it
            // is a system call, and the pane is borrowed there.
            let text = crate::sysclip::text();
            let d = &mut self.docs[i];
            if let Some(text) = text {
                let (cols, rows) = (d.grid.cols, d.grid.rows);
                d.view.insert(&text, cols, rows);
                d.window.request_redraw();
            }
        }
        if refused {
            self.set_status("select inside one paragraph to make it bold or italic");
        }
        if let Some(text) = copy {
            self.copy_text(text);
        }
        if save {
            self.save_doc(i);
        }
        if reread {
            self.reread_doc(i);
        }
        if close {
            // Esc on a document with unsaved edits asks once rather than
            // throwing the typing away: the second press closes it.
            let d = &mut self.docs[i];
            match d.view.dirty && !d.warned {
                true => {
                    d.warned = true;
                    self.set_status(crate::chordglyph::shown_ctrl(
                        "unsaved changes — Cmd+S to save, Esc again to discard",
                    ));
                    self.docs[i].window.request_redraw();
                }
                false => {
                    self.docs.remove(i);
                }
            }
        }
        // `$EDITOR` and the OS opener both belong to the app, not to the
        // window: an editor spawns a terminal pane in the grid, which is
        // where a shell lives.
        if let Some(p) = edit {
            self.edit_in_pane(&p.to_string_lossy());
        }
        if let Some(p) = external {
            let _ = open::that_detached(&p);
        }
    }

    /// Open the windows asked for since the last tick. Called from
    /// `about_to_wait`, which is the callback that holds the active event
    /// loop — the one thing a window cannot be created without.
    pub(crate) fn open_pending_docs(&mut self, event_loop: &ActiveEventLoop) {
        for path in std::mem::take(&mut self.pending_docs) {
            self.open_doc_window(event_loop, &path.to_string_lossy());
        }
    }

    /// Step every document window's pending load. Returns whether one landed.
    pub(crate) fn poll_doc_windows(&mut self) -> bool {
        let mut any = false;
        for d in self.docs.iter_mut() {
            if d.poll() {
                d.refit();
                d.window.request_redraw();
                any = true;
            }
        }
        any
    }
}
