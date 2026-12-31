use crew_render::PaneScene;

use crate::app::CrewApp;
use crate::chrome;
use crate::layout::{pane_rects_at, Gutter, Rect};
use crate::panefit::{relayout, relayout_one};
use crate::paneview::{build_scenes, full_scenes};
use crate::welcome;

/// Blend two rects — the zoom transition's only geometry.
fn lerp_rect(a: Rect, b: Rect, t: f32) -> Rect {
    let m = |x: f32, y: f32| x + (y - x) * t;
    Rect {
        x: m(a.x, b.x),
        y: m(a.y, b.y),
        w: m(a.w, b.w),
        h: m(a.h, b.h),
    }
}

impl CrewApp {
    /// Build all PaneScenes for one frame: grid panes in the content area, plus
    /// the docked full-height sidebar when shown, plus the docked bottom input bar.
    pub(crate) fn build_frame(&mut self) -> Vec<PaneScene> {
        let Some((cw, ch, sw, sh, scale)) = self.frame_geometry() else {
            return Vec::new();
        };
        // Panes with a text size of their own, measured for this window.
        if let Some(r) = self.renderer.as_ref() {
            crate::panefont::resolve(&self.panes, scale, |px| r.text_size(px));
        }
        // The `/theme` picker's live preview, settled BEFORE a single cell is
        // built — a theme applied halfway through a frame would draw the top
        // of the window in one palette and the bottom in another. Once per
        // frame rather than once per key, so every way the picker can go away
        // (Esc, a click landing elsewhere, a pane taking focus) puts the real
        // theme back without each of them having to know about previews.
        // See `themepeek`; a no-op on every frame with nothing selected.
        // Built only while the bar has focus: unfocused, the rows were thrown
        // away — after a `read_dir` per frame for a path command's line.
        // The nav's hold on the keys (the tree's, a list's), once lost (the bar, another pane,
        // the nav put away), is gone for good: coming back must not hand them back.
        self.nav_keys_settle();
        self.explorer_reveal();
        let peek = match self.input.focused {
            true => crate::suggest::menu_items_in(&self.input.text, &self.input.cwd),
            false => Vec::new(),
        };
        crate::themepeek::sync(&peek, self.input.menu_sel);
        // Focus bookkeeping (bracket travel + the CRT ignition sweep) lives
        // in `panecardglow::focus_fx`, diffed there once per frame.
        let now = crate::anim::now_ms();
        // Each card's git badge. `poll` starts at most one `git status` at a
        // time and re-asks a directory every few seconds, so this costs a map
        // lookup on almost every frame it is called on.
        let mut dirs: Vec<std::path::PathBuf> =
            self.panes.iter().filter_map(|p| p.dir.clone()).collect();
        // The Explorer's roots are asked about too: their marks come from the same answer.
        if self.nav_section() == crate::navsection::NavSection::Explorer {
            dirs.extend(self.explorer_roots());
        }
        self.git_fleet.poll(&dirs, now / 1000);
        // Watching is reading: the pane you are looking at, at its live
        // bottom, has everything above the tail in front of you — so its mark
        // follows the tail, and looking away freezes it there. The divider
        // ([`crate::unread`]) is for the panes you are NOT reading.
        if let Some(crate::pane::PaneContent::Terminal(t)) =
            self.panes.get_mut(self.focused).map(|p| &mut p.content)
        {
            t.read_at = crate::unread::follow_tail(
                t.read_at,
                true,
                t.pty.display_offset() == 0,
                t.pty.shell_lines(),
            );
        }
        let focus_t = self.focus_fx(now);
        // Where the caret is *this* frame, for the wake it drags (see
        // `cursortrail`). Read before the scenes are built, because the wake is
        // a difference between frames and the scene only knows about one.
        crate::cursortrail::step(
            &mut self.panes,
            (!self.input.focused).then_some(self.focused),
            now,
        );
        // And whether that caret is lit or in the dark half of its blink.
        crate::cursorblink::step(
            &mut self.panes,
            (!self.input.focused).then_some(self.focused),
            self.last_input_ms,
            crate::cursorblink::on(self.win_focus),
            now,
        );
        self.theme_fade_tick(now);
        // Grid glide clock: measured between frames, clamped after idle.
        let frame_dt = crate::glide::frame_dt(now, self.glide_prev_ms);
        self.glide_prev_ms = now;
        // A glide that starts on this frame starts from rest: stepping it
        // through the idle gap since the last frame would land most of it
        // before anything was drawn (`glide::first_dt`).
        let glide_dt = crate::glide::first_dt(frame_dt, self.glide_active);
        // Scrolls in flight hand their panes this frame's rows.
        self.glide_active = crate::scrollglide::step_all(&mut self.panes, glide_dt);
        self.reconcile_grid();
        // Before anything is drawn: a key prompt this frame won't show must
        // not survive holding a secret (see `close_hidden_keyentry`).
        self.close_hidden_keyentry();
        self.mark_focused_seen();
        // Which border button the pointer is on, for the cards below.
        self.publish_hover();
        // A pane highlights only when the input bar is NOT focused (one active surface).
        let Some((content, placed)) = self.placed_grid() else {
            return Vec::new();
        };
        let zoomed = self.zoomed_pane();
        let mut scenes = if let Some(i) = zoomed {
            self.tabs.enter = 0;
            // Zoom: render only the focused pane, expanded to the full content area.
            if let Some(r) = zoom_tile(content, self.gutter()) {
                // Travel out of the tile the pane occupied: at t=0 the zoomed
                // pane is exactly its old self, at t=1 it fills the area.
                let t = self.zoom_anim.eased(now, crate::ease::out_cubic);
                let r = match self.zoom_from {
                    Some(from) if t < 1.0 => lerp_rect(from, r, t).snapped(),
                    _ => r,
                };
                relayout(&mut self.panes[i..=i], &[r], cw, ch);
            }
            let f = (!self.input.focused).then_some(0);
            let sel = self.cell_sel.as_ref().filter(|s| s.pane == i);
            build_scenes(
                &self.panes[i..=i],
                f,
                (
                    self.broadcast,
                    self.secure_pane().filter(|&p| p == i).map(|_| 0),
                ),
                self.last_find.as_deref(),
                sel,
                focus_t,
                cw,
                ch,
                &self.git_fleet,
                &self.grid.pinned_indices(),
            )
        } else {
            // Reflow glide: each pane draws a step closer to its placed tile
            // (`pane.rect` is last frame's drawn rect), so grid changes read
            // as the same cards rearranging. Hit-testing stays on the placed
            // targets — clicks land where the panes are heading.
            let snap = matches!(crate::motion::level(), crate::motion::MotionLevel::Off);
            let entry =
                crate::paneentry::entry(&self.panes, &placed.full, self.focused, self.focus_prev);
            let tab_dir = std::mem::take(&mut self.tabs.enter);
            for &(idx, rect) in &placed.full {
                let p = &mut self.panes[idx];
                // A new card starts where the pane that opened it is; a tab
                // just brought forward comes in from the side of the list it
                // was on.
                if let Some((_, from)) = entry.filter(|(i, _)| *i == idx) {
                    p.rect = from;
                }
                if tab_dir != 0 {
                    p.rect = crate::tabentry::start(rect, tab_dir);
                }
                // Anything that moved the pane without the spring's knowledge
                // (zoom's own lerp, a drag, a resize) left `rect` and the
                // spring disagreeing; adopt the drawn rect before stepping, or
                // the spring yanks the pane back toward where it last thought
                // it was.
                if p.glide.rect() != p.rect {
                    p.glide.reseed(p.rect);
                }
                let (drawn, settled) = p.glide.step(rect, glide_dt, snap);
                self.glide_active |= !settled;
                relayout_one(&mut self.panes[idx], drawn, cw, ch);
            }
            let f = (!self.input.focused && !self.nav_has_keys()).then_some(self.focused);
            full_scenes(
                &self.panes,
                &placed.full,
                f,
                (self.broadcast, self.secure_pane()),
                self.last_find.as_deref(),
                self.cell_sel.as_ref(),
                focus_t,
                (self.focused, self.focus_prev),
                cw,
                ch,
                &self.git_fleet,
                &self.grid.pinned_indices(),
            )
        };
        if zoomed.is_none() {
            let hidden = placed.strip_hidden(&self.grid.minimized());
            crate::minstrip::push_min_strip(&mut scenes, &self.panes, &placed, cw, ch, &hidden);
        }

        if self.panes.is_empty() {
            // Use the SAME rect a single grid pane would occupy (gap-inset) so the
            // welcome area matches a Cmd+T terminal exactly.
            if let Some(r) =
                pane_rects_at(1, content.x, content.y, content.w, content.h, self.gutter())
                    .first()
                    .copied()
            {
                // Advance the animation one frame per *rendered* frame (poll throttles
                // redraws to every ANIM_DIV ticks), so motion stays smooth at 20 fps.
                let tick = self.tick / welcome::ANIM_DIV;
                let hint = self.restore_hint;
                crate::welcomecard::push_welcome(&mut scenes, r, cw, ch, tick, hint);
            }
        }

        // Cards on their way out, drawn over the settled grid so a collapsing
        // frame sits above whatever reflowed into its place.
        // A departing tab's frames go UNDER the grid: the tab arriving in
        // their place is the one being looked at.
        crate::ghost::prune(&mut self.ghosts, now);
        let mut under = Vec::new();
        for g in &self.ghosts {
            let (r, t) = (g.rect_at(now), g.collapse_t(now));
            let to = match g.exit {
                crate::ghost::Exit::Departed(_) => &mut under,
                _ => &mut scenes,
            };
            crate::panelcard::push_ghost(to, r, cw, ch, &g.title, t);
        }
        scenes.splice(0..0, under);

        self.push_sidebar(&mut scenes, sh, scale, cw, ch);
        self.push_nav_tip(&mut scenes, now); // a cut nav row, whole, under the bar and toasts

        let ib = chrome::inputbar_rect(content, sh, ch, self.gutter());
        let ic = (ib.w / cw).floor() as u16;
        let ir = (ib.h / ch).round() as u16;
        scenes.push(PaneScene {
            cells: self.input.cells(
                ic,
                ir,
                self.pending.question(std::time::Instant::now()),
                self.active_status(),
                self.focused_pane_name().as_deref(),
            ),
            x: ib.x,
            y: ib.y,
            w: ib.w,
            h: ib.h,
            focused: self.input.focused,
            // The input bar draws its own fieldset card border (with the cwd
            // legend), so it opts out of the GPU rounded border — but it is
            // still a card, so it sits on the same frosted sheet.
            bordered: false,
            glass: true,
            lift: crate::spotlight::composer_lift(self.input.focused),
            // Its frame is its last column and row: it fills the rect, so
            // the seam above it is the gutter and nothing more.
            stretch: true,
            ..Default::default()
        });
        // What an input method is composing, over the cells it will land on
        // (a shell's or the bar's just pushed), and the caret's place for its
        // candidate list (`imedraw`).
        self.draw_preedit(&mut scenes, cw, ch);

        // The rims' light: aimed home once the pointer has left the window,
        // glided on the grid's frame clock, handed to the glass pass.
        let pointer = self.cursor_in.then_some(self.cursor);
        self.pointer_light.aim(pointer, (sw, sh));
        self.pointer_light.step(frame_dt, crate::motion::level());
        if let Some(r) = self.renderer.as_mut() {
            r.set_glass_light(self.pointer_light.tilt());
        }
        // …and the card under it rises; the keys panel stills and dims all (`helpscrim`).
        let hovered = self.cursor_in.then(|| self.pane_at_cursor()).flatten();
        self.hover_lift
            .aim(crate::helpscrim::hover(self.help_open, hovered));
        self.hover_lift.step(frame_dt, crate::motion::level());
        self.hover_lift.apply(&mut scenes, &self.panes);
        crate::helpscrim::apply(&mut scenes, self.help_open);
        // The solidity pass holds only overlays (collected below, once they are
        // placed): the panes, the nav and the input bar are all the same
        // frosted glass in a sheer window.
        self.solid_chrome.clear();
        // Toast cards at the top-right of the content area — pushed before the
        // help early-return so an open help screen doesn't swallow them.
        let cursor = self.cursor_in.then_some(self.cursor);
        crate::toast::push_toasts(&mut scenes, &mut self.toasts, content, cw, ch, now, cursor);

        // Keybindings help overlay, centred over the panes' area: over the
        // whole window it covered the input bar and stood 4 px off the
        // panes' rules above and below (glass survey D-M4).
        if self.help_open {
            let (hw, hh) = crate::help::fit(content.w, content.h, cw, ch);
            let (hwp, hhp) = (hw as f32 * cw, hh as f32 * ch);
            let hx = (content.x + (content.w - hwp) / 2.0).floor();
            let hy = (content.y + (content.h - hhp) / 2.0).floor();
            scenes.push(PaneScene {
                font: None,
                cells: crate::help::help_cells(
                    hw,
                    hh,
                    self.help_scroll,
                    &self.help_filter,
                    // Read live rather than remembered: the panel does not
                    // move focus, so the pane you are in is the pane you
                    // opened it from, and the mark cannot go stale.
                    self.panes
                        .get(self.focused)
                        .and_then(|p| crate::helphere::section_for(&p.content)),
                ),
                x: hx,
                y: hy,
                w: hwp,
                h: hhp,
                focused: false,
                bordered: false,
                // Exactly its frame, so it casts its own shadow.
                glass: true,
                scan: -1.0,
                lift: crate::popupplace::FLOAT,
                glint: -1.0,
                pictures: Vec::new(),
                stretch: false,
                overlay: true,
                scroll_px: 0.0,
                paint: Vec::new(),
            });
            return scenes;
        }

        // Command menu: a solid-black "commands" fieldset card just above the
        // input bar when slash input matches a real command (or its value
        // picker); otherwise the same slot shows the live palette preview of
        // what Enter will do instead. `input_preview` stays silent for ALL
        // `/`-led text (submit_input routes every such line to slash dispatch,
        // never to route_bare — even a path like `/bin/echo hi` that the
        // slash palette has no rows for), so this branch is only ever reached
        // for non-slash input. An overlay scene so the overlay pass backs it
        // with black — a box on the canvas, fully opaque.
        let rows = self.bar_rows();
        let legend = self.bar_legend();
        let (matches, title) = if rows.is_empty() {
            (self.input_preview(), "input")
        } else {
            (rows, legend.as_str())
        };
        if self.input.focused && !matches.is_empty() {
            let sel = self.input.menu_sel;
            let p = crate::cmdmenu::popup(title, &matches, sel, crate::barpopup::room(ic));
            let mh = f32::from(p.rows) * ch;
            let (mx, my) = crate::barpopup::place(ib, mh, self.gutter().y, cw, ch);
            // Exactly its frame, so it casts its own shadow.
            scenes.push(PaneScene {
                font: None,
                cells: p.cells,
                x: mx,
                y: my,
                w: crate::popupplace::scene_w(p.cols, cw),
                h: mh,
                focused: false,
                bordered: false,
                glass: true,
                scan: -1.0,
                lift: crate::popupplace::FLOAT,
                glint: -1.0,
                pictures: Vec::new(),
                stretch: false,
                overlay: true,
                scroll_px: 0.0,
                paint: Vec::new(),
            });
        }

        // The composer pop-up: whichever of the six is open on the focused
        // crew pane (`ChatPane::popup` holds the precedence — the key prompt
        // over find over history over the attach picker over the palette,
        // the same order their keys are routed in), standing above the
        // composer and rising into place on its first frames. Never while
        // the input bar has the keys. An overlay scene, so the overlay pass
        // backs it with an opaque page. Every chat pane's rise is ticked,
        // drawn or not, so one that lost the pop-up (or the focus) replays
        // the rise when it comes back.
        let (focused, bar_has_keys) = (self.focused, self.input.focused);
        for (i, pane) in self.panes.iter_mut().enumerate() {
            let r = pane.rect;
            let cols = (r.w / cw).floor() as u16;
            if let crate::pane::PaneContent::Chat(c) = &mut pane.content {
                let drawn = i == focused && !bar_has_keys;
                let popup = drawn.then(|| c.popup(cols)).flatten();
                c.popup_rise.tick(popup.is_some(), now);
                if let Some(p) = popup {
                    scenes.push(crate::popupplace::scene(c, r, cw, ch, p, now));
                }
            }
        }

        // Anything drawn as an OVERLAY is, by definition, the surface on top:
        // the palette you are choosing from, the `/keys` panel you are
        // reading, the toast you were meant to see. A sheer window let the
        // wallpaper through every one of them while holding the card *behind*
        // them solid — which is backwards. Collected here, after the scenes
        // exist, because an overlay's rect is only known once it is placed.
        self.solid_chrome
            .extend(overlay_rects(&scenes, self.window_opacity()));

        scenes
    }
}

