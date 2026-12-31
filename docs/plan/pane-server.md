# Panes that outlive the app: a pane server

Status: planned 2026-12-06. Phase 0 spike done 2026-12-16 (results below, code on the unmerged branch `spike/pane-server`); **GO given 2026-12-16**: phase 1 under way, steps 1, 2, 3 and 4a done (steps below). The user decided open questions 1, 2 and 3 on 2026-12-06. Item 5 of the Rex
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

## Phase 0 spike results (2026-12-16)

The spike code is on the unmerged branch `spike/pane-server`, commits
72cf8072 and e1e67b01:
- `vendor/alacritty_terminal` (0.26.0 with six read-only accessors)
- crew-term `modelsnap.rs`, `modelsnaptail.rs` and `modelsnapstate.rs`
- the ignored tests in `modelsnap_tests.rs`

It was measured in release builds on this Mac (arm64), with the tests run
one at a time.

**(a) Serialiser round trip: passes, on four conditions.**

The corpus had 19 streams:
- 12 synthetic: SGR (every attribute, named/indexed/direct colour,
  underline style and colour), wide and combining text, 400 lines of
  scrollback, alt screen with a saved cursor, scroll region with custom
  tabs and origin mode, G0/G1 line drawing, OSC 8 links, palette and title
  stack, soft wraps, cursor style and modes, a kitty stack left on the
  hidden alt screen, and synchronized updates.
- 7 recordings from a 100×30 pty: vim (help, vsplit, numbers), less, top,
  `ls -laG /usr/bin`, an interactive zsh, a Claude Code 2.1.348 start-up
  (slash menu, typing, Ctrl+C exit), and a Python traceback.

The harness cut each stream at about 400 offsets (about 5k cuts in all).
At each cut it snapshotted into a fresh core and compared everything:
- every cell (glyph, colours, flags, zero-width marks, underline colour,
  link) of the scrollback, the primary screen and the alt screen
- both cursors and both saved cursors (template, charsets, pending wrap)
- the modes, region, tab stops, active charset, both kitty stacks, palette,
  title and title stack, and cursor style
- crew's own 2031, 2048 and 1016 flags and its pointer shape

It then fed the rest of the stream and a probe to both cores and compared
again. The probe leaves the alt screen, restores the saved cursor, tabs,
line-feeds past the region bottom, pops kitty modes and shifts in G0. Last,
it resized both cores to 93×25 and back (reflow) and compared again.

Result: **0 differences at every cut.** Three mutations each turn the
harness red: dropping the colours from SGR, dropping the alt-screen switch,
and dropping the pending tail.

The conditions:
1. **A patched alacritty.** `Term` keeps private what a snapshot must write
   back: the inactive grid (the primary under the alt screen), the scroll
   region, tab stops, the active charset, the title stack and both kitty
   keyboard stacks. The spike vendors 0.26.0 the way `vendor/glyphon` is
   vendored and adds read-only getters, about 35 lines and no behaviour
   change. `swap_alt` is no way around this: entering alt resets the
   screen it swaps in.
2. **Carry the parser's unfinished tail.** A cut inside an escape sequence or
   a UTF-8 character failed. The parser holds those bytes without having
   applied them. A small scanner (now `Tail`) returns them, and the
   snapshot appends them; with it, mid-sequence cuts are clean.
3. **Flush a held synchronized update before a snapshot.** A cut inside
   `?2026h … ?2026l` lost the held frame. The server calls
   `Processor::stop_sync` first (which `modelsync` already does for a stale
   update), and then it is clean.
4. **What the snapshot does not carry** (each needs its own path, or is lost
   on attach):
   - OSC 133 prompt marks: prompt jumps, `/out` spans
   - placed images (kitty, sixel, iTerm)
   - OSC 7 cwd and the `evicted` counter
   - a `None` entry in the title stack after a `Some` (it comes back as `""`)
   
   Anonymous OSC 8 link ids come from a process-wide counter, so the two
   cores number them differently. That is harmless (only grouping matters),
   and the comparison normalises it. The 7501 status and 7577 resume
   records live on the server's `PtyTerm` anyway.

