//! Where a path really is, for `trustpath`: links followed, case folded, and a folder known by
//! what it is and not by how it is spelled (`/System/Volumes/Data/Users/me` is `/Users/me` on a
//! Mac, and `canonicalize` does not say so).
use std::path::{Path, PathBuf};

/// Where a write to `p` would land, or `None` when a link on the way leads nowhere yet: the
/// write would make the file it points at.
pub(super) fn settled(p: &Path) -> Option<PathBuf> {
    let to = super::syswrite::real(p)?;
    (!to.ancestors().any(is_link)).then_some(to)
}

pub(super) fn is_link(p: &Path) -> bool {
    std::fs::symlink_metadata(p).is_ok_and(|m| m.file_type().is_symlink())
}

/// The folded parts of `p` below `root`, none when it IS `root`; `None` when it is elsewhere.
pub(super) fn below(p: &Path, root: Option<&Path>) -> Option<Vec<String>> {
    let root = root?;
    let known = std::fs::metadata(root).ok();
    let spelled = super::syswrite::real(root).map(|r| folded(&r));
    let is_root = |a: &Path| match (&known, std::fs::metadata(a)) {
        (Some(r), Ok(m)) if same(r, &m) => true,
        // Not there yet, or a system that keeps no such number: by its spelling, the real one or
        // the one both were handed in with (Windows' real path starts with `\\?\`).
        _ => folded(a) == folded(root) || Some(folded(a)) == spelled,
    };
    let up = p.ancestors().position(is_root)?;
    let parts = folded(p);
    Some(parts[parts.len().saturating_sub(up)..].to_vec())
}

#[cfg(unix)]
fn same(a: &std::fs::Metadata, b: &std::fs::Metadata) -> bool {
    use std::os::unix::fs::MetadataExt;
    (a.dev(), a.ino()) == (b.dev(), b.ino())
}

#[cfg(not(unix))]
fn same(_: &std::fs::Metadata, _: &std::fs::Metadata) -> bool {
    false
}

/// The parts of `p` as a disk that ignores case compares them (upper case first: a long s is an
/// `s` there), without the dots and spaces Windows drops from the end of a name.
pub(super) fn folded(p: &Path) -> Vec<String> {
    p.components()
        .map(|c| c.as_os_str().to_string_lossy().to_uppercase())
        .map(|c| c.to_lowercase())
        .map(|c| match c.trim_end_matches(['.', ' ']) {
            "" => c,
            t => t.to_string(),
        })
        .collect()
}
