//! One resident per endpoint. Asking whether one answers leaves a gap: two
//! started together both hear nothing, and the later bind takes the path from
//! the first, whose terminals nobody can then reach. The kernel holds this
//! lock for a daemon's life and drops it however the daemon dies.
use std::fs::{File, TryLockError};
use std::path::Path;

/// The lock for the daemon at `sock`, held while the file is kept.
/// `Ok(None)` when another process (or thread) has it. The file is left
/// behind on purpose: removing it would let two hold "the" lock at once.
pub(crate) fn take(sock: &Path) -> std::io::Result<Option<File>> {
    let path = sock.with_extension("lock");
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let file = File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(path)?;
    match file.try_lock() {
        Ok(()) => Ok(Some(file)),
        Err(TryLockError::WouldBlock) => Ok(None),
        Err(TryLockError::Error(e)) => Err(e),
    }
}

#[cfg(test)]
#[path = "lock_tests.rs"]
mod tests;
