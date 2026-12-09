# Panes that outlive the app: a pane server

Status: planned 2026-12-06. No code yet. The user decided open questions 1, 2 and 3 on 2026-12-06. Item 5 of the Rex
comparison. It is the largest of the five. **It starts with a spike, and a
go/no-go decision comes before phase 1.** It needs:

- `docs/plan/pane-control.md` steps 1–6: stable ids, and the `crew pane` verbs
  that become the server's first API
- `docs/plan/resume-and-agent-skill.md` part A: resume, which covers a reboot
  or a server restart

## Goal

Shells and agents keep running when the crew window is closed, the app quits,
it crashes, or it updates itself and you type `/restart`. When crew opens again
it **re-attaches** to the same panes, with their screens and scrollback as they
were. A Claude Code turn that was halfway done when you quit is still halfway
done, not lost.

Today a pane's shell is a child of the GUI process. When the GUI goes, every
pane goes with it, and only the folders come back (`/restore`).

Rex's model, from its docs:

- A **server** owns every terminal. The apps are only viewers.
- The server keeps about 64 MiB of scrollback per terminal and saves its layout
  on every change.
- After its own restart, the server brings programs back through the resume
  protocol.
- Apps on other machines attach over SSH or Tailscale.

## Correction to the first answer (2026-12-06)

In my first answer I said this would move panes "into the broker". That was
wrong. The broker (`crew --broker-plugin`) is a per-`/crew`-pane child that
dies with its pane, and it never owns PTYs.

The right home is **`crewd`** (`app/daemon/`). It is:

- already a separate resident process
- installable as a launchd user agent or a systemd user unit
  (`daemon/service.rs`, `RunAtLoad`/`KeepAlive`)
- served on its own socket (`crew-daemon[-id].sock`)
- already designed to host long-lived sessions (`daemon/session.rs`), with a
  cursor-poll protocol (`SessionPoll{after}` → `Events{lines,next,dropped}`)

Its doc comment already says sessions "MOVE here".

## What makes this hard (from the code)

`PtyTerm` (`crew-term/src/pty.rs:19`) holds everything in the GUI process:

- `core: TermCore` (the parsed grid, which the GUI reads directly for
  `cells()`, selection, find, scroll and copy)
- `master` (for resize)
- `input` (the writer thread)
- `rx` (the reader thread's channel)

The reader thread and the per-pane writer thread are in
`ptyspawn.rs`/`ptywrite.rs`. The renderer, selection, find, copy mode, image
placement and OSC side-channels all read `core` and the `take_*` drains every
tick. Moving the PTY out means either:

- **(A) Bytes over the wire, parser in both places.** The server keeps the PTY,
  a byte pipe, and its **own** `TermCore`, used for headless `capture`,
  status records and snapshots.
  - The GUI keeps its `TermCore` exactly as today, fed by bytes from the
    socket instead of the PTY reader.
  - On attach, the server sends a **snapshot**, which is its `TermCore`
    serialised as VT bytes: clear, scrollback lines, screen, cursor, modes and
    SGR. Live bytes follow.
  - This is what `rex capture --format vt` suggests Rex does.
- **(B) Grid over the wire.** The server is the only parser. The GUI receives
  cell diffs and keeps a thin mirror.
  - Every GUI feature that touches `core` (selection, find, copy mode, images,
    `command_output`) would move or need its own protocol.

**Recommendation: A.**

- `PtyTerm` changes only in where its bytes come from and go to: `rx` and
  `input` are already channel-shaped.
- Every GUI feature keeps working with no change.
- The cost is two parsers per pane (CPU is low next to rendering), plus a VT
  serialiser.

There is one real catch, the **VT serialiser**:

- It must reproduce scrollback, wide characters, combining marks, SGR including
  underline colour and hyperlinks (OSC 8), the alt screen and its saved
  primary, the scroll region, tab stops, cursor style, and modes (DECCKM,
  bracketed paste, mouse modes, kitty keyboard flags).
- Anything missed shows as a subtly wrong screen after re-attach.
- The spike measures this.

**Two parsers on one stream: who answers, who reacts.** Option A is not "no
change". Today `try_read` writes the parser's query replies (DSR, cursor
position, OSC 10/11 colours, DA) straight back into the PTY. It also raises
notify, bell, title and cwd side-channels. With two cores on one stream, the
spike must settle these:

- **Query replies come from the server's core only.** The GUI core's reply
  writer becomes a sink. Otherwise every query is answered twice, and answered
  not at all when no GUI is attached.
- **Theme-dependent answers.** OSC 10/11 and `COLORFGBG` depend on the theme.
  - The GUI pushes the current palette to the server on attach and on theme
    change.
  - With no GUI attached, the server answers from the last palette it was
    given.
- **OSC 52 clipboard reads** stay focus-gated (`clipread.rs`).
  - The server forwards the request to the client where that pane is
    focused, if any, and waits for its answer.
  - With no such client, it denies.
- **Side-channels.**
  - Notify, bell, progress, status (7501), title and cwd are raised by the
    **server**, and reach GUIs as frames.
  - The GUI core's own drains are ignored for these, so there's one
    notification, not two.
- **Foreground command and pid** (`procnames`, `foreground_pid`).
  - Sampled by the server, which owns the process tree.
  - Sent as a `Proc{cmd, pid, cwd}` frame when they change.

**Fallback for A, used only if the serialiser spike fails:** the server keeps a
ring of raw bytes since the last full reset or clear, and replays it on attach.
It is simpler and exact while the size is unchanged, but wrong after a resize
and unbounded for long sessions. Use it only with a size cap and a "history
trimmed" marker.

## Design (option A)

### Processes and lifetime

- **`crewd` owns PTYs** through a new `daemon/ptyhost.rs`: a `Registry` of
  `HostedPane{uid, label, pty: PtyTerm, clients, created_ms, resume}`.
  `PtyTerm` itself moves unchanged, because crew-term is GUI-free.
- **Autostart.** When the GUI starts with `pane_server = true`, it starts
  `crewd` if nothing answers on the daemon socket, then attaches. Most people
  then never install anything.
- **An idle autostarted server exits** about 10 s after its last pane and last
  client go, as Rex does. `crew daemon install` (already there) makes it
  permanent.
- **Quitting the GUI (Cmd+Q) detaches, it doesn't kill.**
  - That is the point of the feature, but it is a behaviour change. Show a
    one-time notice: "Panes keep running; Cmd+Shift+Q quits and closes them".
  - The setting `quit_closes_panes = false` controls it.
  - **Closing a pane** (Cmd+W, `crew pane close`) kills its process group in
    the server, as today.
- **Pane ids become the server's.** The `pane:N` uid from file 1 is allocated by
  `crewd` and persists across GUI restarts. `CREW_PANE` stays correct for the
  life of the shell.
- **Server restart** (update, crash, reboot):
  - The server saves its layout on change (file 2, part A's debounced save
    moves here).
  - On start it re-creates panes and resumes trusted programs (file 2).
  - It never re-runs anything else.

### Wire protocol

The existing daemon IPC is one JSON line per connection. Terminal traffic needs
a **long-lived stream per attached GUI**, so add a second listener on the same
socket path with a different first line:

```
→ {"op":"Attach","v":3,"client":"gui","cols":…}          (JSON hello)
← {"kind":"Attached","panes":[…uids, labels, sizes, tabs…]}
then length-prefixed binary frames both ways:
  [u8 type][u32 uid][u32 len][bytes]
  type: Output, Input, Resize{cols,rows,px}, Snapshot{seq}, Closed{code},
        Status{records}, Title, Cwd, Proc{cmd,pid}, Notify, Bell, Palette,
        ClipRead{req}/ClipReply, Exit, Ping/Pong
```

- **Backpressure.**
  - The server keeps a per-client output queue, capped at about 8 MiB per pane.
  - If a client falls behind, the server drops the queue and sends a fresh
    `Snapshot`. This is how a slow or asleep GUI catches up, instead of the
    server buffering forever.
  - This also answers the 75 GB leak lesson (`project-frame-leak`): nothing
    grows without a cap.
- **Ownership of size.** The client that has **focus** sets a pane's size, and
  `Resize` from others is ignored. (Rex makes the same choice and reports it
  as `size_changed.owner`.)
