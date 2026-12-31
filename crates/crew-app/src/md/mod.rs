//! Markdown model shared by the parser and the layout/render pass. Kept
//! intentionally dumb: no wrapping, no color — just parsed structure and
//! inline styling.
mod blockmemo;
mod blockseam;
mod codeblock;
pub(crate) mod dashbreak;
#[cfg(test)]
#[path = "dashwrap_tests.rs"]
mod dashwrap_tests;
mod footnote;
pub(crate) mod heading;
mod layout;
mod memo;
mod parse;
pub(crate) mod picture;
pub(crate) mod reveal;
mod revealrows;
mod source;
#[cfg(test)]
#[path = "source_tests.rs"]
mod source_tests;
pub(crate) mod syntax;
mod syntaxdiff;
mod syntaxlang;
mod syntaxword;
mod tasklist;

/// A column's alignment, as the table's own `|---|---:|:--:|` row declares
/// it. Discarded until now: the delimiter row is the only thing in the table
/// syntax that exists purely to say how a column reads, and an agent asked
/// for a comparison writes `---:` under every number it means you to compare.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(crate) enum ColAlign {
    #[default]
    Left,
    Right,
    Center,
}

impl From<pulldown_cmark::Alignment> for ColAlign {
    fn from(a: pulldown_cmark::Alignment) -> Self {
        match a {
            pulldown_cmark::Alignment::Right => Self::Right,
            pulldown_cmark::Alignment::Center => Self::Center,
            // `None` is the unstyled column, which reads left like text does.
            _ => Self::Left,
        }
    }
}

/// Parses `text` and lays it out into wrapped, styled lines ready to draw at
/// `cols` columns. Never panics, regardless of input. CommonMark semantics:
/// a single line break (soft break) joins with a space — the right default
/// for a future file/document viewer, where source text is often hard-wrapped.
pub(crate) fn render(text: &str, cols: usize) -> Vec<MdLine> {
    layout::lines(parse::parse(text), cols)
}

/// [`render`], with the block `r` drawn as the markdown it is written in — the editor's view
/// of the block its caret is in (see [`reveal`]).
pub(crate) fn render_revealed(text: &str, cols: usize, r: Option<reveal::Reveal>) -> Vec<MdLine> {
    // The render without a reveal is the same for every block an editing caret crosses: kept
    // per version of the text and width ([`memo`]), and the reveal spliced onto a copy.
    match r {
        Some(r) => reveal::apply((*memo::render(text, cols)).clone(), text, r, cols),
        // A reader has no caret to move: one render, no hash, no copy.
        None => render(text, cols),
    }
}

/// Same as `render`, but for chat message bodies: a single line break stays
/// a line break, since in chat prose pressing Enter means "new line", not
/// CommonMark's "soft break, join with a space".
pub(crate) fn render_chat(text: &str, cols: usize) -> Vec<MdLine> {
    layout::lines(parse::parse_with(text, true), cols)
}

/// Table layout for non-markdown callers (the viewer's CSV rung): column
/// widths, padded cells and the header rule, over spans the caller builds.
pub(crate) fn table_lines(
    header: Vec<Vec<MdSpan>>,
    rows: Vec<Vec<Vec<MdSpan>>>,
    cols: usize,
) -> Vec<MdLine> {
    layout::table_lines(header, rows, cols)
}

/// Per-span inline styling. Independent bits so they can combine freely
/// (`**bold _italic_**` yields a span with both `bold` and `italic` set).
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub(crate) struct MdStyle {
    pub bold: bool,
    pub italic: bool,
    /// `~~struck~~` — drawn with a rule through it, never as italic.
    pub strike: bool,
    /// A `[^label]` reference — the small muted `[1]` in the prose, which the
    /// trailing footnote block answers (see [`footnote`]).
    pub footnote: bool,
    pub code: bool,  // inline code span
    pub heading: u8, // 0 = body text, 1..=6 = heading level
    /// A structural marker glyph — a list bullet/ordinal or a blockquote bar
    /// — rather than authored content. The chat renderer colours markers
    /// separately from the text they introduce.
    pub marker: bool,
    /// A cell of a table's HEADER row. The row is already bold, but so is
    /// `**prose**`; this is what lets the chat renderer tint the header
    /// without tinting every bold word in the table's body.
    pub table_head: bool,
    /// A table's column separator `│`: drawn in the rule's colour, so it
    /// meets the header rule's `┼` in one colour rather than a seam.
    pub rule: bool,
    /// What this run of a fenced code block is — comment, string, keyword —
    /// so the chat renderer can colour inside code rather than painting the
    /// whole block one colour. `Plain` everywhere outside a fence, except
    /// task-list items: a checked ✓ carries `Added` (green), its text
    /// `Comment` (dim) — see `tasklist`.
    pub token: syntax::Token,
    /// Whether a wrapped row's first span goes on from the row above, or a
    /// mark is only the layout's (see `chatlay`).
    pub lay: crate::chatlay::Lay,
}

/// A run of text sharing one style, optionally linking to a URL.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct MdSpan {
    pub text: String,
    pub style: MdStyle,
    pub link: Option<String>, // absolute URL this span links to
    /// Byte offset in the SOURCE where this span's first character begins —
    /// `None` when the text is not a verbatim copy of its source (see
    /// [`source`]). Split with the span when a line wraps, so the offset a
    /// rendered character carries is the byte it came from however the
    /// document was laid out. This is what a cursor in the render is.
    pub src: Option<u32>,
}

/// What a rendered line represents, so the chat pane knows how to draw it
/// (code lines get a background, rules get a divider glyph, ...).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum LineKind {
    Body,
    Quote,      // a line of blockquote prose (bar + quoted text)
    CodeHeader, // the fence's language label; drawn on the code field
    Code,       // verbatim code content (chat draws it on code_bg)
    CodeFooter, // the field's closing blank row
    Rule,       // horizontal rule
    Blank,      // paragraph separator
    /// One row of the box a `![alt](src)` picture is drawn into: `i` of `n`,
    /// so a renderer seeing only part of the block still knows the whole of
    /// it (see [`picture`]).
    Picture {
        i: u16,
        n: u16,
    },
}

/// One wrapped, drawable line of a rendered markdown document.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct MdLine {
    pub spans: Vec<MdSpan>,
    pub kind: LineKind,
}
