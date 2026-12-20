//! Value cycling for the settings form's toggles and ‹ › pickers — Space and
//! the arrow keys step these instead of typing. Split from `keys.rs` for the
//! 200-line cap when the Smoothing picker joined the form.
use super::{Field, SettingsPane};

/// Flip the focused toggle, or step the focused picker: motion, glass,
/// smoothing (the `/smooth` ladder), or the three consolidated theme modes.
pub(crate) fn cycle_value(p: &mut SettingsPane, back: bool) {
    let field = p.focused_field();
    let d = &mut p.draft;
    match field {
        Field::ShowNav => d.show_nav = !d.show_nav,
        Field::ConfirmClose => d.confirm_close = !d.confirm_close,
        Field::BorderMarks => d.border_marks = !d.border_marks,
        Field::Invisibles => d.invisibles = !d.invisibles,
        Field::BoldBright => d.bold_is_bright = !d.bold_is_bright,
        Field::Lsp => d.lsp = !d.lsp,
        Field::Ligatures => d.font_ligatures = !d.font_ligatures,
        Field::Maximized => d.maximized = !d.maximized,
        Field::OptionMeta => d.option_as_meta = !d.option_as_meta,
        Field::Resume => d.resume.enabled = !d.resume.enabled,
        Field::ResumeSkipPerms => {
            let all = super::labels::SKIP_PERMS;
            let now = d.resume.skip_permissions();
            let cur = all.iter().position(|(a, _)| *a == now).unwrap_or(0);
            let next = if back {
                (cur + all.len() - 1) % all.len()
            } else {
                (cur + 1) % all.len()
            };
            d.resume.set_skip_permissions(all[next].0);
        }
        Field::ShellIntegration => d.shell_integration = !d.shell_integration,
        Field::Notify => d.notify = !d.notify,
        Field::NotifyAgentDone => d.notify_agent_done = !d.notify_agent_done,
        Field::NotifyBell => d.notify_bell = !d.notify_bell,
        Field::NotifyOs => d.notify_os = !d.notify_os,
        Field::NotifyExit => d.notify_exit = !d.notify_exit,
        Field::Smooth => d.font_smooth = crate::smoothlvl::cycle(d.font_smooth, back),
        Field::FontGamma => d.font_gamma = crate::gammalvl::cycle(d.font_gamma, back),
        Field::Motion => {
            let all = crate::motion::MotionPref::ALL;
            let cur = all.iter().position(|&l| l == d.motion_pref()).unwrap_or(0);
            let next = if back {
                (cur + all.len() - 1) % all.len()
            } else {
                (cur + 1) % all.len()
            };
            d.motion = all[next].as_str().to_string();
        }
        Field::Density => {
            let all = crate::density::Density::ALL;
            let cur = all.iter().position(|&l| l == d.density()).unwrap_or(0);
            let next = if back {
                (cur + all.len() - 1) % all.len()
            } else {
                (cur + 1) % all.len()
            };
            d.density = all[next].as_str().to_string();
        }
        Field::Leading => {
            let all = crate::leading::Leading::ALL;
            let cur = all.iter().position(|&l| l == d.leading()).unwrap_or(0);
            let next = if back {
                (cur + all.len() - 1) % all.len()
            } else {
                (cur + 1) % all.len()
            };
            d.leading = all[next].as_str().to_string();
        }
        Field::Contrast => {
            const ALL: [&str; 3] = ["auto", "normal", "high"];
            let cur = ALL.iter().position(|v| *v == d.contrast).unwrap_or(0);
            let next = if back {
                (cur + ALL.len() - 1) % ALL.len()
            } else {
                (cur + 1) % ALL.len()
            };
            d.contrast = ALL[next].to_string();
        }
        Field::ShapeCues => {
            const ALL: [&str; 3] = ["auto", "off", "on"];
            let cur = ALL.iter().position(|v| *v == d.shape_cues).unwrap_or(0);
            let next = if back {
                (cur + ALL.len() - 1) % ALL.len()
            } else {
                (cur + 1) % ALL.len()
            };
            d.shape_cues = ALL[next].to_string();
        }
        // Two values, so either direction is the other one.
        Field::ClipboardRead => {
            let allow = d.clipboard_read_allowed();
            d.clipboard_read = crate::clipread::VALUES[usize::from(!allow)].to_string();
        }
        Field::Gradient => {
            let all = crate::gradientlvl::GradientLevel::ALL;
            let cur = all
                .iter()
                .position(|&l| l == d.gradient_level())
                .unwrap_or(0);
            let next = if back {
                (cur + all.len() - 1) % all.len()
            } else {
                (cur + 1) % all.len()
            };
            d.gradient = all[next].as_str().to_string();
        }
        Field::Backdrop3d => d.backdrop_3d = crate::look3d::step(&d.backdrop_3d, back),
        Field::Glass => {
            const LEVELS: [crew_theme::GlassLevel; 4] = [
                crew_theme::GlassLevel::Off,
                crew_theme::GlassLevel::Low,
                crew_theme::GlassLevel::Medium,
                crew_theme::GlassLevel::High,
            ];
            let cur = LEVELS
                .iter()
                .position(|&l| l == d.glass_level())
                .unwrap_or(0);
            let next = if back {
                (cur + LEVELS.len() - 1) % LEVELS.len()
            } else {
                (cur + 1) % LEVELS.len()
            };
            d.glass = LEVELS[next].as_str().to_string();
        }
        Field::Theme => {
            let modes = crew_theme::THEME_MODES;
            let cur = d
                .theme
                .as_deref()
                .and_then(crew_theme::parse_selection)
                .and_then(|sel| match sel {
                    crew_theme::Selection::Mode(m) => modes.iter().position(|&x| x == m),
                    crew_theme::Selection::Fixed(_) => None,
                })
                .unwrap_or(0);
            let next = if back {
                (cur + modes.len() - 1) % modes.len()
            } else {
                (cur + 1) % modes.len()
            };
            d.theme = Some(modes[next].as_str().to_string());
        }
        _ => {}
    }
}

#[cfg(test)]
#[path = "cycle_resume_tests.rs"]
mod resume_tests;
