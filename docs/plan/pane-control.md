# Pane control: scripts drive panes, programs say what state they are in

Status: planned 2026-12-06; the user said "start step 1" the same day. Step 1 done (branch `feat/pane-uid`): `Pane.uid`, `paneaddr.rs`, `pane:N` in the roster. Step 2 done (branch `feat/pane-env`): `paneenv.rs`, both spawn paths export the three variables. Step 3 done (branch `feat/ipc-v2`): `ipcwire.rs` (not `ipc_types2.rs`) holds op names, the relay allow-list, the unknown-op reply and the client call; exit 4 on a silent close. Step 4 done (branch `feat/pane-verbs`): `crew pane ls/send/keys/capture` as one `Request::Pane{pane, act}` (`paneops.rs`), found across windows tier by tier (`paneaddr::find_across`, `canvas/paneserve.rs`), acted on in `panedo.rs`, keys in `panekeys.rs` (kitty included), client `panecli.rs`. Changed from the table: the target is `-p PANE` for `send` and `keys` (a positional one is ambiguous with TEXT and KEY); `capture` also takes one positional. Not yet: `ls` fields `state`/`exit`/`tab` (steps 5 and 8), `capture --unwrap` and `--trim` (the screen is already right-trimmed), refusing `send` into a password prompt (open question 1), and `dropped` for `--scrollback` (always 0). Cost: `--scrollback` walks the view on the GUI thread, measured at 285 ms for 5 000 lines in a release build, so the 50 000-line cap can hold the window for about 3 s; a later step should read history without moving the view, or lower the cap. `crew pane` dials `--instance`, else `$CREW_INSTANCE`, else the default crew, so `$CREW_PANE` always meets the crew that issued it. Step 7 done (branch `feat/osc7501`): spec re-read 2026-12-06, still rev 0.4. `crew-term/src/osc7501.rs` parses one report, `progstatus.rs` holds the `StatusSet` inside the OSC sniffer (so a report, a 133 `A` and a RIS in one chunk apply in byte order), `modelstatus.rs`/`ptystatus.rs` expose `status()`, `take_status_changes()`, `status_program_ended()`, `status_acknowledge()` on `PtyTerm` and `HeadlessTerm`. The `?` reply goes out on the same path as the OSC 99 replies (`modelsize::query_replies`). The pane's process ending drops `working`/`blocked` by itself; the FOREGROUND program ending is not wired yet, because crew-term can't see it: step 8 must call `status_program_ended()` on the fgpid edge back to the shell and `status_acknowledge()` on focus plus a key, or a stale `working` would beat the heuristics. `StatusSet::seen()` says a report was applied since the last RIS (a `?` doesn't count), for the 9;4 rule. A change is reported when a record is created, removed or changed (a second `blocked` with a new `msg` is one; an identical re-report is not), capped at 64. An empty `msg=`/`title=` is absent.  Step 8 done (branch `feat/status-wire`): one record speaks for a pane, the strongest (blocked > error > working > done > idle), in `panerecord.rs`; both `panestate::state_of` AND `blocked::pane_blocked` read it, since `tick_blocked`, `Cmd+.` (`chords.rs`) and the glance call `pane_blocked` directly, so the plan's single seam was really two. OSC 9;4 stops implying working once `StatusSet::seen()`. `shell_back` (the 1 Hz foreground-pid edge back to the shell) calls `status_program_ended()`; a key press with a terminal focused and the input bar not focused calls `status_acknowledge()` (`crew pane send`/`keys` never acknowledge). `StatusChange` now carries its `record` (app inherited), so two reports in one chunk give two events with their own words (`crew-term/src/progchange.rs`). Events `status_changed{id,state,kind,app,msg}` / `status_removed{id}` (`paneeventkind.rs`, split from `paneevents.rs`), drained on the read tick through `shellmarks::drain`. Toasts (`statusnotify.rs`): `done` → AgentDone, `error` → Failed, named by `app` (else "a program"), not on a msg-only change; `blocked` raises none of its own, because `tick_blocked` now badges, notifies and auto-focuses it. One toast per pane per 5 s, SHARED with the foreground command's `agent_done` toast, so "said done, then exited" is one. The nav needed no edit: `glyph_of` takes the `kind` glyph, else the record's `app` glyph; `detail_of` takes the `msg` with bidi and invisible format characters removed. `crew pane ls` gained a `state` column (`PaneCard.state`, optional on the wire, from `state_of`). Checked live on a dev crew: blocked → `waiting`, a child `done` inherits `app`, and `working` is removed within about a second of the program exiting. Gaps: the foreground edge compares names, so a same-named program relaunched inside one poll gives no edge; `state_changed` can land just BEFORE the `status_removed` that caused it (the watcher diffs before the next read tick drains the change); `crew pane status` (Part 1 table) is not built yet; `ls` `exit`/`tab` still not. Items 1 and 2 of the
Rex comparison (superlogical.com/rex). Items 3 and 4 are in
`docs/plan/resume-and-agent-skill.md`, and item 5 is in `docs/plan/pane-server.md`.

Step 5 done (branch `feat/pane-run`): `crew pane run` and `crew pane wait` as two more acts of `Request::Pane` (`PaneAct::Run(RunSpec)`, `PaneAct::Wait`; replies `Done{pane}`, `Running`, `Ended{code}`). Files differ from the table: the wrapper and the opening are `panerun.rs` (`runpane.rs` keeps `/run`), focus-free spawning is `paneopen.rs` (the body of `spawn_labeled_terminal_in`, which now delegates), the kept codes and `wait` are `panewait.rs`, the client is `panecli_run.rs`, and the report parsing lives in crew-term (`runmark.rs`, `ptyrun.rs`) so no frame-loop change was needed. Changed from D4: the user's shell and the nonce are positional parameters too (`bash -c 'script' crew-run SHELL NONCE ARGV…`), not `$SHELL` and `CREW_RUN` in the env, so nothing leaks into the shell the pane drops into; the run's own `D` is hidden from the shell-mark readers (`/out`, spans), since it is no command the shell ran. A run pane's code is kept when it closes (256 kept), so `wait` answers after a `--close` pane is gone. `wait` needs its PANE named (never `$CREW_PANE`, which would wait on itself); `--for` running out exits 124, as `timeout(1)` does. `--here` means the caller's tab, not the tab on screen. `--shell none` (and Windows, where it is forced) takes the child's status via `try_wait`, waiting at most 100 ms on the GUI thread for the reap. A reaped direct-run child is marked so `PtyTerm`'s `Drop` does not send its kill (portable-pty signals by pid, which may be reused by then). `/only` keeps its runs' codes like `close_pane`; closing a whole window does not, so `wait` on a run in a closed window exits 3. The plan's `zsh -i -c 'true; false; exit 5'` test was replaced by a synthetic one (untagged and foreign-aid `D`s printed before the real exit, in `runstate.rs` and `panerun_tests.rs`): `-c` draws no prompt, so zsh would emit no `D` at all and the test could not fail. Not yet: `ls` `state`/`exit` columns, a pwsh wrapper (D9), and a live run on Windows (the crate does not cross-build from the Mac: `ring` needs Windows headers; CI's Windows job is the check).

Step 6 done (branch `feat/pane-events`): `crew pane events [-p PANE] [--all] [--json]`. Changed from D5: **one ring for the whole app** (`paneevents.rs`, 1024 events, on `Crew`), not one per window, so a script has one cursor and a window closing loses nothing; and its own op and reply, `Request::PaneEvents{after, pane, all}` → `Reply::PaneEvents{pane, events, next, dropped}`, with typed events rather than JSON strings in `Events{lines}`. Events are found by **comparing** every window's panes with one memo after each IPC pump and each tick (`panewatch.rs`, `panewatchcmd.rs`, `canvas/events.rs`), not by hooking every spawn and close path; only bell and notify, which `poll.rs` drains, are hooked (one line, `note_drained`). So a pane moved to another window is neither closed nor opened. Commands come from the spans (`cmdspan.rs`), which already reconcile the 1 s poll with OSC 133 `D`: one `command_finished` per span, held up to 500 ms for a late `D`. A command faster than the poll has no span: its OSC 133 `D` is reported instead as `command_finished` with `cmd: null` and the code (`shellmarks.rs`, split from `poll.rs`, `Spans::finished` now says whether the `D` landed). `state_changed` uses stable names (`waiting`, `working`, `failed`, `done`, `exited`, `idle`), not the nav's word `you`. The first poll needs a live pane (`-p pane:999` exits 3); later ones follow the uid even after it closes. Added type `run_finished{code}` for `crew pane run` panes, whose nonce `D` is hidden from spans (so their `command_finished` has `code: null`); a `--close` pane gone before its end was seen reports the code kept for `wait`. No cursor means "from now on"; a cursor past the newest seq (a `/restart`) reads all that was kept. `-p` resolves once to `pane:N`, returned in the reply, so the stream follows the pane after its label changes and still sees its `pane_closed`; `$CREW_PANE` is not the default (no `-p` = every pane). `focus_changed` only with `--all` (open question 2). Text fields have control characters removed and are cut at 2 KiB on a char boundary. Checked live on a dev instance: `run --close` (wrapped and `--shell none`) gives opened, `run_finished` with the code, closed; `--tab`/`--hidden` close nothing; OSC 9 gives `notify`. Not yet: `status_*` (step 8).

## Goal

1. **A script or agent can drive any crew pane without the GUI:** open a command
   in a pane, wait for it to end and get its exit code, read its screen and
   scrollback, type into it, and follow a stream of what happens. Rex does this
   with `rex run / wait / capture / send / send-key / events`. Crew today has
   only `crew ask`, which asks an agent a question and waits for an answer it
   writes back in a special format.
2. **A program can tell crew exactly what state it is in**: idle, working, done,
   blocked on you, or failed. Today crew guesses this from the screen
   (`panestate.rs` says "no protocol says an agent is thinking"). Crew will read
   Rex's open Program Status Protocol (OSC 7501), so any program that speaks it
   works in both terminals. The guesses stay as the fallback.

A worked example of what this enables:

```sh
T=$(crew pane run --label tests --tab -- cargo test -p crew-term)
crew pane wait "$T"; code=$?
crew pane capture "$T" --last-command | grep -- '^test .* FAILED' > /tmp/fails
crew pane send smith --submit "These tests fail, fix them: $(cat /tmp/fails)"
crew pane events --json | jq -c 'select(.type=="status_changed")'
```

## What crew has today (from the code, 2026-12-06)

| Piece | Where | Note |
|---|---|---|
| Socket | `ipc.rs` (Unix socket `crew-ipc[-<instance>].sock`, named pipe on Windows) | One JSON line in, one JSON line out, **one request per connection**. The reply waits up to 300 s (`ipc.rs:185`). |
| Wire types | `ipc_types.rs` (189 lines), `PROTOCOL_V = 1` | `Request` is tagged by `op` and `Reply` by `kind`. |
| Routing | `canvas/ask.rs::route_request` | `Panes`, `Broadcast` and `Ask` are handled. **Every other op is dropped silently** (`_ => {}`), so a newer CLI talking to an older GUI hangs for 300 s. |
| Main-thread delivery | `Crew::about_to_wait` → `pump_ipc`, which polls an `mpsc` channel | There's no `EventLoopProxy`, so latency is one poll tick (`POLL_MS`). |
| Pane ids | `panes_roster::pane_id` = `p{index}` / `w{N}p{index}` | **Ids depend on position, so they shift when a pane closes.** The only stable key is `Pane.born_ms` (`blocked.rs`, `navpanememo`). |
| Pane identity in the shell | none | `CREW_PANE` is read by `askclient.rs:30` and documented at `docs/CREW.md:4609`, but **nothing sets it**. Pane shells get only `TERM*`, `COLORFGBG`, locale and the shell-integration env. |
| Command panes | `spawn_labeled_terminal_in` + `runpane::run_parts` (`bash -c "set -m; {body}; exec {shell}"`) | The pane stays open as a shell after the command ends. |
| Exit codes | OSC 133 `D` → `ShellMark::Done(code)` → `t.spans.last_exit()` | Works only with shell integration. `PtyTerm::exited()` carries no exit code. |
| Screen text | `clipboard::screen_text`, `search::rows_text`, `dump::capture_scrollback` | `capture_scrollback` scrolls the live viewport and puts it back (`MAX_LINES = 50_000`), so it must run on the GUI thread. `modelcopy::command_output()` gets the last command's output using the 133 marks. |
| Typing | `TermPane.input` (a clone of the per-pane writer thread's channel) | `CrewApp::send_to_label` writes text plus `\n`. |
| Pane states | `panestate::state_of` → `EntryState {Waiting, Working, Failed, Done, Exited, Idle}` | Heuristics: `blocked.rs` (prompt patterns + 3 s quiet), `panegist` (spinner lines, 2.5 s), OSC 9;4. Shown on each pane's nav card. **There is no total count across panes.** |
| OSC scanner | `crew-term/src/osc.rs` (494 lines; crew-term is not under the line cap), `oscprogress.rs` | Handles 7, 9 (including 9;4), 99, 133 and 777. |
| Remote hosts | `relay.rs` | Forwards **any** `Request` to the local socket once the token matches. It is plaintext TCP and binds `0.0.0.0` by default. |
| Existing verbs | `crew ask / panes / instances / federate / todo / exec / ledger`, `crew daemon run / open / send / …` | `crew daemon run` and `crew daemon send` already exist with other meanings. |

## Decisions

### D1. The new verbs live under `crew pane`

Use `crew pane run|wait|capture|send|keys|events|ls|status`, not top-level
`crew run` / `crew send`. `crew daemon run` (start the daemon) and `crew exec`
(a headless agent run) already exist, and a top-level `crew run` beside them
would be confusing. `crew panes` stays as an alias of `crew pane ls`.

### D2. Panes get a stable id

- Add `Pane.uid: u32`, taken from a process-wide counter when the pane is made
  and never reused while the app runs.
- It is written `pane:12`, like Rex's `block:<id>`.
  - Not `%12`: a Windows batch file expands `%1`.
  - Not `#12`: an unquoted `#` starts a shell comment.
  - Labels never start with `pane:`, so the forms never collide.
- Every surface that names a pane today (roster, `crew ask`, nav, todo
  `TodoRun.pane`) also accepts and shows the uid.
- `p3` / `w1p3` keep working as positions, the way Rex's `-w 2` does.

Resolution order, matching Rex's (`resolve` in a new `paneaddr.rs`):

1. `pane:N`, an exact uid
2. the label or `/name`, matched case-insensitively
3. `pN` / `wNpM`, a position
4. nothing else: no prefix or suffix matching

If more than one pane matches, nothing happens. The CLI lists the matches and
exits **3**. Scripts should keep the `pane:N` that `crew pane run` prints, because
labels change and can collide.

Uids reset when the app restarts. That is acceptable for now. File 3 makes them
outlive the app.

### D3. Every pane's shell knows who it is

`spawn_pane` and `spawn_labeled_terminal_in` both go through
`PtyTerm::spawn_with_env` and export:

- `CREW_PANE=pane:N`
- `CREW_INSTANCE=<id>`, only when the app runs as a named instance
- `CREW_SOCKET=<abs path of crew-ipc*.sock>`

A `crew pane …` command with no target acts on `$CREW_PANE`, or on the focused
pane when that variable is not set. This also fixes `crew ask`'s "from", which
has always fallen back to "an agent".

The variables must not leak through `ssh` (crew does not set `SendEnv`). The
plan doesn't change that.

Left open by step 2 (it only sets the variables), for the step that makes a
client read them:

- **Nothing reads `CREW_SOCKET` yet.** The ask client still picks its socket
  from `CREW_INSTANCE`. When it does read it, decide which wins for
  `CREW_INSTANCE=beta crew ask …` typed inside an `alpha` pane. The explicit
  instance should win.
- **Stale values in a nested crew.** A crew GUI launched from inside a crew
  pane inherits the outer `CREW_PANE` and `CREW_SOCKET`. Its own panes
  override them, but its other children (the broker, hooks) keep the outer
  ones. Clear them at GUI startup.
- **`from` across instances.** `pane:7` means something only to the crew that
  owns it. A `pane@instance` ask should send `pane:7@alpha` when this crew is
  a named instance, so a reply cannot land on the receiver's own `pane:7`.

### D4. Getting an exit code for `wait`

Use one mechanism that works without shell integration: **the wrapper reports
the code itself, tagged with a nonce.**

There are two wrappers, and both are unix only (see D9):

- `/run` and `!cmd` keep today's body-string wrapper, `set -m; {body}; exec {shell}`,
  because the user typed shell source on purpose.
- `crew pane run` gets a new **argv wrapper**, which never puts its arguments
  into shell source:
  `bash -c 'set -m; "$@"; printf "\033]133;D;%d;aid=%s\007" $? "$CREW_RUN"; exec "$SHELL"' crew-run ARGV…`,
  with `CREW_RUN=<random nonce>` set only in this pane's spawn env.

How the code is read:

- The 133 parser learns the `aid=` parameter (FinalTerm/kitty already allow
  extra 133 parameters). `ShellMark::Done` gains `aid: Option<String>`.
- `wait` accepts **only** a `Done` whose `aid` equals the run's nonce.
- This handles both the hostile case and the ordinary one:
  - a command that prints a fake `\e]133;D;0\a` is ignored
  - `crew pane run -- zsh`, with shell integration emitting its own `D` per
    command, is ignored too
- The nonce isn't a security boundary, since the child can read its own
  environment. It only guards against accidental markers in output.
- A pane whose wrapper shell dies before the `printf` ran (the user pressed
  Ctrl+D, or the command was killed) makes `wait` exit 1, as `rex wait` does.
- `--close` (Rex's opposite of `--keep-open`) replaces `exec {shell}` with a
  plain exit. The pane then closes after the code is reported.

For `--shell none` (run the argv directly, no wrapper), the code comes from
`portable_pty::Child::try_wait()` when the reader channel disconnects. That
needs a small change in `crew-term/src/pty.rs` to keep the status, which today
is only reaped in `Drop`.

### D9. Windows

The argv wrapper needs a POSIX shell. On Windows, where panes run pwsh,
`crew pane run` behaves as follows in v1:

- It always uses `--shell none`: argv is spawned directly, and the exit code
  comes from the ConPTY child (D4's `try_wait`).
- `--close` is implied, because there is no shell to fall back to.

A pwsh wrapper (`& $args[0] @($args[1..])` and `$LASTEXITCODE`) can come
later. The user has a Windows machine (2026-12-06), so D9 and the pwsh
wrapper get tested there for real.

### D5. Long waits and streams don't hold a connection open

The socket's 300 s cap and one-request-per-connection design are good for
`ask`, but they're wrong for `wait --for 2h` and `events`. Reuse the daemon's
cursor shape (`SessionPoll{after}` → `Events{lines,next,dropped}`), which is
already in the protocol:

- **`events`**: each window keeps a ring of the last 1024 events (`paneevents.rs`).
  The CLI polls `PaneEvents{after}` every 250 ms and prints new events.
  `dropped` tells it when it fell behind. There are no long-held connections
  and no new thread design.
- **`wait`**: the CLI sends `PaneWait{pane, after_seq}`. The GUI answers at once
  with `Ended{code}` or `Running`, and the CLI polls again. `--for DURATION` is
  only a client-side deadline.

### D6. A newer CLI and an older GUI fail fast

- Bump `PROTOCOL_V` to 2.
- `route_request`'s `_ => {}` becomes a reply of `Failed{message: "this crew is
  too old for <op>; /restart after updating"}`.
- An old GUI still can't parse ops it doesn't know: serde fails, and
  `handle_conn` drops the connection. So the client treats "connection closed
  with no reply" as exit 4, "crew too old or not running", and never waits.

### D7. The new ops never cross the relay

`Run`, `Send`, `Keys`, `Capture` and `Events` would turn the federation relay
into remote code execution and remote scrollback reading over plaintext TCP.

- `relay.rs` gets an allow-list: `Ask`, `Broadcast` and `Panes` only. Anything
  else gets `Unreachable`.
- A test asserts the allow-list **by op name**, so adding an op to `Request`
  later can't silently widen it.
- Driving panes on other hosts waits for file 3 (SSH transport).

### D8. Directions don't exist, so `run` chooses a place, not a side

Crew tiles panes automatically, and Cmd+D adds a pane to the grid. Rex's
`--split=below` therefore becomes:

- `--here` (the default): a new pane in the current tab, like Cmd+D
- `--tab`: a new tab, like Cmd+T
- `--hidden`: minimized to the nav from the start, for dev servers and log
  tails nobody needs to look at

`--focus` defaults to **false**, unlike Rex. A script that steals focus while
you type is the bug users notice first.

## Part 1: the `crew pane` verbs

All of them take `--json`, `--instance ID` and `-p/--pane TARGET`. The target
defaults to `$CREW_PANE`, else the focused pane. Exit codes match Rex:

| Code | Meaning |
|---|---|
| 0 | ok |
| 1 | the command failed |
| 2 | invalid command line |
| 3 | target not found or ambiguous |
| 4 | crew not running, or too old |
| 130 | interrupted |

`wait` and `run --wait` exit with the child's own status instead, taken modulo
256.

| Verb | Does | Request → Reply |
|---|---|---|
| `crew pane ls [--json]` | id, label, name, tab, kind, cwd, foreground cmd, state, last exit | `Panes` (existing; `PaneCard` gains `uid`, `state`, `exit`) |
| `crew pane run [--label L] [--here\|--tab\|--hidden] [--focus] [--cwd D] [--close] [--shell none] [--wait] -- CMD…` | open a pane running CMD and print `pane:N` | `PaneRun{argv, label, place, cwd, close, shell, focus}` → `Opened{uid}` |
| `crew pane wait TARGET [--for DUR] [--json]` | block until the run ends and exit with its code | `PaneWait{pane, after}` polled → `Running` / `Ended{code}` |
| `crew pane capture [TARGET] [--scrollback\|--last-command] [--trim] [--unwrap] [--lines N]` | print the screen (default), the scrollback, or the last command's output | `PaneCapture{pane, what, trim, unwrap, lines}` → `Text{text, dropped}` |
| `crew pane send [TARGET] [TEXT] [--submit]` | type TEXT exactly (stdin if no TEXT). `--submit` adds Enter as one paste | `PaneSend{pane, text, submit}` → `Sent` |
| `crew pane keys [TARGET] KEY…` | press keys: `ctrl+c`, `enter`, `up`, `esc` | `PaneKeys{pane, keys}` → `Sent` |
| `crew pane events [--pane T] [--json]` | stream events until Ctrl+C | `PaneEvents{after, pane}` polled → `Events{lines, next, dropped}` |
| `crew pane status [TARGET]` | print the pane's status records (part 2) | `PaneStatus{pane}` → `Status{records}` |
| `crew pane close TARGET…` | close panes (no confirm, unlike Cmd+W on a busy pane) | `PaneClose{panes}` → `Closed` |
| `crew pane focus TARGET` / `label TARGET TEXT` | small, cheap, and they round out what agents need | … |

Each command's details:

- **`send` and `--submit`.** `--submit` wraps TEXT in bracketed paste when the
  pane has asked for it (crew already tracks DECSET 2004 for paste). It then
  sends `\r`. This is how Rex types a multi-line prompt into Claude Code
  without each line being submitted. Without `--submit`, the bytes go raw.
- **`keys`** reuses the chord parser crew already has for config
  (`keychord.rs`) and the key-to-bytes encoder the GUI uses
  (`keys.rs`/`kittykeys`), so `ctrl+c` sends the same bytes as pressing it.
- **`capture`.**
  - The screen is `screen_text` and needs no scrolling.
  - `--scrollback` uses `dump::capture_scrollback`, which **moves the viewport
    and puts it back** on the GUI thread. Do it between frames inside
    `service_request`, so the user never sees it. Cap it at 50 000 lines, and
    set `dropped` past that.
  - `--last-command` is `command_output()`. It returns an error on the alt
    screen or after a resize, and the CLI prints that error and exits 1.
  - `--unwrap` joins soft-wrapped lines using alacritty's `WRAPLINE` flag.
- **`run`** builds the pane with `spawn_labeled_terminal_in` and the wrapper
  from D4.
  - argv elements are passed to the wrapper as **positional parameters**:
    `bash -c 'set -m; "$@"; …' crew-run ARGV…`. They are never quoted into
    shell source, so `-- grep "a b"` stays two arguments and nothing in argv
    can inject shell syntax. File 2's resume uses the same shape.
  - `--shell none` uses `spawn_args` directly.
- **Events.** Each line is `{"seq":N,"ms":T,"pane":"pane:N","type":…, …}`. Types:

| Type | Fields | Source |
|---|---|---|
| `pane_opened` / `pane_closed` | `label`, `kind` | spawn and close paths |
| `command_started` / `command_finished` | `cmd`, `code` | 133 `C`/`D` and the foreground-cmd poll in `poll.rs:422-495` |
| `status_changed` / `status_removed` | `id`, `state`, `kind`, `app`, `msg` | part 2 |
| `state_changed` | `from`, `to` (the `EntryState` words) | edges of `state_of`, so heuristic-only panes report too |
| `title_changed`, `cwd_changed`, `bell`, `notify` | … | the drains that exist in `poll.rs:~205-232` |
| `focus_changed` | `pane` | the focus code |

  Text fields are capped at 2 KiB and stripped of control characters before
  they go out.

## Part 2: Program Status (OSC 7501)

Implement Rex's spec **rev 0.4 (2026-10-10)** as written. Pin that revision in
a code comment and check `superlogical.com/rex/docs/build/program-status.md`
before shipping. The spec:

```
OSC 7501 ; state=blocked:kind=permission:app=terraform:msg=<base64> ST
OSC 7501 ; ? ST   →   OSC 7501 ; ? : states=idle,working,done,blocked,error : kinds=permission,question,auth ST
```

### crew-term

A new `osc7501.rs` (parser plus record set) and `progstatus.rs` (lifetime rules).
`osc.rs` gains only one match arm.

- **Parsing** (deltas found on the 2026-12-06 re-read are marked *new*):
  - `key=value` pairs, separated by `:`. Whitespace around keys and values
    is trimmed. Keys are `[a-z]+`, at most 16 bytes (*new*; a longer key
    discards the report).
  - *New:* `progress=0..100`, kept only with `working`/`blocked`; anything
    else is absent (= indeterminate). `kind` counts only with `blocked`; an
    unknown `kind` or an `app` outside `[A-Za-z0-9_.+-]{1,32}` is absent,
    not a discard.
  - *New:* a malformed `id` ignores the report whole (never the root). A
    record with no `app` inherits its nearest ancestor's, resolved on read
    (`StatusSet::app_of`).
  - Values use the character set `[A-Za-z0-9_.,+/=-]`.
  - A malformed pair is skipped. Unknown keys are ignored. If a key repeats,
    the last one wins.
  - `msg`/`title` are base64 UTF-8. If they don't decode, or the decoded text
    contains C0/C1 controls, **the whole report** is discarded.
  - A missing or unknown `state` discards the report.
- **Limits** (a breach discards the report whole):
  - 4096 bytes for the sequence
  - `msg` 2732 encoded / 2048 decoded
  - `title` 256 / 192
  - `app` 32
  - `id` 128 bytes, 32 per segment, 8 levels deep
  - records capped at **256**, with the least recently updated evicted
- **Records:**
  - Keyed by `id`. No `id` means the root record.
  - Each report **replaces** its record whole.
  - `state=clear` removes that id and everything under it. A clear with no
    `id` removes everything.
  - RIS clears everything. DECSTR and alt-screen switches don't.
- **Lifetime:**
  - On OSC 133 `A` (a new prompt), or when the foreground process ends, drop
    `working` and `blocked` records.
  - `done` and `error` stay until the user focuses the pane and presses a key.
  - There is no heartbeat.
- **OSC 9;4 interplay:** 9;4 keeps feeding `progress()`. Once a pane has seen
  any 7501 report, stop letting 9;4 imply "working" for that pane, until RIS.
  The spec asks for this, because a mapped 9;4 would wipe `kind`/`msg`.
- **Feature detection:** answer `?` with the line above. Write the answer
  through the same writer the color/DSR replies use (`pty.rs` `try_read`).
  This reply is the only thing 7501 ever writes back.
- **API:**
  - `PtyTerm::status() -> &StatusSet`
  - `PtyTerm::take_status_changes() -> Vec<StatusChange>`, for events and
    notifications

### crew-app

- **`panestate::state_of`.** An explicit record wins over the heuristics:
  `blocked` → `Waiting`, `working` → `Working`, `error` → `Failed`,
  `done` → `Done`, `idle` → `Idle`.
  - When a pane has several records, the strongest wins: blocked > error >
    working > done > idle.
  - With no records, the code does exactly what it does today. This is the
    single seam, so the nav card, auto-focus (`blocked::BlockedState`) and
    the `Cmd+.` "next waiting" key all follow it with no other change.
- **Nav card.**
  - `msg` replaces the gist line when present (one line, cut to fit).
  - `kind` picks the glyph: permission `⚑`, question `?`, auth `!`.
  - `app` feeds the per-agent glyph table in `panestate::glyph_of`.
  - Bidi and invisible format characters are removed from text before drawing.
- **Notifications.**
  - Use the existing `NotifyKind::Waiting` / `AgentDone` / `Failed` path.
  - They fire on the change into `blocked` / `done` / `error`, limited to
    **one per pane per 5 s**. The spec only says SHOULD rate-limit and gives
    no number; 5 s is crew's choice.
  - The notification names the pane, so people know it came from crew.
- **New `crew status STATE [MSG] [--id ID] [--app APP] [--kind K]`.** It writes
  the escape sequence to `/dev/tty` (to `CONOUT$` on Windows), so shell scripts
  and hooks get a one-liner. It doesn't need the socket, so it also works
  through `ssh`.

### Who will emit it

As of 2026-12-06, there's no evidence that Claude Code or Codex emits OSC 7501
by themselves. Rex gets Claude Code's status from a hook it installs. So:

1. **Crew's own panes.** The argv wrapper sends **only** `done` or `error` when
   the command ends. Exit codes give that state exactly.
   - It never sends `working`. A `working` record held for the life of an
     interactive todo-run Claude pane would beat the `blocked.rs` heuristic.
     The pane would then read "working" while it sat on a permission prompt,
     and auto-focus would never fire.
   - While the command runs, the existing foreground-cmd detection and the
     heuristics keep deciding.
   - *As built (step 9):* the wrappers report under `id=crew.run`, not the
     root, so a hook's richer root record is never replaced, and that id
     raises no toast (`agent_done` already announces the end, with its
     duration). Exit 130 (Ctrl+C) reports nothing: the spec says `idle`,
     but no lifetime rule drops `idle`, so it would pin the pane. `crew pane
     send`/`keys` acknowledge `done`/`error` as a focused keypress does, or
     a script starting an agent in a finished run pane would leave it
     reading "done". The no-bash fallback of `/run` reports nothing (the
     user's shell may be fish). `crew status` exits 0/1/64, never 2, since a
     Claude Code hook's exit 2 blocks the action.
   - *Also as built:* a command started from the prompt acknowledges
     `done`/`error` too (`TermPane::command_started`), whatever typed it
     (the bar, `crew ask`, a broadcast); a record speaks over the screen,
     so a stale `done` would hide the next program's questions.
   - *Known side effect:* the wrapper's report marks the pane as having
     seen 7501, so OSC 9;4 in that pane stops implying "working" until a
     RIS. The foreground command and gist heuristics still apply.
2. **The Claude Code / Codex hooks from file 2.**
   - `UserPromptSubmit` → `working`
   - `Notification` (permission prompt) → `blocked:kind=permission`
   - `Stop` → `done`
3. **Any third-party tool that adopts the protocol** works in crew for free.

The heuristics in `blocked.rs`/`panegist.rs` stay as they are for everything
else.

## Steps

Each step is one branch: merge, no tag. That fits the one-release-a-day rule.

| # | Step | New / touched files |
|---|---|---|
| 1 | Stable `uid` on `Pane`, `pane:N` resolution, roster shows it | `paneaddr.rs` (new), `pane.rs` (over the cap, so add the field only), `askroute.rs`, `panes_roster.rs`, `ipc_cards.rs` |
| 2 | Export `CREW_PANE` / `CREW_INSTANCE` / `CREW_SOCKET` | `paneenv.rs` (new), `pane.rs::spawn_pane`, `spawn.rs` |
| 3 | `PROTOCOL_V` 2, `Failed` for unknown ops, the client treats a silent close as exit 4, and the relay allow-list | `canvas/ask.rs`, `askclient.rs`, `relay.rs`, `ipcwire.rs` (new, so `ipc_types.rs` stays under 200). The daemon still closes in silence on the ask ops (`daemon/wire.rs` `_ => None`). |
| 4 | `crew pane ls / send / keys / capture` | `panecli.rs`, `panecli_send.rs`, `panecapture.rs` (new), `askpump.rs` |
| 5 | Wrapper reports `$?`, `crew pane run` + `wait` | `runpane.rs`, `panerun.rs`, `panewait.rs` (new) |
| 6 | Event ring + `crew pane events` (done) | `paneevents.rs`, `panewatch.rs`, `panewatchcmd.rs`, `panecli_events.rs`, `canvas/events.rs` (new), one hook in `poll.rs` |
| 7 | OSC 7501 parser + records + detect reply | `crew-term/src/osc7501.rs`, `progstatus.rs` (new), `osc.rs`, `pty.rs` |
| 8 | `state_of` prefers records, nav msg/kind, notifications, `status_*` events | `panestate.rs`, `navcard.rs`, `statusnotify.rs` (new) |
| 9 | `crew status`, plus the wrappers emitting `done`/`error` (done) | `statuscli.rs`, `crew-term/src/osc7501enc.rs` (new), `panerun.rs` (the argv wrapper), `runpane.rs` (`/run` and todo-run), `panedo.rs`, `statusnotify.rs` |
| 10 | Docs: `docs/CREW.md` section "Driving panes", `crew pane --help` (done: also `events`, OSC 7501 and `crew status` in "When a program says something itself") |
| 11 | `crew pane status/focus/label/close` (done, branch `feat/pane-verbs-close-focus`): acts of `Request::Pane`, not new ops (`PaneAct::Status/Close{also}/Focus/Label{text}`, `Reply::Status{pane, records}` of `StatusCard`); close and focus are the crew's (`canvas/paneclose.rs`), label and status the canvas's (`panelabel.rs`, `panestatuscards.rs`), the request builder moved to `panecli_req.rs`. Changed from the table: `close`/`focus` need a named PANE (never `$CREW_PANE` or the focused pane), `label` takes `-p PANE TEXT` or `--clear` and refuses address-like text; `close` finds every pane before closing any and refuses a viewer with unsaved edits outright | `panecli_req.rs`, `panelabel.rs`, `panestatuscards.rs`, `canvas/paneclose.rs` (new) |
| 12 | `ls` `exit`/`tab` columns, `capture --trim/--unwrap` (done, branch `feat/pane-ls-capture-opts`): `capture` reads in place through crew-term's `buffer_text` (`modeltext.rs`, `TextRead`), so `--scrollback` no longer walks the view on the GUI thread and `dropped` is real; `--unwrap` is a `#[serde(default)]` field (an older crew ignores it), `--trim` is done by the client (blank edges too). `exit` is the newest span's code, else a `run` pane's (`PtyTerm::run_code`); `tab` is the nav's number, an unadopted pane counting in the tab on screen. Not built: refusing `send` into a password prompt (open question 1) | `crew-term/src/modeltext.rs`, `ptytext.rs` (new), `panes_roster.rs`, `panedo.rs`, `panecli_out.rs` | `CREW.md`, `panecli.rs`, `panecli_out.rs`, `main.rs` |

## Tests that must be able to fail

Each must be checked by breaking the code it guards and watching it go red,
per the `feedback-plan-tests-assert-the-wrong-thing` memory.

- **Uid stability.** Open three panes, close the **middle** one, and assert
  `resolve("pane:3")` is the pane that was third, not index 2. Mutation: derive
  the uid from the index and watch it fail.
- **Ambiguity.** Two panes labelled `tests` and `Tests`: `resolve("tests")` →
  `Ambiguous([pane:1, pane:2])`, CLI exit 3. A fixture with one match proves nothing.
- **Env.** Spawn a real pane running `printf %s "$CREW_PANE"` and read the grid.
  Asserting on the env vector we built does not count.
- **Exit codes.**
  - `crew pane run --wait -- sh -c 'exit 7'` exits **7**.
  - `exit 0` exits **0**.
  - `exit 256` exits **0** (modulo 256).
  - A command that echoes a fake `\e]133;D;0\a` and then `exit 3` exits **3**.
    It must fail if `wait` takes the first `Done` instead of the nonce-tagged one.
  - `crew pane run --wait -- zsh -i -c 'true; false; exit 5'`, with shell
    integration on, exits **5**, not the 0 or 1 of the inner commands.
- **Old-GUI fail-fast.** A fake socket that reads a line and closes: the
  client exits 4 in under 1 s. Mutation: remove the silent-close branch, and
  the test must time out.
- **Relay allow-list.** For each `Request` variant (enumerated by a
  `strum`-style list, so a new variant breaks the test until it is classified),
  assert forwarded or refused. `PaneSend` refused.
- **7501 parser.**
  - The spec's Terraform example parses to `blocked/permission/terraform` and
    the exact decoded msg.
  - A msg containing `\n` (base64 of "a\nb") is discarded whole: the record
    keeps its **previous** value, which the test sets first.
  - 257 records evict the oldest one updated, not the oldest one created.
    The test updates record 1 last.
  - `clear` with `id=build` removes `build/test` but not `buildx`.
- **Lifetime.**
  - `working` followed by 133 `A` → no record.
  - `done` followed by 133 `A` → still `done`.
- **9;4 interplay.** A pane gets 9;4 busy, then 7501 `idle`, then 9;4 busy
  again → `state_of` is `Idle`.
- **Wrapper never claims working.** In a run pane showing "Do you want to
  proceed? (y/n)", `state_of` is `Waiting`. Mutation: make the wrapper emit
  `working`, and the test must fail.
- **Seam.** The same pane fixture with blocked-looking text ("Do you want to
  proceed?") and a `working` record → `Working`. With no record → `Waiting`.
  Both halves are needed.

## Open questions

1. Should `crew pane send` refuse to type into a pane whose foreground program
   is `sudo` or a password prompt (`ECHO` off on the tty)? Recommend yes, with
   `--force`. Rex doesn't document this.
2. Should `events` include `focus_changed` and title changes by default, or
   only behind `--all` like Rex's scopes? Recommend everything except focus by
   default.
3. Spec drift: resolved 2026-12-06. Still rev 0.4 (2026-10-10); the deltas
   are folded into Part 2 above. Re-read again 2026-12-06 before step 9:
   unchanged.
4. Not read from Rex's docs: `rex resize` and the full `rex send-key` key
   names. Pick crew's own key names from `keychord.rs`.
