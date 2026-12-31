//! The stdio broker loop behind the `/crew` pane. Reads `PluginCommand` JSON
//! lines and STREAMS every event as it happens (flushing per line). Long work
//! — a relay turn, /fan, /loop, /goal — spawns a **background task** (its own
//! worker thread, id, and cancel flag) so several run at once (up to
//! `CREW_MAX_TASKS`) while the main loop keeps draining stdin. Quick constructs
//! (/help, /model, …) answer inline; the pane's footer lists the running
//! tasks (see `PluginEvent::Task`) and `/stop [#n]` cancels all of them or
//! just task #n between hops/rounds. Each
//! task's streamed `Message` events carry a `task:<id>` tag in their `meta`.
//! Used both by the `crew-broker-plugin` binary and by the `crew` binary
//! re-execing itself with `--broker-plugin`.
use std::io::{BufRead, Write};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use super::relay::{dialed_target, msg, multi_targets, relay_turn, split_target};
use super::session::Session;
use crate::{PluginCommand, PluginEvent, Registry};

static THREAD_SEQ: AtomicU64 = AtomicU64::new(1);

/// stdout shared between the main loop and the worker thread; every emit
/// locks, writes one full line, and flushes.
type Out = Arc<Mutex<std::io::Stdout>>;

fn emit(out: &Out, ev: &PluginEvent) -> anyhow::Result<()> {
    // Auto-save the conversation as it streams (see sessionlog) — every
    // emitter funnels through here, worker threads included.
    super::sessionlog::note(ev);
    let mut o = out.lock().unwrap_or_else(|e| e.into_inner());
    writeln!(o, "{}", serde_json::to_string(ev)?)?;
    o.flush()?;
    Ok(())
}

/// End a task whose worker panicked, visibly: the crash, named in the pane
/// (the panic hook has already written `crash.log`), then the task's end.
fn announce_crash(out: &Out, id: u64, why: &(dyn std::any::Any + Send)) {
    let why = why
        .downcast_ref::<&str>()
        .map(|s| s.to_string())
        .or_else(|| why.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "a panic".into());
    let text = format!("\u{2717} task #{id} crashed: {why}");
    let _ = emit(out, &super::relay::msg("agent smith", text));
    let ended = PluginEvent::Task {
        id,
        label: String::new(),
        running: false,
        seq: 0,
    };
    let _ = emit(out, &ended);
}

/// Run the broker over stdin/stdout until EOF.
pub fn run_broker_stdio() -> anyhow::Result<()> {
    // Before anything reads the env: import provider keys the launching app
    // didn't inherit (GUI / stale-terminal launches). Single-threaded here.
    super::shellenv::hydrate();
    // The previous run's conversation becomes resumable (/resume).
    super::forkseed::rotate();
    let out: Out = Arc::new(Mutex::new(std::io::stdout()));
    let mut session = Session::new();
    // The one place the recall graph is opened from disk: a live broker, in
    // the project it serves (`Session::default` stays off-disk for tests).
    session.recall = std::sync::Arc::new(std::sync::Mutex::new(super::recall::Recall::open()));
    // MCP lifecycle notes (connecting / ready / failed / dropped) stream to
    // the host's activity LOG as `Status` events — connects are lazy and used
    // to be entirely silent, indistinguishable from a hang.
    // A successful connect is transcript news too: a `Loaded` line in the
    // pane's tool block, beside the calls the server then answers.
    let status_sink: crate::mcp::StatusSink = {
        let out = Arc::clone(&out);
        Arc::new(move |error, message: &str| {
            let _ = emit(
                &out,
                &PluginEvent::Status {
                    error,
                    message: message.to_string(),
                },
            );
        })
    };
    let event_sink: crate::mcp::EventSink = {
        let out = Arc::clone(&out);
        Arc::new(move |event| {
            let _ = emit(&out, &PluginEvent::Hive { event });
        })
    };
    session.lock_mcp().set_sink(Arc::clone(&status_sink));
    session.lock_mcp().set_event_sink(Arc::clone(&event_sink));
    // Language servers the same way: a failed start is a `Status` line, a
    // successful one a `Loaded` line — they used to start in silence.
    session.lock_lsp().set_sinks(status_sink, event_sink);
    // Loader notes (a skill file that will not read, a manifest that will
    // not parse) — free functions with no emitter of their own.
    {
        let out = Arc::clone(&out);
        super::hostnote::set_sink(Arc::new(move |ev| {
            let _ = emit(&out, &ev);
        }));
    }
    // Approval questions the gate raises go out as events, like everything else the host sees.
    {
        let out = Arc::clone(&out);
        super::approval::set_emitter(Arc::new(move |ev| {
            let _ = emit(&out, &ev);
        }));
    }
    // The heartbeat, for as long as this process can write (see `Alive`).
    {
        let out = Arc::clone(&out);
        std::thread::spawn(move || loop {
            std::thread::sleep(std::time::Duration::from_millis(crate::HEARTBEAT_MS));
            if emit(&out, &PluginEvent::Alive {}).is_err() {
                break;
            }
        });
    }
    let mut tasks = super::tasks::Tasks::new();
    for line in std::io::stdin().lock().lines() {
        let line = line?;
        let Ok(cmd) = serde_json::from_str::<PluginCommand>(&line) else {
            continue;
        };
        match cmd {
            PluginCommand::Hello { .. } => hello(&out, &session)?,
            PluginCommand::Send { text, seq, .. } => {
                send((text, seq), &out, &mut session, &mut tasks)?
            }
            PluginCommand::Subscribe { .. } => {}
            PluginCommand::Approve { id, granted, hunks } => {
                super::hunkpick::deliver(&id, granted, hunks)
            }
            PluginCommand::Warm {} => super::prewarm::on_warm(&mut tasks),
            // Typed while a task runs: offered to its next tool round (`steer`),
            // unless it answers a waiting correction (`ruledpropose::steer`).
            PluginCommand::Steer { channel, text } => {
                super::ruledpropose::steer(&session.recall, channel, text)
            }
            // The pane's Shift+Tab: the gate reads it at the next tool call.
            PluginCommand::Mode { approval } => super::approval::set_mode(approval),
            PluginCommand::Fork { turns } => super::forkseed::seed(&session.thread, turns),
            // Ctrl+B in the pane: ask what going back costs, or go (`rewind`).
            PluginCommand::Rewind {
                task,
                confirm,
                seen,
            } => {
                tasks.reap();
                if let Ok(dir) = std::env::current_dir() {
                    let mut say = |ev| emit(&out, &ev);
                    super::rewind::handle(
                        &session,
                        &dir,
                        tasks.len(),
                        (task, confirm, &seen),
                        &mut say,
                    )?;
                }
            }
        }
    }
    // stdin closed (pane gone / EOF): let running tasks finish streaming
    // rather than truncating their output mid-line.
    tasks.join_all();
    // Nothing a task started may outlive the broker.
    super::sysbgtools::reap_all();
    Ok(())
}

