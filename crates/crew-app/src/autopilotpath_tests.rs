use std::path::PathBuf;

use crate::autopilotask::Ask;
use crate::autopilotsafe::{check, command};

fn root() -> PathBuf {
    PathBuf::from("/work/proj")
}

fn ok(cmd: &str) -> bool {
    command(cmd, Some(&root())).is_ok()
}

/// One rule on every system: a Windows path is judged the same on a Mac, so
/// these run where the release gate does.
#[test]
fn windows_paths_outside_the_project_are_refused() {
    let edit = |p: &str| check(&Ask::Edit(p.into()), Some(&root()));
    let bad = [
        r"\Windows\win.ini",
        r"\\server\share\x",
        r"C:\Users\me\x",
        "C:/Users/me/x",
        "C:x",
        r"..\x",
        r"src\..\..\x",
        r"sub\.git\config",
        ".git./config",
        "GIT~1/config",
    ];
    let missed: Vec<_> = bad
        .into_iter()
        .filter(|p| edit(p).is_ok() || ok(&format!("cat {p}")))
        .collect();
    assert!(missed.is_empty(), "approved: {missed:#?}");
    assert!(edit(r"src\main.rs").is_ok());
}

#[test]
fn a_word_spelled_oddly_is_still_that_word() {
    let bad = [
        r"cat \/etc/passwd",
        r"cat .\./x",
        r#"cat ."."/x"#,
        r"cat .e\nv",
        "cat .ENV",
        "cat .Git/config",
        "cat {/etc/passwd,x}",
        "make -C/elsewhere",
        "grep -f/etc/passwd x",
        "cargo build --manifest-path=/elsewhere/a=b/Cargo.toml",
        r#"find . "-delete""#,
        r"find . -del\ete",
        "find . '-exec' touch x",
        r#"git "-c" core.pager=evil log"#,
        r#"sort "-o" out.txt in.txt"#,
        "cargo '-Zunstable-options' build",
        "git diff --outp=patch",
        "sort --ou=f in.txt",
        "git grep -O./evil foo",
        "rg --hostname-bin=./evil foo",
        "cat .e*",
        "git show HEAD:.env",
    ];
    let missed: Vec<_> = bad.into_iter().filter(|c| ok(c)).collect();
    assert!(missed.is_empty(), "approved: {missed:#?}");
    for c in [
        "cargo test autopilotsafe::tests",
        "cargo test a::b",
        "go test ./...",
        "git diff HEAD~1",
        "ls ./src",
    ] {
        assert!(ok(c), "{c} was refused: {:?}", command(c, Some(&root())));
    }
}
