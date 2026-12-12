//! A text size other than the window's, for one pane's content.
//!
//! The window has one cell, and the frames, the nav and every pop-up are
//! measured in it. A pane can set its CONTENT at another size (`/font
//! pane`): its scene carries a [`TextSize`] and [`build_scene`] measures
//! that scene in it — cells, rules, corners and the text's own shaping —
//! while every other scene keeps the window's.
//!
//! [`build_scene`]: crate::scene
use crate::celltext::{cell_metrics, FontParams};

/// A font size and the cell it makes, measured the way the window's own is
/// ([`cell_metrics`]), so a pane at the window's size is drawn exactly as
/// one with no size of its own.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextSize {
    /// The size asked for, in physical px.
    pub px: f32,
    /// What the face is shaped at: `px` times the face's size adjust.
    shaped: f32,
    /// The cell, `(w, h)` in physical px.
    pub cell: (f32, f32),
}

impl TextSize {
    /// `px` with `leading` and the face's `glyph_scale` (both the window's).
    pub fn measured(px: f32, leading: f32, glyph_scale: f32) -> Self {
        Self {
            px,
            shaped: px * glyph_scale,
            cell: cell_metrics(px, leading),
        }
    }

    /// The window's `params` at this size.
    pub(crate) fn params(&self, params: &FontParams) -> FontParams {
        FontParams {
            font_size: self.shaped,
            line_height: self.cell.1,
            cell_w: self.cell.0,
            ..params.clone()
        }
    }
}

/// The cell and font params scene `font` is built in: its own size's, or the
/// window's `cell` and `params` when it has none.
pub(crate) fn resolve<'a>(
    font: Option<TextSize>,
    params: &'a FontParams,
    cell: (f32, f32),
) -> (std::borrow::Cow<'a, FontParams>, (f32, f32)) {
    match font {
        Some(t) => (std::borrow::Cow::Owned(t.params(params)), t.cell),
        None => (std::borrow::Cow::Borrowed(params), cell),
    }
}

#[cfg(test)]
#[path = "textsize_tests.rs"]
mod tests;