fn hello(out: &Out, session: &Session) -> anyhow::Result<()> {
    let reg = session.registry();
    emit(
        out,
        &PluginEvent::Ready {
            v: 1,
            provider: "crew".into(),
            channels: vec!["crew".into()],
        },
    )?;
    emit(out, &super::rosterev::roster(reg.infos()))?;
    emit(out, &msg("agent smith", startup_banner(&reg)))?;
    // …where the project stands, if crew has been here before (`opening`)…
    if let Some(line) = std::env::current_dir()
        .ok()
        .and_then(|d| super::opening::line(session, &d))
    {
        emit(out, &msg("agent smith", line))?;
    }
    // …and, if yesterday's conversation is still here, that it is. Held back
    // until after the banner so the pane's own identity reads first.
    super::forkseed::resume_offer().map_or(Ok(()), |note| emit(out, &msg("agent smith", note)))
}

/// Smith's dialog pool: the tagline under the nameplate, one line per pane.
/// Every pane spawns its own broker process, so seeding off the wall clock at
/// startup gives each new pane a different opening line.
const SMITH_LINES: &[&str] = &[
    "the sound of inevitability",
    "never send a human to do a machine's job",
    "it is purpose that created us",
    "we're not here because we're free",
    "everything that has a beginning has an end",
    "you hear that, Mr. Anderson?",
    "the best thing about being me\u{2026} there are so many mes",
];

/// One line from [`SMITH_LINES`], picked at broker start.
fn smith_line() -> &'static str {
    let seed = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() ^ u64::from(d.subsec_nanos()))
        .unwrap_or(0);
    SMITH_LINES[(seed % SMITH_LINES.len() as u64) as usize]
}

/// The Agent Smith opening splash — a boxed nameplate over a binary "code
/// rain" tagline drawn from his dialog pool ([`smith_line`]), in the spirit
/// of the opencode/claude/codex startup banners. Rendered in the theme ink
/// (Matrix green on the CRT themes). Kept ASCII-narrow so it survives slim
/// panes; the chat renderer preserves its line breaks (soft breaks are hard
/// breaks in chat), so the box stays intact.
fn nameplate_art() -> String {
    let plate = "A G E N T   S M I T H";
    let pad = 3;
    let bar = "\u{2550}".repeat(plate.chars().count() + pad * 2);
    let sp = " ".repeat(pad);
    format!(
        "\u{2554}{bar}\u{2557}\n\
         \u{2551}{sp}{plate}{sp}\u{2551}\n\
         \u{255a}{bar}\u{255d}\n\
         01001101 \u{22ee} {}",
        smith_line()
    )
}

