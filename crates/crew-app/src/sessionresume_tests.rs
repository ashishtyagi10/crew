use super::*;
use crate::sessionsave::{load_at, save_at, SavedPane};

fn tmp(name: &str) -> std::path::PathBuf {
    std::env::temp_dir().join(format!(
        "crew-sessresume-{name}-{}.toml",
        std::process::id()
    ))
}

fn claude(dir: &str, session: &str) -> SavedPane {
    SavedPane {
        resume: Some(SavedResume {
            argv: vec!["claude".into(), "--resume".into(), session.into()],
            rule: "claude".into(),
            ..Default::default()
        }),
        ..SavedPane::shell(dir.into())
    }
}

/// Two Claude panes in one folder are two sessions; two plain shells there
/// are still one pane.
#[test]
fn two_programs_in_one_folder_are_two_panes() {
    let here = std::env::temp_dir().to_string_lossy().into_owned();
    let p = tmp("dedupe");
    save_at(
        Some(p.clone()),
        vec![
            claude(&here, "a"),
            claude(&here, "b"),
            claude(&here, "b"),
            SavedPane::shell(here.clone()),
            SavedPane::shell(here.clone()),
        ],
    );
    let back = load_at(Some(p.clone()));
    let sessions: Vec<_> = back
        .iter()
        .map(|sp| sp.resume.as_ref().map(|r| r.argv[2].clone()))
        .collect();
    assert_eq!(sessions, vec![Some("a".into()), Some("b".into()), None]);
    let _ = std::fs::remove_file(p);
}

#[test]
fn identity_and_resume_survive_the_file() {
    let here = std::env::temp_dir().to_string_lossy().into_owned();
    let p = tmp("rt");
    let mut sp = claude(&here, "s");
    (sp.uid, sp.label, sp.name) = (7, Some("tests".into()), Some("api".into()));
    sp.resume.as_mut().unwrap().tried = true;
    save_at(Some(p.clone()), vec![sp.clone()]);
    assert_eq!(load_at(Some(p.clone())), vec![sp]);
    let _ = std::fs::remove_file(p);
}

/// A file from before these fields loads, and a pane without them writes
/// none of their keys — old builds read new files the same way.
#[test]
fn a_plain_pane_writes_none_of_the_new_keys() {
    let here = std::env::temp_dir().to_string_lossy().into_owned();
    let p = tmp("plain");
    save_at(Some(p.clone()), vec![SavedPane::shell(here.clone())]);
    let text = std::fs::read_to_string(&p).unwrap();
    for key in ["uid", "label", "name", "resume", "tried"] {
        assert!(!text.contains(key), "wrote {key}: {text}");
    }
    std::fs::write(&p, format!("[[panes]]\nkind = \"shell\"\ndir = {here:?}\n")).unwrap();
    assert_eq!(load_at(Some(p.clone())), vec![SavedPane::shell(here)]);
    let _ = std::fs::remove_file(p);
}
