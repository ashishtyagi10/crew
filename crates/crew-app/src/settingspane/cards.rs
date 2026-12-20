//! Per-card field placement for the settings form — the Appearance / Canvas /
//! Window / Notifications builders behind `form::layout`. Split from `form.rs` for the
//! 200-line cap when the Smoothing picker grew the Appearance card.
use ratatui::layout::Rect;

use super::fit::min_cols;
use super::form::TEXTAREA_ROWS;
use super::Field;

/// Place `a` and `b` on one row when both fit half of `iw`, otherwise stack
/// them. Returns the rows consumed (3 paired, 6 stacked).
///
/// The pairing decision belongs to the WIDTH, not to the field (see
/// [`super::fit`]): a field pinned to full width by hand is correct at the
/// pane width someone happened to test and wasteful at every other. Both
/// halves are checked, since a row is only as pairable as its wider half.
fn lone(rects: &mut Vec<(Field, Rect)>, ix: u16, iw: u16, cy: u16, f: Field) {
    // A field with nothing beside it still wants to look like the paired ones
    // — but only while a half actually carries it. `Min secs` sat at a hard
    // half and clipped its own legend below about 70 columns.
    let half = iw.saturating_sub(2) / 2;
    let w = if half >= min_cols(f) { half } else { iw };
    rects.push((f, Rect::new(ix, cy, w, 3)));
}

fn pair(rects: &mut Vec<(Field, Rect)>, ix: u16, iw: u16, cy: u16, a: Field, b: Field) -> u16 {
    let half = iw.saturating_sub(2) / 2;
    if half >= min_cols(a) && half >= min_cols(b) {
        rects.push((a, Rect::new(ix, cy, half, 3)));
        // The right box takes what is left, so on an odd width it ends where
        // a full-width field does rather than a column short of it.
        rects.push((b, Rect::new(ix + half + 2, cy, iw - half - 2, 3)));
        return 3;
    }
    rects.push((a, Rect::new(ix, cy, iw, 3)));
    rects.push((b, Rect::new(ix, cy + 3, iw, 3)));
    6
}

/// Appearance card fields — the typeface and the colours the page is made of;
/// returns the card height (content + border).
pub(super) fn appearance(rects: &mut Vec<(Field, Rect)>, x: u16, y: u16, w: u16) -> u16 {
    let (ix, iw) = inner(x, w);
    let mut cy = y + 1;
    rects.push((Field::FontFamily, Rect::new(ix, cy, iw, 3)));
    cy += 3;
    lone(rects, ix, iw, cy, Field::FontSize);
    cy += 3;
    cy += pair(rects, ix, iw, cy, Field::Smooth, Field::FontGamma);
    rects.push((Field::Theme, Rect::new(ix, cy, iw, 3)));
    cy += 3;
    rects.push((Field::Accent, Rect::new(ix, cy, iw, 3)));
    cy += 3;
    rects.push((Field::Ligatures, Rect::new(ix, cy, iw, 1)));
    cy += 1;
    cy + 1 - y
}

/// Canvas card fields — how crew DRAWS what the appearance card coloured:
/// the depth of a card, how it moves, how tightly it is packed, and the marks
/// it wears. Split out of `appearance` when the form learned to balance its
/// columns: one card holding twenty fields is one column that cannot be
/// balanced against anything, and these were always a second subject.
pub(super) fn canvas(rects: &mut Vec<(Field, Rect)>, x: u16, y: u16, w: u16) -> u16 {
    let (ix, iw) = inner(x, w);
    let mut cy = y + 1;
    cy += pair(rects, ix, iw, cy, Field::Glass, Field::Motion);
    cy += pair(rects, ix, iw, cy, Field::Density, Field::Leading);
    cy += pair(rects, ix, iw, cy, Field::Contrast, Field::ShapeCues);
    // Paired when both fit half the card, stacked when they do not: the
    // gradient's values are words, which `pair` measures rather than guesses.
    cy += pair(rects, ix, iw, cy, Field::Gradient, Field::Backdrop3d);
    for f in [
        Field::BorderMarks,
        Field::Invisibles,
        Field::BoldBright,
        Field::Lsp,
    ] {
        rects.push((f, Rect::new(ix, cy, iw, 1)));
        cy += 1;
    }
    cy + 1 - y
}

