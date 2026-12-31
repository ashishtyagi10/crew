//! Builds the left-nav sidebar PaneScene: the StatsPane sections (clock, system,
//! load, host, net, git, LOG) plus the live pane list, framed by a fieldset card
//! whose legend carries the running version — so the build is always visible in
//! the left nav (replacing the old `/about` status flash).
use crew_render::PaneScene;

use crate::app::CrewApp;
use crate::chrome;
use crate::layout::Rect;

impl CrewApp {
    /// Push the docked sidebar card onto `scenes`. A no-op when the nav is hidden.
    pub(crate) fn push_sidebar(
        &self,
        scenes: &mut Vec<PaneScene>,
        sh: f32,
        scale: f32,
        cw: f32,
        ch: f32,
    ) {
        if !self.config.show_nav {
            return;
        }
        // Collapsed: the rail is the whole column, and it is the whole card.
        if self.config.nav_collapsed {
            return self.push_rail(scenes, sh, scale, cw, ch);
        }
        // While a LOUD (typed) `/update` runs, dock a distinct UPDATE card on top of the
        // stats card, shrinking the stats card below it (chrome::stats_card_rect —
        // the same rect the PANES hit-test uses). A silent background run (see
        // `crate::autoupdate`) stays invisible — no card, no reserved space —
        // until a manual `/update` upgrades it to loud.
        let loud = self.update.as_ref().filter(|u| !u.silent);
        let top = chrome::top_card_rect(sh, self.nav_px(scale), self.gutter(), ch);
        if let Some(u) = loud {
            crate::panelcard::push_card(scenes, top, cw, ch, "UPDATE", |cols, rows| {
                crate::updatecard::update_cells(u, cols, rows)
            });
        } else if let Some((v, _)) = &self.parked_update {
            // A background install has already landed; the slot the running
            // update would have used carries the restart button instead.
            let now_ms = crate::anim::now_ms();
            crate::panelcard::push_card(scenes, top, cw, ch, "RESTART", |cols, rows| {
                crate::restartcard::restart_cells(v, now_ms, cols, rows)
            });
        }
        let (nav, g) = (self.nav_px(scale), self.gutter());
        let sb = chrome::stats_card_rect(sh, nav, g, ch, self.nav_top_card());
        // The chevron leads whatever the legend says, in every state: it is
        // the one control that has to be findable without reading the words
        // beside it. Its two columns come out of the legend's budget.
        let chev = crate::navrail::CHEVRON_COLS as usize;
        let (legend, legend_fg) = match &self.parked_update {
            // The RESTART card above is the call to action and the thing that
            // blinks; the legend just states the pair of versions, steadily.
            Some((v, _)) => (
                crate::restartnote::legend(v, title_max_cols(sb, cw, ch).saturating_sub(chev)),
                crate::palette::accent(),
            ),
            None => (
                concat!("crew v", env!("CARGO_PKG_VERSION")).to_string(),
                crew_theme::theme().legend_off,
            ),
        };
        let legend = crate::navrail::legend(false, &legend);
        self.push_sections(scenes, sb, (cw, ch), (&legend, legend_fg));
        crate::navreliefscene::panel(scenes, cw, ch, g.y, crate::navopen::BAR_TAKES);
    }

    /// The docked nav's rect and its row division for the frame on screen —
    /// the one place a hit path turns a cursor position into a nav row. `None`
    /// when the nav is hidden or the renderer has not reported geometry yet.
    ///
    /// The rect must be the same one `push_sidebar` draws into, LOUD-update
    /// shift included: a silent background run draws no card, so counting it
    /// would offset every row by the height of a card that isn't on screen.
    pub(crate) fn nav_hit_geometry(&self) -> Option<(Rect, f32, crate::navlayout::NavLayout)> {
        // The rail has no NavLayout: no clock, no dials, no sections to
        // divide. Its rows are answered by `navrail::pane_at_row` instead.
        if !self.config.show_nav || self.config.nav_collapsed {
            return None;
        }
        let (cw, ch, _sw, sh, scale) = self.frame_geometry()?;
        let (nav, g) = (self.nav_px(scale), self.gutter());
        let sb = chrome::stats_card_rect(sh, nav, g, ch, self.nav_top_card());
        let (_, rows) = crate::layout::card_inner_cells(sb.w, sb.h, cw, ch);
        let l = self.nav_layout(self.nav_section(), rows);
        // The panel's rect: a click on the activity bar is never a panel row.
        Some((crate::navopen::panel_rect(sb, cw), ch, l))
    }

