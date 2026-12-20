//! Mutable per-connection broker state: settings the user changes with slash
//! constructs (per-agent model overrides, …) that must survive across sends
//! for as long as the `/crew` pane is open.
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use super::{Broker, Registry};

pub(crate) fn max_hops() -> u32 {
    env_num("CREW_BROKER_MAX_HOPS").unwrap_or(6)
}
/// Default per-model-call deadline. `sysrun::DEFAULT_TIMEOUT_MS` is pinned
/// below this so a shell command cannot outlive the hop that is waiting on it.
pub(crate) const DEFAULT_CALL_TIMEOUT_MS: u64 = 180_000;
pub(crate) fn call_timeout() -> Duration {
    Duration::from_millis(env_num("CREW_BROKER_TIMEOUT_MS").unwrap_or(DEFAULT_CALL_TIMEOUT_MS))
}
/// Approximate per-thread token budget (0 = unlimited). `CREW_BROKER_TOKEN_BUDGET`.
pub(crate) fn token_budget() -> usize {
    env_num("CREW_BROKER_TOKEN_BUDGET").unwrap_or(0)
}
fn env_num<T: std::str::FromStr>(key: &str) -> Option<T> {
    std::env::var(key).ok().and_then(|s| s.parse().ok())
}

pub(crate) struct Session {
    /// Per-agent model overrides (`agent name → model id`), set by `/model`.
    /// Agents without an entry run their provider default, so different agents
    /// can run different models side by side.
    pub overrides: HashMap<String, String>,
    /// Tripped by `/stop`; long constructs check it between hops/rounds.
    pub cancel: Arc<AtomicBool>,
    /// Session totals for `/status`: worker tasks started, ~tokens spent.
    pub turns: Arc<AtomicU64>,
    pub tokens: Arc<AtomicU64>,
    /// The configured MCP servers, shared with worker snapshots so lazy
    /// connections and the per-server tool cache live once per pane.
    pub mcp: Arc<Mutex<crate::mcp::McpHost>>,
    /// The language servers, shared the same way: one client per project
    /// root and language for the life of the pane, not one per task.
    pub lsp: Arc<Mutex<crate::lsp::LspHost>>,
    /// Which languages this task has already started a server for on its
    /// first write (`lspwarm`) — fresh in every task's snapshot.
    pub warm: Arc<super::lspwarm::WarmOnWrite>,
    /// The files this task has read or written whole, so a whole-file write
    /// over one it never looked at is refused (`readset`); fresh per task.
    pub reads: Arc<super::readset::ReadSet>,
    /// The checklist this task keeps with `sys:todo` (`crew_hive::tools::todo`):
    /// fresh per task, shared by every surface built from it (each hop sees it).
    pub todo: Arc<crew_hive::tools::todo::Checklist>,
    /// The background processes this task started (`sys:spawn`); fresh per task.
    pub bg: Arc<super::sysbgtools::SysBg>,
    /// The decisions note (`sys:decide`): kept for the session, not the task.
    pub decisions: Arc<super::decide::Decisions>,
    /// The plan `/plan` drafted, awaiting `/approve` or `/reject` — shared so
    /// a worker-thread draft reaches the inline `/reject`.
    pub plan: super::plan::SharedPlan,
    /// The commit message `/commit` drafted, awaiting `/commit apply` —
    /// shared for the same worker-vs-inline reason as the plan.
    pub commit: super::gitmsg::SharedCommit,
    /// The pull request drafted by "open a PR", awaiting "apply" (`gitpr`).
    pub pr: super::gitpr::SharedPr,
    /// Plan-first mode (`planfirst`): while it is set every plain task is
    /// drafted as a plan and waits. Shared, since the task that reads it runs
    /// on a worker and the word that set it arrived on another.
    pub plan_first: super::planfirst::SharedPlanFirst,
    /// The undo crew offered and is waiting on a word for (`undo`) — shared,
    /// because the offer is made on the worker that answered the request and
    /// the confirm arrives on the next one.
    pub undo: super::undo::SharedUndo,
    /// Restored context set by `/resume`, consumed by the next task.
    pub resume: super::sessionlog::SharedResume,
    /// The recent turns a follow-up builds on (see `thread`); shared, since
    /// a turn is recorded ON the worker that answered it.
    pub thread: super::thread::SharedThread,
    /// What crew learned in every session before this one (see `recall`):
    /// the same turns, joined to their topics and files, on disk. Shared for
    /// the same reason the thread is — the worker records the turn.
    pub recall: super::recall::SharedRecall,
    /// The working tree as of the last automatic checkpoint, so a task that
    /// changed nothing does not write an identical restore point. Shared with
    /// worker snapshots because the checkpoint is taken ON the worker.
    pub last_tree: Arc<Mutex<Option<String>>>,
    /// Where each task began — its tree, its time — so a rewind can go back to it (`rewind`).
    pub rewind: super::rewind::SharedLog,
    /// The approval gate, owned by the SESSION rather than by each broker.
    ///
    /// It has to be one gate per pane, not one per construct and certainly not
    /// one per agent: a swarm runs up to `CONCURRENCY` agents at once, and a
    /// gate each would mean being asked to approve the same irreversible tool
    /// four times for one task. Sharing it here is also what lets an approval
    /// opened by one call be answered after another has moved on.
    pub gate: Arc<Mutex<super::approval::Gate>>,
    /// Whether this session has already mentioned that checkpoints exist.
    /// Once, at the moment the first one is actually taken — an undo nobody
    /// knows about is an undo nobody uses, and a note on every task would be
    /// the noise the silence was protecting against.
    pub announced_ckpt: Arc<AtomicBool>,
    /// Whether this session has already mentioned that a check command can
    /// be declared (`selfcheck`). Once, like the checkpoint note.
    pub announced_check: Arc<AtomicBool>,
    /// Whether a repair pass is running right now (`selfrepair`), so the
    /// check the pass itself trips cannot start another one.
    pub repairing: Arc<AtomicBool>,
    /// Whether the user has told crew not to fix its own breakage.
    pub no_autofix: Arc<AtomicBool>,
    /// Whether this session has already said where to go with a file-change
    /// summary. The LIST is new information after every task and always
    /// reported; "and /diff shows them" is a lesson, and a lesson repeated
    /// after every task is noise — the same rule as `announced_ckpt`.
    pub announced_changes: Arc<AtomicBool>,
    /// Who decides which tools a crowded task is shown (`toolchoice`): the
    /// chooser and its per-task memo, one per pane so every surface this
    /// session builds shares one answer per task.
    pub toolpick: Arc<toolmemo::Picker>,
    /// This task's checkpoint gate: tool calls wait here until the snapshot
    /// taken beside the routing has landed (see `ckptgate`). Open outside a
    /// task, so nothing built from a bare session ever waits.
    pub ckpt: Arc<super::ckptgate::CkptGate>,
}

