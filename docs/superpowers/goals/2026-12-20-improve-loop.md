# Improve loop — 2026-12-20, ten unattended rounds

**Status: RUNNING** under `scripts/improve-loop.sh 10` (user, 2026-12-20: "release a new version
after every 5 iterations"). Each round is a fresh headless `/crew <lane> one` session; it merges
and pushes, never bumps, tags or releases — the harness cuts the release after every 5 counted
rounds (`SAME_DAY=1 scripts/daily-release.sh`, notes written from `git log`).

**Preflight (2026-12-20, round 1):** osascript counts processes (109); `screencapture` is DENIED
("could not create image from display"). On-screen rounds prove themselves with offscreen shots
(looked at) and in-process click tests through `build_frame()`. Provider keys present: Gemini,
DashScope (403s every model per memory), OpenRouter; no Anthropic/OpenAI key.

The "What is current" vendor sweep was NOT done in round 1 (that round ships on no vendor fact).
An AI round that touches models or request rules must do it first.

## Asked by the user

| Ask | From | Status |
|---|---|---|
| Release a new version after every 5 iterations | 2026-12-20 | IN FORCE — the harness does it; rounds never release |
| Auto-ontology: crew builds and keeps a typed knowledge graph on its own | 2026-11-30 | RUNNING — rows 1–3 done (v0.30.34); row 7 `sys:know` DONE round 1 (60ec675d, unreleased); 3b recency DONE round 5 (unreleased); next 3b validity or 5 |
| "Memory as model … don't fall behind" | 2026-11-30 | RUNNING — feeds the ontology queue below |
| Todo issue → "In review" stage | 2026-12-01 | APPROVED, design saved, no code (memory `project-todo-issue-stage-2026-12-01`) |
| Pane server (PTYs outlive the app) | 2026-12-16 | GO — phase 1 step 1 merged; step 2 (serialiser + time cap) next (`docs/plan/pane-server.md`) |
| Windows Alt keys step 5 + user's Windows check | 2026-11-25 | OPEN — needs a real Windows machine |

**CI green again on main at ef43e8f1 (round 2):** CI and Windows both pass (were red since
455c6679, 2026-12-17). A red CI job stops the loop again from here.

## Queues

### ai (from the 2026-11-27 charter, re-grepped 2026-12-20)
Shipped already (grep proved): Anthropic fallback chain (`anthropicchain.rs`), advisor, review
levels (`reviewlevel.rs`), proposed corrections (`recall/proposed.rs`), effort per route
(`provider/effort.rs`), MCP `list_changed` re-list, hook `on_failure` + prompt hook.
1. ~~`sys:know {name}`~~ DONE round 1 (60ec675d).
2. Ontology 3b: recency DONE round 5; left: validity (said-status) and type weight in the order.
3. Ontology 5: idle "dream" pass on a cheap model writing a PROPOSED graph (`proposed.rs`). L.
4. Idle compaction before the 1-hour cache expiry. M.
5. Git worktree isolation for swarm/background edits. M.
6. OS sandbox for `sys:run` (macOS `sandbox-exec`). L.
7. Sonnet 5.5 `between_tools` thinking — only behind a Models API capability read. S.

### ui (re-grepped round 3, 2026-12-20; Sonnet survey)
Struck as shipped (the 2026-11-28 #2 queue was stale): visual bell (`bellring.rs`), remote-host
badge (`panehost.rs`), Option-click cursor (`promptclick.rs`), jump to prompt (`cmdjump.rs`),
copy-on-select, paste confirm (`pastesafe.rs`), OSC 9;4 progress, OSC 22 pointer, DECSCUSR + blink,
URL hover, scroll thumb, undercurl, minimum contrast, OSC 52, kitty keyboard.
1. ~~Hide the mouse pointer while typing~~ round 3 (Ghostty, kitty, iTerm2, Terminal.app). S.
   Off switch not built (config-only knob, if anyone asks).
2. Drag after a double/triple click extends by word/line — terminal panes taken by round 4 (crew
   lane); chat/viewer panes (`gridsel`) keep the word but do not widen yet. S.
3. Bold-is-bright config (`modelcells.rs:143`; mind `clamped()`) (Alacritty, kitty). S.
4. Per-pane font zoom (iTerm2, kitty). M–L.

## Design notes

**Round 1 (ai): `sys:know {name}`.** The `Known:` line names at most three entities, once, at
task start, with two files each. Mid-task the agent meets a name (`@octocat` in a diff, `#12` in
a commit) and has no way to ask memory. Now `sys:know {"name": "#12"}` answers from the recall
graph, no model call: kind, repo, what was last said, how many turns and the newest few
(age + request), the files those turns touched, and the people/issues seen with it. A miss says
so and lists a few names memory does hold, so the agent does not retry. Memory off says off.
Tier Read, never asks. Measured by in-process calls through the session's tool surface and one
live `crew exec` probe on Gemini in a scratch clone. Rows: one tool (~60 tokens per hop); nothing
on screen beyond the usual tool row. Ahead of 3b because 3b's ranking already spreads two hops and
needs measuring, and row 4 (ruled-out flagging) is shipped (`ruled.rs`).

**Round 2 (smith lane, spent on the red CI as round 1 asked): main's CI green again.** Four
causes, all in tests, none in the code: (1) Linux has no `/bin/zsh`, which the two live
session-file tests start; they fall back to `bash --norc --noprofile -i`. (2) Windows has no
`/bin/sh` for the pane tests' `live()`; that module is unix-only, like the live one. (3) The fixtures'
folders `/Users/me/…` and `/work` are not absolute on Windows, so `find` and the OSC 7577 check refuse them, as they
should; on Windows the fixtures are `C:/…` (forward slashes, as they go into JSON unescaped). The
odd-folder test passed there for the wrong reason until now. (4) Windows checks `skillguide.md` out CRLF, so
the guide test read `done\r`; `.gitattributes` keeps it LF, as with the mail corpus. Measured by
the main push's CI and Windows jobs (CI 2 failed, Windows 9 → 0). Nothing on screen; no rows.

**Round 3 (ui): hide the pointer while typing.** The arrow sat over the text you were typing
into, on top of the cell under it. Now a key that types into crew (not a bare modifier, not a
Cmd chord, not a synthetic key) hides the pointer; a real move, a press, a wheel, leaving the
window or losing focus brings it back. Cmd-hover on links, Option-click and Shift-click keep their
pointer because a modifier never hides it. Measured by in-process flag tests (the platform call is
`set_cursor_visible`; `window` is None in tests, so not driven live). Rows: none on screen.

**Round 4 (crew): a drag after a double or triple click widens by word or line.** In a
terminal pane, a double click took the word and then dropped the drag (`selrun.rs`), so holding
the button and moving selected nothing more, and with two or more panes the dropped drag let
`card_press` pick the CARD up, so the same drag swapped panes. Now the double/triple click keeps
the drag armed on the word/line selection it made and a move only moves its far end, so the ends
snap to whole words (or lines) either way; the release copies what is selected. Non-terminal panes
keep the drag too but it is inert: the word stays and the card no longer comes up (their
`gridsel` has no word-snapping drag; a later row). Measured by
in-process tests on a real `/bin/sh` pane through `build_frame()` cells: double-press, move
two words on, release; the copied text is whole words. Rows: none on screen. (iTerm2, Alacritty,
kitty, Terminal.app.)

**Round 5 (ai): recall prefers the newer of two near-equal memories (ontology 3b, recency half).**
The block shows 4 recalled turns; recency only broke EXACT float ties. Measured on a scratch copy
of this repo's own graph (38 turns, each request asked back with itself skipped): 29/38 cleared
more than 4 turns, and in 16 the cut dropped a turn within 20% of the 4th's score that was 7+ days
newer than one kept. Now the ORDER (not the floor: admission in `score.rs` is untouched) weighs
each cleared turn by `1 + 0.25 × 0.5^(age/30 d)`, age counted from the graph's newest turn (so a
month away does not age everything at once, and tests need no clock). Corrections still lead.
Validity and type weight (the rest of 3b) are not in it. Rows: none added; the same ≤4 lines.

## Log

| Round | Lane | Merge | Title | Before → after |
|---|---|---|---|---|
| 1 | ai | 60ec675d | `sys:know`: the agent asks memory about a name (unreleased) | mid-task no way to ask the graph; Known: line ≤3 entities, 2 files each, once → on demand: kind, said-status, turn count + newest 3 requests with age, files, company, ≤1200 chars; a miss lists ≤4 names memory holds. Gate 9681 passed / 0 failed, 0 warnings; 4 mutants red (miss list, tier, dispatch arm, unseen issue); know tests green on CI (Coverage job). Live probe NOT run: Gemini key invalid ("API key not valid"), OpenRouter free tier answers empty, and the chain then falls to the `claude` CLI even with `CREW_SUBSCRIPTIONS=0` (worth a look) |
| 2 | smith (spent on red CI) | e0574c4a, ef43e8f1 | main's CI green: Linux bash fallback, Windows-absolute fixtures, LF skill guide (unreleased) | CI 2 failed, Windows 9 failed (red since 455c6679) → both green at ef43e8f1. Local gate 9681 passed / 0 failed, 0 warnings. The bash branch was forced locally on macOS (13/13 session-file tests). Windows cross-check impossible here (`ring` needs MSVC headers). A Sonnet review caught a 3rd `/work` test passing for the wrong reason on Windows (fixed, ef43e8f1). Not a smith feature: the smith queue is untouched |
| 3 | ui | c20470ad | Typing hides the pointer; the mouse brings it back (unreleased) | the arrow/I-beam stayed over the text being typed into → a typing key (not a bare modifier, not a Cmd/Ctrl chord, not synthetic, only while the pointer is over crew) hides it; a real move, press, wheel, leaving or blur shows it. Gate 9685 passed / 0 failed, 0 warnings (crew-app 5772/0 again after the review's `cursor_in` guard); 6 mutants red. Platform call (`set_cursor_visible`) NOT driven live: `window` is None in tests and screencapture is denied. A Sonnet review found no defect; its one plausible case (key typed while the pointer is over another app) is guarded, though winit's macOS source shows the hide is a cursor rect over crew's view only (`view.rs` `reset_cursor_rects`), so it could not leak. Whether the rect hides before the next move is unverified live (Alacritty's `hide_when_typing` uses the same call). Full workspace gate ran before the guard; after it, crew-app tests + workspace check + clippy |

| 4 | crew | 76a94c70 | A drag after a double/triple click widens by word or line (unreleased) | double click took the word, dropped the drag: moving selected nothing more, and with 2+ panes the drag picked the card up and swapped panes (reproduced: test red on main's code, uid 2 ≠ 1) → the drag stays armed; ends snap to whole words/lines both ways; a jitter in the word keeps the word; no card pick-up. 5 in-process tests on a real `/bin/sh` pane through `build_frame()` cells; 2 mutants red (old `drag = None`: 4/5 red; `sel_start` on the first move: 4/5 red). Gate 9691 passed / 0 failed, 0 warnings, after the last edit. A Sonnet review found no bug (added the `linkhover` guard it suggested). Chat/viewer panes: inert drag, not yet widening |

| 5 | ai | (merge sha below) | Recall shows the newer of two near-equal memories (ontology 3b, recency half) (unreleased) | recency broke only exact float ties; on a scratch copy of this repo's graph (38 turns) 29/38 requests cleared >4 turns and 16 cut a turn within 20% of the 4th that was 7+ days newer → order is score × (1 + 0.25 × 0.5^(age/30 d)), age from the newest hit; floor untouched. Same graph: 7/38 top-4 sets change (8 turns swapped), mean age shown e.g. 65 → 43 d. 4 tests; 2 mutants red (plain score order: 1/4; inverted decay: 3/4). Gate 9695 passed / 0 failed, 0 warnings. A Sonnet review found no defect (2 doc nits fixed, test margin widened 0.5% → 2%). No live probe: no model call in the path |

**Found in round 1 — checked round 5, not a bug:** `CREW_SUBSCRIPTIONS=0` gates only the
signed-in-provider rung; installed CLIs still join the relay (`discover::roster_with` →
`agents::append_installed`), as `e2e_auth.rs` asserts and CREW.md documents. Probes need a PATH
without `claude`. With an invalid/empty API provider the chain fell to the `claude`
CLI despite `CREW_SUBSCRIPTIONS=0`, and that run wrote memory into `~/.claude/projects/<scratch>`
(deleted). Probes must not use a scratch dir that the claude CLI will adopt; check the rung switch.
An old unmerged `feat/sys-know` (517253ce, 2026-11-30, prunable worktree `../crew-close`) was the
base of this round; it can be deleted once the worktree entry is pruned.

## Pending release

(Rounds since v0.30.42. The harness writes the CHANGELOG from `git log`; these paragraphs are the
house-voice draft for it.)

- Smith's memory told the agent about at most three people or issues, once, at the start of a
  task. Now the agent can ask mid-task: `sys:know {"name": "#12"}` (or a repo, `@handle`, file or
  topic) answers from the project's memory with no model call — what was last said of an issue,
  how many earlier requests touched it and the newest three, their files and who else was in
  them, in at most ~1200 characters. An unknown name says so and lists what memory does hold, so
  the agent stops guessing spellings. Read-only, never asks; one more tool line per hop.
  (Letta's memory tools, Zep's graph search.)
- (Round 2, no user-facing change; say it in one line or leave it out.) Main's CI was red on Linux
  and Windows for three days: tests started zsh, ran `/bin/sh` and used `/work` as an absolute
  folder. They now run there too, so a Windows break in resume shows up again.
- The pointer no longer sits on the text you are typing: a key that types hides it, and moving
  the mouse, a click, the wheel, leaving the window or switching apps brings it back. Bare
  modifiers and Cmd chords leave it alone, so Cmd-hover on links and Option-click still work,
  and so does a key typed while the pointer is over another app. Costs nothing when idle: one
  platform call on each change. (Ghostty's `mouse-hide-while-typing`, kitty, Terminal.app.)
- Double-click a word and keep the button down: dragging now widens the selection by whole
  words (and after a triple click, by whole lines), forwards or backwards, and the release
  copies it. Before, the drag after a double click selected nothing more, and with two or more
  panes it picked the card up and swapped panes instead. In chat and viewer panes the word stays
  selected and the card stays put; widening there comes later. Costs nothing until you click.
  (iTerm2, Alacritty, kitty, Terminal.app.)
- Smith's memory now prefers the newer of two nearly equal recollections. It shows at most four
  earlier turns before a task, and when more qualified, a three-month-old turn could crowd out
  last week's on a sliver of score. Now a newer turn gets up to a quarter more weight in the ORDER,
  halving every 30 days and counted from the newest memory, so a month away changes nothing; what
  qualifies is unchanged, and a clearly stronger old memory still leads. On this repo's own
  memory, 7 of 38 requests now see a fresher set (mean age 65 → 43 days in one). No cost: one
  multiply per recalled turn. (Generative Agents' recency term, Zep.)