**(b) Echo latency: passes easily.** A byte through a raw `cat` in a pty,
3000 keystrokes, blocking reads:

| Path | p50 | p99 | max |
|---|---|---|---|
| Direct | 8 µs | 19 µs | 67 µs |
| Through a Unix socket hop (9-byte frame each way, a server thread per direction) | 16 µs | 25 µs | 108 µs |

That is about +6 µs at p99, against a budget of +2 ms.

**(c) Snapshot of 50k lines: typical passes, worst case fails.**

| Case | Size | Write | Feed into a fresh core |
|---|---|---|---|
| Typical (coloured words, about 60 columns) | 3.7 MB | 30 ms | 116 ms |
| Worst (a colour change on every cell of every full-width line) | 111 MB | 0.55 s | 3.0 s |

The worst case is as big as the output that made it, so no encoding gets
it under 20 MB. Feeding costs about 60 µs per worst-case line, against
about 2.3 µs per typical one. Choices for phase 1, **for the user**:
- **(i)** Cap the attach snapshot by bytes (about 20 MB / 150 ms) and keep
  only the newest scrollback that fits, with a "history trimmed" marker.
- **(ii)** Send the screen and the newest lines first, then stream the rest
  behind them. This needs the GUI core to accept history above what it
  already shows, which alacritty can't do.
- **(iii)** Accept a slow attach in the rare worst case.

Recommendation: (i).

**(d) Two cores, one stream: passes with the planned design.** Every reply
the parser and crew's sniffers make goes through one queue: DSR/CPR, DA,
OSC 10/11, DECRQSS, DECRQM 2031/1016, CSI 16 t, the kitty `?u` query. So:
- the server's core answers exactly what one core answers today (tested)
- the GUI's core, fed the same bytes, answers every query a second time
  unless its queue is a sink (tested; so it must be one)
- a GUI core fed a snapshot owes nothing (checked at every cut in (a))
- OSC 11 answers whichever theme was set last in the process, so the server
  calls `set_theme` for each palette a GUI pushes and keeps the last one
  with no GUI attached (tested: dark, then light)

Writers that start in the GUI must reach the pty once, through the server:
- typed and mouse input, and focus reports
- the 2031 scheme push on a theme change (two attached GUIs would each push
  it, so the server should send it when the palette changes)
- OSC 52 read answers (focus-gated, as planned)
- `crew ask` injection

In-band resize reports (2048) already go out where the pty is resized, so
the server sends them. The byte-replay fallback would re-fire OSC 52
writes, bells and notifications on every attach. It is not needed: (a)
passed.

**Verdict proposed to the user: GO for phase 1**, on two decisions:
- vendor and patch `alacritty_terminal` (a pin that has to be re-applied on
  each alacritty upgrade)
- pick (c)(i), (ii) or (iii)

**Decided 2026-12-16 (user: "yes patch alacritty_terminal", "cap it"):**
- crew vendors `alacritty_terminal` 0.26.0 with the read-only getters, as
  it vendors glyphon. Every alacritty upgrade re-applies them, and a guard
  test fails if they are missing.
- The attach snapshot is capped, choice (c)(i): only the newest scrollback
  that fits is sent, cut at whole lines. The screen, the alt screen and the
  modes are never trimmed. The trimmed line count travels on the
  `Snapshot` frame, not as a line in the grid.
- **The cap is set by the time budget, not 20 MB.** Feeding costs about
  30 ms per MB in both measured cases (3.7 MB in 116 ms, 111 MB in 3.0 s),
  so 20 MB would take about 0.6 s. 150 ms allows about 4–5 MB. Step 2 sets
  the exact figure from a measurement and asserts it on the worst-case
  stream.

### Phase 1 steps

One branch each, merged untagged.

1. **Vendor alacritty_terminal.** Only the crate and its getters, with no
   behaviour change. A guard test checks that the getters exist, and
   `cargo tree -i alacritty_terminal` resolves to `vendor/`.