impl Default for Session {
    fn default() -> Self {
        let lsp = Arc::new(Mutex::new(crate::lsp::LspHost::from_config()));
        Self {
            overrides: HashMap::new(),
            cancel: Arc::new(AtomicBool::new(false)),
            turns: Arc::new(AtomicU64::new(0)),
            tokens: Arc::new(AtomicU64::new(0)),
            mcp: Arc::new(Mutex::new(crate::mcp::McpHost::from_config())),
            warm: super::lspwarm::WarmOnWrite::over(&lsp),
            reads: super::readset::ReadSet::new(),
            todo: crew_hive::tools::todo::Checklist::new(),
            bg: Default::default(),
            decisions: super::decide::Decisions::live(),
            lsp,
            plan: Arc::new(Mutex::new(None)),
            commit: Arc::new(Mutex::new(None)),
            pr: Arc::new(Mutex::new(None)),
            plan_first: Arc::new(AtomicBool::new(false)),
            undo: Arc::new(Mutex::new(None)),
            resume: Arc::new(Mutex::new(None)),
            thread: Arc::new(Mutex::new(super::thread::Thread::default())),
            // Off-disk by default: every test builds this, and one that opened
            // the log would replay and write the crate's own `.crew/`.
            recall: Arc::new(Mutex::new(super::recall::Recall::default())),
            last_tree: Arc::new(Mutex::new(None)),
            rewind: Default::default(),
            gate: Arc::new(Mutex::new(super::approval::Gate::new())),
            announced_ckpt: Arc::new(AtomicBool::new(false)),
            announced_changes: Arc::new(AtomicBool::new(false)),
            announced_check: Arc::new(AtomicBool::new(false)),
            repairing: Arc::new(AtomicBool::new(false)),
            no_autofix: Arc::new(AtomicBool::new(false)),
            toolpick: Arc::new(toolmemo::Picker::live()),
            ckpt: super::ckptgate::CkptGate::open_now(),
        }
    }
}

