pub(crate) use crate::configdefault::*;
use std::path::PathBuf;

/// Whether the window should composite as non-opaque *right now* — the
/// runtime flag (`NSWindow.isOpaque` on macOS), distinct from the one-time
/// `.with_transparent(true)` in `handler`. It matters because the title bar
/// is drawn by the OS: a non-opaque window composites it against whatever is
/// behind, so leaving this on at full opacity showed the desktop through the
/// title bar while every pane stayed solid.
pub fn wants_window_transparency(opacity: f32) -> bool {
    opacity < 1.0
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct CrewConfig {
    /// The version that last ran. Compared at startup so a build the user
    /// did not choose to install — auto-update lands quietly — can say what
    /// it changed rather than arriving as a silently different app.
    #[serde(default)]
    pub last_seen_version: Option<String>,
    #[serde(default = "default_font_size")]
    pub font_size: f32,
    #[serde(default = "default_nav_width")]
    pub nav_width: f32,
    #[serde(default = "default_show_nav")]
    pub show_nav: bool,
    /// The nav is a RAIL: panes and the chevron, nothing else. On by default
    /// — the dashboard is worth its width while you read it and not while you
    /// work, so the nav opens when you ask it to and not before.
    #[serde(default = "default_nav_collapsed")]
    pub nav_collapsed: bool,
    /// Chosen font family; `None`/empty uses the system monospace.
    #[serde(default)]
    pub font_family: Option<String>,
    /// `/font random`: rotate the UI font every 10 minutes through the
    /// installed monospace families. The rotated pick itself is NOT saved —
    /// `font_family` stays whatever the user pinned.
    #[serde(default)]
    pub font_random: bool,
    /// Accent colour as a `#rrggbb` hex string; `None`/invalid uses the built-in
    /// Crew green. Applied app-wide via [`crate::palette`].
    #[serde(default)]
    pub accent: Option<String>,
    /// Whether the window should launch maximized.
    #[serde(default)]
    pub maximized: bool,
    /// Last working directory (absolute), restored on the next launch.
    #[serde(default)]
    pub last_dir: Option<String>,
    /// Last window size in logical pixels, restored on the next launch.
    #[serde(default)]
    pub win_w: Option<f32>,
    #[serde(default)]
    pub win_h: Option<f32>,
    /// Master switch for the notification system (pane events flashed on the
    /// input bar + logged in the sidebar). When off, no events are surfaced.
    #[serde(default = "default_true")]
    pub notify: bool,
    /// Notify when a foreground command in a pane finishes (returns to the shell
    /// prompt) after running at least `notify_min_secs`.
    #[serde(default = "default_true")]
    pub notify_agent_done: bool,
    /// Notify when a program rings the terminal bell.
    #[serde(default = "default_true")]
    pub notify_bell: bool,
    /// Notify when a pane's process exits.
    #[serde(default = "default_true")]
    pub notify_exit: bool,
    /// Minimum foreground-command runtime (seconds) before a "finished"
    /// notification fires — suppresses quick commands like `ls`/`cd`.
    #[serde(default = "default_notify_min_secs")]
    pub notify_min_secs: u64,
    /// Also post an OS banner when a command or agent turn finishes while the
    /// window is not focused (see `osnotify`). Needs `notify` and
    /// `notify_agent_done` on.
    #[serde(default = "default_true")]
    pub notify_os: bool,
    /// Case-insensitive substrings watched in pane output; a match notifies.
    #[serde(default)]
    pub notify_patterns: Vec<String>,
    /// The theme: a look (`auto`, `dark`, `soft`, ...) or one palette's name.
    /// Unset is `auto`, every look in turn; a name that does not parse is
    /// `paper-dark` (see `theme_selection`). Applied via [`crew_theme`].
    #[serde(default)]
    pub theme: Option<String>,
    /// Whether a pane's card marks what it knows on its border: the ticks
    /// where each command began and the bars beside error lines.
    ///
    /// On by default — the marks are how a grid of panes says where the
    /// failures are without being read — but they are crew drawing on its own
    /// chrome about someone else's output, and a person who wants a plain
    /// frame is entitled to one.
    #[serde(default = "default_true")]
    pub border_marks: bool,
    /// Whether the file viewer reveals tabs, trailing spaces and CRs (`invisibles`). Off.
    #[serde(default)]
    pub invisibles: bool,
    /// Whether the file viewer marks a language server's diagnostics (`lspon`). On.
    #[serde(default = "default_true")]
    pub lsp: bool,
    /// zsh panes get OSC 133 marks injected (`crew_term::shellint`). On.
    #[serde(default = "default_true")]
    pub shell_integration: bool,
    /// CRT override: `None` follows the theme's `crt` flag; `Some(_)` is `/crt on|off`.
    #[serde(default)]
    pub crt: Option<bool>,
    /// Frosted-glass strength for pane cards: `off`, `low`, `medium`, `high`.
    /// The per-theme look is derived from the active theme, so this is the
    /// intensity knob only. Set in Settings → APPEARANCE → Glass.
    #[serde(default = "default_glass")]
    pub glass: String,
    /// The 3D scene behind the panes (`crew_render::stage3d`): empty is none.
    #[serde(default)]
    pub backdrop_3d: String,

    /// How much crew animates: `off`, `subtle`, `full`. An unknown name falls
    /// back to `full`. Set in Settings → APPEARANCE → Motion.
    #[serde(default = "default_motion")]
    pub motion: String,
    /// How tightly the canvas packs: the pane gutter and the blank rows
    /// between chat cards (see `density`).
    #[serde(default = "default_density")]
    pub density: String,
    /// The nav's variable slot: `glance` (who serves, what waits on you) or `log`. `/nav`.
    #[serde(default = "default_nav_card")]
    pub nav_card: String,
    /// The nav section the activity bar has open: panes, system, activity, explorer. `/nav`.
    #[serde(default)]
    pub nav_section: String,
    /// The WEATHER card's place; empty = the time zone's city, `off` = none. `/weather`.
    #[serde(default)]
    pub weather_place: String,
    /// The approval mode new agent panes start in (`chatapprove::parse`), set
    /// by `/approvals default <mode>`. `None` is auto-approve.
    #[serde(default)]
    pub approval_default: Option<String>,
    /// How much air sits between rows of text: the cell height as a fraction
    /// of the font size (see `leading`).
    #[serde(default = "default_leading")]
    pub leading: String,
    /// `auto` (follow the OS accessibility switch), `normal` (WCAG AA floors)
    /// or `high` (AAA floors, quieted effects). See `crew_theme::contrast`.
    #[serde(default = "default_contrast")]
    pub contrast: String,
    /// `auto` (follow the OS "Differentiate without color" switch), `off` or
    /// `on`. See `shapecues`.
    #[serde(default = "default_shape_cues")]
    pub shape_cues: String,
    /// Slash commands most recently run, newest first — the palette's
    /// tie-break (see `cmdrecents`). Bookkeeping, not a setting.
    #[serde(default)]
    pub command_recents: Vec<String>,
    /// How far the gradient's colour leans from the theme's own over time:
    /// `off`, `subtle` or `lively` (see `gradientlvl::GradientLevel`). The
    /// poles rotate in hue only, so no contrast guarantee moves with it, and
    /// the breath rides the frames the wash was already drawing.
    #[serde(default = "default_gradient")]
    pub gradient: String,
    /// A gradient of the user's own: `"#rrggbb #rrggbb"`, set live by
    /// `/gradient <a> <b>`. `None` (the default) uses the active theme's own
    /// poles. Only the hue and chroma are taken — the lightness stays the
    /// theme's, because the wash lies under the text (see crew-theme's
    /// `poleshift::relight`).
    #[serde(default)]
    pub gradient_poles: Option<String>,
    /// Base text weight on the CSS scale (400 normal … 900 black). Defaults to
    /// SemiBold (600) for a thicker body; set live with `/weight`.
    #[serde(default = "default_font_weight")]
    pub font_weight: u16,
    /// CoreText-style font smoothing strength (0–255, 0 = off). Emulates the
    /// stem darkening every native macOS terminal gets from CoreText, so the
    /// same font reads as full here as in Terminal.app; `/smooth` tunes it.
    #[serde(default = "default_font_smooth")]
    pub font_smooth: u8,
    /// How much of the encoded blend's gamma error the coverage curve takes
    /// back (0–255, 0 = off). Crew blends text on gamma-encoded values, which
    /// costs light ink on a dark page its luminance and hands dark ink on a
    /// bright page too much; `/gamma` tunes the correction.
    #[serde(default = "default_font_gamma")]
    pub font_gamma: u8,
    /// Whether the font's programmer ligatures (`=>`, `!=`, `->`) draw joined. On;
    /// off shapes every glyph on its own, as before.
    #[serde(default = "default_true")]
    pub font_ligatures: bool,
    /// Token budgets for the footer's rolling usage windows (the `%` the
    /// bars are drawn against). Approximate by nature — tune to taste.
    #[serde(default = "default_usage_budget_5h")]
    pub usage_budget_5h: u64,
    #[serde(default = "default_usage_budget_7d")]
    pub usage_budget_7d: u64,
    /// Dollars one task may spend before its pane asks to go on; 0 = never
    /// asks. Reaches a pane's broker as `CREW_TASK_BUDGET_USD` when the pane
    /// opens (`chatspawn`), so a change applies to panes opened after it.
    #[serde(default = "default_task_budget_usd")]
    pub task_budget_usd: f64,
    /// Recently picked models, most recent first (cap 5) — the `/model`
    /// picker's shortcut section. Slugs only; unknown ones are skipped.
    #[serde(default)]
    pub model_recents: Vec<String>,
    /// `/todo reminders`: the todo list and every Apple Reminders list kept
    /// in step both ways (macOS; see `reminders`).
    #[serde(default)]
    pub todo_reminders: bool,
    /// macOS: Option+<key> sends ESC+<key> to a terminal (`altmeta`).
    #[serde(default)]
    pub option_as_meta: bool,
    /// Lines a terminal pane keeps above its screen; applied at spawn and
    /// live to open panes (`scrollback`). 100–100 000.
    #[serde(default = "default_scrollback")]
    pub scrollback: usize,
    /// Whether a terminal program may READ the clipboard with OSC 52:
    /// `deny` (the default) or `allow`, and then only the focused pane's
    /// (see `clipread`). Anything else is `deny` — reading is a privacy risk.
    #[serde(default = "default_clipboard_read")]
    pub clipboard_read: String,
}

impl Default for CrewConfig {
    fn default() -> Self {
        Self {
            last_seen_version: None,
            font_size: default_font_size(),
            nav_width: default_nav_width(),
            show_nav: default_show_nav(),
            nav_collapsed: default_nav_collapsed(),
            font_family: None,
            font_random: false,
            todo_reminders: false,
            option_as_meta: false,
            scrollback: default_scrollback(),
            clipboard_read: default_clipboard_read(),
            accent: None,
            maximized: false,
            last_dir: None,
            win_w: None,
            win_h: None,
            notify: true,
            notify_agent_done: true,
            notify_bell: true,
            notify_exit: true,
            notify_min_secs: default_notify_min_secs(),
            notify_os: true,
            notify_patterns: Vec::new(),
            theme: None,
            border_marks: true,
            invisibles: false,
            lsp: true,
            shell_integration: true,
            crt: None,
            glass: default_glass(),
            backdrop_3d: String::new(),
            motion: default_motion(),
            density: default_density(),
            nav_card: default_nav_card(),
            nav_section: String::new(),
            weather_place: String::new(),
            approval_default: None,
            leading: default_leading(),
            contrast: default_contrast(),
            shape_cues: default_shape_cues(),
            command_recents: Vec::new(),
            gradient: default_gradient(),
            gradient_poles: None,
            font_weight: default_font_weight(),
            font_smooth: default_font_smooth(),
            font_gamma: default_font_gamma(),
            font_ligatures: true,
            usage_budget_5h: default_usage_budget_5h(),
            usage_budget_7d: default_usage_budget_7d(),
            task_budget_usd: default_task_budget_usd(),
            model_recents: Vec::new(),
        }
    }
}

pub use configmigrate::{GAMMA_WITH_DILATION, SMOOTH_AFTER_GAMMA, SMOOTH_BEFORE_GAMMA};

impl CrewConfig {
    /// Clear the look-killing overrides so the newly chosen theme shows as
    /// designed: a `/crt on|off` pin returns to auto (follow the theme), and a
    /// glass strength of `off` returns to the frosted default. A deliberate
    /// `low`/`high` glass strength is taste, not a kill switch, and survives.
    /// Returns true when anything changed. Without this, a pin from months ago
    /// silently wins over every later theme switch — the "CRT theme is just a
    /// dark theme" failure.
    pub fn reset_look_overrides(&mut self) -> bool {
        let mut changed = false;
        if self.crt.is_some() {
            self.crt = None;
            changed = true;
        }
        if matches!(
            crew_theme::GlassLevel::parse(&self.glass),
            Some(crew_theme::GlassLevel::Off)
        ) {
            self.glass = default_glass();
            changed = true;
        }
        changed
    }
}

#[path = "configclamp.rs"]
mod configclamp;
#[path = "configio.rs"]
mod configio;
#[path = "configmigrate.rs"]
mod configmigrate;
#[path = "configread.rs"]
mod configread;

#[cfg(test)]
#[path = "config_tests.rs"]
mod tests;
