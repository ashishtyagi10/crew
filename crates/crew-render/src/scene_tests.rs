use super::*;
use crate::cellgrid::{default_bg, CellView};
use crate::celltext::FontParams;
use crew_theme::{GlassLevel, GlassStyle};
use glyphon::FontSystem;

/// A fully transparent style — what paper themes derive; builds no cards.
pub(crate) fn no_glass() -> GlassStyle {
    GlassStyle {
        tint: (0, 0, 0),
        alpha_top: 0.0,
        alpha_bottom: 0.0,
        highlight: (0, 0, 0),
        highlight_alpha: 0.0,
        shadow_alpha: 0.0,
        noise: 0.0,
        edge_glow: 0.0,
        gloss: 0.0,
        glow: 0.0,
        etch: 0.0,
    }
}

/// A visible style, passed explicitly so these tests never depend on which
/// theme happens to be globally active (paper derives an invisible one).
fn test_glass() -> GlassStyle {
    GlassStyle {
        tint: (120, 200, 160),
        alpha_top: 0.25,
        alpha_bottom: 0.10,
        highlight: (200, 255, 220),
        highlight_alpha: 0.30,
        shadow_alpha: 0.0,
        noise: 0.0,
        edge_glow: 0.35,
        gloss: 0.0,
        glow: 0.0,
        etch: 0.0,
    }
}

fn cell(col: u16, row: u16, c: char, bg: (u8, u8, u8)) -> CellView {
    CellView {
        col,
        row,
        c,
        fg: (200, 200, 200),
        bg,
        bold: false,
        italic: false,
        ..Default::default()
    }
}

fn params() -> FontParams {
    FontParams {
        font_size: 14.0,
        line_height: 17.5,
        cell_w: 14.0 * 0.6,
        family: None,
        weight: 400,
        smooth: 0,
        gamma: 0,
        ligatures: true,
        dark: true,
        body: ((255, 255, 255), (0, 0, 0)),
    }
}

fn pane(cells: Vec<CellView>, bordered: bool, overlay: bool) -> PaneScene {
    PaneScene {
        cells,
        x: 0.0,
        y: 0.0,
        w: 80.0,
        h: 40.0,
        focused: false,
        bordered,
        glass: false,
        scan: -1.0,
        lift: 0.0,
        glint: -1.0,
        pictures: Vec::new(),
        stretch: false,
        overlay,
        scroll_px: 0.0,
        paint: Vec::new(),
        font: None,
    }
}

/// A pane's *card* scene — the one spanning the whole rect, which is what asks
/// for the frosted sheet. Separate from `bordered`: real cards draw their frame
/// as cells and set `bordered: false`.
fn card(cells: Vec<CellView>, bordered: bool, overlay: bool) -> PaneScene {
    PaneScene {
        glass: true,
        scan: -1.0,
        lift: 0.0,
        glint: -1.0,
        ..pane(cells, bordered, overlay)
    }
}

/// `build_scene` with the arguments these tests never vary. `glass` stays
/// explicit — several tests below are about exactly that argument.
fn build(
    panes: &[PaneScene],
    fs: &mut FontSystem,
    want_overlay: bool,
    glass: GlassStyle,
) -> ScenePass {
    build_scene(
        panes,
        8.0,
        16.0,
        fs,
        &params(),
        want_overlay,
        false,
        glass,
        1.0,
        (vec![], vec![]),
    )
}

#[test]
fn bg_quads_only_for_non_default_cells() {
    let mut fs = crate::embedfont::font_system();
    let panes = vec![pane(
        vec![cell(0, 0, 'a', default_bg()), cell(1, 0, 'b', (10, 20, 30))],
        false,
        false,
    )];
    let (quads, buffers, _sigs, borders, _cards) = build(&panes, &mut fs, false, no_glass());
    assert_eq!(quads.len(), 1, "only the non-default-bg cell gets a quad");
    assert_eq!(buffers.len(), 1);
    assert!(borders.is_empty());
    assert_eq!(quads[0].x, 8.0); // positioned at col 1
    assert_eq!(quads[0].color[3], 1.0); // opaque
}

