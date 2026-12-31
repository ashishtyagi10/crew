use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

use winit::event::Modifiers;
use winit::window::Window;

use crate::config::CrewConfig;
use crate::grid::GridLayout;
use crate::inputbar::InputBar;
use crate::pane::Pane;
use crate::statspane::StatsPane;
use crew_render::Renderer;
use crew_term::GridSize;

/// Fallback grid size when the GPU cell size is not yet known (zero).
pub(crate) const FALLBACK_SIZE: GridSize = GridSize { cols: 80, rows: 24 };
pub(crate) const POLL_MS: u64 = 16;
/// The gutter between every pane card and its neighbours, in logical px.
///
/// A function rather than a constant since the Density setting owns it (see
/// [`crate::density`]): render and hit-testing both call this, so they cannot
/// disagree about where a card's edge is.
pub(crate) fn gap() -> f32 {
    crate::density::gap()
}

#[derive(Default)]
pub struct CrewApp {
    /// A frame's geometry without a window or a GPU surface — how the
    /// whole-window shots (`frameshot_tests`) run `build_frame` offscreen.
    #[cfg(test)]
    pub(crate) geo_override: Option<(f32, f32, f32, f32, f32)>,
    pub(crate) window: Option<Arc<Window>>,
    pub(crate) renderer: Option<Renderer>,
    /// Documents opened into windows of their own ([`crate::docwin`]); not panes.
    pub(crate) docs: Vec<crate::docwin::DocWindow>,
    /// The inbox's thread in a window of its own (`w`, see `inboxwin`).
    pub(crate) mail: Option<crate::inbox::mailwin::MailWindow>,
    /// The first canvas of the process. The launch note, the crash report and
    /// the upgrade migrations are about this LAUNCH, not about this window, so
    /// a second canvas does not repeat them (see [`crate::canvas`]).
    pub(crate) first: bool,
    /// This canvas asked for another window (`Cmd+N`). A window can only be
    /// created from a callback holding the active event loop, so the ask is a
    /// flag `canvas` answers on the next tick.
    pub(crate) want_window: bool,
    /// This canvas asked for a restart (`/restart`, or the nav's RESTART
    /// card). Only [`crate::canvas`] can snapshot every window, so it answers.
    pub(crate) want_restart: bool,
    /// Panes a `/restore` found belonging to windows this canvas is not —
    /// handed to [`crate::canvas`], which opens a window for each group.
    pub(crate) pending_windows: Vec<Vec<crate::sessionsave::SavedPane>>,
    /// Panes `/restore` resumed in the last minute ([`crate::sessionresumeopen`]).
    pub(crate) resumed: Vec<crate::sessionresumeopen::Resumed>,
    /// What each resume in the `/restore` under way did, for its status line.
    pub(crate) restore_notes: Vec<&'static str>,
    /// This canvas's window was closed. Closing the LAST one quits; closing
    /// any other just removes it.
    pub(crate) closing: bool,
    /// How many panes the OTHER canvases are holding, stamped by
    /// [`crate::canvas`] before each event. Read by the quit guard, which
    /// speaks for the whole app.
    pub(crate) other_panes: usize,
    /// Codes of `crew pane run` panes that closed ([`crate::panewait`]).
    pub(crate) runs: crate::panewait::Runs,
    /// Bells and notifications drained on the read tick, for the event ring
    /// ([`crate::paneevents::note_drained`]).
    pub(crate) pane_notes: Vec<(u32, crate::paneevents::Kind)>,
    /// When each pane last raised a done/failed toast ([`crate::statusnotify`]).
    pub(crate) status_toasts: crate::statusnotify::Toasts,
    /// Documents asked for a window since the last tick. A window can only be
    /// created from a winit callback holding the ACTIVE event loop, and the
    /// key handler is not one — so the ask is queued here and drained in
    /// `about_to_wait`.
    pub(crate) pending_docs: Vec<std::path::PathBuf>,
    pub(crate) panes: Vec<Pane>,
    pub(crate) focused: usize,
    /// Which pane the focus brackets were last drawn around, and the timeline
    /// they are travelling on. Focus is reassigned from a dozen places (chords,
    /// clicks, close, restore); diffing it once per frame in `build_frame`
    /// catches every one of them without each having to remember to stamp a
    /// timeline.
    /// Wheel-gesture speed, so a flick crosses a log and a nudge reads it
    /// ([`crate::scrollboost`]).
    pub(crate) scroll_boost: crate::scrollboost::Boost,
    /// A command that ends panes, waiting to be run a second time
    /// ([`crate::confirm`]).
    pub(crate) pending: crate::confirm::Pending,
    /// A multi-line paste held for a second Cmd+V, because the program in
    /// the pane would run it line by line ([`crate::pastesafe`]).
    pub(crate) held_paste: crate::pastesafe::Held,
    /// `/diff`'s background read of the working tree ([`crate::diffjob`]),
    /// drained once a tick.
    pub(crate) diff_job: crate::diffjob::DiffJob,
    /// Git status for each pane's directory, refreshed off-thread and read
    /// by the cards' badges ([`crate::gitfleet`]).
    pub(crate) git_fleet: crate::gitfleet::GitFleet,
    /// Cards that have been dismissed but are still collapsing. Bounded by
    /// their own timelines and pruned every frame (see [`crate::ghost`]).
    pub(crate) ghosts: Vec<crate::ghost::Ghost>,
    /// Grid reflow glide (see [`crate::glide`]): when `build_frame` last
    /// stepped pane rects, and whether any pane is still travelling — the
    /// redraw-scheduling flag `wants_animation_frame` reads.
    pub(crate) glide_prev_ms: u64,
    pub(crate) glide_active: bool,
    /// The wall second a working pane's clocks were last drawn at Motion Off
    /// (`CrewApp::clock_tick`): the one frame a second Off still owes them.
    pub(crate) clock_sec: u64,
    /// Theme-switch crossfade (see [`crate::themefade`]): the last theme id
    /// drawn, and the old-frame melt running when it changes. `None` until
    /// first frame.
    pub(crate) theme_seen: Option<crew_theme::ThemeId>,
    pub(crate) theme_fade_anim: crate::ease::Timeline,
    /// The light/dark scheme last pushed to DECSET-2031 terminals (see
    /// [`crate::schemepush`]). `None` until the first poll tick latches it.
    pub(crate) scheme_pushed: Option<bool>,
    /// Zoom transition: the rect the focused pane occupied when zoom was
    /// toggled, and the timeline it is travelling on. A zoom that cut straight
    /// to full size lost the connection between the tile and the thing that
    /// filled the screen.
    pub(crate) zoom_from: Option<crate::layout::Rect>,
    pub(crate) zoom_anim: crate::ease::Timeline,
    pub(crate) focus_drawn: usize,
    /// Where the spotlight travelled from — the pane whose content dims as
    /// the focused one brightens (see [`crate::spotlight`]).
    pub(crate) focus_prev: usize,
    pub(crate) focus_anim: crate::ease::Timeline,
    /// One-shot CRT ignition sweep: on the phosphor themes a freshly focused
    /// frame starts corner-node hot and decays to `border_focused` (see
    /// [`crate::panecardglow`]). Default is settled, so paper themes and cold
    /// starts never animate it.
    pub(crate) ignite_anim: crate::ease::Timeline,
    /// LRU of pane indices: which panes are full tiles vs. minimized.
    pub(crate) grid: GridLayout,
    /// The tabs, and which one's panes are on the grid ([`crate::tabs`]).
    pub(crate) tabs: crate::tabs::Tabs,
    pub(crate) mods: Modifiers,
    pub(crate) cursor: (f32, f32),
    /// Whether the pointer is inside the window at all.
    ///
    /// `cursor` keeps the last position it saw, which is the right answer for
    /// hit-testing a click but the wrong one for hover: with the pointer
    /// parked over another app, a toast stack whose hold was decided from a
    /// stale coordinate would hold forever. Cleared on `CursorLeft`.
    pub(crate) cursor_in: bool,
    /// Sub-line scroll remainder, in lines. Trackpads emit many small pixel
    /// deltas; we accumulate the fractional part here so slow scrolling adds up
    /// instead of each tick rounding to zero and being lost.
    pub(crate) scroll_accum: f32,
    /// Last resolved (first_word, verdict) — see [`Self::check_command`].
    pub(crate) cmd_cache: Option<(String, crate::cmdcheck::Verdict)>,
    pub(crate) config: CrewConfig,
    pub(crate) sidebar: Box<StatsPane>,
    /// Resolves each terminal pane's foreground PID to a command name for its
    /// title (e.g. `claude`), refreshed ~1×/s.
    pub(crate) procnames: crate::procname::ProcNames,
    /// `/font random` rotation state (pool cache + 10-minute clock).
    pub(crate) font_rotate: crate::fontrotate::FontRotate,
    pub(crate) input: InputBar,
    /// Animation frame counter, advanced while the welcome screen is showing.
    pub(crate) tick: u64,
    /// Whether the keybindings help overlay is showing, and how far down its
    /// list it has been scrolled (see [`crate::help`]).
    pub(crate) help_open: bool,
    pub(crate) help_scroll: usize,
    /// What has been typed into the `/keys` overlay to filter it. Cleared
    /// when the overlay closes — a filter that survives a close is one you
    /// meet again with no memory of having set it.
    pub(crate) help_filter: String,
    /// Whether crew holds the OS window focus, or `None` before the platform
    /// has said either way. Ambient motion — the only motion that asks for
    /// frames nothing else needed — stops when the answer is `Some(false)`: a
    /// window you are not looking at repaints for nobody. `None` counts as
    /// focused, because a window that has just opened is, and not every
    /// platform sends `Focused(true)` to say so.
    pub(crate) win_focus: Option<bool>,
    /// When each pane last had an OSC 52 clipboard read answered, so one
    /// program can't poll the clipboard (see [`crate::clipread::READ_GAP`]).
    pub(crate) clip_reads: crate::clipread::LastReads,
    /// What focus mode has held back since it was entered (see
    /// [`crate::focusmode`]). Reset every time the mode is entered, reported
    /// and cleared on the way out.
    pub(crate) held: crate::focusmode::Held,
    /// The todo whose run stopped to ask where its project is (the bar
    /// filled with `/todo project <name> `): the bind that answers runs it.
    pub(crate) todo_pending_run: Option<u64>,
    /// New `@project` todos waiting to run: (id, queued at ms). In memory only.
    pub(crate) todo_auto: Vec<(u64, u64)>,
    /// The queue's tick clock and the rows it already told the user about.
    pub(crate) todo_auto_memo: crate::todoautorun::AutoMemo,
    /// Last OS window title set, to avoid redundant `set_title` calls.
    pub(crate) win_title: String,
    /// Mirror input to every terminal pane (tmux-style synchronized input).
    pub(crate) broadcast: bool,
    /// The last left click: when, where and its run length — the state
    /// behind the click *run* (single → word → line, see [`crate::select`]).
    pub(crate) last_click: Option<crate::selrun::Click>,
    /// A fold toggle the last mouse press landed on — `(pane index, absolute
    /// row)` — waiting for its release. The toggle fires on RELEASE, and only
    /// when the gesture stayed a plain click: a drag-selection started on a
    /// folded card must not expand it mid-gesture (see `chatfold`).
    pub(crate) fold_click: Option<(usize, u16)>,
    /// In-progress mouse drag selection over any pane, if any.
    pub(crate) drag: Option<crate::select::Drag>,
    /// A click a program was sent, and the cell it last heard of (see [`crate::mouseroute`]).
    pub(crate) mouse: crate::mouseroute::MouseState,
    /// The pane whose right-border scroll gutter is in hand (see
    /// [`crate::panegutter`]).
    pub(crate) gutter_drag: Option<usize>,
    /// The sidebar's resize edge is in hand (see [`crate::navresize`]).
    pub(crate) nav_drag: bool,
    /// The cursor shape currently set on the window, so a pointer move that
    /// changes nothing costs no platform call (see [`crate::pointer`]).
    pub(crate) cursor_icon: winit::window::CursorIcon,
    /// The pointer is hidden because a key typed (see [`crate::pointerhide`]).
    pub(crate) pointer_hidden: bool,
    /// crew holds macOS secure input for a password prompt (see [`crate::secureinput`]).
    pub(crate) secure_input: bool,
    /// A card picked up by its legend row and not yet dropped (see
    /// [`crate::panedrag`]). Mutually exclusive with `drag`: the legend row is
    /// the one row of a card that holds nothing to select.
    pub(crate) card_drag: Option<crate::panedrag::CardDrag>,
    /// Text selected over a non-terminal pane (no alacritty grid there), kept
    /// for `Cmd+C`; cleared by a scroll or the next press but one that extends it ([`crate::gridsel`]).
    pub(crate) cell_sel: Option<crate::gridsel::CellSel>,
    /// Where it began, for a Shift+click to extend from.
    pub(crate) grid_mark: Option<crate::gridmark::GridMark>,
    /// Last `/find` term, and its hit's row above the view's bottom: a repeat walks on.
    pub(crate) last_find: Option<String>,
    pub(crate) find_hit: Option<usize>,
    /// The last `/findall` term — repeating it cycles through matching panes.
    pub(crate) last_findall: Option<String>,
    /// Crew's working directory: shown in the input-bar legend and used as the
    /// start directory for new shells. Moved by typing `cd` in the input bar.
    pub(crate) cwd: PathBuf,
    /// The directory before the last change, so `cd -` can toggle back.
    pub(crate) prev_cwd: PathBuf,
    /// When the window was last resized; drives a debounced save of its size.
    pub(crate) resize_at: Option<Instant>,
    /// A note to flash on the FIRST rendered frame rather than when it was
    /// decided. Status messages expire after three seconds, and a cold launch
    /// takes far longer than that to reach its first frame — so a note set
    /// during `resumed()` (the version-change announcement is the only one)
    /// would expire unseen on exactly the launch it exists for.
    pub(crate) pending_note: Option<String>,
    /// Transient status message + when it was set, shown on the input bar.
    pub(crate) status: Option<(String, Instant)>,
    /// Ring buffer of recent status messages, shown as the live LOG section in
    /// the left nav (newest last). Capped at [`crate::status::LOG_CAP`].
    pub(crate) log: Vec<crate::applog::LogEntry>,
    /// How far back the sidebar LOG is scrolled — 0 follows the newest line
    /// (a window onto the buffer; the rest used to be reachable only via `/log`).
    pub(crate) log_back: usize,
    /// Channel background threads stream LOG lines through; drained once per
    /// poll tick into [`Self::set_status_level`]. See [`crate::applog`].
    pub(crate) applog: crate::applog::AppLog,
    /// Notification system: throttles + records pane events (command finished,
    /// bell, output pattern match, pane exit) surfaced via the LOG + input bar.
    pub(crate) notifier: crate::notify::Notifier,
    /// Transient top-right toast cards: the loud surface (the input bar is the quiet one).
    pub(crate) toasts: crate::toast::Toasts,
    /// When quit was last pressed with panes open, for the confirm-to-quit window.
    pub(crate) quit_armed: Option<Instant>,
    /// The busy pane (`born_ms`) a close was asked of, and when ([`crate::closeguard`]).
    pub(crate) close_armed: Option<(u64, Instant)>,
    /// Whether a restorable pane (shell / Far / crew chat / file viewer)
    /// ever existed this session — gates the quit snapshot so a pane-less
    /// run can't wipe a saved `/restore` session.
    pub(crate) had_restorable: bool,
    /// Panes closed this session that crew could bring back — `/reopen`
    /// (Cmd+Shift+T) pops the most recent. See [`crate::reopen`].
    pub(crate) closed: crate::reopen::ClosedStack,
    /// Saved-session shell count for the welcome screen's `/restore` hint
    /// (seeded at startup, cleared once `/restore` spends the snapshot).
    pub(crate) restore_hint: Option<usize>,
    /// In-progress self-update check: the quiet background one, or a typed
    /// `/update` drawing the left-nav UPDATE card. `None` when none is running.
    pub(crate) update: Option<crate::update::UpdateState>,
    /// Pure-timing scheduler for the quiet background update check: 30 s after
    /// launch, then every half hour. See [`crate::autoupdate`].
    pub(crate) autoupdate: crate::autoupdate::AutoUpdate,
    /// Version + parked-at (on the `anim` clock) of the most recently
    /// installed-but-not-yet-running update, set the moment any run (silent
    /// or manual) reaches `Installed`. Drives the blinking nav-legend
    /// reminder (see [`crate::restartnote`]) until `/restart` rides into it.
    pub(crate) parked_update: Option<(String, u64)>,
    /// In-flight `?` ask (AI command suggestion) on a worker thread. `None`
    /// when idle. See [`crate::askbar`].
    pub(crate) ask: Option<crate::askbar::Ask>,
    /// Inter-pane `ask` IPC endpoint (the Unix socket, on its own thread).
    /// `None` if the socket couldn't bind. See [`crate::ipc`], [`crate::askpump`].
    pub(crate) ipc: Option<crate::ipc::IpcHandle>,
    /// Live inter-pane asks: each target pane's liveness state + the channel
    /// its verdict is sent back on when it resolves.
    pub(crate) pending_asks: Vec<(
        crate::askwait::PendingAsk,
        std::sync::mpsc::Sender<crate::ipc_types::Reply>,
    )>,
    /// Live broadcast asks (`crew ask --all` / `--any`): each fans one question
    /// across a set of panes and aggregates their verdicts. See [`crate::askcast`].
    pub(crate) castings: Vec<crate::askcast::Casting>,
    /// The live OpenRouter enrichment fetch (`crate::modelfetch`), once
    /// kicked off; `None` before the first `/model` picker open and after it lands.
    pub(crate) model_fetch: Option<std::sync::mpsc::Receiver<Vec<crew_hive::catalog::LiveModel>>>,
    /// Kicked off this process — a picker reopening must not spawn a second worker.
    pub(crate) model_fetch_started: bool,
    /// The weather worker (`navweatherfetch::tick_weather`).
    pub(crate) weather: crate::navweatherfetch::Worker,
    /// When the user last typed, clicked, or scrolled (on the `anim` clock).
    /// Gates blocked-pane auto-focus: focus is never stolen while the user is
    /// actively driving some other pane (see [`crate::blocked`]).
    pub(crate) last_input_ms: u64,
    /// The card that shows a cut nav row whole, and its clock (`navtip`).
    pub(crate) nav_tip: crate::navtip::NavTip,
    /// The window's IME and the composition in flight (`imepreedit`).
    pub(crate) ime: crate::imepreedit::ImeState,
    /// Blocked-on-a-human episode tracking + check throttle (see
    /// [`crate::blocked`]): which panes are waiting, and which have already
    /// had their one auto-focus for the current episode.
    pub(crate) blocked: crate::blocked::BlockedState,
    /// Each pane's autopilot (`/autopilot <goal>`), by uid (`crate::autopilot`).
    pub(crate) autopilot: crate::autopilot::Autopilots,
    /// Once-a-minute clock behind the todo due-toast check (see
    /// [`crate::todopane::store::take_due`], driven from `poll_panes`).
    pub(crate) todo_due: crate::todopane::DueTicker,
    /// The gradient's hue breath (see [`crate::washphase`]) — advanced only
    /// by the frames activity is already drawing.
    pub(crate) wash: crate::washphase::WashPhase,
    /// The 3D backdrop's clock (`look3d`): its own, as most themes' wash holds.
    pub(crate) stage_clock: crate::washphase::WashPhase,
    /// The glass rims' light, leaning toward the pointer (`pointerlight`).
    pub(crate) pointer_light: crate::pointerlight::PointerLight,
    /// The card under the pointer, risen a little (`hoverlift`).
    pub(crate) hover_lift: crate::hoverlift::HoverLift,
    /// Crew's own furniture, in physical px: the rects a sheer window keeps
    /// solid whatever has focus (the input bar, the left nav). Rebuilt each
    /// frame from the layout and handed to the renderer — transparency is for
    /// the canvas, not for the bar you type into.
    pub(crate) solid_chrome: Vec<[f32; 4]>,
    /// What the title bar was last painted ([`crate::titlebar`]): `None`
    /// is the OS's own bar. Kept so a frame only talks to AppKit on a change.
    pub(crate) titlebar_paint: crate::titlebar::Wear,
    /// The window opacity last pushed to the renderer and AppKit
    /// ([`crate::tubesheer`]), so a frame only re-applies it on a change.
    pub(crate) applied_opacity: Option<f32>,
    /// The compositor has this window hidden: no frame is asked for until it
    /// says otherwise (`WindowEvent::Occluded`).
    pub(crate) occluded: bool,
    /// The look from before the open Settings form's preview (`settingspreview`).
    pub(crate) look_base: Option<crate::settingspreview::Preview>,
}

