//! A look is worn while the form is open, put back when it closes, kept by Save — never
//! written to disk before Save — and a look changed from elsewhere meanwhile is left alone.
use super::*;
use crate::settingspane::{Field, SettingsPane, FIELDS};

fn with_form(app: &mut CrewApp) {
    let form = SettingsPane::new(app.config.clone(), vec![]);
    app.panes.push(crate::pane::Pane {
        content: PaneContent::Settings(form),
        ..crate::navdrive::tests::tile()
    });
}

fn form(app: &mut CrewApp) -> &mut SettingsPane {
    match &mut app.panes.last_mut().unwrap().content {
        PaneContent::Settings(s) => s,
        _ => unreachable!(),
    }
}

/// Step `field`'s picker the way Space or → does.
fn step(app: &mut CrewApp, field: Field) {
    let f = form(app);
    f.focus = FIELDS.iter().position(|&x| x == field).unwrap();
    crate::settingspane::cycle_value(f, false);
}

fn disk(app: &CrewApp) -> CrewConfig {
    CrewConfig::from_toml_str(&app.config.disk_str())
}

#[test]
fn a_look_moves_only_the_appearance_fields() {
    let a = CrewConfig {
        font_size: 19.0,
        ..CrewConfig::default()
    };
    let mut b = CrewConfig::default();
    (b.glass, b.motion, b.accent) = ("high".into(), "off".into(), Some("#ff0000".into()));
    let worn = wear(&look(&b), &a);
    assert_eq!(look(&worn), look(&b));
    assert_eq!(worn.font_size, 19.0, "everything else is a's");
}

#[test]
fn a_picked_look_is_worn_at_once_put_back_on_close_and_never_written() {
    let _g = crate::app::theme_test_guard();
    let mut app = CrewApp::default();
    let before = look(&app.config);
    with_form(&mut app);
    app.settings_preview_sync();
    step(&mut app, Field::Density);
    app.settings_preview_sync();
    let picked = app.config.density.clone();
    assert_ne!(Some(picked.clone()), before[4], "worn at once");
    assert_eq!(
        look(&disk(&app)),
        before,
        "a save meanwhile writes the old look"
    );
    app.panes.pop(); // Cancel, Esc, [x]: the form is gone
    app.settings_preview_sync();
    assert_eq!(look(&app.config), before, "put back");
    assert_eq!(app.look_base, None);
    assert_eq!(look(&disk(&app)), before);
}

#[test]
fn save_keeps_the_draft_look() {
    let _g = crate::app::theme_test_guard();
    let mut app = CrewApp::default();
    with_form(&mut app);
    step(&mut app, Field::Density);
    app.settings_preview_sync();
    let picked = app.config.density.clone();
    let saved = form(&mut app).draft.clone();
    app.save_settings(saved);
    app.panes.pop();
    app.settings_preview_sync();
    assert_eq!(app.config.density, picked, "kept");
    assert_eq!(disk(&app).density, picked, "and it is what is written");
    app.apply_config(CrewConfig::default()); // the look is process-wide: leave it as found
}

#[test]
fn a_look_changed_from_elsewhere_while_the_form_is_open_stays() {
    let _g = crate::app::theme_test_guard();
    let mut app = CrewApp::default();
    let before = look(&app.config);
    with_form(&mut app);
    app.settings_preview_sync();
    step(&mut app, Field::Density);
    app.settings_preview_sync();
    // `/contrast high` while the form is open: applied and saved by its own path.
    let mut c = app.config.clone();
    c.contrast = "high".into();
    app.apply_config(c);
    assert_eq!(disk(&app).contrast, "high", "its save is written");
    assert_eq!(
        disk(&app).density,
        before[4].clone().unwrap(),
        "the preview is not"
    );
    app.settings_preview_sync();
    assert_eq!(app.config.contrast, "high", "the form does not undo it");
    app.panes.pop();
    app.settings_preview_sync();
    assert_eq!(app.config.contrast, "high", "nor does closing it");
    assert_eq!(
        Some(app.config.density.clone()),
        before[4],
        "the preview is put back"
    );
    app.apply_config(CrewConfig::default());
}

#[test]
fn a_window_without_the_form_has_nothing_to_put_back() {
    let _g = crate::app::theme_test_guard();
    let mut app = CrewApp::default();
    app.config.glass = "high".into(); // shared from the window that previews
    app.settings_preview_sync();
    assert_eq!(app.config.glass, "high");
}
