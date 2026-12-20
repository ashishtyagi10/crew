//! What each settings field is called and what its control displays — the
//! two pure `Field` mappings behind the renderer. Split from `render.rs` for
//! the 200-line cap when `auto`'s pairing pickers joined the Appearance card.
//!
//! Legends are tight on purpose: a half-width box holds about 13 characters
//! at an 80-column pane, and a legend wider than its border reads truncated.
//! `every_field_renders_on_a_tall_pane` is where that gets caught.
use super::{Field, SettingsPane};

pub(crate) fn label_of(f: Field) -> &'static str {
    match f {
        Field::FontFamily => "Font family",
        Field::FontSize => "Font size",
        Field::Smooth => "Smoothing",
        Field::FontGamma => "Text gamma",
        Field::Ligatures => "Font ligatures",
        Field::NavWidth => "Nav width",
        Field::ShowNav => "Show nav",
        Field::ConfirmClose => "Confirm close",
        Field::Theme => "Theme",
        Field::Accent => "Accent (#hex)",
        Field::BorderMarks => "Card border marks",
        Field::Invisibles => "Reveal invisibles",
        Field::BoldBright => "Bold is bright",
        Field::Lsp => "Code diagnostics (LSP)",
        Field::Glass => "Glass",
        Field::Motion => "Motion",
        Field::Density => "Density",
        Field::Leading => "Line spacing",
        Field::Contrast => "Contrast",
        Field::ShapeCues => "Shape cues",
        Field::Gradient => "Gradient colour",
        Field::Backdrop3d => "3D backdrop",
        // Kept short: this sits in a half-width box beside Nav width, and a
        // legend wider than its border is a legend the user reads truncated.
        Field::Maximized => "Launch maximized",
        Field::OptionMeta => "Option key is Meta",
        Field::ShellIntegration => "zsh shell integration",
        Field::Scrollback => "Scrollback",
        Field::ClipboardRead => "Clipboard read",
        Field::Resume => "Resume programs",
        Field::ResumeSkipPerms => "Skip perms on resume",
        Field::Notify => "Notifications",
        // Commands AND agent turns since 0.25.32: "cmd done" undersold it.
        Field::NotifyAgentDone => "Notify: done",
        Field::NotifyBell => "Notify: bell",
        // Short: the card is narrow. It is the OS banner when crew is not in front.
        Field::NotifyOs => "Notify: banner",
        Field::NotifyExit => "Notify: pane exit",
        Field::NotifyMinSecs => "Min secs",
        // "Patterns (one per line)" is 23 columns and needs 29 with its
        // border — wider than the card gets below about 70 columns, so it was
        // the one legend the responsive form could not save. The hint is
        // carried by the shape of the field: a text AREA, several rows tall.
        Field::NotifyPatterns => "Watch patterns",
        // Millions of tokens; the unit is in the legend because the number
        // typed (5) is nothing like the number stored (5000000).
        Field::Budget5h => "5h budget (M)",
        Field::Budget7d => "7d budget (M)",
        // Dollars, and what zero means, in the legend: a bare number here
        // reads as a limit on something, and 0 reads as "free". Kept to 18
        // columns: in a three-column form a card's inner width is 26, and
        // "Spend cap per task ($, 0 = off)" needs 37.
        Field::TaskBudget => "Cap $/task (0=off)",
        Field::Save | Field::Cancel => "",
    }
}

/// The skip-permissions choices, each saying what it does to the agent.
pub(crate) const SKIP_PERMS: [(&str, &str); 3] = [
    ("keep", "keep (no prompts)"),
    ("drop", "drop (asks again)"),
    ("refuse", "refuse (no resume)"),
];

fn skip_perms_label(action: &str) -> &'static str {
    SKIP_PERMS
        .iter()
        .find(|(a, _)| *a == action)
        .map_or("refuse (no resume)", |(_, l)| l)
}

/// The value text shown for a field, and whether it takes a typing cursor.
/// What an EMPTY box means, for the boxes where empty is a value: the
/// accent falls back to the theme's own. Drawn muted until typed into.
pub(crate) fn hint_of(f: Field) -> Option<&'static str> {
    match f {
        Field::Accent => Some("theme's own"),
        _ => None,
    }
}

