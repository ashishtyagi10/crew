//! What the resident's own environment must look like before it starts
//! anything: every session and terminal it owns inherits it.

/// Settle it. Called once, before the endpoint is bound (the first request
/// may come right behind the bind) and before the process has a second thread.
pub(super) fn settle() {
    // Started by hand inside a crew pane, the resident would pass that pane's
    // name on, and `crew pane close` in a hosted shell would close it.
    std::env::remove_var("CREW_PANE");
    std::env::remove_var("CREW_SOCKET");
    // `spawn::hydrated_env` is the login shell's PATH once this lands, and
    // launchd's until then. It gives up by itself on a shell that hangs.
    if let Some(probe) = crate::shellprobe::init_probe() {
        let _ = probe.join();
    }
}
