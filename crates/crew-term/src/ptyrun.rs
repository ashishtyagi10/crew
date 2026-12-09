//! A `crew pane run` pane's exit code (child module of `pty`; see
//! [`crate::runmark`]).
use super::*;
use crate::runmark::RunState;

/// How long [`PtyTerm::run_state`] waits, once, for the OS to reap a child
/// whose output already ended. The reader seeing EOF does not mean the child
/// is reaped, and a blocking `wait` on the GUI thread could hang on a child
/// that closed its terminal but lives on.
const REAP_MS: u64 = 100;

impl PtyTerm {
    /// Make this a run pane whose code is the wrapper's report tagged `aid`.
    pub fn watch_run(&mut self, aid: String) {
        self.core.run_watch().tagged(aid);
    }

    /// Make this a run pane whose code is the child's own exit status (no
    /// wrapper: `--shell none`, and Windows).
    pub fn watch_exit(&mut self) {
        self.core.run_watch().child();
    }

    /// The run's code once it is known (`Some(None)`: it ended without
    /// one), read without polling the child: what `crew pane ls` shows.
    pub fn run_code(&self) -> Option<Option<i32>> {
        self.core.run_code()
    }

    /// The run's state, or `None` when this pane is not a run. Once it has
    /// ended, the answer never changes.
    pub fn run_state(&mut self) -> Option<RunState> {
        let exited = self.exited;
        let w = self.core.run_watch();
        if !w.is_run() {
            return None;
        }
        if let Some(code) = w.code {
            return Some(RunState::Ended(code));
        }
        if !w.is_child() {
            return Some(match exited {
                // The pane's program ended and no report came: killed, or the
                // wrapper never reached its `printf`.
                true => RunState::Ended(None),
                false => RunState::Running,
            });
        }
        let status = match exited {
            false => self.child.try_wait().ok().flatten(),
            true => self.reap(),
        };
        self.core.run_watch().reaped = status.is_some();
        let code = match (status, exited) {
            (Some(s), _) => Some(s.exit_code() as i32),
            (None, true) => None,
            (None, false) => return Some(RunState::Running),
        };
        self.core.run_watch().code = Some(code);
        Some(RunState::Ended(code))
    }

    /// The child's status, waiting up to [`REAP_MS`] for it.
    fn reap(&mut self) -> Option<portable_pty::ExitStatus> {
        let until = std::time::Instant::now() + std::time::Duration::from_millis(REAP_MS);
        loop {
            match self.child.try_wait() {
                Ok(Some(s)) => return Some(s),
                Ok(None) if std::time::Instant::now() < until => {
                    std::thread::sleep(std::time::Duration::from_millis(5));
                }
                _ => return None,
            }
        }
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    /// A direct run reaped for its status says so, so `Drop` will not signal
    /// a pid that may have been handed to another process.
    #[test]
    fn a_reaped_child_is_marked_so_drop_leaves_its_pid_alone() {
        let size = GridSize { cols: 40, rows: 5 };
        let mut t = PtyTerm::spawn_args(size, "/bin/sh", &["-c".into(), "exit 2".into()]).unwrap();
        t.watch_exit();
        let end = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while t.run_state() == Some(RunState::Running) && std::time::Instant::now() < end {
            t.try_read();
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert_eq!(t.run_state(), Some(RunState::Ended(Some(2))));
        assert!(t.core.run_reaped());
    }
}
