//! One rendering of a document, and everything it was made for.
/// Wrapped lines for the last width this pane rendered at. Rebuilt on a width
/// change, a reload, or the `s` toggle — never per frame.
pub(crate) struct ViewCache {
    pub cols: u16,
    pub raw: bool,
    pub lines: Vec<crate::chatbody::CardLine>,
    /// Rows `]` / `[` step between, in this rendering (see
    /// [`super::outline`]). Empty for a rung with no structure to step.
    pub marks: Vec<super::outline::Mark>,
    /// Pictures this rendering reserved room for (`![alt](src)`), in rendered rows — filled by the
    /// markdown rung, empty elsewhere. Cached: the rows are a property of THIS wrap at THIS width.
    pub pictures: Vec<crate::chatmd::Picture>,
    /// Columns the blame gutter claimed in this rendering. Part of the cache key in spirit:
    /// turning blame on or off changes the width the text was wrapped at, so the cache must be
    /// rebuilt, not merely re-decorated.
    pub blame_w: usize,
    /// Columns the diagnostics margin claimed — a cache key like `blame_w`.
    pub lsp_w: usize,
    /// Whether this rendering is the side-by-side review. Part of the cache key for the same
    /// reason `blame_w` is: the two rungs wrap at different widths, so one cannot become the other.
    pub split: bool,
    /// Whether the invisibles were revealed in this rendering. Part of the cache key: the toggle
    /// changes the TEXT (a revealed tab wears an arrow in its first column), so the rendering
    /// has to be rebuilt, not recoloured.
    pub invisibles: bool,
    /// The theme the ink in `lines` was taken from — a cache key because the lines carry BAKED
    /// colours, and a `/theme` (or dusk, or the OS) used to leave every open viewer in the old
    /// palette until a resize.
    pub theme: crew_theme::ThemeId,
    /// The block the caret reveals ([`crate::md::reveal`]), a key; and the byte it was answered for.
    pub reveal: Option<crate::md::reveal::Reveal>,
    pub reveal_for: Option<u32>,
}
