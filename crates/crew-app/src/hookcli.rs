//! `crew hook <agent> <event>`: what crew's entries in an agent's hooks run
//! (resume plan B3, B4; `crew skill setup` installs them).
//! [`crate::hookclaude`] says what each event means; this reads the
//! environment and stdin, and sends the reports.
//!
//! - Outside a crew pane (`$CREW_PANE` unset) it does nothing at all, so a
//!   hook installed in `~/.claude` is harmless in any other terminal.
//! - Claude Code runs hooks in their own session with no controlling tty
//!   (Codex's docs don't say; the socket works either way),
//!   so `/dev/tty` cannot be opened (`crew status` would fail there). The
//!   resume report goes over `$CREW_SOCKET` instead, as the sequence a
//!   program would have written; the pane checks it as a written one, token
//!   and all ([`crate::paneops::PaneAct::Report`]).
//! - It always exits 0, prints nothing but the context text, and never
//!   prints or logs `OSC7577_TOKEN`.
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::hookagent::Agent;
use crate::hookclaude::{plan, Ask};
use crate::ipc_types::{Request, PROTOCOL_V};
use crate::paneops::PaneAct;

/// How long the report waits for crew's answer: a busy crew must not hold
/// the agent up.
const WAIT: Duration = Duration::from_millis(250);

/// The most stdin read: a prompt can be long, and only small fields matter.
const MAX_STDIN: u64 = 1 << 20;

/// What the hook reads from its environment.
#[derive(Default)]
pub(crate) struct Env {
    /// `$CREW_PANE`: the pane this agent runs in.
    pub pane: Option<String>,
    /// `$CREW_SOCKET`: that pane's crew, as it said; never derived from
    /// `HOME`, which a program in the pane may have changed.
    pub socket: Option<PathBuf>,
    /// `$OSC7577_TOKEN`: the pane's resume token.
    pub token: Option<String>,
}

/// The hook's side effects, injected so tests can count them.
pub(crate) trait World {
    fn stdin(&mut self) -> String;
    fn send(&mut self, socket: &Path, req: Request);
    /// The nearest `agent` process above this one: the owner of the
    /// session (the hook's parent is `sh`, running crew's `… || true`).
    fn owner(&mut self, agent: Agent) -> Option<u32>;
    fn now(&mut self) -> u64;
}

/// Run `crew hook <args>`; always exit 0, so a hook never fails the turn.
pub(crate) fn run(args: &[String]) -> i32 {
    let var = |k: &str| std::env::var(k).ok().filter(|v| !v.is_empty());
    let env = Env {
        pane: var("CREW_PANE"),
        socket: var("CREW_SOCKET").map(PathBuf::from),
        token: var("OSC7577_TOKEN"),
    };
    print!("{}", hook(args, &env, &mut Os));
    0
}

/// What to print for `args`; reports go out through `world`.
pub(crate) fn hook(args: &[String], env: &Env, world: &mut impl World) -> String {
    let (Some(pane), Some(socket)) = (&env.pane, &env.socket) else {
        return String::new();
    };
    let [agent, event] = args else {
        return String::new();
    };
    let Some(agent) = Agent::parse(agent) else {
        return String::new();
    };
    let Ok(payload) = serde_json::from_str(&world.stdin()) else {
        return String::new();
    };
    let plan = plan(agent, event, &payload, pane);
    if let (Some(ask), Some(token)) = (&plan.resume, &env.token) {
        if let Some(seq) = resume_seq(agent, ask, token, world) {
            let act = PaneAct::Report { seq };
            let pane = Some(pane.clone());
            world.send(
                socket,
                Request::Pane {
                    v: PROTOCOL_V,
                    pane,
                    act,
                },
            );
        }
    }
    plan.context.unwrap_or_default()
}

/// The signed report for `ask`; `None` with no `agent` process above this
/// hook, since any other owner would be a guess.
fn resume_seq(agent: Agent, ask: &Ask, token: &str, world: &mut impl World) -> Option<String> {
    use crew_term::Resume;
    let owner = world.owner(agent)?;
    let now = world.now();
    let argv: Vec<String>;
    let what = match ask {
        Ask::Resume { session, cwd } => {
            argv = agent.resume_argv(session);
            Resume::Set {
                argv: &argv,
                cwd: cwd.as_deref(),
            }
        }
        Ask::Clear => Resume::Clear,
    };
    crew_term::resume_report(token, owner, now, what).ok()
}

/// The real world.
struct Os;

impl World for Os {
    fn stdin(&mut self) -> String {
        let mut s = String::new();
        let _ = std::io::stdin().take(MAX_STDIN).read_to_string(&mut s);
        s
    }

    fn send(&mut self, socket: &Path, req: Request) {
        let _ = crate::ipcwire::call_within(socket, &req, Some(WAIT));
    }

    fn owner(&mut self, agent: Agent) -> Option<u32> {
        crate::hookowner::nearest(agent)
    }

    fn now(&mut self) -> u64 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs())
    }
}

#[cfg(test)]
#[path = "hookcli_tests.rs"]
mod tests;