/// Window card fields; returns the card height.
pub(super) fn window(rects: &mut Vec<(Field, Rect)>, x: u16, y: u16, w: u16) -> u16 {
    let (ix, iw) = inner(x, w);
    let mut cy = y + 1;
    cy += pair(rects, ix, iw, cy, Field::NavWidth, Field::Scrollback);
    lone(rects, ix, iw, cy, Field::ClipboardRead);
    cy += 3;
    for f in [
        Field::ShowNav,
        Field::Maximized,
        Field::OptionMeta,
        Field::ConfirmClose,
        Field::ShellIntegration,
    ] {
        rects.push((f, Rect::new(ix, cy, iw, 1)));
        cy += 1;
    }
    cy + 1 - y
}

/// Resume card fields: whether `/restore` re-runs programs, and what a
/// resumed Claude Code does with skip-permissions. The trust rules
/// themselves are config-file only (`[resume.trust]`); returns the height.
pub(super) fn resume(rects: &mut Vec<(Field, Rect)>, x: u16, y: u16, w: u16) -> u16 {
    let (ix, iw) = inner(x, w);
    let mut cy = y + 1;
    rects.push((Field::Resume, Rect::new(ix, cy, iw, 1)));
    cy += 1;
    lone(rects, ix, iw, cy, Field::ResumeSkipPerms);
    cy += 3;
    cy + 1 - y
}

/// Notifications card fields; returns the card height.
pub(super) fn notifications(rects: &mut Vec<(Field, Rect)>, x: u16, y: u16, w: u16) -> u16 {
    let (ix, iw) = inner(x, w);
    let mut cy = y + 1;
    for f in [
        Field::Notify,
        Field::NotifyAgentDone,
        Field::NotifyBell,
        Field::NotifyOs,
        Field::NotifyExit,
    ] {
        rects.push((f, Rect::new(ix, cy, iw, 1)));
        cy += 1;
    }
    lone(rects, ix, iw, cy, Field::NotifyMinSecs);
    cy += 3;
    rects.push((
        Field::NotifyPatterns,
        Rect::new(ix, cy, iw, 2 + TEXTAREA_ROWS),
    ));
    cy += 2 + TEXTAREA_ROWS;
    cy + 1 - y
}

/// Usage card fields; returns the card height. Its own card rather than a
/// tail on NOTIFICATIONS: these are the footer's budget bars, which have
/// nothing to do with being told a command finished.
pub(super) fn usage(rects: &mut Vec<(Field, Rect)>, x: u16, y: u16, w: u16) -> u16 {
    let (ix, iw) = inner(x, w);
    let cy = y + 1;
    let rows = pair(rects, ix, iw, cy, Field::Budget5h, Field::Budget7d);
    lone(rects, ix, iw, cy + rows, Field::TaskBudget);
    cy + rows + 3 + 1 - y
}

/// Content inset inside a card border: x + 2, width − 4.
fn inner(x: u16, w: u16) -> (u16, u16) {
    (x + 2, w.saturating_sub(4))
}

#[cfg(test)]
mod tests {
    /// Paired fields end where a full-width field does, on an odd width as
    /// well as an even one — the right box was a column short on odd ones.
    #[test]
    fn a_pair_ends_where_a_full_field_does() {
        use super::super::Field;
        for w in 60u16..90 {
            let mut rects = Vec::new();
            super::appearance(&mut rects, 0, 0, w);
            let right = |f: Field| rects.iter().find(|(g, _)| *g == f).map(|(_, r)| r.right());
            let full = right(Field::FontFamily).unwrap();
            assert_eq!(
                right(Field::FontGamma),
                Some(full),
                "{w}: the pair's right box"
            );
        }
    }
}
