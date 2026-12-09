use std::path::{Path, PathBuf};

use crate::app::CrewApp;
use crate::pane::PaneContent;
use crate::sessionrestore::restore_cwd_for;
use crate::sessionsave::SavedPane;

fn tmp_dir_str() -> String {
    std::env::temp_dir().to_string_lossy().into_owned()
}

#[test]
fn restore_from_reopens_each_kind_and_keeps_the_tracked_cwd() {
    let mut app = CrewApp {
        cwd: PathBuf::from("/"),
        ..Default::default()
    };
    app.restore_from(vec![
        SavedPane::shell(tmp_dir_str()),
        SavedPane::far(tmp_dir_str()),
    ]);
    assert_eq!(app.panes.len(), 2);
    assert!(matches!(app.panes[0].content, PaneContent::Terminal(_)));
    assert!(matches!(app.panes[1].content, PaneContent::Far(_)));
    // The shell recorded its spawn dir; the Far pane opened on it too.
    assert_eq!(
        app.panes[0].dir.as_deref(),
        Some(std::path::Path::new(tmp_dir_str().as_str()))
    );
    if let PaneContent::Far(f) = &app.panes[1].content {
        assert_eq!(f.active_cwd(), PathBuf::from(tmp_dir_str()));
    }
    // The tracked cwd is put back.
    assert_eq!(app.cwd, PathBuf::from("/"));
}

#[test]
fn restore_from_nothing_is_a_status_no_op() {
    let mut app = CrewApp::default();
    app.restore_from(Vec::new());
    assert!(app.panes.is_empty());
}

#[test]
fn unknown_kind_spawns_nothing() {
    // load_at filters unknown kinds, but restore_from is belt-and-braces
    // for direct callers.
    let mut app = CrewApp::default();
    app.restore_from(vec![SavedPane {
        kind: "hologram".into(),
        dir: None,
        ..Default::default()
    }]);
    assert!(app.panes.is_empty());
}

#[test]
fn session_panes_snapshots_a_crew_chat_pane_by_its_routing_label() {
    // Review-found Critical: detection matched label=="crew" but
    // spawn_crew_pane only set `name` — crew panes silently never saved.
    // spawn_plugin_pane now stamps the routing label; this pins the pair.
    use crate::chat::ChatPane;
    use crate::pane::Pane;
    use crew_plugin::Plugin;
    let plugin = Plugin::spawn("sh", &["-c".to_string(), "cat >/dev/null".to_string()]).unwrap();
    let mut app = CrewApp::default();
    app.panes.push(Pane {
        glide: crate::glide::Glide::default(),
        content: PaneContent::Chat(ChatPane::new(plugin, "crew".into())),
        grid: crew_term::GridSize { cols: 80, rows: 24 },
        rect: crate::spawn::PLACEHOLDER_RECT,
        label: Some("crew".to_string()),
        name: Some("crew".to_string()),
        dir: None,
        activity: false,
        bell: false,
        hidden: false,
        attention: None,
        born_ms: crate::anim::now_ms(),
        uid: crate::paneaddr::next_uid(),
        zoom: None,
        tab: 0,
    });
    let mut want = SavedPane::crew();
    let crew = Some("crew".to_string());
    (want.uid, want.label, want.name) = (app.panes[0].uid, crew.clone(), crew);
    assert_eq!(app.session_panes(), vec![want]);
    // A label-less chat pane (Cmd+J) is NOT snapshot.
    app.panes[0].label = None;
    assert!(app.session_panes().is_empty());
}

#[test]
fn restore_from_reroots_a_remote_far_pane_and_starts_listing() {
    // Task 12: a Far pane whose active panel was browsing a remote persists
    // as `SavedPane::far_remote` and must come back pointed at the same
    // rclone address (re-rooted after the normal local spawn), not at the
    // tracked cwd it was spawned in.
    let mut app = CrewApp {
        cwd: PathBuf::from(tmp_dir_str()),
        ..Default::default()
    };
    app.restore_from(vec![SavedPane::far_remote("gdrive:Photos".into())]);
    assert_eq!(app.panes.len(), 1);
    let PaneContent::Far(f) = &app.panes[0].content else {
        panic!("expected a Far pane");
    };
    let loc = f.active_loc();
    assert!(loc.is_remote(), "restored panel must be remote");
    assert_eq!(loc.rclone_addr(), "gdrive:Photos");
    // Re-rooting also kicks off `begin_list`, mirroring `choose_drive`.
    assert!(f.ops_busy(), "restore should start listing the remote");
}

#[test]
fn restore_from_reopens_a_viewer_on_its_saved_path() {
    let dir = std::env::temp_dir();
    let f = dir.join("session-restore-view-test.txt");
    std::fs::write(&f, "hi\n").unwrap();
    let mut app = CrewApp {
        cwd: PathBuf::from("/"),
        ..Default::default()
    };
    app.restore_from(vec![SavedPane::view(f.to_string_lossy().into_owned())]);
    assert_eq!(app.panes.len(), 1);
    let PaneContent::View(v) = &app.panes[0].content else {
        panic!("expected a View pane");
    };
    assert_eq!(v.path, f, "restored viewer must open the saved path");
    assert!(
        app.zoomed(),
        "a restored viewer opens zoomed, like a fresh /view"
    );
    let _ = std::fs::remove_file(&f);
}

