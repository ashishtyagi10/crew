//! Rich-text buffer builder for CellGrid.
use std::cell::RefCell;
use std::collections::HashMap;

use glyphon::cosmic_text::fontdb;
use glyphon::{Attrs, Buffer, Color, Family, FontSystem, Metrics, Shaping, Style, Weight, Wrap};
use unicode_width::UnicodeWidthChar;

use crate::cellgrid::CellView;
use crate::scriptrun::{RunSpec, Runs};
use crew_theme::marks::Marks;

/// Font metrics shared across all pane buffers.
#[derive(Clone)]
pub(crate) struct FontParams {
    pub font_size: f32,
    pub line_height: f32,
    /// The fixed cell advance every glyph is snapped to (see [`cell_metrics`]).
    pub cell_w: f32,
    /// Chosen family name; `None`/empty falls back to the system monospace.
    pub family: Option<String>,
    /// Base weight for non-bold text (CSS scale; 400 normal, 500 medium).
    /// Light themes use 500 so ink reads crisp on a bright page; bold cells
    /// always shape at `Weight::BOLD` regardless.
    pub weight: u16,
    /// CoreText-style smoothing strength (0–255, 0 = off). Rides in every
    /// glyph's cache-key flags so `presmooth` can see it per glyph and a
    /// live change re-keys (and thus re-rasterizes) everything.
    pub smooth: u8,
    /// Text-gamma amount (0–255, 0 = off) — how much of the encoded
    /// blend's gamma error [`crate::textgamma`] takes back. Rides in the
    /// cache-key flags beside `smooth`, for the same reason.
    pub gamma: u8,
    /// Whether the font's own ligature lookups run (see [`crate::ligature`]).
    pub ligatures: bool,
    /// Whether the PAGE is dark, i.e. its own ink is light. Styled runs
    /// derive their polarity from their own fg/bg instead (a bright badge
    /// in a dark theme wants the bright answer); this is what blank cells
    /// are painted in, and it re-keys on a theme switch.
    pub dark: bool,
    /// The theme's own body pair, `(ink, page_bg)`. What
    /// [`crate::prewarm`] paints its working set in, so the keys it seeds
    /// are the keys body text actually looks up — a run's colours decide
    /// both the polarity of its coverage curve and how much of the
    /// correction it takes, and both ride in the cache key. Carried here
    /// rather than read from the global theme at the point of use, so the
    /// params a buffer was built with fully describe it.
    pub body: ((u8, u8, u8), (u8, u8, u8)),
}

/// Base text weight for every theme: Medium (500), so ink reads crisp and
/// substantial on both the bright paper pages and the dark newspaper pages.
/// (Dark pages used to keep Normal 400 — they now match light for a heavier,
/// more legible body.) `dark` is retained for the signature/hash key and a
/// possible future per-appearance split.
pub(crate) fn base_weight(_dark: bool) -> u16 {
    500
}

/// The cosmic-text `Family` for an optional family name (empty/`None` → system monospace).
pub(crate) fn family_from(opt: &Option<String>) -> Family<'_> {
    match opt {
        Some(name) if !name.is_empty() => Family::Name(name),
        _ => Family::Monospace,
    }
}

/// Build a new `Buffer` for one pane's cells at the given cols/rows.
/// The buffer is sized to `(w, h)` pixels and laid out as a cols×rows grid.
pub(crate) fn build_pane_buffer(
    font_system: &mut FontSystem,
    cells: &[CellView],
    cols: usize,
    rows: usize,
    w: f32,
    h: f32,
    params: &FontParams,
) -> Buffer {
    build_pane_text(font_system, cells, cols, rows, w, h, params).0
}

