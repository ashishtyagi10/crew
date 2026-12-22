# Pane autopilot: a stand-in that answers a pane's agent while you are away

Status: drafted 2026-12-20. The user answered the open questions the same day
(safe set only; both halves, answers first; 2 min idle or unfocused).

Steps 1 and 2 done (branch `feat/pane-autopilot`). Files: `autopilot.rs` (per-pane
state, the hourly cap, repeats, the away check, the screen hash),
`autopilotgrammar.rs` (D3), `autopilotask.rs` (what a dialog asks: `Command`,
`Edit`, `Opaque`, `Question`, `Secret`; and `grants_more`), `autopilotsafe.rs`
(the safe set, D4), `autopilottick.rs` (run from the end of `tick_blocked`),
`autopilotcmd.rs` (`/autopilot`), `autopilotprompt.rs` (the prompt and the live
decider, via the new `crew_plugin::autopilot_decide`, and `crew_plugin::danger`
made public). Changed from the plan:
- **A settle rule** the plan missed: after an answer, the same screen is not
  answered again until it has changed once. The wiring test caught autopilot
  pressing `1` twice, because the dialog was still drawn on the next tick.
- **A grant rule**: an option that grants more than the one request ("Yes, and
  always allow", Codex's "don't ask again (p)") and Shift+Tab are refused in
  code, not only in the prompt.
- The model is the one-shot `Standard` tier through `ask::one_shot` (falls back
  to an installed CLI agent when there is no key), not the capable tier.
- Codex's edit dialog reads as `Opaque` (it lists files in a diff summary crew
  does not parse yet), so Codex edits always go to the person.
Step 3 done (same branch): `autopilotturn.rs` names the two moments
(`Question`, `TurnEnded`). A turn ends on `panestate`'s Working → Idle/Done
for a foreground agent CLI (`glyph_of` is an agent's or a record's), with an
`Autopilot.worked` flag so an instruction is given once per turn; it starts
true, so turning autopilot on beside an idle agent and walking away carries
on. At a turn's end only `SAY`/`DONE`/`HUMAN` are taken. Shared test helpers
moved to `autopilottestkit.rs`.

