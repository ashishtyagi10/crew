use super::*;
use crate::config::CrewConfig;
use crate::pane::PaneContent;
use crate::settingspane::SettingsPane;
use crew_term::GridSize;

fn pane(label: Option<&str>, name: Option<&str>) -> Pane {
    Pane {
        glide: crate::glide::Glide::default(),
        content: PaneContent::Settings(SettingsPane::new(CrewConfig::default(), vec![])),
        grid: GridSize { cols: 80, rows: 24 },
        rect: crate::spawn::PLACEHOLDER_RECT,
        label: label.map(str::to_string),
        name: name.map(str::to_string),
        dir: None,
        activity: false,
        bell: false,
        hidden: false,
        attention: None,
        born_ms: 0,
        uid: next_uid(),
        zoom: None,
        tab: 0,
    }
}

#[test]
fn a_uid_follows_its_pane_when_an_earlier_one_closes() {
    let mut panes = vec![pane(None, None), pane(None, None), pane(None, None)];
    let third = format(panes[2].uid);
    panes.remove(1);
    // The third pane now sits at index 1; its uid still finds it there, and
    // its old position `p2` no longer exists.
    assert_eq!(find(&panes, &third), Found::One(1));
    assert_eq!(find(&panes, "p2"), Found::Nothing);
    // The closed pane's uid is gone, not handed to whoever took its index.
    let first = format(panes[0].uid);
    assert_eq!(find(&panes, &first), Found::One(0));
}

#[test]
fn uids_are_never_reused() {
    let a = next_uid();
    let b = next_uid();
    assert!(b > a, "{a} then {b}");
}

#[test]
fn an_unknown_uid_finds_nothing_even_where_a_position_would() {
    let panes = vec![pane(None, None), pane(None, None)];
    let gone = panes[1].uid + 1000;
    assert_eq!(find(&panes, &format(gone)), Found::Nothing);
}

#[test]
fn parse_takes_only_pane_colon_digits() {
    assert_eq!(parse("pane:7"), Some(7));
    for bad in [
        "pane:", "pane:7x", "pane:+7", "pane: 7", "p7", "Pane:7", "7",
    ] {
        assert_eq!(parse(bad), None, "{bad}");
    }
}

#[test]
fn an_exact_label_beats_one_that_differs_in_case() {
    let panes = vec![pane(Some("Tests"), None), pane(Some("tests"), None)];
    assert_eq!(find(&panes, "tests"), Found::One(1));
    assert_eq!(find(&panes, "Tests"), Found::One(0));
}

#[test]
fn two_panes_matching_only_by_case_are_ambiguous() {
    let panes = vec![
        pane(Some("Tests"), None),
        pane(None, None),
        pane(None, Some("TESTS")),
    ];
    assert_eq!(find(&panes, "tests"), Found::Many(vec![0, 2]));
}

#[test]
fn a_name_or_label_beats_a_position() {
    // A pane labelled `p1` at index 0: the label wins over pane index 1.
    let panes = vec![pane(Some("p1"), None), pane(None, None)];
    assert_eq!(find(&panes, "p1"), Found::One(0));
    assert_eq!(find(&panes, "p0"), Found::One(0));
    assert_eq!(find(&panes, "p"), Found::Nothing);
    assert_eq!(find(&panes, "p2"), Found::Nothing);
}

#[test]
fn ask_still_takes_the_first_of_several_with_one_label() {
    let panes = vec![
        pane(None, None),
        pane(Some("@crew · claude"), None),
        pane(Some("@crew · claude"), None),
    ];
    assert_eq!(crate::askroute::resolve(&panes, "@crew · claude"), Some(1));
    assert_eq!(
        crate::askroute::resolve(&panes, &format(panes[2].uid)),
        Some(2)
    );
}