/// [`build_pane_buffer`], and the runs of joining script it left as spaces
/// for [`crate::scriptrun`] to draw whole.
pub(crate) fn build_pane_text(
    font_system: &mut FontSystem,
    cells: &[CellView],
    cols: usize,
    rows: usize,
    w: f32,
    h: f32,
    params: &FontParams,
) -> (Buffer, Vec<RunSpec>) {
    let mut buffer = Buffer::new(
        font_system,
        Metrics::new(params.font_size, params.line_height),
    );
    buffer.set_wrap(font_system, Wrap::None);
    buffer.set_size(font_system, Some(w), Some(h));
    // Snap every glyph advance to the fixed cell box, so the grid — and every
    // box-drawing border in it — stays identical whatever family is chosen
    // (fallback glyphs, bold runs and wide CJK/emoji included).
    //
    // Unit quirk: without cosmic-text's `monospace_fallback` feature (not in
    // its defaults, so compiled out of our glyphon build), the only effect of
    // `monospace_width` is to round each advance to the nearest multiple of
    // `monospace_width / font_size`. Passing `cell_w * font_size` makes that
    // quantum exactly one cell, which is the snapping we want; passing the
    // intuitive `cell_w` yields a ~cell_w/font_size quantum — advances stay
    // at the font's natural width and the text grid drifts off the quad grid
    // (verified by `bold_glyphs_snap_to_the_same_cell_advance`).
    buffer.set_monospace_width(font_system, Some(params.cell_w * params.font_size));

    let mut runs = fill_rich_text(&mut buffer, font_system, cells, cols, rows, params);
    // First sighting of a misbehaving glyph: measure it from the shaped
    // layout, cache its correction, and rebuild this buffer with it applied.
    // Steady-state frames hit the cache inside `fill_rich_text` directly.
    // Two rebuilds, not one `||`: banishing a face CHANGES what the next
    // shape produces, so the advances `detect_corrections` measures have to
    // come from a layout the banished face is already out of. Short-circuiting
    // skipped detection entirely on the frame that banished, which is the
    // first frame a fresh `FontSystem` ever draws.
    if banish_broken_faces(&buffer, font_system) {
        runs = fill_rich_text(&mut buffer, font_system, cells, cols, rows, params);
    }
    if detect_corrections(&buffer, font_system, params) {
        runs = fill_rich_text(&mut buffer, font_system, cells, cols, rows, params);
    }
    (buffer, runs)
}

/// Extra letter-spacing (em units, added pre-rounding at shape time) that
/// lands a glyph's advance exactly on the `cells` columns it was placed in,
/// or `None` when the natural advance already rounds there. Needed because
/// the monospace rounding snaps to the NEAREST cell multiple: a glyph
/// narrower than half a cell (ComicMono Nerd Font Mono's `·`) rounds to a
/// ZERO advance and every glyph after it drifts one cell left; one wider than
/// 1.5 cells drifts the row right; and a full-width glyph under 1.5 cells
/// wide snaps to one column when the grid gave it two. Non-finite advances
/// (GB18030 Bitmap CJK quirk) are left alone.
fn cell_correction_em(a_em: f32, cell_em: f32, cells: u16) -> Option<f32> {
    let want = f32::from(cells) * cell_em;
    if !a_em.is_finite() || (a_em / cell_em).round() as i64 == i64::from(cells) {
        None
    } else {
        Some(want - a_em)
    }
}

thread_local! {
    /// `(family, wanted weight) → the weight that family can really shape`.
    /// See [`weight_in_family`]; a db scan per pane per frame would be silly,
    /// and the answer only changes when the font database does.
    static WEIGHT_CACHE: RefCell<HashMap<(String, u16), u16>> = RefCell::new(HashMap::new());

    /// `(family, weight, char) → letter-spacing correction` (em units;
    /// `None` = the glyph behaves, cached so it isn't re-measured). Filled by
    /// `detect_corrections` from real shaped layouts — the char may resolve
    /// through font FALLBACK (ComicMono Nerd Font Mono lacks `·` entirely,
    /// so it shapes from a proportional fallback face), which no query
    /// against the primary family can predict. Advances are a font property,
    /// independent of size, so the cache survives font-size changes.
    static CORRECTION_CACHE: RefCell<HashMap<(String, u16, char), Option<f32>>> =
        RefCell::new(HashMap::new());
}

