//! Spawning a shell pane, split from `pane` for the line cap.
use std::path::Path;

use anyhow::Context;
use crew_term::{GridSize, PtyTerm};

use crate::pane::{Pane, PaneContent, TermPane};

/// Spawn a terminal pane running a **login** shell (so the user's full shell
/// config — `.zprofile`/`.zshrc`, plugins, PATH — loads, like Ghostty/Terminal).
/// Tries `shell_primary` first and falls back to `shell_fallback`. When `cwd` is
/// given the shell starts in that directory.
pub fn spawn_pane(
    shell_primary: &str,
    shell_fallback: &str,
    grid: GridSize,
    cwd: Option<&Path>,
) -> anyhow::Result<Pane> {
    // Each shell its own start-up (`shellargs`): a login zsh, a PowerShell
    // with oh-my-posh, a cmd.exe with nothing.
    let args = crate::shellargs::for_pane;
    // The uid is taken before the spawn so the shell can be told it.
    let uid = crate::paneaddr::next_uid();
    let vars = crate::paneenv::vars(uid);
    let env = crate::paneenv::borrow(&vars);
    let spawn = |shell: &str| PtyTerm::spawn_with_env(grid, shell, &args(shell), cwd, &env);
    let pty = spawn(shell_primary)
        .or_else(|_| spawn(shell_fallback))
        .with_context(|| format!("tried {shell_primary}, then {shell_fallback}"))?;
    let input = pty.writer();
    Ok(Pane {
        glide: crate::glide::Glide::default(),
        content: PaneContent::Terminal(Box::new(TermPane {
            pty,
            input,
            cmd: None,
            cmd_since: None,
            tail: Default::default(),
            read_at: 0,
            spans: Default::default(),
            trail: Default::default(),
            find: None,
            copy: None,
            images: Default::default(),
        })),
        grid,
        rect: crate::spawn::PLACEHOLDER_RECT,
        label: None,
        name: None,
        dir: cwd.map(Path::to_path_buf),
        activity: false,
        bell: false,
        hidden: false,
        attention: None,
        born_ms: crate::anim::now_ms(),
        uid,
        zoom: None,
        tab: 0,
    })
}
