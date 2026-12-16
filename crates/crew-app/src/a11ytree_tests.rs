use accesskit::{Role, TreeId};

use super::{pane_node, text_node, update, Snapshot, ROOT};
use crate::app::CrewApp;
use crate::farpane::FarPane;
use crate::pane::{Pane, PaneContent};
use crew_term::GridSize;

fn far_pane(name: &str) -> Pane {
    Pane {
        glide: crate::glide::Glide::default(),
        content: PaneContent::Far(FarPane::new(std::env::temp_dir())),
        grid: GridSize { cols: 80, rows: 24 },
        rect: crate::spawn::PLACEHOLDER_RECT,
        label: None,
        name: Some(name.to_string()),
        dir: None,
        activity: false,
        bell: false,
        hidden: false,
        attention: None,
        born_ms: crate::anim::now_ms(),
        uid: crate::paneaddr::next_uid(),
        zoom: Some(false),
        tab: 0,
    }
}

fn app(names: &[&str], focused: usize) -> CrewApp {
    let mut app = CrewApp::default();
    for n in names {
        app.panes.push(far_pane(n));
    }
    app.focused = focused;
    // The panes alone: the bar's buttons have their own test.
    app.config.show_nav = false;
    app
}

fn node(u: &accesskit::TreeUpdate, id: accesskit::NodeId) -> &accesskit::Node {
    &u.nodes.iter().find(|(i, _)| *i == id).expect("node").1
}

#[test]
fn a_node_per_pane_named_as_the_nav_card_names_it() {
    let _g = crate::appearanceguard::theme_test_guard();
    let app = app(&["alpha", "beta", "gamma"], 1);
    let u = update(&Snapshot::of(&app));
    assert_eq!(u.tree_id, TreeId::ROOT);
    let root = node(&u, ROOT);
    assert_eq!(root.role(), Role::Window);
    assert_eq!(root.label(), Some("Crew"));
    assert_eq!(root.children().len(), 3);
    for (i, p) in app.panes.iter().enumerate() {
        let n = node(&u, pane_node(i));
        let card = crate::panestate::name_of(p);
        assert!(n.label().is_some_and(|l| l.starts_with(&card)), "{i}");
        assert!(card.contains(["alpha", "beta", "gamma"][i]));
    }
}

#[test]
fn the_focused_panes_text_is_what_it_draws() {
    let _g = crate::appearanceguard::theme_test_guard();
    let app = app(&["one", "two"], 1);
    let u = update(&Snapshot::of(&app));
    assert_eq!(u.focus, pane_node(1));
    let text = node(&u, text_node(1)).value().expect("value").to_string();
    let drawn = app.panes[1]
        .cells(true)
        .iter()
        .filter(|c| c.c != ' ')
        .count();
    assert!(drawn > 0, "the fixture draws something");
    assert_eq!(text.chars().filter(|c| !c.is_whitespace()).count(), drawn);
    // Only the focused pane carries a text node.
    assert!(!u.nodes.iter().any(|(i, _)| *i == text_node(0)));
    assert_eq!(node(&u, pane_node(1)).children(), &[text_node(1)]);
}

#[test]
fn no_panes_focus_the_window() {
    let u = update(&Snapshot::of(&app(&[], 0)));
    assert_eq!(u.focus, ROOT);
    assert_eq!(u.nodes.len(), 1);
}

#[test]
fn focus_moving_changes_the_snapshot_and_nothing_else_does() {
    let _g = crate::appearanceguard::theme_test_guard();
    let mut a = app(&["a", "b"], 0);
    let first = Snapshot::of(&a);
    assert_eq!(first, Snapshot::of(&a));
    a.focused = 1;
    assert_ne!(first, Snapshot::of(&a));
}

// A pty running `/bin/cat`: Windows has no such program (the app-level
// pane tests are unix-only for the same reason).
#[cfg(unix)]
#[test]
fn a_shells_text_is_its_screen() {
    use crate::pane::{PaneContent, TermPane};
    use crew_term::TermModel;
    let _g = crate::appearanceguard::theme_test_guard();
    let grid = GridSize { cols: 40, rows: 8 };
    let mut pty =
        crew_term::PtyTerm::spawn_in(grid, "/bin/cat", &[], Some(&std::env::temp_dir())).unwrap();
    let input = pty.writer();
    pty.feed(b"\x1b[2J\x1b[Hhello screen\r\nsecond line");
    let mut p = far_pane("sh");
    p.grid = grid;
    p.content = PaneContent::Terminal(Box::new(TermPane {
        pty,
        input,
        cmd: None,
        cmd_since: None,
        tail: Default::default(),
        read_at: 0,
        spans: Default::default(),
        trail: Default::default(),
        find: None,
        copy: None,
        claude_file: None,
        images: Default::default(),
    }));
    let mut a = CrewApp::default();
    a.panes.push(p);
    let s = Snapshot::of(&a);
    assert_eq!(s.text, "hello screen\nsecond line");
    let u = update(&s);
    assert_eq!(
        node(&u, text_node(0)).value(),
        Some("hello screen\nsecond line")
    );
}

/// The activity bar is a toolbar of buttons a screen reader can press, the open section
/// marked; a Click on one names its section, and nothing else does.
#[test]
fn the_activity_bar_is_buttons_a_screen_reader_can_press() {
    use crate::navsection::NavSection;
    let mut a = app(&["one"], 0);
    a.config.show_nav = true;
    a.config.nav_collapsed = false;
    a.config.nav_section = "far".into();
    let u = update(&Snapshot::of(&a));
    let root = node(&u, ROOT);
    assert_eq!(root.children()[0], super::BAR, "the bar comes first");
    assert_eq!(node(&u, super::BAR).role(), Role::Toolbar);
    for (k, s) in NavSection::ALL.into_iter().enumerate() {
        let b = node(&u, super::section_node(k));
        assert_eq!(b.role(), Role::Button);
        assert!(b.supports_action(accesskit::Action::Click));
        let open = b.is_selected() == Some(true);
        assert_eq!(open, s == NavSection::Far, "{s:?}");
        assert_eq!(super::section_at(super::section_node(k)), Some(s));
    }
    assert_eq!(node(&u, super::section_node(1)).label(), Some("System"));
    assert_eq!(
        super::section_at(pane_node(0)),
        None,
        "a pane is not a button"
    );
    let req = |action, k| accesskit::ActionRequest {
        action,
        target_tree: TreeId::ROOT,
        target_node: super::section_node(k),
        data: None,
    };
    assert_eq!(
        crate::a11y::pressed(&req(accesskit::Action::Click, 4)),
        Some(NavSection::ALL[4])
    );
    assert_eq!(
        crate::a11y::pressed(&req(accesskit::Action::Focus, 4)),
        None
    );
    a.config.show_nav = false;
    let hidden = update(&Snapshot::of(&a));
    assert!(
        !node(&hidden, ROOT).children().contains(&super::BAR),
        "no bar, no buttons"
    );
}
