use super::*;
use crate::copymotion::Caret;
use crew_term::{CopySel, GridSize, TermModel};
use crew_theme::ThemeId;

const W: u16 = 40;
const H: u16 = 6;

const THEMES: [ThemeId; 4] = [
    ThemeId::PaperDark,
    ThemeId::PaperLight,
    ThemeId::GlassNight,
    ThemeId::Porcelain,
];

/// A `W`x`H` pane of rows on the terminal's own colours, and a terminal to
/// ask where the caret's line is on screen.
fn pane() -> (Vec<CellView>, PtyTerm) {
    let t = crew_theme::theme();
    let grid = GridSize { cols: W, rows: H };
    let mut pty = PtyTerm::spawn_in(grid, "/bin/cat", &[], Some(&std::env::temp_dir())).unwrap();
    pty.feed(b"one\r\ntwo\r\nthree\r\nfour\r\nfive\r\nsix");
    let mut cells = Vec::new();
    for r in 0..H {
        for (col, c) in "some text".chars().enumerate() {
            cells.push(CellView {
                col: col as u16,
                row: r,
                c,
                fg: t.term_fg,
                bg: t.term_bg,
                ..Default::default()
            });
        }
    }
    (cells, pty)
}

/// Copy mode with the caret on viewport `row`, `col`.
fn mode(pty: &PtyTerm, row: u16, col: u16, sel: Option<CopySel>) -> CopyMode {
    let caret = Caret {
        line: pty.screen_line() as i64 + i64::from(row),
        col,
    };
    CopyMode {
        base: crate::copyguard::Base::of(pty),
        caret,
        sel: sel.map(|k| (k, caret)),
    }
}

fn at(cells: &[CellView], row: u16, col: u16) -> &CellView {
    cells.iter().find(|c| c.row == row && c.col == col).unwrap()
}

fn row_text(cells: &[CellView], row: u16) -> String {
    let mut r: Vec<_> = cells.iter().filter(|c| c.row == row).collect();
    r.sort_by_key(|c| c.col);
    r.iter().map(|c| c.c).collect()
}

#[test]
fn the_caret_is_one_lit_cell_that_reads_in_light_and_dark() {
    let _a = crate::palette::test_guard();
    let _g = crate::appearanceguard::theme_test_guard();
    for id in THEMES {
        crew_theme::set_theme(id);
        let (mut cells, pty) = pane();
        paint(&mut cells, &mode(&pty, 2, 3, None), &pty, W, H);
        let (caret, beside) = (at(&cells, 2, 3), at(&cells, 2, 4));
        assert_eq!(caret.bg, caret_bg(), "{id:?}");
        assert!(caret.mark, "{id:?}: drawn as its own capsule");
        assert_ne!(caret.bg, beside.bg, "{id:?}: only the caret is lit");
        assert_ne!(
            caret.bg,
            crew_theme::readable::selection_bg(crew_theme::theme()),
            "{id:?}: never mistaken for the selection"
        );
        let r = crew_theme::contrast_ratio(caret.fg, caret.bg);
        let floor = crew_theme::contrast::text_floor();
        assert!(r >= floor - 0.05, "{id:?}: the letter under it, {r:.2}");
    }
}

#[test]
fn a_caret_on_a_blank_cell_is_still_drawn() {
    let _a = crate::palette::test_guard();
    let _g = crate::appearanceguard::theme_test_guard();
    crew_theme::set_theme(ThemeId::PaperDark);
    let (mut cells, pty) = pane();
    paint(&mut cells, &mode(&pty, 1, 30, None), &pty, W, H);
    assert_eq!(at(&cells, 1, 30).bg, caret_bg());
}

#[test]
fn the_legend_says_copy_on_the_last_row_and_moves_off_a_caret_there() {
    let _a = crate::palette::test_guard();
    let _g = crate::appearanceguard::theme_test_guard();
    crew_theme::set_theme(ThemeId::PaperLight);
    let (mut cells, pty) = pane();
    paint(&mut cells, &mode(&pty, 1, 0, None), &pty, W, H);
    let text = row_text(&cells, H - 1);
    assert_eq!(text.chars().count(), W as usize, "a band across the pane");
    assert!(text.trim_start().starts_with("COPY"), "{text:?}");
    assert!(text.contains("y yank") && text.contains("esc"), "{text:?}");

    let (mut cells, pty) = pane();
    paint(&mut cells, &mode(&pty, H - 1, 0, None), &pty, W, H);
    assert!(row_text(&cells, 0).trim_start().starts_with("COPY"));
    assert_eq!(
        at(&cells, H - 1, 0).bg,
        caret_bg(),
        "the caret stays visible"
    );
}

#[test]
fn the_legend_names_the_selection_and_shortens_to_fit() {
    assert!(legend(80, None).starts_with("COPY \u{b7}"));
    assert!(legend(80, Some(CopySel::Line)).starts_with("COPY LINE"));
    assert!(legend(80, Some(CopySel::Block)).starts_with("COPY BLOCK"));
    assert_eq!(
        legend(80, Some(CopySel::Char)).split(' ').nth(1),
        Some("CHAR")
    );
    for cols in [10u16, 20, 30, 50, 90] {
        let l = legend(cols, None);
        assert!(l.starts_with("COPY"), "{cols}: {l:?}");
        let fits = crate::chatwidth::str_w(&l) <= usize::from(cols.saturating_sub(2));
        assert!(fits || l == "COPY", "{cols}: {l:?} is too wide");
    }
    assert!(
        legend(50, None).contains("esc"),
        "a mode always names its way out"
    );
}

#[test]
fn a_caret_scrolled_out_of_view_draws_no_cell_but_the_legend_stays() {
    let _a = crate::palette::test_guard();
    let _g = crate::appearanceguard::theme_test_guard();
    crew_theme::set_theme(ThemeId::PaperDark);
    let (mut cells, pty) = pane();
    let mut m = mode(&pty, 0, 0, None);
    m.caret.line -= 50;
    paint(&mut cells, &m, &pty, W, H);
    assert!(cells.iter().all(|c| c.bg != caret_bg()));
    assert!(row_text(&cells, H - 1).trim_start().starts_with("COPY"));
}