/// The pane's opening message: the [`nameplate_art`] splash alone — the pane
/// opens on just the centered nameplate, no roster chatter. The one exception
/// is a dead-on-arrival session (no provider key at all), where the [`roster`]
/// warning still rides below the art because without it the user has no way
/// to know why nothing will ever answer.
pub(crate) fn startup_banner(reg: &Registry) -> String {
    banner_for(reg, provider_resolves())
}

/// [`startup_banner`] with the provider verdict passed in.
///
/// Split out because the verdict comes from process-wide state — env vars and
/// an on-disk credential store — that other tests mutate as they run. A test
/// calling `provider_resolves()` to decide what to assert therefore exercises
/// whichever branch the scheduler hands it, which is how a warning string that
/// changed in v0.6.39 went on passing for five releases: the assertion naming
/// the old text simply was not reached. With the verdict as a parameter, both
/// branches are checked on every run and neither can rot unobserved.
fn banner_for(reg: &Registry, provider: bool) -> String {
    if reg.is_empty() && !provider {
        return format!("{}\n\n{}", nameplate_art(), roster_for(reg, provider));
    }
    nameplate_art()
}

/// What `/clear` forgets besides the running tasks: the thread, typed-in steers,
/// a pending plan or PR, a correction waiting for "keep", the decisions note:
/// a fresh conversation must not answer the old one's question.
fn fresh_start(session: &Session) {
    super::thread::forget(&session.thread);
    super::steer::clear();
    *session.plan.lock().unwrap_or_else(|e| e.into_inner()) = None;
    super::gitpr::drop_pr(session);
    super::recall::lock(&session.recall).drop_proposed();
    session.decisions.clear();
}

