//! Shell integration, injected: a zsh pane gets OSC 133 marks without the
//! user touching their dotfiles.
//!
//! crew's copy-last-output, exit-status marks and output spans all hang on
//! the shell saying where a prompt, a command and its output begin and end
//! (`osc`), and only a user who had configured their shell ever got that —
//! starship, for one, does not emit them. Ghostty, WezTerm, iTerm2 and Kitty
//! inject it. zsh is how they do it too: point `ZDOTDIR` at a directory of
//! ours whose `.zshenv` hands `ZDOTDIR` back, runs the user's own `.zshenv`
//! and arranges the marks to be installed on the first prompt, after
//! `.zshrc` has run. bash, fish and PowerShell are left alone this round.
//!
//! Off with `shell_integration = false` (`set_enabled`) or, per process
//! tree, `CREW_NO_SHELL_INTEGRATION=1`. `CREW_SHELL_INTEGRATION_DIR` moves
//! the directory the script is written to.
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use portable_pty::CommandBuilder;

/// The script zsh reads as `$ZDOTDIR/.zshenv`.
const ZSHENV: &str = include_str!("../shell/zshenv");

static ENABLED: AtomicBool = AtomicBool::new(true);

/// The `shell_integration` setting, pushed in by the app when config loads.
pub fn set_enabled(on: bool) {
    ENABLED.store(on, Ordering::Relaxed);
}

/// Is `program` zsh? By file name, so `/bin/zsh` and `zsh` both are.
fn is_zsh(program: &str) -> bool {
    Path::new(program).file_name().is_some_and(|n| n == "zsh")
}

/// The variables a zsh pane needs: `ZDOTDIR` at `dir`, and the user's own
/// (empty when they had none) in `CREW_ZSH_ZDOTDIR`. Nothing for any other
/// program, for `-c` (nothing to mark, and agent CLIs run that way), or when
/// `ZDOTDIR` already is `dir`.
pub(crate) fn env_for(
    program: &str,
    args: &[String],
    orig: Option<&str>,
    dir: &Path,
) -> Vec<(&'static str, String)> {
    let orig = orig.unwrap_or("");
    if !is_zsh(program) || args.iter().any(|a| a == "-c") || Path::new(orig) == dir {
        return Vec::new();
    }
    vec![
        ("ZDOTDIR", dir.to_string_lossy().into_owned()),
        ("CREW_ZSH_ZDOTDIR", orig.to_owned()),
    ]
}

/// Where the script lives: an override, the temp dir under test, else a
/// `shell-integration/zsh` folder in crew's config directory.
pub(crate) fn dir() -> Option<PathBuf> {
    if let Some(d) = std::env::var_os("CREW_SHELL_INTEGRATION_DIR").filter(|d| !d.is_empty()) {
        return Some(PathBuf::from(d));
    }
    if cfg!(test) {
        return Some(std::env::temp_dir().join("crew-shellint-test"));
    }
    let home = PathBuf::from(std::env::var_os("HOME")?);
    let config = if cfg!(target_os = "macos") {
        home.join("Library/Application Support")
    } else {
        std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| home.join(".config"))
    };
    Some(config.join("crew/shell-integration/zsh"))
}

/// Write the script into `dir` unless it is already there, identical.
/// `None` when the directory cannot be written: the pane then simply starts
/// without marks rather than with a ZDOTDIR that holds nothing.
pub(crate) fn ensure(dir: &Path) -> Option<()> {
    let file = dir.join(".zshenv");
    if std::fs::read_to_string(&file).is_ok_and(|s| s == ZSHENV) {
        return Some(());
    }
    std::fs::create_dir_all(dir).ok()?;
    // Beside the target, then renamed: a pane starting at the same moment
    // never reads a half-written script.
    let tmp = dir.join(format!(".zshenv.{}", std::process::id()));
    std::fs::write(&tmp, ZSHENV).ok()?;
    std::fs::rename(&tmp, &file).ok()
}

/// Give `cmd` (about to run `program args`) the integration, when it is zsh.
pub(crate) fn inject(cmd: &mut CommandBuilder, program: &str, args: &[String]) {
    inject_if(ENABLED.load(Ordering::Relaxed), cmd, program, args);
}

/// [`inject`] with the switch passed in, so tests need not flip the global.
fn inject_if(on: bool, cmd: &mut CommandBuilder, program: &str, args: &[String]) {
    let off = std::env::var_os("CREW_NO_SHELL_INTEGRATION").is_some_and(|v| v == "1");
    if cfg!(windows) || off || !on || !is_zsh(program) {
        return;
    }
    let orig = cmd
        .get_env("ZDOTDIR")
        .map(|v| v.to_string_lossy().into_owned());
    let Some(dir) = dir() else { return };
    let vars = env_for(program, args, orig.as_deref(), &dir);
    if vars.is_empty() || ensure(&dir).is_none() {
        return;
    }
    for (k, v) in vars {
        cmd.env(k, v);
    }
}

#[cfg(test)]
#[path = "shellint_tests.rs"]
mod tests;

#[cfg(all(test, unix))]
#[path = "shellintzsh_tests.rs"]
mod zsh_tests;
