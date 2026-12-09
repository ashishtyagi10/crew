//! A pane for tests, with every field at its everyday value, so a test writes
//! only what it is about: `Pane { name: …, ..blank(content, grid) }`.
use crew_term::GridSize;

use crate::pane::{Pane, PaneContent};

/// `content` at `grid`, at the placeholder rect, born at 0, with a fresh uid.
pub(crate) fn blank(content: PaneContent, grid: GridSize) -> Pane {
    Pane {
        glide: crate::glide::Glide::default(),
        content,
        grid,
        rect: crate::spawn::PLACEHOLDER_RECT,
        label: None,
        name: None,
        dir: None,
        activity: false,
        bell: false,
        hidden: false,
        attention: None,
        born_ms: 0,
        uid: crate::paneaddr::next_uid(),
        zoom: None,
        tab: 0,
    }
}