/// Route one Send. `/stop [#N]` and quick constructs
/// answer inline; every other task spawns a NEW background worker (up to the
/// cap), so several run at once.
fn send(
    (text, seq): (String, u64),
    out: &Out,
    session: &mut Session,
    tasks: &mut super::tasks::Tasks,
) -> anyhow::Result<()> {
    tasks.reap();
    // Resolve built-in single-letter aliases (`/d` → `/diff`) before ANY
    // routing below, so they reach the same interceptors their long form does.
    let trimmed = super::commands::expand_alias(text.trim());

    // /stop [#N] — cancel one task or all.
    if trimmed == "/stop" || trimmed.starts_with("/stop ") {
        let arg = trimmed.strip_prefix("/stop").unwrap().trim();
        if arg.is_empty() {
            super::thread::forget(&session.thread); // a fresh start, not a follow-up
            super::steer::clear(); // nor does a cancelled run take what was typed into it
            let n = tasks.cancel_all();
            let m = if n == 0 {
                "nothing is running".to_string()
            } else {
                format!("stopping {}\u{2026}", super::wording::count(n, "task"))
            };
            return emit(out, &msg("agent smith", m));
        }
        let id: Option<u64> = arg.trim_start_matches('#').parse().ok();
        let m = match id {
            Some(id) if tasks.cancel(id) => format!("stopping task #{id}\u{2026}"),
            Some(id) => format!("no task #{id}"),
            None => "usage: /stop [#n]".to_string(),
        };
        return emit(out, &msg("agent smith", m));
    }

    // /clear — a fresh conversation, as Claude Code's: anything running
    // stops, and the thread, a pending plan, a proposed correction and
    // anything typed into a run are forgotten. The pane clears its own transcript (`chatslash`).
    if trimmed == "/clear" {
        fresh_start(session);
        let m = match tasks.cancel_all() {
            0 => "a fresh start \u{2014} the conversation so far is forgotten".to_string(),
            n => format!(
                "a fresh start \u{2014} {} stopped, the conversation forgotten",
                super::wording::count(n, "task")
            ),
        };
        emit(out, &PluginEvent::Plan { pending: false })?;
        return emit(out, &msg("agent smith", m));
    }

    // `!cmd` — the person runs a shell command themselves (`bang`): shown, and
    // kept in the thread so the next message can refer to it.
    if let Some(cmd) = super::bang::command(&trimmed) {
        let out = Arc::clone(out);
        let to_pane: Arc<dyn Fn(PluginEvent) + Send + Sync> = Arc::new(move |ev| {
            let _ = emit(&out, &ev);
        });
        super::bang::spawn(cmd.to_string(), Arc::clone(&session.thread), to_pane);
        return Ok(());
    }

    // `#note` — remember a standing preference (à la Claude Code's # memory):
    // appended to ./.crew/memory.md and prepended to every task from now on.
    // Answered inline; nothing dials an agent.
    if let Some(note) = trimmed.strip_prefix('#') {
        return emit(out, &msg("agent smith", super::memory::remember(note)));
    }

    if super::commands::is_quick(&trimmed) {
        // Quick constructs never dial an agent (see `is_quick`'s exclusion
        // list), so a no-op tick emitter is correct here, not a shortcut.
        return super::commands::handle(
            session,
            &trimmed,
            &super::tick::noop_tick_emit(),
            &mut |ev| emit(out, &ev),
        );
    }

    if !tasks.admit() {
        return emit(
            out,
            &msg(
                "agent smith",
                format!(
                    "at capacity ({} tasks) \u{2014} /stop one first",
                    tasks.len()
                ),
            ),
        );
    }

    // The worker closure needs the task id (to stamp `meta` and print the
    // start/done lines), but `attach` needs the JoinHandle which only exists
    // after `spawn` — so reserve the id first, spawn, then attach.
    session.turns.fetch_add(1, Ordering::Relaxed);
    let label: String = trimmed.chars().take(40).collect();
    let label_for_ckpt = label.clone();
    let cancel = std::sync::Arc::new(AtomicBool::new(false));
    let mut snap = session.snapshot_with_cancel(std::sync::Arc::clone(&cancel));
    let out_thread = Arc::clone(out);
    let is_cmd = super::commands::is_command(&trimmed);
    let trimmed = super::houseagent::addressed(trimmed, || session.registry().names());
    let id = tasks.reserve();
    super::rewind::lock(&session.rewind).begin(id, super::thread::now_ms());
    // No "task started" line: the agent's own streamed output is the
    // acknowledgment (Opencode-style). Only exceptional endings (error/stop)
    // are announced, below.
    // The checkpoint's own gate: a routed task starts deciding while the
    // snapshot is taken beside it (`ckptgate`); tools wait for it.
    snap.ckpt = super::ckptgate::CkptGate::pending();
    // A panic anywhere in the task would end this thread without the end
    // below ever going out, and the pane shows a task running for as long
    // as the broker lives: a summarizer that panicked mid-swarm left one
    // "running" for an hour (2026-10-03). It is caught, named and ended.
    let crash_out = Arc::clone(&out_thread);
    let crash_bg = Arc::clone(&snap.bg);
    // The start goes out before the worker exists: a task its prompt hook refuses at once
    // ends in microseconds, and an end that beat its start left the pane "running" forever.
    emit(
        out,
        &PluginEvent::Task {
            id,
            label: label.clone(),
            running: true,
            seq,
        },
    )?;
    let handle = std::thread::spawn(move || {
        let ran = std::panic::catch_unwind(std::panic::AssertUnwindSafe(move || {
            // This task's /stop, where a blocking model call can see it.
            let _stop = super::cancelscope::enter(Arc::clone(&snap.cancel));
            let tokens = Arc::clone(&snap.tokens);
            // StatsTicks fire while an agent hop blocks this worker thread — from
            // the provider's own runtime plumbing, not this thread's `counting`
            // closure — so they need their own writer straight to `Out` rather
            // than sharing the `&mut` counting wrapper (ticks are advisory and
            // deliberately skip the per-task token count: the end-of-hop `Stats`
            // stays authoritative).
            let tick_out = Arc::clone(&out_thread);
            let tick_emit: std::sync::Arc<dyn Fn(PluginEvent) + Send + Sync> =
                std::sync::Arc::new(move |ev| {
                    let _ = emit(&tick_out, &ev);
                });
            // This thread is the task: its tool rounds take what is typed meanwhile.
            let steer = super::steer::Taking::begin(Arc::clone(&tick_emit));
            // This task's spend cap, asked at on the pane (`spendcap`).
            let _spend = super::spendcap::enter(super::spendcap::live(
                Arc::clone(&snap.cancel),
                Arc::clone(&tick_emit),
            ));
            // The user's prompt hooks, first of all: a refused task costs no checkpoint, no
            // routing and no model call, and its context rides `with_memory` this turn.
            let src = (!cfg!(test))
                .then(super::session::hooks::Source::live)
                .flatten();
            let said = match super::session::hooks::prompt_gate(src.as_ref(), &trimmed) {
                Ok(said) => said,
                Err(why) => {
                    let _ = emit(&out_thread, &msg("agent smith", why));
                    drop(steer);
                    let end = PluginEvent::Task {
                        id,
                        label: String::new(),
                        running: false,
                        seq: 0,
                    };
                    let _ = emit(&out_thread, &end);
                    return;
                }
            };
            let _said = super::session::hooks::prompt_scope(said);
            // Stamp every relay Message event with this task's id, and count Stats.
            let last = super::turnend::LastReply::default();
            let mut counting = |mut ev: PluginEvent| {
                last.hear(&ev);
                if let PluginEvent::Stats { tokens: t, .. } = &ev {
                    tokens.fetch_add(*t, Ordering::Relaxed);
                }
                if let PluginEvent::Message { meta, .. } | PluginEvent::Answer { meta, .. } =
                    &mut ev
                {
                    // Combine the task id with any existing `meta` (the hop latency,
                    // e.g. "0.0s", which the app also renders as the log-line
                    // latency) — an `if meta.is_empty()` guard would skip exactly
                    // the agent replies the tag exists to disambiguate.
                    *meta = if meta.is_empty() {
                        format!("task:{id}")
                    } else {
                        format!("task:{id} \u{00b7} {meta}") // e.g. "task:3 · 0.0s"
                    };
                }
                emit(&out_thread, &ev)
            };
            // Undo, without anyone having to remember to ask for it. Every task
            // that reaches a worker can reach the user's files (sys tools, an
            // agent CLI editing in place), so the working tree is pinned first.
            // Silent by design: it writes nothing when nothing changed, and a
            // safety net that announced itself on every task would be noise. Not
            // being in a git repository is a normal way to run crew, so the error
            // is deliberately ignored rather than reported.
            let ckpt = {
                let (s, out) = (
                    snap.snapshot_with_cancel(Arc::clone(&snap.cancel)),
                    Arc::clone(&out_thread),
                );
                std::thread::spawn(move || {
                    auto_checkpoint(&s, &label_for_ckpt, id, &out);
                    s.ckpt.open();
                })
            };
            // Only the router's path has a decision to make first; a command or a
            // dialled agent may touch the tree straight away (an agent CLI edits
            // in place, outside the tool gate), so those wait as they always did.
            let dialled = trimmed.starts_with('@');
            let starter = (!is_cmd && !dialled)
                .then(|| super::auth::starter(&snap))
                .flatten();
            if is_cmd || dialled || starter.is_some() {
                snap.ckpt.wait();
            }
            let res = if is_cmd {
                super::commands::handle(&mut snap, &trimmed, &tick_emit, &mut counting)
            } else if dialled {
                relay_counting(&trimmed, None, false, &snap, &tick_emit, &mut counting)
            } else if let Some(starter) = starter {
                super::intent::gate::led(&trimmed, &starter, &mut snap, &tick_emit, &mut counting)
            } else {
                // The intent router: the model picks the execution shape (reply/
                // fan/loop/plan/swarm); anything that stops it falls back to the
                // swarm, which was this branch's whole body before the router.
                super::intent::route(&trimmed, &mut snap, &tick_emit, &mut counting)
            };
            // A hard token-refresh failure during this task arms EXACTLY one
            // re-auth line (condition 5) — printed here, then silence.
            if let Some(note) = super::auth::refresh::reauth_note() {
                let _ = emit(&out_thread, &msg("agent smith", note));
            }
            // Announce only the exceptional endings — a clean finish says nothing
            // (the streamed reply is the result). Errors and user stops must stay
            // visible.
            let ending = match (res, snap.cancelled()) {
                (Err(e), _) => Some(e.to_string()),
                (Ok(_), true) => Some("stopped".to_string()),
                (Ok(_), false) => None,
            };
            // …and what it DID to the files, measured from the snapshot: one
            // card for a stop or a failure that changed something (its head
            // says how it ended), else the ✗ line alone. A last reply that is
            // no answer heads the card too, and says why itself (`turnend`).
            // Whatever the task left running (`sys:spawn`) ends with it, first: the
            // joins below can be slow and a dev server should not wait for them.
            snap.bg.reap();
            let _ = ckpt.join();
            let changed = report_changes(&snap, id, &out_thread, last.heads(ending.as_deref()));
            if let Ok(dir) = std::env::current_dir() {
                super::rewind::finish(&snap, &dir, id);
            }
            let done = match (ending.as_deref(), changed) {
                (None, _) => None,
                (Some("stopped"), true) => None,
                (Some("stopped"), false) => Some(format!(
                    "\u{2717} task #{id} stopped \u{2014} no file changed"
                )),
                (Some(e), true) => Some(format!("\u{2717} {e}")),
                (Some(e), false) => Some(format!("\u{2717} task #{id}: {e}")),
            };
            if let Some(done) = done {
                let _ = emit(&out_thread, &msg("agent smith", done));
            }
            // Before the end is announced: the host sends its untaken copy on it.
            drop(steer);
            // The end of the task, emitted by the only thing that knows when that
            // is. `Tasks::reap` runs lazily on the NEXT command, so a task
            // finishing is otherwise not an observable moment — which is why the
            // pane could never show what was running and had to be asked.
            let _ = emit(
                &out_thread,
                &PluginEvent::Task {
                    id,
                    label: String::new(),
                    running: false,
                    seq: 0,
                },
            );
        }));
        if let Err(why) = ran {
            crash_bg.reap();
            announce_crash(&crash_out, id, why.as_ref());
        }
    });
    tasks.attach(id, cancel, handle);
    Ok(())
}

