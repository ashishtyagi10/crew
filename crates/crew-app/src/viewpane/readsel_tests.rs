//! What a selection in a document being read copies, on the laid lines.
use super::*;
use crate::viewpane::detect::Format;
use crate::viewpane::load::Loaded;
use crate::viewpane::{LoadState, ViewPane};
use crew_term::GridSize;

pub(super) const G: GridSize = GridSize { cols: 40, rows: 10 };

pub(super) fn file(format: Format, text: &str) -> ViewPane {
    let mut p = ViewPane::open(std::env::temp_dir().join("readsel.txt"));
    p.state = LoadState::Ready {
        format,
        loaded: Loaded {
            text: text.into(),
            truncated: None,
            meta: None,
            image: None,
        },
    };
    p
}

pub(super) fn code(text: &str) -> ViewPane {
    file(Format::Code { lang: "rust" }, text)
}

pub(super) fn rows(p: &ViewPane, cols: u16) -> Vec<String> {
    let cache = p.lines_for(cols);
    let text = |l: &CardLine| l.iter().map(|c| c.c).collect();
    cache.lines.iter().map(text).collect()
}

/// All of it, from the first cell to under the last line.
pub(super) fn all(p: &mut ViewPane, cols: u16) -> String {
    let g = GridSize { cols, rows: 200 };
    assert!(p.read_press((0, 0), g));
    p.read_to((cols - 1, 199), g);
    p.read_text(cols).unwrap_or_default()
}

#[test]
fn what_is_copied_is_the_file_and_not_its_layout() {
    let _g = crate::app::theme_test_guard();
    let text = "fn main() {\n\tlet name = \"a line that is much too long for the pane\";\n\n\
                        deep();   \r\n    a \u{b7} b and more words so that the dot \u{b7} lands anywhere\n}";
    let want = text.replace("   \r", "");
    for cols in 20..60 {
        for format in [Format::Code { lang: "rust" }, Format::Text] {
            let mut p = file(format, text);
            let drawn = rows(&p, cols).len();
            assert!(cols > 50 || drawn > want.lines().count(), "nothing wrapped");
            assert_eq!(
                all(&mut p, cols),
                want,
                "{format:?} at {cols}: {:#?}",
                rows(&p, cols)
            );
        }
    }
}

#[test]
fn a_run_of_blanks_or_a_tab_at_the_wrap_is_kept() {
    let _g = crate::app::theme_test_guard();
    let text = "one     two     three     four     five\nsix\tseven\teight\tnine\tten";
    for cols in 16..40 {
        let mut p = code(text);
        assert_eq!(all(&mut p, cols), text, "at {cols}: {:#?}", rows(&p, cols));
    }
}

#[test]
fn under_the_last_line_it_takes_the_whole_of_it() {
    let _g = crate::app::theme_test_guard();
    let mut p = code("alpha beta\ngamma\ndelta");
    assert!(p.read_press((12, 0), G));
    p.read_to((7, 6), G);
    assert_eq!(p.read_text(40).as_deref(), Some("beta\ngamma\ndelta"));
    assert!(p.read_press((7, 6), G), "a press there is on its end");
    p.read_to((12, 1), G);
    // From past the end of `gamma`: its line break, and all of the last line.
    assert_eq!(p.read_text(40).as_deref(), Some("\ndelta"));
}

#[test]
fn the_marks_of_invisibles_are_not_copied() {
    let _g = crate::app::theme_test_guard();
    let text = "a\tb  \r\nc";
    // Asked for here, not switched on: the switch is the whole process's.
    let p = code(text);
    let LoadState::Ready { format, loaded } = &p.state else {
        unreachable!()
    };
    let marks = (true, false);
    let (lines, ..) = super::super::lines::ready_lines(*format, loaded, false, 40, marks, None);
    let drawn: String = lines[0].iter().map(|c| c.c).collect();
    assert!(
        drawn.contains('\u{2192}') && drawn.contains('\u{b7}'),
        "{drawn:?}"
    );
    let mut s = ReadSel::mark(&lines, (0, 0), 40).unwrap();
    s.carry(&lines, (1, u16::MAX));
    let got = s.text(&lines, 40, Some(text)).unwrap();
    assert_eq!(got, "a\tb\nc");
}

#[test]
fn a_diff_keeps_its_signs_and_its_tabs_and_loses_its_numbers() {
    let _g = crate::app::theme_test_guard();
    let text = "diff --git a/m b/m\n--- a/m\n+++ b/m\n@@ -1,2 +1,2 @@\n all:\n-\tcc a.c\n+\tcc a.c b.c c.c d.c e.c f.c g.c h.c i.c j.c";
    let mut p = file(Format::Diff, text);
    assert!(rows(&p, 40).len() > text.lines().count(), "it wraps");
    assert_eq!(all(&mut p, 40), text);
}

#[test]
fn a_document_copies_as_it_reads() {
    let _g = crate::app::theme_test_guard();
    let mut p = file(
        Format::Markdown,
        "# Title\n\nSome **bold** words that go on past the end of the row.\n\n- item",
    );
    let got = all(&mut p, 30);
    assert!(
        got.contains("\nSome bold words that go on past the end of the row.\n"),
        "{got:?}"
    );
}

#[test]
fn the_gutters_beside_the_numbers_are_not_copied_either() {
    let _g = crate::app::theme_test_guard();
    let mut lines = code("let a = 1;\nlet b = 2;").lines_for(40).lines.clone();
    let labels = vec!["abc123 me ".to_string(); 2];
    super::super::blamegutter::apply(&mut lines, &labels, 10);
    super::super::lspgutter::apply(&mut lines, &[Some(('\u{25cf}', (1, 2, 3)))], 10);
    let mut s = ReadSel::mark(&lines, (0, 0), 60).unwrap();
    s.carry(&lines, (1, u16::MAX));
    let got = s.text(&lines, 60, None);
    assert_eq!(got.as_deref(), Some("let a = 1;\nlet b = 2;"));
}
