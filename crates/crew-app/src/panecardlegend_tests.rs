//! A card legend that gives way to the `[-][x]` buttons marks its cut and
//! counts display columns — it was a char clip with no `…`, landing under
//! `title_budget` so the frame's own clip never fired.
use super::{pane_card, Bar};

fn bar(title: &'static str) -> Bar<'static> {
    Bar {
        index: Some(2),
        title,
        focused: true,
        scroll: 0,
        total: 0,
        activity: false,
        bell: false,
        ring: 0.0,
        broadcast: false,
        min_btn: true,
        focus_t: 1.0,
        assemble_t: 1.0,
        git: None,
        ticks: &[],
        hits: &[],
        progress: None,
        elapsed: None,
        pinned: false,
        at_cmd: None,
        fail_rows: &[],
        cmd_rows: &[],
        err_rows: &[],
        unread: 0,
        ..Default::default()
    }
}

fn top_row(cells: &[crew_render::CellView]) -> String {
    let mut by_col = std::collections::BTreeMap::new();
    for c in cells.iter().filter(|c| c.row == 0) {
        by_col.insert(c.col, c.c);
    }
    by_col.values().collect()
}

#[test]
fn a_legend_that_gives_way_to_the_buttons_marks_its_cut() {
    let _g = crate::app::theme_test_guard();
    let top = top_row(&pane_card(24, 5, &bar("cargo test --workspace")));
    assert!(top.contains('\u{2026}'), "{top:?}");
    assert!(top.contains(" \u{2013}  \u{00d7} "), "{top:?}");
    assert!(!top.contains("workspace"), "{top:?}");
    let wide = top_row(&pane_card(60, 5, &bar("cargo test --workspace")));
    assert!(wide.contains("2 cargo test --workspace"), "{wide:?}");
}

/// `secure` leads the right-hand badges in the accent, bold, and a card too narrow for it
/// beside its legend drops the word rather than writing over the name.
#[test]
fn secure_leads_the_badges_and_never_eats_the_legend() {
    let _g = crate::app::theme_test_guard();
    let on = Bar {
        secure: true,
        bell: true,
        unread: 7,
        ..bar("shell")
    };
    let cells = pane_card(60, 5, &on);
    let top = top_row(&cells);
    let (s, n) = (
        top.find("secure").expect("drawn"),
        top.find('7').expect("unread"),
    );
    assert!(s > n, "secure sits right of the other badges: {top:?}");
    let mut row: Vec<_> = cells.iter().filter(|c| c.row == 0).collect();
    row.sort_by_key(|c| c.col);
    let spelt = row
        .windows(6)
        .find(|w| w.iter().map(|c| c.c).eq("secure".chars()));
    let first = spelt.expect("six cells in a row spell it")[0];
    assert!(
        first.bold && first.fg == crate::palette::accent(),
        "accent, bold"
    );
    let narrow = top_row(&pane_card(
        24,
        5,
        &Bar {
            secure: true,
            ..bar("cargo test --workspace")
        },
    ));
    assert!(!narrow.contains("secure"), "{narrow:?}");
    assert!(
        narrow.contains("2 cargo"),
        "the legend keeps its name: {narrow:?}"
    );
    assert!(
        !top_row(&pane_card(60, 5, &bar("shell"))).contains("secure"),
        "off draws nothing"
    );
}

/// Autopilot says itself on the border: its count in the accent, `paused`
/// in the bell colour, nothing when off.
#[test]
fn autopilot_wears_its_count_and_says_when_paused() {
    use crate::autopilotbadge::Badge;
    let _g = crate::app::theme_test_guard();
    let with = |answers, paused| Bar {
        autopilot: Some(Badge { answers, paused }),
        ..bar("claude")
    };
    let cells = pane_card(60, 5, &with(3, false));
    assert!(top_row(&cells).contains("auto 3"), "{:?}", top_row(&cells));
    let a = first_of(&cells, "auto");
    assert_eq!(a.fg, crate::palette::accent());
    let cells = pane_card(60, 5, &with(3, true));
    assert!(top_row(&cells).contains("auto paused"));
    let a = first_of(&cells, "auto");
    assert_eq!(a.fg, crew_theme::theme().bell);
    assert!(!top_row(&pane_card(60, 5, &bar("claude"))).contains("auto"));
}

/// The first cell of `word` on the top border.
fn first_of<'a>(cells: &'a [crew_render::CellView], word: &str) -> &'a crew_render::CellView {
    let mut row: Vec<_> = cells.iter().filter(|c| c.row == 0).collect();
    row.sort_by_key(|c| c.col);
    let n = word.chars().count();
    let w = row
        .windows(n)
        .find(|w| w.iter().map(|c| c.c).eq(word.chars()));
    w.expect("drawn")[0]
}