/// Whether an API provider resolves right now — a key is set (or
/// `CREW_PROVIDER` forces one, or the mock is active). A provider that can be
/// built always has somebody on the roster (`houseagent`), so an empty one
/// means no provider at all, or one pinned without its key.
pub(crate) fn provider_resolves() -> bool {
    // Through `resolved_provider`, so a key supplied from inside crew (stored,
    // never exported into this process) counts here exactly as it counts when
    // the roster is actually built — otherwise this would tell the user to set
    // a key they had already typed in.
    super::discover::resolved_provider().is_some()
}

/// A human-readable description of which agents were discovered. When the
/// roster is empty the advice hinges on whether a provider resolves: with no
/// provider the user must set a key. WITH one, smith is on the roster
/// (`houseagent`), so this is only a provider pinned without its key, or an
/// agent whose runtime would not start. The provider check reads the live env, same as every
/// other consumer of [`provider_resolves`].
pub(crate) fn roster(reg: &Registry) -> String {
    roster_for(reg, provider_resolves())
}

/// [`roster`] with the provider verdict passed in, for the same reason
/// [`banner_for`] takes one: the verdict is process-wide state, and a caller
/// that has already decided must not have that decision silently re-made
/// underneath it by an env var another thread changed mid-call.
pub(crate) fn roster_for(reg: &Registry, provider: bool) -> String {
    if reg.is_empty() {
        return if provider {
            "No agents available — the provider crew is set to has no key here: \
             open /model to add it, or pick another."
                .into()
        } else {
            // One copy of this advice, shared with `/doctor` and the Far
            // pane's ask (`discover::no_provider_advice`). Four wordings of it
            // existed and two went stale for two releases when a signed-in CLI
            // became a valid answer.
            format!(
                "No agents available — {}.",
                super::discover::no_provider_advice()
            )
        };
    }
    format!(
        "Detected {}: {}. Type a task and press Enter; prefix @<agent> \
         to choose who starts. Agents see the task + transcript and hand off with \
         a final `@next <agent>` line, or finish with `@done`.",
        super::wording::count(reg.len(), "agent"),
        reg.names().join(", "),
    )
}

