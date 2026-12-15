use super::super::commit::build_config;
use super::super::labels::value_of;
use super::super::{Field, SettingsPane, FIELDS};
use super::cycle_value;
use crate::config::CrewConfig;

fn focused_on(field: Field) -> SettingsPane {
    let mut p = SettingsPane::new(CrewConfig::default(), vec!["Menlo".into()]);
    p.focus = FIELDS.iter().position(|&f| f == field).unwrap();
    p
}

/// The switch steps keep → drop → refuse → keep, each value saying what
/// it does, and the step back to keep leaves no change in the file.
#[test]
fn skip_permissions_steps_through_its_three_choices() {
    let mut p = focused_on(Field::ResumeSkipPerms);
    let shown = |p: &SettingsPane| value_of(p, Field::ResumeSkipPerms).0;
    assert_eq!(shown(&p), "\u{2039} keep (no prompts) \u{203a}");
    cycle_value(&mut p, false);
    assert_eq!(shown(&p), "\u{2039} drop (asks again) \u{203a}");
    assert_eq!(build_config(&p).resume.skip_permissions(), "drop", "saved");
    cycle_value(&mut p, false);
    assert_eq!(shown(&p), "\u{2039} refuse (no resume) \u{203a}");
    cycle_value(&mut p, false);
    assert_eq!(p.draft.resume, CrewConfig::default().resume);
    cycle_value(&mut p, true);
    assert_eq!(
        p.draft.resume.skip_permissions(),
        "refuse",
        "back from keep"
    );
}

#[test]
fn resume_programs_is_a_switch_that_is_saved() {
    let mut p = focused_on(Field::Resume);
    assert_eq!(value_of(&p, Field::Resume).0, "on");
    cycle_value(&mut p, false);
    assert!(!build_config(&p).resume.enabled);
}

/// Drawn, not only laid out: a wide form shows the resume card's legend,
/// the switch and the choice with its warning, whole.
#[test]
fn the_resume_card_draws_its_two_fields() {
    let p = focused_on(Field::Resume);
    let rows = super::super::form::layout(160).height + 2;
    let cells = p.cells(160, rows);
    let mut grid = vec![vec![' '; 160]; usize::from(rows)];
    for c in &cells {
        if let Some(cell) = grid
            .get_mut(usize::from(c.row))
            .and_then(|r| r.get_mut(usize::from(c.col)))
        {
            *cell = c.c;
        }
    }
    let text: Vec<String> = grid.iter().map(|r| r.iter().collect()).collect();
    if std::env::var_os("CREW_DUMP_FORM").is_some() {
        eprintln!("{}", text.join("\n"));
    }
    let all = text.join("\n");
    for want in [
        "resume",
        "Resume programs",
        "Skip perms on resume",
        "\u{2039} keep (no prompts) \u{203a}",
    ] {
        assert!(all.contains(want), "`{want}` is not drawn:\n{all}");
    }
}