impl CrewApp {
    /// The CRT style that should be active right now, if any: the user's
    /// `/crt` override if set, otherwise the active theme's own style (the
    /// phosphor themes each ship one). `/crt on` over a paper theme still
    /// works — it falls back to `CrtStyle::DEFAULT` since paper themes carry
    /// no style of their own. Read every frame so it tracks live theme changes.
    pub(crate) fn effective_crt(&self) -> Option<crew_theme::CrtStyle> {
        match self.config.crt {
            Some(false) => None,
            Some(true) => crew_theme::theme()
                .crt
                .or(Some(crew_theme::CrtStyle::DEFAULT)),
            None => crew_theme::theme().crt,
        }
    }
}

/// If `line` is a `/command`, return the trimmed command name; else `None`.
pub(crate) fn slash_command(line: &str) -> Option<&str> {
    line.strip_prefix('/').map(str::trim)
}

/// If `line` is a `!command`, return the trimmed command (empty when just `!`);
/// else `None`. The command runs in its own pane via [`CrewApp::run_in_pane`].
pub(crate) fn bang_command(line: &str) -> Option<&str> {
    line.strip_prefix('!').map(str::trim)
}

/// If `line` is a `*text` broadcast, return the trimmed payload (empty when
/// just `*`); else `None`. The payload is sent to EVERY terminal pane —
/// broadcast is an explicit prefix, not a mode, so nothing else the bar does
/// depends on `/broadcast` state.
pub(crate) fn star_command(line: &str) -> Option<&str> {
    line.strip_prefix('*').map(str::trim)
}