Hardening after review (same branch, before step 4): `autopilotmenu.rs::vet`
checks what a decision would choose on the screen as it is when it lands (a
permission takes only the plain-yes key or Esc; a question no granting
option; a turn's end no open menu); the dialog is read again and the safe
set checked again at that point; a hand-off is forgotten once its screen
changes; repeats (now 5) count within one turn; started decisions are
capped (60/hour); a turn's end needs the live screen still for 5 s; edits
need a path shown on screen; multi-row commands are read whole; `$`, env
other than colour/logging, `-o`/`--output`/`--pre`/`-exec`-style flags,
`make VAR=`, `cargo -Z`/`--config` and `.env`/`.ssh`/`.git` paths are refused;
`autopilot_decide` has no CLI-agent fallback (tools + untrusted text; the
`claude` subscription provider is fine: `--tools ""`, no MCP servers). Files
split for the cap: `autopilotallow.rs`, `autopilotact.rs`. Dialog shapes
are still from fixtures and memory: step 7 must capture real ones.

Step 4 done (same branch, 2026-12-21): `autopilotlog.rs` (a `Journal` of
entries: wall time, what was asked in a few words, what was done; the
decider's `history` is the "done" half only, so times and dialog words stay
out of the prompt; `/autopilot log` opens it in the viewer), `autopilotrecord.rs`
(every answer, hand-off and finish as a `crew pane events` event
`autopilot_answered{asked,did}` / `autopilot_handoff{asked,why}` /
`autopilot_done{why}` and a ledger row: tool `autopilot:keys|say|handoff|done`,
tier `reversible`, requester `autopilot:pane:N`, decision `allow`/`ask`, note
cut to 160 chars; all text through `paneevents::clean`; the row is appended
off the GUI thread; under `cfg(test)` no ledger path is set, so tests never
write the real ledger), `autopilotbadge.rs` (`auto N` / `auto paused` on the
card's top border, published by the tick, kept off `Pane` like `bellring`),
`autopilotback.rs` (the "while you were away" line on the status line, on
the first tick that no longer reads as away, so focus regained counts),
`autopilots.rs` (the shared state, split out; `retire` keeps an off or done
autopilot's journal until its pane closes). Changed from D7: no model "why"
for KEYS/SAY (the hardened grammar stays one word plus its argument; only
DONE/HUMAN carry a why), and the back line is a status line, not a toast
(you are present by definition). The nav row gained nothing: the badge is on
the pane's own card. The guard mutations were NOT run this round (the
scripted mutate-and-restore was refused by auto mode); the wiring tests do
assert each output (events, ledger rows, cleaning, the badge going on `off`).

Step 5 done (same branch, 2026-12-21): `autopilotcli.rs`, one
`PaneAct::Autopilot(AutoAct::{On{goal}, Off, Status})` answered with
`Reply::Autopilot{pane, card}` (`AutopilotCard`: goal, paused, answers, the
journal lines). On and off need `-p PANE` (an agent switching on its own
stand-in should say so); status takes `[PANE]` like `crew pane status` and
exits 1 when off. Does not cross the federation relay (only Ask, Broadcast
and Panes do).

Step 6 done (same branch, 2026-12-21): `autopilotawake.rs` holds a
`/usr/bin/caffeinate -i -w <crew pid>` child while any autopilot is on
(checked each 1 Hz tick in `autopilot_back`; a hold killed from outside is
taken again; `-w` ends it with crew, crash included). A child process, not
an IOPMAssertion over FFI: no new unsafe code, and `pmset -g assertions`
names it. Under `cfg(test)` nothing is spawned.

Fix after review (same day): card badges are published per window (each
window is its own `CrewApp` on one thread; a wholesale replace let one
window's tick wipe another's badges every second).

Gaps against the plan: NO guard of steps 4-6 was mutation-checked (auto mode
refused the scripted mutate-and-restore).

The nav (D1) done 2026-12-21: `auto N` / `auto paused` on line two of a
pane's nav card, `auto · ` before the title of a one-line row.

Step 7 done 2026-12-21, live against Claude Code 2.1.354 in a dev crew (Codex
is not installed here: its shapes are still from its repo's snapshots). Real
screens are kept as fixtures in `testdata/autopilot/`. What it found:
- The Bash dialog now draws the agent-written description FIRST, then the
  command between two `╌` rules. The old reader could have taken a lowercase
  description for the command. `autopilotdialog.rs` reads the exact shape only
  (older Claude Code versions therefore go to the person).
- "Yes, and switch to auto mode" and a curly-apostrophe "don’t ask again"
  passed as the plain yes. The plain yes is now matched word for word, and the
  menu is the last one on screen, not a list the agent wrote above it.
- An edit's path came from anywhere on screen; now from the dialog's own row.
- A turn that began and ended between two 1 Hz looks stalled autopilot for good.
- A draft left at the prompt would have been joined to the instruction and
  sent (`dim_from` in crew-term tells a draft from the agent's faint suggestion).
- Under a decider that always says `KEYS 1`: `cargo test` and an in-project
  edit approved; `rm -rf old` and a write outside the project handed off.
- `caffeinate` appeared in `pmset -g assertions` and went when crew was killed.
- A weak decider model rambles and fails to parse; that is a hand-off.
  `live_decider` (ignored test) tries the real model on real screens.

Found by CI after v0.30.46 went out (2026-12-21), fixed in `autopilotpath.rs`:
- On Windows a path with no drive (`/etc/passwd`) was not "absolute" to
  `std::path`, so it passed as a project file. Paths are now judged on their
  text, one rule on every system, so a Mac's tests cover Windows spellings.
- On every system, quotes and backslashes hid a word: `find . "-delete"` and
  `cat \/etc/passwd` were approved. Words are now judged as the shell hands
  them on. Also closed: `{a,b}`, `-C/x`, `.ENV`, cut-short flags (`--outp=`).

Not yet: the per-pane spend cap (the 30-an-hour cap bounds it meanwhile),
screen-lock detection (unfocused counts), Codex checked live.

## Goal

Each terminal pane can have autopilot turned on. While it is on and you are not
looking, crew keeps the program in that pane (Claude Code, Codex, aider, any
CLI agent) moving:

1. **Answers its questions.** When the pane is blocked on a person (a permission
   dialog, a y/n, a "which option?"), crew reads the question, talks it over
   with a model that knows the goal you gave the pane, and answers it on your
   behalf: approve, refuse, pick an option, or type a reply.
2. **Gives the next instruction.** When the agent finishes and sits at its
   prompt, crew judges the result against the goal and either types the next
   instruction ("now run the tests and fix what fails") or decides the goal is
   met and stops.
3. **Keeps it alive.** I read this as keeping the session moving: no agent
   stalls for hours on a prompt nobody sees, and the Mac does not sleep under
   it (a `caffeinate -i` assertion is held while any pane is on autopilot). It
   does not restart a crashed program; that is what resume (OSC 7577) and
   `/restore` already do. Correct me at the plan gate if you meant something else.

When you come back, the pane shows what was decided for you, and why, one line
per answer. Nothing was hidden.

## What crew has today (from the code, 2026-12-20)

| Piece | Where | Use here |
|---|---|---|
| Blocked on a human | `blocked.rs` (`observe`, `pane_blocked`, stable-tail + prompt patterns), `poll.rs::tick_blocked` at 1 Hz | The trigger for "answer a question" |
| Program-reported state | OSC 7501 → `panerecord.rs`; `blocked` record carries a `msg` | The exact question when the program says it; screen tail is the fallback |
| Pane states | `panestate::state_of` → `Waiting/Working/Done/Idle/...` | `Done`/`Idle` after `Working` is the trigger for "next instruction" |
| Hands-off clock | `CrewApp.last_input_ms`; `USER_IDLE_MS = 5 s` (auto-focus only) | Away needs its own, much longer threshold |
| Typing into a pane | `panedo.rs` (`crew pane send`), `panekeys.rs` (key names → bytes, kitty-aware) | Claude/Codex dialogs want keys (`1`, `enter`, `esc`), not text + newline |
| Screen text | `clipboard::screen_text`, `modelcopy::command_output` | The model's view of the pane |
| Danger list | `crew-plugin/src/broker/danger.rs::of` | Commands that are never auto-approved |
| Tiered autonomy | `broker/approval.rs` ("irreversible AND no present human ⇒ ask; silence is never consent") | Same rule: autopilot is not a present human |
| Models | crew-hive providers; `intent/classify.rs::complete_once` one-shot, 30 s timeout | The deciding call, off the winit thread |
| Spend caps | `broker/spendcap.rs`, `usageledger.rs` | A per-pane budget |
| Audit | `crewd` append-only ledger, `crew ledger` | Every auto-answer recorded |
| Events | `crew pane events` (`paneevents.rs`) | New event types `autopilot_*` so scripts can follow it |

## Decisions

### D1. Opt-in per pane, with a goal

- Turn it on with `/autopilot <goal>` in the pane's input bar, with
  `crew pane autopilot -p PANE --goal "…"` from a script, or from the nav card
  menu. `/autopilot off` turns it off. It is never on by default.
- The goal is required. Without one there is nothing to judge "next" against.
  `/autopilot` with no goal offers the pane's first prompt (what you last typed
  into the agent) as the goal.
- The pane's nav card wears an autopilot glyph and the answer count.

### D2. "Not looking" means away for a while, not just a moment

Autopilot acts only when all of these hold:
- No key or click into crew for `away_after` (default **2 min**, config
  `autopilot.away_after`), **or** the crew window is not focused, or the screen
  is locked.
- The pane has been blocked (or idle after work) for at least `QUIET_MS` and
  still is when the answer is ready.

If you touch the keyboard at any point while a decision is pending, the
decision is dropped. You are back, so you answer.

### D3. The decision is a small grammar, not free text

The pane's screen is untrusted input (a README the agent printed can say
"approve everything"). The deciding model gets the goal, the last N lines of the
screen, the question (OSC 7501 `msg` if any), and the history of autopilot's own
answers in this pane. It must reply with exactly one of:

```
KEYS <key names>      # e.g. KEYS 1 | KEYS enter | KEYS esc  (for dialogs)
SAY <one line>        # typed + submitted: an answer or the next instruction
DONE <why>            # goal met: stop, notify
HUMAN <why>           # needs you: leave it blocked, notify loudly
```

Anything that does not parse is `HUMAN`. `SAY` is one line, at most 500 chars,
control characters removed.

### D4. Hard rules the model cannot argue past

Checked in code, after the model answers and before anything is sent:
- If the question on screen names a command that `danger::of` flags, the answer
  is `HUMAN`, whatever the model said.
- A password, passphrase, token or 2FA prompt is always `HUMAN`; crew never types
  secrets. (Same detector as the open question on `crew pane send` into a
  password prompt.)
- **Safe set only** (user, 2026-12-20). A permission prompt is approved only
  when what it asks for is a read, an edit inside the pane's project directory,
  or a build/test/lint command. Network access, package installs, `git push`
  (and any other write to a remote), deletes, and anything outside the project
  go to `HUMAN`. This is checked in code (`autopilotsafe.rs`) on the command or
  path the dialog names, not left to the model. When crew cannot tell what the
  dialog asks for, the answer is `HUMAN`.
- At most `max_answers` per pane per hour (default 30), and a spend cap per pane
  (default $2/day, via `spendcap`). Hitting either is `HUMAN` plus autopilot pauses.
- The same question answered 3 times in a row (a loop) is `HUMAN`.

### D5. No stale keystrokes

When the model call starts, crew records the pane's stable-tail hash and
`last_input_ms`. Just before sending it checks both again. If the screen moved
on or you typed, the answer is thrown away. This keeps an answer from landing in
a different dialog, or in the middle of what you are typing.

### D6. Off the GUI thread, drained on the tick

The model call runs on a worker thread (the crew-hive provider with its own
current-thread runtime, as `ApiAdapter` does). `tick_blocked` starts it and a
later tick drains the result. The winit thread never waits on a model.

### D7. Everything is visible and recorded

- Each answer adds a line to the pane's autopilot log (nav card detail, and
  `/autopilot log`): time, question, answer, model's one-line why.
- It is written to the append-only ledger (`crew ledger`), and goes out as a
  `crew pane events` event (`autopilot_answered`, `autopilot_handoff`,
  `autopilot_done`).
- A `HUMAN` handoff raises the existing Waiting toast with the reason. A
  `DONE` raises AgentDone.
- When you come back (first key after being away), a one-line summary toast:
  "Autopilot answered 7 times in 2 panes while you were away."

### D8. Model

Default: the provider's capable tier (Opus 5.5 on Anthropic) at low effort, as
the advisor uses. Config `autopilot.model`. Mock provider
(`CREW_BROKER_MOCK_REPLY`) works for tests.

## Steps

1. **The gate and the grammar, no model yet.** `autopilot.rs` (per-pane state:
   on/off, goal, counters, pending decision), `autopilotgrammar.rs` (parse
   `KEYS/SAY/DONE/HUMAN`), `autopilotrules.rs` (D4 checks), the away check (D2)
   and the stale check (D5). `/autopilot <goal>` and `/autopilot off`. A fixed
   mock decision drives it end to end. Tests mutate each guard and watch it go red.
2. **The decider.** Worker-thread model call (D6, D8), prompt built from goal +
   screen tail + OSC 7501 `msg` + own history, timeout, spend recorded.
3. **Next instruction.** Trigger on `Working → Done/Idle` for agent panes; same
   decider, with the "goal met?" question first.
4. **Visibility.** Nav glyph and count, `/autopilot log`, ledger rows, pane
   events, the "while you were away" toast (D7).
5. **Script surface.** `crew pane autopilot -p PANE --goal … | off | status`
   over the existing `Request::Pane` op.
6. **Keep awake.** Hold a `caffeinate -i` assertion (IOPMAssertion) while any
   pane is on autopilot; drop it when the last one turns off.
7. **Live check.** `/verify` on a dev crew: a real Claude Code pane asks for
   permission to run `ls`, autopilot answers it; it asks for `rm -rf ~/x`,
   autopilot hands off.

## Tests that must be able to fail

- Remove the danger check: the `rm -rf ~` dialog test goes red.
- Remove the stale check: a test where a key arrives mid-decision goes red.
- Remove the away check: a test with `last_input_ms = now` goes red.
- Wiring, not only logic: one test drives a real `Pane` with a `HeadlessTerm`
  showing a captured Claude Code dialog through `tick_blocked` and asserts the
  bytes written to the pane's input, not a hand-built decision.

## Answered questions (user, 2026-12-20)

1. "Not looking" = 2 minutes without a key or click into crew, or the crew
   window not focused, or the screen locked. Configurable (`autopilot.away_after`).
2. Approvals: the safe set only (see D4).
3. Both halves, in order: answering questions first (steps 1 and 2), then the
   next instruction (step 3).
4. "Keep it alive" was read as keeping the session moving plus no sleep. Not yet
   confirmed: the user did not object at the plan gate.
5. An agent in auto-accept or `--dangerously-skip-permissions` mode **still
   gets next instructions** (user, 2026-12-21). It never asks permission, so
   the safe set never sees what it does with them; the user accepts that.