- **Several GUIs** (two windows, or later a second machine) attach to the same
  server and see the same panes.
- **Latency budget.**
  - Keystroke to echo, local, at p99 ≤ 2 ms more than today.
  - Measure it in the spike with a `crew-term` headless echo loop.
  - Use one socket write per input event, `TCP_NODELAY`-equivalent (Unix
    sockets don't need it), and no JSON in the hot path.

### What moves where

| Stays in the GUI | Moves to `crewd` | Both |
|---|---|---|
| render, selection, find, copy mode, images, scroll position, zoom, tabs/layout presentation | PTY master + child, reader/writer threads, process-group kill, `foreground_pid`, `procnames` sampling, resume records + token, status records (authoritative), the `crew pane` verbs (the CLI talks to `crewd` directly, so it works with no GUI open), event ring, session save | a `TermCore` per pane (the GUI's for drawing, the server's for capture/snapshot) |

`crew pane capture` then reads the **server's** core. That removes the
"scroll the live viewport on the GUI thread" hack from file 1.

### Platforms

- **macOS / Linux:** a Unix socket, launchd or systemd (already in
  `service.rs`).
- **Windows:** ConPTY children of a per-user background process work, but
  the daemon's Windows path is barely tested: `#[cfg(unix)]` guards appear
  across `daemon/*_tests.rs`. Ship Windows **last**, behind the setting, after
  a named-pipe stream spike. Until then Windows panes stay in-process.

### Remote (later, not in this plan's phases)

The same `Attach` stream over `ssh -W` to a remote host's daemon socket gives
Rex's "any machine feels like localhost" without opening a port. Crew's
federation relay (plaintext TCP + token) must **not** carry `Attach`. File 1 D7
already keeps the relay to `Ask`/`Broadcast`/`Panes`.

## Hazards to design around

1. **Socket hijack.** `ipc::spawn_at` reclaims a stale socket without
   checking (`daemon/mod.rs:218` warns about this). Two `crewd`s would fight
   over one path and split the panes. Keep the "refuse if one answers" check,
   and add a pid file with `flock` as a second guard.
2. **Version skew.** The GUI updates through `/restart`, but the server keeps
   running the old binary with live panes.
   - Each side checks `v` in the hello. Within one protocol version, an old
     server keeps serving.
   - If the protocol changes, the GUI offers "Restart the pane server" (which
     uses resume from file 2: agents come back, plain shells lose their
     process).
   - Alternatively, the server passes its PTY fds to the new binary
     (`SCM_RIGHTS`) and the new binary takes over: no process is lost. That
     is the better end state, and it gets its own spike in phase 4.
3. **Orphans.**
   - A pane whose program waits on you with no GUI attached for days is the
     intended behaviour, not a leak.
   - The nav shows "detached panes" and `crew pane ls` lists them.
   - `crew daemon stop --if-idle` and `--discard` are as in Rex.
4. **Shells under launchd.**
   - A launchd-started `crewd` gets launchd's minimal `PATH`.
     `feedback-broker-path-launchd` is the same bug.
   - Panes must start through the `hydrated_env()` login-shell environment,
     not the daemon's own environment.
5. **Sleep.** The `project-overnight-sleep-caffeinate` memory says Mac sleep
   kills long agent runs. That is unchanged: the server doesn't prevent sleep.
   Offer `crew daemon install --caffeinate` as an option, not a default.
6. **Security.**
   - The socket is 0600 in a 0700 directory, as today.
   - Anyone who can open it can type into every pane. That is the same trust
     model as Rex's personal server, and it's no worse than today's ask socket.
   - There is no network listener in this plan.

## Phases

| Phase | Scope | Exit criterion |
|---|---|---|
| **0. Spike** (throwaway branch) | (a) VT serialiser for `TermCore`: snapshot, then feed into a fresh core, then compare grids cell by cell across a corpus (vim, htop, claude TUI, `ls --color`, wide/combining text, alt screen, kitty keyboard mode). (b) Echo latency through a socket hop. (c) Snapshot size for 50k lines of scrollback. | Serialiser round-trips the corpus with zero cell diffs; p99 echo +≤2 ms; snapshot of 50k lines ≤ 20 MB and ≤ 150 ms; (d) with two cores on one stream, `printf '\e[6n'` gets **exactly one** reply, both with a GUI attached and with none, and OSC 11 answers the theme pushed last. **Go/no-go to the user.** If (a) fails → byte-replay fallback, or stop. |
| 1. Server owns PTYs, GUI attaches (macOS, one GUI) | `daemon/ptyhost.rs`, attach stream, `PtyTerm::remote()` constructor (rx/input from the socket), autostart, setting off by default | Every existing GUI test passes with `pane_server = true` in the harness; the `verify` skill drives a session, quits the app, relaunches, and the shell's `$$` is unchanged and its screen matches |
| 2. CLI talks to the server | `crew pane *` served by `crewd`; capture from the server's core; events from the server | `crew pane run/wait/capture` work with no GUI running |
| 3. Detach semantics + layout save in the server | Cmd+Q detaches, notice, Cmd+Shift+Q, detached-panes list, debounced save in `crewd`, resume on server start | Kill `crewd` with `-9`; relaunch; layout back, trusted agents resumed, rest as shells |
| 4. Upgrade without losing processes | fd handover (`SCM_RIGHTS`) old→new `crewd` on `/restart` | A shell's `$$` survives a version bump |
| 5. Windows | Named-pipe stream, ConPTY host | Same criteria as phase 1 on a real Windows machine (not only `cargo xwin check`) |
| 6. Default on | `pane_server = true` by default after a week of daily use with no lost panes. **Needs phase 4** (decided 2026-12-06) | user's call |

## Tests that must be able to fail

- **Serialiser round-trip.** Compare **cells** (char, fg, bg, flags, wide
  flag) and the cursor, modes and scroll region of the original against the
  rebuilt core. Comparing rendered text alone would pass with every colour
  lost.
  - Mutation: drop SGR emission and the test must fail.
  - Mutation: drop the alt-screen flag and the test must fail.
- **Detach keeps the process.** In an integration test, start a pane running
  `sleep 1000; echo` and record its pid. Drop the GUI client and attach a new
  one. The pid is the same, and the screen equals the pre-detach grid.
  Asserting "a pane exists" would pass after a respawn.
- **Backpressure.** Pause a client's reads while the pane outputs 50 MB.
  - The server's resident memory stays under its cap plus a fixed slack
    (assert on the queue length, not on a stopwatch).
  - The client then gets a `Snapshot` and ends equal to the server's grid.
- **Size owner.** With two clients, the unfocused one sends `Resize(40x10)`
  and the pane stays at the focused client's size.
- **Hijack guard.** A second `crewd` on the same path exits non-zero, and the
  first one still answers.
- **Close vs quit.**
  - `crew pane close pane:N` → process gone.
  - GUI quit with the default setting → process alive.
  - With `quit_closes_panes = true` → gone.

## Open questions (for the user)

1. **DECIDED 2026-12-06** (user: "okay"): Cmd+Q detaches once phase 3 is
   done, behind a setting that defaults to *close* until phase 6. The text
   below was the question.
   **Quit semantics.** Should Cmd+Q detach (Rex/tmux style) or close
   everything (today)? Recommend detach once phase 3 is done, behind a setting
   that defaults to *close* until phase 6.
2. **DECIDED 2026-12-06: yes** (user: "Yes"). Phase 4 must be done before
   phase 6 turns the pane server on by default. The text below was the
   question.
   **Is phase 4 (fd handover) required before default-on?** Without it, every
   crew update kills plain shells, and only agents come back through resume.
   Crew releases daily, so recommend yes.
3. **DECIDED 2026-12-06: the user has a Windows machine.** Phase 5 stays in
   scope and is checked on that machine, not only with `cargo xwin check`.
   This also lets file 1's Windows path (D9: `crew pane run` spawns argv
   directly) and a later pwsh wrapper be tested for real.
4. **Not read from Rex's docs:** the Lua API, Rex's attach protocol and
   framing (undocumented), and its snapshot format. The design above is crew's
   own and does not try to talk to Rex.