impl Session {
    pub fn new() -> Self {
        Self::default()
    }

    /// A worker-thread copy for one task: its own override map (reads only),
    /// the SAME shared counters (turns/tokens) and MCP/plan, but the caller's
    /// per-task `cancel` flag so `/stop #N` reaches exactly this task — and
    /// a record of warmed languages of its own, for the same reason.
    pub fn snapshot_with_cancel(&self, cancel: Arc<AtomicBool>) -> Self {
        Self {
            overrides: self.overrides.clone(),
            cancel,
            turns: Arc::clone(&self.turns),
            tokens: Arc::clone(&self.tokens),
            mcp: Arc::clone(&self.mcp),
            lsp: Arc::clone(&self.lsp),
            warm: self.warm.fresh(),
            reads: super::readset::ReadSet::new(),
            todo: crew_hive::tools::todo::Checklist::new(),
            bg: Default::default(),
            decisions: Arc::clone(&self.decisions),
            plan: Arc::clone(&self.plan),
            commit: Arc::clone(&self.commit),
            pr: Arc::clone(&self.pr),
            plan_first: Arc::clone(&self.plan_first),
            undo: Arc::clone(&self.undo),
            resume: Arc::clone(&self.resume),
            thread: Arc::clone(&self.thread),
            recall: Arc::clone(&self.recall),
            last_tree: Arc::clone(&self.last_tree),
            rewind: Arc::clone(&self.rewind),
            gate: Arc::clone(&self.gate),
            announced_ckpt: Arc::clone(&self.announced_ckpt),
            announced_changes: Arc::clone(&self.announced_changes),
            announced_check: Arc::clone(&self.announced_check),
            repairing: Arc::clone(&self.repairing),
            no_autofix: Arc::clone(&self.no_autofix),
            toolpick: Arc::clone(&self.toolpick),
            ckpt: Arc::clone(&self.ckpt),
        }
    }

    /// Whether `/stop` has been requested for the running task.
    pub fn cancelled(&self) -> bool {
        self.cancel.load(Ordering::Relaxed)
    }

    /// The agent registry with this session's model overrides applied.
    pub fn registry(&self) -> Registry {
        Registry::discover_with(&self.overrides)
    }

    /// A relay broker over `reg` with the env knobs, this session's cancel
    /// flag, the transcript summarizer (keyless/mock keep the clipping), the
    /// decisions note and, when `sys` or MCP tools are on, its tools.
    pub fn broker(&self, reg: Registry) -> Broker {
        let b = Broker::new(reg, max_hops(), call_timeout())
            .with_budget(token_budget())
            .with_cancel_flag(Arc::clone(&self.cancel))
            .with_summarizer(self.summarizer())
            .with_decisions(Arc::clone(&self.decisions));
        match self.tools() {
            Some(t) => b.with_tools(t),
            None => b,
        }
    }

    /// The transcript summarizer, when one may run; what each summary rules
    /// out is remembered in this session's graph (`correction`).
    fn summarizer(&self) -> Option<super::compact::Summarize> {
        let call = super::compact::live_summarizer()?;
        Some(super::correction::remembering(
            call,
            Arc::clone(&self.recall),
        ))
    }