/// Bytes to write when submitting an input-bar line to a terminal: the line
/// followed by a carriage return (0x0d) — the same byte a real Enter sends. A
/// trailing line feed (0x0a) is the Shift+Enter "soft return", which agent CLIs
/// (Claude/codex) treat as "insert a newline, keep editing", leaving the text
/// sitting highlighted in their input box instead of being submitted.
pub(crate) fn submit_bytes(line: &str) -> Vec<u8> {
    let mut bytes = line.as_bytes().to_vec();
    bytes.push(b'\r');
    bytes
}

/// The appearance guard lives in [`crate::appearanceguard`]; re-exported
/// here because every test already reaches for it as `app::theme_test_guard`.
#[cfg(test)]
pub(crate) use crate::appearanceguard::{
    holds_appearance_guard, motion_test_guard, theme_test_guard, ThemeGuard, THEME_LOCK,
};

#[cfg(test)]
mod unit_tests {
    use super::star_command;

    #[test]
    fn star_command_strips_the_prefix() {
        assert_eq!(star_command("* ls -la"), Some("ls -la"));
        assert_eq!(star_command("*ls"), Some("ls"));
        assert_eq!(star_command("*"), Some(""));
        assert_eq!(star_command("ls *"), None);
    }
}

#[cfg(test)]
#[path = "app_tests.rs"]
pub(crate) mod tests;