#[test]
fn restoring_a_viewer_among_other_panes_does_not_leave_the_app_zoomed() {
    // Fix 3 regression: a viewer is zoomed, and the restore loop leaves the
    // LAST spawn focused. Restoring `[shell, shell, view]` showed the viewer
    // alone — the user sees one pane and has every reason to think the
    // other two failed to open. Unlike
    // `restore_from_reopens_a_viewer_on_its_saved_path` above (a ONE-entry
    // fixture, the single case where staying zoomed is correct), this fixture
    // is mixed, which is exactly the shape that fixture cannot catch.
    let dir = std::env::temp_dir();
    let f = dir.join("session-restore-view-zoom-test.txt");
    std::fs::write(&f, "hi\n").unwrap();
    let mut app = CrewApp {
        cwd: PathBuf::from("/"),
        ..Default::default()
    };
    app.restore_from(vec![
        SavedPane::shell(tmp_dir_str()),
        SavedPane::shell(tmp_dir_str()),
        SavedPane::view(f.to_string_lossy().into_owned()),
    ]);
    assert_eq!(app.panes.len(), 3, "all three panes should have opened");
    assert!(
        !app.zoomed(),
        "a restored MIXED session must not leave the app zoomed — the other panes are still there"
    );
    let _ = std::fs::remove_file(&f);
}

#[test]
fn restore_cwd_for_a_view_pane_is_the_tracked_cwd_not_the_file_path() {
    // A view pane's `dir` is a FILE path, not a directory a shell/Far spawn
    // could use as a cwd. Restoring must not point the app's tracked cwd at
    // it — even transiently — the way a dir-backed kind's `dir` would.
    let kept = Path::new("/kept");
    let sp = SavedPane::view("/kept/subdir/file.rs".into());
    assert_eq!(
        restore_cwd_for(&sp, kept),
        kept,
        "a view pane's cwd for the iteration must stay the tracked cwd"
    );
}

#[test]
fn restore_from_resolves_a_relative_view_path_against_the_tracked_cwd() {
    // Real `session_panes` always writes an absolute path, but a
    // hand-edited (or older, pre-invariant) session file could carry a
    // relative one — same "the file is user-editable" concern `load_at`
    // already documents. If restore ever pointed the tracked cwd at the
    // view's own (file) path before resolving it, a relative path would
    // resolve against itself instead of the tracked cwd and fail to open.
    let dir = std::env::temp_dir().join(format!("crew-restore-relview-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let f = dir.join("relview.txt");
    std::fs::write(&f, "hi\n").unwrap();
    let mut app = CrewApp {
        cwd: dir.clone(),
        ..Default::default()
    };
    app.restore_from(vec![SavedPane::view("relview.txt".into())]);
    assert_eq!(app.panes.len(), 1, "the relative path must still resolve");
    let PaneContent::View(v) = &app.panes[0].content else {
        panic!("expected a View pane");
    };
    assert_eq!(v.path, f);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn session_panes_snapshots_a_view_pane_with_its_full_path() {
    let dir = std::env::temp_dir();
    let f = dir.join("session-panes-view-test.txt");
    std::fs::write(&f, "hi\n").unwrap();
    let mut app = CrewApp {
        cwd: dir,
        ..Default::default()
    };
    app.open_view(&f.to_string_lossy());
    let mut want = SavedPane::view(f.to_string_lossy().into_owned());
    want.uid = app.panes[0].uid;
    assert_eq!(app.session_panes(), vec![want]);
    let _ = std::fs::remove_file(&f);
}

#[test]
fn session_panes_skips_an_ephemeral_viewer() {
    // Fix 4: `/about` and `??` open their viewer on a SYNTHETIC temp file —
    // saving it like `session_panes_snapshots_a_view_pane_with_its_full_path`
    // (above) expects for a NORMAL viewer would let a run whose only pane is
    // `/about` silently replace a saved multi-shell session with a changelog
    // viewer. This is why the fix must key off the pane being synthetic, not
    // off its path living under `$TMPDIR` — the normal-viewer test above
    // opens a real file that also happens to live there, and must still be
    // saved.
    let mut app = CrewApp::default();
    app.spawn_about_pane();
    assert_eq!(
        app.session_panes(),
        Vec::<SavedPane>::new(),
        "an ephemeral viewer must not be snapshotted"
    );
}

#[test]
fn minimized_panes_restore_minimized_and_focus_lands_visible() {
    let mut app = CrewApp {
        cwd: PathBuf::from("/"),
        ..Default::default()
    };
    let mut min_shell = SavedPane::shell(tmp_dir_str());
    min_shell.min = true;
    // Visible first, minimized LAST — the loop leaves the minimized one
    // focused, which reconcile_grid's focus-restores rule would un-minimize;
    // restore must land focus back on a visible pane.
    app.restore_from(vec![SavedPane::shell(tmp_dir_str()), min_shell]);
    assert_eq!(app.panes.len(), 2);
    assert!(!app.panes[0].hidden);
    assert!(app.panes[1].hidden);
    assert_eq!(app.focused, 0, "focus must land on the visible pane");
}