    /// This session's tool surface, or `None` when there is nothing to call.
    /// Built fresh per use, not cached: `systools::enabled()` and the MCP host
    /// change under the session's feet (`mcp.json` hot-reloads). The GATE
    /// persists (a session field), not this wrapper. The relay reaches it
    /// through [`Self::broker`], the swarm through its factory.
    pub fn tools(&self) -> Option<Arc<dyn crew_hive::tools::Tools>> {
        self.tools_with_sys(super::systools::enabled())
    }

    /// [`Self::tools`] with the `sys` verdict handed in, so a test can build
    /// the real surface without the process-wide env that decides it.
    pub fn tools_with_sys(&self, sys: bool) -> Option<Arc<dyn crew_hive::tools::Tools>> {
        if !sys
            && self.lock_mcp().is_empty()
            && self.lock_lsp().is_empty()
            && super::integration::load().is_empty()
        {
            return None;
        }
        Some(Arc::new(SessionTools {
            reads: Arc::clone(&self.reads),
            todo: Arc::clone(&self.todo),
            bg: Arc::clone(&self.bg),
            decisions: Arc::clone(&self.decisions),
            recall: Arc::clone(&self.recall),
            cancel: Arc::clone(&self.cancel),
            ..SessionTools::new(
                Arc::clone(&self.mcp),
                Arc::clone(&self.lsp),
                sys,
                Arc::clone(&self.gate),
                Arc::clone(&self.toolpick),
                Arc::clone(&self.ckpt),
                Arc::clone(&self.warm),
            )
        }))
    }

