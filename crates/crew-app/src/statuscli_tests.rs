use super::*;

fn args(a: &[&str]) -> Vec<String> {
    a.iter().map(|s| s.to_string()).collect()
}

/// Run `crew status a…` against a file standing in for the tty: the exit
/// code and every byte written.
fn written(a: &[&str]) -> (i32, String) {
    let dir = tempfile::tempdir().unwrap();
    let tty = dir.path().join("tty");
    std::fs::write(&tty, "").unwrap();
    let code = emit(&args(a), &tty);
    (code, std::fs::read_to_string(&tty).unwrap())
}

/// The exact bytes reach the terminal, msg base64'd: "Proceed?" is UHJvY2VlZD8=.
#[test]
fn a_report_is_written_whole_to_the_terminal() {
    let (code, out) = written(&[
        "blocked",
        "Proceed?",
        "--kind",
        "permission",
        "--app",
        "claude",
        "--id",
        "hook",
    ]);
    assert_eq!(code, 0);
    assert_eq!(
        out,
        "\x1b]7501;id=hook:state=blocked:kind=permission:app=claude:msg=UHJvY2VlZD8=\x1b\\"
    );
    assert_eq!(
        written(&["clear"]),
        (0, "\x1b]7501;state=clear\x1b\\".into())
    );
}

/// After `--`, a message starting with `-` is the message.
#[test]
fn a_dash_message_goes_after_double_dash() {
    let (_, r) = parse(&args(&["error", "--", "-5 left"])).unwrap();
    assert_eq!(r.unwrap().msg.as_deref(), Some("-5 left"));
    assert!(parse(&args(&["error", "-5 left"]))
        .unwrap_err()
        .contains("unknown option"));
}

/// A line the terminal would read as less than was asked writes nothing and
/// exits 64, never 2 (a hook's 2 blocks the action it hooks).
#[test]
fn a_bad_line_writes_nothing_and_exits_64() {
    for bad in [
        &["done", "--kind", "permission"][..],
        &["working", "--app", "a b"],
        &["sleeping"],
        &["done", "a", "b"],
        &["working", "--progress", "300"],
        &["clear", "msg"],
        &["done", "line\nbreak"],
        &[],
    ] {
        assert_eq!(written(bad), (64, String::new()), "{bad:?}");
    }
}

#[test]
fn no_terminal_exits_1() {
    let gone = std::path::Path::new("/nonexistent-crew-dir/tty");
    assert_eq!(emit(&args(&["done"]), gone), 1);
}