/// A full-width character owns TWO columns, and everything it wears has to
/// cover both. The second column carries no cell of its own — the terminal
/// drops alacritty's spacer and every widget places one cell per character —
/// so a mark measured in one cell left the other bare: a selection over
/// Japanese was a row of stripes, an underline broke under every wide glyph,
/// and a TUI's painted status bar came out perforated.
#[test]
fn a_wide_cell_wears_its_marks_across_both_columns() {
    let mut fs = crate::embedfont::font_system();
    let mut wide = cell(0, 0, '\u{65e5}', (10, 20, 30));
    wide.deco = crew_theme::deco::Deco {
        line: crew_theme::deco::DecoLine::Single,
        ..crew_theme::deco::Deco::NONE
    };
    // A different colour, so the two stay separate runs (a shared colour
    // would merge them into one quad, which covers both columns too).
    let narrow = cell(2, 0, 'x', (40, 50, 60));
    let panes = vec![pane(vec![wide, narrow], false, false)];
    let (quads, _b, _s, _bd, _c) = build(&panes, &mut fs, false, no_glass());
    let bg_at = |x: f32| {
        quads
            .iter()
            .find(|q| q.x == x && q.h == 16.0)
            .unwrap_or_else(|| panic!("no background quad at x={x}"))
    };
    assert_eq!(bg_at(0.0).w, 16.0, "the wide cell covers two columns");
    assert_eq!(bg_at(16.0).w, 8.0, "the narrow one still covers one");
    // The underline is a thin rule, not the full-height background.
    let rule = quads
        .iter()
        .find(|q| q.x == 0.0 && q.h < 16.0)
        .expect("the underline");
    assert_eq!(rule.w, 16.0, "and so does the rule it wears");
}

#[test]
fn bordered_pane_emits_a_border() {
    let mut fs = crate::embedfont::font_system();
    let (_q, _b, _s, borders, _c) = build(&[pane(vec![], true, false)], &mut fs, false, no_glass());
    assert_eq!(borders.len(), 1);
}

#[test]
fn want_overlay_partitions_panes() {
    let mut fs = crate::embedfont::font_system();
    let panes = vec![
        pane(vec![cell(0, 0, 'x', (1, 2, 3))], true, false),
        pane(vec![cell(0, 0, 'y', (4, 5, 6))], false, true),
    ];
    // Base pass: only the non-overlay pane (bordered → one border).
    let (q, b, _s, bd, _c) = build(&panes, &mut fs, false, no_glass());
    assert_eq!((q.len(), b.len(), bd.len()), (1, 1, 1));
    // Overlay pass: only the overlay pane (bordered:false → no border). Two
    // quads: the full-rect black backdrop plus the one non-default-bg cell.
    let (q2, b2, _s2, bd2, _c2) = build(&panes, &mut fs, true, no_glass());
    assert_eq!((q2.len(), b2.len(), bd2.len()), (2, 1, 0));
}

#[test]
fn overlay_pane_gets_an_opaque_page_bg_backdrop() {
    let mut fs = crate::embedfont::font_system();
    // An overlay pane with only default-bg cells still gets a backdrop.
    let panes = vec![pane(vec![cell(0, 0, 'y', default_bg())], false, true)];
    let (quads, _b, _s, _bd, _c) = build(&panes, &mut fs, true, no_glass());
    assert_eq!(quads.len(), 1, "the backdrop quad, no per-cell quad");
    let q = &quads[0];
    assert_eq!((q.x, q.y, q.w, q.h), (0.0, 0.0, 80.0, 40.0)); // spans the pane
    let t = crew_theme::theme();
    let (r, g, b) = t.page_bg;
    assert_eq!(
        q.color,
        [r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, 1.0]
    );
}