    /// The shared MCP host, poison-tolerant.
    pub fn lock_mcp(&self) -> std::sync::MutexGuard<'_, crate::mcp::McpHost> {
        self.mcp.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The shared language-server host, poison-tolerant.
    pub fn lock_lsp(&self) -> std::sync::MutexGuard<'_, crate::lsp::LspHost> {
        self.lsp.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// Bridges the engine's [`super::toolcall::ToolRunner`] to the built-in `sys`
/// tools plus the session's shared [`crate::mcp::McpHost`] and
/// [`crate::lsp::LspHost`]: one merged TOOLS hint, `sys:` and `lsp:`
/// dispatched locally, everything else to MCP.
struct SessionTools {
    mcp: Arc<Mutex<crate::mcp::McpHost>>,
    lsp: Arc<Mutex<crate::lsp::LspHost>>,
    /// Whether the built-in `sys` surface is on, decided ONCE when the broker
    /// is built rather than re-read on every hint and every call.
    ///
    /// `systools::enabled()` reads two process-global env vars, one of which
    /// (`CREW_BROKER_MOCK_REPLY`) the mock harness sets and clears while other
    /// tests run: two tests that asserted `sys` was on flaked about one run
    /// in six against a concurrent mocked test. Deciding once also keeps the
    /// surface stable for the life of a session, as it was always meant to be.
    sys: bool,
    /// Who this session's tool calls are made on behalf of.
    requester: super::approval::Requester,
    /// The approval gate, shared with the session (and so with every other
    /// agent and construct in this pane) — see [`Session::gate`].
    gate: Arc<Mutex<super::approval::Gate>>,
    policy: super::approval::Policy,
    /// Where decisions are recorded. `None` in tests that must not touch the user's ledger.
    ledger: Option<super::ledger::Ledger>,
    /// Manifest-defined HTTP integrations, read when this surface is built. `SessionTools` is
    /// built fresh per hop, so dropping a file in `~/.config/crew/integrations/` takes effect on
    /// the next task with no restart — the same hot-reload skills and `mcp.json` have.
    integrations: Vec<super::integration::Integration>,
    /// The session's tool decider — see [`Session::toolpick`].
    picker: Arc<toolmemo::Picker>,
    /// The task's checkpoint gate — every call waits on it (see `ckptgate`).
    ckpt: Arc<super::ckptgate::CkptGate>,
    /// Told of every `sys` call that succeeded, so a task's first write
    /// starts its language server (see `lspwarm`).
    warm: Arc<super::lspwarm::WarmOnWrite>,
    /// What this task has read, asked before every whole-file write and told
    /// of every read and write that succeeded (see `readset`). The session's
    /// per-task set, so a surface built for another hop of the same task sees
    /// the same reads; a surface of its own when built bare, as tests build it.
    reads: Arc<super::readset::ReadSet>,
    /// The task's checklist (`sys:todo`): the session's per-task list, like
    /// `reads`, and one of its own when built bare.
    todo: Arc<crew_hive::tools::todo::Checklist>,
    /// The task's background processes (`sys:spawn`), like `todo`.
    bg: Arc<super::sysbgtools::SysBg>,
    /// The decisions note (`sys:decide`), the session's.
    decisions: Arc<super::decide::Decisions>,
    /// The recall graph (`sys:know`), the session's.
    recall: super::recall::SharedRecall,
    /// Asked about every write that succeeded, so an edit that broke the
    /// build says so in its own result (see `editdiag`): the session's
    /// language servers, or a fake under test.
    diag: super::editdiag::Shared,
    /// The task's `/stop` flag: a waiting approval gives up when it is set.
    cancel: Arc<AtomicBool>,
    /// The user's tool hooks (`hooks`), read afresh on every call. `None` with `CREW_HOOKS=0`,
    /// and under test, where no suite may run what the developer's own `hooks.json` says.
    hooks: Option<hooks::Source>,
    /// What `sys:explore`'s nested turns cost, until the engine bills it.
    explored: super::sysexplore::Bill,
}

impl SessionTools {
    fn new(
        mcp: Arc<Mutex<crate::mcp::McpHost>>,
        lsp: Arc<Mutex<crate::lsp::LspHost>>,
        sys: bool,
        gate: Arc<Mutex<super::approval::Gate>>,
        picker: Arc<toolmemo::Picker>,
        ckpt: Arc<super::ckptgate::CkptGate>,
        warm: Arc<super::lspwarm::WarmOnWrite>,
    ) -> Self {
        Self {
            mcp,
            diag: Arc::clone(&lsp) as super::editdiag::Shared,
            lsp,
            sys,
            requester: super::approval::Requester::from_env(),
            gate,
            policy: super::approval::Policy::default(),
            // Never under test. The suite ran once with this unguarded and put twelve
            // records into the real ledger at ~/…/crew/ledger.jsonl — an audit trail that
            // contains a test run's shell calls is worse than no audit trail, because
            // someone reading it later cannot tell which lines were a person.
            ledger: (!cfg!(test)).then(|| super::ledger::Ledger::at(super::ledger::default_path())),
            integrations: super::integration::load(),
            picker,
            ckpt,
            warm,
            reads: super::readset::ReadSet::new(),
            todo: crew_hive::tools::todo::Checklist::new(),
            bg: Default::default(),
            decisions: Default::default(),
            recall: Default::default(),
            cancel: Arc::new(AtomicBool::new(false)),
            hooks: (!cfg!(test)).then(hooks::Source::live).flatten(),
            explored: Default::default(),
        }
    }

    /// Record one line in the action ledger, if there is one. A ledger failure must never fail
    /// the tool call: losing the note is bad, refusing the user's work because a disk is full is
    /// worse, and the failure is visible in the daemon's log either way.
    fn note(&self, r: super::ledger::Record) {
        if let Some(l) = &self.ledger {
            let _ = l.append(&r);
        }
    }
}

impl SessionTools {
    /// Every tool this session can reach: crew's own, then every connected MCP server's.
    fn catalog(&self) -> Vec<crate::mcp::McpTool> {
        let mut tools = if self.sys {
            super::systools::tools()
        } else {
            Vec::new()
        };
        tools.extend(self.mcp.lock().unwrap_or_else(|e| e.into_inner()).tools());
        tools.extend(self.lsp.lock().unwrap_or_else(|e| e.into_inner()).tools());
        tools.extend(super::integration::tools_of(&self.integrations));
        tools
    }

