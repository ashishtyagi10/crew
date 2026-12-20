//! Is the pane's program reading a password? (Child module of `fgpid`.)
//!
//! `sudo`, `ssh`, `gpg` and `read -s` all ask the same way: the tty reads a
//! whole line (`ICANON`) and does not echo it (`ECHO` off). A shell's line
//! editor (zle, readline) turns BOTH off while it edits a prompt, so an idle
//! prompt never counts. The app holds macOS secure keyboard entry while the
//! focused pane says yes (`secureinput`), the way Ghostty, iTerm2 and
//! Terminal.app do, so no other app's event tap reads the password.

use super::super::PtyTerm;

/// A password read, from the tty's local flags: line mode on, echo off.
#[cfg(unix)]
pub(crate) fn asks_password(lflag: libc::tcflag_t) -> bool {
    lflag & libc::ICANON != 0 && lflag & libc::ECHO == 0
}

impl PtyTerm {
    /// Whether the program in this pane is reading a password right now (see
    /// the module doc). One `tcgetattr` on the master, which shares the
    /// pty's termios on macOS and Linux. `false` when the call fails and on
    /// Windows, which has no termios.
    pub fn reads_password(&self) -> bool {
        #[cfg(unix)]
        {
            let Some(fd) = self.master.as_raw_fd() else {
                return false;
            };
            // SAFETY: `fd` is the live master this PtyTerm owns, and `t` is a
            // plain C struct tcgetattr fills (or leaves alone on failure).
            let mut t: libc::termios = unsafe { std::mem::zeroed() };
            if unsafe { libc::tcgetattr(fd, &mut t) } != 0 {
                return false;
            }
            asks_password(t.c_lflag)
        }
        #[cfg(not(unix))]
        false
    }
}

#[cfg(all(test, unix))]
#[path = "ptyecho_tests.rs"]
mod tests;
