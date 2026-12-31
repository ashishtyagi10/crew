use std::time::{Duration, Instant};

use super::*;

const T: Duration = Duration::from_secs(10);

/// A run nobody stops.
fn run_with(cmd: &str, limit: Duration) -> Result<String, String> {
    super::run_with(cmd, limit, &AtomicBool::new(false))
}

#[test]
fn run_reports_exit_and_stdout() {
    let r = run_with("echo hi", T).unwrap();
    assert_eq!(r, "exit 0\nhi\n");
}

#[test]
fn run_reports_nonzero_exit_and_stderr_as_ok() {
    let r = run_with("echo oops >&2; exit 3", T).unwrap();
    assert!(r.starts_with("exit 3\n"), "{r}");
    assert!(r.contains("--- stderr ---\noops"), "{r}");
}

#[test]
fn run_times_out_and_kills() {
    let start = Instant::now();
    let e = run_with("sleep 30", Duration::from_millis(200)).unwrap_err();
    assert!(start.elapsed() < Duration::from_secs(5), "killed promptly");
    assert!(e.contains("timed out"), "{e}");
    // A limit that only says no leaves the user to guess it is adjustable.
    assert!(e.contains("CREW_SYS_TIMEOUT_MS"), "{e}");
}

/// The last thing it printed is where it was, from a command it left behind too.
#[test]
fn a_killed_command_says_what_it_had_printed() {
    let limit = Duration::from_millis(1_500);
    let e = run_with("echo one; echo two >&2; sleep 30", limit).unwrap_err();
    let end = "it had printed:\none\n--- stderr ---\ntwo";
    assert!(e.ends_with(end), "{e}");
    let e = run_with("(echo late; sleep 30) & wait", limit).unwrap_err();
    assert!(e.ends_with("it had printed:\nlate"), "{e}");
    let e = run_with("sleep 30", Duration::from_millis(200)).unwrap_err();
    assert!(e.ends_with("it had printed nothing"), "{e}");
}

/// The default deadline itself is pinned by a `const` assertion next to the
/// constant in `sysrun.rs` — a compile error beats a test failure for an
/// invariant that is knowable without running anything.

#[test]
fn run_caps_output() {
    // ~1 MB of output; capture must stop at CAP without hanging on the pipe.
    let r = run_with("yes x | head -c 1000000", T).unwrap();
    assert!(
        r.len() <= super::super::systools::CAP + 200,
        "got {}",
        r.len()
    );
    assert!(
        r.contains("(output truncated at 64 KB)"),
        "cap notice present"
    );
}

#[test]
fn run_is_noninteractive() {
    // `cat` with a null stdin exits immediately instead of waiting for input.
    let r = run_with("cat", T).unwrap();
    assert_eq!(r, "exit 0\n");
}

#[test]
fn run_does_not_block_on_backgrounded_descendant() {
    // `sh` exits immediately after backgrounding `sleep 30 &`, but that
    // descendant inherits the stdout pipe write-end. If we joined the drain
    // thread unconditionally, this would hang for ~30s waiting for the pipe
    // to see EOF, well past the 10s deadline we pass in. The fix must return
    // promptly instead of blocking on the orphaned descendant.
    let start = Instant::now();
    let r = run_with("echo hi; sleep 30 &", Duration::from_secs(10)).unwrap();
    assert!(
        start.elapsed() < Duration::from_secs(5),
        "returned promptly, not blocked on the backgrounded child"
    );
    assert!(r.contains("hi"));
}