/// A framed overlay's backdrop spans its FRAME, stroke to stroke, not its
/// rect: out to the rect it stood half a cell past the line on every side
/// and a margin column more on the right — a dark rim round the white
/// frame (glass survey C#4).
#[test]
fn a_framed_overlay_is_backed_to_its_stroke() {
    let mut fs = crate::embedfont::font_system();
    // 10×4 cells of frame in an 11-column scene (a column to spare).
    let mut cells = Vec::new();
    for col in 0..10u16 {
        for row in 0..4u16 {
            let c = match (col, row) {
                (0, 0) => '\u{256d}',
                (9, 0) => '\u{256e}',
                (0, 3) => '\u{2570}',
                (9, 3) => '\u{256f}',
                (0 | 9, _) => '\u{2502}',
                (_, 0 | 3) => '\u{2500}',
                _ => continue,
            };
            cells.push(cell(col, row, c, default_bg()));
        }
    }
    let p = PaneScene {
        w: 88.0,
        h: 64.0,
        ..pane(cells, false, true)
    };
    let (quads, _b, _s, _bd, _c) = build(&[p], &mut fs, true, no_glass());
    let q = &quads[0];
    let (ix, iy) = (stroke_centre(8.0, 16.0), stroke_centre(16.0, 16.0));
    assert_eq!((q.x, q.y), (ix, iy), "from the first stroke");
    assert_eq!((q.w, q.h), (9.0 * 8.0, 3.0 * 16.0), "to the last");
}

#[test]
fn focused_border_is_brighter_than_unfocused() {
    let mut fs = crate::embedfont::font_system();
    let mut p = pane(vec![], true, false);
    p.focused = true;
    let (_q, _b, _s, focused, _c) = build(&[p], &mut fs, false, no_glass());
    let (_q2, _b2, _s2, normal, _c2) =
        build(&[pane(vec![], true, false)], &mut fs, false, no_glass());
    let t = crew_theme::theme();
    let f = |c: (u8, u8, u8)| {
        [
            c.0 as f32 / 255.0,
            c.1 as f32 / 255.0,
            c.2 as f32 / 255.0,
            1.0,
        ]
    };
    assert_eq!(focused[0].color, f(t.border_focused));
    assert_eq!(normal[0].color, f(t.border_normal));
}

// --- glass ------------------------------------------------------------------

/// The sheet spans the cell-quantized *drawn* frame, not the raw rect: with
/// 8×16 cells an 80×40 pane draws floor(40/16) = 2 rows, so the card is
/// 80×32. A full-rect sheet overhung the frame by up to a cell — the
/// "misaligned input bar" phantom edge.
///
/// And inside that, it runs along the frame's STROKE, not the card's outer
/// edge: at a 16px cell the rule is 1px thick, centred on whole pixels at
/// 3..4 across an 8px cell and 7..8 down a 16px one, so the sheet's edge sits
/// at 3.5 and 7.5 on every side — under the line, where the frame hides it.
/// On the far sides too: the last column's rule is 3.5 into ITS cell, so the
/// sheet ends at `9 * 8 + 3.5`, not `3.5` short of the frame's outer edge
/// (which put the rim a pixel beside the right-hand and bottom rules).
/// Its corner is the frame's card-scale arc ([`crate::corners`]): the
/// frame and its glass bend as one — 3.5 px to the cell's edge plus one
/// borrowed cell, less a pixel of tail.
#[test]
fn glass_card_runs_along_the_frame_stroke() {
    let mut fs = crate::embedfont::font_system();
    let (_q, _b, _s, _borders, cards) =
        build(&[card(vec![], true, false)], &mut fs, false, test_glass());
    assert_eq!(cards.len(), 1);
    let c = &cards[0];
    assert_eq!((c.x, c.y, c.w, c.h), (3.5, 7.5, 9.0 * 8.0, 16.0));
    assert_eq!(c.radius, crate::corners::radius(8.0, 16.0));
    assert_eq!(c.radius, 3.5 + 8.0 - 1.0);
}

#[test]
fn glass_off_builds_no_cards() {
    let mut fs = crate::embedfont::font_system();
    let (_q, _b, _s, _bd, cards) = build(&[card(vec![], true, false)], &mut fs, false, no_glass());
    assert!(cards.is_empty(), "Off must cost nothing to draw");
}

/// A pane contributes several scenes (cell-inset content, full-rect card) and
/// only the card asks for a sheet — otherwise every pane would be frosted twice,
/// the inner sheet darkening a band one cell inside the frame.
#[test]
fn non_card_scenes_get_no_glass() {
    let mut fs = crate::embedfont::font_system();
    let (_q, _b, _s, _bd, cards) =
        build(&[pane(vec![], true, false)], &mut fs, false, test_glass());
    assert!(cards.is_empty());
}

