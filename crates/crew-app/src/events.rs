//! Window-event dispatch: mouse focus/zoom/paste/scroll, keyboard forwarding,
//! resize, scale changes, and redraw — split out of the `ApplicationHandler`
//! impl so each surface stays small.

use winit::event::{ElementState, MouseButton, WindowEvent};
use winit::event_loop::ActiveEventLoop;
use winit::keyboard::ModifiersState;

use crate::app::CrewApp;

/// The click-to-open modifier for this platform: Cmd on macOS (unchanged),
/// Ctrl elsewhere — so Windows/Linux users get the familiar Ctrl+click
/// without touching the mac convention. Drives both the terminal Cmd+click
/// path and the chat markdown-link click path.
fn open_modifier(state: ModifiersState) -> bool {
    if cfg!(target_os = "macos") {
        state.super_key()
    } else {
        state.control_key()
    }
}

impl CrewApp {
    /// Handle one `WindowEvent` for the main window.
    pub(crate) fn handle_window_event(&mut self, event_loop: &ActiveEventLoop, event: WindowEvent) {
        // Focus may have moved since the last event (a click, a chord): the
        // pane it left is owed the releases of its held keys.
        self.release_stale_keys(false);
        // Typing hides the pointer; the mouse brings it back (see `pointerhide`).
        self.pointer_hide_on(&event);
        // Any deliberate input (key press, click, scroll) stamps the user as
        // active: blocked-pane auto-focus never steals focus inside the
        // [`crate::blocked::USER_IDLE_MS`] window that follows.
        match &event {
            WindowEvent::KeyboardInput { event: k, .. } if k.state.is_pressed() => {
                self.last_input_ms = crate::anim::now_ms();
                // A key in the focused pane: its `done`/`error` were seen.
                crate::panerecord::acknowledge(self);
            }
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                ..
            }
            | WindowEvent::MouseWheel { .. } => {
                self.last_input_ms = crate::anim::now_ms();
            }
            _ => {}
        }
        match event {
            // The close button gets the SAME confirmation as Cmd+Q. It used to
            // exit outright, which meant the guard protecting running
            // shells/agents from a stray keystroke did nothing about a stray
            // click on the traffic light — the easier of the two to hit by
            // accident, and unlike a keystroke it can't be typed into a pane
            // instead. A second click within the window still closes.
            WindowEvent::CloseRequested => {
                // Not `event_loop.exit()`: this closes THIS canvas. Whether
                // that ends the process is `canvas`'s question, and the
                // answer is "only if it was the last one".
                if self.confirm_quit() {
                    self.closing = true;
                } else {
                    self.redraw();
                }
            }
            // Recorded, and nothing more: a modifier going down is not an
            // event crew acts on. Holding one used to arm a row of shortcut
            // hints after a dwell, which meant a thumb resting on Cmd put a
            // card on the canvas — removed, so the key is inert until it is
            // half of a chord.
            WindowEvent::ModifiersChanged(mods) => self.mods = mods,
            // Losing the OS focus stops the ambient drift (and regaining it
            // starts it again) — the redraw it asks for is the one thing in
            // crew that would otherwise run for a window nobody is looking at.
            // The repaint is what restarts the loop, so both edges need one.
            WindowEvent::Focused(on) => {
                // Blur: keys held in a kitty program will never see their
                // release, so send it now (see `kittyheld`).
                if !on {
                    self.release_stale_keys(true);
                }
                self.win_focus = Some(on);
                self.secure_input_check();
                self.redraw();
            }
            WindowEvent::CursorMoved { position, .. } => {
                self.cursor = (position.x as f32, position.y as f32);
                // A move reaches a program that asked (`mouseroute`), or extends a drag.
                self.report_motion();
                self.selection_drag();
                // …scroll to where a carried gutter points, or resize the sidebar…
                if self.gutter_drag_move() | self.nav_edge_drag() {
                    self.redraw();
                }
                // …light the card a carried one would land on…
                if self.card_drag_move() {
                    self.redraw();
                }
                // …and repaint when the pointer crossed onto (or off) a
                // border button, so `[-]`/`[x]` light under the cursor.
                self.hover_moved();
                // Whatever it ended up over, the pointer says what it can do.
                self.pointer_sync();
                self.cursor_in = true;
            }
            WindowEvent::CursorLeft { .. } => {
                // The pointer is over another window now. Anything keyed off
                // hover has to let go — a toast stack held by a coordinate the
                // pointer left behind would never expire (see `toast::hold`).
                self.cursor_in = false;
                self.redraw();
            }
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button: MouseButton::Left,
                ..
            } => {
                self.copy_mode_press();
                // Cmd+click (Ctrl+click off mac) opens a URL/file/dir or md link.
                if open_modifier(self.mods.state()) && self.cmd_click_at_cursor() {
                    self.redraw();
                    return;
                }
                // A toast, or a composer pop-up, is an overlay: drawn on top
                // of whatever pane it rests on, so a click on it (a row it
                // picks) must be answered before the pane sees the press.
                if self.toast_click() || self.popup_press_at_cursor() {
                    self.redraw();
                    return;
                }
                // The sidebar's edge is a handle: taking hold of it must win
                // over everything below, or the press lands in whatever pane
                // sits a few pixels to its right.
                if self.nav_edge_press() {
                    return;
                }
                // A scrolled-back pane's right border is a scroll gutter; it
                // must win over the focus/drag path, or the press lands on
                // the last content column instead.
                if self.gutter_press() {
                    self.redraw();
                    return;
                }
                // A failed command's mark on the left border opens smith.
                if self.fix_mark_press() {
                    self.redraw();
                    return;
                }
                // The strip's `+N` tile reveals the first pane it stands for.
                if self.overflow_click() {
                    self.redraw();
                    return;
                }
                // A press on one of crew's own docked buttons — the nav's
                // RESTART card, a tile's [x] or [-] — wins over the focus and
                // drag paths below, so the click does nothing else.
                match self.docked_press() {
                    crate::btnpress::Press::Done => return,
                    crate::btnpress::Press::Miss => {}
                }
                // A click inside a todo pane acts where it lands (checkbox
                // toggles, ✗ deletes, a row selects, the composer refocuses)
                // and focuses the pane; empty regions fall through to the
                // normal focus/drag path below.
                if self.todo_click_at_cursor() || self.inbox_click_at_cursor() {
                    self.redraw();
                    return;
                }
                // A click in a settings form or on a disk map acts where it
                // lands — a checkbox flips, a chevron steps, a tile is picked
                // (and a second click on the same tile walks into it).
                // …and a program that asked for the mouse gets the click
                // (`mouseroute`; Shift keeps crew's own selection).
                if self.settings_click_at_cursor()
                    || self.view_edit_click()
                    || self.disk_click_at_cursor()
                    || self.report_press(MouseButton::Left)
                {
                    self.redraw();
                    return;
                }
                // A plain click on a foldable system card in a chat pane
                // toggles its collapse — armed here, fired on RELEASE and
                // only if the gesture never became a drag (see `chatfold`):
                // toggling on press shifted the layout under a starting
                // drag-selection. Additive: the click still focuses the pane
                // and arms selection below — but an armed toggle never counts
                // toward a double-click zoom, so folding twice can't
                // accidentally zoom the pane (see `select::click_gesture`).
                let fold_armed = self.plan_press_at_cursor() || self.fold_press_at_cursor();
                // Focus the surface and arm a drag selection on a terminal pane.
                if let Some(i) = self.selection_press() {
                    self.click_gesture(i, fold_armed);
                    // A press that armed no text selection landed on the
                    // card's legend row — pick the card up (see `panedrag`).
                    self.card_press(i);
                }
                self.pointer_sync();
                self.redraw();
            }
            // A release ending a press a program was sent is the program's too.
            WindowEvent::MouseInput {
                state: ElementState::Released,
                button,
                ..
            } if self.report_release(button) => self.redraw(),
            WindowEvent::MouseInput {
                state: ElementState::Released,
                button: MouseButton::Left,
                ..
            } => {
                // A drag that moved finalizes + copies the selection; a
                // stationary click fires any fold toggle the press armed.
                let dragged = self.selection_release();
                // A card dropped on another swaps the two; either kind of
                // drag means the gesture was never a click, so no fold fires.
                let swapped = self.card_drop();
                let resized = self.nav_edge_release() || self.gutter_release();
                self.click_release(dragged || swapped || resized);
                // Letting go changes what the pointer can do next, and a
                // release moves nothing — so the shape is resolved here too.
                self.pointer_sync();
                self.redraw();
            }
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button: b @ (MouseButton::Right | MouseButton::Middle),
                ..
            } => {
                self.copy_mode_press();
                // Right-click pastes under the cursor, middle the selection
                // (`middlepaste`), unless the program asked for the mouse.
                if !self.report_press(b) {
                    self.middle_or_right_paste(b == MouseButton::Middle);
                }
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let lines = self.wheel_lines_boosted(delta);
                // A wheel's notches ease; a trackpad's rows follow it closely.
                let wheel = matches!(delta, winit::event::MouseScrollDelta::LineDelta(..));
                self.scroll_at_cursor(lines, wheel);
            }
            WindowEvent::KeyboardInput { event, .. } => self.on_key_event(event_loop, &event),
            WindowEvent::Ime(ime) => self.on_ime(ime),
            WindowEvent::Occluded(hidden) => self.set_occluded(hidden),
            WindowEvent::Resized(size) => self.on_resized(size),
            WindowEvent::ScaleFactorChanged { scale_factor, .. } => {
                self.on_scale_changed(scale_factor)
            }
            WindowEvent::RedrawRequested => {
                if self.renderer.is_none() {
                    return;
                }
                // The first frame is the earliest moment a message can
                // actually be seen; `resumed` is not (see `pending_note`).
                if let Some(note) = self.pending_note.take() {
                    self.set_status(note);
                }
                self.copy_mode_check();
                let scenes = self.build_frame();
                // CRT state per frame (tracks theme); flicker rides busy redraws.
                let crt = self.effective_crt();
                let busy = self.panes.iter().any(crate::paneview::pane_animating);
                let crt_active = crt.is_some() && busy;
                let crt_time = (crate::anim::now_ms() % 100_000) as f32 / 1000.0;
                let fade = self.theme_fade(crate::anim::now_ms());
                // The gradient's hue breath advances from this frame's delta
                // while a pane works, and holds otherwise (see `washphase`):
                // one hue offset, published to the theme layer, worn this
                // frame by every card's stroke at once. At `gradient off` the
                // span is zero and this is a no-op store of the number that
                // was already there.
                let drift = crew_theme::theme().modern.map_or(0, |m| m.drift_ms);
                let pace = crate::washgate::pace(drift, busy);
                let phase = self
                    .wash
                    .advance(crate::anim::now_ms(), pace, crate::motion::level());
                crew_render::holo::set_phase(phase); // neon's sparks ride it
                self.publish_stage_3d(busy);
                crew_theme::poleshift::set_shift(
                    self.wash.hue_deg(crate::gradientlvl::level().span_deg()),
                );
                // Taken before the renderer is borrowed; `build_frame` above
                // refilled it this frame.
                let chrome = std::mem::take(&mut self.solid_chrome);
                if let Some(r) = &mut self.renderer {
                    // Flicker amplitude is the style's own — each phosphor
                    // jitters with its own nerve, not one global 0.06.
                    let amp = if crt_active {
                        crt.map_or(0.0, |s| s.flicker)
                    } else {
                        0.0
                    };
                    r.set_crt(crt);
                    r.set_crt_anim(crt_time, amp);
                    r.set_theme_fade(fade);
                    r.set_solid_chrome(chrome);
                    r.frame(&scenes);
                }
                self.sync_titlebar();
            }
            // One event per dropped file; routing (and why it targets the
            // FOCUSED pane, not the cursor) lives in `filedrop`.
            WindowEvent::DroppedFile(path) => self.drop_file(&path),
            // The OS appearance picks no theme (`auto` walks every look), but
            // a flip is when the accessibility switches may have moved too.
            WindowEvent::ThemeChanged(_) => self.config.publish_appearance_sources(),
            _ => {}
        }
    }
}