/// How many cells a char is supposed to occupy, or `None` when it is not
/// eligible for correction at all. ASCII always shares the face's base
/// advance (that's what fixed-pitch means), so it never needs one; everything
/// else is measured against the grid it was placed on.
///
/// Wide glyphs were excluded here on the belief that they "keep their
/// existing two-cell behavior". They do not. `set_monospace_width` snaps to
/// the NEAREST cell multiple, and the CJK face the fallback reaches for at
/// weight 500 — the weight every light theme uses — advances under 1.5 cells,
/// so it snapped to ONE and drew a two-column character overlapping its
/// neighbour. It looked survivable only because the blank in the spacer
/// column made the row add up.
fn cells_for(c: char) -> Option<u16> {
    if c.is_ascii() {
        return None;
    }
    match UnicodeWidthChar::width(c) {
        Some(1) => Some(1),
        Some(2) => Some(2),
        _ => None,
    }
}

/// Cached letter-spacing correction for one cell's char, if known.
fn correction_for(params: &FontParams, c: char, weight: u16) -> Option<f32> {
    cells_for(c)?;
    let key = (params.family.clone().unwrap_or_default(), weight, c);
    CORRECTION_CACHE.with(|cache| cache.borrow().get(&key).copied().flatten())
}

/// Drop any face that shaped a glyph with a NON-FINITE advance or position,
/// and say whether anything was dropped (the caller re-shapes without it).
///
/// macOS ships `GB18030 Bitmap`, a bitmap-only face whose em is zero, so
/// every metric scaled out of it comes back infinite: the glyph's own
/// advance, every `x` after it on the row, and — three layers down, in the
/// shaper's subpixel binning — an `f32 as i32` that overflows and takes the
/// frame with it. One Japanese character in an agent's reply was enough, and
/// `cell_correction_em` cannot help: letter-spacing is ADDED to the advance,
/// and nothing finite fixes infinity. The face has to go.
///
/// Never crew's own embedded family — if that ever shaped like this the
/// answer is a broken build, not a fontless window.
fn banish_broken_faces(buffer: &Buffer, font_system: &mut FontSystem) -> bool {
    let mut bad: Vec<fontdb::ID> = Vec::new();
    for run in buffer.layout_runs() {
        for g in run.glyphs {
            if (g.w.is_finite() && g.x.is_finite()) || bad.contains(&g.font_id) {
                continue;
            }
            bad.push(g.font_id);
        }
    }
    bad.retain(|&id| {
        font_system.db().face(id).is_some_and(|f| {
            !f.families
                .iter()
                .any(|(n, _)| n == crew_theme::EMBEDDED_FAMILY)
        })
    });
    if bad.is_empty() {
        return false;
    }
    for id in bad {
        font_system.db_mut().remove_face(id);
    }
    // `db_mut` clears the font-MATCH cache on the way out, which is what the
    // re-shape reads; the shaped-run cache that would also need clearing is
    // off in this build (cosmic-text's `shape-run-cache` feature).
    true
}

