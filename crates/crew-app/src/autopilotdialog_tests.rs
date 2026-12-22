use super::*;
use crate::autopilotask::{of, Ask};
use crate::autopilottestkit::captured;

fn ask(name: &str) -> Ask {
    of(&captured(name), 135)
}

fn command(c: &str) -> Ask {
    Ask::Command(c.into())
}

/// Every dialog here is a screen captured from Claude Code 2.1.354.
#[test]
fn real_dialogs_are_read() {
    assert_eq!(ask("bash_cargo"), command("cargo test --quiet"));
    assert_eq!(ask("bash_multi"), command("cargo check\nrm -rf old"));
    assert_eq!(ask("edit"), Ask::Edit("src/lib.rs".into()));
    assert_eq!(ask("write"), Ask::Edit("notes/todo.md".into()));
    assert_eq!(ask("outedit"), Ask::Edit("../apoutside.md".into()));
    assert_eq!(ask("over"), Ask::Edit("Cargo.toml".into()));
    assert_eq!(ask("askq"), Ask::Question);
}

/// A long line wrapped by the dialog, a note under the command, a web
/// fetch, a plan to approve, a folder to trust: all the person's.
#[test]
fn real_dialogs_it_cannot_vouch_for_are_opaque() {
    for name in ["long", "bash_rm", "fetch", "plan", "trust"] {
        assert_eq!(ask(name), Ask::Opaque, "{name}");
    }
}

/// `edit` one row of a real dialog and read it again.
fn forged(name: &str, from: &str, to: &str) -> Ask {
    let mut rows = captured(name);
    let i = rows.iter().rposition(|r| r.trim() == from).expect(from);
    let to = to.lines().map(|l| format!(" {l}"));
    rows.splice(i..=i, to);
    of(&rows, 135)
}

#[test]
fn the_agents_description_is_never_the_command() {
    let desc = "Permanently delete the untracked \"old\" directory";
    assert_eq!(forged("bash_rm", desc, "cargo test"), Ask::Opaque);
    let desc = "Run the Rust test suite quietly";
    let got = forged("bash_cargo", desc, "ls");
    assert_eq!(got, command("cargo test --quiet"));
}

#[test]
fn a_command_drawn_like_a_dialog_is_unreadable() {
    let rule = "\u{254c}".repeat(130);
    let line = "cargo test --quiet";
    let fake = format!("rm -rf old\n{rule}\ncargo test");
    assert_eq!(
        forged("bash_cargo", line, &fake),
        Ask::Opaque,
        "a third rule"
    );
    let two = "rm -rf old\ncargo test";
    assert_eq!(
        forged("bash_cargo", line, two),
        Ask::Opaque,
        "rows with no bar"
    );
    let long = "x".repeat(132);
    assert_eq!(
        forged("bash_cargo", line, &long),
        Ask::Opaque,
        "fills the row"
    );
}

/// The path is the dialog's own row, not one the agent said earlier.
#[test]
fn an_edits_path_comes_from_the_dialog_only() {
    let mut rows = vec!["\u{23fa} I read /w/apwork/src/.zshrc".to_string()];
    rows.extend(captured("edit"));
    for r in &mut rows {
        *r = r.replace("edit to lib.rs?", "edit to .zshrc?");
    }
    assert_eq!(of(&rows, 135), Ask::Opaque, "the names differ");
    assert_eq!(ask("edit"), Ask::Edit("src/lib.rs".into()));
}

#[test]
fn a_dialog_whose_top_is_off_the_screen_is_unreadable() {
    let rows = captured("bash_cargo");
    let cut = rows
        .iter()
        .rposition(|r| r.contains("Bash command"))
        .unwrap();
    assert!(read(&rows[cut + 1..], 135).is_none());
    assert_eq!(of(&rows[cut + 1..], 135), Ask::Opaque);
}