    /// Whether the nav's top slot carries a card — a LOUD update's progress,
    /// or the restart button a parked install left behind. The stats card
    /// below it shifts by exactly this much, so drawing and hit-testing must
    /// ask one question, not two: a silent background run draws no card, and
    /// counting it would offset every nav row by a card that isn't there.
    pub(crate) fn nav_top_card(&self) -> bool {
        if self.config.nav_collapsed {
            return false;
        }
        self.update.as_ref().is_some_and(|u| !u.silent) || self.parked_update.is_some()
    }

    /// The focused pane's name, for the input bar's bottom-border legend. The
    /// same `title_text()` the PANES list and the pane's own card legend show,
    /// so one pane is never called two things on one screen. `None` when there
    /// are no panes at all (the welcome screen), which is the one moment the
    /// question has no answer.
    pub(crate) fn focused_pane_name(&self) -> Option<String> {
        self.panes.get(self.focused).map(|p| p.title_text())
    }

    /// One row per open pane for the sidebar PANES list. A row carries the
    /// `+` restore marker whenever its pane is NOT visible in the content
    /// area — minimized into the nav, covered while another pane is zoomed,
    /// zoomed itself while the grid shows, or standing behind the strip's
    /// `+N` overflow tile — so the list always says which panes are actually
    /// on screen. Clicking (or Cmd+N-focusing) such a row brings the pane
    /// back either way.
    pub(crate) fn pane_rows(&self) -> Vec<crate::panelist::PaneRow> {
        let zoomed = self.zoomed_pane();
        // Panes standing behind the strip's `+N` overflow tile have no
        // thumbnail — not visible anywhere in the content area — so their
        // rows get the + marker too. Same placement derivation the frame
        // draws from; before the renderer reports geometry the set is empty.
        let strip_hidden = self
            .placed_grid()
            .map(|(_, placed)| placed.strip_hidden(&self.grid.minimized()))
            .unwrap_or_default();
        // One clock read per frame keeps every row's blink phase in step.
        let now = crate::anim::now_ms();
        // One hit-test per frame, not one per row.
        let hovered = self.pane_at_panes_list();
        let cards = self.pane_cards();
        let states: Vec<_> = self
            .panes
            .iter()
            .map(|p| crate::panestate::state_of(p, now))
            .collect();
        let details: Vec<_> = self.panes.iter().map(crate::panestate::detail_of).collect();
        let rows = self.panes.iter().enumerate().map(|(i, p)| {
            let said = details[i]
                .as_deref()
                .map_or("", |d| crate::panegist::split_time(d).0);
            (p.born_ms, i, states[i], said)
        });
        let fx = crate::navpanememo::observe_rows(rows, now, cards);
        self.panes
            .iter()
            .enumerate()
            .map(|(i, p)| crate::panelist::PaneRow {
                index: i + 1,
                title: crate::autopilotbadge::row_title(p.uid, p.title_text()),
                focused: i == self.focused,
                activity: p.activity,
                // In a tab behind this one, only what was put away is.
                minimized: match zoomed {
                    _ if !self.in_active_tab(i) => p.hidden,
                    Some(z) => i != z,
                    None => !self.on_grid(i) || strip_hidden.contains(&i),
                },
                attention: p.attention.map(|a| (a.glyph(), a.visible(now))),
                busy: crate::paneview::pane_busy(p),
                unread: match &p.content {
                    crate::pane::PaneContent::Terminal(t) => {
                        crate::unread::count(t.pty.shell_lines(), t.read_at)
                    }
                    _ => 0,
                },
                hovered: hovered == Some(i),
                card: cards.then(|| crate::navpanecard::Card {
                    name: crate::panestate::name_of(p),
                    detail: details[i].clone(),
                    glyph: crate::panestate::glyph_of(p),
                    state: states[i],
                    auto: crate::autopilotbadge::of(p.uid),
                    fx: fx.as_ref().map_or_else(Default::default, |f| f[i]),
                }),
            })
            .collect()
    }
}

/// Available title column budget for the parked-update legend: the card's
/// total column count is `card_inner_cells(rect, cw, ch).0 + 2` (the two
/// border columns), and [`crate::boxdraw::title_budget`] is the single
/// authority on how many of those a legend may use before it ellipsizes —
/// pre-fitting keeps the restart note's version-preserving shortening
/// ahead of the generic `…` clip.
fn title_max_cols(rect: Rect, cw: f32, ch: f32) -> usize {
    let (icols, _) = crate::layout::card_inner_cells(rect.w, rect.h, cw, ch);
    crate::boxdraw::title_budget(icols + 2)
}

#[cfg(test)]
#[path = "navcard_tests.rs"]
mod tests;
