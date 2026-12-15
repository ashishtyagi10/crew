use super::*;

/// 22+ characters of `[A-Za-z0-9_-]`, as the spec asks, and never repeated.
#[test]
fn a_token_is_long_url_safe_and_fresh() {
    let a = Token::fresh().expect("the OS RNG works here");
    let b = Token::fresh().expect("the OS RNG works here");
    assert!(a.0.len() >= 22, "len {}", a.0.len());
    let ok = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '_';
    assert!(a.0.chars().all(ok), "not url-safe");
    assert!(a.0 != b.0, "two tokens matched");
}

/// A token left in the env (crew's own, or a caller's) never reaches a pane
/// that has none of its own.
#[test]
fn an_inherited_token_is_dropped() {
    let mut cmd = CommandBuilder::new("sh");
    cmd.env(VAR, "outer");
    hand(&mut cmd, None);
    assert!(cmd.get_env(VAR).is_none());
}

/// A pane's own token replaces whatever was there.
#[test]
fn the_panes_own_token_wins() {
    let mut cmd = CommandBuilder::new("sh");
    cmd.env(VAR, "outer");
    let t = Token::fresh().unwrap();
    hand(&mut cmd, Some(&t));
    assert_eq!(cmd.get_env(VAR).and_then(|v| v.to_str()), Some(t.expose()));
}

/// The shell in a real pty sees exactly the token its `PtyTerm` holds, even
/// when the caller's `env` tried to hand it another one.
#[cfg(unix)]
#[test]
fn the_child_sees_the_token_the_pane_holds() {
    use crate::model::{GridSize, TermModel};
    use std::io::Write;
    use std::time::{Duration, Instant};
    let size = GridSize { cols: 80, rows: 10 };
    let mut term =
        crate::PtyTerm::spawn_with_env(size, "sh", &[], None, &[(VAR, "caller")]).unwrap();
    let want = format!("<{}>", term.token.as_ref().expect("a token").expose());
    let mut w = term.writer();
    w.write_all(b"printf '<%s>' \"$OSC7577_TOKEN\"\n").unwrap();
    w.flush().unwrap();
    let text = |t: &crate::PtyTerm| {
        let mut cs = t.cells(true);
        cs.sort_by_key(|c| (c.row, c.col));
        cs.iter().map(|c| c.c).collect::<String>()
    };
    let end = Instant::now() + Duration::from_secs(5);
    while Instant::now() < end && !text(&term).contains(&want) {
        term.try_read();
        std::thread::sleep(Duration::from_millis(20));
    }
    let seen = text(&term);
    assert!(seen.contains(&want), "the pane's token never showed");
    assert!(!seen.contains("<caller>"), "the caller's token got through");
}