/// Overlay popups are deliberately opaque so nothing behind them bleeds
/// through — a sheet under one would undo that, and a rim drawn over its
/// backgrounds would strike through its legend. What a floating card keeps
/// is its SHADOW, at whatever lift it rides.
#[test]
fn overlay_panes_cast_a_shadow_and_nothing_else() {
    let mut fs = crate::embedfont::font_system();
    let mut over = card(vec![], true, true);
    over.lift = 2.0;
    let style = GlassStyle {
        shadow_alpha: 0.2,
        ..test_glass()
    };
    let (_q, _b, _s, _bd, cards) = build(&[over], &mut fs, true, style);
    let c = cards.first().expect("a floating card casts a shadow");
    assert_eq!(
        (c.alpha_top, c.alpha_bottom, c.highlight_alpha),
        (0.0, 0.0, 0.0)
    );
    assert_eq!((c.shadow_alpha, c.lift), (0.2, 2.0));
}

/// The user's `/glass` level scales the style before it reaches this layer;
/// the card must carry whatever alphas it was handed.
#[test]
fn level_scales_the_cards_it_builds() {
    let mut fs = crate::embedfont::font_system();
    let mut built = |style| {
        let (_q, _b, _s, _bd, cards) = build(&[card(vec![], true, false)], &mut fs, false, style);
        cards.into_iter().next().expect("expected a glass card")
    };
    let low = built(test_glass().scaled(GlassLevel::Low)).alpha_top;
    let high = built(test_glass().scaled(GlassLevel::High)).alpha_top;
    assert!(low < high, "Low {low} should be fainter than High {high}");
}

/// The scan rides the card instance, so a working pane's sheet can sweep
/// without any second draw call.
#[test]
fn the_scan_position_reaches_the_card() {
    let mut fs = crate::embedfont::font_system();
    let mut p = card(vec![], true, false);
    p.scan = 0.4;
    let (_q, _b, _s, _bd, cards) = build(&[p], &mut fs, false, test_glass());
    assert_eq!(cards.len(), 1);
    assert!((cards[0].scan - 0.4).abs() < 1e-6);
}

/// A resting card carries no scan — the shader skips it on a negative value,
/// which is what keeps an idle crew's sheet completely still.
#[test]
fn a_resting_card_has_no_scan() {
    let mut fs = crate::embedfont::font_system();
    let (_q, _b, _s, _bd, cards) =
        build(&[card(vec![], true, false)], &mut fs, false, test_glass());
    assert!(cards[0].scan < 0.0);
}

/// A decorated cell puts its rule on the canvas as quads. Cell backgrounds are
/// the only other quads in this pane, so the count difference is the rule.
#[test]
fn a_decorated_cell_adds_quads_and_a_plain_one_does_not() {
    use crew_theme::deco::{Deco, DecoLine};
    let mut fs = crate::embedfont::font_system();
    let plain = cell(0, 0, 'x', default_bg());
    let underlined = CellView {
        deco: Deco::underline(DecoLine::Single),
        ..cell(0, 0, 'x', default_bg())
    };
    let curly = CellView {
        deco: Deco::underline(DecoLine::Curly),
        ..cell(0, 0, 'x', default_bg())
    };
    let mut count = |c: CellView| {
        let panes = vec![pane(vec![c], false, false)];
        build(&panes, &mut fs, false, no_glass()).0.len()
    };
    assert_eq!(count(plain), 0, "an undecorated cell draws no quad at all");
    assert_eq!(count(underlined), 1, "one rule is one quad");
    assert!(
        count(curly) > 4,
        "the squiggle is sampled across the cell, not drawn as one bar"
    );
}