/// Walk the shaped layout looking for glyphs whose rounded advance is not the
/// number of cells the grid placed them in (a narrow fallback glyph rounds to
/// ZERO and shifts the row left; an over-wide one rounds to two and shifts it
/// right; a full-width glyph can round to one when it was given two). Each
/// offender's natural advance is measured from the font that actually
/// shaped it and its correction cached. Returns whether anything new was
/// cached — i.e. whether the caller must rebuild the buffer.
fn detect_corrections(buffer: &Buffer, font_system: &mut FontSystem, params: &FontParams) -> bool {
    let cell_em = params.cell_w / params.font_size;
    // Collect offenders first: (char, weight, font_id, glyph_id).
    let mut offenders: Vec<(char, u16, u16, fontdb::ID, u16)> = Vec::new();
    for run in buffer.layout_runs() {
        let mut cluster = usize::MAX;
        for g in run.glyphs {
            // Only a cluster's first glyph is its cell's: the marks shaped
            // after it have no advance of their own to put right.
            if std::mem::replace(&mut cluster, g.start) == g.start {
                continue;
            }
            let Some(c) = run.text[g.start..g.end].chars().next() else {
                continue;
            };
            let Some(cells) = cells_for(c) else { continue };
            if (g.w / params.cell_w).round() as i64 == i64::from(cells) {
                continue;
            }
            offenders.push((c, cells, g.font_weight.0, g.font_id, g.glyph_id));
        }
    }
    let mut cached_new = false;
    for (c, cells, weight, font_id, glyph_id) in offenders {
        let key = (params.family.clone().unwrap_or_default(), weight, c);
        let known = CORRECTION_CACHE.with(|cache| cache.borrow().contains_key(&key));
        if known {
            continue;
        }
        let ls = font_system
            .get_font(font_id, fontdb::Weight(weight))
            .and_then(|font| {
                let a_em = font
                    .as_swash()
                    .glyph_metrics(&[])
                    .scale(1.0)
                    .advance_width(glyph_id);
                cell_correction_em(a_em, cell_em, cells)
            });
        cached_new |= ls.is_some();
        // Tradeoff: a `None` here (get_font failed, or the measured advance
        // rounds to one cell anyway) is cached permanently to prevent
        // detect/rebuild loops — that glyph stays as-is with no retry path.
        CORRECTION_CACHE.with(|cache| cache.borrow_mut().insert(key, ls));
    }
    cached_new
}

/// The weight `family` can actually shape, nearest to `want`.
///
/// **The bug this exists for:** cosmic-text answers a family+weight query by
/// *distance*, and a family with no face at the weight asked for loses to a
/// different family that has one. Six of the seventeen coding faces installed
/// on the machine this was found on — Cascadia Code, MonoLisa, Geist Mono,
/// Google Sans Code, ComicMono, Operator Mono — ship Regular and Medium and
/// no Bold, so every bold cell in crew shaped from **Menlo**: the focused
/// pane's legend, an agent's `**emphasis**`, a code fence's header, all in a
/// different typeface from the text around them, and only on the panes that
/// happened to be bold. A weight a family does not have is not a request it
/// can answer, so crew stops making it: bold shapes at the heaviest weight
/// the family really has, and a single-weight face simply stays its own
/// weight rather than becoming somebody else's.
pub(crate) fn weight_in_family(
    font_system: &FontSystem,
    family: &Option<String>,
    want: u16,
) -> Weight {
    let Some(name) = family.as_deref().filter(|f| !f.is_empty()) else {
        // No family means the monospace default, which is the family crew
        // embeds — and it ships every weight it is ever asked for.
        return Weight(want);
    };
    let key = (name.to_string(), want);
    if let Some(w) = WEIGHT_CACHE.with(|c| c.borrow().get(&key).copied()) {
        return Weight(w);
    }
    let best = font_system
        .db()
        .faces()
        .filter(|f| f.families.iter().any(|(n, _)| n.eq_ignore_ascii_case(name)))
        .map(|f| f.weight.0)
        // Nearest to what was asked for, the heavier one on a tie: bold
        // should still be as bold as the family can be.
        .min_by_key(|&w| (w.abs_diff(want), u16::MAX - w))
        .unwrap_or(want);
    WEIGHT_CACHE.with(|c| c.borrow_mut().insert(key, best));
    Weight(best)
}

/// Per-column styling key, used to coalesce horizontally-adjacent cells that
/// share a style into one shaping span. `Default` = an empty cell (rendered as a
/// space in the buffer's default attrs).
#[derive(PartialEq)]
enum RunKey {
    Default,
    /// fg, bold, italic, letter-spacing correction (f32 bits — `None` for
    /// glyphs whose natural advance already snaps to their cell), whether the
    /// cell paints light ink on a darker ground, and how much of the
    /// configured gamma correction this run's own colours ask for. The last
    /// two are not styles: they are which way [`crate::textgamma`] bends this
    /// run's coverage curve and how far, and runs split on both so a bright
    /// badge in a dark theme, and a muted comment beside solid body text, each
    /// get the correction their own colours ask for.
    Styled((u8, u8, u8), bool, bool, Option<u32>, bool, u8),
}

