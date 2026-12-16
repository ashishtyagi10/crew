use super::*;
use crate::skillhooks::tests::FIXTURE;
use crate::skillsetup::{run, Verb};
use std::path::Path;

fn opts(verb: Verb) -> Opts {
    Opts {
        verb,
        agent: Agent::Claude,
        project: false,
        dry_run: false,
        force: false,
    }
}

/// A fresh Claude folder in a temp dir: never the real one.
fn claude() -> (tempfile::TempDir, Target) {
    let d = tempfile::tempdir().unwrap();
    let t = Target::under(&d.path().join(".claude"));
    (d, t)
}

fn read(p: &Path) -> String {
    std::fs::read_to_string(p).unwrap()
}

#[test]
fn setup_installs_then_status_is_current_and_a_second_setup_writes_nothing() {
    let (_d, t) = claude();
    assert_eq!(run(&t, opts(Verb::Status)).1, 1);
    let (out, code) = run(&t, opts(Verb::Setup));
    assert_eq!(code, 0, "{out}");
    assert_eq!(read(&t.skill_md()), skillstub::text());
    assert!(read(&t.settings).contains("crew hook claude SessionStart"));
    assert!(out.contains("restart sessions"), "{out}");
    let (out, code) = run(&t, opts(Verb::Status));
    assert_eq!((code, out.matches("current").count()), (0, 2), "{out}");
    let (out, code) = run(&t, opts(Verb::Setup));
    assert_eq!(code, 0);
    assert!(!out.contains("wrote") && !out.contains("restart"), "{out}");
}

#[test]
fn setup_then_remove_leaves_the_settings_file_byte_for_byte() {
    let (_d, t) = claude();
    std::fs::create_dir_all(t.settings.parent().unwrap()).unwrap();
    std::fs::write(&t.settings, FIXTURE).unwrap();
    assert_eq!(run(&t, opts(Verb::Setup)).1, 0);
    assert_ne!(read(&t.settings), FIXTURE);
    let (out, code) = run(&t, opts(Verb::Remove));
    assert_eq!(code, 0, "{out}");
    assert_eq!(read(&t.settings), FIXTURE);
    assert!(!t.dir.exists(), "the empty skill folder goes too");
    // Nothing left to remove is not an error.
    let (out, code) = run(&t, opts(Verb::Remove));
    assert_eq!((code, out.matches("missing").count()), (0, 2), "{out}");
}

#[test]
fn a_skill_crew_did_not_write_is_left_alone_unless_forced() {
    let (_d, t) = claude();
    std::fs::create_dir_all(&t.dir).unwrap();
    std::fs::write(t.skill_md(), "---\nname: crew-panes\n---\nmine\n").unwrap();
    let (out, code) = run(&t, opts(Verb::Status));
    assert!(code == 1 && out.contains("foreign"), "{out}");
    let (out, code) = run(&t, opts(Verb::Setup));
    assert!(code == 1 && out.contains("nothing written"), "{out}");
    assert_eq!(read(&t.skill_md()), "---\nname: crew-panes\n---\nmine\n");
    assert!(!t.settings.exists(), "a refusal writes neither file");
    assert_eq!(run(&t, opts(Verb::Remove)).1, 1);
    assert!(t.skill_md().exists());
    let force = |verb| Opts {
        force: true,
        ..opts(verb)
    };
    assert_eq!(run(&t, force(Verb::Setup)).1, 0);
    assert_eq!(read(&t.skill_md()), skillstub::text());
    // A folder holding only someone else's files is foreign too.
    std::fs::remove_file(t.skill_md()).unwrap();
    std::fs::write(t.dir.join("notes.md"), "x").unwrap();
    assert!(run(&t, opts(Verb::Status)).0.contains("foreign"));
}

