use super::*;
use crate::cellgrid::CellView;
use crate::quads::Quad;
use crate::scene::{build_scene, PaneScene};

const LEADING: f32 = 1.25;

/// The window's params at `px`, as `CellGrid::font_params` makes them.
fn window(px: f32) -> (FontParams, (f32, f32)) {
    let cell = cell_metrics(px, LEADING);
    let p = FontParams {
        font_size: px,
        line_height: cell.1,
        cell_w: cell.0,
        family: None,
        weight: 400,
        smooth: 0,
        gamma: 0,
        ligatures: true,
        dark: true,
        body: ((255, 255, 255), (0, 0, 0)),
    };
    (p, cell)
}

/// A scene with a highlighted two-cell run at (1, 1), so its quads say
/// what cell it was measured in.
fn scene(font: Option<TextSize>) -> PaneScene {
    let cell = |col| CellView {
        col,
        row: 1,
        c: 'x',
        fg: (200, 200, 200),
        bg: (10, 20, 30),
        ..Default::default()
    };
    PaneScene {
        cells: vec![cell(1), cell(2)],
        x: 100.0,
        y: 50.0,
        w: 400.0,
        h: 300.0,
        font,
        ..Default::default()
    }
}

fn build(panes: &[PaneScene], px: f32) -> (Vec<Quad>, Vec<u64>) {
    let mut fs = crate::embedfont::font_system();
    let (params, (cw, ch)) = window(px);
    let glass = crate::scene::tests::no_glass();
    let (q, _b, sigs, _bd, _c) = build_scene(
        panes,
        cw,
        ch,
        &mut fs,
        &params,
        false,
        false,
        glass,
        1.0,
        (vec![], vec![]),
    );
    (q, sigs)
}

fn rects(q: &[Quad]) -> Vec<(f32, f32, f32, f32)> {
    q.iter().map(|q| (q.x, q.y, q.w, q.h)).collect()
}

#[test]
fn a_pane_at_the_windows_size_draws_as_one_with_no_size_of_its_own() {
    let own = Some(TextSize::measured(20.0, LEADING, 1.0));
    let (plain, plain_sigs) = build(&[scene(None)], 20.0);
    let (same, same_sigs) = build(&[scene(own)], 20.0);
    assert_eq!(rects(&plain), rects(&same));
    assert_eq!(plain_sigs, same_sigs, "the same text, the same buffer");
}

#[test]
fn a_bigger_pane_is_measured_in_its_own_cell_and_nothing_else_is() {
    let big = TextSize::measured(30.0, LEADING, 1.0);
    let (bw, bh) = big.cell;
    let (ww, wh) = cell_metrics(20.0, LEADING);
    assert!(bw > ww && bh > wh);
    let (q, sigs) = build(&[scene(Some(big)), scene(None)], 20.0);
    let r = rects(&q);
    // The run of two highlighted cells, one per scene, in order.
    assert_eq!(r.len(), 2, "{r:?}");
    assert_eq!(r[0], (100.0 + bw, 50.0 + bh, 2.0 * bw, bh), "its own cell");
    assert_eq!(r[1], (100.0 + ww, 50.0 + wh, 2.0 * ww, wh), "the window's");
    assert_ne!(sigs[0], sigs[1], "another size is another buffer");
}

#[test]
fn the_size_is_shaped_with_the_faces_adjust_and_measured_without_it() {
    let t = TextSize::measured(20.0, LEADING, 0.9);
    let (params, _) = window(20.0);
    let p = t.params(&params);
    assert_eq!(p.font_size, 18.0);
    assert_eq!((p.cell_w, p.line_height), cell_metrics(20.0, LEADING));
    assert_eq!(t.cell, cell_metrics(20.0, LEADING));
}
