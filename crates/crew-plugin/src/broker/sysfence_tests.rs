//! Real `sandbox-exec` runs: the fence is the kernel's, so only a real child
//! proves it. Both dirs sit under the crate's `target/`, NOT the temp dir,
//! because the temp dirs are writable by design and would prove nothing.
use std::path::{Path, PathBuf};
use std::process::Stdio;

use super::*;

/// A fresh `<target>/sysfence/<name>-<pid>/{in,out}` pair.
fn dirs(name: &str) -> (PathBuf, PathBuf) {
    let base = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/sysfence")
        .join(format!("{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let (inside, outside) = (base.join("in"), base.join("out"));
    std::fs::create_dir_all(&inside).unwrap();
    std::fs::create_dir_all(&outside).unwrap();
    (
        inside.canonicalize().unwrap(),
        outside.canonicalize().unwrap(),
    )
}

/// Runs `cmd` fenced to `root`: (exit code, stderr).
fn fenced(cmd: &str, root: &Path) -> (i32, String) {
    let out = shell_in(cmd, Some(root))
        .stdin(Stdio::null())
        .output()
        .expect("spawn sandbox-exec");
    (
        out.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

#[test]
fn a_fenced_shell_writes_inside_the_root_and_not_outside_it() {
    let (inside, outside) = dirs("write");
    let (code, err) = fenced(&format!("echo hi > '{}/a'", inside.display()), &inside);
    assert_eq!(code, 0, "inside write refused: {err}");
    assert_eq!(std::fs::read_to_string(inside.join("a")).unwrap(), "hi\n");

    let (code, err) = fenced(&format!("echo hi > '{}/b'", outside.display()), &inside);
    assert_ne!(code, 0, "outside write allowed");
    assert!(err.contains("Operation not permitted"), "{err}");
    assert!(!outside.join("b").exists(), "the file was written anyway");
}

#[test]
fn a_fenced_shell_still_reads_outside_and_writes_temp_and_dev_null() {
    let (inside, outside) = dirs("read");
    std::fs::write(outside.join("r"), "seen").unwrap();
    let tmp = std::env::temp_dir().join(format!("sysfence-{}", std::process::id()));
    let cmd = format!(
        "cat '{}/r' > /dev/null && echo t > '{}' && echo t > /tmp/sysfence-$$ && rm /tmp/sysfence-$$",
        outside.display(),
        tmp.display()
    );
    let (code, err) = fenced(&cmd, &inside);
    let _ = std::fs::remove_file(&tmp);
    assert_eq!(
        code, 0,
        "a build's ordinary reads and temp writes must pass: {err}"
    );
}

#[test]
fn the_plain_shell_is_unfenced() {
    let (_, outside) = dirs("plain");
    let target = outside.join("c");
    let st = shell_in(&format!("echo hi > '{}'", target.display()), None)
        .status()
        .unwrap();
    assert!(st.success() && target.exists());
}

#[test]
fn a_quote_in_the_root_cannot_end_the_profile_literal() {
    let p = profile(Path::new("/a\"b\\c"));
    assert!(p.contains(r#"(subpath "/a\"b\\c")"#), "{p}");
}

#[test]
fn a_refused_write_says_which_roots_may_be_written() {
    let root = Path::new("/w");
    let out = note_in(
        "exit 1\n--- stderr ---\nx: Operation not permitted".into(),
        root,
    );
    assert!(
        out.ends_with("may write only inside /w and the temp dirs)"),
        "{out}"
    );
    assert_eq!(note_in("exit 0\nok".into(), root), "exit 0\nok");
}
