use super::*;

/// In the temp dir: `load_at` drops panes whose dir is missing (`/tmp` on Windows).
fn at(window: usize) -> SavedPane {
    SavedPane {
        window,
        ..SavedPane::shell(std::env::temp_dir().to_string_lossy().into_owned())
    }
}

/// Two windows, each with a shell in the same directory — what happens the
/// moment you open a second window in the same project: two panes, not one.
#[test]
fn the_same_pane_in_two_windows_is_two_panes() {
    let dir = std::env::temp_dir().join("crew-session-windows.toml");
    save_at(Some(dir.clone()), vec![at(0), at(1)]);
    let back = load_at(Some(dir.clone()));
    assert_eq!(back.len(), 2, "one of the windows was deduped away");
    assert_eq!(back[0].window, 0);
    assert_eq!(back[1].window, 1);
    let _ = std::fs::remove_file(dir);
}

/// …while the same pane twice in the SAME window is still one pane.
#[test]
fn the_same_pane_twice_in_one_window_is_still_one() {
    let dir = std::env::temp_dir().join("crew-session-dedupe.toml");
    save_at(Some(dir.clone()), vec![at(0), at(0)]);
    assert_eq!(load_at(Some(dir.clone())).len(), 1);
    let _ = std::fs::remove_file(dir);
}

/// A file from before windows existed says nothing about them.
#[test]
fn a_pane_in_the_first_window_writes_no_window_key() {
    let dir = std::env::temp_dir().join("crew-session-old.toml");
    save_at(Some(dir.clone()), vec![at(0)]);
    let text = std::fs::read_to_string(&dir).expect("written");
    assert!(!text.contains("window"), "wrote: {text}");
    let _ = std::fs::remove_file(dir);
}