/// The rects a sheer window must hold solid on top of its chrome: every
/// overlay on the frame. At full opacity the list is empty — there is nothing
/// to hand back, which is what keeps an opaque window's frame byte-identical
/// to the one before any of this existed.
fn overlay_rects(scenes: &[PaneScene], opacity: f32) -> Vec<[f32; 4]> {
    if opacity >= 1.0 {
        return Vec::new();
    }
    scenes
        .iter()
        .filter(|s| s.overlay)
        .map(|s| [s.x, s.y, s.w, s.h])
        .collect()
}

/// The one full-content tile the zoomed view draws — the same gap-inset rect
/// a single grid pane would get. Shared by drawing (`build_frame`) and
/// hit-testing (`frame_hit_rects`) so they can never disagree.
fn zoom_tile(content: Rect, g: Gutter) -> Option<Rect> {
    pane_rects_at(1, content.x, content.y, content.w, content.h, g)
        .into_iter()
        .next()
}

/// The `(pane_index, rect)` hit list matching what `build_frame` draws.
/// Zoomed, only the focused pane is on screen — expanded over the whole
/// content area — so it is the sole hit target; the grid placement would
/// misroute scrolls and clicks to panes that aren't visible. Otherwise the
/// grid's full tiles plus the minimized strip thumbnails.
pub(crate) fn frame_hit_rects(
    zoomed: bool,
    focused: usize,
    n_panes: usize,
    content: Rect,
    placed: crate::grid::GridRects,
    gap: impl Into<Gutter>,
) -> Vec<(usize, Rect)> {
    if zoomed && n_panes > 0 {
        let i = focused.min(n_panes - 1);
        return zoom_tile(content, gap.into())
            .map(|r| vec![(i, r)])
            .unwrap_or_default();
    }
    let mut rects = placed.full;
    rects.extend(placed.minimized);
    rects
}

/// Card legend for the composer palette, by what it picks.
pub(crate) fn palette_card_title(kind: crate::chatpalette::Kind) -> &'static str {
    match kind {
        crate::chatpalette::Kind::Slash => "commands",
        crate::chatpalette::Kind::Agent => "attach",
        crate::chatpalette::Kind::Model => "models \u{00b7} sign in",
        crate::chatpalette::Kind::SignOut => crate::signoutpick::LEGEND,
    }
}

#[cfg(test)]
#[path = "render_tests.rs"]
mod tests;