2. **The serialiser and the cap.** `modelsnap*` moves from the spike into
   crew-term with its round-trip tests un-ignored on the synthetic
   streams. The pty recordings stay local, because they hold a home path
   and an account. A cap test checks that the rebuilt history is exactly
   the newest lines.
   **DONE 2026-12-20 (improve-loop round 12, unreleased).** One entry point,
   `HeadlessTerm::snapshot(cap, tail) -> Snapshot { bytes, trimmed }`
   (crew-term `modelsnap*.rs`): it flushes a held synchronized update,
   writes the state with the newest whole logical lines of the primary
   scrollback that fit, and appends `tail`. `SNAPSHOT_CAP` = 4 MiB: on this
   Mac (arm64, release) the 50k-line worst stream (101 MB of output) gives a
   4.19 MB snapshot, written in 25 ms and fed into a fresh core in 116–122 ms
   alone (145 ms with other tests running), inside the 150 ms budget; the
   typical 50k-line session (3.7 MB) is not trimmed at all. Tests: the round
   trip on the 12 synthetic streams un-ignored (40 even cuts plus sampled
   mid-sequence cuts in debug, 400 in release; the recordings via
   `SNAP_CORPUS`, ignored), five cap tests (kept rows = the newest cell for
   cell, a soft-wrapped line whole, alt up, a cap below the screens, the
   worst stream past the real cap) and the two-cores test. The timing is an
   ignored release test (`snapshot_cap_feed_time`), never a gate.
   (Its `pending_tail` scanner was replaced in step 3a: it disagreed with
   the parser and had to be handed the stream since ground.)
3. **The hosted pane and the attach stream.** Split 2026-12-25:
   - **3a. The hosted pane, no socket. DONE 2026-12-25 (improve-loop round
     16, unreleased).** crew-term `ptyhost.rs`: `HostedPane` owns a
     `PtyTerm`, reads it with or without clients, and keeps a queue per
     client (`attach`, `detach`, `take`). A client is fed `PaneEvent`s in
     order: `Snapshot{size, snap}`, `Output`, `Resized` (at its place in
     the stream, or lines wrap elsewhere) and `Exited`, once. A queue past
     `QUEUE_CAP` (8 MiB, bookkeeping counted) is dropped and the client's
     next `take` is one fresh snapshot, taken then, so a client that never
     reads costs no snapshots. `Tail` (crew-term `modelsnapscan.rs`) holds
     the unfinished sequence as the bytes go by, at most 1 MiB, by the
     rules of the parser and of crew's picture scanner. Tests run real
     `/bin/sh` panes: one client leaves, the next finds the same pid and an
     identical core.
   - **3b-i. One client on one stream. DONE 2026-12-28 (improve-loop round
     17, unreleased).** crew-term `panethread.rs`: `PaneHandle` gives a
     `HostedPane` a thread that sleeps until the pty's reader rings
     (`ptywake.rs`), so an idle pane runs no timer and an echo waits on no
     poll. `paneserve.rs` (`serve_pane`, unix) puts one client on a socket,
     and the client's writer pulls: it asks for the next batch once the last
     is written, so a stalled client's debt stays in the capped queue.
     `paneframe.rs` is the wire: `[kind u8][length u32][payload]`.
     **One stream per pane**, not one per GUI as "Wire protocol" below has
     it: a flood in one pane cannot sit in front of another's echo, and
     frames need no uid. Pane list, open and close stay JSON requests.
   - **3b-ii. `crewd` opens the door. DONE 2026-12-28 (improve-loop round
     21, unreleased; macOS and Linux).** `daemon/host.rs` is the registry,
     `daemon/hostdoor.rs` the requests: `HostOpen`, `HostList`, `HostClose`
     (one JSON line each way) and `Attach{pane, stream}`, answered
     `Attached` or `Failed`, then frames. They are a `Door` (`ipcconn.rs`):
     served on the connection's own thread, past the daemon's loop. The
     hello's `stream` is `crew_term::PANE_STREAM_V`; `PROTOCOL_V` did not
     move. `daemon/lock.rs` is the second hijack guard, a lock file beside
     the socket, taken before the endpoint is asked and held for life.
     `crew daemon run` had never run the login-shell probe, so hazard 4 was
     live for its agent sessions too; it now waits for it before binding.
     Left for step 4:
     - A hosted shell gets no `CREW_PANE` or `CREW_SOCKET`: `crew pane` dials
       the app, whose own `pane:N` is another pane. The two counters must
       become one first (phase 2 has the daemon serve `crew pane`).
     - The server knows nothing of the app's `scrollback` or palette.
     - What a client sends is not capped, keys or resizes (nor is a paste in
       the app today). The size owner is not enforced: any client's `Resize`
       applies.
     - A pane whose program ended stays listed until it is closed, and
       `crew daemon status` does not count hosted panes yet.
