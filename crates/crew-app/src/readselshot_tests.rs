//! What a selection lights in a document being read, looked at: the file's
//! own characters, not the line numbers or a wrapped row's mark.
use crate::shotgpu_tests::shot_at;
use crate::viewpane::detect::Format;
use crate::viewpane::load::Loaded;
use crate::viewpane::{LoadState, ViewPane};

const CODE: &str = "//! The gate, run in the foreground.\nfn main() {\n\tlet log = \"/tmp/a/path/that/is/long/enough/to/wrap/in/a/narrow/pane.log\";\n\n    run(log);\n}\n";
const DOC: &str = "# Gate\n\nThe gate runs the whole workspace, and one flaky test is enough to stop it.\n\n- first the slow half\n- then the rest\n\n```sh\ncargo test --workspace\n```\n";

/// `CREW_SHOT_DIR=<dir> cargo test -p crew-app --bin crew read_selection_shot -- --ignored`
#[test]
#[ignore = "needs a GPU adapter; writes PNGs"]
fn read_selection_shot() {
    let _a = crate::palette::test_guard();
    let _g = crate::app::theme_test_guard();
    crate::motion::set_level(crate::motion::MotionLevel::Off);
    let code = Format::Code { lang: "rust" };
    for (name, id, format, text) in [
        ("read-light", crew_theme::ThemeId::PaperLight, code, CODE),
        ("read-glass", crew_theme::ThemeId::GlassNight, code, CODE),
        (
            "read-doc",
            crew_theme::ThemeId::GlassNight,
            Format::Markdown,
            DOC,
        ),
    ] {
        crew_theme::set_theme(id);
        crate::palette::set_accent(crew_theme::theme().accent_default);
        let mut p = ViewPane::open(std::env::temp_dir().join("gate.rs"));
        let loaded = Loaded {
            text: text.into(),
            truncated: None,
            meta: None,
            image: None,
        };
        p.state = LoadState::Ready { format, loaded };
        let drawn = shot_at(name, 420, 300, 13.0, "gate", |cols, rows, aspect| {
            let g = crew_term::GridSize { cols, rows };
            p.read_press((0, 1), g);
            p.read_to((cols - 1, 7), g);
            eprintln!("--- copied\n{}\n---", p.read_text(cols).unwrap_or_default());
            p.art(cols, rows, aspect)
        });
        if drawn.is_none() {
            eprintln!("no GPU adapter \u{2014} skipping (this is a skip, not a pass)");
            break;
        }
    }
    crate::palette::set_accent(crate::palette::DEFAULT_ACCENT);
}
