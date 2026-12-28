//! The resident's life as a process: be the only one, bind, serve.
use super::{answer, ownenv, probe_at, reply, Daemon};
#[cfg(unix)]
use super::{host, lock};
use crate::ipc;

/// Serve until killed. Refuses to start when a daemon already answers on this endpoint —
/// `ipc::spawn_at` reclaims a stale socket unconditionally, which would silently HIJACK a live
/// daemon's path and leave two residents fighting over one address.
pub(crate) fn run(instance: Option<&str>) -> i32 {
    run_with(ipc::daemon_socket_path_for(instance), ownenv::settle)
}

/// [`run`] against an explicit endpoint path, so a test can stand a real resident up on a
/// temporary socket instead of the user's live one.
#[cfg(all(test, unix))]
pub(crate) fn run_at(path: std::path::PathBuf) -> i32 {
    run_with(path, || {})
}

/// `ready` runs once this is known to be the one resident, before it can be asked anything.
fn run_with(path: std::path::PathBuf, ready: impl FnOnce()) -> i32 {
    #[cfg(unix)] // Held until this returns.
    let lock = lock::take(&path);
    if let Some(live) = probe_at(&path) {
        eprintln!(
            "crew daemon: already running (pid {}, up {})",
            live.pid,
            reply::human_uptime(live.uptime_s)
        );
        return 1;
    }
    #[cfg(unix)]
    match &lock {
        Ok(Some(_)) => {}
        Ok(None) => {
            eprintln!("crew daemon: another one is starting, or not answering");
            return 1;
        }
        // Nobody answered just now, which was the whole guard before the lock.
        Err(e) => eprintln!("crew daemon: going on without its lock file: {e}"),
    }
    ready();
    #[cfg(unix)]
    let door = Some(std::sync::Arc::new(host::Hosts::default()) as _);
    #[cfg(not(unix))]
    let door = None;
    let handle = match ipc::spawn_with(path.clone(), door) {
        Ok(h) => h,
        Err(e) => {
            eprintln!("crew daemon: could not bind {}: {e}", path.display());
            return 1;
        }
    };
    let mut daemon = Daemon::new();
    println!(
        "crew daemon {} listening on {} (pid {})",
        crate::appregister::VERSION,
        path.display(),
        std::process::id()
    );
    // A timeout rather than a plain recv: between requests the resident has its own work —
    // draining channels, answering whoever messaged it. A daemon that only wakes when asked is
    // not resident, it is a server.
    loop {
        match handle
            .rx
            .recv_timeout(std::time::Duration::from_millis(250))
        {
            Ok(incoming) => {
                if let Some(reply) = answer(&incoming.req, &mut daemon) {
                    let _ = incoming.reply.send(reply);
                }
            }
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
        }
        daemon.service_channels();
        daemon.service_intents(crate::chattime::unix_now_ms());
        daemon.deliver_replies();
    }
    0
}