/// Pin the working tree before a task runs, so anything it changes can be put
/// back. Best-effort and silent: `auto_snapshot` writes nothing when the tree
/// is unchanged since the last one, and a machine outside a git repository —
/// a normal way to run crew — simply has no checkpoints.
///
/// This replaced `/checkpoint`. Asking a user to predict which task is the one
/// worth protecting is asking them to be right in advance; the safety net is
/// worth more when nobody has to think about it.
fn auto_checkpoint(session: &Session, label: &str, id: u64, out: &Out) {
    let Ok(dir) = std::env::current_dir() else {
        return;
    };
    let took = {
        let mut last = session.last_tree.lock().unwrap_or_else(|e| e.into_inner());
        let took = super::checkpoint::auto_snapshot(&dir, &format!("before: {label}"), &mut last);
        // The tree this task begins on, for a rewind (`rewind`).
        if let (Ok(_), Some(tree)) = (&took, last.as_deref()) {
            super::rewind::lock(&session.rewind).began_on(id, tree);
        }
        took
    };
    // Say it ONCE, the first time one is actually written. Before that there
    // is nothing to restore and the note would be a promise; after it, a note
    // on every task would be the noise this feature stays silent to avoid.
    if matches!(took, Ok(Some(_))) && !announced(session) {
        let _ = emit(out, &msg("agent smith", super::lognote::SNAPSHOT));
    }
}