    /// The tools shown for one task on EITHER path: the model's choice when the catalog is
    /// crowded (`toolchoice`, memoised per task), the scorer's otherwise, and the door to
    /// the rest whenever anything was left out.
    fn picked_for(&self, task: &str) -> (Vec<crate::mcp::McpTool>, usize) {
        self.picker.pick(self.catalog(), task)
    }

    /// The integration owning `server`, if one does.
    fn integration(&self, server: &str) -> Option<&super::integration::Integration> {
        self.integrations.iter().find(|i| i.name == server)
    }

    /// The reversibility class of one tool. An integration's manifest says its own, defaulting
    /// to irreversible; everything else is classified where it always was.
    fn tier_for(&self, server: &str, tool: &str) -> super::tier::Tier {
        match self.integration(server) {
            Some(i) => i.tier_of(tool),
            None => super::tier::tier_in(&self.mcp, server, tool),
        }
    }

    /// Run one manifest-defined tool: build the request, send it, hand back the body.
    fn call_integration(&self, server: &str, tool: &str, args: &str) -> Result<String, String> {
        let int = self
            .integration(server)
            .ok_or_else(|| format!("no integration named {server}"))?;
        let spec = int
            .tools
            .iter()
            .find(|t| t.name == tool)
            .ok_or_else(|| format!("{server} has no tool {tool}"))?;
        super::integration::run::send(super::integration::request::build(int, spec, args)?)
    }
}

impl super::toolcall::ToolRunner for SessionTools {
    fn hint(&self) -> String {
        super::toolcall::hint_for(&self.catalog())
    }

    /// One line per integration and per MCP server, plus one for the
    /// language servers, for the planner.
    fn capabilities(&self) -> Vec<String> {
        let mcp = self.mcp.lock().unwrap_or_else(|e| e.into_inner()).tools();
        let mut lines = super::capabilities::lines(&self.integrations, &mcp);
        let lsp = self
            .lsp
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .status_rows();
        lines.extend(super::capabilities::lsp_line(&lsp));
        lines
    }

    /// The tools worth naming for THIS task, plus a count of what was left out.
    ///
    /// Below [`toolpick::BUDGET`] this is exactly [`Self::hint`]; above it, the task decides.
    /// See `toolpick` for why the alternative — every tool on every hop — fails at forty.
    fn hint_for(&self, task: &str) -> String {
        let (picked, left_out) = self.picked_for(task);
        let mut hint = super::toolcall::hint_for(&picked);
        if !hint.is_empty() {
            hint.push_str(&super::toolpick::omitted_note(left_out));
        }
        hint
    }

    /// Structured definitions for native tool-use: the same merged surface
    /// [`Self::hint`] describes in prose, with each tool's real JSON Schema.
    ///
    /// Both must stay in step, because the PROVIDER decides which of the two a
    /// given run uses — a tool present in one and not the other is a tool that
    /// appears and disappears depending on which model is serving.
    fn specs(&self) -> Vec<crew_hive::tools::ToolSpec> {
        toolselect::specs_of(self.catalog())
    }

    /// The same selection [`Self::hint_for`] makes, in the native shape. The two must agree:
    /// the provider decides which path runs, and a tool in one and not the other is a tool that
    /// appears and disappears depending on which model is serving.
    fn specs_for(&self, task: &str) -> Vec<crew_hive::tools::ToolSpec> {
        toolselect::specs_of(self.picked_for(task).0)
    }

    /// The native path's one line of prose about tools: how many are off the wire, and the
    /// door to them. `None` below the budget, so a prompt with every tool listed is unchanged.
    fn note_for(&self, task: &str) -> Option<String> {
        toolselect::native_note(self.picked_for(task).1)
    }

