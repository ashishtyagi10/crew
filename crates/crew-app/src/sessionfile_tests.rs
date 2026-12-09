use super::*;

fn dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("crew-sessfile-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    d
}

fn put(p: &Path, text: &str, secs_ago: u64) {
    std::fs::write(p, text).unwrap();
    let t = std::time::SystemTime::now() - std::time::Duration::from_secs(secs_ago);
    std::fs::File::options()
        .write(true)
        .open(p)
        .unwrap()
        .set_modified(t)
        .unwrap();
}

#[cfg(unix)]
#[test]
fn the_file_is_private_and_a_new_folder_too() {
    use std::os::unix::fs::PermissionsExt;
    let d = dir("mode");
    let p = d.join("session.toml");
    write_private(&p, "x").unwrap();
    assert_eq!(
        std::fs::metadata(&p).unwrap().permissions().mode() & 0o777,
        0o600
    );
    assert_eq!(
        std::fs::metadata(&d).unwrap().permissions().mode() & 0o777,
        0o700
    );
    write_private(&p, "y").unwrap();
    assert_eq!(std::fs::read_to_string(&p).unwrap(), "y");
    let left: Vec<_> = std::fs::read_dir(&d).unwrap().collect();
    assert_eq!(left.len(), 1, "a temp file was left behind");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn launch_moves_the_last_runs_file_to_where_restore_reads() {
    let d = dir("rot");
    std::fs::create_dir_all(&d).unwrap();
    let (live, prev) = (d.join("session.toml"), d.join("session.prev.toml"));
    put(&prev, "old", 60);
    put(&live, "last run", 0);
    rotate_at(&live, &prev);
    assert_eq!(std::fs::read_to_string(&prev).unwrap(), "last run");
    assert!(!live.exists());
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_run_that_never_saved_leaves_the_older_session_on_offer() {
    let d = dir("none");
    std::fs::create_dir_all(&d).unwrap();
    let (live, prev) = (d.join("session.toml"), d.join("session.prev.toml"));
    put(&prev, "old", 60);
    rotate_at(&live, &prev);
    assert_eq!(std::fs::read_to_string(&prev).unwrap(), "old");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_newer_restore_file_beats_an_older_live_one() {
    let d = dir("newer");
    std::fs::create_dir_all(&d).unwrap();
    let (live, prev) = (d.join("session.toml"), d.join("session.prev.toml"));
    put(&prev, "newer", 0);
    put(&live, "stale", 60);
    rotate_at(&live, &prev);
    assert_eq!(std::fs::read_to_string(&prev).unwrap(), "newer");
    assert!(
        !live.exists(),
        "the stale live file would rotate in next launch"
    );
    let _ = std::fs::remove_dir_all(d);
}

/// The whole point of two files: after launch, this run saving its own panes
/// must not touch the session `/restore` offers.
#[test]
fn saving_this_run_never_spends_the_session_restore_offers() {
    use crate::sessionsave::{load_at, save_at, SavedPane};
    let d = dir("keep");
    let (live, prev) = (d.join("session.toml"), d.join("session.prev.toml"));
    let here = std::env::temp_dir().to_string_lossy().into_owned();
    save_at(
        Some(live.clone()),
        vec![SavedPane::crew(), SavedPane::shell(here.clone())],
    );
    rotate_at(&live, &prev);
    save_at(Some(live.clone()), vec![SavedPane::todo()]);
    save_at(Some(live.clone()), Vec::new());
    let offered = load_at(Some(prev));
    assert_eq!(offered, vec![SavedPane::crew(), SavedPane::shell(here)]);
    let _ = std::fs::remove_dir_all(d);
}

/// `/restore` and the welcome hint read the last run's file, never the one
/// this run is saving to.
#[test]
fn restore_reads_the_prev_file_and_saves_go_to_the_live_one() {
    assert_eq!(crate::sessionsave::path(), prev_path());
    assert_ne!(prev_path(), live_path());
}
