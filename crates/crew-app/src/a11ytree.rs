//! The accessibility tree, as pure data: what the app shows -> an AccessKit
//! [`TreeUpdate`]: the window, the activity bar as a toolbar of buttons a screen
//! reader can press (the open section marked selected), a node per pane (named
//! as the nav's PANES card names it), and the focused pane's visible text.
//! Nothing here touches a window or an adapter; [`crate::a11y`] does that.
use accesskit::{Action, Node, NodeId, Role, TreeId, TreeInfo, TreeUpdate};

use crate::app::CrewApp;
use crate::navsection::NavSection;
use crate::pane::PaneContent;

const ROOT: NodeId = NodeId(0);
/// The activity bar; its buttons follow it, in [`NavSection::ALL`] order.
const BAR: NodeId = NodeId(2 << 32);

/// The button of section `NavSection::ALL[k]`.
pub(crate) fn section_node(k: usize) -> NodeId {
    NodeId(BAR.0 + 1 + k as u64)
}

/// The section whose button `id` is, if it is one: what a screen reader's Click presses.
pub(crate) fn section_at(id: NodeId) -> Option<NavSection> {
    (0..NavSection::ALL.len())
        .find(|&k| section_node(k) == id)
        .map(|k| NavSection::ALL[k])
}

/// The node of pane `i` (0-based, in the order the PANES list shows them).
pub(crate) fn pane_node(i: usize) -> NodeId {
    NodeId(1 + i as u64)
}

/// The text node under pane `i`: a range clear of every pane node.
pub(crate) fn text_node(i: usize) -> NodeId {
    NodeId((1 << 32) + i as u64)
}

/// What a screen reader is told, and nothing else: two snapshots that compare
/// equal need no update.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Snapshot {
    /// One label per pane — the PANES card's own two lines.
    pub labels: Vec<String>,
    pub focused: Option<usize>,
    /// The focused pane's visible rows as plain text.
    pub text: String,
    /// The activity bar is on screen, and the section whose panel is open (none collapsed).
    pub bar: Option<Option<NavSection>>,
}

impl Snapshot {
    pub(crate) fn of(app: &CrewApp) -> Self {
        let labels = app.panes.iter().map(label).collect();
        let focused = (app.focused < app.panes.len()).then_some(app.focused);
        let text = focused.map(|i| text_of(&app.panes[i])).unwrap_or_default();
        let open = (!app.config.nav_collapsed).then(|| app.nav_section());
        Self {
            labels,
            focused,
            text,
            bar: app.config.show_nav.then_some(open),
        }
    }
}

/// A pane's name: the nav card's first line, then its second when it has one
/// (the same `name_of` / `detail_of` the card draws from).
fn label(p: &crate::pane::Pane) -> String {
    // Without the card's elapsed-time chip, which ticks and would make every
    // second an update.
    match crate::panestate::detail_of(p) {
        Some(d) => format!(
            "{}, {}",
            crate::panestate::name_of(p),
            crate::panegist::split_time(&d).0
        ),
        None => crate::panestate::name_of(p),
    }
}

/// What the pane shows, read the way Cmd+C reads it. For a chat pane this builds its cells a
/// second time (the frame built them once); harmless, because the footer's animated readouts
/// (`readout::Counter::tick(target, now)`) are time-based: a repeat call reads the same
/// position, it does not step them.
fn text_of(p: &crate::pane::Pane) -> String {
    let (cols, rows) = (p.grid.cols, p.grid.rows);
    match &p.content {
        PaneContent::Terminal(t) => {
            use crew_term::TermModel;
            crate::clipboard::screen_text(&t.pty.cells(false), cols, rows)
        }
        _ => crate::clipboard::rendered_text(&p.cells(true), cols, rows),
    }
}

/// The whole tree for `s`: window -> panes, and under the focused pane its text.
pub(crate) fn update(s: &Snapshot) -> TreeUpdate {
    let mut root = Node::new(Role::Window);
    root.set_label("Crew");
    let panes = (0..s.labels.len()).map(pane_node);
    root.set_children(
        s.bar
            .map(|_| BAR)
            .into_iter()
            .chain(panes)
            .collect::<Vec<_>>(),
    );
    let mut nodes = vec![(ROOT, root)];
    if let Some(open) = s.bar {
        let mut bar = Node::new(Role::Toolbar);
        bar.set_label("Activity bar");
        bar.set_children(
            (0..NavSection::ALL.len())
                .map(section_node)
                .collect::<Vec<_>>(),
        );
        nodes.push((BAR, bar));
        for (k, sec) in NavSection::ALL.into_iter().enumerate() {
            let mut b = Node::new(Role::Button);
            let name = sec.as_str();
            b.set_label(format!("{}{}", name[..1].to_ascii_uppercase(), &name[1..]));
            b.add_action(Action::Click);
            if open == Some(sec) {
                b.set_selected(true);
            }
            nodes.push((section_node(k), b));
        }
    }
    for (i, l) in s.labels.iter().enumerate() {
        let mut n = Node::new(Role::Group);
        n.set_label(l.as_str());
        if s.focused == Some(i) {
            n.set_children(vec![text_node(i)]);
            let mut t = Node::new(Role::Document);
            t.set_value(s.text.as_str());
            nodes.push((text_node(i), t));
        }
        nodes.push((pane_node(i), n));
    }
    let mut info = TreeInfo::new(ROOT);
    info.toolkit_name = Some("crew".into());
    TreeUpdate {
        nodes,
        tree: Some(info),
        tree_id: TreeId::ROOT,
        focus: s.focused.map_or(ROOT, pane_node),
    }
}

#[cfg(test)]
#[path = "a11ytree_tests.rs"]
mod tests;
