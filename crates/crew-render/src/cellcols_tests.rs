//! An emoji of several characters keeps to the cells it was given: whatever
//! comes after it on the row is drawn at its own column.
use super::*;
use crate::cellgrid::CellView;
use crate::celltext::build_pane_text;
use crate::scriptrun::tests::{cells, params};

/// The column `z` is drawn at, in the snapped buffer of `row`.
fn column_of_z(row: &[CellView]) -> f32 {
    let (p, mut fs) = (params(), crate::embedfont::font_system());
    let (buf, _) = build_pane_text(&mut fs, row, 24, 1, 400.0, 30.0, &p);
    let run = buf.layout_runs().next().unwrap();
    let z = run.glyphs.iter().find(|g| &run.text[g.start..g.end] == "z");
    z.unwrap().x / p.cell_w
}

/// Laid out one character at a time, as a shell's output and a chat reply
/// are: the font would join the pieces into one picture and pull the row in,
/// or draw a one-cell keycap two cells wide and push it out.
#[test]
fn an_emoji_in_pieces_moves_nothing_after_it() {
    for s in [
        "👍🏽",
        "1\u{fe0f}\u{20e3}",
        "👨\u{200d}👩\u{200d}👧",
        "🏳\u{fe0f}\u{200d}🌈",
        "⚠\u{fe0f}",
        "🇮🇳",
        "🇮🇳🇯🇵🇮",
        "👍",
    ] {
        let row = cells(&format!("{s}z"), 0);
        let want = f32::from(row.last().unwrap().col);
        assert!(
            (column_of_z(&row) - want).abs() < 0.1,
            "{s}: at {} not {want}",
            column_of_z(&row)
        );
    }
}

/// Held as one two-column cell, as the terminal does under mode 2027.
#[test]
fn an_emoji_in_one_cell_takes_two_columns() {
    for s in ["⚠\u{fe0f}", "👍🏽", "👨\u{200d}👩\u{200d}👧", "▶\u{fe0f}"] {
        let mut z = cells("z", 0);
        z[0].col = 2;
        let mut row = cells(&s[..s.chars().next().unwrap().len_utf8()], 0);
        row[0].marks = Marks::of(s.chars().skip(1)).wide(true);
        row.extend(z);
        assert!(
            (column_of_z(&row) - 2.0).abs() < 0.1,
            "{s}: at {}",
            column_of_z(&row)
        );
    }
}

/// The pieces of one emoji are one run, over all the cells they were given,
/// and what only stands beside it is not in it.
#[test]
fn pieces_that_touch_are_one_run() {
    let runs = |s: &str| {
        let (p, mut fs) = (params(), crate::embedfont::font_system());
        let (_, specs) = build_pane_text(&mut fs, &cells(s, 0), 24, 1, 400.0, 30.0, &p);
        let runs = specs.into_iter().map(|r| (r.col, r.cols, r.text));
        runs.collect::<Vec<_>>()
    };
    assert_eq!(runs("a👍🏽b"), [(1, 4, "👍🏽".to_string())]);
    let family = "👨\u{200d}👩\u{200d}👧";
    assert_eq!(runs(family), [(0, 6, family.to_string())]);
    let shrug = "🤷🏽\u{200d}♀\u{fe0f}";
    assert_eq!(runs(shrug), [(0, 5, shrug.to_string())]);
    assert_eq!(
        runs("🇮🇳🇯🇵🇮"),
        [
            (0, 2, "🇮🇳".to_string()),
            (2, 2, "🇯🇵".into()),
            (4, 1, "🇮".into())
        ]
    );
    // Two in a row, with or without a gap, a comma after one, plain ones.
    assert_eq!(runs("👍🏽👍🏽").len(), 2);
    assert_eq!(runs("👍🏽, x"), [(0, 4, "👍🏽".to_string())]);
    assert_eq!(runs("👍👍 漢 é ▶\u{fe0f}"), []);
    // Hindi keeps its joiner and its run: the next letter is still in it.
    assert_eq!(runs("क\u{94d}\u{200d}षभ").len(), 1);
    assert_eq!(runs("क\u{94d}\u{200d}ष👍🏽").len(), 2);
}

