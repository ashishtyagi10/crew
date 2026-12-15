//! `crew pane run`: open a pane running a command, and know its exit code
//! (docs/plan/pane-control.md, D4, D8, D9).
//!
//! The command runs under the **argv wrapper**: a bash (job control, as
//! [`crate::runpane`] explains) whose script never contains the command. The
//! user's shell, the nonce and argv arrive as positional parameters, so
//! `-- grep "a b"` stays two words and nothing in argv can become shell
//! syntax. After the command, the wrapper prints `OSC 133 ; D ; $? ;
//! aid=<nonce>`, which crew-term's `runmark` accepts and nothing else
//! fakes, then drops into the user's shell (or exits, with `--close`).
//!
//! `--shell none` runs argv directly and takes the child's own exit status;
//! so does Windows, which has no POSIX shell to wrap with.
use crate::app::CrewApp;
use crate::ipc_types::Reply;
use crate::pane::PaneContent;
use crate::paneops::{Place, RunSpec};

/// The id crew's own wrappers report under. Not the root: a hook or the
/// program itself may keep a richer root record (its own words) that a bare
/// `done` must not replace. And no toast: [`crate::notify::agent_done`]
/// already says a command finished, with how long it took, and only when it
/// ran long enough to be news ([`crate::statusnotify`] skips this id).
pub(crate) const RUN_ID: &str = "crew.run";

/// Shell that reports, from `$c`, how the command ended: 0 `done`, anything
/// else `error`, but 130 (Ctrl+C) nothing. The spec says an interrupt is
/// `idle`, and no lifetime rule ever drops `idle`, so it would outrank the
/// screen heuristics for the rest of the pane's life. Never `working`
/// before the command either, for the same reason: a todo-run agent sitting
/// on a permission prompt would read "working" and never take the focus.
/// BEL-terminated, like the 133 `D` beside it.
pub(crate) const REPORT_END: &str =
    "case $c in 0) printf '\\033]7501;id=crew.run:state=done\\007';; \
     130) ;; *) printf '\\033]7501;id=crew.run:state=error\\007';; esac; ";

/// The wrapper's script. `$1` is the shell to drop into, `$2` the nonce,
/// the rest argv. Without bash, `/bin/sh` runs it with no `set -m`.
fn script(job_control: bool, close: bool) -> String {
    let m = if job_control { "set -m; " } else { "" };
    let end = if close { "exit \"$c\"" } else { "exec \"$s\"" };
    format!(
        "s=$1; a=$2; shift 2; {m}\"$@\"; c=$?; {REPORT_END}\
         printf '\\033]133;D;%d;aid=%s\\007' \"$c\" \"$a\"; {end}"
    )
}

/// The `(program, args)` a run pane spawns. `argv` is not empty.
pub(crate) fn run_command(
    argv: &[String],
    direct: bool,
    close: bool,
    user_shell: &str,
    bash: Option<&str>,
    aid: &str,
) -> (String, Vec<String>) {
    if direct {
        return (argv[0].clone(), argv[1..].to_vec());
    }
    let program = bash.unwrap_or("/bin/sh").to_string();
    let mut args = vec![
        "-c".to_string(),
        script(bash.is_some(), close),
        "crew-run".to_string(),
        user_shell.to_string(),
        aid.to_string(),
    ];
    args.extend(argv.iter().cloned());
    (program, args)
}

/// A nonce no output will match by accident: 16 hex digits.
pub(crate) fn nonce() -> String {
    use std::hash::{BuildHasher, Hasher};
    let mut h = std::collections::hash_map::RandomState::new().build_hasher();
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    h.write_u128(now.map_or(0, |d| d.as_nanos()));
    format!("{:016x}", h.finish())
}

impl CrewApp {
    /// Open the run pane `spec` describes, beside pane `here` (the caller's,
    /// or `None` for this window's tab on screen). The keyboard stays where it
    /// was unless `spec.focus`.
    pub(crate) fn pane_run(&mut self, here: Option<usize>, spec: RunSpec) -> Reply {
        let Some(cmd) = spec.argv.first().filter(|a| !a.is_empty()).cloned() else {
            return Reply::Failed {
                message: "run needs a command".into(),
            };
        };
        let direct = spec.direct || cfg!(windows);
        let aid = nonce();
        let shell = crate::spawn::default_shell();
        let bash = crate::runpane::bash_path();
        let (program, args) = run_command(&spec.argv, direct, spec.close, &shell, bash, &aid);
        let label = spec.label.clone().unwrap_or_else(|| {
            let name = std::path::Path::new(&cmd).file_name();
            name.map_or(cmd.clone(), |n| n.to_string_lossy().into_owned())
        });
        let near = here.and_then(|i| self.panes.get(i));
        let tab = near.map_or(0, |p| p.tab);
        let cwd = spec
            .cwd
            .map(std::path::PathBuf::from)
            .or_else(|| near.and_then(|p| p.dir.clone()));
        let i = match self.open_terminal(&program, &args, label, cwd) {
            Ok(i) => i,
            Err(e) => {
                return Reply::Failed {
                    message: format!("could not run {cmd}: {e}"),
                }
            }
        };
        let p = &mut self.panes[i];
        if let PaneContent::Terminal(t) = &mut p.content {
            match direct {
                true => t.pty.watch_exit(),
                false => t.pty.watch_run(aid),
            }
        }
        p.tab = tab;
        match spec.place {
            Place::Here => {}
            Place::Tab => p.tab = self.tabs.add(),
            Place::Hidden => p.hidden = true,
        }
        if spec.focus {
            self.focused = i;
            self.input.focused = false;
        }
        let pane = crate::paneaddr::format(self.panes[i].uid);
        self.redraw();
        Reply::Done { pane }
    }
}

#[cfg(test)]
#[path = "panerun_tests.rs"]
mod tests;