4. **`PtyTerm::remote()` in the GUI.** Split 2026-12-31:
   - **4a. The terminal. DONE 2026-12-31 (improve-loop round 53, unreleased;
     macOS and Linux).** crew-term `ptyremote.rs`: `PtyTerm::remote(from,
     stream, size, pid)` is a `PtyTerm` like any other, fed by an attach
     stream (`ptystep.rs`, one `PaneEvent` at a time; a local pane's reader
     queues the same events). Its core's answers to queries are dropped, since
     the server's core gave them. Keys, focus reports and resizes leave through
     the one input queue as whole frames. The core changes size at `Resized`,
     not at the call. A `Snapshot` is `TermCore::restart`: a fresh core that
     keeps the app's scrollback, cell size and run watch, and numbers its lines
     after all the old ones, so a line number the app still holds names a line
     that is gone. Dropping it detaches; what was typed last still arrives.
     `exited()` is true when the program ends and when the server goes.
     Measured (arm64, release): attaching to 10,000 coloured lines 26 ms, a key
     there and back 49 us at the median, 143 us at p99.
   - **4b. What the wire does not say yet.** Client to server: the cell size in
     pixels (the server answers `CSI 14/16 t` for an 8x16 cell and reserves a
     picture's rows by it, so the two cores part at the first picture), the
     theme (OSC 10/11 and 2031 are answered from the daemon's own) and the
     scrollback length. Server to client: the foreground process group and
     "a password is being read" (`foreground_pid` and `reads_password` say
     "none" and "no" for a hosted pane, so titles, the close guard and secure
     keyboard entry do not work there), and the exit status (a run without a
     wrapper ends with no code). A snapshot carries no OSC 7 folder, OSC 7501
     status, prompt marks or pictures, so a first attach and a catch-up lose
     them (an ssh pane its host, a run whose `D` was in the missed bytes its
     code). Resume records stay with the server,
     which holds the token.
   - **4c. The app uses it**, behind `pane_server`, off by default: open, attach
     and close through the daemon. `panefit` takes the rewrap map right after
     `resize`; for a hosted pane it exists only once `Resized` has been read, so
     asking at once gets nothing, or an earlier resize's map: take it, and move
     the unread count, after `try_read`.
     After a second `Snapshot` the command spans, find and the unread count
     hold numbers of lines that are gone, and the unread count would jump by the
     whole snapshot. `exited()` closes a pane: a server
     that went away should say so. Closing a pane must be a `HostClose`, since
     dropping it now only detaches. A catch-up also drops the selection and the
     scroll position, and a bell, clipboard copy or notification read earlier
     in the same tick.
   A size below 2 columns or above 4096 is refused by the server and never
   sent. The app no longer asks for fewer than 2 (`GridSize::floored`, round 25).
5. **Autostart and the live check.** The GUI starts `crewd` when nothing
   answers. The `verify` skill quits and relaunches crew, and the shell's
   `$$` and its screen are unchanged.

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

**Changed 2026-12-28 (step 3b-i; the user confirmed it 2026-12-31):** one
stream per PANE, frames `[kind u8][length u32][payload]` with no uid. The text
below is the first design, one stream per GUI; its hello, backpressure and size
owner still stand.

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
   - The socket is 0600 (since step 3b-ii; it had the umask's mode before)
     in a 0700 directory.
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