/// A cell given two columns has them in the fills, the rules and the runs.
#[test]
fn the_terminals_width_beats_the_characters() {
    let m = Marks::of(['\u{fe0f}']);
    assert_eq!(cell_cols('⚠', &m), 1);
    assert_eq!(cell_cols('⚠', &m.wide(true)), 2);
    assert_eq!(
        (cell_cols('漢', &m), cell_cols('a', &Marks::default())),
        (2, 1)
    );
}

/// Two emoji a blank apart are not a phrase, whose gaps are evened out: each
/// is drawn at its own first cell, `⚠️` from the colour font when there is one,
/// and `▶️` by that font too, not as the mark crew draws for a bare `▶`.
#[test]
fn an_emoji_is_drawn_at_its_first_cell_in_the_emoji_font() {
    let (p, mut fs) = (params(), crate::embedfont::font_system());
    let row = cells("👍🏽 👍🏽", 0);
    let (buf, specs) = build_pane_text(&mut fs, &row, 24, 1, 400.0, 30.0, &p);
    let areas = crate::scriptrun::place(&mut fs, &buf, &specs, &p);
    assert_eq!(
        areas.iter().map(|a| a.dx).collect::<Vec<_>>(),
        [0.0, 5.0 * p.cell_w]
    );

    let mut row = cells("▶\u{fe0f}", 0);
    row[0].marks = row[0].marks.wide(true);
    let (buf, specs) = build_pane_text(&mut fs, &row, 24, 1, 400.0, 30.0, &p);
    let areas = crate::scriptrun::place(&mut fs, &buf, &specs, &p);
    let glyph = areas[0].buf.layout_runs().next().unwrap().glyphs[0].clone();
    let face = fs.db().face(glyph.font_id).unwrap().families[0].0.clone();
    if !fs
        .db()
        .faces()
        .any(|f| f.families[0].0.ends_with("Color Emoji"))
    {
        eprintln!("no colour emoji font here: skipping (this is a skip, not a pass)");
        return;
    }
    assert!(face.ends_with("Color Emoji"), "{face}");
    let mut swash = glyphon::SwashCache::new();
    let pane = vec![(buf, 0.0, 0.0, 400.0, 30.0, areas, 0.0)];
    crate::smoothing::presmooth(&mut swash, &mut fs, &pane);
    let key = glyph.physical((0.0, 0.0), 1.0).cache_key;
    let drawn = swash
        .image_cache
        .iter()
        .find(|(k, _)| k.glyph_id == key.glyph_id);
    let image = drawn.and_then(|(_, i)| i.as_ref()).expect("rasterised");
    assert_eq!(image.content, glyphon::SwashContent::Color);
}

/// One text in one column and in two is two shapes: whichever pane draws
/// first must not answer for the other.
#[test]
fn a_run_is_shaped_for_the_columns_it_has() {
    let (p, mut fs) = (params(), crate::embedfont::font_system());
    let mut font = |wide| {
        let mut row = cells("⚠\u{fe0f}", 0);
        row[0].marks = row[0].marks.wide(wide);
        let (_, specs) = build_pane_text(&mut fs, &row, 24, 1, 400.0, 30.0, &p);
        let (buf, _) = crate::scriptshape::shaped(&mut fs, &specs[0], &p, f32::INFINITY);
        let id = buf.layout_runs().next().unwrap().glyphs[0].font_id;
        fs.db().face(id).unwrap().families[0].0.clone()
    };
    let (narrow, wide) = (font(false), font(true));
    let mut faces = fs.db().faces();
    if faces.any(|f| f.families[0].0.ends_with("Color Emoji")) {
        assert!(wide.ends_with("Color Emoji"), "{wide}");
        assert_ne!(narrow, wide, "the embedded face has a `⚠` of its own");
    }
}
