//! While any pane has autopilot on, the Mac does not idle-sleep under it
//! (plan step 6): autopilot answering for you is no use on a machine that
//! went to sleep ten minutes after you left.
//!
//! The hold is a `caffeinate -i -w <crew's pid>` child: `-i` stops idle
//! sleep only (the display still sleeps and the screen still locks), and
//! `-w` ends it when crew ends, however crew ends, so a crash never leaves
//! the Mac awake. Dropped when the last autopilot goes off.
use std::process::Child;

/// How a hold is started: a seam, so tests watch a stand-in instead of
/// keeping the test machine awake.
pub(crate) type Spawn = fn() -> Option<Child>;

pub(crate) struct Awake {
    child: Option<Child>,
    spawn: Spawn,
}

impl Default for Awake {
    fn default() -> Self {
        Self {
            child: None,
            spawn: match cfg!(test) {
                true => || None,
                false => caffeinate,
            },
        }
    }
}

impl Awake {
    #[cfg(test)]
    pub(crate) fn with(spawn: Spawn) -> Self {
        Self { child: None, spawn }
    }

    /// Hold the Mac awake when `want`, let it go when not. A hold whose
    /// process died (killed from outside) is started again.
    pub(crate) fn hold(&mut self, want: bool) {
        if let Some(c) = &mut self.child {
            if !matches!(c.try_wait(), Ok(None)) {
                self.child = None;
            }
        }
        match (want, self.child.is_some()) {
            (true, false) => self.child = (self.spawn)(),
            (false, true) => self.release(),
            _ => {}
        }
    }

    #[cfg(test)]
    pub(crate) fn held(&self) -> bool {
        self.child.is_some()
    }

    fn release(&mut self) {
        if let Some(mut c) = self.child.take() {
            let _ = c.kill();
            let _ = c.wait();
        }
    }
}

impl Drop for Awake {
    fn drop(&mut self) {
        self.release();
    }
}

/// `caffeinate -i -w <pid>`, on macOS; nothing elsewhere.
fn caffeinate() -> Option<Child> {
    if !cfg!(target_os = "macos") {
        return None;
    }
    let mut cmd = std::process::Command::new("/usr/bin/caffeinate");
    crew_hive::childproc::no_console_window(&mut cmd)
        .args(["-i", "-w", &std::process::id().to_string()])
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .ok()
}

#[cfg(test)]
#[path = "autopilotawake_tests.rs"]
mod tests;
