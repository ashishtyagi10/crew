//! The rows a selection is on: the viewer's own among them, and the document
//! laid out again under it.
use super::tests::*;
use super::*;
use crate::viewpane::detect::Format;

/// A server's note under a line that ends in a tab is no part of the tab.
#[test]
fn a_row_the_viewer_added_after_a_tab_is_whole() {
    let _g = crate::app::theme_test_guard();
    let text = "a\t\nb";
    let mut lines = code(text).lines_for(40).lines.clone();
    let note = "note".chars();
    lines[1] = note
        .map(|c| crate::chatbody::plain(c, (0, 0, 0), false))
        .collect();
    let mut s = ReadSel::mark(&lines, (0, 0), 40).unwrap();
    s.carry(&lines, (1, u16::MAX));
    assert_eq!(s.text(&lines, 40, Some(text)).as_deref(), Some("a\nnote"));
}

/// A banner over the file and a server's note under a line are not the file.
#[test]
fn rows_the_viewer_wrote_are_not_copied() {
    let _g = crate::app::theme_test_guard();
    let mut p = file(
        Format::Extract {
            via: crate::viewpane::extractor::Extractor::PdfToText,
        },
        "one\ntwo",
    );
    assert!(rows(&p, 60)[0].contains("text extract"));
    assert_eq!(all(&mut p, 60), "one\ntwo");
    let mut lines = code("let a = b;\nlet c = 1;").lines_for(60).lines.clone();
    let at = |character| crew_lsp::Position { line: 0, character };
    let diag = crew_lsp::Diagnostic {
        range: crew_lsp::Range {
            start: at(8),
            end: at(9),
        },
        severity: crew_lsp::Severity::Error,
        message: "cannot find `b`".into(),
        source: None,
    };
    super::super::lspmsg::insert(&mut lines, &mut [], &[diag], 60);
    assert_eq!(lines.len(), 3, "the note is a row of its own");
    let mut s = ReadSel::mark(&lines, (0, 0), 60).unwrap();
    s.carry(&lines, (2, u16::MAX));
    let got = s.text(&lines, 60, None);
    assert_eq!(got.as_deref(), Some("let a = b;\nlet c = 1;"));
}

/// It is on its text: laid out some other way it is gone, and laid out again
/// the same it stands.
#[test]
fn it_lapses_when_the_document_is_laid_out_another_way() {
    let _g = crate::app::theme_test_guard();
    let text = "alpha beta\ngamma\ndelta";
    let mut p = code(text);
    p.read_press((6, 0), G);
    p.read_to((10, 1), G);
    assert_eq!(p.read_text(40).as_deref(), Some("alpha beta\ngamma"));
    assert!(p.read_text(39).is_none(), "another width");
    p.cache.replace(None);
    assert!(p.read_text(40).is_some(), "laid out again, the same");
    let sel = p.sel.clone();
    let after = |text: &str| {
        let mut p = code(text);
        p.sel = sel.clone();
        let washed = p.cells(40, 10);
        let lit = washed.iter().any(|c| c.bg == crate::gridsel::wash());
        assert_eq!(lit, p.read_text(40).is_some(), "lit is copied");
        lit
    };
    assert!(after("alpha beta\ngamma\nDELTA"), "neither end moved");
    assert!(!after("alpha BETA\ngamma\ndelta"), "its first line changed");
    assert!(!after("alpha beta\nGAMMA\ndelta"), "its last line changed");
    assert!(!after("alpha beta\ngamma\ndelta\nmore"), "a line more");
}