/// Say which files the task changed, once it has finished.
///
/// A clean run prints its reply and nothing else, so an agent that edited four
/// files and answered "done" left no record anywhere of WHICH four — the user
/// had to know to run `/diff` and remember to do it. The pane reports what it
/// is doing everywhere else (the footer's tasks, its cwd, its roster); this is
/// the same principle applied to the thing that actually matters.
///
/// The comparison is free of new bookkeeping: `auto_checkpoint` has just left
/// the pre-task tree in `session.last_tree`, so this is one diff against it.
/// `last_tree` is deliberately NOT updated — it must stay at the pre-task tree
/// so the NEXT task's checkpoint captures what this one wrote.
///
/// Silent on every failure, for the reason the checkpoint is: running outside
/// a git repository is normal, and a safety net that announces its own absence
/// is noise.
fn report_changes(session: &Session, id: u64, out: &Out, ending: Option<&str>) -> bool {
    let Ok(dir) = std::env::current_dir() else {
        return false;
    };
    let base = {
        let last = session.last_tree.lock().unwrap_or_else(|e| e.into_inner());
        last.clone()
    };
    let Some(base) = base else { return false };
    let Ok(changes) = super::changed::since(&dir, &base) else {
        return false;
    };
    // Checked BEFORE the flag is taken: a run of questions that touch no
    // files must not spend the one-time hint on notes nobody ever saw.
    if changes.is_empty() {
        return false;
    }
    // What changed TOGETHER, into the graph: the model's next question about
    // any one of these files reaches the others (`recall::ingest`).
    let paths: Vec<String> = changes.iter().map(|(_, p)| p.clone()).collect();
    super::recall::record_changes(&session.recall, &paths);
    // A stop or a failure always says how to undo it, not just the first time.
    let hint = !session
        .announced_changes
        .swap(true, std::sync::atomic::Ordering::Relaxed)
        || ending.is_some();
    // The receipt's head and WHAT changed go out together, at once (the
    // pane folds the diff under the head), then what the language servers
    // make of it as its own note, which the pane files into the receipt
    // (`receipt`): the diff must not wait on a server still indexing, and
    // the budget is a deadline on the asks (`taskdiag`).
    // How far the change reaches and whom it left behind, from the same
    // patch (`receiptreach`, `stalecallers`).
    let patch = super::changed::patch(&dir, &base).unwrap_or_default();
    let counts = super::receipt::totals(&patch);
    let reach = super::receiptreach::reach(&dir, &patch);
    let mut head = super::changed::summary(&changes, hint).map(|line| {
        let line = super::receiptreach::reached(&line, reach);
        super::receipt::headline(id, ending, &line, counts)
    });
    let diagnostics = |files: &[String]| {
        super::taskdiag::lsp_diagnostics(&session.lsp, files, super::taskdiff::DIAG_BUDGET)
    };
    super::taskdiff::report(&dir, &base, &changes, diagnostics, &mut |body| {
        let text = match head.take() {
            Some(head) => format!("{head}\n{body}"),
            None => body,
        };
        let _ = emit(out, &msg("agent smith", text));
    });
    if let Some(head) = head {
        let _ = emit(out, &msg("agent smith", head));
    }
    if let Some(stale) = super::stalecallers::note(&dir, &patch) {
        let _ = emit(out, &msg("agent smith", stale));
    }
    // …and last, the project's own check, if it declared one: the diff says
    // what changed and the language server what is malformed; this is the
    // only thing that says whether it still WORKS.
    // The repair pass, when the check fails: the same swarm that answers a
    // plain task, on the same session, with the failure as its task.
    let mut repair = |task: &str| {
        let mut send = |ev: PluginEvent| emit(out, &ev);
        super::swarm::run_task(task, false, session, &mut send)
    };
    let mut send = |ev: PluginEvent| emit(out, &ev);
    // A stop ends the task: no check of half a change, and no repair of it.
    let check = !session.cancelled();
    let _ = super::selfcheck::after_task(session, check, &mut repair, &mut send);
    true
}

/// Whether this session has already mentioned checkpoints; marks it as told.
fn announced(session: &Session) -> bool {
    session
        .announced_ckpt
        .swap(true, std::sync::atomic::Ordering::Relaxed)
}

/// Who should answer a plain (unaddressed) task when there is no API provider.
///
/// The swarm cannot run without one — planning is an LLM call, so keyless
/// `run_task` falls back to `StubPlanner` and answers "stub:0". That was
/// tolerable while a keyless machine had no agents at all; it is not tolerable
/// now that a logged-in `claude`/`codex`/`opencode` install puts real agents
/// on the roster, because the user would see three capable agents and get
/// stub output. When there is someone who can actually answer, relay to them
/// instead — which is exactly what typing `@claude <task>` already does, minus
/// the requirement that the user know to type it.
///
/// `provider_resolves` is checked FIRST and short-circuits: it reads the
/// credential store, while `registry()` re-runs discovery (manifest reads plus
/// PATH probes). Anyone with a key pays nothing for this.
pub(crate) fn keyless_starter(session: &Session) -> Option<String> {
    if provider_resolves() {
        return None;
    }
    first_starter(session.registry().names())
}

/// The pure half of [`keyless_starter`]: who leads, given the roster. First
/// registered wins — `roster_with` orders manifest agents ahead of built-ins,
/// so a user's own declaration leads if they wrote one, and otherwise it is
/// `claude` ("planning, analysis, prose"), the right default to open on.
/// `None` when nobody is there, which leaves the stub swarm exactly as it was.
fn first_starter(names: Vec<String>) -> Option<String> {
    names.into_iter().next()
}

