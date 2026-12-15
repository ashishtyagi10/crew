//! The two session files, and how they are written.
//!
//! Crew saves the live session often — on every pane opened or closed, not
//! only at quit — so a crash, a kill or a power loss no longer loses it. That
//! makes one file too few: the first save after launch would overwrite the
//! session `/restore` is there to bring back. So there are two:
//!
//! - `session.toml` — the LIVE file, rewritten by this run as it changes.
//! - `session.prev.toml` — the LAST run's session, moved there once at
//!   launch. `/restore` and the welcome hint read only this one.
//!
//! Neither ever overwrites the other. Both are private (0600, in a 0700
//! folder): a saved command line can hold secrets.
use std::path::{Path, PathBuf};

/// The live file, `session.toml` beside the config.
pub(crate) fn live_path() -> Option<PathBuf> {
    dirs::config_dir().map(|d| d.join("crew").join("session.toml"))
}

/// The last run's session, `session.prev.toml` beside the config.
pub(crate) fn prev_path() -> Option<PathBuf> {
    dirs::config_dir().map(|d| d.join("crew").join("session.prev.toml"))
}

/// Write `text` to `p` atomically — a temp file in the same folder, then a
/// rename — so a crash mid-write leaves the old file, never half of one. The
/// file is created 0600, and a folder it has to make 0700, on unix.
pub(crate) fn write_private(p: &Path, text: &str) -> std::io::Result<()> {
    use std::io::Write;
    let dir = p.parent().unwrap_or(Path::new("."));
    // A folder this makes is 0700; one that is already there keeps its mode,
    // since it is crew's whole config folder (or, in tests, the shared temp
    // dir, which can't be chmodded) — the 0600 file is what guards the text.
    let mut mk = std::fs::DirBuilder::new();
    mk.recursive(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        mk.mode(0o700);
    }
    mk.create(dir)?;
    let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("session");
    let tmp = dir.join(format!(".{name}.{}.tmp", std::process::id()));
    let mut opts = std::fs::OpenOptions::new();
    opts.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    let wrote = opts.open(&tmp).and_then(|mut f| {
        f.write_all(text.as_bytes())?;
        f.sync_all()
    });
    match wrote.and_then(|()| std::fs::rename(&tmp, p)) {
        Ok(()) => Ok(()),
        Err(e) => {
            let _ = std::fs::remove_file(&tmp);
            Err(e)
        }
    }
}

/// Launch-time rotation: the live file the last run left becomes the one
/// `/restore` offers. A run that never saved (no panes ever opened) leaves
/// no live file, and then the older session stays on offer, as it always
/// did. If both exist, the newer one wins — the last run's file is normally
/// the newer, but a clock or copy mishap must not swap in a stale session.
pub(crate) fn rotate_at(live: &Path, prev: &Path) {
    let Ok(live_meta) = std::fs::metadata(live) else {
        return;
    };
    let newer = |m: &std::fs::Metadata| m.modified().ok();
    // A prev a `/restore` already started on (`tried`) is spent: the mark
    // made it the newer file, but the run that crashed is the live one.
    let keep_prev = !crate::sessiontried::spent(prev)
        && std::fs::metadata(prev)
            .ok()
            .and_then(|pm| Some(newer(&pm)? > newer(&live_meta)?))
            .unwrap_or(false);
    if keep_prev {
        let _ = std::fs::remove_file(live);
    } else {
        let _ = std::fs::rename(live, prev);
    }
}

/// [`rotate_at`] on the real files, once per process — a second window builds
/// a second app, and must not rotate this run's own live file away. Skipped
/// on a `/restart` relaunch: that run brings its panes back by itself, and
/// the session `/restore` was keeping must stay the one it was keeping. And
/// skipped while another crew of this instance still answers its socket: the
/// live file is that crew's, not a last run's.
pub(crate) fn rotate_once() {
    static DONE: std::sync::Once = std::sync::Once::new();
    DONE.call_once(|| {
        let restarting = crate::restartsnap::path().is_some_and(|p| p.exists());
        #[cfg(unix)]
        let live_crew = std::os::unix::net::UnixStream::connect(crate::ipc::socket_path()).is_ok();
        #[cfg(not(unix))]
        let live_crew = false;
        if let (false, Some(live), Some(prev)) = (restarting || live_crew, live_path(), prev_path())
        {
            rotate_at(&live, &prev);
        }
    });
}

#[cfg(test)]
#[path = "sessionfile_tests.rs"]
mod tests;
