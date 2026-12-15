//! The live save: written on a change, at most once every `EVERY_MS`, and
//! with no quit hook at all — which is what a crash is.
use super::*;
use crate::farpane::FarPane;
use crate::pane::{Pane, PaneContent};
use crate::sessionsave::load_at;
use crew_term::GridSize;

fn far() -> Pane {
    Pane {
        glide: Default::default(),
        content: PaneContent::Far(FarPane::new(std::env::temp_dir())),
        grid: GridSize { cols: 80, rows: 24 },
        rect: crate::spawn::PLACEHOLDER_RECT,
        label: None,
        name: None,
        dir: None,
        activity: false,
        bell: false,
        hidden: false,
        attention: None,
        born_ms: 0,
        uid: crate::paneaddr::next_uid(),
        zoom: None,
        tab: 0,
    }
}

fn crew_at(name: &str) -> (Crew, std::path::PathBuf) {
    let file =
        std::env::temp_dir().join(format!("crew-autosave-{name}-{}.toml", std::process::id()));
    let _ = std::fs::remove_file(&file);
    let mut crew = Crew::new(CrewApp::default());
    crew.autosave.file = Some(file.clone());
    (crew, file)
}

#[test]
fn the_first_change_saves_at_once_and_later_ones_wait_their_turn() {
    let mut a = AutoSave::default();
    assert!(a.due(1, 0), "nothing written yet: write now");
    a.wrote(1, 0);
    assert!(!a.due(1, 60_000), "nothing changed: nothing to write");
    assert!(
        !a.due(2, EVERY_MS - 1),
        "changed, but the last write is too recent"
    );
    assert!(a.due(2, EVERY_MS), "changed, and the wait is over");
}

/// A crash: panes open, the loop wakes, and the process dies without ever
/// reaching `exiting`. The file is already there and holds the panes.
#[test]
fn the_session_is_on_disk_without_the_quit_hook() {
    let (mut crew, file) = crew_at("crash");
    crew.canvases[0].panes.push(far());
    crew.autosave(1_000);
    assert_eq!(
        load_at(Some(file.clone())).len(),
        1,
        "a crash now would lose the pane"
    );

    crew.canvases[0].panes.push(far());
    crew.autosave(1_500);
    assert_eq!(
        load_at(Some(file.clone())).len(),
        1,
        "wrote twice inside the debounce"
    );
    crew.autosave(1_000 + EVERY_MS);
    // Two Far panes in one folder dedupe to one in the file; the change is
    // in their uids, and the write is what this checks.
    let text = std::fs::read_to_string(&file).expect("written");
    assert_eq!(
        text.matches("uid = ").count(),
        1,
        "deduped, still one pane: {text}"
    );
    let _ = std::fs::remove_file(file);
}

#[test]
fn a_closed_pane_is_saved_too() {
    let (mut crew, file) = crew_at("close");
    crew.canvases[0].panes.push(far());
    crew.autosave(0);
    crew.canvases[0].panes.clear();
    crew.canvases[0].had_restorable = true;
    crew.autosave(EVERY_MS);
    assert!(
        load_at(Some(file.clone())).is_empty(),
        "the closed pane would come back"
    );
    assert!(
        file.exists(),
        "closing every pane writes an empty session, not none"
    );
    let _ = std::fs::remove_file(file);
}

#[test]
fn a_restart_leaves_the_file_to_the_fresh_process() {
    let (mut crew, file) = crew_at("restart");
    crew.restarting = true;
    crew.canvases[0].panes.push(far());
    crew.autosave(0);
    assert!(!file.exists());
}

/// Quitting on purpose inside a resume's first minute is not the crash
/// the `tried` mark guards against: the quit save forgets the resume.
#[test]
fn a_clean_quit_forgets_a_fresh_resume() {
    let (mut crew, file) = crew_at("quit");
    crew.canvases[0]
        .resumed
        .push(crate::sessionresumeopen::Resumed {
            uid: 1,
            argv: vec!["claude".into()],
            at: std::time::Instant::now(),
        });
    crew.save_on_quit();
    assert!(crew.canvases[0].resumed.is_empty());
    let _ = std::fs::remove_file(file);
}
