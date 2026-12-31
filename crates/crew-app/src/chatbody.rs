//! Message-body layout for the card view: message text renders through the
//! shared `md` engine (headings, bold/italic, links, lists, fenced code as a
//! solid FIELD — one tinted rectangle with the language as a badge on its
//! first row and a blank row closing it, see `chatfield`/`fencebadge` — a
//! pictured image, wrapped tables, ...). `chatmd` maps the engine's styled,
//! char-wrapped `MdLine`s to this module's display-width-wrapped `CardLine`s.

pub(crate) type Color = (u8, u8, u8);

/// One cell of a card line. `bg: None` means the pane's page background.
/// `link` carries the URL a markdown link span resolves to, so `clickopen`'s
/// click hit-test can recover it without re-parsing the message.
#[derive(Clone)]
pub(crate) struct CardCell {
    pub c: char,
    pub fg: Color,
    pub bold: bool,
    pub italic: bool,
    /// `~~struck~~`: a rule through the glyph (`Deco::strike` at the renderer).
    pub strike: bool,
    pub bg: Option<Color>,
    /// The URL a markdown link span resolves to; read by `clickopen`'s click
    /// hit-test (`chatview::link_at`) to recover it without re-parsing.
    pub link: Option<std::sync::Arc<str>>,
    /// The byte in the SOURCE this character came from, when it came from one
    /// verbatim (see [`crate::md::source`]). `None` for a character the
    /// renderer added — a bullet, a table rule, a code field's border, the
    /// space a soft break became — and those are exactly the places a cursor
    /// cannot go, because there is nothing there to type into.
    pub src: Option<u32>,
    /// Row `i` of the box a chat card paints a picture into, when this blank
    /// cell is one of that box's (see `chatimage::box_lines`); the paint pass
    /// reads the box back off the placed lines through it. `None` for every
    /// cell that is a character.
    pub pic: Option<u16>,
    /// An inline code chip's cell: its wash is a capsule of its own on its
    /// row (`CellView::mark`) — `w` over `/` in a table read as one tall pill.
    pub mark: bool,
    /// Whether this is the message's text or the layout's (see `chatlay`).
    pub lay: crate::chatlay::Lay,
}

/// One rendered line of a message card.
pub(crate) type CardLine = Vec<CardCell>;

/// A cell on the page background.
pub(crate) fn plain(c: char, fg: Color, bold: bool) -> CardCell {
    CardCell {
        c,
        fg,
        bold,
        italic: false,
        strike: false,
        bg: None,
        link: None,
        src: None,
        pic: None,
        mark: false,
        lay: Default::default(),
    }
}

/// Lay out one message body through the shared markdown engine: prose,
/// headings, links and lists styled, fenced code blocks bordered + dimmed.
/// Lines are indented one column under the card's `▍sender` header.
/// When `source` is true, shows raw text without markdown rendering. No
/// working directory: a picture named by a relative path stays a named row.
pub(crate) fn body_lines(text: &str, cols: usize, fg: Color, source: bool) -> Vec<CardLine> {
    body_lines_at(text, cols, fg, source, None)
}

/// [`body_lines`] for a pane whose working directory is `cwd` — where a
/// picture's relative `src` resolves, so the card can paint it.
pub(crate) fn body_lines_at(
    text: &str,
    cols: usize,
    fg: Color,
    source: bool,
    cwd: Option<&std::path::Path>,
) -> Vec<CardLine> {
    // One column for the indent under the gutter and one kept on the right, so
    // a rule, a table or a word on the last column ends where the header, the
    // code fields and the composer's stroke end, not one past them.
    let width = cols.saturating_sub(2).max(1);
    if source {
        // Source mode: show raw text, newline-split + word-wrapped, all cells plain.
        return source_lines(text, width, fg);
    }
    // A swarm's record is rows of a table, not prose: it wraps with a hanging
    // indent markdown cannot give it (`chatswarmrec::card_lines`).
    if text.starts_with(crate::chatswarmrec::LEAD) {
        return crate::chatswarmrec::card_lines(text, width, fg);
    }
    // A checked `/review` draws its findings as chips (`chatfinding`).
    if crate::chatfinding::is_review(text) {
        return crate::chatfinding::card_lines(text, cols, fg, cwd);
    }
    // Markdown mode: render through the markdown engine.
    let md_lines = crate::md::render_chat(text, width);
    crate::chatmd::map_chat(md_lines, width, fg, cwd)
}

/// Render text in source mode: newline-split, word-wrapped, all cells plain.
/// Each line is indented one column under the card's `▍sender` header.
fn source_lines(text: &str, width: usize, fg: Color) -> Vec<CardLine> {
    let mut out = Vec::new();
    for line_str in text.lines() {
        let chars: Vec<char> = line_str.chars().collect();
        let wrap_indices = crate::chatlayout::wrap_indices(&chars, width);
        for (start, end) in wrap_indices {
            let mut line = Vec::new();
            line.push(plain(' ', fg, false)); // indentation
            for &c in &chars[start..end] {
                line.push(plain(c, fg, false));
            }
            if let Some(cell) = line.get_mut(1).filter(|_| start > 0) {
                cell.lay = crate::chatlay::Lay::on(&chars[..start]);
            }
            out.push(line);
        }
    }
    if out.is_empty() {
        out.push(vec![plain(' ', fg, false)]); // ensure at least one empty line
    }
    out
}

#[cfg(test)]
#[path = "chatbody_tests.rs"]
mod tests;