    /// A `sys:run` whose command exited non-zero (`runfit::failed`).
    fn failed(&self, server: &str, tool: &str, output: &str) -> bool {
        self.sys && server == "sys" && tool == "run" && super::runfit::failed(output)
    }

    /// A read by the tier table the approval gate uses, so the loops may answer a repeat of it
    /// from the result already in the prompt (`crew_hive::tools::seen`). Except diagnostics:
    /// the language server publishes them on its own clock, a check can finish while the
    /// first pass is still under way, and asking again is how an agent waits for the rest.
    ///
    /// Nor the checklist or the decisions note (reads that touch only the task: a repeat is a
    /// new write, in the order sent), nor `sys:logs`/`sys:kill`: output changes between asks.
    fn repeatable(&self, server: &str, tool: &str) -> bool {
        self.tier_for(server, tool) == super::tier::Tier::Read
            && !matches!(
                (server, tool),
                ("lsp", "diagnostics") | ("sys", "todo" | "logs" | "kill" | "decide")
            )
    }

    fn take_spent(&self) -> crew_hive::Spent {
        self.explored.take()
    }

    /// The picture a `sys:read_file` of an image returned (`sysimage`).
    fn attachments(
        &self,
        server: &str,
        tool: &str,
        args: &str,
        output: &str,
    ) -> Vec<crew_hive::provider::Image> {
        match self.sys && (server, tool) == ("sys", "read_file") {
            true => super::sysimage::attach(args, output),
            false => Vec::new(),
        }
    }

    /// The task's checklist, while the `sys` surface that writes it is on.
    fn checklist(&self) -> Option<&crew_hive::tools::todo::Checklist> {
        self.sys.then_some(self.todo.as_ref())
    }

    /// The user's Stop hooks (`hookstop`), read afresh like the tool hooks: none, no check.
    fn stop(&self, answer: &str, held: bool) -> crew_hive::tools::StopCheck {
        let hooks = self.hooks.as_ref().map(hooks::Source::load);
        hooks.map_or(crew_hive::tools::StopCheck::End, |h| h.stop(answer, held))
    }

