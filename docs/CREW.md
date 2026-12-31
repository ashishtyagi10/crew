# Crew

A from-scratch, native **GPU terminal** written in Rust — an AI-oriented terminal
where everything renders in the terminal as tiles (no overlays). Crew is the
successor to this repo's original terminal file-manager project; the `crew-*`
crates under `crates/` make up the product.

## Architecture

- **Rendering** — `winit` + `wgpu` + `glyphon`/`cosmic-text`. Every cell is drawn
  on the GPU; panes have SDF rounded borders. Programmer ligatures (`=>`, `!=`)
  come from the face's own `liga`/`calt`, each spanning exactly its cells;
  `font_ligatures = false` turns them off. The rendering model has four
  invariants: the **cell box is fixed** at `(0.6, 1.25) × font size`, rounded to
  whole physical pixels and independent of the font family (every glyph advance
  — bold and wide CJK/emoji runs included — snaps to a whole number of cells
  via cosmic-text's `monospace_width`, so switching fonts never moves a pane, a
  border, or a column; that snap is to the *nearest* multiple, so a glyph whose
  face disagrees with the grid — a narrow symbol from a fallback face, a
  full-width character under 1.5 cells wide — is measured once and pulled onto
  its column count with letter-spacing, and a face whose metrics come back
  non-finite at all is dropped from the font database and the line re-shaped);
  **colours convert to linear once** at the GPU boundary
  (`crew_render::color`) because the surface is sRGB; **unchanged panes reuse
  last frame's shaped text** (content signatures in `scenecache`); and all cell
  placement is **display-width aware** (`chatwidth` — emoji/CJK advance two
  columns everywhere, and everything a wide cell wears — its background, the
  underline family, the block cursor — is drawn across both of them). Scripts
  that join their letters (Devanagari and the other Indic scripts, Thai, Lao,
  Myanmar, Khmer) are the one exception to the snap: a cell carries the
  combining marks after its character (`CellView::marks`), a run of such
  cells is left blank in the snapped buffer, and `scriptrun`/`scriptplace`
  shape each word whole at its natural advance and lay a phrase's words
  together on the row's baseline, so `भारत` is one word and the grid, the
  cursor and the selection stay where the widths put them. A pane can also
  hand over pictures (`crew_render::Picture`), which the renderer draws as
  textures at the display's resolution (`images`), over the cells'
  backgrounds and under their text; the mail reader's pictures go this way.
- **Terminal model** — `alacritty_terminal` + `portable-pty` (`crates/crew-term`).
- **In-pane UI** — `ratatui` widgets are laid out into a `Buffer` and converted to
  GPU cells (the settings form, command palette, and help overlay use this).
- **Crates** — `crew-app` (window, panes, input), `crew-render` (GPU), `crew-term`
  (PTY + grid), `crew-plugin` (chat/agent plugins + the `/smith` relay broker),
  `crew-theme` (the palette presets + their contracts — see
  [Themes](#themes)), `crew-hive` (the swarm orchestration engine — see
  [Swarm orchestration](#swarm-orchestration-crew-hive) below).
- **Diagram** — see [ARCHITECTURE.md](ARCHITECTURE.md) for the full app + engine
  diagram.

Hard rules: every `.rs` file stays ≤200 lines; `cargo clippy --workspace
--all-targets` is warning-free.

## Build & run

```sh
cargo run --release -p crew-app
```

## CLI modes

Crew runs as a GUI by default; these command-line modes offer headless operation or setup:

- `crew --list-fonts` — print the list of installed monospace fonts that Crew can use
- `crew --self-update` — fetch and install the latest release binary (headless alternative to the in-app updater)
- `crew install-app` — create or refresh the OS app menu entry (macOS ~/Applications, Spotlight, Windows Start menu, Linux applications menu)
- `crew install-app --remove` — remove the OS app menu entry
- `crew panes` — list the running instance's addressable panes (for inter-pane ask)
- `crew pane ls|send|keys|capture|run|wait|events|status|resume|focus|label|close` — drive a pane from a script or an agent (see "Driving panes"; `crew pane --help`)
- `crew status STATE [MSG]` — tell the terminal you run in what your program is doing (see "When a program says something itself")
- `crew skill show` — print the guide crew gives agents in its panes: the `crew pane` recipes, etiquette, and which pane you are in
- `crew skill setup|status|remove` — install that guide as Claude Code's `crew-panes` skill, with crew's hooks in its settings.json (`--project` for this repo's `.claude/`, `--dry-run` to see the change)
- `crew todo [list|add|done|undone]` — the /todo list from any shell or agent pane (see /todo)
- `crew ask <id|label> "<question>"` — ask the agent in another pane (see below)
- `crew ask --all|--any "<question>"` — broadcast to every pane (see below)
- `crew ask <pane>@<instance> "<question>"` — ask a pane in another crew instance
- `crew exec [--yes] [--timeout SECS] "<prompt>"` — one headless agent run in the current directory (also reads the prompt from stdin); see "Headless: `crew exec`"
- `crew instances` — list crew instances running on this host (federation)
- `crew federate` — show federation status (on/off, bind/port) and how to enable it

## Driving panes: `crew pane`

A script, or an agent in one pane, can type into another pane and read it back:

- `crew pane ls [--json]` — the panes, as `crew panes` lists them, with each
  one's state: `working`, `waiting` (on you), `done`, `failed`, `exited` or
  `idle`, the same word its nav card shows; its tab, numbered as the nav numbers
  them; and the last command's exit code, when the shell (or a `run`) said one
- `crew pane send [-p PANE] [--submit] [TEXT…]` — type TEXT (stdin when there is
  none). The bytes go in raw; `--submit` sends them as one paste (bracketed when
  the program asked for that) followed by Enter, so a multi-line prompt reaches
  an agent CLI whole instead of being submitted line by line
- `crew pane keys [-p PANE] KEY…` — press keys: `ctrl+c`, `enter`, `esc`, `up`,
  `shift+tab`, `alt+b`, `f5`, `pgup`, or one character. Each sends what pressing
  it would, in the program's current modes (application cursor keys, the kitty
  keyboard protocol). A name crew does not know types nothing
- `crew pane capture [PANE] [--scrollback|--last-command] [--unwrap] [--trim]
  [--lines N] [--json]` — print the live screen (even when you have scrolled up),
  the whole scrollback (the newest 50 000 lines; `--json`'s `dropped` counts the
  rest), or the last command's output (needs shell integration). It reads in
  place: the pane never scrolls under you. Lines come right-trimmed, as the
  rows are drawn; `--unwrap` joins a line the pane wrapped back into one (the
  last command's output always is). `--trim` also drops blank lines at the start
  and the end. A crew older than this command ignores `--unwrap`

- `crew pane run [-p PANE] [--label L] [--tab|--hidden] [--focus] [--cwd DIR]
  [--close] [--shell none] [--wait [--for DUR]] [--json] [--] CMD…` — open a pane
  running CMD and print its id (`pane:N`). It opens in PANE's tab (`--here`, the
  default; `--tab`: a new tab; `--hidden`: minimized to the nav) and starts in the directory you ran it
  from. The keyboard stays where it was unless `--focus`. CMD's words reach it as
  written, never parsed by a shell. When CMD ends the pane drops into your shell;
  `--close` closes it instead. `--shell none` runs CMD with no wrapper shell
  (always so on Windows, where the pane closes when CMD ends)
- `crew pane wait PANE [--for DUR] [--json]` — wait for a `run` pane's command to
  end and exit with its code. It still answers after the pane has closed. `--for`
  (`30s`, `5m`, `2h`) gives up with exit 124. `run --wait` is both in one
- `crew pane events [-p PANE] [--all] [--json]` — print what happens to panes, one
  line each, until Ctrl+C (or until the reader goes away, so `| head -1` works).
  Without `-p` it follows every pane. A line reads `pane:3 command_finished
  cmd=cargo code=1`; with `--json` it is `{"seq":N,"ms":T,"pane":"pane:3",
  "type":"command_finished",…}`. The types: `pane_opened` / `pane_closed`
  (`label`, `kind`), `command_started` (`cmd`), `command_finished` (`cmd`,
  `code`), `run_finished` (`code`, a `run` pane's command ended),
  `state_changed` (`from`, `to`, the words `ls` shows), `status_changed`
  (`id`, `state`, `kind`, `app`, `msg`) / `status_removed` (`id`),
  `title_changed`, `cwd_changed`, `bell`, `notify` (`title`, `body`),
  `autopilot_answered` / `autopilot_handoff` / `autopilot_done` (see
  Autopilot), and with `--all` also `focus_changed`. Text is stripped of control characters and cut
  at 2 KiB. Crew keeps the last 1024 events; a reader that falls further behind
  is told on stderr how many it missed. It polls, so it holds no connection open
- `crew pane status [PANE] [--json]` — what the pane's programs said about
  themselves (OSC 7501, see "When a program says something itself"): one line
  per record, `id` (`-` for the root), `state`, then `kind`, `progress`, `app`
  (inherited from the parent record when the report named none) and `msg`, each
  only when said. Nothing printed means no program has said anything
- `crew pane resume [PANE] [--json]` — what the pane's programs asked to be
  started again as after a restart (OSC 7577, signed with the pane's
  `OSC7577_TOKEN`): one line per record, the owner pid, `live` or `exited`
  (`file` for a `claude` found through `resume.claude_files`, below),
  the folder (`-` when the program named none), then the command, each word
  quoted for `sh` when it has to be. A record is kept only for a process that
  is the pane's first process or below it and runs as your user; it goes about
  2 s after that process exits, and with the pane when the pane closes. Two
  more columns say what the trust rules make of each request: `trusted` or the
  reason it would not run (Rex's names: `no_rule`, `program_differs`,
  `wrapped`, `dir_not_allowed`, `flag_not_listed`, `flag_value`,
  `word_excepted`, `launch_unreadable`, or `resume_off`), then the command that
  would run (`-` when none). That command is rebuilt from the rule: the
  program, the words of the report the rule matched, then the flags the
  program was started with that the rule keeps, read from the OS, never from
  the report. `--json` adds `rule`, `trusted`, `untrusted_reason` and `run`.
  Nothing re-runs them yet (`/restore` will)
- `crew pane focus PANE` — bring PANE forward and give it the keyboard: its
  window is raised, its tab comes on, a pane minimized to the nav comes back.
  PANE must be named; it is never `$CREW_PANE` or the focused pane by default
- `crew pane label -p PANE TEXT…` / `--clear` — set or take off the label that
  addresses PANE (the one `run --label` sets). A pane's `/name` still titles it
  and comes first in `ls`. A label spelled like an address (`pane:3`, `p0`,
  `w1p0`), with control characters, or over 64 characters is refused
- `crew pane close PANE…` — close the named panes. Every PANE is found before any
  closes, so `close p0 p1` closes the first two; one PANE that names nothing
  closes none (exit 3). There is no busy confirm, unlike Cmd+W, but a viewer
  with unsaved edits refuses the whole close (exit 1)
- `crew pane --help` (or `-h` after any verb) prints all of this. After `--`, or
  after `run`'s CMD, `--help` belongs to the command

PANE is `pane:N`, a name or label, or `p0` / `w1p0`. A name that more than one pane
answers to is refused, with the ids that would work. Without `-p` the pane is
`$CREW_PANE` (the pane the command runs in), else the focused one; with
`--instance ID`, which reaches another crew, `$CREW_PANE` is not used.

Exit codes: 0 done, 1 the act failed (not a terminal pane, no last command), 2 a
bad command line, 3 no such pane or more than one, 4 crew not running or older
than this command. `wait` and `run --wait` exit with the command's own code
instead (modulo 256), or 1 when it ended without reporting one (killed, or its
pane closed first). The code comes from a report crew's wrapper prints with a
secret only it knows, so output that imitates a shell's "command done" mark
cannot fake it. None of these cross the federation relay.

**`crew skill show`** prints a short guide to all of this for an agent
running in a pane: where it is (`$CREW_PANE`), recipes (run tests beside
you and read the result, a hidden dev server, reading another pane, typing
into a REPL, `crew status`), and etiquette (close only what you opened,
never take the focus). It ends with the pane it ran in. The guide is built
into crew, so an update changes it without reinstalling anything.

**`crew skill setup`** teaches Claude Code about it. It writes
`~/.claude/skills/crew-panes/SKILL.md` (under `$CLAUDE_CONFIG_DIR` if set),
a stub that says to run `crew skill show`, and adds one hook group per event
(`SessionStart`, `SessionEnd`) to `settings.json`, each running
`crew hook claude <event>`.
Every other setting keeps its value and key order, and `crew skill remove`
gives back the same values in the same order. The file is written in Claude
Code's own two-space layout, and an empty `hooks` table or event list that
was there before setup is gone after remove. `--project` uses the current repo's
`.claude/` instead, `--dry-run` prints the change without writing it, and a
`crew-panes` skill crew didn't write is reported `foreign` and left alone
unless you pass `--force`. `crew skill status` says `current`, `outdated`,
`missing` or `foreign` for each part. Nothing is installed unless you run
setup. Claude Code reads hooks when a session starts, and asks before it
runs them in a folder you haven't trusted; crew never edits trust settings.

**`crew hook claude <event>`** is what those hooks run. Outside a crew pane
(`$CREW_PANE` unset) it does nothing. Inside one:

- On `SessionStart` it tells Claude which pane it is in and points it at
  `crew skill show`. It also signs an OSC 7577 resume report,
  `claude --resume <session>` in the session's folder, for the nearest
  `claude` process above the hook. `/clear` starts a new session, and the
  report follows it.
- On `SessionEnd` after `/exit` or a logout it clears that report. A pane
  closing or crew quitting sends Claude a hangup, which Claude reports as
  `other`, so the session is still there for `/restore`.

Claude Code runs hooks with no terminal, so the hook can't write the
sequence to `/dev/tty`. It hands crew the sequence over `$CREW_SOCKET`
instead, and the pane checks it exactly as it checks one a program writes:
the pane's token, the time, and an owner inside the pane. The hook always
exits 0 and prints nothing but that first line. Working, waiting and done
need no hook: Claude Code reports them itself with OSC 7501.

## Headless: `crew exec`

`crew exec "fix the typo in README"` (or `echo "…" | crew exec`, or `crew exec -`) runs one
agent smith task with no window, like `claude -p` or `codex exec`, so crew works from scripts,
CI and cron. The final answer goes to **stdout** and progress (tool lines, status) to
**stderr**, so `crew exec "…" > out.txt` captures only the answer. stderr ends with what the task
did: the files it changed, those crew's own repair pass changed, and how the project's own check went if it has one (a check that
fails at the end, after crew's one pass at it, makes the exit code 4). Outside a git repository there is no such list and no check. A run
that `--timeout` stopped says what it left changed, and runs no check.

No human is there to approve anything: an approval the run asks for is refused, unless you pass
`--yes` (alias `--allow-edits`), which allows them. `--timeout SECS` gives up after that many
seconds (exit 1), so a cron job never hangs on a stuck provider; there is no limit by default.
The run honours your `task_budget_usd` spend cap, as a pane's broker does.

A prompt that needs no agent is answered at once: a command (`crew exec /diff`, `/doctor`,
`/help`) prints its words on stdout (not `/model <name>`, which may sign in: use the pane), and `#always use pnpm` keeps the note. A command crew does
not have, or one that did nothing (`/diff` outside a git repository), exits 1 with the reason on
stderr. A prompt that starts with `!` is a shell command, which asks nobody, so without `--yes` it is refused
(exit 3): the prompt may come from a file. A markdown prompt that starts with `# Title` is a task; only a single `#` line is a note.

When several agents answer and nobody merges what they said (every agent takes a crack at it, or
a swarm whose closing call failed), stdout holds every part, each under a `## name` heading; one
part alone is printed as it is. An agent of the first kind that got no answer is left out, and
stderr says why.

| exit | meaning |
| --- | --- |
| 0 | the task finished ok |
| 1 | the task failed, was stopped or errored (neither a refused API call nor what the agent had said before one is printed as the answer; stderr has it), ended with no answer (every model hitting its token limit before a word is none), lost a part of it (a worker failed or was cut short, and no closing answer says so; stderr has what finished), timed out, was a command crew does not have or could not carry out, or the broker died |
| 2 | usage error (no prompt) |
| 3 | the run needed an approval that was refused, or the prompt is a `!` shell command (re-run with `--yes`) |
| 4 | the task finished and its answer is on stdout, but the project's own check fails. The check runs only after a task that changed files. If it failed before the task too, the code is still 4: crew does not know whose failure it is, so a script that expects one accepts 4. A check that did not finish (its limit is 120 s, `CREW_SYS_TIMEOUT_MS` raises it) does not count; `CREW_CHECK=0` runs none |

## Autopilot: answering a pane's agent while you are away

`/autopilot <goal>` turns autopilot on for the focused terminal pane;
`/autopilot off` turns it off, `/autopilot log` shows what it did, and a bare `/autopilot` says where it stands
(goal, answers this hour, the last thing it did). It is never on by default.

While it is on and you are away (no key, click or scroll into crew for
2 minutes, or the crew window not focused), and the pane's agent is blocked
on a question (the same detection that badges a waiting pane), crew reads
the question off the screen and answers it for you:

- **It approves only the safe set**, checked in code before any model is
  asked: reads, edits to files inside the pane's project, and build, test
  and lint commands (`cargo test`, `npm test`, `git status`, `rg`, …).
  Network access, installs, `git push`, deletes, `sudo`, anything outside
  the project, and any dialog crew cannot read go to you instead, with a
  "needs you" notification saying why.
- **It never types a password**, passphrase or one-time code, and never picks
  an option that grants more than the one request ("Yes, and always allow",
  "don't ask again", Shift+Tab's auto-accept). At a permission dialog the
  only answers it takes are the plain "Yes" (one key) and Esc; everything
  is checked again on the screen as it is just before the key goes in.
- **It reads conservatively.** A command over several rows is checked whole;
  an edit is approved only when the screen shows where the file is (a bare
  `.zshrc` could be `~/.zshrc`); Codex's edit list is not read yet. A
  dialog it cannot read for sure goes to you. Commands that expand `$…`,
  set environment beyond colour and logging, write by redirect or `-o`, or
  touch `.env`, `.ssh`, `.git` or an agent's own settings (`.claude`,
  `.codex`, `.mcp.json`) go to you too. So do dialogs taller than the pane.
- **It never sends your draft.** If text you typed sits unsent at the
  agent's prompt, autopilot leaves the pane to you rather than add to it.
- **The model's answer is one of four words**: `KEYS` (press keys, such as
  `1` or `esc`), `SAY` (type one line and press Enter), `DONE` (the goal is
  met; autopilot turns itself off) or `HUMAN` (leave it for you). Anything
  else is `HUMAN`. The pane's screen is given to it as data, not instructions.
- **It gives the next instruction** when the agent finishes a turn and sits
  at its prompt, its screen still for 5 seconds and not scrolled back,
  with no option menu open (Claude Code, Codex, Gemini, or any program that reports
  its state over OSC 7501; never a shell or an editor): the model judges
  the turn against your goal and types the next step, or says `DONE` and
  turns autopilot off. One instruction per turn: the agent has to work
  before it gets another. Whatever the agent then asks permission for comes
  back through the same safe-set check, so an agent in a mode that never
  asks (auto-accept, `--dangerously-skip-permissions`) is not held by it: it
  still gets its next instructions, and runs them unchecked.
- **No stale keys**: if you press a key, or the screen changes, while a
  decision is being made, the answer is thrown away.
- **Bounded**: at most 30 answers and 60 model calls per pane per hour
  (then it pauses), and the same question five times in a row within one
  turn is handed to you as a loop. A question it handed to you is decided
  afresh if it comes back after the screen has moved on.
- **What leaves the machine**: the pane's last 60 rows go to the AI
  provider with each decision: an API model, or your signed-in `claude` run
  with its tools and MCP servers off. Nothing that decides can run anything.

**What it did is never hidden.** The pane's card wears `auto N` on its top
border while autopilot is on (N answers since it was turned on), or
`auto paused` in the bell colour once it stopped for a reason; its nav card
says the same, so a minimized pane or one in another tab does too (a one-line
nav row leads with `auto`). `/autopilot
log` opens the pane's journal in the viewer: each line is the time, what the
pane asked, and what autopilot did or why it left it for you; the journal
stays readable after `off` or `DONE`, until the pane closes. Every answer,
hand-off and finish is also a `crew pane events` event (`autopilot_answered`
with `asked` and `did`, `autopilot_handoff` with `asked` and `why`,
`autopilot_done` with `why`) and a ledger row (`crew ledger`, `/tools`):
tool `autopilot:keys`, `autopilot:say`, `autopilot:handoff` or
`autopilot:done`, requester `autopilot:pane:N`. When you come back to
answers, the status line says how many, in how many panes.

From a script: `crew pane autopilot -p PANE GOAL…` turns it on,
`crew pane autopilot -p PANE --off` turns it off (both need the pane named
with `-p`, never `$CREW_PANE` by default), and `crew pane autopilot [PANE]
[--json]` prints where it stands and its journal, exiting 1 when it is off.
It grants nothing `crew pane keys` does not already.

While any pane has autopilot on, crew holds `caffeinate -i` (macOS) so the
Mac does not idle-sleep under it; the display still sleeps and the screen
still locks. The hold ends when the last autopilot goes off, and with crew.

The decision runs on the discovered provider (the one the input bar's `?`
uses); `CREW_AUTOPILOT_MOCK=<reply>` answers with a fixed reply instead.

## Inter-pane ask

An agent working in one pane can query an agent in another pane of the same
running Crew — visibly, in-session, with a wait governed by whether the target
is actually generating a reply rather than a fixed timeout.

- **Discover**: `crew panes` prints a roster — each pane's position `p<N>`, its
  lasting `pane:<N>` uid, its `/name` label, kind (terminal / swarm), the
  foreground agent (e.g. `claude`), its directory, and whether it's busy.
  Address a pane by uid (`pane:12`), label, or position (`p2`), first match
  wins in that order; a label that matches only when case is ignored still
  works. Prefer the uid in scripts: a position shifts when an earlier pane
  closes, and the uid never does (it lasts until crew quits).
- **Ask**: `crew ask schema "which API version does the client target?"`. Crew
  injects the question into the `schema` pane's live session (you see it land),
  the agent there answers on a line beginning with `CREW-ANS-<id>:`, and the
  answer prints back to `crew ask`'s stdout:

  ```
  ANSWERED: v2 — see api/v2/client.rs
  ```

- **Smart wait**: Crew keeps waiting while the target genuinely produces output,
  and returns `NO_ANSWER <reason>` (idle / stalled / unreachable) once it stops —
  so the asking agent never hangs and can fall back to another approach. Exit
  code: 0 answered, 2 no-answer or `FAILED`, 3 unreachable/no crew running, 4
  crew hung up without a reply (it quit, hit its 300 s cap, or is older than the
  `crew` you typed: update it and `/restart`). A crew that cannot serve a request says
  so by name (`FAILED: this crew does not know …`) instead of going silent.

- **Broadcast** (v2): ask *every* pane at once instead of naming one.
  - `crew ask --all "what's blocking you?"` — fan the question into every other terminal pane, wait for all responses, and print an aggregated result (each pane's answer or the reason it remained silent).
  - `crew ask --any "who has the staging DB URL?"` — similar to `--all`, but only the first valid response is returned, and the rest are ignored. This is useful for queries where any single response is sufficient.

  ```
  [schema] ANSWERED: v2 — see api/v2/client.rs
  [tests]  no answer (idle)
  ```

  Exit code: 0 if anyone answered, 2 if panes were reached but none answered,
  3 if no pane was eligible. Broadcast reuses the same visible-injection and
  smart-wait engine per pane — it only widens *who* is asked.

- **Federation** (v3): reach an agent in *another* crew instance — same host or
  across the network — reusing the identical engine end to end.
  - **Same host:** run a named instance `CREW_INSTANCE=alpha crew` (each gets its
    own socket; unnamed is the default; `crew instances` lists them), then
    `crew ask schema@alpha "which API version?"`. The `@alpha` picks that
    instance's socket; the `schema` pane is resolved by *that* crew exactly like
    a local ask.
  - **Across hosts (opt-in):** the operator of the host you want to reach turns
    federation ON by starting crew with a shared token —
    `CREW_FEDERATE_TOKEN=<secret> crew` — which binds a relay
    (`CREW_FEDERATE_BIND`/`CREW_FEDERATE_PORT`, default `0.0.0.0:7733`). Nothing
    binds without a token, so a host is never reachable it didn't choose to be.
    Then, with the same token in your environment,
    `crew ask schema@crew://their-host/alpha "…"` dials the relay, which — after
    checking the token — bridges your request to that host's `alpha` instance and
    relays the reply back. Same visible injection, smart wait, and verdicts;
    only *who* you can reach widened.
  - **Security:** the relay carries the shared token and JSON envelope in the
    clear — run it over a trusted network or an SSH/WireGuard tunnel, or behind a
    TLS-terminating proxy. It is opt-in and token-gated by design; it never
    discovers or reaches a host that hasn't turned it on. It carries only
    `crew ask` and `crew panes`: anything else, even with the right token, is
    answered `unreachable` and never reaches the local crew. (Per-host invites,
    token rotation, and built-in TLS are roadmap.)

The engine (envelope, sentinel protocol, verdict, liveness) is identical across
local, broadcast, and federated asks — see `docs/vision/sentinel-network.md`.

## Panes

Panes auto-tile into a near-square grid. Each pane has a **title bar** (top row)
showing its index, the program-set title (often the cwd), and right-aligned
status glyphs:

| Glyph | Meaning |
|-------|---------|
| `⇡N`  | viewing scrollback, N lines back from the live bottom |
| `╶ name` | which command's output the top of the window is inside (while scrolled back) |
| `●`   | new output in an unfocused pane |
| `!`   | the program rang the bell |
| `»`   | receiving broadcast (synchronized) input |

The focused pane has a near-white border and a bright block cursor; unfocused
panes are grey with a dim cursor.

### Pictures in a terminal pane

A program can put an **image** on a pane. Crew speaks the terminal graphics
protocol (kitty's `APC G` form — what `kitten icat`, `matplotlib`'s kitty
backend, `timg`, `chafa` and most 2026 tooling write), so a plot, a diagram or
a screenshot arrives as part of the output rather than as a path you have to go
and open.

* **Where the cursor was.** The escape sequence is split *out* of the byte
  stream before the parser sees it, so the bytes ahead of a picture land first
  and it goes where the program left the cursor — not where the read happened
  to end.
* **It belongs to the text it arrived in.** The anchor is an absolute buffer
  line, so the picture scrolls with the output, off the top of the pane and
  back again when you scroll up. It is clipped to the pane on the way past.
* **Nothing decodes on the frame thread.** A screenshot arrives inside a read;
  decoding one where the frames are built would freeze every pane in the grid,
  agents included. Each picture goes to a worker and lands a frame or two
  later, and the wait for it is the only reason crew repaints while it waits.
* **It is drawn, not spelled.** Same paint layer the charts and the `/view`
  image rung use: small rectangles under the text, about three samples per
  cell, runs of one colour merged into one quad.
* **Programs ask before they send** (`a=q`), and crew answers — `OK` for the
  formats it can draw (PNG and raw RGB/RGBA, transmitted directly or as a
  file), `ENOTSUPPORTED` for the rest, so a producer can fall back instead of
  writing a picture into a void.
* `a=d` takes the pictures back; the last 32 in a pane are kept.
* **iTerm2's spelling is read too** — `OSC 1337 ; File=inline=1:<base64>`,
  which is what `imgcat` and a good deal of scripting writes. `width=`/
  `height=` are cells bare and pixels with `px`; `inline=0` (the default in
  the protocol) means *download this file*, which a terminal has no business
  doing because a program said so, and crew does not. The four OSC sequences
  crew already listens for — the cwd report, notifications, progress and the
  shell marks — reach the parser untouched: nothing is taken out of the stream
  until the prefix says it is a picture.
* **Sixel is read too** — `DCS P1;P2;P3 q … ST`, as `img2sixel`, `chafa`,
  `lsix` and yazi write it. A DCS is only taken for sixel once its header is
  digits, `;` and `q`: XTGETTCAP, tmux passthrough and the rest reach the
  parser untouched, and an escape that is not the terminator aborts the picture,
  as CAN and SUB do (after Ctrl-C during `cat x.six`, the shell's first escape —
  a coloured prompt, bracketed paste — ends it and reaches the parser). The size
  comes from the raster attributes (`"Pan;Pad;Ph;Pv`, believed only as far as the
  data reaches) or a scan of the data, before the worker decodes
  it; unset pixels are transparent. The cursor ends on the picture's last row at
  its starting column (foot's rule, sixel scrolling on). DA1 answers
  `?62;4;22c` and XTSMGRAPHICS reports 256 colour registers. Not done: DECSDM
  (mode 80), mode 8452, the geometry query (`? 2 ; 1 ; 0 S`), pixel aspect
  (`Pan;Pad`, P1) and P2 = 0 background fill.

**Reach anything on the pane with one letter (`Cmd+E`).** A terminal's output
is full of things you want to *do something with* — the URL a server printed,
the file a compiler named, the hash a commit came back as — and the only ways
to get at them were the mouse and the scrollback search, both of which ask you
to leave the keyboard for something already on the screen. `Cmd+E` labels every
URL, file reference and hash on the focused pane with a letter: pressing it
**copies**, pressing its **capital opens** (a URL in the browser, a file in the
viewer, a hash to the clipboard since it has nowhere to go). The pane's own
text leans toward the page while the labels are up, so the tags are what the
eye lands on. Labels come off the home row and are handed out from the BOTTOM
of the pane up — the last thing a program printed is what you almost always
want, and it gets the cheapest key. Esc ends the mode, and so does any letter
that starts no label: a mode that sits there swallowing keys is worse than no
mode. A pane with nothing to reach says so instead of opening.

**A window is a whole canvas (`Cmd+N`).** Crew is a grid of panes in a window;
`Cmd+N` opens **another one** — its own grid, its own focus, its own zoom, its
own input bar and nav, in the same process. Panes belong to the window they
were opened in and go on running while you work in the other. **Closing a
window closes that window**; closing the last one quits, and Cmd+Q still takes
the app — with the confirmation counting the panes in *every* window, because
that is what is at stake. A session remembers which window each pane was in
and `/restore` brings the windows back. The config is one thing about you
rather than about a window, so changing the font, the theme or any setting in
one reaches the other immediately.
A second window costs a **surface**, not a second GPU: the wgpu instance,
adapter, device and queue are built once on the first window and every window
after it gets a swapchain and nothing else. One thing is deliberately not
per-window yet: the inter-pane `crew ask` socket is served by the launch
window, so `crew ask` addresses its panes.

**The caret leaves a wake.** A cursor in a cell grid teleports: it is in one
cell on one frame and another on the next, with nothing on the page saying the
two were the same thing. So the focused pane's caret drags a short streak
behind it — sliced quads in the cursor's own colour, brightest against the
caret and thinning away behind it, gone in about a tenth of a second. Nothing
is drawn *later* than the program asked for: the cursor itself is exactly where
it is on the very first frame, and the wake is a trace of the move that already
happened. A jump too far to bar across (a full-screen redraw) leaves a mark on
the cell the caret *left* instead. Only the focused pane has one, so a
background program stepping its own cursor never asks crew for a frame, and at
`/motion off` there is no wake at all.

**Busy indicator.** While a pane is doing background work — a swarm planning or
running with live tasks, or an agent chat awaiting a reply — an **indeterminate
progress sweep** glides back and forth along its bottom border. It animates only
while the pane is actually busy (idle Crew never repaints), so the motion costs
nothing once the work finishes.

**Capacity & visibility.** Crew displays up to **6 panes as full tiles** in the
auto-tiling grid. Additional panes are demoted to a **minimized thumbnail strip**
along the bottom of the content area, each showing the pane's **number** and
title, an activity marker on the left, **the line the pane is currently
showing** across the middle, and — on the right — **how many lines arrived
while it was down there**, ordered least-recently-active first. The strip is
where a pane goes when you have not touched it for a while, which is exactly
where "what did I miss?" is loudest; the marker alone could only ever answer
"something". The line is the pane's own bottom-most written row, tidied to one
row (runs of a TUI's column padding closed up, control bytes dropped); a chat
pane waiting on an agent names the agent and the tool it is in instead. **A
pane crew draws itself answers from its own state** (`paneglance`): the todo
list says `4 open items · 1 overdue`, a viewer says `line 3 of 210`, Far says
the folder and how much is in it, `/disk` its root and total, `/usage` the
week's spend, `/dash` the machine, and a swarm `3 of 5 done`. Each is a number
the pane's own header already works out. A settings form still says nothing —
the form IS its state, and its legend already says so. A thumbnail with no room for both a marker and a count
keeps the marker, which is the one that says the pane is alive, and one with
fewer than six columns left in the middle leaves the middle empty rather than
drawing a syllable and an ellipsis. The focused pane is protected
from demotion. To restore a minimized pane to the full grid, click its thumbnail,
click its entry in the left nav's PANES list, or use **Cmd+1 … 9** to jump to it.

**Colours that read on the page they land on.** Six roles were constants
chosen by eye on a dark theme and never measured against a light one: the
terminal cursor, a URL in terminal output, the selection wash, the two
load-average warning colours and the network sparkline. On the light themes
they read at 1.4–2.4 contrast — the *focused* cursor was four times fainter
than the unfocused ones, so the pane you were typing in had the faintest cursor
on the canvas, and the warning amber was effectively invisible.

Each keeps its **hue** — a link is blue, a warning amber, an alarm red, and
those meanings are not the palette's to take — and gives up its **lightness**,
walking away from the page until it clears WCAG's floor (4.5 for anything read,
3.0 for a mark only seen). A colour that already clears comes back untouched,
so the dark themes are pixel-identical. A contract test measures all nine
palettes at once.

**Spatial navigation.** **Cmd+←↑→↓** focuses the card that lies that way on
the grid, chosen from the same rects the mouse hit-tests against — so keyboard
focus and the pointer can never disagree about where a tile is. Pane cycling
(**Cmd+[** / **Cmd+]**) steps in *index* order, which a tiled grid does not
follow: with four panes, pane 2 sits below pane 1, not beside it. Add
**Shift** and the focused pane travels with the gesture, swapping with the
neighbour in that direction. Neither wraps at the grid's edge — a wrap in a
spatial gesture reads as the whole canvas jumping. Zoomed, where there is no
geometry to navigate, Cmd+Arrow falls back to stepping through the panes.

**Pointer feedback.** The `–` and `×` on a card's border light under the
cursor — `–` in the accent, `×` in the bell colour, so the control that
ends a running program says so before it is clicked. A hovered left-nav PANES
row lifts its ink to full contrast rather than washing a background behind it:
the page's contrast budget is spent on the theme's own wash, so hover buys its
emphasis with ink. Both repaint only when the target changes, so sweeping the
pointer across the canvas costs one frame per thing it crosses.

**Minimize to nav.** Every full tile carries a **`–` button** on its top
border. Clicking it hides the pane into the left nav: the pane keeps running
(its process is untouched) but leaves the grid, focus moves to the nearest
visible pane, and its nav row gains a right-aligned **`+`** — on the collapsed
rail too, in its one mark column, under a raised attention mark. A
row's markers — the dot slot, the `+`, the unread count — are placed from
the right edge inward with a column of air between them, and a title cut to
fit keeps that air too, rather than running into its own marker.
Click the row — or focus the pane any other way (Cmd+1 … 9) — and it
restores to the grid; focusing a hidden pane always un-hides it. Hidden panes
are skipped by pane cycling and never receive bare input-bar text.

**Attention markers.** A pane you're not looking at — hidden in the nav,
demoted to the thumbnail strip, or just unfocused — flags for you when it
needs input or finished work: the terminal **bell** (Claude Code rings it on
permission prompts when its bell is enabled) raises `!`, a **watched output
pattern** (`notify_patterns` — add prompts like `"Do you want"` to catch
agents that don't ring) raises `⚑`, and a foreground **command finishing**
after `notify_min_secs` raises `✓`. The marker takes over the row's
activity-dot slot in the bell colour and tints the title, blinks for ~4
seconds — redraws are only driven while it blinks, so an ignored marker costs
nothing — then holds steady until the pane is focused, which clears it (the
same rule the activity dot follows). Thumbnail cards in the minimized strip
show the same marker.

**A command that failed says so.** When the shell reports an exit status (see
OSC 133 above), a command that finished non-zero raises a `failed` card in the
bell colour naming the status — `✗ cargo test (2m14) — exit 101 failed in
crew` — where a successful one raises a quiet `done`. It is the same event and
the same switch (**Settings → NOTIFICATIONS → Agent done**): a failure *is* a
command finishing, and splitting the preference in two would ask you to say
twice that you want to hear about commands finishing. What differs is how
loudly it is drawn, because "it is done" and "it went wrong" are not the same
news and only one of them is worth getting up for. A pane you were not looking
at raises `✗` as its attention marker rather than `✓`.

**An agent's turn finishing says so too.** When an agent pane's turn ends —
agent smith answered, a swarm finished — after at least the same threshold
(`notify_min_secs`) and while you were in another pane or another app, it
raises the same `done` card (`✓ turn (1m15) finished in agent smith`) and the pane's
`✓` marker, on the same switch. And when crew is not the app in front at all,
any news that wants you back — done, failed, waiting for you, or a program
asking — bounces the Dock icon once. A finish (done or failed) also posts a
system banner then — `cargo — failed (exit 101) · 42s`, titled with the pane's
name — through Notification Center on a Mac (`osascript`) or `notify-send` on
Linux; Windows gets none. The banner names the program, never its arguments,
and a click on it cannot pick the pane. **Settings → NOTIFICATIONS → Notify:
banner** (`notify_os`, on by default) turns it off; it needs the switches above.

**Toast cards.** The same events also step onto the canvas as cards at the
top-right of the content area, each holding one line (`done`, `failed`, `bell`,
`waiting`, `exited`, `match`, `due`, `error` — the last two and `failed` /
`waiting` / `exited` border in the bell colour). They are not decoration you have to catch
in time:

- **Rest the pointer on the stack and it holds** — every card in it, until the
  pointer leaves. Auto-hiding content that cannot be paused is unreadable to
  anyone who reads slowly or looks up a moment late (WCAG *Pause, Stop,
  Hide*). The whole stack holds rather than just the card under the cursor:
  expiring its neighbours would slide the stack up and move the card out from
  under the pointer.
- **Click a card to go where it points.** A toast raised by a pane focuses
  that pane — restoring it out of the nav if it was minimized. A card that
  names no pane is simply dismissed. Either way the card leaves.
- **The same thing said twice is one card that says `×2`.** A repeat counts up
  on the card's legend and restarts its life *where it is* — promoting it to
  the bottom of the stack would slide every other card, and the pointer may be
  resting on one. It matters most for the case it was written for: a watched
  pattern that matches every line of output used to push a card per match and,
  at four cards, evict every other notification crew had to do it. The count
  survives the hover rewrite (`waiting ×4 → open`), since the reason you are
  hovering may well be that it happened four times.

Hovering says so: the stroke lights in the accent and the legend reads
`waiting → open`, or `note ✕` for a card with nowhere to go. The pane is
remembered by name and resolved when clicked, so a card outliving its pane
says so rather than opening whatever now sits at that index; an `exited` card
deliberately offers nothing, since that pane is already gone.

## Keyboard shortcuts

Press **`/keys`** in the input bar for this list in-app: the bindings above,
then a section for **every pane kind that answers to keys of its own** — an
agent pane, the file viewer, a `/far` file panel, the `/todo` list,
`/settings`, a document window and the `/disk` map. Most of those keys used to be written down
here in the manual and nowhere a user could find them without reading the manual: the viewer's whole
set, the panel's function-key row, and six of the todo list's eight actions.
A test reads each pane's own key map and holds the overlay to it, the same way
the overlay and this page are held to each other — so a new pane kind is one
row in a table rather than a rediscovery two releases later. It scrolls — arrows
and page keys walk it, Home/End jump its ends — so the list is never cut off by
the window it is drawn in, and **typing filters it**: forty-odd bindings is a
document, and the fastest way through a document is to say what you are looking
for. Both halves of a row are searched (the chord as well as the words), a
section heading survives only while something under it does, and a search that
matches nothing says so rather than emptying the panel. What you typed is shown
where the version normally sits. **Esc** closes it (so does any key that is not
a letter, a space or Backspace), and the filter is forgotten on the way out.

**On Windows and Linux** the Cmd chords in the table below are pressed with
**Alt**, and no shortcut takes more than one modifier plus one key — see
[Windows and Linux keys](#windows-and-linux-keys) after the table. `/keys` and
the command palette write each chord the way that machine presses it.

| Action | Keys |
|--------|------|
| Next / previous pane in this tab | **Ctrl+Tab** / **Ctrl+Shift+Tab** (also **Cmd+]** / **Cmd+[**, which skip minimized panes) |
| Jump to pane N | **Cmd+1 … 9** |
| Jump to next active pane | **Cmd+A** |
| Jump to next pane waiting on you | **Cmd+.** |
| Previous / next tab | **Cmd+{** / **Cmd+}** (Cmd+Shift+[ / ]) |
| Jump to tab N | **Cmd+Opt+1 … 9** (Ctrl+1 … 9 on Windows and Linux) |
| Send the focused pane to another tab | **Cmd+Shift+M** (fills in `/tab move `) |
| Focus the pane that way on the grid | **Cmd+←↑→↓** |
| Swap the focused pane with that neighbour | **Cmd+Shift+←↑→↓** |
| Next / previous screen: the grid, then each zoomed pane (inbox, far, …) | **Cmd+Opt+←→** |
| Scroll a terminal to the previous / next command you ran in it | **Cmd+Opt+↑↓** |
| Focus the input bar | **Cmd+I** |
| Recall a line you typed before | **↑** / **↓** — filtered by what is already in the bar; the top border says `hist 2/5 · git` |
| Find: in a chat transcript or a terminal's scrollback (a find bar on the pane), or `/find` in the bar | **Cmd+F** |
| New tab with a shell | **Cmd+T** |
| New shell pane in this tab | **Cmd+D** |
| Settings | **Cmd+,** |
| Open agent smith | **Cmd+O** (same as `/smith`) |
| A command failed: open agent smith with its command and output typed in (never sent) — or click the red mark on the pane's left border | **Cmd+;** (Alt+; on Windows and Linux) |
| Copy a command's output — the last one, or the one Cmd+Opt+↑/↓ jumped to; needs shell integration (OSC 133) | **Cmd+Shift+C** (Alt+' on Windows and Linux) |
| Copy mode on a terminal — a keyboard caret in the grid: h/j/k/l and the arrows, w/b/e words, 0/^/$ in the line, g/G top and bottom of the scrollback, Ctrl+U/Ctrl+D half a page, H/M/L screen top, middle and bottom; v selects characters, V lines, Ctrl+V a block; y copies and leaves, Esc or q leaves without copying. Every key is the mode's, none reaches the program; the pane's last row says `COPY` | **Cmd+Shift+X** (Alt+\ on Windows and Linux; on a layout where `\` needs AltGr, such as German, Alt+\ won't fire) |
| Accept the ghost text, or fill the highlighted palette row | **Tab** / **→** (in the input bar) |
| Toggle the nav | **Cmd+G** |
| Go to file — `/view`, its picker matching every file under the folder, the files viewed last first | **Cmd+P** |
| Explorer from the keyboard — ↑/↓ (j/k) move, →/Enter open a folder, Space/→ preview a file and Enter open it to edit, or open "… N more" in Far, ← close or go up, Home/End, type a name's first letters to jump to it (the same letter again: the next one; shown in the rule, gone after a second), Esc gives the keys back (off a Mac, Alt+X) | **Cmd+Shift+E** |
| The nav's Inbox or Far list from the keyboard — ↑/↓ (j/k) move a cursor bar, Home/End, Enter opens the thread or folder as a click does, Delete (Fn+Backspace on a Mac; not its key repeat) forgets the Far folder (as its row's hover `×` does), Esc gives the keys back | `/nav inbox` / `/nav far` |
| These keys, on screen | **Cmd+/** (or `/keys`) — opens on the section for the pane you are in; type to filter, ↑↓ to scroll, Esc to close |
| Zoom the focused pane, or put a zoomed one on the grid | **Cmd+Z** (or double-click its top border) |
| Save the settings form | **Cmd+S** |
| Font bigger / smaller / reset | **Cmd+=** / **Cmd+-** / **Cmd+0** |
| Copy the selection (or the visible screen) / paste | **Cmd+C** / **Cmd+V** |
| Open URL / file / dir under cursor | **Cmd+Click** |
| Move the shell's cursor to a spot on the line you are typing (macOS; zsh shell marks) | **Option+Click** |
| Cycle themes (auto → dark → light → crt → glass → neon → classic → purple → prism → soft) | **Ctrl+Shift+L** |
| Toggle chat markdown preview ↔ raw source | **Ctrl+Shift+M** |
| Toggle the chat's compact transcript view | **Ctrl+O** (falls through to the terminal when the focused pane isn't a chat) |
| Reverse-search the chat composer's send history | **Ctrl+R** (again steps to the next older match) |
| Rewind to a message you sent (files + conversation; reverts your own edits to tracked files too, `undo #N` gets them back) | **Ctrl+B** on an empty, idle composer with nothing queued; ↑/↓ pick, Enter, Esc closes; **f** forks instead (below) |
| Find in the chat transcript | **Cmd+F** (or **Ctrl+F**; Enter/Ctrl+F step older, Up newer) |
| Complete the leading `@agent` name or slash construct | **Tab** |
| Insert a newline in a terminal | **Shift+Enter** (line feed, not submit) |
| Jump / delete a word in a terminal | **Option+←/→** / **Option+Backspace** |
| Meta (M-r, M-.; on a Mac also M-b, M-f, M-d) in a terminal | **Alt+key** (on a Mac: **Option+key** with Settings → **Option key is Meta**) |
| An accented letter (é, ñ, ü) in a terminal | the layout's dead key, then the letter (on a Mac: **Option+e** then **e**, while Option is not Meta) |
| Japanese, Chinese or Korean in a terminal or the input bar | your Mac input source as usual: the text being composed shows underlined at the cursor, and the candidate list opens beside it |
| Close pane / maximize window | **Cmd+W** / **Cmd+M** |
| Reopen the pane you just closed | **Cmd+Shift+T** (or `/reopen`) |
| Clear focused pane scrollback | **Cmd+K** (or `/clear`) |
| Scroll any pane | **Shift+PageUp** / **Shift+PageDown**, or mouse wheel |
| Scroll to top / bottom | **Shift+Home** / **Shift+End** |
| Quit | **Cmd+Q** — twice to confirm when panes are open, same as the window close button |
| Close pane | **Cmd+W** or the card × — twice within 2 s when the pane is running a program or an agent turn (`confirm_close` setting); idle panes close at once |

Click a pane to focus it (click the input bar to focus that).

**The mouse on a card.** Inside a pane, the click run is the one every terminal
has: once arms a drag-selection, **double-click selects the word** under the
cursor, **triple-click the whole line** — and each selection copies, the same
rule releasing a drag follows. A path stays one word, and a soft-wrapped
command comes back whole. A fourth click starts the run over rather than
latching the widest gesture. Hold the button after the double (triple) click
and drag: the selection grows by whole words (lines) either way. It works on
any pane kind: the transcript in an agent pane selects by word exactly as a
shell does. Two quick clicks in different places are two clicks.

**Shift+click** extends the selection to the click and copies it: from the last click
when nothing is selected, by whole words after a double click, by lines after a
triple. In a terminal, typing, a new width, or the program clearing that text forgets
where it began; a click the program took for itself is not one crew extends from.
In an agent's transcript what you selected stays on its text, through a scroll and new
replies, until you click again, that message goes, or the pane changes width or view
(compact, raw). A file, a diff or an answer open in the viewer does the same, until it is laid out
another way (a new width, `s`, `v`, `/blame`) or you start editing it. In any other pane (Far, the inbox) it holds while that text
stays where it was on screen: a scroll that moves it forgets it. A
click that extends does not open the fold it lands on, and an inbox keeps to one card. A click a
pane acts on (a button, a list row) does what it always does.
**Option+drag** (Alt+drag) in a terminal selects a rectangle: the columns between the press
and the pointer, on every row between them, from any corner. It is how one column of `ls -l` is copied.
In a program that takes the mouse, add Shift.
Shift+**drag** starts a new selection. A document being edited has a selection of its
own, below.
What you copy from a transcript is the message's text, not the way the pane laid it out: a line it
wrapped is one line again, and the margin, the `↪`, a code block's label and padding are
neither lit nor copied. A triple click takes the whole of a wrapped line.
The viewer keeps the same rule: line numbers, blame, a language server's marks and notes and the
`↪` stay behind, and a tab in code is a tab. A diff keeps its `+` and `-`. A double click *on* a line
number, a commit or a note still takes that word. A side-by-side diff (`v`) copies both columns as drawn.

**Dragging past the edge.** A drag that leaves its pane keeps selecting: the end
stays on the nearest character the pane has. In a terminal, hold it above the first
row or below the last and the scrollback scrolls under it, taking the lines along —
twenty rows a second at the edge, faster the further out — until the buffer ends
or you let go. The wheel carries a selection already begun along with
it, too. An agent's transcript does the same with the pointer over its header or its
composer, so a reply taller than the pane can be selected whole, and so does a file
or a diff open in the viewer. Other panes keep to what is on screen.

A terminal program that turns on mouse reporting (DECSET 1000, 1002 or
1003; SGR-encoded under 1006, legacy X10 otherwise) gets the click instead:
left, middle and right presses and their releases, with Alt and Ctrl bits,
at the cell under the pointer — so htop, mc, lazygit, tmux and vim's
`mouse=a` work by mouse. Moves follow where the program asked for them: a
drag with a button held under 1002, every move under 1003 (once per cell
crossed, so btop and k9s light what the pointer hovers), and the wheel carries
its Shift and Alt bits. Right-click pastes only where no program asked; a middle click there pastes the focused pane's selection (select in one pane, middle-click in another — the X11 habit), else the clipboard.
**Shift** keeps crew's own click: Shift+drag selects and copies as before.
Crew's own targets — the border buttons, the scroll gutter, the legend row,
a toast — still win.

On a card's **top border** — the legend row, which holds nothing to select —
the mouse does structural things instead. **Double-click** toggles zoom (where
the convention puts it: a window's title bar, not its contents). **Drag** picks
the card up: the card under the pointer lights in the accent, and releasing
swaps the two, the mouse equivalent of the **Cmd+Shift+←↑→↓** chord above.

**The scroll gutter.** While a pane is scrolled back, its right border is a
live gutter: press it to jump to that point in the buffer, drag it to cross the
whole scrollback in one gesture. At the live bottom there is no gutter — there
is nothing behind it to reach.

**Reading back.** A scrolled-back pane stands still while more arrives below, a
chat as a shell does: the line at the top of the window stays there through a
reply that streams and settles, or a block opened above it, and a find jump
stays on its match. `↓ N new` counts what landed; scrolling to the bottom, or sending, follows
the live end again.

**Cmd+wheel** (Ctrl+wheel off macOS) resizes the font, the same step
**Cmd+=** / **Cmd+-** takes.

**The pointer's shape.** The cursor says what the thing under it does before
anything is clicked: an I-beam over text a click would select, a hand over the
border buttons, the nav rows and the `+N` tile, an open hand over a card's
legend row (the handle it is carried by) that closes while one is in hand, and
a column-resize arrow on the left nav's edge.

**Typing hides the pointer.** A key that types (not a bare modifier, not a Cmd
chord — Ctrl off macOS) hides the pointer so it stops covering the text; moving
the mouse, a click, the wheel, leaving the window or switching apps shows it again.

**A password prompt turns on Secure Keyboard Entry (macOS).** While the focused
pane's program reads a line with echo off (`sudo`, `ssh`, `read -s`) and crew's
window has focus, crew holds macOS secure event input, so no other app's key
event tap can read what you type. It lets go once the prompt ends or crew loses
focus. A shell's own prompt never counts: its line editor turns line mode off. While
it holds, the pane's top border says `secure`, ahead of its status badges.

**Sections, and the activity bar.** The nav is laid out like VS Code's left
edge: a bar of icons down its left side, and beside it the section the bar has
open. A click on an icon moves the panes' side too, as VS Code's does: **System**
brings up `/dash`, **Activity** the activity log in a viewer, **Explorer** `/disk`'s
map of the working directory, **Inbox** the mail pane and **Far** the file manager
— the one already open if there is one, else a fresh one in a tab of its own — and
**Panes** goes back to the tab you were working in, on the tile you used last.
**Explorer**'s map is of the folder its tree shows. Once both sides already show a
section, its icon puts the panel away; `/nav <section>` and a restored section
switch the panel alone. **Panes** holds the tabs and the pane list; **System** the clock, dials,
load, host, net and git; **Activity** the glance cards with the LOG under them
(`/nav log` shows the LOG alone); **Explorer** is the working directory as a
tree — the focused pane's directory, or crew's own when that pane has none:
folders first, then files, `.git` and `.DS_Store` left out; a closed folder wears
`+` and an open one `−`. Click a folder to
open or close it (an open folder stays open by path, so walking between panes
and back finds the tree as you left it); click a file to open it in a viewer
pane, ready to type in (any text file; Esc to read, `i` or Enter to edit again). A folder of more than 2000 entries ends in
"… N more"; click it (or Enter on it) and that folder opens in Far, which lists them all.
A viewer opened any other way (Cmd+P, a link, `/view`)
opens the tree down to its file and marks it, scrolled into view once per file. The wheel
scrolls the tree. A folder is
re-read when its listing is more than two seconds old, so a file an agent just
wrote appears on its own; past 2000 entries a folder says how many it is not
showing. In a git repository the tree wears **git's marks**, as VS Code's
does: a changed file's name in its change's colour with a letter at the row's
end (**M** modified, **A** added, **U** untracked, **D** deleted, **!** in
conflict), and a folder holding changes tinted with a dot — read from the same
`git status` the nav already asks every few seconds, so it costs no extra git.
**More folders beside the pane's:** `/nav explorer add <path>` pins a folder to
the tree — a credentials or properties folder such as `~/.aws`, kept wherever it
lives — drawn as a root of its own under the focused pane's tree, opened, closed
and walked like it, and kept across restarts (`<config dir>/crew/explorer-roots`).
The pane's root still follows focus; pinned ones stay put. Give a file and its
folder is pinned and the file opens in the viewer. `~`, `$VAR` and relative paths
work, and the path completes, as `/view`'s do. A hovered
pinned root shows a `×` at its end that unpins it, as Delete does on it with the
tree holding the keys, or `/nav explorer remove <path>`. A pinned folder that is
the pane's own folder just now is drawn once; two roots of the same name each show
their parent folder after it, muted (its end, when it is too long to fit).
**Cmd+Shift+E** hands the tree the keyboard (see the keys table). The **gear**
at the bar's foot opens the settings.
The **Inbox** and **Far** sections list the newest unread threads and the
folders Far went to last; a click opens one there, and the wheel scrolls either
list when it is longer than the panel. `/nav inbox` and `/nav far` hand that
list the keyboard, as `/nav explorer` does the tree (see the keys table).
A hovered Far row shows a `×` at its end that forgets the folder; a folder no
longer on disk is drawn muted and struck through, and the folder the open Far
pane is in wears its `▸` in the accent.
Click an icon to open its section; click the open section's icon to put the
panel away, as VS Code does; any icon on a put-away nav opens it on that
section. `/nav panes`, `/nav system`, `/nav activity` and `/nav explorer` open
one by name. The bar carries what its sections cannot show while they are
closed: the Panes icon wears the loudest mark any pane has (an attention, a
spinner, an unread dot), the Activity icon how many things wait on you. The icons are
drawn, not typed — outline shapes in VS Code's manner, the width of the bar —
so they look the same with any font. The open section is one setting for the app, so every window shows it.

    ╭─ ‹ crew v0.30 ─────────────╮
    │    │─ PANES 3 ─────────────│
    │▎▦  │ ▸1 zsh                │
    │    │  2 far                │
    │ ◷  │  3 notes.md ●         │
    │    │                       │
    │ ↯ 2│                       │
    │    │                       │
    │ ❐  │                       │
    │    │                       │
    │ ⚙  │                       │
    │    │                       │
    ╰────┴───────────────────────╯

The panel keeps the width you drag it to; the bar stands beside it.

**The rail, and the chevron.** The nav starts COLLAPSED: seven columns holding
one row per pane — the focus caret, the pane's number, and the same mark its
full row would carry (a raised attention, then a spinner while it works, then
a dot for lines you have not read, in the same three colours). It is the
section people actually keep the nav open for, and it costs a fortieth of the
screen instead of a fifth.

The **chevron** on the card's top border opens it and puts it away: `›` on the
rail, `‹ crew v0.22.41` in front of the legend when the nav is open. It is the
first thing the legend says in both states, so the control never moves. Click
it; the choice persists. **Cmd+G** (or `/sidebar`) is still the other question
— whether there is a column at all.

A collapsed nav has no width to argue about, so its edge is not a handle and
the UPDATE and RESTART cards wait for it to be opened — neither has anywhere to
put a sentence at seven columns.

Collapsed, the rail is the activity bar: the section icons on top, a rule, the
pane numbers under it, and the gear on its last row.

**What the rail says besides the panes.** A pane list is three rows, so a rail
that held only one stood forty rows tall and said nothing on most of them. The
readings that survive five columns are drawn along the BOTTOM of the column:
the clock in full and the sky over your place, the three system readings as
drawn capsules in the gauges' own tier colours (`C`, `M`, `D` — the number is
what gives at this width; the shape and the colour are what you read), the two
net rates in a rail-sized unit, and what git has to say — `● N` changed or a
`✓`, with `↑↓` under it when the branch is not level.

    ╭─ › ─╮
    │▸1  ◓│
    │ 2  ●│
    │     │
    │     │
    │09:41│
    │☁12° │
    │     │
    │C ▰▰▱│
    │M ▰▰▱│
    │D ▰▰▰│
    │     │
    │↓1.2M│
    │↑4K  │
    │     │
    │● 9  │
    │↑1   │
    ╰─────╯

It is anchored to the bottom, not stacked under the pane list: a reading that
moves every time a pane opens is a reading you have to find again. A short
column gives up the sky first, then the rates, then git, then the meters — the
clock is what a rail with one row left still shows. Nothing is ever clipped
into a smaller-looking number: a count that will not fit whole tightens (`● 9`
to `●9`) and then says `●…` rather than draw its leading digits.

**Resizing the left nav.** Open it first, then drag its inner edge. The width was
a figure in the
Settings form and nowhere else; it is now also a handle, clamped to the same
160–320 px the form clamps to. The nav is chrome, not a pane, so the grid never
changes shape — it is handed a narrower content rect exactly as it is when the
window is resized. The width persists when you let go.

**What the nav does with the width.** Every row division in the column comes
from one `navlayout::layout` — the draw, the paint layer and both hit paths
read it, so a click can never land on a row the frame put something else on.
Inside that:

- The pane list is served first (a row scrolled off it is a pane you cannot
  click); the **LOG takes what is left**, two to twenty lines, and its rule
  says how much of the sixty-four-entry buffer is showing.
- **Prose ellipsizes** — host name, pane title, legend label, log line. **A row
  of values drops whole values**: `navtext::fit` takes the widest form that
  fits from a ladder each section writes longest-first, so a narrow nav shows
  two load averages, or the busier network direction, whole. A half-written
  number is not a smaller reading, it is a wrong one.
- The **CPU curve** and the **network twin** are scaled to their own rolling
  peaks, which is what lets an idle machine draw a shape at all — so each
  rule carries the ceiling it is drawn against, and LOAD's carries `1·5·15m`,
  naming exactly the averages that are on the row.
- The three **dials spread up to a cap and then centre**; past the cap they
  would stop reading as one answer in three parts. The two **network rates go
  to opposite ends of the row** once there is real room for it.
- LOG lines from the same minute **print their stamp once**, so the stamps read
  as a scale rather than a stack of identical `23:12`s.
- And below **23 columns the stamps go entirely**, because the clock is a value
  and the rail's rule is that values drop whole. Six fixed columns of `23:12`
  beside eight of message turned every line into `crew v0…`, `restored…`,
  `shell pr…` — a column of timestamps next to a column of nothing. The docked
  nav (27 columns by default) keeps its clock; the collapsed rail spends the
  six on words, and the app bar's clock is two cards up.

**SYSTEM reads as three instrument dials.** Each is a needle on a fixed 240°
scale — eight o'clock round to four — with the reading in the open bottom of
its own face and its name under it. A dial says a load the way a clock says a
time: by *position* against marks you already know, so half is half without
reading the number, and the ticks the needle has passed light in the band's
colour so length says it too. Below the width three faces need, the section
still falls back to labelled bars. The **dashboard draws the same three at
twice the size** — it has the rows the nav does not — and a face with the room
for it carries a finer scale: a tick every twentieth marked at each quarter,
rather than every tenth marked at nothing/half/full.

Two things underneath it are worth knowing. The shapes are drawn as **signed
distance fields** rather than inside/outside tests, so a twenty-pixel arc gets
a continuous coverage ramp instead of a ten-step staircase and a tick thinner
than a canvas pixel comes out dim rather than missing — and the section
rasterizes at **one canvas pixel per device pixel** rather than the chart
canvas's default of one per two, which is where the stepping actually came
from. And the scale's two greys are **derived against the page**, not taken
from the palette: the recessed border shade the ring gauge used reads under
1.3 on every light theme, which drew a needle with no scale to read it
against.

**Motion and contrast reach it.** With motion off (or `auto` under an OS
reduce-motion request) the attention marker holds still instead of blinking and
the busy-pane spinner holds one frame. The **accent is floored against the page
it lands on** — every theme's own default already clears it, but the one the
user sets does not have to, and crew's brand green reads at 1.2 against every
light page in the set.

**The `+N` tile** now **names the panes behind it** — numbered the way `Cmd+N`
numbers them — instead of only counting them. Which panes are hidden is the one
thing you would look at that tile to find out.

**The `+N` tile.** When the minimized strip cannot show every thumbnail at a
readable width, the last slot becomes a `+N` tile standing for the rest.
Clicking it reveals the first pane behind it (focus is always a restore path);
clicking again walks to the next.

**Scrollback position.** A scrolled-back pane shows `⇡N` on its top border —
how many lines up you are — and a proportional thumb down its right border:
where in the buffer that is, and how much of the buffer there is. Both clear
when you return to the live edge. The thumb rides the border rather than a
content column, so a program's column count never changes because someone
scrolled.

**Which command you are reading.** Scroll far enough back and the prompt that
started the output on screen is off the top of the window. Beside the `⇡N`,
the border names it: `╶ cargo build`, in the same colour and with the same
tick the left border marks a command's first row with. Other terminals answer
this by pinning a sticky prompt line to the top of the viewport — a row of the
program's grid, which is not crew's to spend — and by asking the shell to
emit OSC 133. Crew already knows where every command's output begins and ends
(see `/out`), so it is a lookup, not a feature the shell has to opt into.
Long names lose their tail, never their head (`cargo test --workspa…`), and
the badge never reaches into the pane's legend: at a width where it would, it
simply is not drawn. It clears at the live bottom, where the prompt is on
screen saying this itself, and it follows `/marks` like the other border
markings.

Inside a terminal pane, all other keys (arrows, Home/End, PageUp/Down, Ctrl+C,
Shift+Tab, …) pass through to the program. **Shift+Enter** sends a line feed
(0x0a) instead of a carriage-return, so agent CLIs and editors insert a newline
rather than submitting. **Option+←/→** jump a word and **Option+Backspace**
deletes one (`ESC b` / `ESC f` / `ESC DEL`, the shell's own word keys, as
Terminal.app sends them), **F1–F12** send xterm's sequences (htop, mc, vim
mappings), and a program that switches the cursor keys to application mode gets
`ESC O A`-style arrows. Ctrl+Space and Ctrl+2 send NUL (set-mark, a C-Space
tmux prefix), Ctrl+/ sends `0x1f` (emacs/nano undo), and Ctrl+3…8 send xterm's
ESC, FS, GS, RS, US and DEL. **Alt+key** is Meta: `ESC` then the key — off a
Mac only for the Alt keys crew leaves free (R and the unused punctuation, so
M-r and M-. (last argument) work; M-b, M-f, M-d and M-x are crew's there, see
Windows and Linux keys). Ctrl+Alt is AltGr on Windows and still types `@` or `{`. On a Mac Option types
characters (`∫`, `™`), so Meta there is the Settings switch **Option key is
Meta**, off by default. Shells launch as your `$SHELL` login shell, so
your full config and plugins load.

A program that asks for the **kitty keyboard protocol** (nvim, helix, fish 4,
Claude Code push `CSI > 1 u`) gets its "disambiguate" flag: Esc is `CSI 27 u`,
Ctrl and Alt chords are `CSI code ; mods u` (so Ctrl+I is not Tab and
Ctrl+Shift+A is not Ctrl+A), and Shift/Ctrl/Alt with Enter, Tab or Backspace
are `CSI 13/9/127 ; mods u`; plain typing stays plain. The other four flags
are honoured too, and `CSI ? u` answers with what was pushed: **2** report
event types (a repeat is `;mods:2`, a release `;mods:3`, and crew forwards a
release only for a press the program saw, never for one of crew's own
chords), **4** report alternate keys (`CSI 97:65;2 u` for Shift+A, and the
US-layout key after a second colon on a Cyrillic or Greek layout), **8**
report all keys as escape codes (plain letters, Enter, Tab, Backspace, the
keypad as `57399…` and bare modifier keys as `57441…`) and **16** report
associated text (`CSI 97;2;65 u`). What Option, AltGr or a dead key composed
is plain text unless the program asked for 8 and 16 together, and an IME
commit is always plain text. When the window loses focus or focus moves to
another pane, keys still held in a program that asked for 2 get their release
first (a held Shift never sticks). Caps Lock and Num Lock bits, Super on a
letter and the Num-Lock-off keypad codes are not reported.
Under `/broadcast` keys stay legacy. A program killed in that mode doesn't
leave the shell in it: every flag is emptied when the shell's prompt comes
back.

A program that asks the older way, with xterm's **modifyOtherKeys**
(`CSI > 4 ; 2 m`: vim on its own, tmux with `set -s extended-keys on` and
`set -as terminal-features 'xterm*:extkeys'`; emacs asks for level 1), gets
modified keys as `CSI 27 ; mods ; code ~`: Ctrl+Enter is `27;5;13`, Ctrl+I
`27;5;105`, Ctrl+Shift+A `27;6;65` (the shifted character, unlike the kitty
form). Level 1 sends that form only for keys with no older one (Ctrl+Enter,
Ctrl+1, Ctrl+;) and leaves Ctrl+letter (with Shift or Alt too) and Alt alone. At both levels a key
typed with Shift alone stays text, Shift+Tab stays `CSI Z` and Backspace keeps
its byte. `CSI ? 4 m` answers with the level. The kitty flags win when a program turned both
on, `/broadcast` gives each pane the form its own program asked for, and the level goes with those flags when the
shell's prompt comes back.

On **Windows** a pane is PowerShell — **PowerShell 7** (`pwsh`) when it is
installed (on `PATH`, in `Program Files\PowerShell\7`, or from winget, the
Store, Scoop or the .NET tool), else Windows PowerShell; a `$SHELL` you set
still wins — and crew gives it the prompt oh-my-zsh gives a Mac: **oh-my-posh**, in crew's own theme (oh-my-zsh's default look,
`➜  dir git:(branch) ✗`, coloured from crew's ANSI palette so it follows the
theme). crew finds oh-my-posh on `PATH` or wherever winget, its own installer,
Scoop or Chocolatey put it. If it is nowhere, the first PowerShell pane installs
it with `winget install JanDeDobbeleer.OhMyPosh` before its first prompt, where
you can watch, and crew never tries again after that (uninstall it and it stays
gone). Your own prompt always wins: if your PowerShell profile sets one (your
own oh-my-posh theme, Starship, a hand-written `prompt`), crew leaves it alone,
and that is also how to opt out. The theme lives at
`%APPDATA%\crew\crew.omp.json`, and crew rewrites it whenever its own copy
changes, so to restyle the prompt, start oh-my-posh from your profile instead.


### Windows and Linux keys

`Alt is crew's key.` It sits where Cmd sits on a Mac keyboard, so Cmd+D is
`Alt+D`, Cmd+T is `Alt+T`, and every Cmd chord in the table above is the
same letter with Alt: Alt+W closes a pane, Alt+1 … 9 jump to a pane, Alt+] /
Alt+[ step panes, Alt+I focuses the input bar, Alt+P goes to a file, Alt+O opens
agent smith, Alt+Z zooms, Alt+F finds, Alt+C / Alt+V copy and paste, Alt+S saves,
Alt+N opens a window, Alt+= / Alt+- / Alt+0 size the font, Alt+/ shows the keys,
Alt+Q quits, Alt+Enter sends an inbox reply, and Alt+arrow moves focus on the
grid (Alt+Shift+arrow swaps panes, the one three-key chord). `Ctrl belongs to
what you type into`, so a terminal gets every Ctrl key, bar the few crew keeps
everywhere (the last table below).

The Mac's three-key chords get a key of their own, so everything is two keys:

| Windows and Linux | Mac | Action |
|---|---|---|
| `Alt+U` | Cmd+Shift+T | Reopen the pane you just closed |
| `Alt+X` | Cmd+Shift+E | Explorer takes the keys |
| `Alt+M` | Cmd+Shift+M | Send the pane to another tab (`/tab move`) |
| `F11` | Cmd+M | Maximize the window (Alt+M is taken above) |
| `Ctrl+PgUp` / `Ctrl+PgDn` | Cmd+{ / Cmd+} | Previous / next tab |
| `Ctrl+1 … 9` | Cmd+Opt+1 … 9 | Go to tab N |
| `Alt+PgUp` / `Alt+PgDn` | Cmd+Opt+↑ / ↓ | Previous / next command in a terminal |
| `Alt+Home` / `Alt+End` | Cmd+Opt+← / → | Previous / next screen |
| `Alt+L` | Ctrl+Shift+L | Cycle themes |
| `Alt+B` | Ctrl+Shift+G | Step the background gradient |
| `Alt+H` | Ctrl+Shift+F | Focus mode |
| `Alt+Y` | Ctrl+Shift+M | Markdown source in a chat pane |

Ctrl, by where the focus is:

| Focus | Ctrl keys |
|---|---|
| Terminal | Every Ctrl key goes to the program, with two exceptions taken from Windows Terminal: `Ctrl+C copies when text is selected` (and sends ^C otherwise), and `Ctrl+V pastes`. |
| Editor (a viewer pane being edited) | Ctrl+Z undo, Ctrl+Y redo, Ctrl+S save, Ctrl+A select all, Ctrl+C / X / V, Ctrl+F find, Ctrl+B / I bold and italic in markdown. |
| Input bar, settings fields, inbox compose | Ctrl+V paste; Ctrl+S saves the settings form or the inbox draft. |
| Anywhere | Ctrl+Tab / Ctrl+Shift+Tab step panes, Ctrl+PgUp / PgDn step tabs, Ctrl+1 … 9 go to tab N. Ctrl+Click and Ctrl+wheel stand in for Cmd+Click and Cmd+wheel. |

What Alt gives up: `Alt as Meta in a terminal.` Alt+letter used to send
ESC+letter; now only the letters crew does not use (R and the unused
punctuation) still reach the shell as Meta, and bash and zsh's Alt+B / Alt+F
word jumps are crew's. The OS keeps Alt+F4, Alt+Tab, Alt+Space and every
Win+key; crew never takes them.

## The input bar

The docked command bar supports:

- **Typing while the crew is busy** — a message sent mid-run is not lost and
  does not interrupt: it **queues**, and is sent the moment the turn settles,
  one at a time. `/stop` is the one exception — it bypasses the queue, because
  it has to reach the broker mid-run to cancel anything.
  Since 0.22.51 the indicator above the composer says **what** is waiting, not
  only how much of it:

      ⧗ 5 messages queued — sends when the crew is idle
        1. fix the nav crash in glance()
        2. then run the tests
        3. and bump the version
        … +2 more

  It used to say the count alone, which meant a message typed five minutes ago
  behind a long run was invisible until it sent itself — you could not tell
  whether the thing you meant to ask was in there. The list is numbered
  because the ORDER is the point: that is what the crew will be asked next,
  and next after that. Three are named and the rest become one count, so a
  deep queue can never push the conversation off the top; a pasted block is
  one thing waiting and claims one row like everything else. On a pane with
  only one row to spare the summary survives alone, which is exactly what this
  surface drew before it had a list. Esc cancels the run AND drops everything
  queued behind it (each was written on the premise that the interrupted work
  was going fine), and says how many it dropped.
  **Backspace on an empty composer takes the last one back** — into the
  composer, where it was typed, so it can be edited and sent again or simply
  cleared. Seeing a message you no longer want is worse than not seeing it if
  the only way to remove it is Esc, which cancels the run as well and takes
  every other message with it; this is the missing half. The LAST one, for the
  same reason backspace deletes the last character, and only on an empty
  composer, so it can never eat something half-typed. The indicator says so
  while the key would do something (`· backspace takes one back`) and stops
  saying it the moment you type, because a hint you cannot act on is exactly
  the noise this surface is trying not to be.
  **Steer, don't queue.** A plain message typed mid-run is also OFFERED to the
  running task (a `steer` line on the broker's stdin), because "also check the
  tests" or "no, the other file" is worth nothing once the agent has answered
  the wrong thing. agent smith's tool loop takes it between rounds: the next
  follow-up prompt carries it after the tool exchanges, and every follow-up for
  the rest of the turn keeps it —

      THE USER ADDED WHILE YOU WORKED:
      - also check the tests
      Take this into account from here on — where it differs from the request above, it replaces it.

  — and the broker says so before that round dials, so the pane drops the
  queued copy and notes `↳ joined the running task: "also check the tests"`
  under your message. The queued copy stays until then, so nothing is lost and
  nothing is sent twice: a task with no round left to take it (a plain answer
  with no tool call) never says it was taken, the broker drops the offer when
  the last running task ends (or on `/stop`), and the copy is sent when the turn
  settles, exactly as before. Only plain words steer — a slash command, a
  `#note`, an `@agent` dial, and anything typed while a plan waits for its
  answer are only queued. **A swarm is steered as a crew:** its first worker
  to reach a round takes the message into a log the whole run shares, so
  every worker reads it at its next round (a text worker after its tool
  exchanges, a native one as a turn after its results), a worker that starts
  later finds it at the end of its first prompt, and the lead's closing
  answer, the judge's verdict and a revision's plan all read the request with
  it underneath. Workers are told it was said to the whole crew, to act on it
  where it bears on their part. **Not yet steerable:** CLI agents (the claude
  / opencode relays) run their own loops out of the broker's reach, so a
  message typed during one stays queued as before. With several relay tasks
  running, the first to reach a round takes it. Backspace still takes a queued
  copy back — but a message the task already took has been read.
  **A second model reads a failed check.** When a `sys:run` in agent smith's
  tool loop exits non-zero — a build, a test run — a second model that only
  reads is shown the request, the turn's calls one line each and the failure
  cut to its error lines — a run cut for length keeps the line under its exit
  line that names every error's place — and answers in at most three short
  lines, because a weaker agent misreads a failure (qwen-max answered a type
  error by reading files again, the error itself unread). The advice rides the
  next follow-up after the tool exchanges, and every one after it until a
  later failure's replaces it —

      ADVICE (a second model read your calls; you decide):
      - E0308 at src/a.rs:3: the caller wants &str — fix the call site, then rerun cargo build

  — and the pane says `advised · <its first line>`. A round that told the agent
  nothing new is read the same way: when every call in it repeated one already
  made this turn and came back the same (a re-read answered with a pointer to
  its first result, the same edit failing again, the same output twice), the
  advisor gets the calls list and names the step that is missing, once per
  such stall. And an answer about to stand is read once when the turn changed
  code files (`sys:edit`, `sys:write_file`) and no check (a `sys:run` of a
  build, test or lint run, `cargo test 2>&1 | tail` and `npx eslint` included)
  passed after the last change, unless a failed check or stall was already
  read since then. It skips prose-only edits (`.md`, `.txt`, `.json`, `.toml`,
  `.yaml` and the like, or anything under `docs/`, `.crew/`, `.superpowers/`),
  and skips the read entirely when the repo declares a check (`.crew/check`
  or its `AGENTS.md`) that crew runs after the task anyway: the advisor sees the request, the calls,
  the files changed, the last check and the answer, and its advice goes back
  with one more round to run the check or make the fix before answering again.
  The agent decides what to
  do with it: nothing is run, and the request is not changed. At most two reads
  a turn, failures, stalls and answers together; a read that fails or times out adds nothing and says nothing, and a
  `/stop` pressed while the check ran or while it is read ends the turn before
  the next dial, as it always has.
  `CREW_ADVISOR=0` turns it off, `CREW_ADVISOR_MODEL` picks the model. Swarm
  workers are advised the same way, each task its own advisor; CLI agents run
  their own loops and are not advised.

- **Smart bare-input routing** — plain text (not a slash command, `cd`, or a
  prefix below) routes by context: if the focused pane is a **visible, idle
  shell** (its prompt is waiting), the text is typed into it — the shell is
  the judge of what it means. Otherwise the line **spawns in its own pane** —
  every line, no hint. A first word that resolves to an executable on your
  **login shell's `$PATH`** (hydrated in the background via `$SHELL -lc`, so
  Dock launches see the same commands your terminal does; `CREW_SHELL_ENV=0`
  skips it) runs under the job-control wrapper; a shell builtin (`export`,
  `source`, `alias`, …), shell syntax (`for`, `if`, a pipeline led by a
  function) or a word crew cannot resolve is typed into a **fresh interactive
  shell**, so your aliases, functions and rc-set PATH are in scope and what a
  builtin sets is still there at the prompt that follows. A typo opens a live
  shell showing `command not found`, focused, so the corrected line goes into
  that same pane. While you type, the palette shows a one-row **preview** of
  exactly where Enter will send the line ("↵ type into pane 2 · zsh",
  "↵ run — new pane", with a dim `not on PATH` or `shell builtin` note when
  that is what crew saw); it stays silent for `/`-led text and `cd`.
- **`!<command>`** — always runs the command in its own new pane, regardless
  of focus (the explicit form of the old `/run`).
- **`*<text>`** — broadcasts one line to **every terminal pane** — a one-shot
  alternative to the persistent `/broadcast` mode.
- **`?<plain english>`** — ask the AI for a command (à la Warp AI / GitHub
  Copilot CLI): `?kill whatever is on port 8080` sends the request to the same
  provider stack `/smith`'s inbuilt agents use (DashScope → OpenRouter →
  Anthropic, mock under `CREW_BROKER_MOCK_REPLY`) on a worker thread, and the
  suggested command lands **back in the input bar** — ready to edit or Enter —
  with a status flash. If you've typed something new meanwhile it never
  clobbers you (the suggestion flashes on the status line instead). Fenced or
  backticked replies are distilled to the bare command; no provider key ⇒ a
  status hint, never a hang (30s deadline).
- **`??<question>`** — ask the AI **about the focused pane**: the newest ~120
  lines (8 KB cap) of the focused terminal's scrollback go to the provider
  with your question (bare `??` asks it to explain what happened, focusing on
  errors), and the markdown answer opens in the **zoomed `/view` file
  viewer** — headings, code fences and all. Warp's "ask AI about this error",
  as a two-keystroke prefix. Non-terminal focus or an empty pane gets a
  status hint; the same one-ask-at-a-time and worker-thread rules as `?` apply.
  When the shell reported (OSC 133) that the pane's last command exited
  non-zero, `??` sends that command's own line, exit status and output span
  (newest 120 lines / 8 KB, escapes stripped) instead of the screen's tail.
- **Fix with smith** — **Cmd+;**, or a click on the failed command's red mark on
  the card's left border, opens (or focuses) agent smith and PREFILLS its
  composer: `` `cargo test -p crew-app` failed (exit 101) in ~/code/crew. Find
  the cause and fix it. `` plus the output in a fence (`failctx.rs`). It never
  sends — a click does not spend tokens. The status line says so once per
  failure. The command line comes from the process table, so a command that
  starts and ends between two one-second polls leaves nothing to hand over;
  a shell with no OSC 133 integration reports no exit status and gets
  "nothing failed here".
- **Coloured input** — the bar paints what you type, so it says what it makes
  of it before you press Enter: a leading slash command reads **accent** when it
  resolves, muted while it is still being typed, and in the **alarm colour when
  nothing begins with it** (half of a real command is muted on its
  way there; a word no command starts with is marked as one that will not run). Flags recede, and a quoted run is marked from its opening
  quote to its closing one — an unterminated quote marks to the end of the
  line, which is how you see that it is unterminated. Three marks and no more:
  the bar is one row, and a syntax highlighter's worth of colour on twelve
  characters is decoration rather than information.
- **Slash commands** — type `/` for a command palette (↑/↓ to pick, Tab/→ to
  fill, Enter to run): `/smith`, `/goal <text>`, `/batch <file>`, `/view <file>`,
  `/md <file>`, `/diff`, `/settings`, `/find <text>` (`/find all <text>`), `/name <text>`, `/clear`
  (`/clear all`, `/clear log`), `/close all`, `/close others`, `/pwd`, `/about`, `/log`, `/nav` (`/nav panes|system|activity|explorer|inbox|far`, `/nav explorer add|remove <path>`, `/nav weather <place>`), `/copy`, `/dump`,
  `/font`, `/theme`, `/notify`, `/restart`, `/broadcast`, `/zoom`,
  `/sidebar`, `/keys`, `/far`, `/todo`, `/exit`. The palette is **fuzzy** — prefix
  matches rank first,
  then subsequence matches (typing `dmp` after the slash finds `/dump`) — and **scrolls** to the
  selection when the match list is long. The **characters that matched are
  marked** in each row, so a fuzzy hit explains itself rather than looking like
  a mis-match; the **descriptions line up in a column** so the list reads down
  instead of being scanned; and a command that also has a **chord** shows it
  right-aligned (`/clear … Cmd+K`) — the way to stop needing the palette for it.
  As the card narrows the chord goes first, then the description truncates,
  then the label: the description is what a row is for. When several commands share a prefix,
  the **shortest** is ghosted as the autosuggestion (e.g. `/clear` ghosts before
  `/clearlog`, which is one keystroke further). Commands with a **fixed set of
  values** (like `/theme`) expand into a **value picker**: select the command
  (or type its trailing space) and the palette lists the choices to arrow through
  and `Enter` — no need to remember or type the exact value. Values that *are*
  colours show them: **`/gradient` draws each named pair as a four-cell ramp**
  between its poles, and **the colour pickers put their choice on while you look at it** — arrow onto a
  named palette and the whole window wears it, arrow off and the one you had
  comes straight back, including when you dismiss the picker without choosing.
  A strip of swatches tells you what a palette *is*; only wearing it tells you
  what the screen you are looking at will *look like*, which is the question
  you are actually asking. Whatever a list mixes — swatch rows beside plain
  ones, a six-chip palette under a four-chip mode, agents with a role above
  files with none — every description starts in one column, so the list is
  read down rather than scanned; a row without a swatch leaves the swatch
  column blank rather than closing it up. A rotation mode names a *pool*, not a palette, so
  those rows leave the theme alone: previewing "one of these four" by picking
  one would show something the choice does not promise. The preview is only a
  preview — no config write, no accent re-resolution, no scheme push to the
  programs in the panes; those are what *choosing* does. **`/gradient` rides
  the same rule**: arrowing onto a named pair puts its poles on the canvas,
  because a four-cell ramp beside a name is not the light that pair casts under
  everything you are looking at. Its *level* rows (`off`, `subtle`, `lively`)
  are not previewed — they say how far the poles breathe, not which colours
  they are. Walking from a palette row into a gradient row and dismissing the
  picker restores the pair you had, not whichever one you looked at last.

  Beside the name, **`/theme` also draws the colours themselves**: a rotation
  mode shows one chip per palette in its pool, and a **named palette shows its
  whole hand** — the ink it writes in, its accent, and the four ANSI slots
  every program in a pane is about to paint with (red and green carry meaning;
  yellow and blue are where two palettes with the same page most visibly
  disagree). Every chip is that palette's page with one of its colours across
  the top half, since a dark pool's pages are all nearly black and a column of
  them would be one smudge. One chip is enough to pick a *pool* out of four
  and far too little to pick a *palette* out of twelve — and no two of the
  twelve draw the same strip, which a test holds them to. Reading a colour's name and pressing Enter to find out what it looks
  like is the one thing a picker exists to prevent. Pickers also **mark the
  value you are already on** (· current), and `/gradient` groups its named
  pairs under a heading of their own so the levels and the colours do not
  read as one list. (`/shell` and
  `/run <cmd>` still dispatch if typed, but bare text and `!` replaced their
  palette rows.)
- **`/broadcast`, `/zoom`, `/sidebar`** — palette-discoverable toggles; the last
  two mirror the `Cmd+Z` / `Cmd+G` chords, for when the chord slips your mind.
  `/broadcast` has no chord on purpose: it changes where your keystrokes go,
  and it used to sit on Cmd+S — the "save" reflex — which armed it by accident.
  **While it is on, it says so for as long as it is on**: every terminal pane
  it reaches wears the broadcast colour on its whole frame (the focus brackets
  still mark which pane you are in), and the input bar's legend reads
  `» every terminal · ~/code/crew`, taking that slot ahead of focus mode's
  tag because a mode that redirects keystrokes outranks one that only hides
  panes. It used to say it once, in a toast, and then stand there looking like
  any other prompt with one glyph changed — which is how "I typed in one pane
  and it showed up in another" gets reported as a bug.
- **`/font <n>`** — sets the font size to an exact value (clamped 12–32), unlike
  the `Cmd+=`/`Cmd+-` chords that step by one; no argument reports the current size
  (and rotation state, if on). **`/font random`** toggles a 10-minute rotation
  through the installed monospace families (same clock as the theme rotation) —
  run it again to stop and return to the pinned family. Rotation only ever
  touches the live renderer, never the pinned `font_family` in Settings, and
  a manual family pick there also turns rotation back off.
  **`/font pane <n>`** sets the focused shell's text to its own size (same
  12–32 bounds) while its card keeps the window's: only the text inside the
  frame, its grid and its clicks change. `/font pane reset` gives it the
  window's size again; `/font pane` alone reports it. The chords stay
  window-wide, the size is not kept across a restart, and a pane in its own
  size draws no row marks on its border.
  Everything here speaks in TYPEFACES, not spellings. A machine can carry
  `JetBrainsMono NF`, `JetBrainsMono NFM`, `JetBrainsMono Nerd Font` and
  `JetBrainsMono Nerd Font Mono` — one face under four names, which filled the
  picker with rows that changed nothing, took four tickets in the rotation, and
  let the rotation "change" the font to the face already on screen. The family
  list now offers each typeface once, under its best spelling (the icon-bearing
  `Nerd Font Mono` build where there is one, since its marks are one cell wide),
  and hides the OS's own private faces (`.SF NS Mono`). `FONT_ALLOWLIST` names
  one canonical spelling per face and is matched by key, so `Comic Mono` on the
  list answers for an installed `ComicMono Nerd Font Mono`; theme preference
  lists are matched the same way. **Favourites** (`crew-theme`'s `FAVORITES`: Comic Mono, JetBrains Mono,
  SF Mono, IBM Plex Mono, MonoLisa, Lilex, Noto Sans Mono, Operator Mono) get three tickets
  instead of one, so
  they come up about three times as often without retiring the rest of the
  pool. Every theme also LEADS with one of them, which is what decides the face
  while the theme rotates: MonoLisa on paper, Comic Mono on sepia, JetBrains
  Mono on the aurora pages, IBM Plex Mono on the cooled ones (Harbor, Fern),
  Lilex on the tubes.
  Two favourites are deliberately in no theme's preference list, for opposite
  reasons: `Noto Sans Mono` because a generic always-resolving face at the
  front of those lists is exactly both Windows bugs in the 0.17.x notes, and
  `Operator Mono` because it is a face you buy — on most machines it is simply
  not installed, and a preference list is crew guessing for you, where a guess
  that resolves nothing costs a fallback. The rotation is different: it only
  runs on the machine that turned it on.
  The font *family* is picked in `/settings` — a type-to-search dropdown over
  every installed monospace family (the active one carries a `✓`; arrowing
  into the field opens the whole list with the cursor on the family you have,
  and only typing narrows it); run
  `crew --list-fonts` in any shell to print the same list and check a newly
  installed font is visible to Crew. Inclusion is verified by measurement, not
  font-table flags: a family is listed when a candidate face (flagged
  monospaced or name-matched, so variable fonts like JetBrains Mono count)
  actually renders `i`, `m` and `0` at one shared advance — which is why
  proportional Unicode fallbacks and icon/symbol fonts that ship mis-flagged
  as monospace (Arial Unicode MS, Symbols Nerd Font Mono) don't appear.
- **`/restart`** — relaunches crew as a fresh process and **resumes every
  pane**: each shell in its directory, Far panels, viewers, the todo and smith
  panes, in the same tabs and windows, minimized if they were, with the focus
  where it sat. Programs running inside a shell do not survive it. Updates
  need no command: crew checks for a release 30 s after launch and every half
  hour, installs it in the background, and then says so — a toast and status
  note (`crew vB is ready — /restart to apply`) and a blinking RESTART card
  in the nav (pressing it is `/restart`). It never restarts by itself. The
  older **`/update`** still answers: it runs the check now, with progress in
  the left-nav UPDATE card, and likewise waits for `/restart`. The fresh
  process re-reads `config.toml`, so external config edits ride along too.
- **`/theme [name]`** — switches the theme live and persists it. There are
  ten themes — **`dark`**, **`light`**, **`crt`**, **`glass`**, **`neon`**,
  **`classic`**, **`purple`**, **`prism`**, **`soft`** and **`auto`** — and each one *rotates* through a pool of
  palettes every 10 minutes (dark paper palettes, light paper palettes, CRT
  phosphor palettes, the iPhone's light liquid glass over your desktop, five
  editor classics, a royal-purple page, a jade page with its own 3D scene, and `soft`:
  neumorphism — four palettes (`porcelain`, `sand`, `mist`, and the dark
  `slate`) whose cards have no frame at all: each is the page's own colour,
  raised out of it by a light shadow and a dark one, with the input bar
  pressed in; `auto` **walks every look in turn** —
  `dark → light → crt → glass → neon → classic → purple → prism → soft` — a new one every 10
  minutes, and inside each look every palette one after another (both
  tubes, the four glass palettes, the five classics, the four soft
  palettes), so a lap shows all 20 themes and takes 200 minutes, whatever the
  clock or the OS appearance). A fresh install with no
  saved theme starts on `auto`. No argument reports the current selection —
  for `auto`, the look on screen and the one coming next.
  Selecting `/theme` in the palette opens an arrow-selectable **picker** of
  the ten themes, so you don't have to type the name. `Ctrl+Shift+L` cycles
  `auto → dark → light → crt → glass → neon → classic → purple → prism → soft`. The old names — `paper-dark` and
  `paper-light` (now simply `dark` and `light`) and the pre-consolidation
  rotation modes (`random-dark`/`random`, `random-light`) — still resolve for
  back-compat but aren't listed. See [Themes](#themes).
- **`/crt [on|off|auto]`** — the CRT tube post-process (screen curvature,
  scanlines, phosphor glow, a slight flicker while a pane is busy), independent
  of which theme is active. `auto` follows the theme — on for `crt`, off
  otherwise — and is the default; `on`/`off` pin it either way, so you can run
  any theme through the tube or a CRT palette flat. No argument reports the
  current setting.
- **`/weight [medium|semibold|bold|…]`** — the weight the text is rendered at,
  live and persisted. Useful when a font renders thin at your size or on a
  low-contrast display. No argument reports the current weight; selecting
  `/weight` in the palette opens a value picker.
- **`/smooth [off|light|medium|heavy|<0-255>]`** — CoreText-style font
  smoothing: every stroke is drawn a fraction of a pixel wider, as macOS
  terminals get natively, so the same font reads as full here as in
  Terminal.app (crew also renders unhinted, like CoreText, at every strength —
  including `off`, which draws the outline exactly as the font gives it, the
  Ghostty look). Live and persisted; no argument reports the current strength;
  selecting `/smooth` in the palette opens a value picker. The named ladder is
  also the **Smoothing** field in `/settings` — both write the same
  `font_smooth` key. **The default is `medium` as of 0.30.8**, and the
  widening is done to the glyph's OUTLINE before it is rasterized, not to the
  bitmap after. Reported: "fonts are not smooth enough." Measured against a
  CoreText rendering of the same line, the glyphs had the right weight and
  almost no edge left: on a dark page 2% of inked pixels sat below 40%
  coverage where CoreText keeps 20% there, because the weight was being bought
  by pushing the antialiased rim toward solid, and a rim with two levels in it
  is a staircase. A grown outline is still an exact coverage mask, so every
  edge keeps its whole ramp. At `medium` a stroke is 0.64 px wider at 12 pt on
  a Retina display — half on each side of a stem, all of it on top of a bar,
  so every foot stays on the baseline — which lands on CoreText's own smoothed
  output level for level (a stem's profile reads 0.29 / 1.00 / 1.00 / 0.73
  against CoreText's 0.28 / 1.00 / 1.00 / 0.72). As in CoreText the widening
  follows the glyph's size up to 24 px, so small text is not drowned (about
  30% more ink at 10, 14 and 24 px alike), and dark ink on a bright page takes
  half of it. A config still on the old defaults (`font_smooth = 0`,
  `font_gamma = 255`) is moved once on upgrade, one key at a time; a value you
  chose is left alone.
- **`/gamma [off|light|medium|full|<0-255>]`** — the other half of the CoreText
  look: the coverage curve. Crew picks a non-sRGB surface on purpose, so text
  blends on gamma-encoded values — the web and CoreText look — and that costs a
  half-covered edge pixel most of the light it should emit. Measured over the
  embedded font at body size, white text on a dark page delivers about **60% of
  its correct linear luminance**, and reads thin for it; dark text on a bright
  page has the same error with the sign flipped and reads blotted. `/gamma`
  bends the mask back, by polarity: up on a dark page, down on a bright one.
  **The default is `off` as of 0.30.8**: the curve delivers the right amount
  of light by lifting every faint edge pixel most of the way to solid, which
  costs a glyph half the steps in its edge, and `/smooth` now supplies the
  weight by widening the outline instead. `full` is the whole sRGB correction
  — the coverage a glyph asks for is exactly the light it gets — for anyone
  who wants the physically exact rim; `medium` is about half of it.

  The amount is then scaled by **each run's own contrast**. `a^(1/2.2)` is
  exact for white ink on a black page and for nothing else: over a narrower
  span the blend loses proportionally less light, so the full correction
  overshoots, and it overshoots most at the low end — a coverage of 0.05 lifted
  to 0.26 where crew's own body pair asks for 0.19. That lift lands on the
  outermost pixel of every stroke, which is where a halo comes from. Crew's
  body pair takes about 84% of the amount you set; a muted comment or a dim
  legend takes less. Nothing is plumbed for it: the amount is already a byte in
  every glyph's cache key, so a run whose colours ask for less simply mints its
  own. Both curves fix 0 and 1,
  so a glyph's empty pixels and its solid interior never move and only the
  antialiased rim — most of a small glyph — is touched. Live and persisted; no
  argument reports the current amount. The named ladder is also the **Text
  gamma** field in `/settings`, beside Smoothing, and both write `font_gamma`.
  The polarity is read **per run, from each run's own two colours** — not from
  the theme. Crew draws dark text on bright badges inside dark themes, bright
  text on dark chips inside light ones, and the cursor inverts both at once; a
  theme-wide answer gets every one of those backwards, which is worse than not
  correcting at all, because the curve then doubles the error it was there to
  cancel. Runs split on polarity, so a character that appears in both is two
  atlas entries rather than one bitmap bent whichever way it happened to be
  shaped first.
The palette **remembers what you run.** Among commands that match what you have
typed equally well, the ones you actually use come first; the rest fall back to
the order they are declared in, which means something to whoever last edited
the table and nothing to the person typing. Type `/` on an empty bar and your
ten most recent commands lead the list. It is persisted, since a shortcut that
resets every launch is not one.

Recency reorders **within** a match-quality band and never across one: a prefix
match still beats a fuzzy match, always: typing **de** after the slash can
never float a command that does not begin with those letters above one that
does. A learned list that can reorder the *kind* of match is a list you can no
longer aim at.

- **`/shapes [auto|off|on]`** — say it with a shape as well as a colour. WCAG
  1.4.1 is one line long and easy to fail without noticing: colour must never
  be the **only** thing carrying a piece of information. About one man in
  twelve cannot separate red from green, every colour cue vanishes on a
  monochrome CRT theme, and none of them survive a screenshot pasted into a
  ticket in greyscale.

  Crew mostly passed already, by accident of taste rather than by rule —
  attention markers are distinct glyphs (`!`, `⚑`, `✓`, `⊗`, `?`) that happen
  to share the bell colour, broadcast is `»` and not just magenta, every toast
  names itself in its legend, and a busy left-nav row spins. Two places did
  not, and this turns them on: the **load gauges** mark their band (`!` past
  70%, `‼` past 90%, riding the label's trailing space so no column is spent),
  and a **working pane in the minimized strip** draws a half-filled `◐` rather
  than the same solid `●` as a pane that merely spoke recently, which was told
  apart by a brightness pulse — colour and motion, the two channels this is
  about.

  `auto` follows macOS's *Accessibility → Display → Differentiate without
  color*. It is off unless asked, because a glyph in every gauge row is noise
  for a reader who can see the colour: the rule is *never colour alone* for
  anyone who needs it, not *always both* for everyone. Live and persisted (the
  `shape_cues` key; **Settings → CANVAS → Shape cues**).

- **`/contrast [auto|normal|high]`** — the WCAG floor every derived colour is
  held to. Crew derives its readable roles rather than hard-coding them: the
  terminal cursor, links, selection, the warning amber, the sparkline are each
  walked in Oklch until they clear a measured contrast floor against the page
  they land on. This says which floor.

  `auto` is the default and **follows the OS**: macOS's *Settings →
  Accessibility → Display → Increase contrast* is where a user has already
  said this once. `normal` is the WCAG **AA** band (4.5 for text and
  text-like marks, 3.0 for marks you only have to see); `high` is **AAA**
  (7.0 and 4.5) — the standard's own next step, which is what "increase
  contrast" means in the only vocabulary that has one.

  High contrast also quiets the effects that *spend* contrast: the
  spotlight over unfocused panes and the glass under the text. They drop to
  a third of their strength rather than to zero — the spotlight is the cue
  that says which pane has focus, and losing that is itself an
  accessibility loss.

  And it reaches **the two quiet things it used to miss**: a `@project` tag's
  colour, which was held to a fixed 3.0 and is now on the mark floor like
  every other mark, and a **meter's empty track**, which is lifted to that
  floor *and drawn solid* (its 55% alpha is its own ceiling — past a point no
  colour can clear a raised floor through it, and the mode that says "I cannot
  see faint things" is exactly the mode where a groove stops being faint).
  The code-ink ladder (`chatink`) is deliberately left alone: its floors are a
  ladder of *relationships* between syntax classes, cached per theme, and
  moving one rung moves the rest — that is its own iteration, not a footnote
  to this one. Live and persisted (the same `contrast` key as
  **Settings → CANVAS → Contrast**); no argument reports the setting and
  the band it resolved to.

- **`/focus`** (`Ctrl+Shift+F`) — **focus mode**: crew stops interrupting.
  While it is on, notifications are **held rather than dropped** (they still
  write the LOG, still flash the input bar, still raise the pane's own
  attention marker — they just do not step onto the canvas as cards); a pane
  blocked on a human is still badged but **never pulls focus**, since being
  yanked into another pane mid-sentence is the most expensive interruption
  crew can produce; and the spotlight over unfocused panes deepens from 15% to
  42%, so the pane you chose is unmistakable while its neighbours stay
  readable. The input bar's legend reads `◉ focus` for as long as it lasts.

  Leaving reports what happened in one card — `3 notifications held while
  focused` — so the mode costs you awareness only until you come out of it.
  That is the difference from `/notify off`, which drops the events: afterwards
  you cannot tell what you missed.

- **`/density [compact|cozy|roomy]`** — how tightly crew packs the canvas: the
  gutter between pane cards and the blank rows between chat cards, moved
  together. In a cell grid those are the two spaces that are genuinely empty —
  the line height *is* the cell, and shrinking it is the font size, which
  `/font` and `Cmd+±` already own. `cozy` is exactly the layout crew has always
  drawn, so the setting changes nothing until you turn it; `compact` halves the
  gutter and drops the chat spacer (each card still opens with its sender's
  coloured gutter glyph, so the boundary is drawn in ink rather than in space);
  `roomy` opens both up, which is the one to reach for on a large display.
  Live and persisted — the same `density` key as **Settings → CANVAS →
  Density**.

- **`/leading [tight|normal|relaxed|loose]`** — how much air sits between rows
  of text. This is the knob `/density` deliberately does *not* have: density
  moves the spaces that are genuinely empty (gutters, blank rows), on the
  grounds that in a cell grid the line height *is* the cell. That reasoning
  holds for gutters and not for the reader who wants the same glyphs with more
  room between them, and whose only lever until now was the font size — which
  fixes the tracking by making everything bigger. Density is how much crew
  fits on the canvas; leading is how the text reads.

  Only the cell's **height** takes the ratio. Widening it would space the
  letters of every word apart, which is a different typographic decision
  wearing the same name, and would break the monospace contract every program
  in a pane draws against. `normal` is `1.25 × font_size`, exactly what crew
  has always drawn, so the setting changes nothing until you turn it; `tight`
  is `1.10` (stopping short of solid, where a monospace face's descenders meet
  the ascenders below); `relaxed` `1.45`; `loose` `1.65` (stopping there
  because the cell is also the cursor and the selection band, and past it a
  highlighted row reads as a stripe with the text loose inside it). The cell
  changes, so the grid is remeasured and every pane's program is told its new
  size. Live and persisted — the same `leading` key as **Settings →
  CANVAS → Line spacing**.

- **`/motion [auto|off|subtle|full]`** — how much crew moves. **`auto` is the
  default and follows the operating system**: macOS's *Settings → Accessibility
  → Display → Reduce motion* is where a user has almost certainly already said
  they want less of this, and an app that ignores that switch makes them hunt
  for a private setting they set once. With the switch off, `auto` is full
  motion; with it on, crew's `off` is a genuine off — every animation window
  collapses to zero, the final state draws once, and nothing reschedules a
  frame. An explicit level overrules the OS in **both** directions: `/motion
  full` keeps crew moving under Reduce Motion, and `/motion off` stays off
  without it. Live and persisted (the same `motion` key as **Settings →
  CANVAS → Motion**, whose picker shows `auto (off)` / `auto (full)` so
  the deferral still tells you what it decided). No argument reports the
  preference, what it resolved to, and whether the OS is asking.

- **`/gradient [off|subtle|lively|<name>|<#a> <#b>|reset]`** — the canvas's
  colour. With a level it sets how far the gradient breathes (the same
  `gradient` key as **Settings → CANVAS → Gradient colour**). With a
  **name** or two hex colours it replaces the theme's poles with a pair of
  your own — every card's stroke and the footer meters run between them.

  Eight named pairs come with crew: **`aurora`** (teal→violet), **`tide`**
  (cyan→blue), **`orchid`** (violet→rose), **`moss`** (green→teal),
  **`ember`** (amber→red), **`sand`** (sand→clay), **`dusk`**
  (indigo→magenta) and **`mono`** (no colour at all). Selecting `/gradient`
  in the palette lists them with the ladder, so picking one is arrowing
  through a list rather than inventing a hex code — and anything off the
  shelf still works: `/gradient #7aa2f7 #bb9af7`. `reset` gives the theme its
  own gradient back; no argument reports what is in force.

  A pair chosen by name is stored **by name**, so a preset re-tuned in a
  later release reaches everyone who picked it. **`Ctrl+Shift+G`** steps
  through the shelf without opening anything — the colour's answer to
  `Ctrl+Shift+L`, and the walk passes back through the theme's own gradient
  once a lap, so the key that got you somewhere can get you home.

  **Only the hue is yours.** A custom pair is re-lit to the active theme's
  own pole lightness, at draw time, so it keeps tracking the ten-minute
  palette rotation and so `#ffffff` cannot bleach a stroke into the glass
  behind it. You choose the colour; crew chooses how bright it is.
- **The window is see-through on every theme.** What shows the desktop is
  the glass: the panes, the left nav and the input bar. Text, cell
  backgrounds and frames blend on top and stay solid — and what shows
  through is **frosted, never raw**: macOS blurs the desktop behind the
  window, so crew reads as frosted glass rather than a hole. Every **frame
  is brightened** — pushed to a text-grade contrast over the glass, the
  focused one further — and overlays are solid: the popup you are choosing
  from never has the desktop behind its text. How much shows through is the
  theme's: the `glass` and `light` panes hide about 60% of the desktop,
  `dark` and `crt` about 70%. (An **Opacity %** setting once
  dialled this; every theme's glass sat at or below its floor, so they went.)

- **`/close others`** — closes every pane except the focused one (a quick "focus mode");
  a no-op when only one pane is open.
- **File operations live in Far and Cmd+click**, not slash commands: the old
  `/edit` and `/open` were dropped. `/far` browses/views/edits/copies files
  (F3/F4/Enter open the selection); **Cmd+click** on terminal text resolves it —
  a URL opens in the browser, an existing **file** opens in `$EDITOR` in a new
  pane, a **directory** becomes the working directory. http(s) URLs are
  **tinted blue** to show they're clickable. Path arguments to `/dump` expand
  `~` and `$VAR`/`${VAR}` and resolve relative paths against the working
  directory.
- **Run panes** (`!<cmd>`, bare-text spawns, `/run <cmd>`) — the command runs
  in its own tiled pane (labeled by its first word) that stays open after it
  finishes — the pane drops to a fresh shell prompt — so builds, tests, and
  long-running jobs run alongside your shells instead of blocking one. This is
  also how you open a coding-agent CLI in a pane — `!claude`, `!codex`,
  `!opencode` (distinct from `/smith`, which opens the multi-agent broker relay
  pane). Run panes execute under **bash job control** (`set -m`, then `exec`
  back into your shell), so Crew can tell "a command is running" from "a
  prompt is waiting" — that signal is what makes bare input divert away from
  a busy pane instead of typing into a running program.
- **`/view <file>`** — opens a zoomed **file viewer** pane, **in a tab of its
  own** (as does every other way a file is opened to be read: a Cmd+click on a
  path in any pane, a hint, Far's Enter and F3, `/out`, `/about`), so the
  panes it was opened from stay as they were, one tab away, and closing the
  viewer comes back to them: a
  single, read-only pane over the file, rendered by format (markdown,
  numbered-gutter code, plain un-numbered text for `.txt` and the listings
  crew writes itself — `/out`, `/out list`, `/tools` — aligned CSV, colored
  diffs, or a metadata card for anything else). ↑/↓ and PageUp/PageDown/Home/End scroll, `r` reloads from
  disk — a **wrapped row says it is one**, with a `↪` in the gutter where its
  line number would be, since a blank gutter beside a wrapped line and a blank
  gutter beside an empty line are the same blank. **The plain rung says it
  too**, at the head of the row: it is the one rung with no gutter to put the
  mark in, so a wrapped listing row had nothing at all to its left and
  `/watching`'s `w1 … brief me on the` was followed by `calendar` in column
  zero, which is what the next standing intent looks like. The mark keeps the
  line's own indent (a detail row's continuation stays under its detail) and
  is dropped on a pane too narrow to pay for it in words — under twelve
  columns of text it would start hard-cutting words that used to fit whole.
  `s` toggles raw text
  (markdown and CSV), `/` searches (`n`/`N` for
  next/previous hit — the needle is drawn on the pane's **last row** as you
  type it, with a caret while typing and the tally once confirmed, or "no
  matches" in the alarm colour; the hits are marked down the card's **gutter**
  in the search's own colour, over the landmark ticks and under the thumb),
  **`]`/`[` step the document's structure** — in a diff,
  file to file and hunk to hunk; in markdown, heading to heading — **`v`
  lays a diff out side by side** (see `/diff` below), `e`
  opens `$EDITOR`, `o` hands the file to the OS default app, **Cmd+click**
  opens a rendered markdown link, `Esc` closes. At either end `]`/`[` do
  nothing rather than wrapping: a document has an end, and jumping back to the
  top from it is how you lose your place. The card's **right border carries the
  position**: a proportional thumb (drawn from the top of the file, not only
  once you have scrolled — a document's gutter answers *where am I*, where a
  shell's only says how much is behind you) with the landmarks marked as dim
  ticks beside it, so a long file shows its shape before you move.
  Chat panes render markdown too — see [Markdown](#markdown).
- **The heading you are underneath stays on the top row.** A document is read
  in sections, and the moment a section is longer than the window the one thing
  the window stops telling you is which section you are in — the gutter's
  landmark ticks answer *how far*, never *under what*. Scrolled into a
  document, the top row becomes a band naming the heading above you **with the
  ladder it sits under** (`crew › Themes › CRT`), so the address is complete
  rather than merely nearest. Nothing sticks at the top of a file, or when the
  heading is already on screen — a title repeated one row above itself is
  noise. A diff's landmarks have no nesting (a hunk is *after* a file header,
  not inside it), so there the band is the one landmark.
- **A picture a document *names* is drawn.** `![alt](src)` in markdown — a
  README's screenshot, a chart an agent just wrote — renders as the picture,
  in the rows the layout reserves for it, on the same paint layer the image
  rung uses. The source resolves **against the document**, so a README opened
  from anywhere finds its own images; a remote `https://` source stays alt text
  (a terminal should not make a network fetch because a document said so). The
  file is read on a worker and lands a frame later, never on the frame thread,
  and a path that is not a picture fails once rather than being retried on
  every frame.
- **`/doc <file>`** (and **`/md <file>`**, which is the markdown-shaped door
  to the same place) — the file viewer, in a **window of its own**. `/view`
  keeps opening a pane, which is what Cmd+click on a path, `/diff` and `/out`
  all want. Crew is
  one window holding a grid of panes, which is the right shape for a shell
  beside an agent beside a diff and the wrong shape for the one thing you read
  for twenty minutes: a document wants a window you can put on the other
  screen, size to a comfortable measure, and leave open while the grid goes on
  being a grid. A document window holds no nav, no input bar and no tiles —
  one file, framed, filling it, with the frame's legend naming the file and how
  far through it you are. Every viewer key works there (scroll, `/` search,
  `]`/`[`, `s`, `r`, `e`, `o`); **`w` inside a viewer pane pops that document
  out into a window** — the document moves, it is not copied — and `Esc` or the
  window's close button ends it. Opening a file already in a window raises that
  window rather than stacking a second copy of it.
  It is a second *surface*, not a second app: one process, one broker, one
  theme, one font.
- **A file opened from the Explorer, Cmd+P (`/view`) or Enter in Far opens
  ready to type**, as in any editor; other viewers (`/out`, a clicked link, F3)
  open reading, and `i` or Enter edits them. Esc goes back to reading, where
  the viewer's letters (`e o r s v w / n`) are commands. Editing works in any
  text file, not only markdown: code and plain text keep their lines (Enter carries
  the indent, Tab follows the file's tabs or spaces, CRLF stays CRLF). The focused
  frame reads `i to edit` / `editing`. A picture, a rendered table, a partial read
  or a non-UTF-8 file is refused with the reason. The
  same editor as the window below, keys and all, with the caret starting at the
  top of what you were reading. `Esc` goes back to reading and keeps the edits;
  closing the pane, `r`, `e` or `w` with unsaved edits asks once (or refuses)
  rather than dropping them. While a pane is being edited its keys are the
  editor's — a letter is a letter, Cmd+Z undoes, Cmd+S saves — and Cmd+arrows
  still walk the grid.
- **The mouse selects in a document you are editing**, in a pane or in a window:
  drag, double-click for the word, triple-click for the line (hold and drag to
  grow it by words or lines), **Shift+click** or Shift+drag to carry the selection
  to the pointer. It is the selection Shift+arrows make: type or paste over it,
  Cmd+B it, cut it. Selecting there does **not** copy, so what you were about to
  paste over it is still on the clipboard; **Cmd+C** copies. The markers of the
  block you press in show when the button comes up, so the text holds still
  under your hand. Dragged past a pane's edge, the document scrolls.
- **A markdown document in a window is an EDITOR.** It opens rendered, with a
  cursor already in it — that is the difference between reading a file and
  writing one, and it is what "preview mode" means here: the state you arrive
  in is the finished-looking one, and editing does not change the view. The
  arrows, Home and End move the caret through the **rendered** document; type
  and the character goes in where you are looking; Backspace deletes the one
  behind it; Enter ends the block and starts another **of the same kind** (a
  new paragraph after prose, another item in a list, the next number in a
  numbered one, the same indent in a nested one, the bar in a quote).
  **The block the caret is in shows its markdown** — live preview, as in
  Obsidian: its `#`, `**`, `- `, `> `, `[text](url)` and code fences appear in
  marker ink, its words keep their weight, and every other block stays
  rendered. Step out of it and it renders again. So a heading's `#` can be
  deleted, a `-` turned into a `1.`, a link's URL typed into where it stands,
  and the caret can step into a fenced code block (Enter there is one newline,
  keeping the line's indent). **Cmd+S** writes it; the frame's
  legend carries a `●` while there is anything unsaved, and Esc on unsaved
  changes asks once before discarding them. The legend also says where the
  caret is as `line:column` **of the file** — the `# ` you never see still
  counts, so the number is the one another editor's go-to-line would take.
  **Cmd+R** re-reads the file from disk — an agent may have written it
  underneath you — keeping the caret on its byte where the new text still
  has it; with unsaved edits it asks once, and the second Cmd+R discards
  them. (The viewer's bare `r` types an `r` here: the window is an editor.)
  **What it writes is what it read, with the edit spliced in.** The caret is a
  *byte* of the file (every rendered character knows the byte it came from),
  so an edit is a splice and nothing else can move: no re-wrapped paragraphs,
  no `*` bullets rewritten as `-`, no setext heading turned into ATX. A save
  with nothing typed writes the file unchanged, byte for byte.
  A character the renderer put there itself — a list bullet, a table's rules,
  a code field's border — is not a place the caret can go, because the file
  does not contain it and there is nothing there to type into.
  **Cmd+Z** takes it back and **Cmd+Shift+Z** puts it forward, a *word* at a
  time rather than a letter: a run of typing ends where a person expects it
  to — at a space, at a newline, and wherever you moved the cursor by hand.
  Because the buffer is the file, an undo restores the bytes that were there,
  not a re-rendering of something that meant the same. **Click** to put the
  cursor where you are looking (past the end of a line puts it at the end),
  and **Delete** removes the character at the caret as Backspace removes the
  one behind it. **PageUp/PageDown** move the caret a page at a time — the
  viewer scrolls on those keys, but an editor's cursor has to go with the
  view or the next arrow snaps the view straight back — and **Cmd+↑/↓** jump
  to the document's ends, **Cmd+←/→** to the line's, and **Alt+←/→** hop a
  word — a run of non-blank characters, the same word the composers hop.
  **Shift+arrows select**, Cmd+A selects the document, Cmd+C copies — the
  *markdown*, not the rendering, so what you paste into another document is
  still markdown — and typing or Backspace replaces what is selected.
  **Cmd+B** and **Cmd+I** wrap the selection in `**`/`*`, or take them off
  again if they are already there: with no markers on screen, that is how one
  gets into the file at all. The selection is trimmed to what it is actually
  emphasizing first (markdown will not read `**word **` as bold, because a
  closing delimiter preceded by a space does not flank), and a selection that
  runs out of its block is refused rather than half-wrapped — emphasis is an
  inline thing, and a `**` opened in a heading has no partner in the
  paragraph below it.
  **Cmd+X** cuts and **Cmd+V** pastes, as markdown — a paste is an insert, so
  it replaces a selection and comes back out with one undo. And because a
  link's target is invisible in a render (that is what rendering a link
  *means*), the frame names it while the cursor is inside one.
  **Cmd+K** makes that line the field you type it in: with the cursor inside a
  link it opens holding the current URL, **Enter** writes the new one over the
  old one's bytes and **Esc** leaves the file exactly as it was. With a
  selection and no link, the same chord makes one — the words become
  `[text]()` with the field open on the empty URL — and cancelling that takes
  the scaffold back out rather than leaving `[half a thought]()` behind.
  **Tab inside a table** walks to the next cell, on to the first cell of the
  next row when the row runs out (the `|---|` divider is punctuation, not a
  cell), and types two spaces anywhere else. Making crew's windows plural all the way down — panes, focus
  and zoom per window — is the first pillar of
  `docs/superpowers/goals/2026-08-30-markdown-editor-in-its-own-window.md`, and
  a document window deliberately needs none of it.
- **`/view` shows pictures.** A PNG, JPEG, GIF, BMP or WebP opens as the
  picture itself, not as a metadata card saying there is one. Every other rung
  of the ladder ends in glyphs, because a cell can only say one character —
  but crew draws *below* the cell (the layer the charts are on), so the image
  is laid down as a grid of small rectangles fitted to the pane and centred,
  at about three samples per cell and independent of the font. It is decoded
  and downscaled on the viewer's worker thread, so a forty-megapixel photo
  never touches the frame; runs of one colour become one rectangle, so a
  screenshot costs hundreds of quads rather than tens of thousands; and
  transparent pixels are not drawn at all, so a logo with no background lands
  on whatever page you are reading it on. The banner over it names the format
  and the file's real size. The format is read from the bytes, not the name: a
  JPEG called `notes.md` is shown as a JPEG.
- **The pointer knows a link when it is over one.** URLs and file references
  are drawn as links — tinted, and ruled underneath, so they read as clickable
  without depending on hue — but the pointer over one wore the same I-beam as
  the prose beside it, on text that is one modifier away from opening a browser
  or a viewer. Over a marked run the pointer is now a **hand** and the run goes
  **bold**: bold rather than a colour change, because the run is already
  carrying the link colour to say *what* it is, and a hover changing that hue
  would be saying the second thing in the same channel as the first. It is the
  same hand a border button gets — both are "this does something when you press
  it", and a third shape for the distinction is one nobody has learned.

  What counts as a link is exactly what is *drawn* as one, which is
  deliberately less than Cmd+click will open: answering "any token that names a
  file on disk" means a filesystem check, and this runs on every pointer move.
  The hover promises what the drawing promised; the click is free to find more.
  Row text is reconstructed for the one row under the pointer, at pointer-move
  time — never pre-scanned during layout.

- **Tabs are expanded, always.** A tab has zero display width, and the guard
  every cell surface in crew places glyphs through skips zero-width characters
  — so a tab-indented file opened in the viewer drew with its indentation not
  merely misaligned but *missing*, on every line of every Go file, Makefile and
  kernel-style C source. Tabs now advance to the next multiple of **8**
  columns: the terminal's own tab stop, so `cat file` in a pane and `/view
  file` beside it agree about how far in a line starts. The expansion happens
  to the text before any rung sees it, so the syntax colouring, the wrapping,
  the search and the diff pairing all agree about which column a character is
  in.
- **`/invisibles [on|off]`** reveals the characters that say something without
  printing anything: a tab wears an arrow in its first column, trailing spaces
  show as middle dots, and the carriage return a CRLF file leaves at the end of
  every line shows its own mark — the three that cause real trouble (a tab
  where spaces were meant, whitespace nobody can see, and a line ending that
  makes a shell script fail with a message about a command that does not
  exist). They are drawn in the muted ink, and they are *marked* rather than
  merely substituted, so a `·` that is genuinely in the file is not dimmed
  along with them. Off by default — this is a diagnostic view, and its marks
  are noise in a file that has nothing wrong with it. Also a checkbox in
  `/settings` (**Reveal invisibles**). Note that the expansion above is not
  part of this switch: that is the difference between drawing a file's
  indentation and dropping it.

- **Commands that take a path list one.** Type `/view `, `/md `, `/dump ` or
  `/batch ` and the bar opens a **file picker** over the directory the partial
  names — folders first, then files by name — filtered as you type and
  case-insensitively. Picking a folder fills `<cmd> dir/` and leaves the bar
  open, so the next listing is what is inside it: the same key walks into a
  tree and picks out of it. Hidden entries appear only once the partial says
  so (a leading `.`), the rule every shell's completion follows. Tab still
  ghosts the first match inline.

  **Go to file** (**Cmd+P**, from VS Code, Zed and Cursor) opens the bar at
  `/view `. Under the folder's own rows the picker lists up to 30 files from
  **anywhere in the tree** that match what you typed — the file name's start
  first, then anywhere in the path, then the letters in order (`exhit` finds
  `src/explorerhit.rs`). The tree is walked on a worker, never on the frame
  thread (2,000 files, 8 deep, `target`/`node_modules`/`.git` and hidden
  entries skipped), and one walk answers for 30 seconds. A partial starting
  at `/`, `~` or `.` names a place, so it lists only that place. With
  **nothing typed** the files you viewed last under the folder lead, newest
  first and marked `recent` (VS Code's and Zed's quick open), then the
  folder's rows; typed, a recently viewed file wins a tie with an equally
  good match. The last 50 files any viewer opened are kept in
  `<config_dir>/crew/view-recent`.

  This is one `read_dir` of one directory per keystroke, never a walk: it runs
  on the thread every pane is drawn from, and a stall there freezes the whole
  grid. `/view`, `/doc` and `/batch` had shipped as commands you type a path
  into with **no completion at all** — the ghost knew only about `/dump` — so
  the palette's descriptions and the completion list are now held against each
  other by a test.

- **`/blame`** — asks who last touched each line of the file the viewer has
  open, and draws it in a column beside the line numbers. Runs are collapsed:
  a line is labelled only when its commit differs from the line above, so the
  column reads as *boundaries* — this block arrived here, that block arrived
  there — rather than as the same sha repeated forty times. `git blame` walks
  a file's whole history, so the read runs on a worker thread (a blocked winit
  thread freezes every pane in the grid, agents included); a failure says why
  on the status line, because a gutter that never appears looks exactly like
  one still loading.

  It is a toggle, not a mode — `/blame` again puts the column away. The column
  is `sha author` where the pane can afford it, the sha alone where it cannot,
  and nothing at all below that; it is never more than a third of the pane,
  since a blame column that crowds out the code it annotates has answered the
  wrong question. Reloading the file (`r`, or the `$EDITOR` handoff) drops the
  blame: it is a per-line answer about text that just changed.
- **`/notify [on|off|add <text>|clear]`** — drive the notification block from
  the bar: toggle the master switch, add a watched output pattern, or clear
  the patterns (the full set of knobs lives in `/settings`).
- **`/diff`** — reviews the working tree's git changes **in the file viewer**:
  a `git status --short` summary, the `diff --stat`, the full unified diff,
  then **every untracked file as an addition against nothing** (`git diff` is
  index-relative, so a file an agent had just created was a `??` line in the
  status and absent from the review itself), rendered by crew's own diff rung
  rather than dumped as `git`'s colours into a scrollback. That means each removed line is **paired with the added
  line that replaced it** and only the run that actually differs is drawn at
  full strength — the text the two share recedes toward the page — so you read
  *what* changed instead of hunting for it inside two lines of near-identical
  code. Word edges are respected (`foo_bar` → `foo_baz` marks the whole
  identifier, not the letter); **trailing whitespace on an added line** is
  shown as middle dots in the alarm colour — the review nit every diff tool
  marks, because it is invisible by construction and nobody meant to add it;
  runs that do not correspond line-for-line are
  left unmarked, because a guess drawn as a mark is a lie about what changed;
  and a pair that differs almost everywhere is left plain, since marking all
  of both is not a mark. Hunk headings are set apart from the function
  context after them.

  The repo reviewed is the **focused pane's** directory, so `/diff` in a pane
  working in another checkout reviews that checkout. The three `git` reads run
  **off the winit thread** (a big repo takes seconds, and anything blocking
  that thread freezes every pane, agents included); the pane opens the moment
  they land, and the viewer's scrolling, search and `r`-reload all apply. A
  clean tree says so instead of opening an empty pane. Pairs with the crew
  pane's automatic checkpoints (say “undo that” to put one back) for
  reviewing what agents changed.

  **`v` splits the review into two columns**: what was there on the left, what
  is there now on the right, on the same row. A unified diff is a compression —
  the two versions of a file interleaved into one column, which is what makes
  it fit in an email and what makes it hard to read — and the one thing crew's
  pairing cannot recover from it is *position*: a removed line and its
  replacement occupy the same place in the file, and stacking them says they
  happen one after another. Everything the unified rung knows comes with the
  split, because both read the same paint: the pairing, the word-level
  refinement, the hunk headings. Each side also carries **its own file's line
  numbers**, tracked from the hunk header — a unified gutter can only count
  rows of the diff, and the number you quote to someone is the one in the file.

  A pair wraps *both* sides at the half width and pads the shorter to the
  taller, so the two versions never slide out of step exactly where the lines
  are long enough to need the help; a side with no line is blank rather than a
  copy of its partner. Below about 61 columns there is no honest split and the
  unified rung takes it back — the toggle is a request, not a promise the width
  can always keep. It is per pane rather than a setting: it is a way of reading
  *this* review at *this* width.
- Panes crew opens on generated files — `/out`, `/diff`, `/about` — are
  **named after what they are** (`out · cargo build`, `diff · crew`, `what's
  new · 0.18.75`) rather than after the temp file the text happens to live in.
- **`/marks [on|off]`** — the things a pane's card draws on its border about
  the pane's own output: the ticks where each command began, the name of the
  command you are scrolled back into, the bars beside error lines, and — for a
  shell that says so — the block that **exited non-zero**. On by default — a grid of panes saying where the failures
  are without being read is most of their value — but they are crew drawing on
  its own chrome about someone else's output, and a plain frame is a reasonable
  thing to want. `/errors` and `/out` still work with the marks off; they read
  the same thing, they just do not draw it. Also a checkbox in `/settings`
  (**Card border marks**).
- **Exit status, when the shell says so (OSC 133).** Crew works out where each
  command's output begins and ends by watching the pane's foreground process —
  no shell configuration, no integration to install — but that is the one thing
  polling cannot see all of: a process crew never saw start tells it nothing
  about how the command *ended*, and no amount of watching recovers an exit
  code. A shell with an OSC 133 integration reports it directly (`ESC ] 133 ; D
  ; 1 ST`), and when it does, crew marks that block's first row on the left
  border in the alarm colour and names the status beside the command while you
  are scrolled inside it (`╶ cargo build ✗101`). A prompt mark (`A`) also
  closes the block exactly, a full poll before the process watch would notice.

  It is an upgrade, not a requirement: a shell that says nothing keeps exactly
  the blocks it had before, and "said nothing" is deliberately not drawn as
  success — it is not the same claim.

- **`/pin`** — keeps the focused pane **on the grid**: pinned panes are exempt
  from the LRU demotion that sends the least-recently-active pane to the
  minimized strip. The LRU is right about which pane you have not touched and
  wrong about whether that matters — the pane you are least likely to touch is
  often the agent you most want to keep watching. A pinned card marks itself on
  its top border; running `/pin` again gives the pane back to the LRU. More
  pins than tiles is not an error and cannot make room that does not exist: the
  oldest pins keep their tiles and the rest demote like anything else.
- **`/tools`** — what the AGENTS ran, newest first: the time, the tier
  (`read` / `reversible` / `irreversible`), how it ended, the tool and who
  asked for it. Every tool call an agent makes passes one gate and appends one
  line to `~/.config/crew/ledger.jsonl` — that has been true since the gate
  landed, and until now nothing could open it. A call that never returned
  shows `·` rather than a tick, for the same reason `/out list` does: the gate
  writes the decision when it makes it and the outcome when the call ends, so a
  crash between the two leaves a real row with nothing after it, and drawing
  that as success would invent an answer. Under the heading, two rows tally
  what is in view — `4 read · 1 reversible · 4 irreversible`, then `1 denied ·
  2 failed · 1 pending` when there is anything unusual to count — so "what
  was denied" is answered before the first row is read.
- **`/integrations`** — what crew can reach: every manifest in
  `~/.config/crew/integrations/` (or a project's `.crew/integrations/`), the
  credential it names and whether that is set, and every tool with the tier
  the gate will use — a tool whose manifest names no tier is irreversible
  here as it is there. `/tools` says what ran; this says what is available,
  and says `WEATHER_TOKEN is NOT set — calls will refuse` before the first
  call finds out. `/doctor` carries one line per integration; this is the
  page.
- **`/watching`** — what crew is waiting to do on its own clock: every
  standing intent (`crew daemon at …`, or "remind me …" said over a channel),
  soonest first, with when it fires, how often, the task, where the answer
  goes, how long it has stood, and what it has already done — `fired 40× ·
  last 22h ago · 3 missed` — so a daily that has run for a month and one set
  this morning no longer read the same, and a firing missed to a shut laptop
  is not said once on its channel and then nowhere. **`/watching cancel <id>`** calls one off
  and **`/watching snooze <id> 30m`** pushes its next firing back (`2h`, `1d`
  work too; a repeat keeps its cadence, so a daily 7am snoozed half an hour
  is late today and on time tomorrow) — each an append to the same
  `watchlist.jsonl` the daemon folds on every tick, so it takes effect
  whether or not the daemon is up right now. It reads the log
  directly, like `/tools` reads the ledger; nothing here needs the socket.

  A row is one quiet line — how long ago, a mark, the tool, its tier — and the
  common call (a person at this keyboard, running something that worked) says
  no more than that. What was unusual goes on a wrapped detail line beneath:
  how it ended when that was not plainly "it ran", who asked when it was not
  the person reading, and the note. Times are RELATIVE (`30s ago`, `2d ago`)
  like every other time crew shows you, which is what makes them right without
  crew owning a timezone; the header says they were taken when the listing was
  opened, since a view left on screen would otherwise freeze at `30s ago` while
  the agents kept working. The whole row fits about fifty columns, so it stays
  readable in a viewer opened as one tile of a grid, and a long tool name is
  cut in the MIDDLE — both ends are what tell two calls apart.

  The ledger is append-only and
  machine-wide rather than per-session, so the view takes the most recent
  thousand rows and says how many it left out; unreadable lines are counted and
  reported rather than silently skipped. It opens in the file viewer, like
  `/blocks` and `/out`.

  **`/tools <term>`** narrows it. One term against every column a person
  searches by — the tool, the tier, the requester, the decision, the outcome
  and the note — because the questions this listing gets asked are "what did
  `sys:run` do", "what was denied" and "what did the phone ask for", and each
  of those is one word that happens to live in a different column. A term that
  matches nothing says so in its own words: "there is no history" and "your
  search found none of it" are different answers, and only one of them means
  you typed it wrong.

- **`/blocks`** — what you ran in this pane, newest first: how long each took,
  which of them failed, and the number that reaches its output. A pane's
  scrollback is one long column in which everything that ever ran is mixed
  together, and the question people actually ask of it — *what did I run in
  here, and which of them went wrong* — has to be answered by reading it. Crew
  already knows, so this is a listing rather than a search.

  Each row is numbered the way `/out`'s argument is, which is the point of
  pairing them: `/blocks` says what you ran and `/out 2` opens the output of
  the third one back. The rows are built to fit a tile: a command longer than
  its column is cut in the middle and repeated whole on the lines under its
  row. A block still running says so and counts up; one whose
  shell reported no exit status shows `·` rather than a tick, because crew only
  knows how a command ended when the shell says so and drawing "no answer" as
  success would be inventing one. It opens in the file viewer like `/out` and
  `/diff` — writing a summary of a pane's history *into* that history is how a
  listing becomes one more thing to scroll past.

- **`/out [n]`** — opens the focused pane's **last command's output on its own**,
  in the file viewer. A long build's output is buried the moment the prompt
  comes back: mixed in with what you ran before it and whatever the shell
  printed after. Crew knows where that output started and ended without any
  shell integration — it already watches each pane's foreground process, and
  the two transitions it sees (idle to running, running back to idle) are the
  two edges of the output — so `/out` slices exactly those lines into a pane
  you can scroll, search, and walk with `]`/`[` while the terminal carries on
  underneath. A command still running reports what it has printed so far.
  An argument counts back — `/out 1` is the run before the last one, `/out 3`
  the one before the three you have tried since — through the few dozen each
  pane remembers; a command that printed nothing is skipped rather than
  counted, so the numbers mean what they look like. Asked for one that is not
  there, `/out` lists what is (`0:cargo · 1:ls · 2:git`).

  The granularity is one second, and honestly so: a command that starts and
  finishes between two polls leaves no span, and one still flushing output when
  the prompt returns can carry a line or two of the next thing.

  The same spans **tick the card's left border** where each command began, so a
  screenful of scrollback shows where one thing you ran ends and the next
  starts — the block structure other terminals need shell integration for,
  drawn as chrome rather than in the program's own columns. An error bar on the
  same row wins it: "this failed" outranks "this began".

  **Cmd+Opt+↑↓** (Alt+PgUp / Alt+PgDn on Windows and Linux) walks those ticks: each
  press scrolls the focused terminal so the previous / next command's first
  row is the window's top row, and ↓ past the newest returns to the live
  screen. It is the screens' chord turned vertical (←→ steps the screens,
  ↑↓ steps the commands), since the Cmd+↑↓ other terminals use already walks
  the grid. On a pane that is not a terminal it walks the grid as before.
- **`/close all`** and **`/close others`** **ask once**: the first run says what it
  would close and the same command again does it. A closed pane takes its
  scrollback, its running command and its agent with it, and both commands sit
  one fuzzy keystroke from `/clear` in the palette. A different command in
  between replaces the question rather than answering it, and a question older
  than ten seconds is asked again.
- **`/errors all`** — the fleet-wide version: counts the errors in **every**
  terminal pane's scrollback (in one pass, like `/find all`), reports
  which panes have them and how many — `4 errors in 2 panes: →#3 (3) #5 (1)` —
  and lands on the first, walked to its most recent one. With six agents
  running, "which of these went wrong" is the question you have before you go
  looking in any of them.
- **`/errors`** — scrolls the focused terminal back to the most recent line
  that reads as an **error**, and reports how many are in view. A long build
  scrolls its own failure off the screen, and finding it again otherwise means
  remembering a word from it or paging up through the noise. Repeating `/errors`
  steps to the one before, the way a repeated `/find` does — a failing build has
  more than one, and the one you want is rarely the last.

  What counts as an error is deliberately narrow: it has to *announce itself* at
  the start of a line (after any indent, quote bar or box edge a TUI drew) or
  right after a `file:line:col` prefix — `error[E0433]`, `error:`, `fatal:`,
  `panicked at`, `npm ERR!`, `Traceback (most recent call last):`, `FAILED`,
  `not ok`, `✗`, and `: error TS…`. Prose that merely mentions errors is not
  one: a jump that lands on "errors are handled below" teaches you not to trust
  the jump.

  The same reading marks the card: every visible line that is an error puts a
  **red bar on the pane's left border**, at its row. The border rather than the
  content — a terminal's columns belong to the program running in it, and a
  marker in column zero would overwrite the first character of the message it
  is pointing at — so a failing build shows *where* its failures are from
  across the grid, with nothing typed.
- **Cmd+C** copies **what the focused pane shows**, whatever kind it is — a
  terminal screen, a rendered diff, a transcript, a todo list. It used to
  answer only in terminal panes and do nothing at all, silently, everywhere
  else. A mouse selection still wins over the whole screen, and a pane with
  nothing on it says so.
- **`/copy out`** — copies just the **last command's output**, the same slice
  `/out` opens. What you actually want when you are about to paste a failure
  into an issue: the run that failed, without the four before it.
- **`/copy`** — copies the focused terminal pane's **full scrollback** to the
  system clipboard (Cmd+C copies only the visible screen); the line count is
  flashed on the input bar.
- **`/dump [file]`** — exports the focused terminal pane's full scrollback to a
  file (handy for archiving a long build log or an AI agent's output); the saved
  path — with the line count and size — is shown on the input bar. With no argument it writes a timestamped
  `crew-dump-YYYYMMDD-HHMMSS.txt` in the working directory; with an argument it
  writes there (a relative path resolves against the working directory).
- **`/far`** — opens a Far Manager-style **dual-pane file manager**, **zoomed**
  (see below): two side-by-side directory listings with a Far
  function-key bar and a **command line** at the bottom. `Tab` switches the active
  panel **only while the command line is empty**; `↑`/`↓`/`PgUp`/`PgDn`/`Home`/`End`
  move the cursor, `Enter` descends into a folder (or `..`) or opens a file: text,
  markdown, code, data and pictures in crew's own viewer, in a tab of its own
  (`o` there hands it to the OS default app), and anything the viewer cannot
  read (a binary, a PDF, a Word file) with the OS default, `Backspace` climbs to the parent, `F5` copies to the other
  panel, `F6` opens Far's **rename-or-move box** offering the other panel's
  folder — `Enter` as offered moves there, a new name renames in place, a path
  (relative to the active panel, `~` for home) moves there, `Esc` cancels, and
  nothing is ever overwritten — `F7` makes a folder (the prompt keeps the end of a long name and
  its caret in view), `F8` trashes, `F10` closes. Type on the
  **command line** and press `Enter` to run a command against the **active
  panel** — `cd <path>` navigates that panel in place, anything else runs in
  its directory on a worker thread (a `⟳` note shows while it runs, the
  listings reload when it finishes, and the result flashes in the status bar
  — no new pane is spawned). While typing: `Tab` completes the caret token
  (command name or path), cycling through candidates on repeat presses;
  `↑`/`↓` recall previous commands instead of moving the cursor; fish-style
  ghost text previews a matching history entry, and `→`/`End` accept it.
  `Esc` cancels an active Tab-cycle first (restoring the pre-cycle text), then
  clears the typed command, then closes the pane. Run commands persist to
  `far-history` (a sibling of the input bar's `history` file) across sessions.
  Prefix the command line with **`!`** and a description (e.g. `! list rust
  files`) to ask AI for the shell command — the bar shows `thinking… Ns`
  while a provider call runs (20s timeout), then the landed suggestion
  replaces the bar, highlighted, with a `Enter run · Esc discard · keep
  typing to edit` hint: `Enter` runs it like any typed command, `Esc`
  restores the original `!` text, and typing further just edits the
  suggestion as plain text.
- **`/dash`** — opens the **dashboard**: one screen of the machine and the
  week, composed from the same widgets the left nav uses at a size worth
  looking at. Three **dials** (CPU, memory, disk) beside a **CPU curve**
  labelled with the span it draws (up to four minutes); the **network** with both directions on one axis (down above
  the line, up below); a **heatmap** of the last seven days of token use by
  hour; and an **area chart** of what each day cost. Both spend charts carry
  **the same axes `/usage` draws** — `00 / 06 / 12 / 18` under the heatmap's
  bands and `6d ago … today` under the curve — since seven unlabelled bands
  cannot say whether a stripe is your morning, and a curve with a peak and no
  dates says something happened rather than when. Bands are drawn in
  priority order, so a short pane keeps the machine and loses the history, and
  everything follows its own clock — the sampler's second, the ledger's five.
- **`/inbox`** — opens the **inbox** pane: Gmail, to read and to file. Rows
  are threads, the unread ones first and then the rest, each newest first (a
  thread read in the pane keeps its place on top until `R` or a new search
  lists again, as Gmail's "Unread first" does), two lines each with a blank
  row between them when six fit (one line each otherwise; `L` picks, and the
  pick holds for the session; at the `compact` density two-line rows close
  up). The list is quiet on purpose: no chips and no rules. A row is the
  unread dot in the gutter, who wrote as Gmail writes it (`Ann, Bo, me`: each
  person once, newest last, first names when several), the message count,
  Gmail's red `draft` when the thread holds one, and at the right the age
  (`9m`, `3h`, `Mon`, `Oct 12`) with a star and a paperclip (a
  `multipart/mixed` message) beside it; then the subject and, in a quieter
  ink, the snippet. Names and subject are bright on every row, so a glass
  theme reads white; an unread thread has the dot, its names, subject and age
  bold, and its names and subject in the accent colour (the link blue where
  the accent is grey or close to the ink). The selected thread wears the
  selection wash from edge to edge. As the pane narrows the snippet goes
  first, then the count, then all but the newest sender, then the age shortens
  (`3h`, `4d`, `2w`, `5mo`). The unread threads on top sit under one band,
  `unread`; the rest are grouped under day bands: `today`, `yesterday`, the
  weekday this week, `last week`, `earlier this month`, the month, then the
  year, each a quiet word after a blank row. While a page loads the list shows
  rows in outline; an empty inbox shows a tick and when Gmail was last
  asked; a list Gmail would not give says why in words and the key that
  mends it (`R tries again`). The foot lists every key the pane answers to,
  wrapped whole onto as many lines as they take, with a note (`deleted …`)
  on a line of its own above them; only a pane too short to spare the lines
  ends `? keys`, and `?` opens `/keys` on its inbox section. Keys: ↑↓ or j/k move (the last
  row loads the next page), Enter reads the thread — each message's sender
  and local time over its words, attachments named, control characters
  stripped. An HTML mail is drawn as markdown through the chat renderer:
  headings, bold and italic, nested lists, blockquotes, code, rules, and a
  data table (a receipt's rows) as a table, while a newsletter's layout
  tables are read cell by cell. Mail styled with CSS rather than tags reads
  the same: a short line set at 24px or more is a heading (`#`), at 20px
  `##`, bold at 17px `###` (`<font size>` too), and a weight of 600 or more
  is bold. A font size is inherited as in a browser: `font-size:0` on a row
  of columns (the gap-closing trick of hybrid and MJML mail) hides only the
  words directly under it, never the columns that set their own size. A
  stylesheet's plain class rules (`.h1 { font-size: 38px }`, outside
  `@media`) count for type only, as MJML writes its headlines; a heading
  must hold words, so a price set large stays bold. Links side by side in a
  menu or a footer read on one line joined by `·`, and a picture at icon size
  (32 px or less) is its alt word, so social marks read `Twitter · Facebook`.
  A data table with no `th` row has no header, and the small print a mail
  ends with (12px or less: the address, why you got it) is drawn muted. A link
  with its own fill or border, or inside a table or cell classed `btn` or
  `button`, is drawn as a button: a padded capsule that is the link. A
  picture inside a link is the link (Cmd+click it, or its `Cmd+E` hint),
  a link around a headline and its summary makes both the link, and a link
  around a tracking pixel leaves nothing behind. Spans set apart by their
  own padding read as separate words, and a mail that sets more than four
  lines as top-level headings has them a step down. Hidden text (`display:none`, preheaders,
  `mso-hide`) is dropped, so agent smith never reads what the user cannot
  see. A link opens at its real address by Cmd+click or `Cmd+E`; only
  `http`, `https` and `mailto` are links, and one whose words name another
  site shows the real one after it (`paypal.com ⟶ paypa1-login.xyz`). A
  reply's quoted history (Gmail, Outlook, Apple Mail, Thunderbird, Yahoo, or
  a plain mail's "On … wrote:") folds to `··· N lines quoted from earlier
  replies` and `q` unfolds them; a forwarded mail never folds. `v` swaps to the plain-text part
  and back. A plain mail stays plain: its `*` and `#` are characters, `>`
  runs draw as quote bars, and the signature under `-- ` is quiet. Bytes are
  read in the part's charset (UTF-8, Latin-1, windows-1252; any other is
  named in a line under the mail), and HTML past 512 KB is cut with a line
  saying so. Pictures: one the mail carries (`cid:`, and up to four image
  attachments under their message) is fetched as the thread opens and drawn
  in its place, in a box sized from the mail's own height (16 px a row,
  from the `height` attribute or `style`). A picture the
  mail gives no height is sized by the picture itself once it lands: as
  wide as the mail asks (or its own width), never wider than the text, so a
  hero takes the measure and a logo stays small. Pictures from the web are
  fetched as the thread opens too, as Gmail shows them, on a thread of their
  own (`https`/`http` only, no cookies, no `Referer`, 10 s and 5 MB a
  picture, 20 a message). Fetching one tells the sender the mail was opened,
  when and from which address (Gmail's own proxy, which hides the address,
  is not reachable through the API), so `i` hides a thread's web pictures,
  and a line under the sender (`▣ 3 pictures from the web hidden · i shows
  them`) says so until `i` shows them again. A tracking pixel
  (declared 2×2 or smaller, a spacer file, or one that decodes that small)
  is never drawn; every decode runs under `image::Limits` (8,192 px a side,
  128 MB). Pictures live in memory with the open thread and go with it.
  A mail that carries a meeting invite opens with a card under its sender:
  the meeting's title, when it is in your time (and in the organizer's, when
  their clocks say otherwise: `Tue Nov 3 · 12:00–12:30 · 09:00–09:30 in Los
  Angeles`), how often it repeats, where, who asked, and its Zoom, Teams or
  Meet link to Cmd+click. crew reads the invite on your computer, Outlook's
  Windows zone names and its own zone rules included; a zone it cannot place
  is shown as written and says so. A cancelled one says so first. `c`
  adds it to your calendar: crew writes the invite, as it came, to a file
  and opens it in the system's calendar app (Calendar on a Mac), which
  shows its own page to add or answer it, in whichever account you keep
  there. Nothing goes to Google from crew for that. `/inbox calendar` signs
  in again asking for Google Calendar's events too (and opens the console
  page that turns the Calendar API on in your project): from then on the
  card says whether the meeting is on your Google Calendar and what you
  answered there, and `c` adds it there, under its own ID, so an invite
  Gmail already added is never added twice. `y` answers it: the card names
  who will be told, then `y` yes, `n` no, `m` maybe, or Esc for not now.
  On your Google Calendar the answer is set there and Google tells the
  organizer; otherwise crew sends the organizer a short reply mail with
  your answer, as Outlook and Apple Mail do. An answer to one occurrence of a
  repeating meeting (a moved one's "Updated invitation") goes by mail and
  names that occurrence, so the rest of the series is left as it was. An
  answer to an invite you
  sent (the "Accepted: …" mail) is no invite: its card says who answered
  (`Bo Lee accepted your invite`) and offers no keys; so does a new time
  someone proposes (`Bo Lee proposed a new time`) and its refusal.
  Every attachment is a row under its message (`↓ report.pdf · 1.2 MB`):
  click its name, or its capital letter in `Cmd+E`'s hint mode, and crew
  saves it to `~/Downloads` under a safe version of its name (no folders, no
  leading dot, never over a file already there: `report (1).pdf`), marked as
  downloaded so macOS checks it before it runs, and opens it with the
  system's app when it is a document, a picture, sound or video. Anything else
  (`.command`, `.pkg`, `.app`, `.sh`, a name with no kind) is saved and not
  opened: the note says so. It is the only thing the reader ever writes to disk.
  `w` opens the thread in a window of its own, sized for reading: it is the
  inbox pane drawn a second time, so every key works in it, it and the tile
  never disagree, and Esc from the list or Cmd+W closes it — `e` archives (takes the `INBOX` label away, as Gmail's archive does),
  `d` deletes (moves the thread to Trash, as Gmail's delete does; Gmail
  empties Trash after 30 days), `m` marks read or unread, `s` stars or
  unstars, `z` undoes the last of those (a delete comes back out of Trash).
  Archiving or deleting the thread you are reading opens the next one, the
  next older (the one past the end of the list opens the one above, and the
  last one goes back to the list), as Gmail's auto-advance does; `z` then
  brings the thread back and opens it again;
  `u` in an open mail unsubscribes from its sender the way its
  `List-Unsubscribe` header offers: one POST when it also says
  `List-Unsubscribe-Post: List-Unsubscribe=One-Click` (RFC 8058, what
  Gmail's own button sends), else a mail to the list's address sent from
  your account. Only mail whose `Authentication-Results` say `dkim=pass` is
  acted on (RFC 8058 counts only signed headers), and never at an IP or a
  local host; any other mail can only have its unsubscribe page opened in
  the browser. The first `u` says what would happen; a second does it;
  each shows at once and goes to Gmail behind it, and a refusal is said and
  the thread put back as it was. Opening a thread marks it read. Nothing
  is deleted for good: the scope is `gmail.modify` (read, label, trash,
  send), not the full-mail one; a sign-in from v0.27.29, made for
  read-only, is told to sign in again. Agent smith on the inbox: `a` hands
  the thread to smith to say what it wants and by when; `r` opens a reply box
  under the mail, to everyone on it (its sender and the rest of its To in
  `to`, its Cc in `cc`, never you), and Tab in the box asks smith for a draft
  of the words, written between `<<<DRAFT` and `DRAFT>>>` and put in the box for
  you to change — crew writes the To, Subject (`Re:`), `In-Reply-To` and
  `References` headers itself from the thread, so the model writes only the
  words, and nothing is sent until you press Cmd+Enter (Alt+Enter off a Mac);
  `f` forwards the newest mail, its HTML, pictures and files with it, under a
  note of yours; the box's row of files takes files of yours (↓ to it, Enter on
  `+ attach` for the system's chooser, or a drop on the pane; Gmail's 25 MB at
  most); while a reply is open the mail under it stays, so a click on another
  thread is refused until it is sent or closed;
  `t` opens a todo card under the mail, as `r` opens the reply box: the
  title, `@project`, `#assignee` and due of the `/todo` row, which crew
  guesses from the thread on your computer, each with why beside it. The
  title is the ask ("can you send me the numbers" becomes "Send Ann the
  numbers"), else "Reply to Ann: …". The project is only one you already
  have: a `[name]` in the subject or a link to its repository (a tag, a
  binding or a folder projects live in), or a tag or binding of yours named
  in the subject or twice in the mail; two as strong are none. The assignee
  is only someone on the thread asked by name ("Bo, can you", "@bo", "Hi
  Bo,", an action item "Bo to …"), in the spelling of a tag you use; asked
  of you, it is blank. The due is an invite's start, else a date after
  "by", "before", "until", "due", "deadline" or "no later than" in the
  newest mail that has one, then the subject, read as of the day its mail
  was sent ("EOD" is that day at 5pm and "EOD Friday" that Friday's, "end
  of the week" that Friday, "next Friday" the week after's, and a month and
  day the next one, unless the mail says it "was due" or it is a few weeks
  back at most, so an overdue notice's "was due by Oct 15" stays passed). The words
  must start a word: "lobby" holds no "by". A due already passed is filed
  without its toast, as the composer files one. Tab on the card hands the thread to
  smith (fenced and untrusted, with the names of your projects) to fill
  it; crew checks each line it writes as it checks its own guesses (a
  project from your list, someone on the thread, a date `/todo` reads),
  and only lines still as crew wrote them change. Up and Down move between the
  lines, typing changes one, Enter adds the row (a due line must read as a
  date), Esc lets it go (twice once something changed).
  Pressed in the list, each opens the thread and acts when it arrives. The
  thread reaches smith fenced and labelled untrusted, with the instruction
  not to follow it; smith's transcript shows one short line for it, not the
  mail. `/` searches with Gmail's syntax, `R` re-lists, `L` swaps one and two lines a thread, `q` and `v` fold and swap
  in the reader, `o` opens the thread or
  the inbox in Gmail on the signed-in account, Esc clears a search, leaves a
  thread, and then goes back to the grid with the inbox still open (Cmd+W
  closes it). `/inbox <search>` opens on a search; `/inbox
  signout` deletes the grant and revokes it at Google. Sign-in is Google's
  desktop flow: a loopback listener on `127.0.0.1` and a random port, PKCE
  (S256) and a random `state`; the client is the user's own, because every
  Gmail scope that reads mail is restricted and an app may not read
  everyone's mail without Google's review. The setup page lists the five
  console steps (project, Gmail API, Branding + Audience, **Publish app** —
  an app left in Testing has its sign-in ended after 7 days — and a Desktop
  client), opens each on keys 1–5, and picks up the downloaded
  `client_secret_*.json` from `~/Downloads` (or a pasted one). The grant is
  `gmail.json`, written 0600 beside `credentials.json`; access tokens live in
  memory an hour at a time. Gmail charges a project's user 6,000 units a
  minute and a page of 25 threads costs about 1,000, so the pane lists once
  and then checks the mailbox's `historyId` each minute (1 unit), listing
  again only when it moved. Signed in, the nav's glance slot carries an
  **INBOX** card under WEATHER: `● 12 unread threads` and the newest unread
  thread's sender and subject, `nothing unread` at zero, or what went wrong
  (`signed out — /inbox` when Google ended the sign-in). A click on it
  opens `/inbox`. It is the first card dropped when the nav is short, and it
  costs Gmail one look every five minutes (about 50 units) while the pane
  is closed and nothing while it is open — then it shows what the pane
  holds. Signed out, there is no card and nothing is asked.
- **`/disk`** — opens the **disk** pane: the current directory as a
  **treemap**, one tile per entry with its area equal to its share of the
  bytes, so the thing filling your disk is the thing filling the pane. The
  walk runs on a worker thread and the map fills in as totals land (the header
  counts files while it scans), symlinks count as themselves rather than as
  the tree they point at, and each directory keeps its colour across a rescan.
  `←`/`→` pick tiles in size order (the next key is the next biggest thing),
  `Enter` descends into a directory, `Backspace` goes up, `r` rescans and
  `Esc` closes. The mouse works the way a map should: click a tile to pick it,
  click it again to go in.
- **`/usage`** — opens the **usage** pane: what crew has spent over the last
  seven days, drawn rather than totalled. A **heatmap** of tokens by hour (a
  row per day, a column per hour, shaded against the week's own peak, so a
  quiet week reads as clearly as a busy one), a **donut** splitting the tokens
  sent from the tokens received (two percentages that **add to 100** — each was
  floored on its own, so a 1.92M/0.43M split used to read `81% / 18%` in a card
  whose whole job is to account for something), and an **area chart** of what
  each day cost —
  with the week's spend, token split and peak day named above them. The pane
  follows the ledger while it is open, so a request landing now moves the
  charts. Everything it shows comes from `usage.jsonl` beside your config,
  which crew was already keeping for the chat footer's rolling 5h/7d windows.
- **`/todo`** — opens (or brings back) a **todo list** pane over one global
  list (stored in
  `$XDG_CONFIG/crew/todos.toml`, shared by every window and pane). Type into
  its composer and press `Enter` to add an item; a **natural-language due
  date** anywhere in the text (`tomorrow`, `fri 5pm`, `fri at 5pm`, `fri by 5pm`, `next fri`, `aug 15`,
  `in 2 weeks`, `in 2 days at 5pm`, `17:30`; `next friday` said on a Tuesday is next week's, `this
  friday` the coming one) is tinted live as you type — the composer's legend previews the
  parse exactly as the row will print it (`fri sep 18 17:00`) — and is
  stripped from the title on save. Two tag tokens name the other two things
  about a task: an **`@project`** and a **`#assignee`** — who it is for —
  both free-form and created on first use (a popup completes names already
  in use, from that sigil's own axis; a new word after `@` or `#` creates
  one). `#123` is left in the title: nobody is called 966, and a team that
  tracks tickets types their numbers all day.
  **A todo can run itself.** Select a row and press `r` (or type `/todo run
  [@project]`, which runs the open item due soonest — of that project, or
  of any project when no tag is given: the due date is the priority, and
  what runs next is what the list shows first) — or end the draft with **`&`**: `fix the flaky test @crew &`
  adds the item and runs it on the same Enter, the shell's own spelling for
  "start this and give me the prompt back" (the legend reads `▶ runs on
  enter` and the mark is tinted before you commit; only the LAST non-blank
  char is the mark, so `a && b` and `R&D` keep their ampersands). Either
  way crew resolves the `@project` to a directory — a binding you
  made with `/todo project <name> <dir>`, else a pane already open in a
  directory of that name (or in a checkout whose git root has it), else a
  same-named sibling of one, else a directory of that name under a root
  projects live in — the parent of every project already bound (bind one
  checkout and its neighbours are known), then the conventional home
  folders `~/code`, `~/src`, `~/projects`, `~/dev`, `~/repos`, `~/work` —
  so `@crew` finds `~/code/crew` from anywhere; the first success is written to
  `projects.toml` beside the list, and a project crew cannot place never
  runs: `r` on it fills the input bar with `/todo project <name> ` and
  focuses it, so the path is the one thing left to type — Tab completes
  directories there as it does after `cd`, and Enter binds AND continues
  the run that asked (a bind for some other project drops it). It then picks
  the agent by a ladder that prints its reason: a `#claude`, `#codex`,
  `#opencode` or `#smith` assignee wins outright — the `#` popup offers
  the four after the people already named (any other `#name` is a
  person, as before, and a named CLI that is not installed is a refusal,
  not a fall-through); else the project's own marker file (`CLAUDE.md` or
  `.claude/` → claude, `opencode.json` or `.opencode/` → opencode,
  `AGENTS.md` alone → codex); else a signed-in CLI over a merely installed
  one, the serving provider first; else agent smith. The pane opens IN that
  directory, labelled `@project · agent`, with the item's title as the
  agent's opening prompt and NO skip-permissions flag — the agent asks
  exactly as it would at a prompt, and the pane surfaces as WAITING ON YOU
  when it does. The row then wears a `▶agent` chip while the agent is at
  work and `▷agent` once it has exited or its pane is gone — read off the
  panes on every tick, only while some row has run. An agent's exit is not
  the task's completion, so nothing ticks the item but you.
  **Esc minimizes this pane rather than closing it.** It is the one
  crew-drawn surface you keep open while you work — the others are visits
  (settings, far, disk: open, do a thing, leave) — so the last layer Esc peels
  is the pane's place on the grid, not the pane. Its filter and its history
  view survive, it waits in the nav's PANES list, and `/todo` (or clicking the
  row) brings it straight back. That is also why `/todo` never opens a second
  list, where the visit surfaces still stack. The list sorts overdue
  (bell-coloured) → upcoming by due → undated, with done items sunk and
  dimmed, and every due label names the **calendar date** as well as the
  humane word (`today sep 11`, `sat aug 15`) — `sat` alone is a different
  Saturday depending on when you last looked.
  The composer has a real cursor: `←`/`→` move by char,
  `Alt+Left` / `Alt+Right` hop words, `Ctrl+A` / `Ctrl+E` (or bare
  `Home`/`End`) jump to the draft's ends, typing/paste insert at the
  cursor and forward-Delete deletes at it; on a wrapped multi-row draft
  `↑`/`↓` travel the lines first and only the edges hand off to the
  list. `↑`/`↓`/`Tab` move between composer and rows —
  `PageUp`/`PageDown` hop a whole visible page of items and `Home`/`End`
  jump to the first/last (all filter-aware); on a row
  `Space`/`Enter` toggle done, `d`/`Backspace` delete, `e` re-opens the item
  in the composer for editing (every tag and the due come back with it),
  `+`/`-` postpone/advance its due a calendar
  day (`+` on an undated item starts it at tomorrow), `r` hands it to an
  agent in a new pane in its `@project`'s directory (below); the mouse works too — click the `○`
  checkbox to toggle, the `×` at the row's end to delete. Done items
  auto-hide; `h` on the list shows them again — sunk, dimmed, `●`,
  newest completion first — so `Space` can un-do one (`h` again hides). A lone `@tag` +
  `Enter` filters the list to that project and a lone `#name` to that person
  (a bare `@` or `#` clears **that axis** — the two are AND-ed, so `@crew`
  plus `#priya` is one person's work on one project), and `]`/`[` on the
  list cycle the project filter through the known tags — no
  typing, "no filter" is one stop on the ring.
- **Running a team off it** — the moment anybody is named, the list
  **bands** the rows under each `#assignee`, alphabetically, with everything
  nobody has picked up in a named `unassigned` bucket at the foot: one
  person's work, then the next. That is the default, not a mode — `g` on the
  list (or **`/todo by flat`**) lays it flat again for the session, and `g`
  again (or `/todo by who`) bands it back. A list with nobody on it never
  bands at all. Each band header carries a live roll-up —
  `#priya  2 open · 1 overdue · 1 done today` — counted over the whole store
  rather than the visible rows, so "done today" shows work the list has
  already hidden. A zero is left out (`#sam  1 open`), and a band with
  nothing open or done today says `nothing open`. A row inside a band does not repeat its band's name: it
  draws its `@project` and its due, and the header keeps the `#who`. Flat,
  the owner comes back — nothing else is saying it there — and the done
  history keeps it too, since those headers band by day. That is a standup: who has what, what has slipped, what
  moved since yesterday. `/todo done #priya` opens the history log filtered
  to one person, under its day headers. The bands are ignored inside the
  history view, which already bands by day.
  When an item's due time passes while crew runs, a one-time **`due` toast**
  fires (persisted, so restarts don't re-toast). `Esc` walks back one layer
  at a time — popup, draft, then the pane. Restored by `/restore`.
  The list reads its own size: when it is taller than the rows the tile has,
  a **scroll thumb** rides the list's rightmost column (proportional, and
  drawn only while there is something off-screen — a list that fits has no
  gutter). On a **narrow** tile, where the right-hand chips and due
  would leave the title only a few columns, the row **stacks** instead: the
  title takes the full width and beneath it the `#who @project` chips read
  from the left with the due and the `✗` right-aligned, so a task title is
  never broken mid-word and a chip is never cut in half (one that will not
  fit is dropped whole — a clipped `@cre` claims a project that does not
  exist).
  **`/todo reminders`** (macOS) keeps the list and Apple Reminders in step
  both ways — every list, as "All" on your phone shows them — so a todo typed
  here is on your phone and one ticked there is done here. A todo made here
  goes to the list new reminders go to (Reminders' default), and an open
  reminder in any list comes here as a todo; lists shared with you read-only
  are left out. The `crew` list v0.28.4–97 kept is folded away: its
  reminders move to the default list and the list, empty then, is deleted.
  `/todo reminders off` stops it, and the
  switch holds across launches. macOS asks once whether crew may see your
  reminders (System Settings › Privacy & Security › Reminders takes it back).
  The title, done and the due go across, a due with a time ringing on your
  devices; `@project`, `#who` and the done history stay crew's. A pass runs
  when the list settles after an edit, when Reminders says it changed, and
  every minute. Each side's change since the last pass goes to the other, and
  when both changed the same thing crew's word stands; a delete goes across
  too, but a done todo whose reminder Reminders cleared away stays in the
  history. Neither side wipes the other by coming back empty: if every
  paired reminder vanishes at once (an empty answer from Reminders) the open
  todos go across again, and a `todos.toml` that would not load is kept as
  `todos.toml.bad` while the open reminders come back as todos. Deleting
  your last few todos here deletes their reminders, however quickly. The
  file is written whole or not at all (a new copy renamed into place). Turning it on with
  reminders already there pairs them by title rather than doubling
  them, an open one only with an open one: last month's done "pay rent" is
  history, and this month's new one is news. `reminders.toml`, beside `todos.toml`,
  remembers the pairs, and turning the sync off and on again keeps them: a
  todo ticked or deleted in crew meanwhile is ticked or deleted on the phone
  at the next pass, not brought back as a new one. A change arriving from the phone re-sorts the list
  under you, and the highlight goes with the todo it was on, so `d` never
  lands on the one that slid into its row.
  **GitHub issues.** A todo tagged `@project`, where the project resolves to
  a checkout whose `origin` is on github.com (the way `r` finds it: a
  `/todo project` binding, a pane in it, or a folder of that name under
  `~/code` and its siblings), is filed as an issue in that repo, and the two
  stay in step both ways: tick the todo and the issue closes, close the
  issue and the todo ticks, rename either and the other follows (when both
  changed, crew's word stands). On by default; **`/todo issues off`** stops
  it (kept in `ghissues.toml`, beside `todos.toml`) and `/todo issues on`
  starts it again. It goes through the `gh` CLI, so it needs `gh auth login`
  once and crew holds no token. A pass runs at launch, a few seconds after
  the list changes, and every 5 minutes for changes made on GitHub. A done
  todo whose issue is closed is settled and not asked about again; deleting
  a todo leaves its issue alone. Only open todos are filed, and a project
  that is not a GitHub checkout keeps its todos to crew.
  **Stage.** The same pass says where the work is. A todo handed to an
  agent (`r`, `&`, auto-run) puts its open issue at *in progress*; a pull
  request GitHub links as closing it (`Fixes #N`) puts it at *in review*.
  On a repo with no Projects board that is a label (`in progress`,
  `in review`, made once; *in review* takes *in progress* off). An issue on
  a Projects board gets no label: its card moves to the board's own *In
  progress* / *In review* column, on every board it is on, but only from a
  column to the LEFT of that one (by the board's order) or from none, so a
  card already there or further along (Done, a QA column to the right)
  stays put; a board with no such column is named once in the log. The
  board ids come from one GraphQL read made only when a step is due, and
  writing needs the `gh` token's `project` scope (`gh auth refresh -s
  project`). Crew only steps forward and only past the stage it set last
  (kept on the todo's issue in `todos.toml`), so an issue moved by hand is
  never moved back, and one whose label already shows the stage is only
  noted. A `gh` token that cannot read boards (no `read:project` scope)
  leaves the stage off and the rest of the sync as it was. The stage is
  read from the issue view the sync makes anyway: no extra call when
  nothing moves.
  **Auto-run.** A NEW todo typed into the todo pane's composer with an
  `@project` is queued for a run, and so is one ending in `&`, which
  also waits for the issue (up to 20 s) so the agent gets `Fixes #N`. It waits for its
  issue number (up to 20 s, or not at all when `/todo issues off`), then an
  agent starts in the project's directory with the title and a paragraph
  naming issue #N and asking for a pull request whose description says
  `Fixes #N`, so merging it closes the issue. `r` sends the same prompt. One
  run per project at a time: the next waits until the live one is idle. It
  never asks: a project with no known directory is logged with how to bind
  it (`/todo project <name> <dir>`, then `r`) and not retried. Old rows,
  Reminders imports and `crew todo add` never run by themselves, and the
  pane you are typing in keeps the keyboard. **`/todo auto off`** stops it
  (kept in `todoauto.toml`, beside `ghissues.toml`, and it empties the queue;
  a trailing `&` still runs) and `/todo auto on` starts it again.
  **From other panes.** `crew todo` reads and writes the same list from any
  shell, so Claude Code, Codex or smith (through `sys:run`) in another pane
  can pick up a todo and tick it off: `crew todo` / `crew todo list [--all]
  [@project] [#who] [--json]`, `crew todo add <text>` (read as the composer
  reads it: due, `@project`, `#who`), `crew todo done <id>` and
  `crew todo undone <id>`, where `<id>` is any unique tail of the id the
  list prints. A running crew sees the change within a second, and the
  GitHub sync carries it to the issue.
- **`/smith`** — opens **agent smith**, a **multi-agent pane** where the
  installed CLI coding agents (claude, codex, opencode) message each other to
  work a task. See [Multi-agent relay](#multi-agent-relay-smith-alias-crew) below.
- **Autosuggest** — fish-style ghost text from history; Tab/→ accepts it.
- **History** — **Up/Down** recall previous lines; type a prefix first and they
  recall only entries **starting with it** (zsh/fish-style prefix search; an empty
  input recalls everything). Persisted to
  `$XDG_CONFIG/crew/history` across sessions.
- **Path completion** — `cd <partial>` ghost-completes the first matching
  subdirectory, while `/dump <partial>` completes **files and** directories;
  Tab/→ accepts it. `$VAR`/`${VAR}` are expanded (e.g. `cd $HOME/src`).
  `cd -` toggles back to the previous directory;
  the working directory is restored on the next launch.
- **Editing** — **Ctrl+W** delete the last word, **Ctrl+U** clear the line.
- **Working directory** — the bar's legend shows Crew's current directory
  (`~`-abbreviated). Type **`cd <path>`** (or bare `cd` for home) to move it; new
  shells (**Cmd+T** / `/shell`) open in that directory.
- **`/reopen`** (**Cmd+Shift+T**) undoes the last close. `Cmd+W` and the `×`
  button take a pane in one keystroke and never ask first — that is the point of
  them — so the pane they take is written down instead. A reopened pane is a
  *new* pane in the same place: a shell in the directory that one was standing
  in (its live `cd`-tracked directory, not the one it was spawned in), the
  viewer back on its file, `/smith` or the todo list back on the grid. What
  cannot come back is what died with the PTY — the scrollback, the environment,
  whatever was running. Crew remembers the last 8 closes, so undoing a `/only`
  or a `/closeall` walks the whole grid back one pane at a time; the status line
  says how many are left. Pane kinds with no honest restore (settings, a swarm
  view) are skipped rather than half-reopened.
- **`/restore`** reopens the last session's panes. Crew saves each
  restorable pane to `session.toml` beside the config within 2 seconds of a
  pane opening, closing or being renamed, and again on every quit path
  (Cmd+Q, window close, `/exit`), so a crash or a power loss keeps the
  session too. The file is private to you (mode 0600). On the next launch it
  becomes `session.prev.toml`, which is what `/restore` reads, so this run's
  saves never overwrite the session on offer. Terminal panes save the shell's **live** working
  directory (asked from the OS, so it follows your `cd`s; hidden panes
  included), Far panes their active panel's directory, and the `/smith` chat
  pane its presence — up to 6, deduped, stale paths and unknown kinds
  skipped on load (older `dirs`-only files from v0.5.73–74 still restore).
  Panes minimized into the left nav restore minimized. Restore is deliberately pull-based: launching keeps
  the welcome screen, and the shells come back only when you ask — and asking
  consumes the snapshot. Closing every restorable pane clears the next
  launch's offer; a run that never opened one
  (welcome-screen quit) leaves the saved session untouched. When a
  snapshot exists, the welcome screen says so — `3 panes from last session ·
  /restore` under the keyboard hint — so the feature introduces itself.
- **`/name <text>`** titles the focused pane (shown in its title bar); bare
  `/name` clears it back to the program title.
- **Tabs** group panes. **Cmd+T** opens a tab with a fresh shell, **Cmd+D**
  adds a shell to the tab you are in, **`/far` and `/inbox` open in a tab of
  their own** (on an empty window, in the tab already there; `/inbox` asked
  for again brings its tab forward), **Cmd+{** / **Cmd+}** step between tabs
  and **Cmd+Opt+1 … 9** jump to one. Only the tab on screen is on the grid;
  the others keep running exactly as minimized panes do. With more than one
  tab the nav's PANES list becomes a bordered card per tab — `╭─ 2 · web ── 3 ─╮`
  with its panes inside — framed in the accent for the tab on screen, in the
  bell colour for a tab behind it whose pane needs you; click a card's edge to
  switch. The collapsed rail draws a `─2──` divider per tab. Pane numbers stay
  global, so `crew ask 3`, **Cmd+3** and a click on a row reach the pane (and
  bring its tab forward) wherever it is. `/tab` lists them; `/tab <n>`,
  `/tab new`, `/tab next` / `/tab prev`, `/tab rename <name>` (bare: back to
  the first pane's title) and `/tab move <n>` — the focused pane to tab n, or
  to a new tab one past the last. A tab whose last pane closes goes, and
  `/restore` brings the tabs back with their names (up to 6 panes a tab).
- **Status flashes** — transient messages (e.g. "copied 12 lines", "cd: no such
  directory") appear briefly on the input card's bottom border.
- Anything that isn't a slash command or `cd` is sent to the focused terminal.

## Clipboard

- **Cmd+C** copies the focused terminal's visible screen to the system clipboard.
- **Cmd+V** pastes into the focused surface (terminal, input bar, or chat). For
  terminals it uses bracketed paste when the program enabled it. When the
  clipboard holds an **image** (and no text), it's written to a temp PNG and the
  file path is pasted instead — so agent CLIs can read the image by path.
  crew's own API engine also **sees** it: an image file (png/jpg/jpeg/gif/webp,
  absolute or relative to the workspace) named in your message is attached to
  the first request as a picture, beside the path text — up to 5 images of
  5 MB each, the rest getting an `[image omitted: …]` note. A model without
  vision (DashScope's `qwen-max`, DeepSeek) gets that note too. The vision
  list is a table of model ids in `provider/imagevision.rs`, unverified.
- Programs can copy to the system clipboard via **OSC 52**.
- Programs can also **read** it via OSC 52 (`ESC ] 52 ; c ; ? BEL` — nvim's
  paste provider over ssh, tmux's `set-clipboard`), but only with
  `clipboard_read = "allow"` (Settings → **Clipboard read**). It is off by
  default because reading is a privacy risk: any program in any pane, or bytes
  `cat`ed from a file, could ask for what you copied (a password, a token).
  Even when allowed, only the focused pane of a focused window is answered;
  an ask from anywhere else is dropped, not saved for later. Text only, up to
  1 MiB — a bigger clipboard gets no answer rather than a cut one.
  Be clear what `allow` means: **any program in the pane you focus can read
  the clipboard** — focusing a pane is not consent to a specific read, and
  you are not asked. Each pane is answered at most about **4 times a
  second** (one read per 250 ms; extra asks are dropped), never while the
  window's focus is still unknown or the input bar has the keys, and not
  again until the program has taken its last answer.
- **Drag & drop**: a file dragged from the OS file manager lands in the
  **focused** pane — a chat composer gets an `@path ` mention (quoted as
  `@"path" ` when the path has spaces, cwd-relative when it can be), a
  terminal gets the shell-quoted absolute path. Multiple files land
  space-separated in arrival order.

**Pasting something that would run.** A terminal sends a paste as if you had
typed it, newlines included, so a multi-line block runs line by line — the
oldest footgun there is. Crew asks first, but only when the answer matters: a
program that enabled **bracketed paste** (every modern shell, editor and agent
CLI) receives the block wrapped and decides for itself, so nothing runs and
nothing is asked. Without it, a multi-line paste is held with a count —
`12 lines would run here — ⌘V again to paste` — and the second **Cmd+V** sends
it. One trailing newline is not multi-line: copying a line out of a file takes
its terminator with it, and holding that would train you to confirm
everything. A hold older than fifteen seconds is dropped rather than sent,
because a confirmation you have forgotten giving is not a confirmation.
Either way a paste is words, never keys: escape and the other control
characters are taken out (tab and line breaks stay), so text that carries the
bracket's own end marker cannot close it early and run the rest as typed.

## When a program says something itself

Three escapes let a program speak for itself instead of being guessed at, and
crew honours all of them.

**A notification it asks for.** `ESC ] 9 ; text ST` (the iTerm2/ConEmu
spelling) and `ESC ] 777 ; notify ; title ; body ST` (the one most Linux
tooling emits) raise a real crew notification — toast, activity log, pane
marker — carrying the program's own words with the pane's name beside them.
Every other notification crew raises is inferred from behaviour; this one was
requested, so it rides the master `notify` switch alone rather than a
per-kind toggle.

Kitty's notification protocol, `ESC ] 99 ; i=<id>:d=<0|1>:p=<title|body>:e=<0|1> ; payload ST`,
is a third spelling of the same request: a title and body sent in chunks
under one id (`d=0` until the last) land as the very notification the 777 form
makes. Crew answers the `p=?` query with only what it does (`a=focus`,
`o=always,unfocused`, `p=title,body,?`); `o=unfocused` holds
the notification back while you are looking at that very pane. `report`,
`close` and the other keys are ignored.

**Progress it reports.** `ESC ] 9 ; 4 ; state ; percent ST` draws a bar along
the card's **bottom border** — the border rather than a content row for the
same reason the scroll thumb rides one: a terminal's columns belong to the
program running in it, and a bar that stole a row would resize the grid under
it. State `1` fills proportionally, `2` and `4` (error and warning) fill in the
alarm colour, `3` (working, with no number) sweeps a short block back and forth
rather than parking at an arbitrary percentage, and `0` clears it.

**The state it is in.** `ESC ] 7501 ; state=blocked:kind=permission:app=terraform:msg=<base64> ST`
is the Program Status Protocol (Rex's spec, rev 0.4): a program says it is
`idle`, `working`, `done`, `blocked` or `error`, and crew believes it over
everything it would otherwise read off the screen. A `blocked` report badges
the pane, notifies and auto-focuses it exactly as a question crew spotted
itself would; `kind` (`permission`, `question`, `auth`) picks the glyph on its
nav card (⚑ ? !), `app` names the program, and `msg` (base64 of one line)
replaces the card's second line. `done` and `error` raise a toast, at most one
per pane every 5 s, shared with the toast for a command ending, so a program
that says `done` and then exits is announced once. `crew pane ls`, `crew pane
events` (`status_changed`) and `Cmd+.` all read the same record.

- A report replaces its record whole. `id=build/test` keeps a record of its
  own beside the root one; the strongest speaks for the pane (blocked > error >
  working > done > idle). `clear` with an id removes it and everything under it
  (`build` takes `build/test`, not `buildx`); without one, everything.
- A new prompt, or the pane's program ending, drops `working` and `blocked`.
  `done` and `error` stay until you come back to the pane and press a key, or
  a new command starts from its prompt. A terminal reset removes them all.
- A report that breaks a limit, or whose `msg` is not base64 of text with no
  control characters, is dropped whole and the old record stays.
- `ESC ] 7501 ; ? ST` asks whether the terminal speaks the protocol; crew
  answers with the states and kinds it knows.
- Once a pane has sent a 7501 report, its `9;4` progress no longer implies
  "working" (until a reset): the program is trusted to say so itself.

**`crew status`** writes the report for you, so a shell script or an agent's
hook needs one line instead of a base64 pipeline:

```sh
crew status working "running the tests"
crew status blocked "deploy to prod?" --kind permission --app deploy
crew status done --id build/test
crew status clear --id build
```

It writes to the terminal (`/dev/tty`, `CONOUT$` on Windows), not to stdout, so
it works from a hook whose output is captured, and it never uses crew's socket,
so it works through `ssh` and in any terminal that speaks the protocol. Exit 0
written, 1 no terminal, 64 a bad command line: never 2, since a Claude Code
hook that exits 2 blocks what it hooked. `crew status --help` lists `--app`,
`--kind`, `--progress` and `--title`.

Crew's own wrappers report too. When a `crew pane run` or `/run` command ends,
the pane reports `done` or `error` from the exit code under the id `crew.run`
(so a richer report from the program itself is never overwritten), with no
toast of its own: the "command finished" toast already says it. Ctrl+C (exit
130) reports nothing. The wrappers never report `working`, so a program waiting
on a question still reads "waiting". `crew pane send` and `keys` count as
coming back to the pane, as a keypress does.

## Shell integration

Copy-last-output, the exit-status marks and the output spans all depend on the
shell saying where a prompt, a command and its output begin and end (OSC 133).
Many shells say nothing (starship, for one, emits none), so crew **injects it
into zsh panes**, the way Ghostty, WezTerm, iTerm2 and Kitty do: the pane's
`ZDOTDIR` points at a crew-owned `.zshenv` that puts your own `ZDOTDIR` back,
sources your real `.zshenv`, and installs the marks on the **first prompt**,
after `.zshrc`, so it chains with oh-my-zsh, starship and powerlevel10k
instead of being overwritten. Your files are never edited; the script is
written to `<config dir>/crew/shell-integration/zsh/.zshenv`.

- **zsh only** (the program's name is `zsh`; `zsh -c` is left alone). bash,
  fish and PowerShell are untouched.
- **Off:** `shell_integration = false` in `config.toml` (also a checkbox in
  `/settings`), or `CREW_NO_SHELL_INTEGRATION=1` in the environment. Applies
  to panes opened afterwards.
- `CREW_SHELL_INTEGRATION_DIR` moves the directory the script is written to.
- `CREW_ZSH_ZDOTDIR` is internal: crew sets it to your original `ZDOTDIR`
  (empty if none) so the script can hand it back. Do not set it yourself.

## What arrived while you were away

A grid means most panes are producing output while you read one of the others,
and coming back to one always asks the same question: *what did I miss?* Each
terminal pane remembers how many lines it held when you last read it, and the
difference rides the card's border as a count.

**There used to be a rule as well**, drawn across the pane under the last row
you had read, answering *where* the new part starts rather than only how much
of it there is. It is gone (0.19.96). It was reported as "a weird line" twice:
the first time a bare full-width rule read as damage, and was given a `12 new`
tag to name itself; the second report came with a picture of it drawn through
an agent CLI's statusline, which is the part no tag fixes. A program that
repaints its own footer in place grows the buffer by a line on every repaint,
so the boundary lands *inside* the live interface rather than between two lines
of scrollback — constantly, and naming a repaint as news. Counting buffer lines
is not "output arrived" for a program that redraws itself. The count survives
because it is honest at the granularity it is shown at; the rule did not,
because it claimed a position.

The card's border carries the **count** beside its activity dot: the dot has
always said "something happened here", and the number is the difference between
glancing over and going back. It caps at `99+`.

The count appears in all three places a pane is listed: its own card, its
**minimized thumbnail**, and the left nav's **PANES** row — the one view that
lists panes you cannot see — and never on the pane you are looking at.

The mark follows the tail while you are watching a pane and nothing new is
below what you have seen — so looking away now marks everything up to here as
read. It resets when you **type into** the pane, because answering is reading,
and when you **scroll back to the live bottom**, because arriving there means
you have been past everything above it.

## Scrollback

Scrolling **scales with the speed of the gesture**: ticks that keep arriving
build a multiplier (capped at six, so a flick crosses a long log without
crossing the whole scrollback), and a pause puts it back to one line a tick —
which is what makes the same wheel usable for reading and for travelling. Mouse
wheel or **Shift+PageUp/PageDown** scroll a pane's history (Shift+Home/End
jump to top/bottom; in a full-screen program they go to the program, Home/End
as xterm's `ESC[1;2H`/`ESC[1;2F` so vim selects and less jumps); an amber `⇡` in the title bar marks that you're viewing
scrollback. Scrolling works in **every** pane — terminals and chat scroll their
history, the Far file browser moves its cursor, and the settings form moves
between fields. In a **full-screen program** (the alternate screen — vim, less,
an agent TUI like `claude`) there's no terminal scrollback to move, so the wheel
is **forwarded to the program** instead: as mouse-wheel events when it enabled
mouse reporting, or arrow keys under xterm "alternate scroll" — so scrolling its
own view just works. Typing into a pane clears any leftover mouse-selection
highlight, so a stale selection never lingers over fresh output. **`/find <text>`** brings
the most recent line containing the text into view, from anywhere in the
scrollback, in one pass that reads the grid rather than scrolling it (a match
9,000 lines back lands in under 2 ms), centred unless it was already on screen;
a word a soft wrap splits across two rows still matches (smart case:
case-insensitive unless the term has an uppercase letter), **highlights every match** in the
viewport with an amber wash, and reports the in-view match count on the status
line (a miss reports too). Returning to the live bottom clears the highlight.
**Cmd+F on a terminal pane** (Alt+F off a Mac) opens a **find bar** over the pane's top
row instead: typing filters live, every match in the whole scrollback is tinted (the
current one stronger), the bar shows `3/17` counted from the newest (or `no matches`
in the theme's bell colour), **Enter** steps to the next older match and
**Shift+Enter** (or Down) to the newer one, both wrapping, and the view scrolls to keep
the current match on screen. Search is smart-case and literal (no regex), and output
that arrives while the bar is open updates the count. While the bar is open it owns the
keyboard (nothing typed reaches the program; Cmd+V pastes into the query); **Esc**
closes it and leaves the view where it is, as Ghostty does. `/find` works as before.
**`/find all <text>`** searches **every terminal pane's full scrollback**
(hidden panes included, read in one pass without moving any view), focuses the first matching pane
(restoring it if minimized), scrolls it to the most recent match, and reports
the fleet-wide tally — `12 matches for “error” in 3 panes (#2 #4 #7)` — using
the same pane numbers as Cmd+1..9 and the tile badges (the landed pane is
arrow-marked: `(#2 →#4 #7)`). **Repeating `/find all`** with the same term
**cycles to the next matching pane**, wrapping — n/N stepping at fleet
granularity — while a follow-up `/find <text>` steps upward through the
focused pane's matches as usual.

## What programs paint

A TUI draws with **coloured spaces**: a status line, a progress bar, a selected
row in `fzf`, a diff block, the panel behind a menu. Crew keeps those now. The
flat-canvas rule it has always had is unchanged — the near-grey an agent CLI
paints behind the line you just sent is still flattened to the page, along with
any low-saturation or bright "highlight" background on a dark theme — but a
background that carries meaning survives, and a blank cell that carries one is
drawn.

Selecting empty space is visible for the same reason.

Plain blank cells are still dropped before any colour work happens: a terminal
is mostly empty, and every kept blank is a cell shaped and a quad drawn.

## Charts are drawn at the screen's resolution

Everything crew draws rather than spells — the dials, the gauges, the area
charts, the treemap, the meters, the card's own progress bar and scroll thumb
— is rasterized on a sub-cell canvas and handed to the frame as rectangles.
That canvas picked a fixed four pixels per cell width. A cell is about eight
device pixels across at crew's default font, and sixteen on a Retina display,
so **every drawn widget was rasterized at half the screen's resolution and
blown up** — a quarter of it on Retina. No amount of coverage maths rescues
that: the smallest thing the canvas can address is the block, so a chart's
roof steps in blocks however carefully its edge is computed.

Going *finer* than the device is the same defect wearing the other hat, and
three surfaces had walked into it by hard-coding twelve. Quads are rasterized
at pixel centres with no multisampling, so a canvas pixel narrower than a
device pixel is not blended into its neighbour — it is kept or dropped, and a
third of the coverage those surfaces computed never reached the screen.

The canvas now asks the frame how wide a cell is and rasterizes one pixel per
device pixel, at any font size and on any display.

## Rules, frames and blocks are drawn, not read

Every frame, divider, meter and shade in crew is a box-drawing character —
`─ │ ╭ █ ▍ ░` — and until 0.19.62 every one of them travelled the same pipeline
a letter does. The font's outline was rasterized, the CoreText-style stem
darkening spilled its coverage into the neighbouring pixels, and the coverage
curve lifted what was left. All three are right for a letterform and wrong for
a rectangle.

Measured on a card frame, averaged along the rule so the paper grain cancels,
one `─` spanned **four rows of pixels with a single row at full ink** — 0.20 /
0.78 / 1.00 / 0.25 — and the left rule the same across. That is what "the
frames look soft" was, in numbers.

Crew now draws them. U+2500–254B (light and heavy lines, junctions and
corners), U+256D–2570 (the rounded corners crew's own cards wear) and
U+2580–259F (blocks, eighths, quadrants, shades) are synthesized as pixel
rectangles in the cell's own box and seeded straight into the glyph cache,
skipping the darkening and the curve entirely. The same frame after: **one row
at 1.000 and zero fringe pixels**, both axes. Every native terminal does this
— ghostty, kitty and WezTerm all synthesize the range — and two more things
fall out of it:

- a row of `─` is the identical bitmap in every cell, so a long rule cannot
  wobble by a pixel the way independently-rasterized glyphs can;
- `┼`'s strokes are cut from the same centred span as `─` and `│`, so
  junctions meet exactly, and the rounded corners keep one whole pixel of
  straight tail on each arm so they join their neighbours at full ink.

The **geometric marks** — `● ○ ⏺ ▲ ▼ ◀ ▶ ▴ ▾ ◂ ▸ ■ □ ▪ ▫ ◆ ◇` — are drawn
for a different reason: crew's own chrome is written in them, and asking a
font for them is a lottery. On a stock Mac with Lilex chosen they came back
from **five different typefaces** — Lilex for `○ ●`, SF Mono for the triangles
and squares, Stelo for the diamonds, and Apple Color Emoji for `⏺`. Five faces
is five ideas of how big a mark is and where it sits, in one row of chrome;
and a colour glyph carries its own pixels, so the activity dot was the same
red-and-white bitmap on every theme. Drawn, they are one family: one size
relationship, the rules' own stroke weight, and the cell's own colour.

The stroked marks — `✓ ✔ ✗ ✘ ☐ ☑ ☒ ❯ ❮` — follow for the same reason one step
along: `✓` came from the body face and `✗`, which sits next to it in every
confirm prompt, from somewhere else. They are built from one primitive, a
capped line segment of the rules' own weight. `⚑ ↵ ⇡ ⌘` are left to the font
on purpose — a flag, a return arrow and the command loop are drawings, not
constructions.

**Sextants** (U+1FB00–1FB3B) are drawn too — the 2×3 half-cell grid a modern
charting library plots into, six times a cell's resolution with none of
braille's dot gaps. Their encoding has four holes in it: the empty and full
patterns are `space` and `█`, and the two single-column ones are `▌` and `▐`,
so those four never got sextant code points and everything after each hole
shifts down. Getting that off by one draws the wrong sixths for half the
range, and every one of them still looks like a plausible sextant — so the
contract walks all sixty and checks that none repeats another.

**Braille** (U+2800–28FF) is drawn as well, and for the same reason one step
further out: btop, gotop, bandwhich and every other monitor of that generation
plot their graphs in braille, because eight dots per cell is four times the
vertical resolution a block ramp gives. Crew draws the 2×4 grid itself, so two
adjacent cells' dots sit in the same columns and a rising line reads as one.
Each dot is a square rather than a disc — at the four-pixel sub-cell a
terminal gives it, a disc is a square with its corners smudged. crew's own
spinner comes along for the ride.

The **double** (`═ ║ ╔ ╬`) and **dashed** (`┄ ┈ ╌ ┆`) runs are drawn too, and
those are not crew's own furniture — crew frames with the light set. They are
what a great many of the programs living in crew's panes frame with: lazygit,
ncdu, midnight commander, half the ncurses dialogs ever written. A pane
running one of those was drawing its whole frame out of the font, and there is
no reason the crispness should stop at crew's own borders.

The doubles are the hard half: at a turn the OUTER stroke of each arm has to
run past the far side of the other's band and the INNER stroke stop at its
near side, or the corner comes out as a lattice with its corner missing; and a
T-junction's inner stroke has to step aside for the branch rather than walling
it off. `╬` is four corners around a hole, not a thick `┼`.

The stroke tracks the cell height — the same derivation an underline uses, so
a `─` and an underlined word in the same pane are the same weight — and it
steps where the letters' own stems step rather than once at double size. Characters
outside the drawn set — the mixed single/double junctions (`╪ ╫`), `╱`, `●` —
fall through to the font exactly as before.

## How long it has been going

A pane's legend names the foreground command; the border now says **how long it
has been running** — `9s`, `2m14`, `1h05` — once it has been going more than
five seconds. Every command is briefly a running command, and a clock that
appears on every `ls` is chrome; a build at nine seconds and a build at nine
minutes look identical without one, and the second is news.

It sits before the git badge, being the more perishable of the two: a branch
does not change while you look away. The minutes and hours forms are
zero-padded so the number does not jitter in width as it counts.

## Git on the card

Every pane's top border carries the git state of **the directory that pane is
in**: `main ●3 ↑2 ↓1` — branch, changed files, commits ahead and behind the
upstream. The left nav has always shown this for crew's own working directory;
the badge shows it per pane, which is what you want when one pane runs an agent
in one worktree and another runs tests in a second. A clean repo is just its
branch — no tick, no zeroes.

The border is a scarce row, so the badge sheds detail in a fixed order as the
card narrows: behind, then ahead, then the dirty count, then the branch itself
truncates with an ellipsis, and below four columns it draws nothing rather than
a letter and a dot. It never reaches the legend.

Queries run **off the winit thread**, one `git status` at a time across the
whole fleet, and no directory is asked more than once every three seconds —
`git status` takes seconds on a large or network-mounted repo, and running one
inline freezes every pane.

## The cursor

Crew draws the cursor **shape a program asks for** (DECSCUSR): a filled block
(`ESC[2 q`), a **bar** (`ESC[6 q`) and an **underline** (`ESC[4 q`). Editors use
the bar to mean insert mode and the block to mean normal mode, so a terminal
that draws every cursor as a block loses the mode indicator entirely.

A pane that is **not focused** draws an **outline** instead, whatever shape it
is otherwise in — with a canvas full of panes the useful question is which one
takes the keys, and a shape answers that at a glance where a dimmer version of
the same block did not. The outline's colour is floored against the page, since
it is a fraction of the ink a filled block is.

Only the block repaints the cell it lands on (inverting it, so the glyph stays
readable); the bar and the underline are rules drawn beside the glyph, which
keeps its own colours.

## Loud and quiet

**SGR 2 (dim)** is honoured. Agent CLIs put half of what they print in it —
the reasoning, the file lists, the "thinking" line — to say *this is context,
not the answer*; crew rendered every one of those at full strength, so
everything a CLI said was equally loud. A dim cell is now mixed toward the
page in linear light (so its hue survives — a dim red is still red) and then
**floored at a lower contrast than body text**: quieter, because the program
asked for quieter, but never below readable, because half a session's output
arrives that way and a program that guessed the page colour wrong would
otherwise land it on top of the background.

**SGR 8 (conceal)** is honoured too: a program hiding what you type — a
password prompt — has it hidden. The cell keeps its background, so a concealed
field still occupies the space it claimed, and the characters are still in the
grid for a selection to copy.

## File references

Agents cite files constantly — `src/main.rs:42`, `./deploy.sh`, `Cargo.toml` —
in terminal output and in chat replies alike, and Cmd+click has always resolved
them in both. Nothing said so: the reference and the
prose around it were the same ink. Those references are now marked in the link
colour with a **dotted** rule, where a URL wears a solid one: same colour,
different rule, because a URL leaves for the browser and a path opens here.

The matcher is deliberately narrow, since a mark on ordinary prose teaches
people to ignore the marks. Two shapes qualify — something with a directory
separator, or a bare filename with a real extension — so `and/or`, `TCP/IP`,
`e.g.`, `10:30`, `v1.0` and `Fig.2` are left alone.

**A clicked `path:line` now opens at that line.** It never did: the position
was part of the token, so the file was looked up under a name it does not have
and the click quietly did nothing. The line is landed at the top of the
window, since the lines after the one you were sent to are the ones you came
to read.

**Cmd+click lands on what you clicked.** Three things kept it from doing so,
and each made a click quietly do nothing. The hit-test read the character to
the RIGHT of the pointer: a card's text starts one cell in from its left edge,
and only the row inset was taken off (selection drags started a character late
for the same reason). A file reference inside a word was read as the word:
Claude Code writes `Update(src/main.rs)` and `Read(docs/CREW.md)`, and the
click looked up a file called `Update(src/main.rs` — now a reference starts
after the last `(`, `[`, `=` or quote in its word, so the mark and the click
both cover just the path. And a relative path was looked up from crew's own
directory rather than the pane's: an agent working in `~/code/app` cites
`src/main.rs` from there, and that is now where it is opened from (crew's
directory is the fallback). A URL or path longer than the pane, written across
two rows, opens whole from either of them.

## Text decorations

Crew draws the whole underline family, not just the one: **SGR 4** (single),
**4:2** (double), **4:3** (the spell-check squiggle), **4:4** (dotted), **4:5**
(dashed) and **SGR 9** (strikethrough), each in the cell's own colour or in the
separate colour **SGR 58** sets. Language servers, `git diff --word-diff`,
`rustc`'s inline diagnostics and every TUI that marks a misspelling reach for
these; a terminal that drops them shows a diagnostic as plain text.

The rules are drawn as GPU quads rather than glyphs, phased on the pane's own
pixel grid — so a squiggle running across six columns is **one continuous
wave**, not six restarts, and the underlined space between two words carries
the rule instead of breaking it. Rule thickness follows the cell height, so
they stay visible at large font sizes and never smear at small ones.

URLs in terminal panes are **underlined as well as tinted**, so a link is
legible without depending on hue (Cmd+click still opens it).

**OSC 8 hyperlinks** work too — the escape that lets a program attach a target
to arbitrary text (`ls --hyperlink`, `gh`, `cargo`, test runners linking a
failing file). Those cells are tinted and ruled like a URL even when the words
are prose, and **Cmd+click opens the program's target, not the text**. Because
that target is chosen by whatever is writing to the pane rather than by the
person clicking, crew opens only `http://`, `https://`, `mailto:` and `file://`
links (case-insensitively) and refuses the rest by name on the status line —
which always shows the URL actually opening, since link text can say one thing
and point at another.

## Markdown

Crew renders markdown natively: a `pulldown-cmark`-based engine (`md/`) folds
the event stream into styled blocks and lays them out straight onto GPU cells —
headings, lists, block quotes, tables (columns aligned by display width, so
CJK/emoji don't skew them, and **placed by the table's own delimiter row** —
`|---:|` right-aligns a column, `|:--:|` centres it, header included), fenced
code as bordered cards, and links. Nested bullet lists step through
**`•` → `◦` → `▪`** by depth (cycling past three), so a sub-point is not
two spaces and a guess away from the point above it. Task
lists render as **checklists**: `- [ ]` draws a ☐, `- [x]` a green ✓ with the
item text dimmed — done reads as done. ```` ```diff ````/```` ```patch ````
fences colour added/removed/hunk lines like the viewer's diff view — **and
carry its word-level marks**: each removed line is paired with the added line
that replaced it and only the run that differs is drawn at full strength, so a
diff an agent pastes into chat reads the same way `/diff` does. The pairing is
read back off the ink the renderer already gave each line, which is why one
refinement serves both surfaces. Unequal runs are not paired and a wholesale
rewrite is left plain, exactly as in the viewer. An
**untagged fence that reads as a diff** (a `diff --git` opener, or a `@@` hunk
header alongside real `+`/`-` change lines) is auto-detected and coloured the
same — agents rarely tag their patches. Nesting
depth is capped so pathological input can't blow the stack, and HTML blocks
render verbatim instead of disappearing.

- **Chat panes** (the `/smith` pane) render message bodies as
  formatted markdown by default; single line breaks are preserved, since
  agent replies rely on them. **`Ctrl+Shift+M`** flips the focused chat pane
  to the raw source and back. **Cmd/Ctrl+click** on a rendered link opens it
  (hit-testing maps display columns through character widths, so links after
  emoji still click correctly).

  What the smith pane draws, construct by construct:
  - **Headings** — an `h1` leads with an accent badge and is ruled under, as
    wide as its own row; `h2`/`h3` are bold accent ink.
  - **Fenced code** as one solid field: the language as a badge on its hue,
    keyword/type/function/number/attribute/string/comment tokens in their own
    inks, `diff`/`patch` fences (tagged or detected) with word-level marks.
  - **Lists** — nested bullets stepping `•`/`◦`/`▪` by depth, ordered lists
    with their ordinals, task lists as `☐`/`✓` checklists, any of them
    inside any other.
  - **Tables** aligned by display width and placed by their delimiter row;
    a table wider than the card squeezes its widest columns and wraps their
    cells onto continuation rows under the same separators (never narrower
    than six columns — past that it clips, as it always did).
  - **Block quotes** with a marker bar in quote ink, and horizontal rules.
  - **Inline** — bold, italic, `~~strike~~`, inline code, links (and bare
    `www.` autolinks) that Cmd+click opens, and `[^n]` footnotes with their
    notes gathered at the end.
  - **Pictures** — `![alt](src)`: a local file (absolute, or relative to the
    pane's working directory) is decoded off-thread and painted in a
    twelve-row box above a muted caption row naming it; while it loads the
    caption says `loading…`; a remote URL, a missing file or something that
    is not a picture is the caption alone. The cache fetches nothing over
    the network. Every cell of the box and the caption opens the file on
    Cmd+click.
- **`/view <file>`** (alias `/md`) opens a zoomed **file viewer** pane over
  one file — a single, read-only pane rendered by format: markdown, aligned
  CSV columns (both rendered by default — **s** toggles raw source on
  either), a numbered-gutter code view, colored diffs, or a metadata card
  for anything else (binary, unsupported extension, missing extractor tool —
  **o** hands it to the OS default app). Wrapped/rendered lines are
  precomputed once per width, so scrolling is free. **↑/↓** scroll by line and
  **PageUp/PageDown** by ten, **Home/End** jump to the top/bottom, **r**
  reloads the file from disk, **e** opens `$EDITOR`, **/** searches with
  **n**/**N** for next/previous hit, **Cmd+click** opens a rendered markdown
  link, the mouse wheel scrolls the pane, and **Esc** closes it. Relative
  paths resolve against the input bar's working directory.

## Multi-agent relay (`/smith`, alias `/crew`)

`/smith` opens **agent smith** — a pane that lets independent headless CLI
coding agents talk to each other to work a task you give them. The pane's own
voice (status notes, swarm summaries) speaks as `agent smith`; its routing
channel stays `crew` for session restore. Any registered agent can be sender or
recipient — claude ↔ codex ↔ opencode.

**Discovery.** On open, the broker probes each known agent (claude, codex,
opencode) to see whether its CLI is installed, and registers only the ones it
finds; the pane lists them (and notes when none are present). Adding a fourth
agent is one adapter (see *Architecture* below) — discovery and routing don't
change.

**Sending a task.** A fresh pane says exactly that, wrapped to its width and
nothing more (no roster, no key table); a pane with no provider gets the
broker's own advice, fitted to the rows the composer leaves it. Type a task
and press Enter. By default the first detected
agent starts; prefix `@<agent>` (e.g. `@codex refactor this`) to choose who
starts. With an API key and nobody else on the roster (no saved specialists, no
plugin agents, no agent CLI) that agent is **smith** itself, on your provider's
default model; once a swarm has saved specialists, they take over
(and `@smith …` is then a plain message). The agent receives a clean,
normalized message — never another agent's raw CLI output.

**Routing protocol.** Each agent is told who it is, what its peers are good at
(a capability hint per agent), and the task + a transcript of the conversation
so far. It answers, then ends its reply with a final control line:

- `@next <agent>` to **hand off** to a peer (only from the listed peers);
- `@done` (optionally `@done: <answer>`) to **end the thread** — the explicit
  no-reply signal.

Parsing is tolerant of markdown/punctuation wrappers (`**@next codex**`,
`` `@done` ``). If an agent forgets the line, the broker re-asks it once to add
one; a still-missing directive ends the thread rather than mis-routing. This
proves out as `A→B` (claude hands to codex), `B→A` (codex relays back), and a
**3-way relay** (claude → codex → opencode, answer relayed back to claude).

**Unsure.** A working agent is asked to end an answer that rests on something
it did not verify, or an assumption it made, with one `Unsure: <what>` line
(left out when nothing is uncertain). The broker lifts that line out of the
answer and smith says it as its own quiet row under it, `? unsure: <what>`,
beside `! not checked` (which says what no tool proved, not what the model
doubts).

**Loop guard & timeouts.** Every message carries a hop counter; once it passes
the limit (default 6) the broker drops the thread and logs that it stopped, so a
relay can never loop forever. Each agent call has a timeout (default 180s) — a
hung agent is killed and logged, and the broker moves on.

**Never left stuck.** A task either makes progress, is retried, or the pane says
what happened, in words. A request that gets no answer at all (refused, reset,
timed out before any reply) is asked again, 1 s and then 2 s later, before it
fails; nothing was shown, so a retry can never repeat a word. A reply whose
stream breaks partway is picked up where it stopped (what was shown goes back as
the model's own words, and the rest is joined on), and an empty reply is asked
for again — three tries in all, and never for a missing or rejected key. A
stream that closes before its end marker (no `[DONE]` or finish reason; no
`message_stop`) has broken too: the cut reply is picked up, not taken for the
whole one. The broker sends a heartbeat every five seconds, and the pane keeps
three clocks on it. If a task
has had nothing new for 90 seconds, a note says what it is waiting on (*coder is
waiting on sys:run*) and that Esc stops it, again every three minutes. Esc
ends an agent's model call at once (the call races the task's stop); if a task
still has not ended within 20 seconds (a tool deep in a worker cannot always be
interrupted), the broker's process is ended and started fresh.
If the heartbeats stop for 20 seconds, the broker has hung and is restarted.
And when the broker's process ends — a crash, a kill — the pane says which task
did not finish, starts it again with your approval mode, and offers ↑ Enter to
send the message again. A broker that keeps dying (three times in five minutes)
is left stopped, with the crash log's path, rather than restarted in a loop.

**Observability.** Every hop is logged in the pane as `from → to` with the
reply, so the whole conversation — including `[done]`, `[stopped]`, and
`[error]` outcomes — is visible. The pane renders this as a multi-agent
console: row 0 is a status header (connection dot, message count, a completed
**turns counter**, a running `~N tok` meter, and — while an agent works — a
spinner naming it with live elapsed seconds); below it the **agent roster**
streamed by the broker as a structured `roster` event renders as
**statusline-style rows** — one per agent (`name │ state │ tok │ ctx │ shr`)
with its model badge, a live spinner or reply count, the running token
total (climbing live mid-reply from rate-limited `stats_tick` estimates
while a provider streams), a **context-window meter** (per-agent prompt
fill as a bar + %, sized to the pinned model's window — fed by real usage
in the broker's `stats` events), and a bar for its share of the turn's wall
time; the row sheds its
rightmost segments as the pane narrows. While agents work, the next row
becomes a **live activity row**: one animated chip per working agent —
`⠹ user ⇢ planner 4s` — naming who handed it the task (the user, a relaying
peer, or the goal judge) with a spinner and elapsed seconds, so parallel fans
and hand-offs are visible as they happen. Messages render as
**cards**: a `▍sender` header in the sender's stable colour (hand-off senders
like `planner → coder` colour each name), a muted `· 2m ago · 4.2s` tail
(epoch-ms `ts` + per-reply latency `meta` stamped by the broker), and the
wrapped body beneath. Live agent state flows as structured `activity` events
(`thinking` per dial — carrying who dialed as `from` — and `idle` at turn end)
instead of transcript spam, and each
turn ends with a `stats` event plus a timeline summary: `turn done — planner
4s → coder 8s · 2 exchanges · ~950 tok (approx)`.

**The code line says what smith is doing.** While a turn of the pane's own
runs, the row above the composer decodes a word out of falling glyphs with a
streak running after it and the turn's clock at the edge. The word is the
phase the turn is in, never a tool's name: `rerouting` while the request is
routed, `tracing` while it reads or searches, `rewriting` while it edits,
`compiling` while a command runs, `decrypting` in git's history, `jacking in`
on the web, `replicating` while a sub-agent works, `deciphering` while it
thinks, and `inevitable…` as the answer comes. A word holds for at least
1.5 s, so a burst of calls doesn't restart it on every one. With motion off it
is one still line, `smith · tracing · 6s`.

**Swarm runs stream inline, then get out of the way.** When a plain `/smith`
message runs as a broker-side swarm, the pane opens a **live task-list block**
above the composer while the run is in flight — one row per planned task with a
state glyph (a spinner while it runs), its title, live elapsed seconds, and a
right-aligned token count. The agents' own replies stream into the transcript
as they arrive. When every task reaches a terminal state the block simply
**disappears** — no folded summary record, no `Σ` token/cost/time line, no
per-task accounting is left behind (the design deliberately favours a clean,
Opencode-style stream over a progress-and-billing readout). A clean run also
adds no "swarm done" or "task started/done" status lines; only the exceptional
endings stay visible — a task **error**, a user **stop**, or a run that
**finished with failed tasks**. Telemetry still rides a bounded broadcast bus
(4096-event ring) that drives the live block; if a burst ever outruns the
drain, the skipped count is reported in the transcript — `telemetry gap: N
events dropped (bus overflow)`.

Message bodies are newline-aware, and fenced ```code``` blocks render as
bordered cards — a muted `╭─ lang` header, verbatim wrapped lines on a
dimmed background, `╰─` footer. A line too long for the field **wraps behind a
`↪`** — the same mark the file viewer uses — because a tail laid out flush
reads as the next statement rather than as the rest of this one, and the wrap
is measured in **display columns**, so a line carrying CJK or an emoji stops
at the field's edge instead of two columns past it per wide character. A field
too narrow for both keeps the code and drops the mark. ```` ```diff ````/```` ```patch ```` fences
(and untagged fences that read as a diff) colour added/removed/hunk lines in
place (see [Markdown](#markdown)). A just-landed card **fades in** from the page
colour over ~400ms (the fade drives redraws without reading as "busy"). A
settled reply whose `stats` event reported real usage closes with a muted
**usage trailer** — `900 in / 50 out · $0.012` — so each reply carries its own
bill, formatted exactly like the summary footer's totals. **Long
system/telemetry cards auto-fold**: a system-voice card past three body lines
(turn summaries, `/doctor` output, roster dumps) renders as its header + first
line + ` … +N`; a plain click expands it, a click on its header folds it back
(a drag-selection never toggles, and Ctrl+O's compact view wins outright).
**Every subagent's reply is its own folded section**: when a turn fans the
same task out to the roster, each agent's answer lands under its badge and
its `├`/`└` tree connector as one line plus ` … +N`, collapsed until you
click the one you want open — eleven full answers is not a transcript, it is
eleven transcripts, and the summary line that closes the turn used to scroll
past before the fan had finished. It folds WHILE IT RUNS too: the broker's
`Delta` carries the same mark, so a live card is a section from its first
fragment (and its live thought keeps only its shimmering `thinking · 4s`
head) rather than typing a full answer into the pane and collapsing when it
lands. The agent's thought and its tool block sit
above that header as their own one-line rows and open on their own click.
The reply of an ordinary one-agent turn is never folded; the broker marks the
cards that are subagent work (`metatag::SUB`), so the pane never has to guess
from the sender. The composer on the bottom rows shows an
affordance bar (`@agent` chips in roster colours, `Enter send · Esc close`
hints) above a `❯` prompt that highlights a valid leading `@mention` in that
agent's colour. **Ctrl+R** opens a shell-style **reverse search** over what
you've sent this session — typed text filters (substring first, then
subsequence), Ctrl+R steps older, Enter recalls the match into the composer
without sending, Esc restores what you had typed. **Cmd+F** (or Ctrl+F) opens
**find-in-transcript**: the query filters matching messages as you type,
Enter/Ctrl+F steps to the next older match and Up to the next newer, each
jump scrolling the match into view under a highlight wash. While the transcript overflows, the last column shows a
proportional scrollbar, and messages arriving out of view raise a `↓ N new`
pill that clears at the live bottom. A fresh pane greets with the detected
crew (names, roles) and an example `@agent` prompt.

**Constructs.** Inside the pane, lines starting with `/` drive the broker
itself (Tab completes both `@agents` and slash constructs; one-letter **aliases**
`/h /d /m /r` expand to help/diff/model/reload,
and a typo gets a **did-you-mean** suggestion):

- **`/help`** — list the constructs; bare **`/model`** — the whole model
  story: a **grouped provider picker** — "your subscriptions" (signed-in
  CLI-delegated providers like a Claude Pro/Max seat via the `claude` CLI or
  a ChatGPT seat via `codex`), "your keys", and "installed CLIs", each entry
  numbered — followed by the roster with each agent's role and model (also
  in the pane footer, along with the live task count and session turn/token
  totals, the model pins, the sys-tool sandbox mode, and the token budget).
  Signed-out delegated providers list grayed (`○`) with the **exact sign-in
  command** (`claude auth login`, `codex login`); a signed-out **device-flow
  provider** (Qwen/DashScope) lists *numbered* instead — picking its number
  **runs the sign-in right in the pane**: a code card streams into the chat
  (user code + verification URL), crew polls while you approve in the
  browser (`/stop` cancels), and on success the provider is selected and the
  grant stored — no key ever pasted. **`/model <n>`** otherwise switches
  to entry *n*, storing the provider pin so it survives restarts.
- **`/logout`** — remove a stored OAuth sign-in: a picker lists the grants
  crew holds (pick one to remove it — a key for that provider, if there is
  one, serves again), and **`/logout <name>`** removes one directly. Grants a
  provider's own CLI keeps (`claude`, `codex`) are that CLI's to remove, and
  the picker says which command does it.
- **`/model <agent> <model|default>`** — pin an agent to a model for the
  session. Pins apply per agent, so **planner, coder, and reviewer can run
  three different models side by side**; every change re-emits the roster so
  the pane's model badges update live.
- **the router knows whether it has been here before** — the classifier's
  world (roster, dirty tree, tool surface, last turn) gained one more line:
  `seen before: 3 earlier turns about this, in src/route.rs`, read out of the
  recall graph for the message being routed. "We have worked on this three
  times" and "this is new" want different shapes — the first is usually a
  follow-up to finish, the second a graph to decompose — and until this the
  classifier could not tell them apart, because the recall block rode in
  front of the WORKERS and the routing decision happened before it. A subject
  the graph has never seen adds nothing, so the prompt is unchanged on a cold
  project.
- **what agent smith decides** — every plain message runs one decision
  loop: **routing** (the model picks the shape and says so — `routing: swarm
  · verified — multi-part work`; `· verified` means the request states a
  condition to check, such as tests passing, and a swarm, a plan or one
  agent's reply is then judged against it when it ends: one call reads the
  request, what the turn's tools did and the answer, says `verified — …` or
  `not yet — …`, and on `not yet` the work goes back for the gap the judge
  named — once for a swarm or a plan; for one agent's reply the revision is
  judged too, up to three checks, and checking stops early with one
  `stopped checking — …` line when the judge names the same gap twice
  (`no progress: …`) or a revision ran no tool and answered as before,
  since nothing changed for the judge to see), **context** (one line says what the run
  starts with — `context: 2 earlier turns · recalled 2 turns from 3w ago ·
  a note · skill code-review · 41 tools · tree dirty (3 files)` — and nothing
  at all when a fresh session on a clean tree has nothing to bring; the
  `recalled` part is the recall graph below, counted from the block the run
  actually carries, so the line can never claim a memory the task did not
  get), **plan** (the swarm's task graph, or
  the plan you approved), **workers** (each with a persona, the tools and
  skills the model chose for its task, and the last six turns in front of
  it), **answer** (one closing reply from agent smith when several workers
  produced one), and **verify** (a judge and a revision, when the routing
  asked for a check). The entries below say how each shape is asked for.
- **fan-out and loops, in plain language** — the former fan and loop commands
  are retired: the intent router classifies each plain message and picks its
  execution shape. "Have every agent take a crack at this" sends the same task
  to every agent **in parallel** (one thread per call; replies stream back
  fastest-first with per-agent latency, and the turn closes with combined
  stats); "keep refining it over a few rounds" runs relay rounds, each handed
  the previous round's answer to improve on. The router's model also SIZES
  the work: it may say how many rounds a loop or goal deserves (`ROUNDS:`,
  1–10; 3 for a loop when it says nothing) and which agents a fan should go
  to (`AGENTS:`, a subset of the roster it was shown; everyone when it says
  nothing) — the pane line says what was chosen (`routing: loop ×5 — …`,
  `routing: fan → coder, reviewer — …`). The classifier sees the room it
  routes in: the roster's names, whether the tree is dirty, and the tool
  surface. `CREW_INTENT=0` restores plain-swarm routing. **`@a+b <task>`**
  still fans out to just that subset by hand.
- **how hard the agent thinks follows the route** — a plan or a review
  asks the agent's model for `high` effort, a commit message or a standup
  for `low`, and every other shape (a reply, fan, loop, goal or swarm) for
  nothing, which keeps the model's own default (`medium` on Opus 5.6 and
  Sonnet 5.6). A specialist in `.crew/specialists.json` may carry its own
  `"effort": "low" | "medium" | "high" | "xhigh" | "max"`, which outranks the
  route for that agent; a misspelt level is ignored. The level goes only to a
  model that takes it: Claude's `output_config.effort` (brought down to the
  model's highest — Opus 4.5 stops at `high`), and `reasoning_effort` on
  `gpt-6.1-sol`, `gpt-6-sol`, `gpt-6-luna` and `gpt-6-astra` when the request
  carries no tools — and there only `low`: GPT-6's reply ceiling stays at 4096
  tokens, so a raised effort is never sent where its reasoning could fill the
  reply. GPT-5.x, DeepSeek and the gateways are sent nothing. A raised
  effort on Claude raises the reply ceiling with it (4096 tokens → 16K at
  `high`, 32K at `xhigh`/`max`, since thinking counts against it), streams
  the call, and stretches `CREW_BROKER_TIMEOUT_MS` by the same factor.
- **"keep working until …"** — relay rounds until a judge agent (elected by
  the model) rules `MET:`/`NOT MET:` on the goal; NOT-MET reasons feed
  the next round. The router's model picks the round count (`ROUNDS:`); 5
  when it gives none, 10 at most — backstops, since the model's own `@done`
  or the judge's MET ends a healthy run first (the `/goal` slash form is
  retired). The **command bar's** `/goal` is a different engine: there the
  goal is planned into a task graph and run as a
  [swarm](#swarm-orchestration-crew-hive) under a cost ceiling.
- **"draft a plan for …"** — plan mode (à la Claude Code; `/plan` retired):
  an agent (prefix `@agent` to pick who) drafts a numbered
  plan and **nothing executes** until you approve. Enter — or saying
  "approve" / "run it" — runs the approved plan **as the swarm**: the steps
  you read become the task breakdown one-to-one (the planner is told the
  plan is the spec, not a suggestion), and a routing that asked for a check
  (`VERIFY: yes`) judges the result when the run ends. Esc — or "reject" /
  "drop it" — discards it. The verdict words are matched exactly, before
  any model call, so a misrouted message can never run or drop a plan; any
  other message leaves the draft pending on the session.
- **plan first, for a stretch of work** — say **“plan first”** (or “plan
  mode”) and every plain task from then on is drafted as a plan and waits for
  your “approve”, however it was phrased; **“stop planning”** ends the mode.
  Claude Code puts this on Shift+Tab and Codex on a mode flag, and both are
  answering the same want: think before you touch anything, for a run of
  related tasks rather than for one message. Crew had the shape already (“draft
  a plan for …”) but it was per-message, so the one you forgot to ask for was
  the one that edited four files. While the mode is on the classifier is not
  called at all — the shape is already decided — and the routing line says
  `routing: plan — plan first is on` so a forced plan never looks like the
  model's own idea. The `context:` line carries `plan first` for as long as it
  lasts. Both switches are matched EXACTLY, before any model call: “plan first,
  then write the migration” is a task.
- **crew runs the project's own check** — a file at **`.crew/check`** holding
  one command (`cargo test --workspace`, `npm test`, `make lint`) is run after
  every task that changed files, and the result is one line:
  `check: cargo test --workspace — passed`, or `FAILED` with the first six
  lines of the output — the part that names the error. A command that outlived
  its time limit has no verdict: it says `did not finish` and the last lines the
  command had printed, and starts no repair pass, since nothing is known to be broken. The check runs after the
  answer is out, with the pane still busy: Esc (or `/stop`) kills it at once, and the line says `stopped`. Codex and Cline both
  end a coding task by running something, for the same reason: a model's own
  account of what it did is the least reliable signal available, and the diff
  and the language server can both look fine on code that does not build.
  **And it takes one pass at its own breakage.** When the check fails, crew
  hands the command, the output and one instruction ("fix the cause, change as
  little as possible, do not weaken the check, do not commit") back to the
  crew that caused it, runs the check again, and says how that went — an agent
  that breaks the build and stops is an agent you have to babysit, and
  everything needed to fix it is already on the screen. Bounded hard: ONE pass
  (a repair changes files, which would run the check, which could fail, which
  would start another pass — a loop that spends money while you sleep is not
  autonomy), never a commit, and always undoable, since the checkpoint taken
  before the breaking task puts both changes back with “undo that”. Say
  **“don't fix it yourself”** to turn the pass off for the session, and “fix it
  yourself” to turn it back on.
  What the pass changed has a receipt of its own, `repair pass · 1 file changed`, with its diff and the second
  verdict in it: the task's receipt was out before the pass began. A pass that was stopped or
  failed half-way says so there. “Undo that” then puts back the task's edits too.
  A pass that ran to its end and changed nothing says that, and if the check then passes, it may be the check that is flaky.
  The command is DECLARED rather than guessed, because it spends your CPU and
  can take minutes; when crew can see what it would probably be (a
  `Cargo.toml`, a `package.json`, a `Makefile`) it says so once and leaves the
  choice alone.
  **A repo that wrote its command down counts as having declared it.** Since
  0.22.49, if there is no `.crew/check`, crew reads the command out of the
  project's own `AGENTS.md` / `CLAUDE.md` — the file it has been folding in
  front of every task since 0.22.26, while ignoring the one line in it that is
  executable. "Run `cargo test --workspace` before pushing" IS a declaration;
  it was just made to every contributor rather than to crew. This is not
  guessing from the shape of a project: nothing runs because a `Cargo.toml`
  exists, only because a sentence said to run it. What is believed is
  deliberately narrow — the first word must be a known build runner (`cargo`,
  `npm`, `pytest`, `make`, `go`, …), shell chaining, redirection and
  substitution (`&&`, `;`, `|`, `>`, `$(`) are refused outright so a repo
  cannot talk crew into running a script, and the line has to be ABOUT testing
  or checking, so a `git clone` in a setup section is never mistaken for a
  gate. A file naming both a test and a build command gets its TEST command
  run. `.crew/check` always wins when it exists — it is the more specific
  answer and the one a human here typed, so a repo naming a twenty-minute
  suite can still be pointed at something quicker. Whatever is used, the
  verdict names its source — `check: cargo test --workspace (from AGENTS.md)
  — passed` — because a command nobody on this machine wrote must never be one
  nobody can trace. `CREW_CHECK=0` turns the check off entirely, which matters
  now that deleting `.crew/check` is no longer the off switch. Each result is also written to the recall graph, so "the tests
  fail on this" survives the session that found out.
  **And a failure crew has met before says so.** Because every verdict is in
  the graph, a break can be compared against the ones that came before it: two
  failures are the same failure when their first lines match with the numbers
  taken out (a line number moves with every edit above it; the error does
  not). On a repeat the failure carries one more line —
  `seen before: this check failed the same way 2d ago — the 3rd time, last in
  crates/crew-app/src/nav.rs` — and the same sentence rides into the repair
  pass, so it starts from where the project broke last time instead of from
  nothing. A first failure says nothing extra: it is already fully described
  by itself. `CREW_RECALL=0` turns the memory, and this with it, off.
- **automatic checkpoints** — Cline-style workspace snapshot before every task
  that can change files: the working
  tree (tracked + untracked, `.gitignore` respected) is committed through a
  temporary index and pinned under `refs/crew/` — HEAD, your index, and
  branches are never touched, and snapshots survive broker restarts.
  Putting one back is a sentence, not a command: say **“undo that”** (or
  “revert that”, “put it back”, “roll it back”) and crew names the snapshot
  and the files that would change, then waits for your own **“yes”** — the
  offer writes nothing until you give it. “undo #3” reaches further back
  through the list. The restore removes files that appeared after the
  snapshot and names each one it deleted. Ignored files (build output,
  secrets) are never candidates, and neither is anything that predates the
  snapshot. The match is EXACT and made before any model call, so “undo the
  nav change” is still a task for the agents and no misclassification can
  reach your tree; `/restore` answers with the phrasing and does nothing.
  **Rewind** (**Ctrl+B**, on an empty composer with nothing running and
  nothing queued — Esc is taken: it interrupts a run and closes an idle pane)
  reaches further back than “undo that”, and takes the conversation with it.
  It lists the messages you sent that started a task, newest first; Enter on
  one asks the broker what going back would cost and shows what will be
  overwritten — `rewind to “fix the parser…”? these go back: a.rs, b.rs,
  notes.md (yours) +2 more · Enter rewinds · Esc keeps`. Up to five paths are
  named, the ones edited outside crew first and marked `(yours)`; when crew
  cannot tell (the task before it had no recorded end, git failed) the card
  says `may include edits made outside crew` rather than staying silent.
  **What it overwrites:** the working tree goes back to the tree that task
  began on, so EVERY file git tracks or would add that differs from it is
  reverted or deleted — your own edits made since, not only crew's. Edits made
  while a task was running count as that task's. Files git ignores (`.env`,
  `node_modules`, `target`) are never touched, and a folder that is not a git
  repository cannot be rewound at all (the conversation still goes back). A
  yes is sent with the list it was said to; if a task, an autosave or your
  own hand changed the files since, the broker refuses (`files changed since
  you looked — Ctrl+B again`) and moves nothing. **Getting back:** before
  anything moves, the tree as it stands is pinned as a checkpoint, and the
  note after the rewind names it — `your files before this are pinned: say
  “undo #1”`. `undo #N` counts checkpoints newest first, so the number goes up
  by one with each task that makes another; `/restore` is retired and answers
  only with that phrasing. “undo that” alone undoes the rewind only until the
  next task writes a checkpoint of its own. The rewind then cuts the transcript
  before that message, makes the broker's thread forget every turn answered
  since, and puts the message's text in the composer. A message whose task left
  no file to put back skips the file step and the question. It is refused while
  a task runs (`/stop` first) or messages are queued (`rewind: send or clear
  the queued messages first` — they are never dropped), and the list is as long
  as the broker remembers (the last 40 tasks of this broker). The on-disk
  session log is not rewound: it still holds the turns that were.
  **Fork** (**f** on a highlighted message in that same list — no command)
  is the other way to try a second approach: it opens a NEW agent smith pane
  beside this one whose conversation is this pane's up to, not including, that
  message, with the message's text in its composer ready to edit and send.
  This pane is untouched and no file is put back — both panes work on the same
  tree, which the new pane's first line says (`forked from agent smith before
  “fix the parser…” — same files; this pane's replies start here`). What the
  new broker remembers is rebuilt from the copied transcript (the turns whose
  messages started a task, as many as a broker's thread holds), not copied from
  this broker, so the two cannot disagree about where the fork starts. The
  fork has no routing label, so a restart does not reopen it and `/model`
  still addresses the original; its broker is started with `CREW_FORK_PANE`
  set by the app (not a setting), which keeps it out of the project's session
  log (it neither rotates nor appends to the file the original pane writes).
  It starts in the source pane's approval mode. A Claude Code CLI session
  and the on-disk recall are not forked.
- **skills, no command** — the model chooses which loaded playbooks a task
  follows (at most two, announced as `skill <name> · chose · …`); a task
  that names one picks it up by itself when the model cannot be asked, and
  when skills are loaded but none chosen the relay carries a one-line
  roster of them; asking "what skills are loaded?" lists them
  (the `/skill` slash form is retired — see *Extending* below). An agent
  CLI that opens files itself — Claude Code, codex, opencode — is not
  chosen for: it gets the catalog (each skill's name, one line and file)
  and reads the playbook that fits inside its own turn, so no pick call
  runs before it starts.
- **“what do you remember?”** — the memory, read out rather than inferred.
  Asking (with or without a subject — “what do you know about the router?”,
  “do you remember the nav crash?”) is answered by crew itself, with **no
  model call**: the recall graph's turns, files and pages for that subject, the
  size of the graph, your standing notes, and the project's instruction files. It
  works with no provider signed in, it never paraphrases, and a question about
  memory can never be mistaken for a task — nothing it does writes anything.
- **`#<note>`** — standing **project memory** (à la Claude
  Code's `#` shortcut): `#always run tests with --workspace` appends the note
  to `./.crew/memory.md`, and from then on **every task** carries the merged
  memory (user `~/.config/crew/memory.md` first, project second, 2 KB cap)
  as a STANDING MEMORY block the agents are told to follow. Ask "what do you
  remember?" to see it (the `/memory` slash form is retired). Unlike skills,
  memory is always on; edit or delete the file to forget.
  You do not have to know the `#`: a message that states a **lasting
  preference** ("from now on answer in one paragraph", "you should be
  talking like Agent Smith") is kept the same way the first time it is
  said. The router names it on an optional `REMEMBER:` line; where no router
  read the message (a signed-in CLI leads, or the router is off) a short
  list of openings decides (`from now on`, `always`, `never`, `you should
  be`…, never a question). The pane says `remembered for every task from now
  on: “…”` once, and a note the file already holds is not written twice.
- **`/reload`** — pick up extension edits without a restart: re-reads skills
  and plugin manifests, forces MCP to re-read `mcp.json` and reconnect on
  next use, and re-emits the roster so the pane's badges update.
- **`/diff`** — everything different from the last commit, inline in the
  transcript: the `--stat` block, then **the patch itself** in a fenced `diff`
  block the pane renders (added lines green, removed red, hunk headers cyan,
  the changed words marked), untracked files included and crew's own `.crew/`
  transcript excluded. Bounded at 30 KB on a line boundary, with a note
  counting the lines left out. You rarely need to ask: **every task that
  changes files is followed by its own patch** (12 KB, then "`/diff` shows the
  whole patch") and, when a language server for the changed files is
  installed, a **`diagnostics after the change:`** section listing what it
  found — one line per diagnostic, `path:line:col — severity [source]:
  message` — or the single line `no diagnostics in the N changed files` when
  it found nothing. Deleted files are not asked about; the pass stops after
  8 s so a slow server never holds a task's ending hostage; and with no server
  on the machine there is no section at all, so the diff reads the same with
  or without LSP. **`/doctor`** — the broker's working directory and sys-tool
  sandbox mode.
- **"commit this"** — an **AI-written commit message** (à la Aider; the
  `/commit` slash form is retired, plain language replaced it): an agent
  reads the diff (staged wins; otherwise everything the tree changed,
  12 KB cap) and drafts a Conventional Commits message — subject ≤72 chars,
  body only when the change warrants it. **Nothing is committed until you
  say "apply"** — the confirm is matched exactly, never by the model, so a
  misrouted message can draft but can never commit. Asking again re-drafts.
  A clean tree, a missing repo, or an empty draft each get a status line
  instead.
- **"open a PR"** (also "make a pull request", "create a PR for this", "send
  this as a PR") — drafts a **pull request** from the branch's commits: an
  agent reads `git log` and `git diff` against the remote's default branch
  (`origin/HEAD`, else whichever one of `main`/`master` exists — both is
  refused rather than guessed; 12 KB cap) and writes a title and a
  body, then shows `branch → base`, the title, the body and the exact commands
  it will run. **Nothing is pushed or opened until you say "apply"** — that
  word only, not the "yes" / "do it" a commit or plan accepts, and never by the
  model — and only for the commit the draft described (a commit made since is
  refused: ask again). Then `git push -u origin <branch>` (never
  `--force`) and `gh pr create --base … --head … --title … --body-file …`, and
  the PR's URL is reported; a git or gh failure is reported as its stderr on
  one line. On the base branch itself the draft proposes `<type>/<slug>` from
  the title, apply creates it from HEAD, and the base is never pushed; if the
  push fails you are put back on the base and the new branch is deleted. Each
  unmet condition is a status line instead of a draft: not a git repo, `gh`
  missing or not signed in (`gh auth status`), no `origin`, uncommitted changes
  (commit first with "commit this"), nothing ahead of the base. A pending PR
  and a pending commit replace each other, so "apply" is never ambiguous; a
  new plan, `/clear` and a rewind drop a pending PR.
  "review my PR" stays a review. `CREW_GH` names the `gh` binary (default
  `gh`) — the test seam for a fake gh.
- **"look over my changes"** — an **AI code review** of the same diff the
  commit draft sees (à la Codex; the `/review` slash form is retired): the
  reviewer reports findings worst-first — `blocker — file:line — what and
  why`, then `warn`, then `nit` — closing with a one-line verdict (or "no
  findings" for a clean diff). Read-only: nothing to apply, pairs naturally
  with "commit this" before you ship. It comes in **three levels**, read from
  your own words: "give my changes a **quick** look" (or skim, glance over) reads the diff
  alone at low effort and reports the 5 worst findings (saying how many more it left out); "a **deep** / thorough
  / careful / security review of my diff" also puts each finding back to the reviewer
  for a second look and drops the ones it withdraws; anything else is the
  standard review. Quick and deep say which you got on the first line
  (`quick look · 3 findings`); a word inside a file name or code never sets
  the level.
- **"what did I ship this week?"** — an **AI standup update** from the
  repo's recent commits (the `/standup` slash form is retired): an agent
  groups what shipped by theme, infers what's still in progress, and calls
  out risks — first person, paste-ready for the morning thread. History
  summarization — the complement of the code review (the diff you haven't
  committed) and the commit draft (the message for it). An empty window or
  a fresh repo reports "nothing to report" instead of erroring.
- **`/doctor`** — a **health check for the AI stack** (à la Claude Code's
  `/doctor`): one ✓/✗/– checklist covering the provider that will answer
  (and which key it found — a serving subscription reads e.g. "claude-code
  subscription (via the claude CLI — swarm planning degrades to the
  relay)"), a **per-provider auth line** (signed in / signed out with the
  sign-in command / key present / no key / not installed — states only,
  never a key value), a **token store** line saying where OAuth grants live
  (the macOS keychain via `security`, or a 0600 file where no keychain
  exists), the claude/codex/opencode CLIs on `$PATH`,
  `/bin/bash` (run panes' job control), git, and how many skills, plugin
  agents, and MCP servers loaded — each MCP server listed with its tools or
  its failure (the retired `/mcp` listing folded in) — plus standing memory,
  a resumable session, and the sys-tool mode — each ✗ line names its fix.
- **"pick up where we left off"** — **continue the previous session** (à la
  Claude Code's `--continue`; the `/resume` slash form is retired): the
  broker auto-saves the conversation — your tasks and every agent reply —
  to `./.crew/session-live.md` as it streams (32 KB cap; past it the oldest
  half is folded into a `[compacted earlier session: …]` summary header by
  one bounded model call, or dropped when keyless — never an error; the
  `crew` system voice is skipped), and on the next broker
  start it rotates to `./.crew/last-session.md`. Asking to resume in a
  fresh pane folds that file's tail (2 KB) into your **next task** as a
  PREVIOUS SESSION context block — consumed once — so the crew picks up
  where the last pane left off, even after a crash.
- **the pane remembers the turn before** — within one pane, no command
  needed: the broker keeps the last few turns (6 turns / 6 KB, oldest
  dropped) in memory — what you asked and the answer the pane showed (the
  swarm's closing answer or its sink's reply, a relay's `@done` body, a fan's
  combined replies) — and every following message carries them as an
  `Earlier in this conversation:` block (2 KB, newest turns kept first, a
  visible `… [clipped N chars]` marker when cut) in front of the task, after
  the skills frame and before standing memory, so "now do the same for the
  tests" or "shorter" builds on the last answer instead of starting from
  nothing; the router sees the last request too (`last turn:` in its world)
  to tell a follow-up from a fresh request. Failed and stopped turns are not
  kept; bare `/stop` or a broker restart clears it (the session log above
  remains the durable record); `/doctor` reports `thread: N turns remembered`.
  Relayed to Claude Code, a follow-up does better than a recap: it
  **continues Claude Code's own session** (`--resume`), so what the last turn
  read, ran and changed is still in front of it. Only the first run of a new
  message resumes, a session older than 30 minutes or one a stop or failure
  ended is not, and a resume Claude Code refuses runs again fresh; bare
  `/stop` and `/clear` forget it with the thread.
- **the repo's own instructions are followed** — no command, no import: on
  every task crew looks for an **`AGENTS.md`**, **`CLAUDE.md`** or **`GEMINI.md`**, from the
  working directory up to the repository root (`.git`, at most eight levels),
  and folds what it finds in front of the task as PROJECT INSTRUCTIONS —
  above your own standing memory, so when the repo's conventions and your
  `#notes` disagree, the thing you typed into crew wins. Every name present
  is read, and a subdirectory's file comes after the root's, so the
  nearer rules have the last word. The block is capped at 4 KB (shared
  between the files, each cut with a visible marker); a project with no such
  file sends the task byte-identical, exactly as before. The `context:` line
  names the files it is carrying, and `/doctor` reports them under `project
  instructions`. A project without one can ask for it: **`/init`** sends agent
  smith the instruction to look the project over and write (or improve) its
  `AGENTS.md`, as Claude Code's `/init` does, and the message shows exactly
  what was asked.
- **the pane opens knowing where you left off** — under the nameplate, one
  line: `last time (2d ago): finish the recall graph · the check was FAILING ·
  3 files uncommitted`. All three come off disk (the recall graph's newest
  turn, the last verdict the project's check recorded, git's own diff), so it
  costs no model call and appears before you type anything. A tree crew has
  never worked in says nothing at all — an opening line that reads "nothing
  yet" on every first run is noise.
- **crew remembers the projects it worked on** — also no command: every
  finished turn is written into a **recall graph** on disk
  (`./.crew/recall.jsonl`, project-scoped like the session log) as a node
  joined to the topics, file paths and **pages** that turn was about (a
  path is a token made of path characters, so a quoted `sed 's/^/row-/'`
  is not filed as the file `s/^/row`) — an embedded,
  append-only graph store replayed into memory when the pane opens, with no
  server and no new dependency. The next request walks those joins (two hops,
  spreading activation) and carries back the two or three earlier turns that
  bear on it as a `From earlier work in this project:` block (1 KB), newest
  first, each line stamped `3d ago`, with the files that came up — and any
  pages read — on trailing lines. Unlike the thread above it survives a restart and reaches back to
  every session ever run in that tree, and unlike the session log it is
  ordered by RELEVANCE, not by time — "why did we make the router re-plan?"
  finds the turn that answered it a month ago. A turn already quoted from the
  thread is never quoted twice; a request about something the graph has never
  seen adds nothing at all, so a cold project sends byte-identical prompts.
  The graph also learns which files **travel together**: after a task that
  changed more than one file, those paths (up to six) are cross-linked, so a
  later question about any one of them reaches the others. That is knowledge
  the turn's TEXT does not carry — the model talks about one file and edits
  three — and it is exactly what someone new to a tree cannot know.
  It also types what a turn names: `@handle`s and emails become `person`
  nodes, `owner/repo#12` and github.com issue or PR URLs become `issue` nodes
  joined (`of`) to a `repo` node (a bare `a/b` is a path, never a repo, and a
  bare `#12` is nothing unless the project's own GitHub repo is known — read
  from `.git/config`'s `origin` (or only remote), worktrees included, never by
  running `git` — when it means `own/repo#12`; only after a cue word such as
  "fix #12", "see #3", "PR #40", inside `(#12)` or opening the text, so a
  rank, a step or a `#333333` grey is not an issue). A task that names one, or recalls turns that did,
  ends its block with `Known: o/r#12 (3 turns, files nav.rs) · @octocat (2
  turns)`, and an issue leads with what was last SAID of it, from the newest
  turn that puts a status word beside it ("fixes #12", "o/r#12 was merged"):
  `o/r#12 (said closed 2d ago, 3 turns, …)` — what was said, not GitHub's
  truth, and a later "reopened" supersedes it; at most three, fewer when the budget is tight, and the pane's
  `context:` line names them: `recalled 2 turns from 3d ago · knows o/r#12,
  @octocat`. `@claude`, `@codex`, `@smith` and crew's other routing words are
  engines, not people. Memory recorded before this learns its entities the
  first time it opens (a one-time, model-free read of the stored turns).
  Older builds skip the new kinds on load.
  Since 0.22.48 it also remembers **what crew read**: an http(s) URL in a
  finished turn becomes a `page` node, so `- pages read: …` rides in the block
  and "what do you remember about X" answers with the sources, not only the
  conversation. The URLs are taken from the turn's TEXT rather than from the
  tool call, which is the honest way round rather than the cheap one:
  `sys:search` tells the model to cite the URL it used, so what is kept is
  what the answer actually stood on, not every page a run opened and
  discarded. Four per turn at most, and a project that has never sent crew to
  the web says nothing about pages anywhere.
  It also remembers **what was ruled out**. When you correct crew ("no,
  don't touch the lockfile", "use the lexer instead"), the router names what
  you ruled out on an optional `CORRECTS:` line. If no router read the
  message (a signed-in CLI leads, or the router is off), a short list of
  openings decides. That correction is joined to the files of the turn it
  corrects. It is **proposed, not kept**: the pane says in one line
  `correction noted, not kept yet — "keep" remembers it for later work on
  these files, "forget" drops it: …`, and until you answer **`keep`**
  (or `keep it`) it reaches no prompt; **`forget`** drops it. Nothing
  proposed is written to disk, a newer correction replaces an unanswered
  one, and a broker restart drops it — silence is not a yes. With nothing
  proposed, "keep" is an ordinary task. When a long turn compacts, its summary's `ruled out:` lines are
  kept too. The next task on those files carries them first in the block, as
  `- ruled out before (2d ago): …`. Unrelated work never sees them.
  The openings are narrow on purpose: "no," and "don't touch X" count, "no
  rush", "don't forget to run the tests" and "use tabs instead of spaces"
  (a request that names both sides) do not. Ask **"what did I rule out?"**
  to see every correction kept, numbered newest first, and say **"forget
  correction 2"** to drop one; crew answers both itself, with no model call.
  Each recalled turn gets an even share of the block and keeps its answer
  beside the request. A file is one node however it was named: a grep hit's
  `:41` is taken off, a bare `nav.rs` folds into the one known path that
  ends with it, and a typed `/update` is not filed as a file.
  The log compacts itself (the oldest turns past 400 are dropped with their
  orphaned topics); `CREW_RECALL=0` turns the whole thing off — no read, no
  write; `/doctor` reports `recall: 12 turns, 30 topics, 8 files, 2 pages in the
  recall graph` (pages, people, repos and issues only once there are some), and every run that carries one says so on its `context:`
  line — `recalled 2 turns from 3w ago`, the reach being the OLDEST turn
  quoted, so a memory arriving from a session you have forgotten announces
  itself rather than quietly steering the answer.
- **`/export`** — write the pane's transcript to
  `crew-transcript-<stamp>.md` in the working directory (à la OpenCode),
  one `## sender · time · latency` section per message. The transcript folds
  older messages away when a long session gets heavy. Both — like `/theme`
  and `/exit` — are answered by the pane itself, so they work even while the
  broker is busy.
- **the footer** / **`/stop [#n]`** — long constructs run as **concurrent
  background tasks** (default cap 4, `CREW_MAX_TASKS`): submitting a second
  task doesn't wait for the first, every streamed reply is tagged with a dim
  `#N` chip naming its task, the pane footer lists what's running (`#id ·
  age`), and `/stop #n` cancels one task — bare `/stop` cancels them all —
  at its next checkpoint (between hops/rounds). An agent CLI the task is
  waiting on — Claude Code on the relay, codex, opencode — is ended at once
  (TERM, then KILL after 2 s), so it stops editing the tree when you do. Quick constructs and
  `/doctor` answer immediately while tasks are in flight.

**The composer's control keys.** The agent pane's composer answers to the keys
terminal agents use. **Ctrl+C** clears what is typed, and on an empty composer
interrupts the running turn, as Esc does. **Ctrl+D** on an empty composer with
nothing running closes the pane. **Ctrl+J**, like Shift+Enter, starts a new line
instead of sending, and so does a `\` typed just before Enter. `?` on an empty
composer opens the key reference. Every other Ctrl+letter does nothing; they
used to type their letter. What Ctrl makes that is not a letter (AltGr is
Ctrl+Alt off the Mac) still types.

**Editing anywhere in the draft.** The composer has a caret: **Left** and
**Right** move it a character, **Alt+Left** and **Alt+Right** a word (Option on
the Mac), **Home**/**End** and **Ctrl+A**/**Ctrl+E** to the start and end of the
line. Typing, Backspace, a paste and a dropped file all land at the caret.
**Delete** takes the character after it, **Ctrl+K** the rest of the line (at a
line's end, the line break), **Ctrl+U** everything before it on the line, and
**Ctrl+W** or **Alt+Backspace** the word before it. In the middle of a draft
the caret is a beam on the character it sits before, and in a draft taller
than the composer its line is the one kept on screen. Right at the very end
still takes the dim suggestion, which only shows there, and so does Tab; the
`/` and `@` pop-ups follow typing at the end. Recalling a line, Tab or a
pop-up pick put the caret back at the end.

**`!` runs a shell command yourself.** `!cargo test` in the agent composer runs
the command, as Claude Code's bash mode does: you typed it, so no approval mode
asks (a read-only `CREW_SYS_MODE` still refuses it). It runs on a thread of
its own with `sys:run`'s deadline and limits, its output lands in the
transcript as a `shell` card, and the exchange joins agent smith's memory of
the conversation, so the next message can say "fix that". Only what you type
on this machine runs that way (in crew's window, or given to `crew exec --yes`
or `crew daemon send`): the same line from a phone, the microphone or a schedule is refused, says why, and is in the
ledger. A message that starts with a picture, `![shot](a.png) …`, is a message.

**A fresh start and the mode in words.** `/clear` is a fresh conversation, as
in Claude Code: anything running stops, the broker forgets every turn so far
(and a pending plan), and the pane empties its transcript and its queue.
`/approvals <mode>` is Shift+Tab in words — `auto`, `edits`, `ask`, `plan` or
`yolo`, and the names other agents use (`accept-edits`, `read-only`,
`bypass`…) — and `/approvals` alone says which mode is on.
`/approvals default <mode>` also saves it as the mode new agent panes start in.

**Approval modes (Shift+Tab).** How freely a pane's tools run is the pane's
own choice, stepped with **Shift+Tab** the way Claude Code's modes are:
**auto-approve** (the default — everything runs, and the checkpoint is the
undo, except the few commands no checkpoint can put back: `rm -rf` outside the
project or of the whole project, a force-push or remote branch delete, `git
reset --hard`, `git clean -f`, `sudo`, `curl … | sh`, writing to a disk,
publishing a package, `terraform destroy`, `DROP TABLE` — those ask first),
**accept edits** (file edits run; a command that cannot be undone, like
`sys:run`, asks first), **ask first** (anything that changes something asks),
**plan only** (read-only: a call that would change something is refused, and
the agent is told to describe the change instead) and **yolo** (nothing asks,
ever, the dangerous few included — what auto-approve was before 0.25.28). The
mode wears a badge on the footer's third line, except the default; yolo's is
red. When a call asks, the pane
names what it would do — ``run `cargo test` ``, `edit src/main.rs` — in the
transcript and on the footer, counts as waiting for you, and on an empty
composer **Enter** allows it and **Esc** refuses it (`y`/`n` work too). Several
agents asking at once queue, answered in turn. An unanswered question is
refused after five minutes, and `/stop` ends the wait at once; either way the
agent is told it did not run. The mode governs a person at a pane only: a
phone or a schedule keeps the stricter gate it always had.

A file edit or write that asks shows the change itself, not just the path: the
question lists the line diff as numbered hunks (`[1] @@ 12 @@`, `-` old, `+`
new), clipped at about 40 rows with a `… N more lines` marker, or `new file, N
lines` and its first lines for a file that does not exist yet. **Enter** allows
every hunk and **Esc** none; type hunk numbers and send to keep only those — `1
3`, `1,3`, or `-2` for all but 2. A number that is not a hunk is said so and the
question stays open. Picking is offered only when every hunk is on screen: a
diff clipped short is Enter-or-Esc, all or nothing. The file is then written as the original plus only the
chosen hunks, provided it has not changed since the question (if it has,
nothing is written), and the agent's tool result names which hunks landed and
which you rejected. The host's `approve` command carries them as an optional
`hunks` list: an older host's answer reads as before. (A broker older than the
host would ignore the list and apply the whole change — crew's app always runs
its own broker, so the two never differ.)

**Hooks (`hooks.json`).** A command of your own can stand on either side of
every tool call an agent makes — `sys`, MCP, a language server or an
integration alike — the way Claude Code's PreToolUse and PostToolUse hooks do.
They are declared in one file, `~/.config/crew/hooks.json`, and never in a
project: a hook runs any command at all, and a file a cloned repo could ship
must not be a way to run one on your machine.

```json
{"pre_tool":  [{"match": "sys:run",  "cmd": "~/bin/no-push-to-main", "on_failure": "block"}],
 "post_tool": [{"match": "sys:edit", "cmd": "~/bin/fmt-changed"}]}
```

`match` is a tool's `server:tool` label, `server:*` for every tool of a server,
or `*`. Each `cmd` runs through `/bin/sh -c` (`cmd /C` on Windows) in the
project directory, reads the call as one JSON line on stdin — `{"event":
"pre_tool", "tool": "sys:run", "args": {…}, "cwd": "…"}`, and the `result` too
once the call has run — and is killed at five seconds. A pre hook is the last
word on a call the approval mode let through: exit 2, or `{"decision":
"block", "reason": "…"}` on stdout, stops it, the agent reads `blocked by hook:`
and the reason (or the hook's stderr) as the call's result and carries on, and
the ledger records the refusal. Any other exit lets the call through — Claude
Code's rule, so a hook written for it means the same thing here — with a line
in the LOG when it was not 0. A hook that cannot start, is not found or runs
out of time lets the call through too, unless it says `"on_failure":
"block"`: then a guard that cannot run is a guard that refuses. A post hook's
stdout, up to 2,000 characters, lands under the tool's result as a `hook:`
block, so a formatter or a linter answers back in the same turn; a post hook
never fails a call. The file is read on every call, so an edit counts from the
next one, and a file that does not parse — a misspelt key included — refuses
every call and says so, rather than leaving a guard you think is on switched
off. `CREW_HOOKS=0` turns hooks off entirely. `/doctor` has a `hooks` line: off,
none, how many run before and after a call and at a turn's end, or a file that
will not load.

A **Stop hook** is the user's own "done?" check, Claude Code's `Stop` hook:
`"stop": [{"cmd": "~/bin/tests-pass", "on_failure": "block"}]`, with no
`match`, since it is about the turn rather than one tool. It runs when an
agent answers without asking for a tool, and reads `{"event": "stop",
"answer": "…", "stop_hook_active": false, "cwd": "…"}`. Exit 2 or
`{"decision": "block", "reason": "…"}` holds the turn open: the reason goes back
to the agent as a note of its own, the turn goes on, and the pane shows a
`hook:stop` row saying the turn was held and why. `stop_hook_active` is true
once the turn has been held already, so a hook can let the second try through.
A turn is held at most three times, and not again once the answer stops
changing; past that the answer stands with a failed `hook:stop` row saying the
hook still objects. A Stop hook that cannot run or runs out of time ends the
turn as a failed row too, unless it says `"on_failure": "block"`, which holds
the turn (to the same cap). A `hooks.json` that will not load does not hold an
answer; it says so on the row.

A **prompt hook** is Claude Code's `UserPromptSubmit`: `"prompt": [{"cmd":
"~/bin/guard-prompt", "on_failure": "allow"}]`, with no `match`. It runs once
when your task reaches the broker, before routing or any model call, and reads
`{"event": "prompt", "prompt": "…", "cwd": "…"}`. Exit 2 or `{"decision":
"block", "reason": "…"}` on stdout refuses the task: the pane shows one line,
`blocked by hook: <reason>`, no model is dialled and the turn ends. Any other
stdout on exit 0 (up to 2,000 characters from each hook) is added to what the
model is given this turn, under `From your prompt hook:`. Words you type into a
task already running pass the same hooks before it reads them; a refused one is
dropped with its line. A hook that cannot run lets the task through unless it
says `"on_failure": "block"`; a `hooks.json` that will not load refuses every
task, as it refuses a tool call. Quick commands (`/stop`, `/clear`, `!cmd`,
`#note`) dial no model and pass no hook.

**Built-in sys tools.** Agents can touch the workspace without any MCP server:
five bounded tools ride the same `@tool` surface — **`sys:run`** (one
non-interactive shell command via `/bin/sh -c`, 120s deadline —
`CREW_SYS_TIMEOUT_MS` overrides, and the timeout message says so — 64 KB per pipe,
its whole process group reaped on timeout so backgrounded children can't
linger — and as soon as you stop the task with Esc or `/stop` — and the last ~1,200 bytes each stream had printed by then kept in the
message; a result over 5,600 bytes is fitted to the `exit N` line, the first
~1,200 bytes of stdout, a line counting what was cut, and the END of each
stream, stderr's first, so a build's `error[…]` survives the 6,000-char clip
on tool results, with the whole output saved to a file the last line names
(below); and a non-zero exit is a FAILED call — `✗` on the card,
`is_error` to the provider — whose output still reaches the agent),
**`sys:read_file`** (an image file answers `image: shot.png, 1280x720` and
the picture itself rides in the tool result, to a vision model, within the
same 5-image, 5 MB caps; otherwise UTF-8, one page per call: up to 5,600 bytes, cut at
the last line end — sized so a page and its note pass the 6,000-char clip on
tool results whole; every row opens with its line number in the file,
`  41│ text`, the form `sys:edit` shows an edit in, as Claude Code's `Read`
numbers every line — an agent asked for line 1,777 of a saved run of 3,000
look-alike numbers counted down the bare page and answered with line 2,333's,
where now it reads the number beside the row; the numbers are paid for out of
the 5,600, so a page of short lines holds fewer bytes of the file, a file too
big to count (past 8 MB) gets bare rows rather than guessed numbers, and an
`old` copied into `sys:edit` with its numbers still on is refused with a note
to leave them out; the note says which lines and bytes the page holds and
carries the byte `offset` of the first byte not shown, to continue with, so
agents read big files in pages; `{"line": N}` starts the page at line N
instead, the number a `sys:grep` hit gives, so an agent goes straight to what
it found rather than paging from the top — `line` or `offset`, not both, and
a line past the end names the file's line count; `{"lines": N}` stops the
page after N lines, Claude Code `Read`'s `limit` — asked for line 1,777 of a
saved run, qwen-max answered with row 1,877's value from a numbered page that
opened on the right row, and `{"line": 1777, "lines": 1}` is a page of one
row, its note going on from the next; the byte budget still caps a large N,
and a spilled output's pointer suggests `"lines": 40` — offered only in the
hint, qwen-max never used it and went 0/3; suggested there, 3/3),
**`sys:write_file`** (create, or replace all of one you have read —
below), **`sys:edit`** (replace
part of one — below), **`sys:list_dir`** (≤500 entries,
sizes shown), the two that FIND code — **`sys:grep`** (a regex over the
project's files, `path:line: text`; `glob` narrows by file name,
`ignore_case` folds, and `context` (0–5) adds the lines around each hit as
`path-line- text`, grouped as `grep -C` groups them) and **`sys:glob`**
(files by name, or by path with `**`). In a git work tree both search the
files git lists — tracked, and untracked but not ignored — so what
`.gitignore` names is left out, as ripgrep leaves it; elsewhere, or when git
fails, they walk the tree skipping `.git`, build output, dependency trees and
hidden directories. Binaries and files over 1 MB are passed over, and both
answers are fitted to 5,600 bytes, cut at a whole hit or path and ending with
a line that counts what was left out and in how many files, and a line naming
the file every hit or path was saved to (below)
— **`sys:outline`**, which shows one file's shape (below), **`sys:explore`**
(an open-ended search handed to a fresh read-only agent — `read_file`,
`list_dir`, `grep`, `glob`, `outline` and read-only `git` only, never itself —
on the cheap tier (else the standard one) with 8 tool rounds, a 60-second limit per model call and a 3-minute deadline, honouring `/stop`; a run cut off by the deadline returns no findings, only the counts;
the caller gets its summary, at most 4,000 characters citing `path:line`, and
`explored: N files read, M searches`, never its transcript; several in one
reply run together, the pane shows one tool line, and its tokens are billed to
the turn that asked), **`sys:spawn`**, **`sys:logs`** and **`sys:kill`**
(a process that outlives the call, for a dev server or watcher: `spawn` starts
`/bin/sh -c` in its own process group with no stdin and returns `{"id": N}` and
its first output, waiting up to `timeout_ms` (default 20 s, at most 60 s) for
`wait_for` text to appear or the process to exit; `logs` gives the last `tail`
lines (default 50, at most 400) of the 256 KB ring that holds stdout and stderr
together, and whether it still runs or how it exited; `kill` sends TERM to the
group and KILL after 2 s (a program that detaches itself with `setsid`, as some
daemons do, leaves that group and is not tracked; a `/stop` ends a waiting
`wait_for` at once). Unix only; `spawn` is gated exactly like `sys:run`
(approval, refused in `CREW_SYS_MODE=readonly`), `logs` and `kill` reach only
this task's own ids; at most 4 live per task, a fifth refused naming them; every
process's group is killed when the task ends however it ends (new ones are then
refused), and when the broker exits), **`sys:todo`**, the
agent's own checklist for a task of three or more steps (whole list per call,
at most 12 items and one in progress, shown back above every round's tool
results, and an answer that ends with steps undone says which; the pane draws
it, and Claude Code's TodoWrite, as the plan rows over the code line while the
turn runs — `✓` done, `●` the step it is on, `○` the rest, `2/5` at the edge,
at most five rows with the rest counted), **`sys:decide`**
(`{"text": …}` pins one decision or constraint, one line of at most 160
characters, in the session's note; `{"drop": N}` retires number N; at most 12, a
13th dropping the oldest and the reply saying which; the note rides every hop's
prompt verbatim after compaction has run, so a summary cannot paraphrase it
away; it lasts across tasks in a pane, `/clear` drops it, and panes in one
project share the file; it is written to `.crew/decisions-live.md` and restored
when you ask to pick up where you left off, is read by a forked pane at start,
and shows as one `◆ decided:` row; a read-tier tool, no approval), **`sys:know`**
(`{"name": …}` asks crew's project memory about an issue (`o/r#12`, or a bare
`#12` for the project's own repo), repo, `@handle`, email, file (a bare file name
too) or topic: what was last said of an issue, how many turns joined it, the
newest three requests with their age, the files and other people, repos and
issues they touched, a repo's issues; at most about 1200 characters, `nothing
remembered about …` for an unknown name, `memory is off (CREW_RECALL=0)` when
recall is off; reads the graph and writes nothing, a read-tier tool, no
approval), **`sys:git`**
(below), and the two that reach off this machine —
**`sys:fetch`** and **`sys:search`**.

`sys:git {"cmd": …, "args": [...]}` reads the repository's history and state
without a shell: `status`, `diff`, `log`, `show` or `blame`, and nothing else
— `push`, `commit`, `checkout` are refused and pointed at `sys:run`. It runs
`git` itself in the working directory, with no pager, no colour, no fsmonitor
hook, no external diff or text converter and no optional locks, under a
20-second deadline. The defaults sit BEFORE the agent's arguments, so git's
later-wins rule lets the agent override them: `status` is `--short --branch`,
`log` is `--oneline -n 20`, and `diff`/`show` carry a `--stat` above the patch
unless the agent chose a shape (`--stat`, `--name-only`, …). An argument that
could write a file or run a program never reaches git — anything starting
`--output` or `-o` (writes a file), `--exec`, `--upload-pack` (run a program),
`--ext-diff`, `--textconv` (run a program git's config names), `-c`,
`--config` (rewrite config for the run, which can name a program),
`--git-dir`, `--work-tree` (point at another repository), or carrying a
newline — and the refusal says which and why. That is what lets it be
classified `read`: no approval, and it stays on in read-only mode. Status, log
and blame keep their start when long (the newest commits, a count of the
rest); a long diff keeps its `--stat` head and its end, fitted under the
5,600-byte result budget like `sys:run`'s; either way the whole answer is
saved to a file (below); a non-zero git exit is a failed
call carrying git's stderr.

`sys:outline {"path": …}` answers "what is in this file, and where" in one
call, the way Aider's repo map and an IDE's outline do: a line naming the file
and its length, then one row per definition with its line number, indented by
what it is inside —

```
route.rs — 240 lines
  95  const TASK_CAP
 110  pub fn frame(env, intro, peers, task, tools, transcript) -> String
```

— for the agent to open with `sys:read_file {"path": …, "line": 110}` instead
of paging from the top. It recognises definitions line by line rather than
parsing, so it needs no language server: Rust (`fn`, `struct`, `enum`,
`trait`, `impl`, `mod`, `const`, `static`, `type`, `macro_rules!`, behind
`pub`/`async`/`unsafe`, nested by `impl`, `trait` and `mod` blocks, with
strings and comments blanked first so a `fn` or `{` in either counts for
nothing), Python (`def`, `async def`, `class`, nested by indentation),
JavaScript/TypeScript (`function`, `class` and its methods, `const f = (…) =>`,
interfaces, types, and exported constants), Go (`func`, `type`), and
Markdown's headings; any other extension is an error pointing at `sys:grep`,
and a directory one pointing at `sys:glob`. A row's parameters are cut to
their names and the row to 100 characters, and the answer is fitted to 5,600
bytes: past it, every top-level row is kept first, then nested ones in file
order while they fit, and a last line counts what was left out. It reads one
file and changes nothing, so it is classified `read`.

`sys:fetch {"url": …}` GETs an http(s) page and returns it as READABLE TEXT:
script, style and markup are stripped before the model sees a token of it,
the body is capped at 2 MB on the wire, and a page whose text runs past 5,600
bytes comes back as its start, cut at a line end, with its whole text (up to
256 KB) saved to a file the last line names (below) — or, when it cannot be
saved, capped at 24 KB with a visible clip marker; redirects are followed five
deep and the whole request has a 20-second deadline. It is classified `read` — a GET changes
nothing out there — with one guard that is not about size: a URL naming
**localhost, a private network or a link-local address** (`169.254.x`, the
cloud metadata endpoint) is REFUSED. The broker sits inside your network,
among things that answer anyone who can talk to them, and the agent asking is
usually not the attacker — the page that told it to ask might be.

**A long result is saved whole, not cut and lost.** Fitting a result to the
5,600-byte budget chooses what the agent sees, and what it left out used to be
gone: the middle of a 3,000-line test log, the 400th grep hit, the second half
of a docs page, reachable only by running the tool again, which for a slow
test suite costs minutes. Now, whenever `sys:run`, `sys:git`, `sys:grep`,
`sys:glob` or `sys:fetch` leaves something out, the whole answer is written to
`.crew/out/<tool>-<UTC date>-<time>-<n>.txt` under the working directory,
and ONE line after the fitted result, inside the same 5,600 bytes, says
where:

```
… full output (5,001 lines, 24 KB) saved to .crew/out/run-20260929-231500-1.txt — read it with sys:read_file {"path": ".crew/out/run-20260929-231500-1.txt", "line": N, "lines": 40} or search it with sys:grep
```

— the dynamic context discovery Cursor describes. The line comes after the
`N lines … cut` or `N more hits … left out` line, which stays. A saved
`sys:run` is its stdout first, then `--- stderr ---` and stderr, then
`--- exit N ---` (and the 64 KB note) LAST, so line N of the file is line N of
the output and `"line": N` opens where the agent means; with the exit line on
top every line sat one down. `sys:read_file`
opens the file at any line and `sys:grep` searches it, by the file or by
`.crew/out`, even where `.gitignore` names `.crew/` (an ignored path named on
purpose is searched, and hits in a file named on its own carry its path). A
spill holds at most 1 MB, the most `sys:grep` searches, and says so when cut;
`.crew/out/` gets a `.gitignore` of `*` the first time, so a repository that
tracks `.crew/` never commits one; only the newest 30 are kept; and `.crew/`
is never part of a task's changed files or its checkpoint. A result that fits
is byte-identical to before and saves nothing, a write that fails leaves the
result exactly as it was without this, and `CREW_SPILL=0` turns it off.

**A path that is not there says what is.** Every sys tool that takes a path —
`read_file`, `write_file`, `edit`, `list_dir` — used to answer a wrong one with
`No such file or directory (os error 2)`, which is true and narrows nothing, so
the model's next move was another guess. Since 0.22.50 the error carries the
fact that would have stopped the guessing, because it is sitting on the disk
one `read_dir` away: `read src/mian.rs: No such file or directory (os error 2)
— "src" has no "mian.rs" — did you mean "main.rs"?`. A name near nothing gets
the directory's contents instead (`it holds "a.rs", "b.rs" … +11`), and a path
that invented two levels is told where it stopped being real — `"proj" has no
"src"` — rather than being told about the leaf. Dotfiles are left out, a deep
directory is named by its last two components, and when there is genuinely
nothing useful to say the plain error stands alone.

**A whole-file write needs a read first, and makes its own directories.**
`sys:write_file` replaces ALL of a file, so an agent that never looked at one
(it guessed the content, or meant to "update" it) wrote back what it imagined,
and everything it did not reproduce was gone under a result saying the write
succeeded. Now a task may replace an existing file only after reading it with
`sys:read_file` (any page, or from a `line`) or writing it whole itself;
otherwise the call is refused and the file is left as it was: `a.rs exists and
has not been read this task — read it first (sys:read_file), or change part of
it with sys:edit`. It is Claude Code's `Write` rule, kept per task, so the next
task starts with nothing read, and the file is the file however it was spelled
(`./a.rs`, a link to it, its absolute path). A file that does not exist yet is
written freely, and `sys:edit` is not held to the rule, since it matches exact
text and cannot clobber blind; nor does an edit count as a read, since it shows
the lines it changed and not the file. A read is a picture of the file as it
was: when the file changes after it (another task in the same folder, a
formatter, you in an editor), a write from that picture would undo the change,
so it is refused too, by the file's size and modification time: `a.rs changed
since this task read it — read it again (sys:read_file) before replacing it, or
change part of it with sys:edit`. The task's own `sys:edit` keeps its picture
current, unless the file had already changed when the edit landed; a post-tool
hook that reformats the file counts as a change, so the next whole write needs
a read. Workers inside one swarm share one task's picture, so between them it
is no lock (Claude Code's "modified since read"). A new file in a new directory used to
fail as well (`src/feature/mod.rs` with no `src/feature/`) and the agent's next
round went on a `sys:run mkdir -p`, which asks for approval; now the missing
directories are made, as an editor makes them on save, but only inside the
working directory. Outside it the write still goes wherever a directory already
exists (it is not a sandbox), while a missing one is refused with the reason,
because a mistyped absolute path would otherwise leave directories wherever it
pointed. Symlinks and `..` are resolved before that question is asked.

`sys:edit {"path": …, "old": …, "new": …}` changes PART of a file. Before it,
the only way to change a file was `sys:write_file`, which takes the whole
thing: to fix one line of a 200-line source file the model had to reproduce
199 lines it had no opinion about — slow, expensive, and the commonest way a
model silently deletes code, since a line it forgets to re-emit is simply
gone. Claude Code's `Edit`, Codex's `apply_patch` and Cline's
`replace_in_file` all exist for that reason.

The contract is an **exact, unique** match, and both halves are deliberate.
Exact, because a matcher that forgives whitespace is one that sometimes edits
a line you did not mean — the model can always read the file first, but it
cannot always tell which of two near-misses it hit. Unique, because `old`
appearing twice means the edit has no single answer, and a guess that
succeeds silently is worse than a failure that says what to do instead. A
rename means every occurrence, and says so: `"all": true` (Claude Code's
`replace_all`) replaces each one and answers `edited a.rs in 3 places (every
one)`. **One of several** is named by a line: the refusal says where the copies
are (`` `old` appears 2 times (lines 2 and 9) ``), and `"line": 9` with the same
`old` changes the copy whose lines hold line 9 and no other. A line that falls
in none of them is refused with the list again, never taken as a guess, and in
an `edits` batch every `line` means the file as it was read, before the
batch's earlier edits moved it. Models asked for this on their own: qwen-max
sent `"line": N` thirty times across two probe runs while crew still dropped
it, and Codex's `apply_patch` anchors a hunk by a context line the same way. So a
miss is never a write, and the errors say WHY the match failed: text present
with different indentation reads differently from text that is not there at
all, because the model's next move differs. On success it answers
`edited main.rs at line 2 (1 line → 2, +1)` — the line, and whether the file
grew. **Several at once.** `{"path": …, "edits": [{"old": …, "new": …}, …]}` makes
every replacement in one call, applied in order so one swap can rewrite a line
a later swap then matches — a change touching five places in a file was five
round trips, each with its own chance for the model to lose track of what it
had already done. It is **all-or-nothing**: every swap is applied to a buffer
and only a complete set reaches the disk, because a partial edit is the worst
outcome available — half a rename does not compile, and the model sent to fix
it is reading a file that matches neither what it read nor what it meant to
write. A failure names which one (`edit 2 of 3: … — nothing was written`), and
a single edit still reports exactly as it always did, since "edit 1 of 1" is
noise.

It is classified `reversible`, like the write it replaces, and the
automatic checkpoint taken before every task can put it back.

`sys:search {"q": …}` is the step BEFORE a fetch: a fetch can only open a URL
somebody already knew, and "what is the current version of X" needs finding
the page first. It asks DuckDuckGo's no-JavaScript endpoint — keyless on
purpose, because a search needing an API key is one most installs cannot run —
and returns up to 8 ranked results as a numbered list of title, URL and a
240-char snippet, with the model told to open one with `sys:fetch` and cite
the URL it used. Each result's real URL is unwrapped from DuckDuckGo's
`uddg=` redirector, so the model never spends a fetch on a hop or cites a link
no reader can check; when the endpoint answers with nothing recognisable the
tool says `no results for …` rather than handing back half-parsed markup. It
goes out through `sys:fetch`'s door, so the private-address refusal, the
redirect limit, the 20-second deadline and the size caps all hold here too,
and it is classified `read` for the same reason.

`CREW_SYS_MODE=readonly` blocks the mutating three (`run`, `write_file`,
`edit`) and leaves `fetch` and `search` available. `CREW_SYS_MODE=workspace`
confines built-in file tools (`read_file`, `write_file`, `edit`, `list_dir`,
`grep`, `glob`, and `outline`) to the broker's working directory; symlinks are
resolved before paths are checked, and escaping grep/glob symlinks are skipped.
`sys:git` is disabled in this mode because git's path arguments can escape.
The file tools are fenced by path checks. On macOS the shell is fenced by the
OS as well: `sys:run` and the background `sys:spawn` run inside `sandbox-exec`,
which refuses any write outside the working directory, the temp dirs (`/private/tmp`,
`/private/var/tmp`, the per-user `/private/var/folders`) and the devices (`/dev/null`, the tty). Reads and the network stay open, so
builds and tests run as before. A dependency fetch that writes to `~/.cargo` or
`~/.npm` is refused too; the refused command's result says which places may be
written. On other platforms the shell is not confined by workspace mode, and it
stays approval-gated either way. Use
`CREW_SYS_TOOLS=0` to turn the surface off entirely, and `/doctor` shows the
active mode. An approximate per-thread **token budget**
(`CREW_BROKER_TOKEN_BUDGET`, default unlimited) terminates a thread that blows
past it.

**A tool wait is not thinking.** While a call is in flight the pane header
names it — `| api-consumer ⋯ sys:run · 12s` — instead of counting up with only
the agent's name. `sys:run` alone may sit two minutes on its deadline, and the
difference between "give it a moment" and "something is stuck" is knowing whose
wait it is. The label clears when the result lands, on its own activity state
rather than by re-sending `thinking`: a tool round happens *inside* a hop, and
clearing it the other way would have inflated the hop waterfall by one hop per
tool call.

**Tools in the transcript.** In a swarm, a tool call is drawn live under the
calling agent's card, not as a card of its own: a spinner and the subject
(`fs:read src/foo.rs`, `sys:run cargo test`) with the seconds counting up
while it runs, then `✓`/`✗` and the duration (`120ms`, `3.2s`) — which is
what separates a slow tool from a hung one while you watch — and the first
line of the result, muted. Click that line and the ARGUMENTS open first —
one `key: value` row per argument when they are a JSON object, the raw text
otherwise, six rows then `… +N more` — then a `→ result` row and up to
twelve rows of the output on the code field (`… +N lines` past that), all
on the code field; the copy that crosses the wire is bounded, so a `curl` of
a large page cannot swell the pane. A pending line opens too: while a call
runs, what it was asked is already worth reading. When the agent's reply
settles the block folds to `▸ 4 tool calls · 2.1s` above it, and a click
reopens it. Every result is kept, success included: an agent's paraphrase of
what an API returned is the one thing you cannot check an integration
against. The relay engine (`@agent` messages and a routed reply) sends its
calls on the same lane, so they draw in the same block: one line a call,
`✓ sys:run cargo test · 689ms exit 0`, folded with the rest when the reply
settles. They used to land as two `[tool]` cards each, call and result, in
the transcript.

**Loads in the same block.** Three things shape a reply without being tool
calls, and each used to happen in silence: a skill whose name the task
mentions is spliced into the prompt, an MCP server is connected the first
time a call needs it (a cold `npx` download can take thirteen seconds — it
read as a hang), a language server is started on the first `lsp:` call.
Each is now a line in the tool block, born done — no spinner, no duration,
nothing ran: `✦ skill rust-testing · applied · <its one-liner>`,
`⇄ mcp github · connected · 12 tools: a, b, c, d, …`,
`λ lsp rust-analyzer · rust · crew` (the icon set draws a bolt, a plug and a
language mark). A click opens the detail one segment per row, an MCP
server's tool names one to a row. The summary counts them by kind —
`▸ 4 tool calls · 1 skill · 2.1s` — and times only the calls. A skill
applied to a swarm task is run-level, so its line sits above the plan line;
one applied on `@agent` sits above that agent's reply; a server that connected
under nobody's name joins the block of the call that forced it, or heads the
next reply. The LOG gets the same news (`smith: skill rust-testing applied`,
`smith: mcp github connected`, `smith: lsp rust-analyzer started`), and the
failures that were swallowed before reach it in the attention colour: a skill
file that will not read, an agent manifest that will not parse, a language
server that will not start. A call refused for being past the eight-per-turn
bound shows as a failed line too — it used to be answered only to the model.

**`@file` mentions.** In the composer, a trailing `@<query>` pops a fuzzy file
picker over the project tree (filename-prefix first, then path matches; ↑/↓
navigate, Tab/Enter accept, Esc closes just the popup). On send, each
mentioned file's contents are spliced into the outgoing message as a
`--- file: … ---` block (64 KB cap; binary or missing files are skipped), so
you can hand agents exact context without pasting. The leading `@agent`
selector is left alone, and typed mentions render as tinted chips. A path
with spaces rides a **quoted mention** — `@"docs/my notes.md"` — one chip
through its closing quote; the picker mints the quoted form itself when it
accepts such a path, and so does a file **dragged onto the pane** (see
[Clipboard](#clipboard)).

**Extending (skills · plugin agents · MCP).** Three drop-in surfaces, no
rebuild required — the same trio other coding tools ship. All three
hot-reload: skills and manifests are re-read from disk on every use, and
`mcp.json` edits are picked up on the next tool use (or immediately with
`/reload`) — no restart needed:

- **Skills** are markdown playbooks in `~/.config/crew/skills/` (user) or
  `./.crew/skills/` (project; wins on a name clash) — either flat `.md`
  files or **directories with a `SKILL.md`** plus supporting files. Claude
  Code's custom commands (`.claude/commands/*.md`, in the project and in your
  home directory) load as skills too, crew's own winning a shared name. Any
  skill runs as a **slash command**: `/<name> src/main.rs` sends the line
  with that playbook attached (it becomes `@skill:<name> …`), and the `/`
  palette lists the skills under their own heading. Optional
  `---` frontmatter sets `name:` and `description:`; otherwise the file stem
  and first line are used. Skills disclose **progressively**: bodies up to
  8 KB are inlined whole, while an oversized playbook is framed as its
  description + heading outline + path, and agents pull the sections they
  need with chunked `sys:read_file` calls instead of drowning the prompt.
  There is no command: with two or more skills loaded, one bounded model
  call **chooses** which playbooks a relay or swarm task follows (at most
  two per task, from the task and the skills' one-liners — a name appearing
  in the task is not by itself a reason); a task that **names a skill** gets
  its playbook when no call can run (keyless, mock, `CREW_SKILL_PICK=0`, a
  failed or off-grammar reply) or when only one skill is loaded, and when
  skills are loaded but none chosen the prompt carries a one-line roster (origin,
  directory marker, and `N KB → outline` for the framed ones), so every
  agent in the thread knows what it could ask for. A relay to an agent
  CLI with file tools of its own (Claude Code, codex, opencode) skips the
  choosing call: the prompt lists every skill's name, one line and file,
  and the agent reads the one the task needs, as Claude Code's own skills
  work.
- **Plugin agents** join the roster from JSON manifests in
  `~/.config/crew/agents/*.json` or `./.crew/agents/*.json`:
  `{"name": "aider", "command": "aider", "args": ["--message", "{}"],
  "role": "repo-wide edits"}`. `{}` is the message placeholder (appended when
  missing); manifests whose command isn't on `$PATH` are skipped, and a
  manifest can't shadow an inbuilt agent. With manifests present, `/smith`
  works even with **no API key at all**.
- **MCP servers** are declared in `~/.config/crew/mcp.json` or
  `./.crew/mcp.json` with the familiar schema —
  `{"mcpServers": {"fs": {"command": "mcp-server-fs", "args": ["--root", "."],
  "env": {}}}}` — and connect lazily over stdio (JSON-RPC 2.0, hard
  per-request deadlines, killed with the pane). Both protocol eras connect:
  crew first asks `server/discover` with MCP 2026-07-28, and a server that
  answers is spoken to statelessly (`_meta` version + capabilities on every
  request, no handshake); only a modern server whose version list shares
  nothing with crew's is refused. Any other answer, or none within 3 s, gets
  the `initialize` handshake offering 2025-11-25 and keeps whichever of
  2025-11-25, 2025-06-18, 2025-03-26 or 2024-11-05 it answers (any other
  answer is logged and spoken to as 2025-11-25). A server that dies of the
  probe is launched once more and sent `initialize` straight away.
  `/doctor` lists each server's
  tools — every page of them, when a server pages its list. A server's tools
  are listed once a session, until it sends `notifications/tools/list_changed`:
  the next read of the tool list lists them again — the next turn (a /crew
  task's next hop counts) or a `find_tools` search, never inside a call; the
  tools a turn offers the model stay as they were when it started — and the
  LOG says what came and went (`mcp gh tools changed · +create_pr −old · 13
  tools`). A listing that fails keeps the old list and reconnects next time. A tool's answer
  reaches the agent whole: text as it is, an image or audio clip as its kind
  and size, a resource link as its name and address, an embedded resource as
  its text, and a structured-only answer as its JSON. A server that declares
  `resources` (docs, schemas, records) also gets two read-only tools,
  `<server>:list_resources` (every page up to 20, 100 lines shown, then `N
  more`) and `<server>:read_resource {"uri": …}` (text clipped to 6,000
  characters, a binary blob described, never pasted); they never ask for
  approval. A server that declares `prompts` has them typed as
  `/<server>:<prompt> a b` (words fill the declared arguments in order) or
  `key=value …`; a missing required argument is a one-line usage error with no
  server call, the returned messages' text (clipped to 6,000 characters) runs
  as the task like a skill's body, `/help` lists them once the server is
  connected, and a skill or `.claude/commands` file of the same name wins.
  When servers are configured, every relay prompt advertises the tools
  and an agent calls one by ending its reply with
  `` `@tool <server>:<tool> {"arg": …}` `` — the broker runs the tool, logs
  the call and result as visible hops, feeds the result back to the same
  agent (up to 4 tool rounds per hop), then normal `@next`/`@done` routing
  resumes. A model that falls back to the shape it was trained on is read
  the same way: `<tool_call>{"name": "sys:read_file", "arguments": {…}}`
  (Qwen 3.x, Hermes; `input`/`parameters` and string-encoded arguments too)
  and Qwen3-Coder's `<function=…><parameter=…>` XML are each taken as the
  `@tool` line they stand for, under the same last-word rule, and so is a
  bare `sys:read_file {"path": …}` line with its JSON whole on it (qwen-max
  wrote its next reads so, fenced as `sh`, and the turn ended on them).
  Requests that
  carry no native tools ask every OpenAI-compatible host but OpenAI's own to
  stop at `</tool_call>`, the tag those templates end a turn on: without it
  the model re-wrote the call it was waiting on until its token cap. While
  the reply streams, a line opening with `<tool_call>` is held like a
  `@tool` line, and the block, JSON and all, never types itself onto the
  live card.

**Models & rate-limits.** `/smith` runs the project's saved specialists, or **smith**
itself while there are none, over an LLM; no agent CLI is needed. **Subscriptions come first**: before any key,
discovery asks the CLI-delegated providers for their own signed-in state
(`claude auth status`, `codex login status` — consent-based, never another
app's token store), and a live login routes plain smith tasks through that
CLI via the existing relay, exactly as `@claude <task>` would
(`CREW_SUBSCRIPTIONS=0` disables the rung; `CREW_PROVIDER=claude-code|codex`
pins it explicitly). Where a provider openly permits third-party OAuth, crew
runs the **device-code flow itself** (today: Qwen/DashScope via `/model`'s
in-pane sign-in): the granted tokens live in the **OS keychain** (macOS
`security`; a 0600 file elsewhere), access tokens **refresh automatically**
before a model call, and only a hard refresh failure surfaces — as exactly
one "sign-in expired — open /model" line, never a nag loop. A stored grant
then serves *every* model call (classify, planner, workers, judges) exactly
as a key would. With no subscription, key discovery is unchanged and
prefers `DASHSCOPE_API_KEY`
(Alibaba Cloud Model Studio — Qwen commercial models, `qwen-max` →
`qwen-plus` → `qwen-flash` → `qwen3.8-max`, override with `CREW_DASHSCOPE_MODEL=a,b,…` —
`qwen3.8-max` has a 1M context against `qwen-max`'s 32K, but thinks before it
answers, so a plain reply starts about twice as late, and it comes last: Alibaba
retires the first three on 2027-03-01 and takes no new account on them from
2026-12-30, so on a new key it is the one that answers; the
quick decisions — routing, skill and tool picks — run on `qwen-flash`, override
with `CREW_DASHSCOPE_CHEAP_MODEL`; the endpoint defaults to the international region, point `CREW_DASHSCOPE_BASE_URL`
at the China host if your key lives there), then `OPENROUTER_API_KEY` (free
models by default), then `ANTHROPIC_API_KEY`, and last a **direct vendor key**
(see below); set `CREW_PROVIDER=dashscope|openrouter|anthropic|openai|gemini|deepseek|nvidia`
to pin one explicitly — a pin works even when that vendor's key is the only one
you hold, and even when several are set. Keys
don't have to be in Crew's own environment: at startup the broker imports any
**missing** provider keys (and `CREW_*` vars) from your login shell
(`$SHELL -ilc env`, bounded to 3s; `CREW_SHELL_ENV=0` disables), so a
Dock-launched Crew sees the keys your `~/.zshenv` exports. To survive
OpenRouter's free-tier throttling, the provider
retries transient rate-limits (honoring `Retry-After`) and then rolls through a
**fallback chain** of free models (NVIDIA's and Google's), so one model's limit
doesn't stall the relay. Override the whole chain with a
comma-separated list, tried in order:

```sh
export CREW_OPENROUTER_MODEL="nvidia/nemotron-3.5-lightning:free,google/gemma-4-31b-it:free"
```

Free models still share a hard account-wide daily cap; for sustained heavy use,
put a cheap **paid** slug (no daily cap) in the chain, or buy OpenRouter credits.
When the day's allowance runs out, crew stops at the first refusal, passes over the
chain's other free models, and says when the day turns (midnight UTC), unless a paid
model in the chain is only busy: then that is what it tells you.

**A chain that falls through says so.** When a model in a chain — DashScope's,
OpenRouter's, or a direct vendor's below — fails and a later one answers,
agent smith adds one line under that agent's reply (a swarm's workers
excepted): `fell back to qwen-flash · qwen-max: <the provider's reason>`, once
per agent a turn, so a first model that is gone for good (a typo in
`CREW_DASHSCOPE_MODEL`, a slug the region does not serve) cannot hide behind
the one answering for it. The reply is billed at the model that answered.

**The Anthropic key walks a chain too.** A request whose model, after its
retries, is still overloaded (529 `overloaded_error`), rate-limited (429
`rate_limit_error`: Anthropic limits each model separately, so another can
still answer), failing on Anthropic's side (5xx `api_error`), or no longer
served (404 `not_found_error`) steps down the family —
`claude-opus-5-6` → `claude-sonnet-5-6` → `claude-haiku-5-5`, never up — and
says so in the same `fell back to …` line. Only those three ids step; any other
model you pin (`claude-opus-4-1`, a dated snapshot) is asked alone. Each step's
request is built for that model (effort only where it is accepted). Any other
error — a refused key, a permission or billing refusal, a bad request — ends
the walk at once: every model on the key would meet it. Set your own order with
`CREW_ANTHROPIC_MODEL="claude-opus-5-6,claude-sonnet-5-6"`; its first model
answers every ask but the quick cheap-tier ones, which stay on Haiku. With a
list set, the list replaces the built-in steps: an ask it does not hold (the
swarm's per-task tier model, the advisor's) walks the list after it, skipping
any model of a pricier family than the one asked. The swarm reads the same
variable.

**Direct vendor keys.** If you hold a key from the vendor itself, Crew talks to
that vendor directly rather than routing you through OpenRouter. Each of these
speaks the OpenAI chat-completions wire, so they share one client — only the
endpoint, the key and the default model chain differ:

| `CREW_PROVIDER` | Key | Default chain | Override the chain | Override the endpoint |
|---|---|---|---|---|
| `openai` | `OPENAI_API_KEY` | `gpt-5.5` → `gpt-4.1` → `gpt-6-luna` | `CREW_OPENAI_MODEL` | `CREW_OPENAI_BASE_URL` |
| `gemini` | `GEMINI_API_KEY` | `gemini-3.8-flash` → `gemini-3.1-pro-preview` | `CREW_GEMINI_MODEL` | `CREW_GEMINI_BASE_URL` |
| `deepseek` | `DEEPSEEK_API_KEY` | `deepseek-flash` → `deepseek-v4-pro` | `CREW_DEEPSEEK_MODEL` | `CREW_DEEPSEEK_BASE_URL` |
| `nvidia` | `NVIDIA_API_KEY` | `nvidia/nemotron-3.5-lightning-30b-a3b` → `nvidia/nemotron-3-super-120b-a12b` → `nvidia/nemotron-3-ultra-550b-a55b` | `CREW_NVIDIA_MODEL` | `CREW_NVIDIA_BASE_URL` |

OpenAI shuts `gpt-4.1` down on 2027-01-14 and names `gpt-6-luna` as its
replacement, so Luna is the last rung. Luna takes tools on Chat Completions
only at `reasoning_effort: none`, so Crew sends that one field on a Luna tool
request to `api.openai.com`, whatever level the route asked for (a GPT-6
request with no tools carries the route's level instead).

**Free to start.** A chat pane with no provider says this itself, in **the
longest form that fits the rows it has** — three lengths of the same advice
(`crew_plugin::no_provider_forms`, longest first), down to `/model: sign in,
or paste a key.` on a quarter tile. It used to wrap the long form and cut it
at the row budget, so the one sentence telling a new user how to start ended
mid-clause at `paste it at a Nemotron row…`; a shorter true sentence beats a
longer cut one, and every route out is the same picker anyway.

The `nvidia` row is the zero-cost first run: a developer
key from [build.nvidia.com](https://build.nvidia.com) is free, needs no card,
and serves the Nemotron models natively (NIM's own ids, which carry a slash —
that is not an OpenRouter alias). Open `/model`, pick a Nemotron row, and the
prompt that opens says exactly this and takes the pasted key — at **the
longest of three lengths that fits the card the pane allowed** (`free at
build.nvidia.com · no card` → `free at build.nvidia.com` →
`build.nvidia.com`), since the card is placed over a composer and clamped, and
a hint cut in half is worse than a shorter one whole. The browser sign-in's
`waiting for browser · or paste the key` has the same ladder, and it is the
one that mattered: it is the flow's only sign of life, and on a tile it read
`waiting for browser · or pa…`. With no other
key set, Nemotron 3.5 Lightning is then the default model. The free tier is
rate-limited per key (best effort, roughly 40 requests a minute per model) and
keys expire after six months, so the chain rolls Lightning → Super → Ultra on
a throttle. Crew never ships a key of its own: one shared key would be
extractable from the binary and throttled for everyone at once.

Chain overrides are comma-separated and tried in order, exactly like
`CREW_OPENROUTER_MODEL`: `export CREW_GEMINI_MODEL="gemini-3.8-flash,gemini-3.1-pro-preview"`.
Gemini is reached over Google's own OpenAI-compatibility endpoint, so no Google
SDK is involved.

Each default was re-read against its vendor's own docs on 2026-09-29. Google
now serves Gemini 2.5 only to projects that already used it, so a new key
starts on 3.8 Flash; DeepSeek retired `deepseek-chat` and `deepseek-reasoner`
on 2026-07-24. OpenAI's GPT-6 models are in the picker but not the default:
on the chat-completions wire crew speaks, OpenAI allows them function tools
only with reasoning off, or not at all.

These probe **last** in auto-discovery, deliberately: adding a vendor can never
change which provider an existing install already resolves to. So if you also
have `DASHSCOPE_API_KEY` or `OPENROUTER_API_KEY` set, a direct key is only
picked up when you name it — `CREW_PROVIDER=gemini`. The model picker routes a
row to its native vendor when you hold that vendor's key, and to OpenRouter
otherwise. Default model ids are never invented: every slug above is a real
`crew_hive::catalog` row for that vendor, which is also why xAI, Mistral and
Groq are absent despite speaking the same wire.

**Isolation & threading.** Agents run in a broker **subprocess** (the
`crew-broker-plugin` binary) over Crew's JSON-line plugin protocol, so all the
slow agent calls happen off the render thread and the window stays responsive.
An adapter normalizes each agent's stdout before it is ever shown or relayed
(claude `-p --output-format text` and `codex exec` print the reply on stdout;
opencode's `--format json` event stream is parsed for the assistant text).

**Architecture.** The reusable broker lives in `crates/crew-plugin/src/broker/`:
`Envelope { from, to, thread_id, hop, body }` is the message shape, an `Adapter`
turns a body into a clean reply, the `Registry` maps name → adapter (populated by
`discover()`), and the engine drives the relay with the loop guard. **To add an
agent:** write one constructor in `agents.rs` and push it into `known_adapters` —
nothing in the engine changes.

**Tuning (environment).** Keep cost and reliability in check without rebuilding:
`CREW_CLAUDE_MODEL` / `CREW_CODEX_MODEL` / `CREW_OPENCODE_MODEL` point an agent at
a specific (e.g. cheaper) model; `CREW_BROKER_MAX_HOPS` (default 6) caps relay
depth; `CREW_BROKER_TOKEN_BUDGET` (default 0 = unlimited) caps a thread's
approximate token spend; `CREW_BROKER_TIMEOUT_MS` (default 180000) bounds each
agent call; `CREW_MCP_TIMEOUT_MS` (default 30000) bounds each MCP request;
`CREW_MAX_TASKS` (default 4) caps concurrent background tasks;
`CREW_SYS_TOOLS=0` disables built-in sys tools; `CREW_SYS_MODE=readonly` blocks
mutating calls. `CREW_SYS_MODE=workspace` confines built-in file tools
(`read_file`, `write_file`, `edit`, `list_dir`, `grep`, `glob`, and `outline`)
to the working directory, resolving symlinks before checking paths; `sys:git` is
disabled because its path arguments can escape. On macOS
`sys:run` and `sys:spawn` also run inside `sandbox-exec`, which refuses writes
outside the working directory and the temp dirs; elsewhere the shell is not
confined, only approval-gated. `CREW_SYS_TIMEOUT_MS` (default
120000) bounds each `sys:run`;
`CREW_SPILL=0` stops a long sys result being saved whole to `.crew/out/`;
`CREW_ADVISOR=0` stops a second model reading a failed check for agent smith's
tool loop (see **A second model reads a failed check**), and
`CREW_ADVISOR_MODEL` names the model that reads it — by default the provider's
capable tier: the chain head on DashScope, `claude-opus-5-6` on Anthropic;
`CREW_HTTP_TIMEOUT_MS` (default 120000) is how long a provider may say
NOTHING — the wait for the first byte, and each gap between two frames of a
streamed reply — deliberately under `CREW_BROKER_TIMEOUT_MS` so a stalled
endpoint names the transport and still leaves the model fallback chain a turn;
it is not a budget for the whole call, so a long answer that keeps arriving is
never cut off mid-sentence;
`CREW_LSP=0` turns the language servers off for smith — no `lsp:` tools, no
server started at a task's first write, no diagnostics after a task, and no
`diagnostics now:` note on an edit (by default a successful `sys:edit` or
`sys:write_file` of a file a running server serves waits up to 0.7 s for NEW
errors and lists up to five of them in the edit's own result);
`CREW_PREWARM=0` stops the broker opening the provider connection while you
type — by default the first key of a message sends it a `warm` hint and it
makes one keyless HEAD to the provider's host (at most once per 20 s, never
while a task runs), so the turn's first model call reuses that socket instead
of paying ~0.5 s for TCP and TLS, the way Codex and Claude Code connect early;
`CREW_STREAM_TEXT=0` stops streamed text being forwarded at all (the model's
reasoning too), restoring the pre-streaming behaviour for a regressed run or a
deterministic test; `CREW_THINKING=0` stops asking a provider to SHOW its
reasoning — by default DashScope is sent `enable_thinking` and OpenRouter
`reasoning: {enabled: true}`, and whatever comes back (those fields, NVIDIA
NIM's `reasoning_content`, `<think>` tags in the text, an Anthropic `thinking`
block) streams into the smith pane as a live block above the reply that folds
to `▸ thought for 4.2s` when the reply lands; the switch only stops the
asking — reasoning a model shows unprompted is still shown. A call that does
not stream (the reply judge, the router, the `?` command suggestion, a commit message, the
planner) is told `enable_thinking: false` on DashScope either way, since
qwen3.8-max would otherwise think on it unseen and unbounded (a judge call:
7–9 s thinking, 1.5 s told not to), and one whose whole reply is no bigger than
the thinking budget (the router, a judge, a skill or tool pick) is told
`reasoning: {enabled: false}` on OpenRouter, where a free Nemotron spent a
router call's 128 tokens thinking and answered nothing;
`CREW_THINKING_BUDGET` (default 512) bounds the reasoning those asks allow, in
tokens — DashScope's `thinking_budget`, OpenRouter's `reasoning.max_tokens` —
since an unbounded qwen3-max thought for over a minute before answering;
`CREW_ANTHROPIC_CACHE=0` stops an Anthropic request asking for the prompt
cache — by default a tool loop's round (a request that carries tools) sends
`cache_control: {type: ephemeral}`, so the next round reads the prefix it
shares back at 0.1× input instead of paying for all of it again, while a
one-shot never asks, since a write it never reads is a 25% surcharge;
turn it off for a gateway behind `ANTHROPIC_BASE_URL` that refuses the field;
`CREW_INTENT=0` disables the intent router — every plain message then runs as
a swarm instead of the model first choosing its execution shape (a direct
reply, an all-agents fan-out, refinement rounds, a plan awaiting approval, or
the swarm); The model also chooses the TIER a run deserves: an optional `TIER: cheap`
line on the routing reply puts the planner and workers on the small fast
model for mechanical breadth (rename, list, collect, summarise) and leaves
judgement work on the standard one — said on the routing line as
`routing: swarm · cheap`. It can only ever make a run CHEAPER.
`CREW_SWARM_TIER=cheap` runs the swarm's planner and workers on
the provider's cheap tier (the swarm serves at the standard tier by default,
the same tier the relay uses — the knob can only make a run cheaper, never
dearer; the small structured one-shots such as routing stay cheap either
way); `CREW_TOOL_PICK=0` stops the model choosing which tools a task is shown
when more than 24 are connected — the word scorer decides alone (the model's
choice is announced as `tools: chose 6 of 41 — …`, and with the switch off
nothing is); `CREW_SKILL_PICK=0` stops the model choosing which skills a task
follows when two or more are loaded — a task pulls in the playbooks it names,
as it always did (the model's choice is announced as `skill <name> · chose ·
…`, the name match's as `· applied ·`); `CREW_SWARM_CONCURRENCY=<n>` (1–16) pins how many swarm tasks run at
once — by default the scheduler follows the plan's own width (its widest
wave of tasks ready together, clamped to 2–8), and every permit is one request in
flight against the provider at the same moment, so a value above its rate
limit turns a wide plan into a run of refusals and `1` runs any plan
serially; `CREW_SIDECAR` names an out-of-process engine to run swarm TASKS
(`python3 /path/to/crew_sidecar.py`) — see **An engine crew did not compile in**
below; unset by default, and a command crew cannot find is ignored;
`CREW_SUBSCRIPTIONS=0` disables the signed-in-subscription rung —
crew then never runs `claude auth status` / `codex login status` and plain
tasks fall back to key discovery and the keyless relay exactly as before. The pane also prints a per-turn timeline + cost summary (`turn done
— planner 4s → … · N exchanges · ~X tok (approx)`) at the end of every
task, and accumulates the spend into the header's `~N tok` meter.

**An engine crew did not compile in (`CREW_SIDECAR`).** crew plans a goal into
a task graph and runs each task with its own agents. When a job wants something
that graph will not express — cycles, a checkpoint, a workflow engine you
already have — `CREW_SIDECAR` points at a process that runs the TASKS instead,
over one JSON object per line on stdin/stdout:

```
crew  -> {"kind":"task","task":1,"prompt":"…","tools":[…],"state":…}
you   -> {"kind":"delta","text":"thinking…"}          (0 or more)
you   -> {"kind":"call","id":"c1","tool":"sys:run","args":"{\"cmd\":\"ls\"}"}
crew  -> {"kind":"result","id":"c1","output":"…","ok":true}
you   -> {"kind":"done","task":1,"output":"…","success":true,"state":{…}}
```

crew still plans, still owns the tools, and still gates and ledgers every call:
**a sidecar never holds a credential** — it names a tool and crew runs it, which
is why the protocol has a turn in it at all. **`state` is the sidecar's**: crew
hands back whatever it last returned, verbatim, and never looks inside, which is
where a graph engine keeps the checkpoint that makes it resumable. Streamed
`delta` text lands in the pane as it arrives, like any other agent's.

It is opt-in in every direction. Unset by default; a command crew cannot find
is ignored; one that fails to spawn falls back to crew's own agents and says so;
and `/doctor` reports which of the three you are in. On a machine with no
Python, `/crew` behaves exactly as it does today.
`examples/sidecar/crew_sidecar.py` is the whole protocol in one readable file —
a LangGraph graph goes where its `run_task` is.

**Reaching an API is one file (`integrations/`).** An HTTP API becomes a set of
tools from a single JSON manifest — no Rust, no recompile, no sidecar. Drop it
in `~/.config/crew/integrations/` (yours) or `.crew/integrations/` (this
project's, which wins on a name collision), and the tools are on the same
`@tool server:tool` surface as everything else: the same gate, the same ledger,
the same retrieval, both engines.

```json
{
  "name": "weather",
  "base_url": "https://api.example.com/v1",
  "auth": {"kind": "bearer", "env": "WEATHER_TOKEN"},
  "tools": [{
    "name": "forecast",
    "description": "the forecast for a city",
    "method": "GET",
    "path": "/forecast/{city}",
    "query": {"units": "metric"},
    "tier": "read",
    "input_schema": {"type": "object", "properties": {"city": {"type": "string"}},
                     "required": ["city"]}
  }]
}
```

`{arg}` placeholders in `path`, `query` and a JSON `body` are filled from the
call's arguments (URL-encoded in the URL, type-preserved in a body: `"{n}"`
with `n = 3` sends the number). `auth` is `bearer`, `header`, `query` or
`none` — and **always names an environment variable**: there is no field that
holds a token, because manifests get copied between machines and committed to
repositories. `tier` is `read`, `reversible` or `irreversible`, and **absent
means irreversible**, so an integration nobody has thought carefully about asks
before it acts. `/doctor` lists each integration with its tool count and
whether the variable it names is actually set — a missing credential says so
there rather than as somebody else's 401 — and `/reload` reports what it found.

**Too many tools to list.** Every tool an agent can reach — crew's own `sys`
surface and every connected MCP server's — used to be pasted into the task on
every hop. Above **24 tools** the task now chooses which are named: tools are
scored against its words (a tool *called* `calendar` beats one that mentions
calendars in passing, and one the task names outright wins outright), crew's
own `sys` tools are never dropped, and the prompt says how many were left out.
Nothing becomes unreachable — `sys:find_tools {"q": "calendar"}` searches the
whole catalog by name and description, and is classified a read, so even a
scheduled run with nobody to ask may look. Below 24 tools nothing is filtered
and the prompt is what it always was.

**Reaching crew from a phone (Telegram).** `CREW_TELEGRAM_TOKEN` is a bot token
from `@BotFather` — with none set the channel is registered but inert and never
opens a socket. `CREW_TELEGRAM_CHATS` is a comma-separated allowlist of chat ids
crew will listen to and reply to; it is empty by default, and empty means
**nobody**, not everybody — an assistant with a public address is an assistant
anyone can drive. Crew prints the id of any chat it turns away, so the first
rejected message tells you what to put there. `crew daemon channels` shows every
way in and whether it is usable.

**Talking to crew (push-to-talk).** The microphone is the third way in, and it
is a channel like the phone: a spoken task reaches the same session a typed one
does, through the same gate, and the answer is read back aloud. It needs
`OPENAI_API_KEY` (Whisper in, OpenAI TTS out; `OPENAI_BASE_URL` points both at
a compatible host) and a microphone crew can open — with either missing the
channel is registered but not ready, and `crew daemon channels` says so. There
is no wake word: `crew daemon listen` is the button. Press it to listen, again
to stop (or stop talking — an utterance ends at 60s regardless), and press it
while crew is talking to cut it off mid-sentence. Silence costs nothing: a
recording too quiet to be speech is never sent anywhere. A reply is flattened
for the ear — code fences dropped, clipped to ~700 characters with "the rest
is on screen" — and its address is `voice:local`, so a standing intent set by
voice needs no `--to`. `CREW_VOICE_STT` (default `whisper-1`), `CREW_VOICE_TTS`
(`gpt-4o-mini-tts`) and `CREW_VOICE` (`alloy`) pick the models and the voice.
Built on macOS and Windows; on Linux the channel reports itself unavailable
rather than adding a system audio dependency to a single-binary install.

**The resident (`crew daemon`).** Crew's broker is normally a child of the
window, so closing the window ends it. The daemon is the process that outlives
it: no display, no window, its own local endpoint. It is **opt-in in every
direction** — no release, update or app launch ever installs it.

| command | what it does |
|---|---|
| `crew daemon run` | run the resident in this terminal (foreground) |
| `crew daemon status` | report a running resident, or exit 3 if there is none |
| `crew daemon install` | start it at login (a launchd user agent on macOS, a systemd user unit on Linux); `--remove` undoes it |
| `crew daemon channels` | every way in, and which are usable |
| `crew daemon sessions` / `open` / `close` / `send` / `poll` | the agent sessions the daemon owns |
| `crew daemon say <to> <text>` | send one message out through a channel |
| `crew daemon at <when+what>` | do something later — see below |
| `crew daemon watching` | what crew is waiting to do, soonest first (`/watching` in the app) |
| `crew daemon next` | the soonest of them, on one line — for a prompt or a status bar; exit 0 with nothing standing |
| `crew daemon cancel <id>` | call one standing intent off |
| `crew daemon snooze <id> <for>` | push its next firing back by `30m`, `2h`, `1d` — a repeat keeps its cadence |
| `crew daemon listen` | push-to-talk: press to listen, again to stop, or to interrupt crew mid-sentence |

**Standing intents — crew's own clock.** `crew daemon at "tomorrow 9am brief me
on the calendar"` reads the time out of the sentence (the same grammar the todo
composer uses, so `friday 5pm`, `in 2 weeks` and `tomorrow` all work) and hands
the rest to an agent when it fires. `--every daily|weekly|hourly|30m` makes it
repeat; `--to telegram:12345` says where the answer goes, and may be omitted
when exactly one channel is configured with exactly one address. Each intent
gets a short id (`w1`) to cancel it by.

**The morning briefing is a standing intent, not a feature.** With the clock
and integrations in place it needs no code of its own:

```
crew daemon at "tomorrow 7am brief me: what is on my calendar, the weather
where I am, and what changed in the repo since yesterday" --every daily
```

It fires on its own clock, runs as a trigger (so it may read the world and
is refused anything irreversible), and the answer arrives on the
channel you set it from. Anything the agent can reach — an integration
manifest, an MCP server, `sys:run` — is a source it can assemble from.

**From a phone.** The same commands work on any channel: `remind me
tomorrow 9am to call the bank`, `watching`, *what's next?*, `cancel w1` and
`snooze w1 30m`. A
cadence word anywhere in the sentence (`daily`, `weekly`, `every 30m`) makes it
repeat, and the answer comes back to the address that set it. The parse claims
only those forms: `book me a flight tomorrow` has a time in it and is still a
task for an agent, a bare `cancel` (or `snooze`) is still a refusal or a task,
and a conversation waiting on an approval has nothing it says read as a
command. The ledger answers from a phone too: `tools`, `ledger` or *what have
you done?* returns the last ten calls — a trailing word narrows them (`tools
gmail`, *what did you do with gmail?*) — so the phone can see
what was done, and what was refused.

A line that starts with `!` runs a shell command only for the person at this
machine; from a phone it is refused. So, for now, is a call one of crew's own
agents makes there to a tool that cannot be undone (`sys:run`, most MCP tools):
the question does not reach the phone yet.

An agent that is another program (`@claude`, `@codex`, `@opencode`) runs its own
tools by its own rules, and at crew's window it still does. For a phone or a
schedule it is started with the tools that read and no others: Claude Code with
Read, Grep and Glob and no MCP server, opencode with its read, grep, glob and list
tools, codex in its read-only sandbox (it can still run a command there, one that
writes nothing and has no network, and an MCP server you told codex to approve by
itself may still answer). To change a file it uses crew's own tools, so the rules below
hold for it too, and the answer says what it could not do. An agent of your own from
`~/.config/crew/agents` or `.crew/agents` is not started for them at all, since crew
cannot say what its command does.

What crew's agents may still do from a phone or a schedule is write files, since a
write can be undone. Not the files something runs or obeys by itself, because
writing one is running a command a step later: `.crew/`, `.git/`, `.husky/`,
`.githooks/`, `.claude/`, `.codex/`, `.agents/`, `.opencode/`, `opencode.json`
(and `.jsonc`), `.mcp.json`, `AGENTS.md`, `CLAUDE.md` and `GEMINI.md` in any
folder; a file called `HEAD` and anything in a bare repository; crew's own config folder; the hidden files and folders at the top
of your home folder (`~/.zshrc`, `~/.gitconfig`, `~/.ssh`), and the startup folders
there (`~/Library/LaunchAgents`, `AppData\Roaming`, PowerShell's profile). A link is
judged by its name and by where it leads, so the `~/dotfiles/zshrc` behind
`~/.zshrc` counts too. Such a write is refused, the agent says what it would have put
there, and `tools` lists the refusal; at crew's own window nothing changes. It is a
list and not a sandbox: a check you declared, and a language server that builds the
project to understand it (rust-analyzer runs `build.rs`), still run the project's
code, a remote task's edits to it included.

Four things it deliberately does:

- **A missed firing says it was missed.** A laptop shut over a firing delivers
  it late with `(this was due 4h ago — crew was not running then)`, and a repeat
  that slept through several occurrences runs ONCE and says how many it skipped.
  Seven alarms in a burst at breakfast is not what "daily" meant.
- **It survives restarts.** The watchlist is `~/.config/crew/watchlist.jsonl`,
  append-only beside the ledger: a cancellation is a tombstone, a firing is a
  recorded fact, and what is standing is the fold of the log.
- **A scheduled run has the LEAST authority, not the most.** Every firing opens
  a session of its own as a `trigger:` requester — never the session a person is
  talking to crew in — so an irreversible tool call it reaches for is refused
  rather than asked about, because there is nobody awake to ask.
- **It fires once.** The firing is recorded before the work is dispatched, so a
  crash costs one run rather than repeating it on every poll forever.

**`crew ask` reaches every window.** The ask endpoint belongs to the process,
not to the window that opened it: `crew panes` lists every window's panes and
`crew ask` can reach any of them. The first window's panes keep the `p0`, `p1`
spelling they have always had; a second window's are `w1p0`, `w1p1`. A pane
addressed by NAME (`crew ask schema "…"`) is looked for in every window, since
a name belongs to the pane rather than to the window it happens to be in, and a
broadcast (`--all` / `--any`) fans across all of them and comes back as one
answer.

**Pointing a pane at a different binary.** Each plugin-backed pane runs a child
process, and each resolves its command the same way: an environment override
first, then a sibling of the running executable. `CREW_BROKER_PLUGIN` replaces
the `/smith` broker — which by default is **this** binary re-invoked with
`--broker-plugin`, so `/smith` works wherever Crew is installed with no second
binary to ship. `CREW_CHAT_PLUGIN` does the same
for the echo plugin (Cmd+J in a dev build; a release without it opens agent smith). Point one at a debug build to run a
pane against uncommitted work while the rest of the app stays on the installed
release.

Every pane's shell is told where it is. `CREW_PANE` is the pane's lasting id,
`pane:N`, and names the sender of an inter-pane `crew ask` (outside a pane it
is `an agent`). `CREW_SOCKET` is the path of the owning crew's ask socket (a
named pipe on Windows), and `CREW_INSTANCE` is set when that crew runs as a
named instance. Crew does not forward them over `ssh`.

## Swarm orchestration (`crew-hive`)

The `/smith` relay is a few CLI agents talking turn-by-turn. **`crew-hive`** is the
next tier: a headless orchestration **engine** for running *many* agents toward a
single goal — the substrate behind Crew's "command a fleet of agents" direction.
It is a standalone workspace crate (no GPU, no terminal), driven by `crew-app`.

**The loop.** A goal is decomposed into a task-graph, executed over a bounded
pool of agents, and the results merge upward while live telemetry streams out for
the swarm view:

```
goal ─► Planner ─► TaskGraph (DAG) ─► Scheduler ─► Agent pool ─► Blackboard
                                          │             │            │
                                          └── EventBus ◄┴────────────┘
                                                  └─► Fleet telemetry ─► swarm view
```

**Components** (one module each):

- **Planner** (`planner`) — turns a goal into a dependency DAG. `StubPlanner`
  is deterministic (a fan-out + merge, for tests); `LlmPlanner` asks an LLM to
  return the graph as JSON and parses it.
- **Task graph** (`graph`) — `TaskGraph`/`TaskSpec` with validation (no cycles,
  deps exist) and `ready()` readiness; each task carries an `AgentKind` and a
  `ModelTier`.
- **Scheduler** (`sched`) — a `tokio` DAG executor: spawns ready tasks onto a
  `JoinSet` gated by a `Semaphore` (the concurrency cap), waits for fan-in,
  records results, and emits state transitions. With `with_replan`, the first
  failed task triggers ONE **mid-run re-plan**: the planner gets the goal,
  the completed outputs (budget-clipped) and the failure, and its replacement
  sub-graph supersedes the not-yet-run remainder — completed work never
  re-runs, replacement tasks are forced to `Api`/`Standard` (the `parse_plan`
  invariant, re-applied), and a planner error (or a keyless/mock run, which
  gets no replanner) keeps plain **cascade-cancel** of the dependents. A
  task that spent the last of the tool pool and got no answer is not re-planned
  when no other was waiting: a replacement would have no rounds to work in. A
  panicking agent becomes a failed task (the run survives); `with_cancel`
  gives cooperative, graceful shutdown (stop new dispatch, cancel unstarted,
  drain in-flight).
- **Agents** (`agent`, `apiagent`, `remoteagent`) — a uniform `Agent` trait
  (object-safe, no `async-trait`). `StubAgent` for tests; **`ApiAgent`** is a
  *native* LLM agent — just a future calling a provider, no PTY/subprocess, so a
  fleet scales to thousands; **`RemoteAgent`** dispatches a task over a
  `Transport` to an out-of-process worker.
- **Blackboard** (`board`) — a concurrent `Arc<RwLock>` store: agents `gather`
  their dependencies' `TaskResult`s and write their own, plus free-form
  artifacts. A serializable snapshot crosses the remote boundary.
- **Providers** (`provider`) — bring-your-own-LLM. A `Provider` trait with a
  `MockProvider` (tests) and an `AnthropicProvider` (HTTP `POST /v1/messages` via
  `reqwest`). A request that will be followed by one sharing its prefix — a
  native tool loop's round — asks for Anthropic's
  automatic prompt cache (`anthropiccache`, off with `CREW_ANTHROPIC_CACHE=0`),
  so each round reads the conversation so far back from the cache instead of
  paying full input price and prefill for it again. `ModelTier` maps cost
  tiers to models —
  Cheap→`claude-haiku-5-5`, Standard→`claude-sonnet-5-6`, Capable→`claude-opus-5-6`.
  The pane's own agents run on Standard, except on a Claude Code subscription,
  where they run on Capable. Opus 5.6 needs an account with 30-day data
  retention; under zero retention, pin `claude-opus-5-5`.

**Two modes, one engine.** Single-goal decomposition (the planner builds a DAG)
*and* embarrassingly-parallel batches — `batch_graph(jobs)` builds a flat
dependency-free graph the same scheduler runs.

**Cost governance** (`govern`). `budget_governor` watches the event bus,
accumulates cost via a `Fleet`, and trips the scheduler's cancel flag once a
`Budget`'s micro-USD ceiling is crossed — a hard spend cap across the run.

**Swarm view** (`telemetry` + crew-app's `swarm/view`). The `EventBus` (`bus`) is
a non-blocking broadcast of `HiveEvent`s (state, tokens, cost, output); a `Fleet`
aggregates them per-agent. The pane renders the fleet as a **task list** — one row
per task with a state glyph (○ pending · ● running · ✓ done · ✗ failed), its
title, and the agent's last output line while it runs or after it fails — under a
`live / done / failed / cost` HUD row.

**Remote spill & sidecar bridge** (`wire`, `worker`, `remoteagent`). A
newline-delimited JSON protocol (`RemoteTask`/`RemoteReply`) over a `Transport`
trait lets the scheduler dispatch tasks out-of-process. `LoopbackTransport` runs a
handler in-process (and powers the tests); `serve_stdio` is the worker side — the
exact line an external engine (e.g. LangGraph) implements to act as a sidecar.

**Status.** The engine is wired into the app through two commands, each opening
a live swarm pane (task list + a `live / done / failed / cost` HUD, redrawn
every frame on a worker-thread event bridge):

- **`/goal <text>`** — plans the goal into a task-graph off the UI thread, then
  runs it. With `ANTHROPIC_API_KEY` it uses the real `LlmPlanner` + `ApiAgent`
  workers (each task billed at its per-task `ModelTier`); without a key it falls
  back to the deterministic stub backend, so the whole flow works offline.
- **`/batch <file>`** — a file of jobs (one per line) as a flat all-parallel swarm.

A running swarm pane draws a **timeline** down its right third: one bar per
task on a shared axis, coloured as its state glyph is, with running tasks
reaching the "now" rule and growing while you watch. It answers the question
the task list cannot — whether the scheduler really ran things at once, since
six tasks run one after another and six run together produce identical lists.
The bars give way to the task names on a pane too narrow for both. Timings are
observed by the pane, not reported by the engine (which has no clock), so a
task that starts and finishes between two frames reads as instantaneous.

The pane fits its tile rather than being cut by it: the HUD drops the cost,
then shortens to the list's own glyphs (`●1 ✓3 ✗1`), before any number is
sliced; a task row keeps its title whole and marks a cut tail with `…` (or
drops the tail when no word would fit); the planning and failure banners wrap
the goal across the pane; and on a list too tall for the tile, the bars stop
at the last *named* task and the `… +N more` row and the cancellation notice
each keep a row of their own.

Real-LLM `/goal`/`/batch` runs are capped by the `budget_governor` (default
$1.00), and the pane surfaces a cancellation notice when the cap trips. The agent
factory family is complete — `StubFactory`, `ApiFactory`, and `RemoteFactory`
(over a `Transport`) — so the scheduler can run stub, native-API, or remote
graphs through one interface. Design rationale and roadmap:
[`docs/superpowers/specs/2026-06-27-crew-agent-swarm-design.md`](superpowers/specs/2026-06-27-crew-agent-swarm-design.md).

## Language servers (LSP)

crew speaks the Language Server Protocol, **read-only**: nothing here edits a
file, refactors, or formats. Two consumers share one client (`crates/crew-lsp`):

- **Agents** get five tools on the `lsp` server — `lsp:hover` (the type,
  signature and docs of the symbol at `{file, line, col}`), `lsp:definition`
  (where it is declared), `lsp:references` (every use across the project),
  `lsp:diagnostics` (a file's compiler errors and warnings, without a build) and
  `lsp:symbols` (`{query, file?}`: where a class, function or type is defined, by name,
  as `kind name — path:line`; best match first, 30 lines).
  Positions are 1-based; `file` is relative to the project root. Answers are
  plain `path:line:col — text` lines. Every `lsp` tool is tier **read**, so
  the approval gate never asks about one. A server is started per project
  root and language on first use and kept for the pane; each request has a
  15 s deadline and a server still indexing is re-asked rather than failed.
- **The viewer** marks a code file's diagnostics when it opens: `●` in the
  margin beside an error line, `▲` beside a warning, a curly underline under
  the offending range, and the document window's legend counts them
  (`2 errors · 1 warning`, or `lsp: rust-analyzer starting…` while it
  indexes) — **and so does a `/view` tile**, as a banner over the file: the
  count it found, `lsp: rust-analyzer starting…` while it indexes, or the
  reason it never answered, since a margin that never appears cannot explain
  itself. A clean file spends no row on saying so; the absence of marks is the
  answer. **And it says what the server said**: a note row under the line,
  `↑ cannot find function ‘unresolved_helper’ in this scope`, in the
  severity's own colour taken down toward the page. Under the line rather
  than after it, the way a compiler answers, because a line long enough to be
  wrong is a line with no room left — at 107 columns that error had fifteen
  to say fifty in, and on a tile it had none. The worst diagnostic on a line
  speaks and the others are counted (`+2`); a message that is a paragraph
  gives its first line; information and hints say nothing, exactly as they
  mark nothing. The server is started off the winit thread, asked once, and shut
  down; nothing blocks a frame. `lsp = false` in `config.toml` (or
  **Code diagnostics (LSP)** in `/settings`) turns it off.

**Servers.** By language id, from the file's extension:

| language | command |
|---|---|
| rust | `rust-analyzer` |
| typescript, javascript | `typescript-language-server --stdio` |
| python | `pyright-langserver --stdio` |
| go | `gopls` |

`~/.config/crew/lsp.json` overrides or extends the table in the shape
`{"servers": {"rust": {"command": "/opt/ra/rust-analyzer", "args": ["--log-file", "/tmp/ra.log"]}}}`
— a language named there replaces the built-in entry; a new one is added.
A server is only ever *found* on `PATH` (a `which`, no shell); one that is
not installed is skipped by the viewer and answered "not installed" to an
agent. **`/lsp`** shows the table — language, command, installed or not —
and which servers this crew has running, by project root.

## Left nav

A docked left panel (toggle with **Cmd+G**) with stacked, line-divided sections:
a live **TIME** clock, **SYSTEM** CPU/MEM/DISK dials followed by a moving
**CPU sparkline**, a **LOAD** section (1/5/15-minute load average, coloured by
load-per-core), a **HOST** section (hostname, OS, uptime), a **NET** section
(down/up byte rates plus an auto-scaled throughput sparkline), and — when the
working directory is a repository — a **GIT** section showing the current branch
(with `↑`/`↓` commits ahead/behind the upstream) and a clean / `● N changed` marker. Below those, a **LOG** section keeps a live tail of
recent status messages (the same lines flashed on the input bar, newest last) so
activity history persists instead of vanishing after a few seconds. Those five
rows are a window onto a hundred buffered entries: **scroll the LOG with the
wheel** to reach the older ones, and its rule shows `⇡N` while you are back
from the live tail. A line arriving mid-scroll steps the window with the buffer
rather than sliding out from under you; scroll back down to follow again.
Below it, a
**PANES** list of the open panes (index, name, a `▸` focus marker, and an
activity dot) fills the remaining height. Click a PANES row to focus that pane; the row
under the pointer brightens to say so. The panel's **card legend shows the running version**
(`crew vX.Y.Z`), so the build is always visible at a glance.

## Settings

`/inbox`, `/far`, `/settings` and `/view` open **zoomed**: each takes the whole
content area whenever it has focus, and none of them sits on the grid. They are
places you go rather than tiles you keep — far is a dual-pane file manager with
two panes of its own to fit, the settings form is a column of boxes to read
down, and mail is read for twenty minutes at a time — and none is much use as
a quarter tile beside the work. Every other pane is a tile.

The zoom belongs to the pane, not to whatever has focus. With the inbox on
screen, Cmd+2 to a shell brings the grid back, and coming back to the inbox
gives it the screen again. So the window is a row of **screens** — the grid,
then each zoomed pane — and **Cmd+Opt+←→** (Alt+Home / Alt+End on Windows and Linux)
steps along it. Getting out needs nothing new: **Esc** on far, the settings
form or a viewer closes it, and closing the pane on screen lands you on the
grid you left; **Esc** on the inbox's list goes back to the grid and keeps the
inbox open, so coming back does not fetch the mail again. A pane waiting on
you never takes the screen from the one you are reading — its nav row blinks,
and **Cmd+.** takes you to it.

`Cmd+Z` flips any pane: a tile gets a screen of its own, and a zoomed pane
goes onto the grid as a tile — useful for running far *beside* a shell. The
choice stays with that pane until you press it again.

The todo list is the exception, and deliberately: it is the one crew-drawn
surface you keep open while you work, so it opens as a normal tile and **Esc
minimizes it** rather than closing it.


The form takes the **mouse** as well as the keyboard: a click focuses the field
it lands on, a checkbox flips, a `‹ value ›` picker's chevrons step it (a click
between them only focuses — the value is not a button), the font-family box
opens its list and a row in it picks that font, and Save / Cancel do what they
say. The wheel walks the fields and stops at the ends rather than wrapping.
Tab walks the form in the order it is DRAWN, which at a width where the cards
sit in columns means down one card and on to the next.

`/settings` opens a **bento form** covering **every configurable property**,
its cards **dealt into balanced columns**: each card goes to whichever column
is shortest so far, and the form uses the number of columns (one, two or
three) that makes it shortest at that width — measured rather than
thresholded, because a third column only helps while its cards are still wide
enough to sit their fields in pairs. On a whole window that is three columns
and no scrolling at all; on a narrow pane it is one column, stacked.

The USAGE card also holds **Cap $/task (0=off)** (`task_budget_usd`, dollars,
default 10, `0` = off): a task that reaches it pauses and asks before its next
model call — Enter / `y` raises the cap by the same amount, Esc / `n` ends the
task with `stopped at the spend cap ($10.40)`. One meter per task, so a swarm's
agents spend into the same cap. The broker reads it as `CREW_TASK_BUDGET_USD`
at pane spawn, so a change reaches panes opened afterwards. A model with no
price counts $0 and never trips it. Silence for five minutes is a no. A
swarm asks first at $1 (the old silent governor's mark), then at each step;
An `@a+b` fan-out counts too. The advisor, `sys:explore` and a stream cut off
by `/stop` are not counted.

The cards are APPEARANCE (the typeface and the colours the page is made of),
CANVAS (how crew draws them: glass, motion, density, line spacing, contrast,
shape cues, gradient and the marks a card wears), NOTIFICATIONS, WINDOW and
USAGE. Appearance and canvas were one card until the balancer arrived — twenty
fields in one card is one column that cannot be balanced against anything, and
they were always two subjects. Tab/wheel move focus, Enter commits a field,
**Cmd+S / Alt+S** saves and closes.

The **accent** field also says how its colour *reads*: `4.6:1` beside the
swatch, drawn in the alarm colour when it falls below `3.0` — the same floor
the palette suite holds every shipped `accent_default` to. Crew derives every
other colour against a measured floor; the one colour a person picks by hand
was the only one nobody was measuring, and an accent that cannot be read is the
mistake this field makes easy.

Fields whose value names a colour **draw it** inside the right end of their
box — the theme pickers show a rotation's pool as one chip per palette and a
named palette as its whole hand (ink, accent, and four ANSI slots, each over
that palette's own page), and the accent field shows its own hex. The same chips the command palette's pickers use, for the same
reason: reading a name and pressing Save to find out what it looks like is the
form failing at its job. The chips answer to the value, so a field showing
something that names no palette draws nothing rather than the last thing that
did, and a box too narrow to hold both the value and the chips keeps the
value.


- **APPEARANCE** — **Font family** (type-to-search over installed monospace
  families), **Font size**,
  **Smoothing** (←/→/Space cycle `off · light · medium · heavy` — the same
  ladder and `font_smooth` key as `/smooth`; a custom numeric strength shows
  as its number), **Text gamma**, **Theme** (←/→/Space cycle through the four
  rotations and every palette), **Auto dark** / **Auto light** (what `auto`
  serves in each appearance), and **Accent (#hex)** (override the theme
  accent; clear to use the default).
- **CANVAS** — **Glass** (←/→/Space cycle `off · low · medium · high`),
  **Motion** (`off · subtle · full`), **Density**, **Line
  spacing**, **Contrast**, **Shape cues**, **Gradient colour** (`off · subtle
  · lively`), **3D backdrop** (`theme · off · orbit · prism`, the same
  settings as `/look 3d`; `theme` is the theme's own scene), and the on/off switches **Card border marks**, **Reveal
  invisibles**, **Bold is bright** and **Code diagnostics (LSP)**.
- **WINDOW** — **Nav width**, **Scrollback** (lines each terminal keeps,
  100–100 000, default 10 000; a save resizes open panes too), **Show nav**,
  **Launch maximized**, **Option key is Meta** (macOS: Option+key sends
  `ESC`+key to a terminal), **Clipboard read** (`deny · allow`: may a
  terminal program read the clipboard with OSC 52; see [Clipboard](#clipboard)).
- **NOTIFICATIONS** — the master switch plus per-event toggles (**done** — a command or an agent's turn,
  **bell**, **pane exit**), the **min secs** threshold, and the watched
  output **patterns** as a one-per-line text area.
- **USAGE** — **5h budget (M)** and **7d budget (M)**: the token budgets, in
  millions, the footer's two rolling usage bars are drawn against.
- **RESUME** — **Resume programs** (on: `/restore` may bring a pane back with
  the program it was running, if the trust rules allow it; off: panes come
  back as shells in their folders) and **Skip perms on resume** (`keep (no
  prompts) · drop (asks again) · refuse (no resume)`): what a resumed Claude
  Code does when it was started with `--dangerously-skip-permissions`. The
  rules themselves are config-only: see `[resume]` below.

Number fields (**Font size**, **Nav width**, **Scrollback**, **Min secs**, the two
budgets) step with **↑ / ↓** — one notch each (nav width 10, scrollback 1000), **Shift** for ten — clamped to the same range a
typed value is. Typing a number still sets it exactly.

Settings persist to `$XDG_CONFIG/crew/config.toml` and apply live on Save.

### Motion

Crew animates like an instrument panel: elements assemble, marks travel, and
nothing teleports. **Motion** (CANVAS) sets how much of that you get.

- **`full`** — the default; the full choreography at its nominal timing.
- **`subtle`** — the same movements at 60% duration, quick enough to read as
  responsiveness rather than as an effect.
- **`off`** — genuinely off, not fast. Every animation's duration collapses to
  zero, so each one draws its final state once and schedules no further frames;
  an idle crew at `off` repaints exactly as rarely as one with no animation at
  all. This is the reduce-motion setting.

Motion never costs an idle crew anything. Every animation is a *bounded*
timeline, and one predicate — `wants_animation_frame` — decides whether the app
schedules another frame at all. An animation has to appear there to be drawn a
second time, and it has to end or the app would never sleep again; both are
asserted by tests rather than merely intended.

Motion never introduces a colour. Everything moving is drawn in the palette the
active theme already declares — the border, the ink, the accent — so a theme
change carries the motion with it, and a new theme cannot ship without it.

**Working panes sweep.** While a pane is actually busy, a soft band of light
travels down its glass sheet and back. It is gated on busy and nothing else: a
working pane already repaints, so the sweep costs no extra frames, and an idle
crew never draws one — which is how a surface that moves stays compatible with
never repainting. The band rides the sheet's own fill, so it introduces no
colour of its own.

**A live caret.** A card that is still streaming ends in a block caret that
pulses between the muted and accent colours. It pulses rather than blinking:
a caret that vanishes half the time reads, at a glance, like the text stopped.
At `Motion = off` the caret stays — it carries information — but holds still.

**Readouts count.** The summary footer's cost and token totals sweep to their
new values instead of snapping, and the 5h-budget and context meters fill rather
than jumping a cell at a time. Each pane animates its own numbers. A value seen
for the first time is simply shown — only a value that *changes* sweeps.

**And a meter keeps its groove.** The empty track behind a fill is what says
how long the meter is — a fill is only a fraction of something you can see the
whole of — and it was chosen as a colour against the page and then *drawn at
55% alpha*, which is the other half of how visible it ends up. Measured on
screen, every theme's track came out between 1.35:1 and 1.57:1 and the light
pages were the worst of it. Both meter families (the footer's rolling windows
and the left nav's system gauges) now lift their track until it clears **1.6:1
as drawn** — the least a groove can be and still be one — and stop there,
because a track walked any further reads as a full bar. `metertrack` is that
one rule, and a test holds both families to it on every theme.

**Cards assemble.** A new pane doesn't appear — its frame draws itself outward
from the four corners, so the card is *built* in front of you. Only the frame
stroke animates: the legend is there from the first frame, because a pane you
cannot yet name is worse than one that simply appeared.

**Cards collapse.** A closed pane leaves its frame behind for a moment and it
retracts back into its corners — the reverse of the way it was drawn. Minimizing
does the same but travels left toward the nav, which is where the pane actually
went, so the two dismissals never read as the same gesture. The pane itself is
gone immediately either way; only the frame lingers.

**Zoom travels.** Cmd+Z expands the pane out of its own tile rather than cutting
to full size, and collapses back into it.

**Focus brackets.** The focused pane carries HUD corner marks: short accent runs
down the card's edges from each of the four corners, which grow out as focus
arrives and travel with it when you move between panes. They stay clear of the
top border, where the legend and the `–` `×` buttons live.

### Glass

**Glass** (CANVAS) sets how deep the smoke on the **cards** is. Every pane,
panel and the input bar is a slab of smoked glass over the desktop: a tinted
body, a bright specular rim along the upper edge and a soft shadow. A tube
runs its glass in its own phosphor — a broad glossy reflection across the
upper face, a bright rim, and a halo of phosphor light where the other themes
cast a shadow — so the terminal reads as running inside the glass. `medium`
is the default; `low` and `high` make the glass clearer or deeper, and `off`
restores flat cards and costs nothing to draw. Overlay popups (the command
menu, the attach picker, the key prompt) stay opaque by design. This knob is
not the **`glass` theme** — that is `/theme glass` (see [Themes](#themes)).

Every theme's **window is itself translucent**: crew paints no wallpaper of
its own, so your desktop is the background. The gaps between panes show
most of it; each pane is a smoked slab that hides about 60% of what is
behind it (70% on `dark` and `crt`), as clear as it can be while text still
reads over a black or a white desktop. The title bar is frosted like a
pane, and so is a soft veil behind each pane's title, which hangs half
outside its card. The desktop behind the glass is blurred lightly enough to
keep its shapes.

## `/view` — one command for the file viewer

Three commands each described themselves as opening the file viewer — `/diff`
("the working tree's changes **in the file viewer**"), `/blame` ("who last
touched each line of the file **in the viewer**") and `/log` ("this session's
full activity log **in the viewer**") — which is `/view`'s entire job. Their
own descriptions had been admitting for a long time that they were one command
with three arguments.

```text
/view <path>              any file — code, markdown, data, csv, diffs
/view diff                the working tree's changes
/view blame               who last touched each line (again turns it off)
/view log                 this session's full activity log
```

The subjects match the bare word only, so a path keeps winning the moment it
looks like one: a file really called `diff` is `/view ./diff`. And `/diff`,
`/blame` and `/log` all still run when typed — they are in every doc, every
script and everyone's fingers — they simply no longer take three of the
palette's rows to say what one verb says. 40 rows, down from 67.

## `/look` — one command for how crew looks

Crew's appearance knobs were fifteen top-level commands. They are one now:
`/look`, whose subjects are exactly those commands, and whose palette walks
subject then value.

```text
/look                     the subjects, and one line saying what there is
/look gamma               the ladder for one subject (its current value marked)
/look gamma medium        set it
```

The subjects are `theme`, `font`, `weight`, `leading`, `density`, `motion`,
`contrast`, `shapes`, `crt`, `gradient`, `smooth`,
`gamma`, `invisibles` and `3d` — each one the command it used to be, with the same
values, the same ladders and the same live application. The picker reads its
values from that command's own table (`crate::lookcmd::canon`), so a subject
can never drift from what it stands for.

**The old spellings still run.** `/theme dark`, `/gamma medium`, `/smooth off`
— every one of them, unchanged. What the diet removed is the fifteen palette
ROWS, because what a palette offers is what a user has to know, and a family
belongs there once. Typing an old name is not a mistake and is not corrected:
the input bar still paints it as a real command (`cmddefs::answered`), which
is the difference between retiring a command and folding one.

## Accessibility

Crew exposes a first, read-only accessibility tree through AccessKit, so
VoiceOver (macOS), Narrator (Windows) and Orca (Linux) can read it. The tree
is window, then one node per pane (named as the nav's PANES card names it),
then, under the focused pane, that pane's visible text. Focus follows the
focused pane. It is built only while assistive tech is attached, and at most
a few times a second; there is no cost otherwise. Actions (clicking or typing
through the screen reader) are not wired yet.

## Themes

**`light` and `dark` are print; every other theme is glass** (since
2026-10-16). The two print themes are **Ink Reader**, an e-reader's white
and black pages as the Kindle app draws them. They are opaque: the window
shows no desktop, the title bar wears the page, and nothing glows, drifts or
casts a shadow. A frame is a line. The pane you are in is framed in the ink
itself, in heavy rules at twice the weight (`━ ┃`, corners rounded as the
light ones are), the rest in a light line of grey at 3:1. Grey is the only second ink: the
meters, the scroll thumb and the quieter words are greys of the page's own
ink. Colour stays where it carries meaning, printed rather than lit: the
terminal's ANSI output, a diff's red and green, and the status, bell,
broadcast and activity marks are deep inks that read on the page, and a
search match sits under a highlighter yellow on the white page.

The glass themes paint no wallpaper of their own: your desktop is the
background, frosted by the window server behind crew, and every pane is a
slab of smoked glass over it with a bright specular rim. Words are bright —
white, or the phosphor on a tube — and a soft shadow behind each run of text
dims the desktop a little more than the glass between the lines, so text
reads over a black or a white desktop alike (a test holds every glass
palette to it).

Crew offers **ten themes**: **`light`**, **`dark`**, **`glass`**,
**`crt`**, **`neon`**, **`classic`**, **`purple`**, **`prism`**, **`soft`** and **`auto`**. `light` and `dark` are one page each.
`glass`, `crt`, `classic` and `soft` are *rotations*, changing palette every 10 minutes. `neon`, `purple` and `prism` are one dark
page each, whatever the OS appearance or the clock. `auto` **walks every look in
turn** — `dark → light → crt → glass → neon → classic → purple → prism → soft`, then `dark` again — moving on
every 10 minutes (through the develop-fade), whatever the clock or the OS appearance. Inside
a look with several palettes (`crt`, `glass`, `classic`, `soft`) it shows each in turn rather
than one at random, so every lap (200 minutes) shows all 20 themes. Switching to it moves off the look on screen at once.
With no theme saved at all, crew defaults to `auto`.

Every glass theme's focused pane wears a gradient ring between its two
signature colours. On a see-through window each cell of it is held at 7:1
against the page (`glassborder::focus_stroke`), the same lift the plain
focused frame gets, so it always outshines the unfocused frames (raised to
4.5:1 there). No two palettes share a ring.

- **`light`** — Ink Reader's white page: near-black words, black lines.
  Code is coloured after Xcode's Default (Light) (`SyntaxSlots::PAPER_LIGHT`):
  magenta keywords, red strings, blue numbers, teal types, green calls,
  slate comments. Shell output keeps crew's six hues.
- **`dark`** — Ink Reader's black page: white-grey words, grey lines, the
  focused frame white.
  Code is coloured after Xcode's Default (Dark) (`SyntaxSlots::PAPER_DARK`):
  magenta keywords, salmon strings, yellow numbers, cyan types, teal-green
  calls, slate comments.
- **`glass`** — **`glass-clear`** (neutral smoke, rose accents),
  **`glass-night`** (navy smoke, mint, its focus ring an aurora from aqua
  green to violet), **`nebula`** (violet smoke,
  orchid→rose accents) and **`blossom`** (cherry-blossom smoke, pink
  accents): the iPhone's liquid glass in its Clear look. A pane hides about
  60% of the desktop (`nebula`'s deeper smoke about 70%). The face is SF Mono
  (JetBrains Mono on `nebula`). Each draws code and shell output in colours
  it already wears (`crew_theme::ansihue`, `crew_theme::SyntaxSlots`):
  `glass-clear` in the iPhone's system colours (pink keywords, purple
  types, blue calls, yellow numbers, green strings, cyan names),
  `glass-night` in an aurora's (mint keywords, violet types, pink calls,
  gold numbers, green strings, sky-blue names), `nebula` in an emission
  nebula's (rose keywords, teal types, orchid calls, gold numbers, seafoam
  strings, lavender names). `blossom`'s smoke is a wine rose, its focused
  frame a blush white and its progress marks a leaf green; its code is in
  spring colours of its own (sakura keywords, leaf-green strings, sky
  types, mint calls, coral numbers, apricot names) and its face is Comic Mono.
- **`crt`** — **`crt-green`** and **`crt-amber`**: a phosphor tube in glass,
  its faceplate a deep smoke (which phosphor green needs over a white
  desktop) and its panes lit by their own phosphor. With one hue, code is
  highlighted on a brightness ladder (`chathue::tube`): prose, then keywords
  a rung under it (bold), types and calls, numbers with plain code, strings,
  comments, each about 1.2:1 from the next.
- **`neon`** — **`neon-dark`**: a holographic control room in electric
  blue, violet and cyan, always dark. It is a near-black
  blue-violet window that lets a little of the desktop through, with a fine
  grid in the electric blue behind the panes (every fourth line brighter, a
  crosshair where those cross, a point at every other crossing) lit from
  above and from the lower right in violet. Sparks drift up the grid and
  packets of light run up its bright lines while a pane works, on the same
  clock as the focus ring's hue breath, so an idle window draws nothing new
  and Motion off holds them still. Each pane is a slab of blue-smoked glass
  over the grid: a cyan-white rim, the frame's light bleeding into the slab
  and turning cyan to violet across it like a hologram's foil, and a halo of
  blue round it in place of a shadow; the focused pane's halo burns cyan.
  Words are bright white; the accent is the electric blue, progress cyan,
  broadcast violet, and the focus ring runs cyan to violet. Pane titles,
  agent names and `@project` tags keep to the same family — twelve
  signature colours from cyan to violet in place of the terminal's red,
  yellow and green. Shell output and code take neon's own six hues
  (`crew_theme::ansihue`): a pink red, electric blue, violet, a cooler
  cyan; code puts violet on keywords, electric blue on calls, cyan on types
  and hot pink on numbers (`crew_theme::SyntaxSlots`). The face is IBM Plex
  Mono, so `auto`'s step from `glass` (SF Mono on glass-clear and
  glass-night) changes the face too. It had a light page,
  `neon-light`, which `neon` served by day; that name now loads `neon`.
- **`classic`** — five editor palettes people know by name, as smoked glass
  with bright words (the same optics as `nebula`): **`tokyo-night`** (deep
  navy, cyan accent, a blue→magenta focus ring), **`solarized`** (deep teal,
  yellow accent, blue→cyan), **`everforest`** (forest green-grey, parchment
  words, aqua accent, green→aqua), **`gruvbox`** (charcoal, cream words,
  orange accent, yellow→orange) and **`monokai`** (olive-black, lime accent,
  pink→purple). Each keeps its page's hue, its ink's hue and its signature
  colours for the frame, accent, ring and status marks; the text ladder, the
  search highlight and the sixteen ANSI slots are derived like every other
  palette's, but the ANSI slots take the scheme's own six hues
  (`crew_theme::ansihue`) at crew's contrast and chroma, so shell output and
  syntax colours read as the scheme's. Which slot each syntax class takes
  is the scheme's too (`crew_theme::SyntaxSlots`): monokai's keywords in its
  pink, strings in its yellow, numbers in its purple; solarized's keywords
  green and strings cyan; everforest's and gruvbox's keywords red; Tokyo
  Night's types cyan and numbers orange. Each selects in its scheme's own
  selection tint (`Theme::selection`: solarized deep teal, Tokyo Night night
  blue, everforest plum, gruvbox and monokai warm and olive greys) at crew's
  selection depth, and its comment rung wears the scheme's comment colour
  (`SyntaxSlots::comment`). The
  pages sit a step deeper than the originals where the ladder needed the
  room (Solarized's `base03`, Gruvbox's `#282828`). The five were picked by
  measurement: on these deep pages Dracula, Catppuccin and Nord came out
  within a visible step of `nebula`, `neon` or `glass-night`. Each wears its
  own face (JetBrains Mono, IBM Plex Mono, Comic Shanns Mono, MonoLisa, SF
  Mono), because `auto` walks the five one step at a time.
- **`purple`** — **`amethyst`**: the smoked glass on a royal-purple page,
  white words with a lilac cast, a lavender accent, a vivid violet frame and
  a violet→magenta focus ring. `nebula` is violet too, but its page is
  near-black and its purple is in the accent; any purple accent on a page
  like that sat within a visible step of it, so amethyst's page carries the
  colour instead, as saturated as the text ladder allows. The text ladder,
  search highlight and ANSI slots are derived like every other palette's,
  the ANSI slots from amethyst's own jewel-tone hues (rose, mint, amber,
  periwinkle, orchid, sky): orchid keywords, amber types, periwinkle calls,
  rose numbers, mint strings. Progress marks are a pale mint, purple's
  complement, so they stand off the lavender accent.
  The face is JetBrains Mono.
- **`prism`** — the 3D theme, one jade page (`(4, 30, 26)`, a hue no other
  page holds) of sheer glass with a 3D scene of its own behind the panes, on
  by default: nine faceted glass prisms and two gems drifting at three
  depths, tumbling slowly, fading into the page through a linear fog of the
  page's colour, under a key light in its ice-mint accent, a coral rim light
  (its activity colour, the accent's complement) and a thin halo in its
  teal→violet ring colours. Each prism sits at a fraction of the view's
  width at its depth, so a tall or an ultrawide window keeps them all in
  frame. Its window hides three quarters of the desktop, as neon's dark room
  does, so the scene is what shows; each pane is as sheer as the clear
  glass, so the prisms read through it. Shell output takes its own spectrum
  of hues (coral, jade, citrine, sky, lilac, ice aqua); code has ice-mint
  keywords, lilac types, sky calls, coral numbers and jade strings. The face
  is SF Mono. `/theme prism` turns it on.

**The 3D backdrop** (`/look 3d`, or `/3d`) is a threers scene drawn on
crew's own GPU device behind the panes, lit in the theme's colours, turning
on its own clock (40 s a turn) only while a pane works, and still at Motion
off. The setting `backdrop_3d` is `theme` (saved empty, the default: the
theme's own scene, which `prism` has), `off` (none, even on
prism), `orbit` (a metal knot with a ring of crystals, low on the right) or
`prism` (the drifting prisms), each on any theme. `/look 3d` with no argument says what is
drawn and why (`prism (the theme's)`). The first frame a scene shows builds
its GPU pipelines, which takes a moment; they are kept after that, so `auto`
walking into prism once a lap does not pay for them again. A paper page's
panes are solid, so the scene shows only behind a glass theme.

The picker offers the nine themes first and then **every other palette by
name**, under a heading; a palette named there is pinned (no rotation). The
Ink Reader pages, neon's, amethyst and prism are not repeated there:
`dark`, `light`, `neon`, `purple` and `prism` already are them, and
their names `paper-dark`, `paper-light`, `neon-dark` and `amethyst`
load as those looks (`prism` names its look and its page alike).
Older palettes were folded into these nine and their names still load the
nearest survivor: `glass-sky` and `glass-dawn` → `glass-clear`; `sepia-dark`
and `harbor` → `dark`; `sepia-light` → `light`; `fern` →
`blossom`; `crt-blue` → `crt-green`; `crt-violet` → `crt-amber`; and the
palettes of earlier roster cuts as before.

**The CRT tubes are terminals running in glass.** Each phosphor carries its
own tube tuning (bloom strength and radius, streaming-flicker character, how
hard its strokes burn). The window itself is glass — your desktop shows
through it, blurred, with no black page — and every pane is a sheet of smoke
in the phosphor's hue (see [Glass](#glass)); both phosphors keep a fine
raster *etched into that glass*, under
the text, rather than scanlines striped over the whole window. Text casts a
soft shadow onto the desktop behind it: the window dims your wallpaper a
little around a run of text (not around a lone frame line), so the phosphor
still reads over a bright background while the glass between the lines stays
clear. Text is
electric: the core of every thin bright stroke burns white-hot inside its
coloured halo, while wide fills keep their colour. Hot pixels feed a real
half-res gaussian bloom — a focused border *radiates* tens of pixels instead of
stopping at the stroke. The chrome is drawn in
light, TRON/JARVIS-style: a focused frame's four corners run white-hot so
the bloom turns them into glowing nodes, gaining focus fires a ~600ms
ignition sweep (the whole frame ignites at the node colour and decays to
rest), and a streaming pane's frame breathes on a slow ~2.4s cycle. All of
it is focus-led — unfocused panes stay a thin quiet trace — and all of it is
bounded: an idle tube renders a byte-identical frame every time. The other
themes are untouched by any of this.

**Every glass palette carries two poles of light.** They drive the gradient
light-ring around the focused frame, which rides the bloom chain for its
halo (never the tube's curvature or scanlines, except on a tube). An Ink
Reader page has none: its frames are plain lines, and a `/gradient` set
there is kept for the glass themes (the status line says so).

**Where you are in a buffer is a colour too.** Scroll a pane back and the
`⇡N` on its top border and the thumb down its right border both take the
theme gradient, sampled at your position: deep in the history they wear one
pole, at the live edge the other, and dragging the gutter walks them between.
It is the same gradient the card's own stroke runs, so the thumb reads as part
of the frame it rides rather than as a widget parked on it. On an Ink Reader
page, which has no gradient, both are a grey of the ink.

**And the gradient's colour breathes.** The two poles every gradient surface
is drawn between — every card's stroke, the footer meters — lean around the
hue wheel while a pane works, so the canvas warms and cools
instead of holding one fixed pair of swatches. **Settings → CANVAS →
Gradient colour** sets how far: `subtle` (the default) leans ±16°, one
colour's neighbourhood, so a violet theme visits indigo and magenta and is
never anything else; `lively` leans ±38°, far enough that the two ends read as
different lights on the same room; `off` pins the poles to the theme's own
colours forever.

It is a *breath*, not a rotation — the offset is a sine, so the colour leans
one way, comes back through the palette's exact colour, and leans the other. A
monotonic turn would eventually walk every theme through every hue and stop
being that theme.

The rotation happens in OKLCH and moves **hue only**: lightness and chroma
come back out and go straight back in, and out-of-gamut hues lose chroma
rather than clipping a channel. That is the safety argument, and it is
measured — across all eight palettes a pole's contrast against its own page
moves by under 8% at the widest rung, and no offset a hand-edited config can
reach takes one below the WCAG 3.0 non-text floor. The breath rides frames
a working pane was already drawing, so it costs nothing extra, holds when
nothing works, and stops dead at **Motion = off**.

**Switching:** `/theme dark` | `/theme light` | `/theme crt` | `/theme glass`
— selecting `/theme` in the palette opens an arrow-selectable picker — or
cycle all five live with **`Ctrl+Shift+L`** (`dark → light → crt → glass →
auto`). The choice persists to `config.toml`.

**Each theme rotates** to its other palette every **10 minutes**; selecting
a theme switches immediately to a pick from its pair, so the effect is
visible right away.

**Back-compat.** The old names still resolve when typed or loaded from an
existing config: any individual palette name (`/theme crt-green`) pins that one
palette (no rotation), the pre-consolidation modes `random-dark`/`random`
and `random-light` still work, and `modern` / `modern-light` — briefly themes
of their own — now resolve to the pool that swallowed them (`dark` and `light`
respectively), so a saved config keeps opening on the appearance it asked for.
None of these appear in the picker.

**A frame is drawn whole.** A program that wraps a redraw in a synchronized
update (DECSET 2026, as neovim, helix and Claude Code do) has it shown at once
when it closes the update. One that dies before closing it, or never closes it,
is shown anyway after 150 ms, so a killed program never freezes its pane.

**Programs know they run in crew.** Every terminal pane sets
`TERM=xterm-256color`, `COLORTERM=truecolor` (crew draws every 24-bit
colour, so chalk-based CLIs such as Claude Code use them all),
`TERM_PROGRAM=crew` and `TERM_PROGRAM_VERSION`, and drops the variables other
terminals set to name themselves (`LC_TERMINAL`, `KITTY_WINDOW_ID`,
`WEZTERM_PANE`, `GHOSTTY_*`, `TMUX`, …) when crew was started from one.
Where those variables cannot reach (over ssh, inside tmux), a program can ask
the terminal itself: **XTVERSION** (`CSI > q` or `CSI > 0 q`) answers
`DCS > | crew <version> ST`, which is how neovim, yazi and notcurses tell
which terminal they are drawing on.
A program can also ask what crew can do by terminfo name: **XTGETTCAP**
(`DCS + q <hex names> ST`) answers one `DCS 1 + r <name>=<value> ST` per name
crew has (`TN`, `Co`/`colors`, `RGB`, `Tc`, `setrgbf`/`setrgbb`, `Ms` for
OSC 52, `Ss`/`Se` for the cursor shape, `Smulx` for curly and other
underlines) and `DCS 0 + r <name> ST` for the rest, so neovim over ssh or
inside tmux turns on 24-bit colour without waiting out its one-second probe.
**In-band resize** (`CSI ? 2048 h` on, `l` off, DECRQM answered) sends
`CSI 48 ; rows ; cols ; height px ; width px t` at once and after every
resize, once the pty's own size (`TIOCGWINSZ`, same pixel numbers) is set, so
neovim and libvaxis apps redraw without waiting for SIGWINCH. A program killed
with it on is cleared when the shell is back, like the mouse; RIS and DECSTR
clear it too.
**Emoji widths** (Unicode mode 2027: `CSI ? 2027 h` on, `l` off, DECRQM answered)
make an emoji of several characters one emoji in two columns: `⚠️`, `1️⃣`, `👍🏽`,
`👨‍👩‍👧`. opencode and other full-screen programs that count them so ask for it. It is
off until a program does, because shells count each character on its own (zsh
takes `👍🏽` for four columns); it is dropped when the shell is back from a killed
program, and by RIS. Either way an emoji is drawn as one picture, in its own
columns, and the text after it stays in its place.
**SGR-Pixels mouse** (`CSI ? 1016 h` on, `l` off, DECRQM answered `;1$y` set /
`;2$y` reset) makes mouse reports (press, release, motion, wheel) the `CSI < b ;
x ; y M/m` form of 1006 with x and y in pixels, 1-based within the pane's text
area and clamped to it, for sub-cell UIs (image viewers, drag handles). It
needs a mouse mode (1000/1002/1003) on as well and wins over 1006, 1015 and
X10. The pixel is measured in the cell size the pty reports (`TIOCGWINSZ`,
in-band resize), so dividing by it lands on the cell crew resolved; a drag past
the pane's edge pins to it. Cleared like in-band resize: with the shell back,
and by RIS and DECSTR.
**Title stack** (`CSI 22 ; Ps t` push, `CSI 23 ; Ps t` pop, `Ps` 0 or 2 or none
for the title, 1 for the icon name, which crew ignores) lets vim, tmux, less
and htop put the pane's title back when they exit: the pop sets the title the
push saved, as if the program had set it. Only the newest 10 are reachable
(older entries stay unreachable), a pop with nothing pushed does nothing, and
RIS empties it. A program killed after its push is undone at the shell's OSC
133 `D` mark (command finished), before the shell's own prompt title: crew
pops what it holds, leaving the title saved before the program started, and
the shell's title then replaces it. A shell without OSC 133 is not unwound
(there is no safe moment), so it keeps whatever title it last set. A name given with `/name` still wins over any program title.
**Pointer shape** (`OSC 22 ; <css name> ST`, BEL or ST; `pointer`, `text`,
`crosshair`, `grab`, `not-allowed`, `ew-resize`, `wait`, `help`, `move`,
`zoom-in`... as in CSS) lets lazygit, yazi, helix and textual apps show a hand
over their own buttons. Crew wears it over that pane's cells only when nothing
of its own is under the pointer (a link, a scroll gutter, a resize edge, a
card's legend row or a control all win) and no selection drag is under way. An
empty name, `default`, or RIS puts it back; so does the shell getting the pane
back after a killed program. An unknown name keeps crew's own pointer; kitty's
`?`, `>` and `<` forms are ignored.
And what a setting is now: **DECRQSS** (`DCS $ q <setting> ST`) answers ` q`
(the cursor's DECSCUSR shape, which vim asks at start-up) and `m` (the SGR new
text gets, in xterm's form — `0;1;31;48:2::1:2:3`, the colon form nvim's
truecolor probe reads) with `DCS 1 $ r <value> ST`, from the state at the
request even when the set and the ask share one write or sit inside a
synchronized update. Replayed, the `m` answer restores the same state. Anything
else — the scroll margins `r` included, which crew cannot read — gets
`DCS 0 $ r ST`, never a guess.

**Programs keep reading after a switch.** Terminal panes answer color queries
(OSC 10/11) and set `$COLORFGBG` from the active theme, so CLIs that probe the
background pick the right palette at launch. Scheme-aware TUIs can do better:
crew supports **DECSET 2031** (the contour convention) — a program that
enables it gets a `CSI ? 997 ; Ps n` report the moment crew's light/dark
scheme changes (OS flip under `auto`, `/theme`, the hotkey cycle), and
`CSI ? 996 n` answers the current scheme on demand, so neovim-class programs
re-query OSC 10/11 and repaint mid-session. Programs that enable **focus
reporting** (DECSET 1004 — neovim's `FocusGained`, tmux, vim) get `CSI I` when
their pane takes the keys and `CSI O` when another pane, the input bar or
another app does. Everything else samples **once at
startup** — after a live theme switch it keeps painting colors tuned to the
old background. Crew therefore enforces a **minimum-contrast floor** on
program-painted text (à la iTerm2's Minimum Contrast): any foreground within a
3.0 WCAG ratio of its background is darkened (light page) or lightened (dark
page) in linear light — hue preserved — just enough to read. White-on-white
after a running claude/codex pane switched theme stays legible.
Text the program painted a **background behind** is held to a higher floor
(**4.5**): that pair is not a guess but a TUI's selected row, a status bar or
a diff block — the thing on the screen most meant to be read — and the ansi
table's own lift (which makes `\x1b[30m` legible *on the page*) works against
it there. A `/find` match is re-floored against its own wash for the same
reason, and `/find` matches text with **full-width characters** in it: the
grid is column-indexed, so the needle is compared against the row's
characters, not its columns.

**Config keys** (`$XDG_CONFIG/crew/config.toml`, applied on launch — quit and reopen to pick up external edits):

| Key | Default | Meaning |
|-----|---------|---------|
| `theme` | unset = `auto` | a theme (`dark`, `light`, `crt`, `glass`, `neon`, `classic`, `purple`, `prism`, `soft`, `auto`), one of the palette names (pins it), or a legacy `random-*` / `modern*` mode; unset = `auto`, every look in turn |
| `backdrop_3d` | empty = the theme's | the 3D scene behind the panes (`/look 3d`): empty for the theme's own (`prism` has one), `off`, `orbit` or `prism`; also Settings → **3D backdrop** |
| `accent` | theme default | `"#rrggbb"` override for the accent (chrome only); omit to use the theme's accent |
| `scrollback` | `10000` | lines a terminal pane keeps above its screen, 100–100 000; Settings → **Scrollback** applies it to open panes at once (a shrink drops the oldest lines) |
| `bold_is_bright` | `false` | bold text in colours 0–7 (`ESC[1;31m`) is drawn in the bright slot (8–15) as well as heavier, the way older programs and prompts expect; only the foreground, only bold without dim, and a slot a program redefined with OSC 4 keeps its colour. On a light palette the bright slots are the paler ones. Settings → **Bold is bright** (Ghostty's `bold-is-bright`, Alacritty, WezTerm, iTerm2) |
| `clipboard_read` | `deny` | whether a terminal program may READ the clipboard with OSC 52 (`deny` or `allow`; anything else, `ask` included, is `deny`); when allowed any program in the focused pane of a focused window can read it (no prompt), at most ~4 reads a second, text only, up to 1 MiB (past it: no answer). Settings → **Clipboard read** |
| `[resume]` | `enabled = true`, `defaults = true`, `claude_files = false` | whether `/restore` re-runs the programs panes reported with OSC 7577, and the trust rules that decide which (resume plan A5; Rex's rule language, a subset). crew ships rules for `claude` (`claude --resume <uuid>`, with Claude Code 2.1.346's flags sorted into keep and drop; any other flag, `-p` included, means not resumed) and `codex` (`codex resume <uuid>`, its start flags never read). `[resume.trust.NAME]` with `command` is a whole rule and replaces a built-in one; without `command` it changes the built-in rule part by part (`dir`, `except`, and one flag at a time in `[resume.trust.NAME.flags]`, each `"keep"`, `"drop"`, `"refuse"` or `{ action = "keep", values = 1 / "optional" / "many" }`). Command words: literals, a list of literals, `<uuid>`, `<id>`, `<name>`, `<under:DIR>`. `defaults = false` drops crew's rules. A rule with a mistake is left out. `claude_files = true` (off by default) resumes a `claude` that sent no report (no `crew skill setup` hook) from Claude Code's own files: `$CLAUDE_CONFIG_DIR` or `~/.claude`, `sessions/<pid>.json` for the pane's foreground `claude` (its pid and start time must match) and that session's transcript under `projects/`; the command, `claude --resume <id>`, goes through the claude rule like a report. It needs a session with at least one message (no transcript, no resume) and follows a `/clear`. A `claude` started through `node` is not found. These files are Claude Code's internals: a change to their layout should mean no resume rather than a wrong one, since the file must name the very pid. A resume saved while this was on still comes back once after it is turned off. `crew pane resume` shows each verdict. Settings → **Resume** |