#[test]
fn an_older_crews_skill_is_outdated_and_setup_rewrites_it() {
    let (_d, t) = claude();
    assert_eq!(run(&t, opts(Verb::Setup)).1, 0);
    let old = skillstub::text().replace("Run `crew skill show`", "Run `crew skill guide`");
    std::fs::write(t.skill_md(), &old).unwrap();
    let (out, code) = run(&t, opts(Verb::Status));
    assert!(code == 1 && out.starts_with("skill  outdated"), "{out}");
    assert_eq!(run(&t, opts(Verb::Setup)).1, 0);
    assert_eq!(read(&t.skill_md()), skillstub::text());
    // remove takes an outdated stub; a file beside it keeps the folder.
    std::fs::write(t.skill_md(), &old).unwrap();
    std::fs::write(t.dir.join("keep.txt"), "x").unwrap();
    assert_eq!(run(&t, opts(Verb::Remove)).1, 0);
    assert!(!t.skill_md().exists() && t.dir.join("keep.txt").exists());
}

#[test]
fn dry_run_prints_the_change_and_writes_nothing() {
    let (_d, t) = claude();
    std::fs::create_dir_all(t.settings.parent().unwrap()).unwrap();
    std::fs::write(&t.settings, FIXTURE).unwrap();
    let dry = |verb| Opts {
        dry_run: true,
        ..opts(verb)
    };
    let (out, code) = run(&t, dry(Verb::Setup));
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("+    \"SessionEnd\": ["), "{out}");
    assert!(out.contains("+Run `crew skill show`"), "{out}");
    assert!(
        !out.lines().any(|l| l.starts_with('-')),
        "setup only adds: {out}"
    );
    assert_eq!(read(&t.settings), FIXTURE);
    assert!(!t.dir.exists());
    assert_eq!(run(&t, opts(Verb::Setup)).1, 0);
    let on = read(&t.settings);
    let (out, _) = run(&t, dry(Verb::Remove));
    assert!(
        out.contains("-    \"SessionEnd\": [") && out.contains("be deleted"),
        "{out}"
    );
    assert_eq!(read(&t.settings), on);
    assert!(t.skill_md().exists());
}

#[test]
fn a_settings_file_that_is_not_json_is_refused_whole() {
    let (_d, t) = claude();
    std::fs::create_dir_all(t.settings.parent().unwrap()).unwrap();
    let bad = "{\n  // a comment\n  \"a\": 1\n}\n";
    std::fs::write(&t.settings, bad).unwrap();
    for verb in [Verb::Setup, Verb::Remove, Verb::Status] {
        let (out, code) = run(&t, opts(verb));
        assert!(code == 1 && out.contains("not JSON"), "{verb:?}: {out}");
    }
    assert_eq!(read(&t.settings), bad);
    assert!(!t.dir.exists(), "no skill without its hooks");
}

#[cfg(unix)]
#[test]
fn a_linked_settings_file_is_written_through_and_keeps_its_mode() {
    use std::os::unix::fs::PermissionsExt;
    let (d, t) = claude();
    std::fs::create_dir_all(t.settings.parent().unwrap()).unwrap();
    let real = d.path().join("dotfiles-settings.json");
    std::fs::write(&real, FIXTURE).unwrap();
    std::fs::set_permissions(&real, std::fs::Permissions::from_mode(0o600)).unwrap();
    std::os::unix::fs::symlink(&real, &t.settings).unwrap();
    assert_eq!(run(&t, opts(Verb::Setup)).1, 0);
    assert!(std::fs::symlink_metadata(&t.settings)
        .unwrap()
        .file_type()
        .is_symlink());
    assert!(read(&real).contains("crew hook claude SessionEnd"));
    assert_eq!(
        std::fs::metadata(&real).unwrap().permissions().mode() & 0o777,
        0o600
    );
}

#[test]
fn a_file_in_another_layout_comes_back_as_the_same_values_in_order() {
    let (_d, t) = claude();
    std::fs::create_dir_all(t.settings.parent().unwrap()).unwrap();
    let compact =
        r#"{"z":1,"hooks":{"Stop":[{"hooks":[{"type":"command","command":"say"}]}]},"a":[1,2]}"#;
    std::fs::write(&t.settings, compact).unwrap();
    assert_eq!(run(&t, opts(Verb::Setup)).1, 0);
    assert_eq!(run(&t, opts(Verb::Remove)).1, 0);
    // Reprinted two-space, but the same values and key order.
    assert_eq!(
        Json::parse(&read(&t.settings)).unwrap(),
        Json::parse(compact).unwrap()
    );
}

#[path = "skillchange_codex_tests.rs"]
mod codex;
