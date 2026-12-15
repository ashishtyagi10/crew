use super::*;
use crate::sessionresume::SavedResume;
use crate::sessionsave::save_at;

fn tmp(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("crew-tried-{name}-{}.toml", std::process::id()))
}

fn resumed() -> SavedPane {
    let dir = std::env::temp_dir().to_string_lossy().into_owned();
    SavedPane {
        resume: Some(SavedResume {
            argv: vec!["claude".into(), "--resume".into(), "x".into()],
            asked: vec!["claude".into(), "--resume".into(), "x".into()],
            rule: "claude".into(),
            ..Default::default()
        }),
        ..SavedPane::shell(dir)
    }
}

fn tried(p: &Path) -> Vec<bool> {
    load_at(Some(p.to_path_buf()))
        .iter()
        .map(|sp| sp.resume.as_ref().is_some_and(|r| r.tried))
        .collect()
}

/// The file says tried BEFORE any pane spawns — `take_at` is all
/// `/restore` does before spawning — while this restore still runs it.
/// A second restore from the same file (crew crashed) runs nothing.
#[test]
fn the_file_is_marked_tried_before_the_panes_are_handed_out() {
    let p = tmp("mark");
    save_at(Some(p.clone()), vec![resumed()]);
    assert_eq!(tried(&p), [false]);
    let first = take_at(Some(p.clone()));
    assert_eq!(tried(&p), [true]);
    assert!(first[0].resume.as_ref().is_some_and(|r| !r.tried));
    let again = take_at(Some(p.clone()));
    assert!(again[0].resume.as_ref().is_some_and(|r| r.tried));
    let _ = std::fs::remove_file(&p);
}

/// A crash mid-restore leaves prev marked and, being just written, the
/// newer file; the crashed run's live session must still rotate in.
#[test]
fn a_spent_prev_does_not_outrank_the_live_file() {
    let (live, prev) = (tmp("live"), tmp("prev"));
    save_at(Some(live.clone()), vec![SavedPane::shell("/".into())]);
    save_at(Some(prev.clone()), vec![resumed()]);
    take_at(Some(prev.clone()));
    let later = std::time::SystemTime::now() + std::time::Duration::from_secs(60);
    let f = std::fs::File::options().write(true).open(&prev).unwrap();
    f.set_modified(later).unwrap();
    assert!(spent(&prev));
    crate::sessionfile::rotate_at(&live, &prev);
    assert!(!live.exists());
    let back = load_at(Some(prev.clone()));
    assert_eq!(back.len(), 1);
    assert!(back[0].resume.is_none(), "{back:?}");
    let _ = std::fs::remove_file(&prev);
}

#[test]
fn an_untried_prev_is_not_spent() {
    let p = tmp("unspent");
    save_at(Some(p.clone()), vec![resumed()]);
    assert!(!spent(&p));
    let _ = std::fs::remove_file(&p);
}
