//! What each setting is when `config.toml` does not say: one `#[serde(default
//! = "...")]` function per field.
//!
//! Split from [`crate::config`] for the line cap. They are a wall of
//! three-line functions rather than logic, and they were half the file that
//! defines the config itself.

pub(crate) fn default_font_size() -> f32 {
    14.0
}

pub(crate) fn default_nav_width() -> f32 {
    210.0
}

pub(crate) fn default_show_nav() -> bool {
    true
}

/// The nav starts as a rail. A fresh crew, and an upgraded one: the column
/// people actually keep open is the pane list, and the rest of the dashboard
/// is one click away rather than always there.
pub(crate) fn default_nav_collapsed() -> bool {
    true
}

pub(crate) fn default_true() -> bool {
    true
}

pub(crate) fn default_notify_min_secs() -> u64 {
    10
}

pub(crate) fn default_usage_budget_5h() -> u64 {
    5_000_000
}

/// Ten dollars: past what a normal task costs, short of an overnight surprise.
pub(crate) fn default_task_budget_usd() -> f64 {
    10.0
}

pub(crate) fn default_usage_budget_7d() -> u64 {
    25_000_000
}

pub(crate) fn default_gradient() -> String {
    // The gradient breathes by default, gently. `off` pins the poles to the
    // theme's own colours (see `gradientlvl::GradientLevel`).
    "subtle".to_string()
}

pub(crate) fn default_clipboard_read() -> String {
    // Any program in a pane, or bytes `cat`ed from a file, could otherwise
    // read what was copied: Ghostty asks, kitty leaves it out by default.
    "deny".to_string()
}

pub(crate) fn default_shape_cues() -> String {
    // Follow the OS: macOS's Accessibility -> Display -> "Differentiate
    // without color" is the switch this answers (see `shapecues`).
    "auto".to_string()
}

pub(crate) fn default_contrast() -> String {
    // Follow the OS: macOS's Accessibility -> Display -> "Increase contrast"
    // is where a user has already said this once (see `crew_theme::contrast`).
    "auto".to_string()
}

pub(crate) fn default_leading() -> String {
    // `1.25 × font_size` — the line height crew has always drawn (see
    // `leading::Leading::ratio`), so the knob arriving changes nothing until
    // someone turns it.
    "normal".to_string()
}

pub(crate) fn default_nav_card() -> String {
    // The cards, not the log: the log said font switches and update polls.
    "glance".to_string()
}

pub(crate) fn default_density() -> String {
    // The layout crew has always drawn (see `density::Density::gap_px`), so
    // the knob arriving changes nothing until someone turns it.
    "cozy".to_string()
}

pub(crate) fn default_motion() -> String {
    // Crew follows the OS by default: macOS's Accessibility → "Reduce motion"
    // is the system-wide way to ask for this, and an app that ignores it makes
    // the user hunt for a private setting they already set once. With the
    // switch off, `auto` is full motion — the historical default (see
    // `motion::MotionPref`). An explicit level still overrules the OS.
    "auto".to_string()
}

pub(crate) fn default_glass() -> String {
    // Strength only; the look is derived per-theme (see `crew_theme::glass`):
    // liquid glass on paper and modern pages, flat on the tubes.
    "medium".to_string()
}

pub(crate) fn default_font_weight() -> u16 {
    // SemiBold. Heavier than the old Medium (500) base so body text reads
    // thicker and more substantial out of the box; /weight tunes it live.
    600
}

pub(crate) fn default_font_smooth() -> u8 {
    // The renderer's calibrated CoreText-style stem darkening.
    crew_render::DEFAULT_SMOOTH
}

pub(crate) fn default_font_gamma() -> u8 {
    // About half the full sRGB correction — Apple's historical text gamma.
    crew_render::DEFAULT_TEXT_GAMMA
}

/// alacritty's own default; the range is alacritty's cap at the top and, at
/// the bottom, enough to scroll back over one screenful of a big window.
pub(crate) fn default_scrollback() -> usize {
    10_000
}
pub(crate) const SCROLLBACK_MIN: usize = 100;
pub(crate) const SCROLLBACK_MAX: usize = 100_000;

/// Whether the window should composite as non-opaque *right now* — the
/// runtime flag (`NSWindow.isOpaque` on macOS), distinct from the one-time
/// `.with_transparent(true)` in `handler`. It matters because the title bar
/// is drawn by the OS: a non-opaque window composites it against whatever is
/// behind, so leaving this on at full opacity showed the desktop through the
/// title bar while every pane stayed solid.
pub fn wants_window_transparency(opacity: f32) -> bool {
    opacity < 1.0
}

#[cfg(test)]
mod tests {
    use super::wants_window_transparency;

    #[test]
    fn a_fully_opaque_window_does_not_ask_to_be_transparent() {
        // THE TITLE-BAR BUG. `handler.rs` requests `.with_transparent(true)` at
        // creation so the Opacity % setting can take effect without a restart —
        // but on macOS that sets `NSWindow.isOpaque = false` for good, and the
        // OS-drawn title bar composites against whatever is behind the window.
        // Crew's own frame is opaque at 1.0, so the panes looked right while the
        // title bar showed the desktop through it: the title bar is not part of
        // the frame crew draws, so "nothing crew draws leaves alpha below 1"
        // never covered it.
        assert!(!wants_window_transparency(1.0));
    }

    #[test]
    fn any_opacity_below_one_asks_to_be_transparent() {
        // The other direction matters just as much: gating this on the setting is
        // only correct if translucency still works when it is actually wanted.
        assert!(wants_window_transparency(0.99));
        assert!(wants_window_transparency(0.25));
    }
}
