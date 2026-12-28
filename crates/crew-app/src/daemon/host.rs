//! The terminals `crewd` hosts (docs/plan/pane-server.md, step 3b-ii). Every
//! connection's thread reaches them ([`super::hostdoor`]), so they are behind
//! a lock, and nothing that waits for a pane or a spawn is done holding it.
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard};

use crew_term::{GridSize, HostedPane, PaneHandle, PtyTerm};

use crate::ipc_cards::HostCard;

struct Hosted {
    uid: u32,
    label: String,
    cwd: PathBuf,
    pane: PaneHandle,
}

#[derive(Default)]
pub(crate) struct Hosts(Mutex<Vec<Hosted>>);

impl Hosts {
    fn all(&self) -> MutexGuard<'_, Vec<Hosted>> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Start `argv` (empty: a login shell) in a pane of its own.
    pub(super) fn open(
        &self,
        argv: &[String],
        label: Option<String>,
        cwd: Option<String>,
        size: GridSize,
    ) -> Result<u32, String> {
        if !crew_term::hostable(size) {
            return Err(format!("a terminal cannot be {}x{}", size.cols, size.rows));
        }
        let cwd = match cwd.map(PathBuf::from) {
            // A command must not run somewhere it was not sent.
            Some(d) if !(d.is_absolute() && d.is_dir()) => {
                return Err(format!("no such directory: {}", d.display()));
            }
            Some(d) => d,
            // Not the daemon's own directory: under launchd that is `/`.
            None => dirs::home_dir().unwrap_or_else(|| "/".into()),
        };
        let uid = crate::paneaddr::next_uid();
        // No `CREW_PANE` (`crate::paneenv`) yet: `crew pane` asks the app,
        // whose own `pane:N` is another pane.
        let env = crate::spawn::hydrated_env();
        let env = crate::paneenv::borrow(&env);
        let start =
            |cmd: &str, args: &[String]| PtyTerm::spawn_with_env(size, cmd, args, Some(&cwd), &env);
        let shell = |sh: String| start(&sh, &crate::shellargs::for_pane(&sh));
        let pty = match argv {
            [] => shell(crate::spawn::preferred_shell())
                .or_else(|_| shell(crate::spawn::fallback_shell())),
            [cmd, args @ ..] => start(cmd, args),
        }
        .map_err(|e| format!("could not start it: {e:#}"))?;
        let pane = PaneHandle::spawn(HostedPane::new(pty, size))
            .map_err(|e| format!("could not host it: {e}"))?;
        let label = label.unwrap_or_else(|| match argv {
            [] => "shell".into(),
            [cmd, ..] => cmd.rsplit('/').next().unwrap_or(cmd).into(),
        });
        let mut all = self.all();
        all.push(Hosted {
            uid,
            label,
            cwd,
            pane,
        });
        // Two opens at once may end in the other order.
        all.sort_by_key(|h| h.uid);
        Ok(uid)
    }

    pub(super) fn cards(&self) -> Vec<HostCard> {
        let card = |h: &Hosted| {
            let blank = HostCard {
                id: crate::paneaddr::format(h.uid),
                label: h.label.clone(),
                cwd: h.cwd.display().to_string(),
                pid: None,
                alive: false,
                cols: 0,
                rows: 0,
            };
            (blank, h.pane.clone())
        };
        let found: Vec<_> = self.all().iter().map(card).collect();
        let fill = |(mut c, pane): (HostCard, PaneHandle)| {
            let facts = pane.look(|p| (p.pty().shell_pid(), !p.pty().exited(), p.size()));
            if let Some((pid, alive, size)) = facts {
                (c.pid, c.alive, c.cols, c.rows) = (pid, alive, size.cols, size.rows);
            }
            c
        };
        found.into_iter().map(fill).collect()
    }

    /// Forget a pane and end its program; whether that was still running.
    pub(super) fn close(&self, uid: u32) -> Option<bool> {
        let h = {
            let mut all = self.all();
            let i = all.iter().position(|h| h.uid == uid)?;
            all.remove(i)
        };
        let alive = h.pane.look(|p| !p.pty().exited()).unwrap_or(false);
        // Only this ends it: dropping the handle leaves the program running.
        h.pane.close();
        Some(alive)
    }

    pub(super) fn find(&self, uid: u32) -> Option<PaneHandle> {
        let all = self.all();
        all.iter().find(|h| h.uid == uid).map(|h| h.pane.clone())
    }
}

#[cfg(test)]
#[path = "hostrig_tests.rs"]
mod rig;
#[cfg(test)]
#[path = "host_tests.rs"]
mod tests;
