//! Char-count word-wrap and hard-truncation primitives shared by prose,
//! list and table layout. Split out of `layout.rs` to keep that file under
//! its line budget.
use crate::chatlay::Lay;
use crate::md::{MdSpan, MdStyle};

/// Below this width, wrapping degrades to a single hard-truncated line
/// rather than word-wrapping — narrow enough that hanging indents and
/// bullets wouldn't fit anyway.
const MIN_WRAP_COLS: usize = 4;

pub(in crate::md) fn plain_span(text: String) -> MdSpan {
    MdSpan {
        text,
        style: MdStyle::default(),
        link: None,
        src: None,
    }
}

/// A structural marker glyph (list bullet/ordinal, blockquote bar) rather
/// than authored content — `chatmd` colours these separately.
pub(super) fn marker_span(text: String) -> MdSpan {
    MdSpan {
        text,
        style: MdStyle {
            marker: true,
            ..MdStyle::default()
        },
        link: None,
        src: None,
    }
}

/// Hard-clamp `spans` to `cols` DISPLAY columns (CJK/emoji count 2 — the
/// unit every consumer renders against, and the unit the table's own
/// padding math accumulates), AND to `cols` chars (combining marks are
/// width 0, so a zero-width run must hit a bound too). A wide glyph
/// straddling the boundary is dropped, never split: a clamped line may
/// come up one column short, never land one over. The narrow-column degrade
/// path, and the clip for table lines that don't fit.
pub(super) fn truncate_spans(spans: Vec<MdSpan>, cols: usize) -> Vec<MdSpan> {
    let mut out = Vec::new();
    let (mut used, mut kept) = (0usize, 0usize);
    for s in spans {
        if used >= cols || kept >= cols {
            break;
        }
        let w = crate::chatwidth::str_w(&s.text);
        let len = s.text.chars().count();
        if used + w <= cols && kept + len <= cols {
            used += w;
            kept += len;
            out.push(s);
            continue;
        }
        let mut text = String::new();
        let src = s.src;
        for c in s.text.chars() {
            let cw = crate::chatwidth::char_w(c);
            if used + cw > cols || kept + 1 > cols {
                break;
            }
            used += cw;
            kept += 1;
            text.push(c);
        }
        if !text.is_empty() {
            out.push(MdSpan {
                text,
                style: s.style,
                link: s.link,
                // A clamp keeps the span's head, so it keeps its offset.
                src,
            });
        }
        break;
    }
    out
}

/// Word-wrap ranges (char offsets, half-open) over `full`, mirroring
/// `chatlayout::wrap_indices`' semantics but in char counts (layout never
/// tracks display width — that's the chat pane's job when it re-chunks).
fn wrap_ranges(full: &[char], cols: usize) -> Vec<(usize, usize)> {
    if cols == 0 || full.is_empty() {
        return vec![(0, full.len())];
    }
    let n = full.len();
    let mut ranges = Vec::new();
    let mut start = 0;
    while start < n {
        let max_end = (start + cols).min(n);
        if max_end == n {
            ranges.push((start, n));
            break;
        }
        match crate::md::dashbreak::dash_safe(
            full,
            start,
            full[start..max_end].iter().rposition(|&c| c == ' '),
            cols,
        ) {
            Some(p) if p > 0 => {
                ranges.push((start, start + p));
                start += p + 1;
            }
            // No space: a URL or a path. Break after its last `/ : _ - . ? & =`
            // in the back half of the row, so `…/that/wil` + `l/not/fit` is
            // `…/that/` + `will/not/fit`; with none, cut where the row ends.
            _ => {
                let row = &full[start..max_end];
                let end = row
                    .iter()
                    .rposition(|c| "/:_-.?&=".contains(*c))
                    .filter(|&q| q + 1 > row.len() / 2)
                    .map_or(max_end, |q| start + q + 1);
                ranges.push((start, end));
                start = end;
            }
        }
    }
    ranges
}

/// Cumulative char-count boundaries of `spans`: `bounds[i]` is the char
/// offset where span `i` starts, `bounds[len]` is the total char count.
pub(super) fn span_bounds(spans: &[MdSpan]) -> Vec<usize> {
    let mut bounds = Vec::with_capacity(spans.len() + 1);
    let mut total = 0;
    bounds.push(0);
    for s in spans {
        total += s.text.chars().count();
        bounds.push(total);
    }
    bounds
}

/// Slices `spans` to the char range `[s, e)`, splitting spans that straddle
/// the boundary so styling survives the cut.
pub(super) fn spans_for_range(
    spans: &[MdSpan],
    bounds: &[usize],
    s: usize,
    e: usize,
) -> Vec<MdSpan> {
    let mut out = Vec::new();
    for (i, sp) in spans.iter().enumerate() {
        let (sp_start, sp_end) = (bounds[i], bounds[i + 1]);
        let (lo, hi) = (s.max(sp_start), e.min(sp_end));
        if lo < hi {
            let skipped = lo - sp_start;
            let text: String = sp.text.chars().skip(skipped).take(hi - lo).collect();
            // The cut moves the span's head forward by the BYTES of the
            // characters it dropped — not by their count, or every wrapped
            // line after a non-ASCII character would point at the wrong byte.
            let dropped: usize = sp.text.chars().take(skipped).map(char::len_utf8).sum();
            out.push(MdSpan {
                text,
                style: sp.style,
                link: sp.link.clone(),
                src: sp.src.map(|s| s + dropped as u32),
            });
        }
    }
    out
}

/// Word-wraps one run of styled spans (no hard breaks inside) to `cols`,
/// returning the spans for each output line; a wrapped one says so (`Lay`).
pub(in crate::md) fn wrap_group(spans: &[MdSpan], cols: usize) -> Vec<Vec<MdSpan>> {
    if cols < MIN_WRAP_COLS {
        return vec![truncate_spans(spans.to_vec(), cols)];
    }
    let full: Vec<char> = spans.iter().flat_map(|s| s.text.chars()).collect();
    let bounds = span_bounds(spans);
    wrap_ranges(&full, cols)
        .into_iter()
        .map(|(s, e)| {
            let mut row = spans_for_range(spans, &bounds, s, e);
            if let Some(head) = row.first_mut().filter(|_| s > 0) {
                head.style.lay = Lay::on(&full[..s]);
            }
            row
        })
        .collect()
}

/// Splits `spans` on hard-break markers (`"\n"`, never drawn) into lines.
pub(super) fn split_hardbreaks(spans: Vec<MdSpan>) -> Vec<Vec<MdSpan>> {
    let mut groups = vec![Vec::new()];
    for s in spans {
        if s.text == "\n" {
            groups.push(Vec::new());
        } else {
            groups.last_mut().unwrap().push(s);
        }
    }
    groups
}