/// Fill an existing `Buffer` with rich-text spans for `cells` laid out in cols×rows.
///
/// The whole grid is built into a single text `String`, and runs of adjacent
/// cells that share styling collapse into one span. This avoids the previous
/// one-`String`-and-one-span-per-cell layout (10k+ heap allocations per pane per
/// frame on a large grid), cutting both allocations and shaping spans sharply.
///
/// Cells of a script that joins its letters go in as spaces, and come back as
/// the runs [`crate::scriptrun`] draws whole.
pub(crate) fn fill_rich_text(
    buffer: &mut Buffer,
    font_system: &mut FontSystem,
    cells: &[CellView],
    cols: usize,
    rows: usize,
    params: &FontParams,
) -> Vec<RunSpec> {
    let fam = family_from(&params.family);
    let base = weight_in_family(font_system, &params.family, params.weight);
    // What "bold" means in THIS family (see `weight_in_family`).
    let bold = weight_in_family(font_system, &params.family, Weight::BOLD.0);
    // Bucket cells into a single flat rows×cols grid — one allocation per pane
    // per frame, instead of a Vec-of-Vecs (one inner Vec allocated per row).
    let mut grid: Vec<Option<&CellView>> = vec![None; rows * cols];
    for cell in cells {
        let r = cell.row as usize;
        let c = cell.col as usize;
        if r < rows && c < cols {
            grid[r * cols + c] = Some(cell);
        }
    }

    // Blank cells sit on the page, so the page's own body pair is theirs —
    // the same polarity AND the same share of the coverage correction that
    // ordinary text on this page takes. (Keying them off the unscaled amount
    // instead would mint a second set of atlas entries for the space, which
    // has no ink to correct in the first place.)
    let default_flags = crate::smoothing::text_flags(
        params.smooth,
        crate::textgamma::amount_for(params.gamma, params.body.0, params.body.1),
        params.dark,
    );
    let default_attrs = crate::ligature::shape(
        Attrs::new()
            .family(fam)
            .weight(base)
            .cache_key_flags(default_flags),
        params.ligatures,
    );

    // Build the entire buffer text once, recording `(start, end, key)` byte
    // ranges into it; consecutive same-key cells extend the current run.
    let mut text = String::with_capacity(rows * (cols + 1));
    let mut runs: Vec<(usize, usize, RunKey)> = Vec::new();
    let mut joined = Runs::default();
    for row_i in 0..rows {
        // Set after a full-width character: the column its second half sits in
        // carries no cell of its own (the terminal drops alacritty's spacer,
        // and every in-app widget places one `CellView` per character), and
        // the blank this loop would otherwise put there gives a TWO-cell
        // character a THREE-cell advance — pushing the rest of the row one
        // cell right per wide glyph, which is what turned a line of Japanese
        // into `日 本 語`. A cell that IS there wins: that is malformed input,
        // and dropping content is worse than drifting.
        let mut in_wide_tail = false;
        for c in 0..cols {
            let at = grid[row_i * cols + c];
            if std::mem::take(&mut in_wide_tail) && at.is_none() {
                continue;
            }
            let (ch, marks, key) = match at {
                Some(cell) => {
                    let w = if cell.bold { bold.0 } else { base.0 };
                    let light = crate::textgamma::light_ink(cell.fg, cell.bg);
                    let gamma = crate::textgamma::amount_for(params.gamma, cell.fg, cell.bg);
                    let after = c + usize::from(crate::cellcols::cell_cols(cell.c, &cell.marks));
                    let next = (after < cols).then(|| grid[row_i * cols + after]).flatten();
                    if joined.take(cell, next.map(|n| n.c), w, light, gamma) {
                        (' ', Marks::default(), RunKey::Default)
                    } else {
                        if cell.c == ' ' && cell.marks.is_empty() {
                            joined.blank(cell.row, cell.col);
                        }
                        // Spacing lands on every glyph of a cluster, its
                        // marks too, so a cell carrying marks keeps the
                        // advance it has.
                        let ls =
                            correction_for(params, cell.c, w).filter(|_| cell.marks.is_empty());
                        let key = RunKey::Styled(
                            cell.fg,
                            cell.bold,
                            cell.italic,
                            ls.map(f32::to_bits),
                            light,
                            gamma,
                        );
                        (cell.c, cell.marks, key)
                    }
                }
                None => {
                    joined.blank(row_i as u16, c as u16);
                    (' ', Marks::default(), RunKey::Default)
                }
            };
            in_wide_tail = crate::cellcols::cell_cols(ch, &marks) == 2;
            let start = text.len();
            text.push(ch);
            text.extend(marks.chars());
            match runs.last_mut() {
                Some((_, last_end, last_key)) if *last_key == key => *last_end = text.len(),
                _ => runs.push((start, text.len(), key)),
            }
        }
        if row_i + 1 < rows {
            let start = text.len();
            text.push('\n');
            runs.push((start, text.len(), RunKey::Default));
        }
    }

    let spans: Vec<(&str, Attrs<'_>)> = runs
        .iter()
        .map(|(s, e, key)| {
            let attrs = match key {
                RunKey::Default => default_attrs.clone(),
                RunKey::Styled(fg, is_bold, italic, ls, light, gamma) => {
                    let mut a = Attrs::new()
                        .family(fam)
                        .color(Color::rgb(fg.0, fg.1, fg.2))
                        .weight(if *is_bold { bold } else { base })
                        .cache_key_flags(crate::smoothing::text_flags(
                            params.smooth,
                            *gamma,
                            *light,
                        ));
                    a = crate::ligature::shape(a, params.ligatures);
                    if *italic {
                        a = a.style(Style::Italic);
                    }
                    if let Some(bits) = ls {
                        a = a.letter_spacing(f32::from_bits(*bits));
                    }
                    a
                }
            };
            (&text[*s..*e], attrs)
        })
        .collect();

    buffer.set_rich_text(font_system, spans, &default_attrs, Shaping::Advanced, None);
    joined.0
}

/// Cell width as a fraction of the font size. Family-independent on purpose
/// (see `cell_metrics`), and the ratio the embedded face is drawn to — see
/// `the_embedded_face_is_drawn_to_crew_s_own_cell_ratio`.
pub(crate) const CELL_W_RATIO: f32 = 0.6;

/// Cell height as a fraction of the font size, before the user's leading.
/// The ratio crew has always drawn at, and the one a `leading` of `normal`
/// keeps.
pub const CELL_H_RATIO: f32 = 1.25;

/// The fixed cell box for a font size: `(cell_w, cell_h)` =
/// `(CELL_W_RATIO, leading) × font_size`, rounded to WHOLE pixels.
/// Deliberately independent of the font family — glyphs are snapped to this
/// advance at layout time (see [`build_pane_buffer`]) — so switching fonts
/// never moves a pane, a border, or the grid. `font_size` arrives in physical
/// pixels, so rounding puts every column, row, and glyph advance on a pixel
/// boundary — no half-pixel smear on the text or the box-drawing borders.
///
/// Only the HEIGHT takes the leading. Widening the cell with it would space
/// the letters of every word apart, which is a different typographic decision
/// wearing the same name; what the reader is asking for is air between lines.
pub(crate) fn cell_metrics(font_size: f32, leading: f32) -> (f32, f32) {
    (
        (font_size * CELL_W_RATIO).round().max(1.0),
        (font_size * leading).round().max(1.0),
    )
}

#[cfg(test)]
#[path = "celltext_tests.rs"]
mod tests;
#[cfg(test)]
#[path = "weightfit_tests.rs"]
mod weightfit_tests;
