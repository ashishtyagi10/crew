//! A password read is line mode with echo off; a prompt or a plain command is not.
use super::asks_password;
use crate::pty::PtyTerm;
use crate::GridSize;
use std::io::Write;
use std::time::{Duration, Instant};

#[test]
fn only_line_mode_without_echo_is_a_password() {
    let (canon, echo) = (libc::ICANON, libc::ECHO);
    assert!(asks_password(canon));
    assert!(
        !asks_password(canon | echo),
        "a command reading a line it echoes"
    );
    assert!(
        !asks_password(0),
        "a line editor at the prompt: raw, no echo"
    );
    assert!(!asks_password(echo), "raw with echo");
}

/// Poll `t` for up to 5 s until `reads_password()` is `want`.
fn settles(t: &mut PtyTerm, want: bool) -> bool {
    let deadline = Instant::now() + Duration::from_secs(5);
    while Instant::now() < deadline {
        t.try_read();
        if t.reads_password() == want {
            return true;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    false
}

/// A real shell: `stty -echo` then a command that reads the tty is the
/// shape `sudo` leaves; a plain `sleep` (echo on) is not.
#[test]
fn a_real_pane_reads_a_password_only_with_echo_off() {
    let mut t = PtyTerm::spawn(GridSize { cols: 40, rows: 10 }, "sh").unwrap();
    let mut w = t.writer();
    w.write_all(b"sleep 30\n").unwrap();
    w.flush().unwrap();
    // Give the shell time to hand the tty to sleep (line mode, echo on).
    std::thread::sleep(Duration::from_millis(400));
    assert!(
        settles(&mut t, false),
        "a plain command is not a password read"
    );
    // Ctrl+C the sleep; turn echo off, then wait in line mode.
    w.write_all(b"\x03").unwrap();
    w.write_all(b"stty -echo; sleep 30\n").unwrap();
    w.flush().unwrap();
    assert!(
        settles(&mut t, true),
        "echo off in line mode reads as a password"
    );
}