/// SGR 58's colour reaches the GPU: the rule's quad is red where the glyph is
/// grey. `target_rgba` is the same conversion the cell backgrounds take.
#[test]
fn the_rule_is_drawn_in_the_underline_colour_not_the_text_colour() {
    use crew_theme::deco::{Deco, DecoLine};
    let mut fs = crate::embedfont::font_system();
    let c = CellView {
        deco: Deco {
            color: Some((255, 0, 0)),
            ..Deco::underline(DecoLine::Single)
        },
        ..cell(0, 0, 'x', default_bg())
    };
    let panes = vec![pane(vec![c], false, false)];
    let quads = build(&panes, &mut fs, false, no_glass()).0;
    assert_eq!(quads.len(), 1);
    assert_eq!(
        quads[0].color,
        crate::color::target_rgba((255, 0, 0), 1.0, false)
    );
    assert_ne!(
        quads[0].color,
        crate::color::target_rgba((200, 200, 200), 1.0, false)
    );
}

/// Paint is addressed in cell units, so the same widget draws the same picture
/// at any font size: the scene multiplies by this frame's cell box.
#[test]
fn paint_scales_by_the_cell_box_and_lands_at_the_pane_origin() {
    let mut p = pane(Vec::new(), false, false);
    p.x = 100.0;
    p.y = 50.0;
    p.paint = vec![crate::Paint::solid(2.0, 1.0, 0.5, 0.25, (10, 20, 30))];
    let mut fs = crate::embedfont::font_system();
    let (quads, ..) = build(&[p], &mut fs, false, no_glass());
    let q = quads
        .iter()
        .find(|q| q.color[0] > 0.0 || q.color[1] > 0.0 || q.color[2] > 0.0)
        .expect("the paint quad");
    assert_eq!((q.x, q.y), (100.0 + 2.0 * 8.0, 50.0 + 1.0 * 16.0));
    assert_eq!((q.w, q.h), (0.5 * 8.0, 0.25 * 16.0));
}

/// Translucent paint must reach the GPU translucent: the quad pipeline blends
/// alpha for exactly this layer (it was `REPLACE` while everything drawn was
/// opaque, which would have painted a chart fill as a solid slab).
#[test]
fn paint_alpha_survives_into_the_quad() {
    let mut p = pane(Vec::new(), false, false);
    p.paint = vec![crate::Paint::solid(0.0, 0.0, 1.0, 1.0, (200, 100, 50)).at(0.25)];
    let mut fs = crate::embedfont::font_system();
    let (quads, ..) = build(&[p], &mut fs, false, no_glass());
    let q = quads.first().expect("the paint quad");
    assert!((q.color[3] - 0.25).abs() < 1e-6, "alpha reached the quad");
}

/// Order matters: the chart sits over the page it is drawn on and under the
/// labels written across it. Cell backgrounds come first, text is a later
/// pass entirely, so paint only has to land after the cell quads.
#[test]
fn paint_is_drawn_over_cell_backgrounds() {
    let mut p = pane(
        vec![CellView {
            col: 0,
            row: 0,
            c: ' ',
            fg: (255, 255, 255),
            bg: (9, 9, 9),
            ..Default::default()
        }],
        false,
        false,
    );
    p.paint = vec![crate::Paint::solid(0.0, 0.0, 1.0, 1.0, (200, 100, 50))];
    let mut fs = crate::embedfont::font_system();
    let (quads, ..) = build(&[p], &mut fs, false, no_glass());
    assert_eq!(quads.len(), 2, "one cell background, one paint rectangle");
    let bg_i = quads.iter().position(|q| q.color[0] < 0.1).unwrap();
    let paint_i = quads.len() - 1;
    assert!(bg_i < paint_i, "paint is emitted after the cell background");
}

/// A one-cell inline chip is a capsule wider than its glyph, not a disc the
/// letter is clipped by: the mark reaches MARK_PAD px past its cell each side.
#[test]
fn a_one_cell_mark_is_wider_than_its_cell() {
    let mut fs = crate::embedfont::font_system();
    let mut c = cell(3, 0, 'w', (10, 20, 30));
    c.mark = true;
    let panes = vec![pane(vec![c], false, false)];
    let (quads, ..) = build(&panes, &mut fs, false, no_glass());
    let q = quads.first().expect("the chip's capsule");
    assert!(q.w >= 8.0 + 4.0, "a one-cell chip is {} wide", q.w);
    assert!(
        (q.x - (3.0 * 8.0 - 2.0)).abs() < 1e-3,
        "centred on its cell: {}",
        q.x
    );
}
