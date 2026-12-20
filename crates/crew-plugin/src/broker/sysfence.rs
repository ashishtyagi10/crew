//! The shell behind `sys:run` and `sys:spawn` (`sysbg`), fenced by the OS under
//! `CREW_SYS_MODE=workspace` on macOS.
//!
//! WHY: workspace mode confines the file tools to the working directory
//! (`sysworkspace`), but the shell ran a plain `/bin/sh -c`, so one
//! `echo x > ~/.zshrc` from a model walked straight past the fence the user
//! asked for. Path checks cannot read a shell command; the kernel can. So the
//! shell runs inside `sandbox-exec` with a profile that allows everything
//! EXCEPT writing outside the working directory, the temp dirs and `/dev`.
//! Reads and the network stay open: a build reads the toolchain, a test
//! fetches nothing it did not before, and the fence costs a build nothing.
//! (Codex's `workspace-write` mode, Claude Code's sandboxed Bash.)
//!
//! Elsewhere the shell is unchanged: there is no `sandbox-exec`, and the
//! docs say the fence is file-tools-only there. A Mac whose `sandbox-exec`
//! is missing fails the spawn, which is the safe way to fail.
use std::path::{Path, PathBuf};
use std::process::Command;

/// The macOS sandbox launcher (Seatbelt). Deprecated as a CLI, still what
/// Chrome, Claude Code and Codex use to fence a child.
const LAUNCHER: &str = "/usr/bin/sandbox-exec";

/// Where a fenced shell may still write besides the working directory:
/// `/private/tmp` (`/tmp`), `/private/var/tmp` (`/var/tmp`), the per-user
/// temp and cache dirs (`/private/var/folders`, where `$TMPDIR` points) and
/// `/dev`, for `/dev/null` and the tty.
const ALSO_WRITABLE: &[&str] = &[
    "/private/tmp",
    "/private/var/tmp",
    "/private/var/folders",
    "/dev",
];

/// `/bin/sh -c cmd`, fenced to the working directory when workspace mode is
/// on (macOS). A working directory that cannot be resolved fences to a root
/// nothing can write under, so the fence fails closed, never open.
pub(super) fn shell(cmd: &str) -> Command {
    shell_in(cmd, root().as_deref())
}

/// [`shell`] with the fence root handed in: `None` is the plain shell.
pub(super) fn shell_in(cmd: &str, root: Option<&Path>) -> Command {
    match root {
        Some(root) => {
            let mut c = Command::new(LAUNCHER);
            c.args(["-p", &profile(root), "/bin/sh", "-c", cmd]);
            c
        }
        None => {
            let mut c = Command::new("/bin/sh");
            c.args(["-c", cmd]);
            c
        }
    }
}

/// The canonical working directory when the shell is to be fenced, else
/// `None`. Canonical because the kernel matches resolved paths: `/var/…` is
/// `/private/var/…` to it, and an unresolved root would deny every write.
fn root() -> Option<PathBuf> {
    if !cfg!(target_os = "macos") || !super::systools::workspace_only() {
        return None;
    }
    let unresolvable = || PathBuf::from("/nonexistent/crew-cwd-unresolved");
    Some(
        std::env::current_dir()
            .and_then(|p| p.canonicalize())
            .unwrap_or_else(|_| unresolvable()),
    )
}

/// The Seatbelt profile: allow all, then deny any write not under `root` or
/// [`ALSO_WRITABLE`]. A path is a string literal in the profile, so `\` and
/// `"` are escaped; nothing else in a path can end the literal.
pub(super) fn profile(root: &Path) -> String {
    let lit = |p: &str| {
        format!(
            "(subpath \"{}\")",
            p.replace('\\', "\\\\").replace('"', "\\\"")
        )
    };
    let mut roots = vec![lit(&root.to_string_lossy())];
    roots.extend(ALSO_WRITABLE.iter().map(|p| lit(p)));
    format!(
        "(version 1)(allow default)(deny file-write* (require-not (require-any {})))",
        roots.join(" ")
    )
}

/// A fenced command's result, with one line saying why when a write was
/// refused: "Operation not permitted" alone reads as a permissions bug, and
/// the agent would chmod its way round a fence it cannot see.
pub(super) fn noted(out: String) -> String {
    match root() {
        Some(root) => note_in(out, &root),
        None => out,
    }
}

/// [`noted`] with the root handed in.
pub(super) fn note_in(out: String, root: &Path) -> String {
    if !out.contains("Operation not permitted") {
        return out;
    }
    format!(
        "{out}\n(CREW_SYS_MODE=workspace: the shell may write only inside {} and the temp dirs)",
        root.display()
    )
}

#[cfg(all(test, target_os = "macos"))]
#[path = "sysfence_tests.rs"]
mod tests;