    /// Every tool call in the running broker passes through here — `sys` and MCP alike — which
    /// is why the gate is installed at this one point rather than in each tool.
    ///
    /// For a person at a pane, what the gate does is the mode they chose with Shift+Tab (see
    /// `ApprovalMode`): in the default, everything runs, as it always has.
    fn call(&self, server: &str, tool: &str, args: &str) -> Result<String, String> {
        use super::approval::Decision;
        // Not one byte of the tree changes before the task's snapshot exists.
        self.ckpt.wait();
        let name = format!("{server}:{tool}");
        let tier = self.tier_for(server, tool);
        let now = super::ledger::now_ms();
        // The few commands even auto-approve asks about, and why (`danger`).
        let danger = sessionask::danger(&name, args);
        let mut kept = None;
        let policy = super::approval::Policy {
            mode: super::approval::mode(),
            risky: danger.is_some(),
            ..self.policy
        };
        let decision = self.gate.lock().unwrap_or_else(|e| e.into_inner()).decide(
            &name,
            tier,
            &self.requester,
            policy,
            now,
        );

        let rec = |decision: &str, note: &str| {
            super::ledger::Record::decided(&name, tier, &self.requester, decision, note)
        };
        match decision {
            Decision::Deny(why) => {
                self.note(rec("deny", &why).with_outcome("denied"));
                return Err(why);
            }
            // The person at the pane asked to be asked: the question goes to them and this call
            // waits for the answer. Anyone else has nothing that can carry it yet, so it is a
            // refusal said out loud rather than a silent wait.
            Decision::Ask { id, reply_to } => {
                kept = match self.ask(&id, &name, args, danger) {
                    Ok(kept) => kept,
                    Err(why) => {
                        let why = why.unwrap_or_else(|| {
                            format!("{name} needs approval from {reply_to} and no channel can ask yet (approval {id})")
                        });
                        self.note(rec("ask", &why).with_outcome("denied"));
                        return Err(why);
                    }
                };
                self.note(rec("ask", "approved at the pane").with_outcome("granted"));
            }
            Decision::Allow => {}
        }
        // The user's hooks have the last word before a call the gate let through, so a pre
        // hook only ever sees calls about to run, and every one it allows meets its post hook.
        let hooks = self.hooks.as_ref().map(hooks::Source::load);
        if let Some(why) = hooks.as_ref().and_then(|h| h.pre(&name, args).err()) {
            self.note(rec("hook", &why).with_outcome("denied"));
            return Err(why);
        }

        let out = if server == "sys" && tool == "find_tools" {
            // Answered HERE rather than in `systools`, because the thing being searched is the
            // session's own catalog and nothing below this point has it. It is the door that
            // makes retrieval safe: a tool the picker left out is one question away — and it
            // answers with the `sys` surface OFF too, because it searches a list crew already
            // holds rather than touching the machine (see `toolselect::select`).
            Ok(super::toolpick::search(
                &self.catalog(),
                &toolselect::search_query(args),
                super::toolpick::BUDGET,
            ))
        } else if server == "sys" && tool == "explore" && self.sys {
            // Kept here: it needs this task's stop flag and bills the turn that asked.
            super::sysexplore::run(args, &self.cancel, &self.explored, self.hooks.clone())
        } else if server == "sys" && tool == "todo" && self.sys {
            // Kept here rather than in `systools`: the list is the task's, and this surface is.
            self.todo.write(args)
        } else if server == "sys" && tool == "decide" && self.sys {
            super::decide::tool::call(&self.decisions, args)
        } else if server == "sys" && tool == "know" && self.sys {
            super::recall::known::know::tool::call(&self.recall, args)
        } else if server == "sys" && self.sys && super::sysbgtools::NAMES.contains(&tool) {
            // The task's own processes, so the surface that owns them answers.
            super::sysbgtools::call(&self.bg, tool, args, &self.cancel)
        } else if server == "sys" && self.sys {
            let out = self
                .reads
                .check(tool, args)
                .and_then(|n| super::readset::told(self.run_sys(&kept, tool, args), n));
            if out.is_ok() {
                self.warm.wrote(tool, args);
                self.reads.saw(tool, args);
            }
            out.map(|t| super::editdiag::append(t, &self.diag, tool, args))
        } else if server == "lsp" {
            self.lsp
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .call(tool, args)
        } else if self.integration(server).is_some() {
            self.call_integration(server, tool, args)
        } else {
            let mcp = self.mcp.lock();
            mcp.unwrap_or_else(|e| e.into_inner())
                .call_as(server, tool, args, tier.is_read())
        };
        // Reads are not recorded: they change nothing, and burying the handful of actions that
        // did change something under thousands of file listings makes the ledger unreadable,
        // which is the same as not having one.
        if tier != super::tier::Tier::Read {
            let (outcome, note) = match &out {
                Ok(t) if self.failed(server, tool, t) => ("failed", t.lines().next().unwrap_or("")),
                Ok(_) => ("ran", ""),
                Err(e) => ("failed", e.as_str()),
            };
            self.note(rec("allow", note).with_outcome(outcome));
        }
        match hooks {
            Some(h) => out.map(|t| h.post(&name, args, t)),
            None => out,
        }
    }
}

#[path = "hooks.rs"]
pub(crate) mod hooks;
#[path = "sessionask.rs"]
mod sessionask;
#[path = "toolchoice.rs"]
pub(crate) mod toolchoice;
#[path = "toolmemo.rs"]
pub(crate) mod toolmemo;
#[path = "toolselect.rs"]
mod toolselect;

#[cfg(test)]
#[path = "sessiontest.rs"]
pub(crate) mod sessiontest;

#[cfg(test)]
#[path = "session_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "sessionimage_tests.rs"]
mod image_tests;

#[cfg(test)]
#[path = "sessiontodo_tests.rs"]
mod todo_tests;