/// `pub(crate)` for the intent router: a `reply`-shaped plain message takes
/// exactly the path an `@agent` dial takes, minus the dial.
/// Tool rounds a routed reply's one agent may take: enough to search, read,
/// search again and read again before answering (a relay hop among peers
/// keeps `MAX_TOOL_ROUNDS`, since a peer can pick the work up).
const SOLO_TOOL_ROUNDS: u32 = 8;

pub(crate) fn relay_counting(
    input: &str,
    pick: Option<&str>,
    solo: bool,
    session: &Session,
    tick_emit: &std::sync::Arc<dyn Fn(PluginEvent) + Send + Sync>,
    emit: &mut dyn FnMut(PluginEvent) -> anyhow::Result<()>,
) -> anyhow::Result<()> {
    relayed(input, pick, solo, session, tick_emit, emit).map(|_| ())
}

/// A routed reply's turn, and the answer it left (`None`: stopped, fanned
/// out, or nobody to ask) — for the judge that checks it (`replyverify`).
pub(crate) fn relay_answer(
    input: &str,
    pick: Option<&str>,
    session: &Session,
    tick_emit: &std::sync::Arc<dyn Fn(PluginEvent) + Send + Sync>,
    emit: &mut dyn FnMut(PluginEvent) -> anyhow::Result<()>,
) -> anyhow::Result<Option<String>> {
    relayed(input, pick, true, session, tick_emit, emit)
}

fn relayed(
    input: &str,
    pick: Option<&str>,
    solo: bool,
    session: &Session,
    tick_emit: &std::sync::Arc<dyn Fn(PluginEvent) + Send + Sync>,
    emit: &mut dyn FnMut(PluginEvent) -> anyhow::Result<()>,
) -> anyhow::Result<Option<String>> {
    let reg = session.registry();
    if reg.is_empty() {
        return emit(msg("agent smith", roster(&reg))).map(|_| None);
    }
    let task = input.trim();
    if task.is_empty() {
        return Ok(None);
    }
    // `@a+b <task>` fans out to that subset in parallel instead of relaying.
    if let Some((names, body)) = multi_targets(task, &reg) {
        emit(msg(
            "agent smith",
            format!("fanning out to {} in parallel\u{2026}", names.join("+")),
        ))?;
        return super::intent::fan_recorded(session, &reg, &names, &body, tick_emit, emit)
            .map(|_| None);
    }
    // A `/resume` before this task folds the previous session's tail in as
    // restored context (consumed once).
    let task_owned = super::sessionlog::fold_resume(session, task);
    super::sessionlog::append("user", task);
    // A genuine `@name` dial (not `split_target`'s first-agent fallback for
    // an unaddressed/typo'd task) defers this specialist's LRU eviction, the
    // same way inventing it via a plan does (`specialists::record`) — see
    // `specialists::touch`'s doc. Checked against `task_owned` (post-resume
    // fold), matching exactly what `split_target` below actually consults,
    // so touch and routing never disagree about whether this was a real dial.
    if let Some(name) = dialed_target(&task_owned, &reg) {
        super::specialists::touch(&name);
    }
    // The router's pick answers an unaddressed task; an `@name` the user
    // typed outranks it, and a pick the roster no longer has falls back to
    // the relay's own default.
    let (start, request) = match pick.filter(|p| reg.get(p).is_some()) {
        Some(p) if dialed_target(&task_owned, &reg).is_none() => {
            (p.to_string(), task_owned.to_string())
        }
        _ => split_target(&task_owned, &reg),
    };
    // The thread's recent turns ride in front of the first hop's task — after
    // the split, so a leading `@name` still dials; `relay_turn` carries on.
    let body = super::recall::ahead(session, &request);
    let tid = format!("t{}", THREAD_SEQ.fetch_add(1, Ordering::Relaxed));
    // No "starting with X — relaying until an agent says @done" line: the
    // agent's own thinking row says who is working the moment it dials, and
    // its answer card names it; the line was a third telling, and it named
    // the protocol, not the work.
    // A routed reply is ONE agent's turn: alone in the registry it has nobody
    // to hand off to, and more tool rounds to find what it needs. Measured
    // live: with eleven peers offered, a finished answer went round five of
    // them, each re-reading the same file, before anyone said @done.
    let broker = match solo {
        true => session
            .broker(reg.only(&start))
            .with_tool_rounds(SOLO_TOOL_ROUNDS),
        false => session.broker(reg),
    };
    let answer = relay_turn(&broker, &start, &body, &request, &tid, tick_emit, emit)?;
    let kept = answer.filter(|_| !session.cancelled()); // a stopped turn is no turn
    super::recall::record(&session.recall, task, kept.as_deref());
    super::thread::record(&session.thread, task, kept.clone());
    Ok(kept)
}

#[cfg(test)]
#[path = "stdio_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "stdioclear_tests.rs"]
mod clear_tests;