pub(crate) fn value_of(p: &SettingsPane, f: Field) -> (String, bool) {
    let onoff = |b: bool| (if b { "on" } else { "off" }).to_string();
    match f {
        Field::FontFamily => (p.family_query.clone(), true),
        Field::FontSize => (p.size_buf.clone(), true),
        Field::Smooth => (
            format!(
                "\u{2039} {} \u{203a}",
                crate::smoothlvl::label_of(p.draft.font_smooth)
            ),
            false,
        ),
        Field::FontGamma => (
            format!(
                "\u{2039} {} \u{203a}",
                crate::gammalvl::label_of(p.draft.font_gamma)
            ),
            false,
        ),
        Field::NavWidth => (p.nav_buf.clone(), true),
        Field::ShowNav => (onoff(p.draft.show_nav), false),
        Field::ConfirmClose => (onoff(p.draft.confirm_close), false),
        Field::Theme => (
            format!("\u{2039} {} \u{203a}", p.draft.theme_label()),
            false,
        ),
        Field::Accent => (p.accent_buf.clone(), true),
        Field::BorderMarks => (onoff(p.draft.border_marks), false),
        Field::Invisibles => (onoff(p.draft.invisibles), false),
        Field::BoldBright => (onoff(p.draft.bold_is_bright), false),
        Field::Lsp => (onoff(p.draft.lsp), false),
        Field::Ligatures => (onoff(p.draft.font_ligatures), false),
        Field::Glass => (
            format!("\u{2039} {} \u{203a}", p.draft.glass_level().as_str()),
            false,
        ),
        Field::Motion => (
            format!(
                "\u{2039} {} \u{203a}",
                p.draft.motion_pref().label(crate::motion::os_reduce())
            ),
            false,
        ),
        Field::Density => (
            format!("\u{2039} {} \u{203a}", p.draft.density().as_str()),
            false,
        ),
        Field::Leading => (
            format!("\u{2039} {} \u{203a}", p.draft.leading().as_str()),
            false,
        ),
        Field::Contrast => (format!("\u{2039} {} \u{203a}", p.draft.contrast), false),
        Field::ShapeCues => (format!("\u{2039} {} \u{203a}", p.draft.shape_cues), false),
        Field::ClipboardRead => (
            format!("\u{2039} {} \u{203a}", p.draft.clipboard_read),
            false,
        ),
        Field::Gradient => (
            format!("\u{2039} {} \u{203a}", p.draft.gradient_level().as_str()),
            false,
        ),
        Field::Backdrop3d => (
            format!(
                "\u{2039} {} \u{203a}",
                crate::look3d::label(&p.draft.backdrop_3d)
            ),
            false,
        ),
        Field::Maximized => (onoff(p.draft.maximized), false),
        Field::OptionMeta => (onoff(p.draft.option_as_meta), false),
        Field::Resume => (onoff(p.draft.resume.enabled), false),
        Field::ResumeSkipPerms => (
            format!(
                "\u{2039} {} \u{203a}",
                skip_perms_label(p.draft.resume.skip_permissions())
            ),
            false,
        ),
        Field::ShellIntegration => (onoff(p.draft.shell_integration), false),
        Field::Notify => (onoff(p.draft.notify), false),
        Field::NotifyAgentDone => (onoff(p.draft.notify_agent_done), false),
        Field::NotifyBell => (onoff(p.draft.notify_bell), false),
        Field::NotifyOs => (onoff(p.draft.notify_os), false),
        Field::NotifyExit => (onoff(p.draft.notify_exit), false),
        Field::NotifyMinSecs => (p.minsecs_buf.clone(), true),
        Field::Scrollback => (p.scrollback_buf.clone(), true),
        Field::NotifyPatterns => (p.patterns_buf.clone(), true),
        Field::Budget5h => (p.budget5h_buf.clone(), true),
        Field::Budget7d => (p.budget7d_buf.clone(), true),
        Field::TaskBudget => (p.taskbudget_buf.clone(), true),
        Field::Save | Field::Cancel => (String::new(), false),
    }
}
