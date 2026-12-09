//! What every pane's shell is told about itself (docs/plan/pane-control.md, D3).
//!
//! A script or agent running in a pane reads these to address its own pane
//! and reach the crew that owns it:
//! - `CREW_PANE`: the pane's lasting id, `pane:N` (see [`crate::paneaddr`]).
//!   `crew ask` also sends it as the question's "from".
//! - `CREW_INSTANCE`: the named instance this crew runs as; absent for the
//!   default one.
//! - `CREW_SOCKET`: the path of this crew's ask socket (a named pipe on
//!   Windows).

/// The variables for the pane with `uid`, in a crew running as `instance`
/// (`None` = the default) whose ask socket is at `socket`.
pub(crate) fn vars_for(uid: u32, instance: Option<&str>, socket: &str) -> Vec<(String, String)> {
    let mut vars = vec![("CREW_PANE".to_string(), crate::paneaddr::format(uid))];
    if let Some(id) = instance.filter(|s| !s.is_empty()) {
        vars.push(("CREW_INSTANCE".to_string(), id.to_string()));
    }
    vars.push(("CREW_SOCKET".to_string(), socket.to_string()));
    vars
}

/// The variables for the pane with `uid` in this running crew. The instance and
/// socket come from the same place the ask server binds, so they always agree.
pub(crate) fn vars(uid: u32) -> Vec<(String, String)> {
    let instance = std::env::var("CREW_INSTANCE").ok();
    let socket = crate::ipc::socket_path();
    vars_for(uid, instance.as_deref(), &socket.to_string_lossy())
}

/// Borrow `vars` as the `(&str, &str)` pairs `PtyTerm::spawn_with_env` takes.
pub(crate) fn borrow(vars: &[(String, String)]) -> Vec<(&str, &str)> {
    vars.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect()
}

#[cfg(test)]
#[path = "paneenv_tests.rs"]
mod tests;
