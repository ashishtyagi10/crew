# Improve loop — from 2026-12-20, unattended rounds

**Status: fourth run, `scripts/improve-loop.sh 50`, began 2026-12-30 at round 27, and goes on as `scripts/improve-loop.sh 40` from round 37.** Rounds 1–51 are released (the last five in v0.30.54). A second run, `scripts/improve-loop.sh 5`, began 2026-12-25 and stopped in round 16 (its gate ran in the background and print mode killed it; run every gate in the FOREGROUND); a third, `scripts/improve-loop.sh 10`, began 2026-12-28 at round 17; the first was `scripts/improve-loop.sh 10` (user, 2026-12-20: "release a new version
after every 5 iterations"). Each round is a fresh headless `/crew <lane> one` session; it merges
and pushes, never bumps, tags or releases — the harness cuts the release after every 5 counted
rounds (`SAME_DAY=1 scripts/daily-release.sh`, notes written from `git log`).

**Preflight (2026-12-20, round 1):** osascript counts processes (109); `screencapture` is DENIED
("could not create image from display"). On-screen rounds prove themselves with offscreen shots
(looked at) and in-process click tests through `build_frame()`. Provider keys present: Gemini,
DashScope (403s every model per memory), OpenRouter; no Anthropic/OpenAI key.

The "What is current" vendor sweep was done in round 18 (2026-12-28); the facts are in
`.claude/commands/crew.md`. An AI round that touches models or request rules re-reads them first.

## Asked by the user

| Ask | From | Status |
|---|---|---|
| Release a new version after every 5 iterations | 2026-12-20 | IN FORCE — the harness does it; rounds never release |
| Auto-ontology: crew builds and keeps a typed knowledge graph on its own | 2026-11-30 | RUNNING — rows 1–3 done (v0.30.34); row 7 `sys:know` DONE round 1 (60ec675d, unreleased); 3b recency DONE round 5 (unreleased); next 3b validity or 5 (not taken round 18: the vendor facts had dates 2 and 4 days away) |
| "Memory as model … don't fall behind" | 2026-11-30 | RUNNING — feeds the ontology queue below |
| Todo issue → "In review" stage | 2026-12-01 | DONE in code — round 6 labels (repos on no board), round 10 the Projects v2 board move; neither write driven live on real GitHub (unattended rounds make no writes): the user's first real run is the live check |
| Pane server (PTYs outlive the app) | 2026-12-16 | GO — phase 1 steps 1–2 merged (v0.30.45), 3a (the hosted pane: client queues, exact tail) round 16, 3b-i (one client on one stream) round 17; 3b-ii (`crewd` hosts them: requests, attach, lock) round 21; the user CONFIRMED one stream per pane 2026-12-31; 4a (`PtyTerm::remote`, the app's terminal over an attach stream) round 53 (d202def9); next 4b (what the wire does not say yet), then 4c (the app uses it, behind `pane_server`, off): `docs/plan/pane-server.md` |
| Windows Alt keys step 5 + user's Windows check | 2026-11-25 | OPEN — needs a real Windows machine |

**Preflight (2026-12-25, round 16):** as before: System Events answers, `screencapture` is denied.
**2026-12-28, round 20:** System Events counts processes and nothing more: window queries (-1719) and
injected mouse or key events are denied too (`AXIsProcessTrusted` false), so no round can drive the
GUI by hand here. `crew pane run/keys/send/close/capture` against an isolated `HOME` with its own `CREW_INSTANCE` does work, old build beside new (round 37).

**2026-12-30, round 27:** the same: System Events counts processes, `screencapture` is denied.

**2026-12-30 and 31, rounds 28 to 56:** the same. For the CLIs, a scripted model on localhost shows which tools each really offers and refuses: opencode takes it through `OPENCODE_CONFIG_CONTENT` (`@ai-sdk/openai-compatible`), codex (npm, in scratch) through `CODEX_HOME` with `wire_api = "responses"` (round 54). `crew pane <verb> --instance ID` (the flag after the verb) drives an old build and a new one side by side, each in its own `HOME` (round 45). So does `crew daemon run` with a seeded `watchlist.jsonl` (`"repeat":{"every":"Once"}`, `fire_ms` now): a schedule fires in seconds (round 46). For a pane with shell marks run `--shell none -- zsh`; a plain `run` leaves a shell without them (round 49).

**CI green again on main at ef43e8f1 (round 2):** CI and Windows both pass (were red since
455c6679, 2026-12-17). A red CI job stops the loop again from here.

## Queues

### ai (from the 2026-11-27 charter, re-grepped 2026-12-20)
**Found live in round 23:**
- ~~"(none)" is kept as a standing memory~~ DONE round 26. Left: `none (a one-off request)`, a word for
  nothing with a reason after it, is still kept (never seen live); `TOOLS: (none)` and an old-style
  `SKILLS: (none)` first line read as "no choice", not "none of them" (`toolchoice.rs`,
  `skillgrammar.rs`): use `saysnothing` there once what it costs is measured. S.
- ~~A free-models-per-day limit says "wait a minute"~~ DONE round 30 (`provider/daycap.rs`). Left: Gemini's, OpenAI's and
  Groq's daily limits are still retried as busy minutes; their pages do not show the refusal's body, so capture one live
  first. S.
- OpenRouter's free day is 50 requests and turns at 00:00 UTC; a `crew exec` fix costs about 10. `GET /api/v1/key` says what is
  left (`free_model_daily_requests`) and costs nothing: ask it before a live probe. Round 30 spent the UTC day 2026-12-30; round 34 left 44 of 50 for 2026-12-31.

**Found in round 46:**
- **An agent's approval question never reaches a phone.** `sessionask::ask` sends the question only when `is_present_human()`, so from a channel every `sys:run` and every MCP call that is not a read is refused
  ("no channel can ask yet"); `approval::ask_host` has no caller outside `approval.rs` (grep). The daemon's half has been there since 62777817 (2026-08-24): `Bridge` sends a question out and reads yes or no back, tested on a
  fake session only. `docs/CREW.md` now says it does not reach the phone. To do it well: one question at a time (`Route::awaiting` holds one id, so a second question overwrites the first and "yes" answers the one not read);
  a question nobody answered must lapse in the daemon too (`awaiting` is cleared only by a yes, a no or a dead session, so after the broker's 5 minutes every message is met with "I need a yes or a no"; the spend cap's
  question reaches a channel today and has this fault, read in the code); `/stop` must pass while one waits; and the command is shown whole, not cut at 160 characters. Then `!cmd` from a phone can ask too. M.
- ~~A CLI agent (`@claude`, `@codex`, `@opencode`) asked from a phone or a schedule runs its own tools with no gate of crew's~~ DONE round 54 (`remotehands.rs`). Left (S each unless said):
  **a review at the pane is not held to reading**: `handsoff`'s flags are opencode's `plan` agent, which ran a shell command (driven), and Claude's plan mode, which keeps Bash and every MCP server (its model declined; nothing shows the mode would have refused); its doc says more than was tested. `remotehands`' locks would do, but a reviewer may want `git diff` and the tests. **Take it next.**
  `CREW_SIDECAR` (the user's own program for swarm workers) starts for a phone too, with no look at who asked (`swarmconf.rs`, review, read). A locked CLI goes through the skill decider, one model call more a message (read), and a turn that edits took 2 to 3 `claude -p` runs where its own hands took 1 (driven).
  opencode's `grep` finds a line in a `.env` that its `read` refuses (driven), and Claude's Read opens one (driven); crew's own `sys:read_file` was not looked at. An MCP server codex was told to approve by itself may still answer (not driven; `--ignore-user-config` would close it and lose the user's provider).
  opencode given an agent name it does not know starts its default one, hands on (driven): a version that ignores `OPENCODE_CONFIG_CONTENT` would not be locked; 1.19 is. codex's sandbox was driven on macOS only. A manifest's agent never starts for a phone or a schedule: a word in the user's own manifest could allow it, if anyone asks.
- ~~A phone or a schedule may write `.crew/check` and `hooks.json`, which crew then runs~~ DONE round 50 (`trustpath.rs`), with the other files of the kind. Left, known when it was built: a check the user declared still
  runs the code a remote task wrote (`build.rs`, a test, a `Makefile` target): run a remote task's check inside `sandbox-exec`, no network, writes in the project only (`sysfence.rs` has the profile). M. The same for a language server: one write to a `.rs` file starts rust-analyzer, which runs `build.rs` (review; the start is read in the code, what it runs from memory), and a remote `lsp:` call starts it too. S.
  A script the user's own `hooks.json` calls may be edited by a remote task (review, read). S. A link two levels down (`~/.config/fish/config.fish` into a dotfiles folder) is not followed back: only its own name is refused (`linked_to`). S.
  Crew's own git calls but `sys:git` (`sysgrepfiles.rs`, `checkpoint.rs`, …) run without `-c core.fsmonitor=false -c safe.bareRepository=explicit`, the backstop for any way into a git config not named here. S. A file already executable outside home
  (`/opt/homebrew/bin/x`) may be replaced by a remote task that has read it (read, not driven). S.
- A picture whose alt text holds a `]`, or `![alt][ref]`, is still a shell line (review). S.
- `#note` from a phone is kept for every later task and `/logout <name>` signs out, neither asks (read). S.

**Found in round 18:**
- ~~A first question on an API key alone gets no answer~~ and ~~`crew exec` exits 0 on `[error] …`~~
  DONE round 19.
- **The user's Gemini key is refused** (HTTP 400 "Please pass a val…", 2026-12-28): Gemini cannot be
  probed until it is replaced. ~~OpenRouter's free router model replied empty~~ DONE round 22.
- A model that cannot stop thinking (OpenRouter's `mandatory`: GLM 5.3, Flint, and paid ones a user may
  pick) still gets 128 tokens for a route and can come back empty (Flint did, live). Give the retry
  after its 400 `effort: low` and more room; needs a model that is not throttled to measure. S.
- ~~An empty reply cut by its own ceiling counts as an answer~~ DONE round 34 (`provider/cutrung.rs`). ~~When EVERY model
  is cut, the turn still ends clean on the marker~~ DONE round 38. Left:
  ~~a swarm whose closing answer is none gives `crew exec` the last worker's reply on stdout~~ DONE round 42, a fan too. Left from it:
  a swarm sent back by its judge (NOT MET) ends on the revision's own card, so `crew exec` prints what closed the gap and not the first pass's answer, exit 0
  (review, read in the code; older; whether a real model repeats the rest is not measured). S. A re-plan that worked still counts its failed task as lost
  (`outcome.failed`), so with no closing answer either the run is exit 1, and the replacements go by `task 3` since the graph they joined is the scheduler's own copy (names driven, the rest read). S.
  After a re-plan the finished worker's task ran a second time under a new number (driven, `2 B 200`: the stub gives the same plan again, a real planner may not). A refused closing call is asked 8 times, a cut one 4
  (driven, over the whole chain). S. A swarm stopped by `/stop` or the spend cap is exit 1, but stdout still holds one worker's part (review, read). S.
  One timeout covers a whole walk (router 12 s, one-shots 30 s): a cut model with a stalled one below it now ends as "timed out"
  and its cost is not counted (review, read in the code). S.
  Cost still lost in two corners (review, read in the code): a cut model with no list price above one whose host gave a figure (a test pins it),
  and a cut model above one that types words and then dies (an error carries no usage). S. A host that does not stream tool calls and calls that
  `length` is no longer asked unstreamed (never seen). Not tested: what is shown on the OpenAI wire after a cut, and the summed COST when all are cut.
- **DashScope's head and cheap model move by 2027-02-01** (both retire 2027-03-01): a new key pays
  three refusals before each answer, routing included. Needs a DashScope account that answers, to
  time `qwen3.8-flash` (cheap) and `qwen4-max` / `qwen3.8-max` (head). S.
- **Drop `gpt-4.1` from the OpenAI chain by 2027-01-14.** S.
- Catalog + price rows for `gemini-4-carbon`/`-neon`/`-hydrogen`, `gemini-helium`, `gpt-6.2-sol`,
  `gpt-6.1-terra`, `gpt-6.3-astra` (prices in `crew.md`); `pricing.rs` is at 190 lines, split it
  first. GPT-6.1+ tools need the Responses API wire: L.
- Not swept in round 18: the other tools' changelogs (Claude Code, Codex, Cursor, …).

Shipped already (grep proved): Anthropic fallback chain (`anthropicchain.rs`), advisor, review
levels (`reviewlevel.rs`), proposed corrections (`recall/proposed.rs`), effort per route
(`provider/effort.rs`), MCP `list_changed` re-list, hook `on_failure` + prompt hook.
1. ~~`sys:know {name}`~~ DONE round 1 (60ec675d).
2. Ontology 3b: recency DONE round 5; left: validity (said-status) and type weight in the order — DEFERRED round 9: no project's graph has an issue/repo node yet, so neither is measurable.
3. Ontology 5: idle "dream" pass on a cheap model writing a PROPOSED graph (`proposed.rs`). L.
4. Idle compaction before the cache expiry — premise wrong: crew sends the 5-minute TTL (`anthropiccache.rs`); only worth it with a 1-hour TTL, which needs the vendor sweep. M.
5. Git worktree isolation for swarm/background edits. L (re-sized round 13: the cwd is process-global; a per-task root must reach syswrite, sysfence, sysrun and every hop spawn, then merge back). Round 13 shipped the cheap half: a stale read no longer clobbers.
6. ~~OS sandbox for `sys:run`~~ DONE round 9 (workspace mode, macOS).
7. Sonnet 5.5 `between_tools` thinking — only behind a Models API capability read. S.

### smith
1. ~~Todo issue on a Projects v2 board~~ DONE round 10.
2. ~~Changed-under-you note on `sys:edit`~~ round 14.
3. Opening diet, what is left of it (round 51, read): the plate stands alone, the snapshot hint is said once a session; the opening line and the offer to resume are still two rows (`stdio.rs` `hello`). S, little to gain.
4. Second-opinion review after a file-changing turn: run `reviewrun` (quick level) on the turn's diff, ≤3 findings under the receipt. L; needs a live model to measure.
5. Honest outcome for an unexecuted trailing call (`Usage::not_run` counts it; nothing says "not fixed"). M.
6. Debug route (one agent, real budget, for a failing test). M; needs a live probe.
7. ~~A turn the provider cut short after tool calls ends clean~~ `crew exec` round 23, the pane's receipt round 27.
   Left (review, round 23, read in the code): when the LAST WORD a spent tool budget asks for fails
   (`native.rs`, `text.rs`: `lastword::ask` is `None`), the reply is the text before the calls plus the
   budget note, the same note a good last word gets: still exit 0, still a plain receipt. The harness must
   mark it. S. DONE round 31. Also left (review, round 27, read in the code): `/goal`'s judge says "not met"
   in a card of its own after a round whose model died, which clears the failure for both readers
   (`constructs.rs`), S; a fan whose every agent failed after an edit still heads a plain receipt
   (`fan.rs`: all its cards are `SUB`; whether a fan's CLI agent leaves edits there is unchecked), S. And mid-chain, a repair re-ask that works replaces the cut reply and clears
   the failure. S.
   ~~A message to the DAEMON that starts with `!` runs in a shell with no approval question~~ and ~~a message that starts with a picture is taken for a shell command~~ DONE round 46.
   `crew exec` with a one-line `#…` prompt from a pipe keeps a note for every later task, and `/logout <name>` removes a sign-in, both without `--yes` (as `!` did). S.
   ~~`crew exec` never sees smith's end-of-task words~~ DONE round 35. ~~a check that still FAILS after the
   repair pass exits 0~~ DONE round 39 (exit 4). ~~`crew exec /help` never ends~~ DONE round 43. Left: a prompt whose first word is a
   path (`/Users/me/x.rs is wrong`) is taken for a command, in the pane too: "unknown construct" (driven, round 43; a command never holds a second `/`). S. ~~The receipt goes out before the repair pass,
   so files only the pass touched are named nowhere~~ and ~~the verdict after a repair pass is not written to the recall graph~~ DONE round 47. Left by it: the files a pass had to touch are not
   cross-linked in the graph with the task's (`record_changes` runs before the check), though "changing A breaks B" is the thing worth keeping. S. Two tasks that break the check at once: only one gets a pass, and nothing says so (`Session::repairing` is shared), and a receipt holds the other
   task's writes, as every receipt does (review, read). S. The second verdict drops the `(from AGENTS.md)` the first one has (review, read). S. ~~"one pass was not enough" of a check that did not finish~~ and ~~a check that did not finish still starts a repair pass~~ DONE round 51. Left by it (read, not driven):
   a check slower than its limit is waited out in full after EVERY task: after two in a row that never finished, say so and stop running it for the session, S. A hang the task itself caused is told, not repaired; a check seen to finish well inside the limit earlier in the session would be the evidence for a pass, S.
   The check shares its 120 s with `sys:run` (`CREW_SYS_TIMEOUT_MS`), and crew's own gate takes longer than that, S. With a check declared the advisor before "done" is skipped (`advise::check_after`), so one that does not finish leaves neither, S.
   The turn's proof calls an agent's killed `sys:run` "failing" (`chatproof.rs`), S. A pipe held open by something left behind loses the other stream's words too (`sysrun.rs`), S. A repair pass that errors before it does anything still runs the check a second time, up to 120 s (review, read). S. ~~A check still running when the 10 s grace after `--timeout` ends is left behind when the broker is killed~~ DONE round 55 (driven). Left: `exec --yes --timeout 5 '!sleep 60'` (review, read, round 43): a `!cmd` runs on a thread with no task,
   so no stop reaches it, in the pane either. S. What is typed while the check runs waits for its end, up to 120 s, in the pane's queue, and Esc, which now ends the check, drops that queue (`interrupt` calls `drop_queue`; read in the code). Letting it through starts a task that edits the tree the check is judging;
   a way: past a time, a waiting message ends the check, which says it was put off and runs after the next task that changes files. That is also what a longer limit for the check needs first. M. An MCP call still ends only at its own limit after a stop (`pending.rs`). S. A stop kills `sh` outright before its group gets a TERM, so a script's own trap never runs, and a process that left the group lives on (`sysrun.rs`; review, read). S.
   A test run asked for in the same reply as an edit, and never started because the stop came during the edit (`not run — stopped`) or while its approval waited, is called "failing" in the receipt (`chatproof.rs`; review, read, round 55). S.
   Found in round 31: when the last word of a CLI agent (`claude`, `codex`) fails, the card gives the CLI's own words alone and
   not that the budget was spent (`hopreply.rs`, `tally.said`; read in the code). S. A swarm worker with no last word loses the text it
   had written, as any failed worker does; its reason alone reaches the closing answer. S.
   The test `crew_hook_is_a_quiet_cli_word_not_a_gui_launch` reads the REAL stdin to its end: a gate started with a stdin nobody closes hangs for good (round 47, 10 min lost). Run gates with `</dev/null` until it has a seam. S.
8. "Find out why and fix it" was answered with what now works, no cause and no file (1 live run on the
   free model). Measure more runs before touching the prompt. S.

### ui (re-grepped round 3, 2026-12-20; Sonnet survey)
Struck as shipped (the 2026-11-28 #2 queue was stale): visual bell (`bellring.rs`), remote-host
badge (`panehost.rs`), Option-click cursor (`promptclick.rs`), jump to prompt (`cmdjump.rs`),
copy-on-select, paste confirm (`pastesafe.rs`), OSC 9;4 progress, OSC 22 pointer, DECSCUSR + blink,
URL hover, scroll thumb, undercurl, minimum contrast, OSC 52, kitty keyboard.
1. ~~Hide the mouse pointer while typing~~ round 3 (Ghostty, kitty, iTerm2, Terminal.app). S.
   Off switch not built (config-only knob, if anyone asks).
2. ~~Drag after a double/triple click extends by word/line~~ terminals round 4, every other pane
   round 7. The inbox triple click that took the wrong card: round 32.
3. ~~Secure-input badge on the pane (Ghostty)~~ round 11 (a word, `secure`). Off switch not built (if anyone asks). S.
4. ~~Bold-is-bright config~~ round 15 (`bold_is_bright`, Settings → CANVAS).
5. ~~Per-pane font zoom~~ already shipped for terminals (`/font pane <n>`, `panefont.rs`; found round 20). Left: other pane kinds, and it is not kept across a restart. M.
6. ~~Drag-select past the edge scrolls~~ round 20 (terminals). ~~A smith transcript~~ DONE round 48 (`chatsel.rs`, `chatselend.rs`). ~~Documents being read~~ DONE round 56 (`viewpane/readsel.rs`, `panesel.rs`). Left: Far, todo and the inbox (its mail is the one that matters) select by SCREEN cell (`gridsel::CellSel`), so a drag there cannot scroll until the anchor is a content line. M.
   Left by round 56 (S each; review, read in the code): a side-by-side diff copies both columns, numbers and all: take the side the press was on; a fenced block in a rendered document copies a tab as spaces, and `/invisibles`' marks as drawn (`srcmap::remap` gives them no byte);
   an indented word too long for the pane loses its indent in a plain file, on screen too (`plainrung.rs`, `pieces.remove(0)`); a selection begun inside a tab's columns copies the rest of it as spaces; an open search hides the document's last line, which can then be neither read nor selected (`clamp_scroll`; older);
   blame or the first diagnostics landing move the text sideways and drop a selection, one being dragged too; a double click on a line number, held and dragged, still selects cells;
   a reload that changes only lines between the two ends keeps the selection, and copies them as they now read; blanks at a line's end are not copied, so a diff's blank context line loses its space.
   Left (round 48; S each): a selection let go on a line that redraws itself (a running tool, a thought's seconds) goes dark when its words change: it was copied, and Cmd+C then copies the screen; an end in a line's indent or on a blank line is held by its place only;
   ~~every line copied from a chat but the first keeps the one-column margin~~ DONE round 52, with the pane's line breaks (`chatlay.rs`); the white words of a sender or `rust` tag are pale on the wash on light pages (older); a Shift+drag begun in the composer over a transcript mark loses its first move;
   a beat past the edge lays the transcript out three times (5.6 ms a tick on average with 200 cards, debug), and goes on at the top; `sel_end` is a third copy of the window arithmetic (`chatfold::line_index_at`); a selection begun with chat find or a popup open is still made of cells;
   `inside_the_transcript_a_held_drag_scrolls_nothing` guards the header's edge only.
   Also left (review, round 20): the wheel or output between the press and the FIRST move still anchors
   on whatever sits at the pressed cell by then (older); a drag whose release was lost scrolls again when focus
   returns; a press on the bottom rule pulled further down selects in a scrolled-back pane; the real
   wheel + glide path under a held drag has no test. S each.
   Left by round 52 (S each): a thought opened and a tool's output copy as drawn (their indents, their wraps: `chatthoughtview.rs` wraps to strings, `Lay` would have to ride them); Far, the inbox, and a chat with find or a popup open copy cells;
   a line break the author made inside a list item or a footnote keeps the hanging indent (`md/layout.rs`, right for a list, wrong for a footnote); a card's header copies as `▍▐ planner ▌`; a double click on a word cut over two rows takes the part on its row (a long path or URL is what is hit), as Cmd+click does not.
7. ~~Shift+click extends the selection~~ terminals round 28, every pane made of screen cells round 32.
   ~~A document being edited drops the selection on a Shift+click~~ DONE round 40, with drag, double and triple click (it had none).
   Left (round 40): a drag past the edge of a document WINDOW does not scroll it (a pane's does; `docwin/mouse.rs` has no tick; the wheel works), S.
   A Shift+click after a double click goes by cells, not words, S. The selection is lit in a hidden marker's place only once the button is up, by design.
   Left (round 32): a finished selection (not a smith transcript's, since round 48) stays lit on its CELLS when a fold or
   a keyboard scroll moves the text (older; `gridmark::Witness` can tell, and what is lit is still what is copied);
   identical rows one after another can fool the witness; Ctrl+C clears the selection and leaves the mark, so the next
   Shift+click still runs from the old click; a plain press builds the pane's cells once more (a chat's build ticks its readouts). S each.
   Also left (round 28): a plain click a mouse program took leaves crew's older mark, so a Shift+click
   there runs from the last SHIFT+click; ~~Option+drag up and to the right copies a block one column short at each
   end~~ DONE round 41 (down and to the left too, and copy mode's block). Left (review, round 41, traced, not run): a full scrollback that drops the top line
   of a block dragged up-right or down-left leaves it on the wrong columns (`rotate`/`grid_clamp` set a column and keep the side), S; a block that starts on the
   second cell of a wide character copies it and does not light it (`modelcells.rs`), S; a Shift+click that slips one cell is a Shift+drag and replaces the selection it meant to extend.
   S each. The double-click tests (`shiftclick`, `selwiden`, `gridwidenapp`) need two clicks inside the real 400 ms:
   a stalled CI machine would turn them red.
8. ~~The test suite overwrites the user's clipboard~~ round 24 (`sysclip.rs`).
9. ~~`/copy out` and `/out` say "nothing has run in this pane yet" while the pane has not scrolled~~ DONE round 36 (every consumer of
   a span was wrong, not only those two). Left, S each unless said: a shell WITHOUT marks (bash, fish 3, ssh, PowerShell) still loses what a command
   printed before the once-a-second poll saw it, and `/out` then shows the command before it: keep the cursor's line of the last
   idle poll and start there. A new pane WIDTH rewraps the text, so a span's lines can be other lines and `/out` and `??` quote them with no notice
   (Cmd+Shift+C refuses): give a span the marks' epoch, M. `/out` skips a command faster than the poll; Cmd+Shift+C does
   not: `/out` could walk the marks. A failed command that printed nothing gives `??` the screen's tail as "its output".
   A command typed ahead, started before the poll saw the one before it end, starts at the cursor (`cmd` is still set). An unread
   count and the gist use `lines_seen` and stand still until a pane scrolls (read, not driven).
   `/dump` and the whole-scrollback copy still page the terminal cell by cell on the window's thread: 9.3 s for 10 000 lines in a DEBUG build; `output_text` reads rows in place.
10. Ctrl+C on a selection clears it even when the clipboard refused the copy; copy mode's `y` keeps it. S.
11. ~~A transcript you scrolled back in slides away while smith writes~~ DONE round 44 (found then, by reading; `chathold.rs`). Left (review, read in the code; S each): a stream that ends
   while you stand one or two lines over the bottom gives its two tail rows back, so the live bottom is drawn and `scroll` is still 1 or 2: the pill stays and the next
   long reply is not followed until one more scroll down (Ctrl+O and a taller pane can do the same). Cards alike in name and stamp are told apart by where they stood, which the
   500-card fold shifts. A new pane WIDTH rewraps the card being read, and the hold counts its lines, so the text moves as far as the wrapping above it changed. A finished
   selection stays on its text (round 48).

### crew (terminal)
1. ~~Pane server 3b-ii~~ DONE round 21, ~~4a~~ DONE round 53. Next (user's ask, waits on nobody): 4b, the frames for cell size, theme, scrollback, foreground program, password read and
   exit status; then 4c, the app opens its shells there behind `pane_server`, off. Both spelled out in `docs/plan/pane-server.md`. M each.
2. ~~A pane 1 column wide panics on a wide character~~ DONE round 25 (it also hung).
5. ~~Narrowing a pane whose screen is not full scrolls its text into the history~~ DONE round 29. Left:
   ~~a TALLER pane still pulls history down over blank rows~~ DONE round 37. Left of it: a pane cut down to its prompt's row
   and then made taller is a full screen, so cleared lines still come down (Ctrl+L, more output than the short pane holds, close the pane below;
   the grid would have to remember the blank rows the shrink took), S. A command half typed when its
   pane narrows is drawn twice by zsh and bash alike (the shell redraws from where its own layout says the
   prompt began); the shells with crew's marks could have the prompt wiped before the resize, M. ~~A picture
   does not move with its text when the width changes~~ DONE round 49, with the shell's marks, the command spans and find's match. Left by it: a full reset (RIS) on the alternate screen does not count the history it
   empties (review, read), S; while a full-screen program is up a narrowed pane holds its shell's history over the cap (by as much as the rewrap made), S; a hosted pane (`crewd`) keeps the last map, some 160 KB, since nobody takes it, S;
   copy mode still ends on a resize. A cursor in the middle of a wrapped line that already
   goes on in the next row stays a row short when the pane narrows (upstream's `shrink_columns` clamps it where it hands the
   row's tail on; seen in a core test, exempted in `reflowfuzz_tests.rs`). S. Widening a full screen whose
   cursor is on the top row, in a line that starts in the history, leaves the cursor on the row under its character
   (`resize.rs`; pulling the line down needs a row to give up); and a top row that starts with a wide character can
   bring its line down one column too early. Both traced by the reviewer, not run. S.

4. A daemon under test still builds Telegram and voice from the environment and reads the real ledger
   (round 21 moved the watchlist only). S.
3. A test that reads stdin hangs the suite when stdin is open: `askclient_tests`
   `crew_hook_is_a_quiet_cli_word…` cost round 19 ten minutes. Run gates with `</dev/null`; the
   fix is a hook that takes its input as an argument in tests. S.

7. **Bash panes get prompt marks, as zsh panes do** (from the 2026-11-27 charter, "bash/fish next"). Without them a bash pane has no
   exact copy-last-output, no exit marks, no jump to prompt, no mode reset. PARKED round 41, **the user is to say yes first**: Claude Code's auto mode denied the
   command that edited the script and tried it on real rc files ("Undermining Oversight", no detail; the script chains on the user's DEBUG trap, which may be what it saw). Do not retry it
   in another shape. An unfinished draft, never run, not in the tree: `target/improve-loop/drafts/bash-shell-integration.bashrc` (known fault: `$nl$nl_crew_si_ab` reads
   one variable name; it needs `${nl}`; and a DEBUG trap has to be set at top level, not in a function). Measured on bash 3.2, 5.0 and 5.3 (the last two built from GNU source in scratch):
   a login bash ignores `--rcfile`, Apple's 3.2 ignores `--posix` + `ENV`, so `-l` must be swapped for `--rcfile <crew's>` that reads the login files itself; in 5.1+
   each element of a `PROMPT_COMMAND` array gets the command's own `$?` and `PIPESTATUS`, so one hook as the LAST element disturbs nothing; in a string a function before
   the user's flattens `PIPESTATUS`; `PS0` (4.4+) prints C once per command line and sets a flag with no fork; 3.2 has only the DEBUG trap, which rewrites `$_` unless it is put back. M.
8. ~~Unicode mode 2027~~ DONE round 45. Left, all read in the code or not run: `/find`'s wash and the link finder read a widened emoji's second column as a blank (`gridrows.rs`: `⚠x` does not match `⚠️x`), S. Hidden text (SGR 8) on a two-column
   character paints one column of its background, `漢` too (`modelcells.rs`), S. A flag stays two cells with the mode on (the columns agree). `⌚` with the text selector (U+FE0E) stays two columns where ratatui counts one, S. DECSTR does not
   turn the mode off (the parser never passes it on), S. A shell that sets 2027 for itself loses it at the next prompt: none known, fish is not on this Mac. `1️⃣` in a shell or the chat is drawn small, in its one column, unless a blank follows.
6. ~~xterm's modifyOtherKeys (vim, tmux, emacs)~~ DONE round 33. Left: tmux and emacs are not on this Mac, so neither was driven, S.
   A program killed on the alternate screen in a shell without prompt marks (bash, fish, ssh) leaves its level on, as it leaves its kitty
   flags and that screen (`reset` clears it): Ctrl+C then types `27;5;99~` where it used to be a real one, S. With kitty flags 2 and up, off a
   Mac, Ctrl+Alt+Shift+A is still taken for AltGr (`kittyreport.rs`; `keykitty::is_altgr` is the rule to share), S.
   `CSI > 4 n` (off) and `CSI > m` (all off) are ignored, and so is `CSI > 4 ; 1 f` (the `CSI u` form). S.

## Design notes

(Notes of released rounds are under "Archive", at the bottom.)

**Round 52 (ui 6, "every line copied from a chat but the first keeps the one-column margin", and what was found beside it): what you copy from a chat is its text, not its layout.** Copying takes the rows as laid out. So a paragraph
pastes with a line break wherever the pane wrapped it, a long command from a code block pastes as two lines with a `↪` between them, and every line but the first is one column in (two in code; a `│` in a thread). A terminal joins its own wrapped lines.
Now a wrapped row knows it is one (`chatlay.rs`: the blanks the wrap took out travel on the first cell of the row's text), and the copy joins it to the row above; the margin, a code field's padding, a wrapped row's indent and the `↪` are neither lit nor copied; a fence's label row and closing row and a heading's rule are no lines at all. A line break the author wrote stays.
A triple click takes the whole wrapped line, as in a terminal. Not in it: viewers and documents, tool output, thoughts, and a selection made of cells (find or a popup open).
Measured: a fixture reply (paragraph, list, quote, indented and over-long code), selected whole: lines of the clipboard that are not lines of the source, before → after; a shot of the wash. Rows on screen: none. Cut line: three red gates, then the margin alone.

**Round 53 (crew 1, the user's ask: pane server, step 4a): a terminal in the app can be a view of one the daemon hosts.** The user confirmed one stream per pane on 2026-12-31. `PtyTerm::remote` (crew-term, unix) is a `PtyTerm` whose bytes come from an attach stream:
keys, focus reports and resizes leave as whole frames through the one input queue; the core resizes where the stream says `Resized`, not when asked; a `Snapshot` is a fresh core that keeps the app's settings (scrollback, cell size, run watch) and goes on counting lines, so what the app holds in old line numbers reads as scrolled away, never as other text;
the server's core answers the program, so this one's answers are dropped; dropping it leaves the program running. What the user sees: nothing yet. No `pane_server` knob until the app uses it (4c), as in 3a and 3b.
Measured: the two cores level after output, a resize and a queue overrun; `ESC[6n` answered once; what an attach costs with a full scrollback; a key's way there and back. Rows on screen: none. Cut line: three red gates, then nothing merges.

**Round 54 (ai, "found in round 46": a CLI agent asked from a phone or a schedule has no gate): it is started with the tools that read, and edits through crew's.** `sys:run` is refused to a phone, but `@claude run make test` ran it: crew starts `claude`, `codex` and `opencode` with their own hands and never looked at who asked.
The flags a review uses do not do it (measured: opencode's `plan` agent ran a shell command; Claude's plan mode keeps Bash and MCP). So for anyone but the pane: Claude Code with Read, Grep, Glob and no MCP; codex in its read-only sandbox without saved rules; opencode with an agent of crew's own that denies all but reading, under a name nobody can know beforehand.
Crew's own tools, hidden from a CLI that has its own (`ownhands`), are offered to it then, so "fix this" still works, through the gate, `trustpath` and the ledger. A manifest's own command is not started at all. `opencode.json` and `.opencode/` join the files a remote task may not write.
Measured: the real broker and the real CLIs, main and this build, as pane, channel and trigger: what ran, what was written, what was said. Rows on screen: none. Cut line: three red gates, then the locks alone, without the edits.

**Round 55 (smith 7, taken with what a reading of it turned up): a stop ends the command that is running, not only the turn around it.** Esc sends `/stop`, and the task's flag is seen by model calls, approvals and CLI agents. A shell command never looked at it (`sysrun.rs`): the project's own check, the check after a repair pass and an agent's `sys:run`
all ran on to their limit, 120 s, with the pane busy and nothing said. Driven on main with a limit of 25 s: 24.6 s from `/stop` to the end of the task in all three, then `did not finish` with advice to raise the limit.
Now the runner is handed the flag, looks at it every 20 ms, and kills the command's whole process group as the limit does. The check says `stopped`, on one line: no verdict, nothing in the graph, no pass. A command not yet started when the stop comes is not started.
Not in it: `!cmd` (a thread of its own, no task, no flag), and what is typed while a check runs, which waits for its end (its own row: a task let through would edit the tree the check is judging).
Measured: the real broker on a stub, three cases, main and this build: seconds from the stop to the end, whether the process is alive, what is said. Rows on screen: the verdict's three go to one. Cut line: three red gates, then the check alone.
Taken over row 3 (little left in it) and row 5 (needs a live model to measure).

**Round 56 (ui 6, its open half: a viewer selects by screen cell): in a document you are reading, a selection is on its text, and a drag goes past the edge.** A file, a `/diff`, `/about`, a `??` answer: a drag there stops at the pane's edge, a wheel tick drops what was selected, and a key that scrolls leaves the wash on the same CELLS, over other words, which Cmd+C then copies.
Copied code carries its line numbers, and a line the pane wrapped comes as two with a `↪`. Now each end is a line of the laid document and a column (as round 48 did for a transcript): a drag past the edge scrolls, the wheel and the keys leave it on its words, Shift+click carries it from off screen; it lapses when the document is laid out some other way (width, `s`, `v`, blame, a reload with more or fewer lines or another first or last line; a change between the two is copied as it now reads).
The gutters (numbers, blame, diagnostics) and the wrap marks are neither lit nor copied, a wrapped line is one line, a tab is a tab. Rendered markdown copies as it reads, as in a chat; a diff keeps its signs. A double click ON a number or a blame label still takes that. Not in it: the side-by-side diff's two columns (copied as drawn), Far, todo, the inbox.
Measured: a 200-line file in a pane, dragged past the last row: lines selected; clipboard lines that are lines of the file, main and this build; a shot of the wash. Rows on screen: none. Cut line: three red gates, then the anchoring and the scroll alone, copied as drawn.

## Log

| Round | Lane | Merge | Title | Before → after |
|---|---|---|---|---|
| 52 | ui | 8392de49 | what you copy from a chat is its text, not the pane's layout of it (unreleased) | in process, a reply with a paragraph, a list, an indented command too long for the pane and a quote, 50 columns, selected whole, main → this build: 13 lines with words on them, none a line of the source (a break at every wrap, a `↪` in the command, `▐ sh ▌`, a column of margin) → 7, four of them the source's to the byte, three differing in their mark only (`•` for `-`, `▎` for `>`). The command pastes as one line, its indent and tabs kept. A block dragged from its label to its closing row ends without a line break, so a shell waits. 17 new tests, 26 mutants, all red in the end (7 survived the first tests: 4 needed a test, 3 were needless code and went). A Sonnet review found tabs lost at the head of a code line (new, Go and Makefiles), an accent at the head of a wrapped row lost, blank lines from the block's own rows, a heading's badge and rule copied: all fixed; the older ones queued. The advisor found that a caret on a closing row made it a line again: fixed. Shots looked at on paper and glass, after the last change to what is lit. The window was not driven (no assistive access). Gate 10273 passed / 0 failed, 0 warnings, three groups at once (156 s) |
| 53 | crew | d202def9 | a terminal in the app can be a view of one the daemon hosts: pane server 4a (unreleased) | the app could not show a hosted pane at all → `PtyTerm::remote` does, through the daemon's own door in a test: type, resize, drop it, attach again, same pid and same screen; the two cores equal after output, a resize and a client 14 MB behind. `ESC[6n`, OSC 11 and DA1 answered once. Release build: attach to 10,000 coloured lines 26 ms, a key there and back 49 us (p99 143 us). Nothing on screen yet, no knob. 11 new tests; 21 mutants, all red in the end (4 survived the first tests). `cargo xwin check` found an import only unix used (the Windows job would have gone red). A Sonnet review: two tests that could flake or not fail, a comment that claimed too much (fixed); what 4c must mind (in the plan). Local panes driven live over `crew pane`: exit code, one answer, a flood, 9 sizes down and back. Gate: the first run, three groups at once, had 3 wall-clock failures in tests this round did not touch; the rerun 10283 passed / 0 failed, 0 warnings, and crew-term alone twice at default threads. The first push (58d906ea) was red on Linux, CI and Coverage: a new test took for granted that a client's last words come in the catch-up snapshot, and there it had already caught up; the check is now a test of its own that does not race |
| 54 | ai | e8980334 | an agent CLI started by a phone or a schedule only reads, and edits through crew's own gate (unreleased) | the real broker and the real CLIs, main → this build. `@claude` live, "run make test, then add a line", as `channel:` and as `trigger:`: the command ran unasked → refused, by its missing tool or by the gate, and the reply says so and where to ask; the line was added by Claude's own shell → by `sys:edit`, in the ledger. `@opencode` and `@codex` on a scripted model that tries the shell, a write and an edit: all of them went through → none, also with an `opencode.json` that allows everything and a codex rule that allows the command. As the pane, the same files are made by both builds. A turn that edits takes 2 to 3 `claude -p` runs, was 1. 11 new tests, 29 mutants, all red in the end (1 survived the first tests). A Sonnet review suspected two holes that proved real when driven (a saved codex rule runs outside the sandbox; a project file that names crew's opencode agent gets the shell back), a note that would have reached a judge and a commit message, and a refused agent first in line for the work: all fixed; the older ones queued. codex 0.180 from npm on macOS only, no live OpenAI model. `cargo xwin check` of the crate: no warnings (its tests do not type-check there, in files this round did not touch, and the Windows job does not build them). Gate 10296 passed / 0 failed, 0 warnings, two groups at once (166 s); after it only comments and one test's wait changed |
| 55 | smith | 9c103c03 | a stop ends the command that is running, the project's check too (unreleased) | the real broker on a stub, main → this build, a command that goes on for 60 s under a limit of 25 s (120 s by default), from `/stop` to the end of the task: the project's check 24.6 s → 0.1, the check after a repair pass 24.6 → 0.1, an agent's `sys:run` 24.7 → 0.2; the process gone each time. The verdict: `did not finish`, advice to raise the limit and the output, 3 lines → `check: … — stopped`, 1, and under it what the turn's own runs prove (`! not checked…`, `✗ failing…`): a check with no verdict, stopped or out of time, no longer silences that (unit test). A spent budget or spend cap stops a task the same way, so it now kills another worker's running command too (read, not driven). `crew exec --timeout 6` with the check running: 16.0 s and the check left ALIVE → 6.2 to 7.0 s and gone. A test run the stop ended is no longer called "failing" under the receipt (unit test). 10 new tests, 12 mutants, all red. A Sonnet review found the turn's own proof line silenced by a check that gave no verdict, and "stopped by you" said of a command a spent budget had stopped: both fixed; an older one queued. Shots of the stopped line looked at on paper and glass. The window: it starts with this build; Esc was not pressed in it (no assistive access, and `crew pane` opens no chat), so what is proven live is the `/stop` Esc sends. `cargo xwin check` clean. No live provider. Gate 10311 passed / 0 failed, 0 warnings, two groups at once (153 s) |
| 56 | ui | 93e849dd | in a file or a diff you are reading, a selection is on its text and a drag goes past the edge (unreleased) | in process, a 200-line file in a pane of 37 rows, dragged past the last row, main → this build: 37 lines on the clipboard, none a line of the file (each has its number) → 200, the file to the byte (blanks at a line's end would be left out). After a key scrolled 20 lines, Cmd+C took `21 let row_020…`, words nobody selected → what was selected. A wrapped line comes as one line, tabs as tabs (code and plain text at every width from 20 to 59 columns; a diff keeps its signs). 21 new tests; 31 mutants, all red in the end (6 survived the first tests: 5 needed one, 1 was a needless guard and went). A Sonnet review found a server's note and a banner copied into the code, a drag off the kept heading or the search row still made of cells, and a triple click under a short file taking its last line: fixed; the rest queued. Shots looked at on paper and glass. The window: this build starts and runs a pane; the drag was not made in it (no assistive access). `viewpane/pane.rs` is off the line-cap debt. `cargo xwin check` clean. Gate 10332 passed / 0 failed, 0 warnings, two groups at once (141 s) |

**Gate grouping (round 53):** `cargo test --workspace --no-run` first; then crew-app with `--test-threads=6` beside crew-plugin and then the rest, one after the other with `--test-threads=5`: under 4 minutes, green. All three at once at default threads tips the wall-clock tests (`claudeagent`, `settle`, `modelfind`). Give every run `</dev/null` (round 56): `askclient::crew_hook_is_a_quiet_cli_word…` reads the real stdin, and under a session whose stdin is an open socket it waits for ever; `rg` with no path does too.

## Pending release

(Rounds since v0.30.54. The harness writes the CHANGELOG from `git log`; these paragraphs are the
house-voice draft for it.)

- What you copy from an agent's reply pastes as it was written. Crew used to copy the rows as the pane had laid them out: a paragraph pasted with a line break at every wrap, every line but the first one column in, and a long command from a code block came as two lines with a `↪` between them.
  Now a line the pane wrapped is one line again, as in any terminal, and the margin, a code block's label and padding, a heading's badge and rule are left out, and are no longer lit either: what you see lit is what you get. Indents and tabs in code stay, and a block dragged whole ends without a line break, so a shell waits for you.
  A triple click takes the whole of a wrapped line. Bullets and the bar of a quote are copied as drawn. Thoughts, tool output, and panes you are only reading still copy as drawn. Costs nothing until something is selected.

- Under the hood, for shells that outlive the window (the idea is Rex's and tmux's): crew can now show a terminal that runs in its background daemon as if it were its own. Type into it, resize it, close the view, and the program goes on; look again and it is where it got to. The app does not open its shells there yet, so nothing changes on screen, and a local pane costs what it did.

- A phone or a schedule can no longer have another agent run commands for it. Crew refuses a shell command to a message or a schedule, but `@claude`, `@codex` and `@opencode` are programs with tools of their own, and `@claude run make test` from a phone just ran it.
  Now, when nobody is at crew's window, each starts with the tools that read and no others, and changes files through crew's own, behind the same gate and in the same ledger, so "fix this" from a phone still works and the answer says what it could not do. An agent of your own from a manifest is not started for them, since crew cannot say what it does.
  At crew's window nothing changes. (Claude Code's `--tools`, codex's sandbox and opencode's per-agent permissions do the holding.) An edit from a phone takes a start or two more of the CLI than it did.

- Esc now ends the command that is running. It used to stop only the agent: a build or a test run it had started, and your project's own check after the answer, ran on to their two-minute limit with the pane still busy and nothing to say why.
  Now the command and everything it started are killed at once, the check says `stopped` on one line, and no repair pass follows. When a check ends without a verdict, the receipt says what the task's own test runs showed instead. A script gains too: `crew exec --timeout` used to end ten seconds late and leave the check running behind it.
  A `!command` of your own still runs to its end, and a call to an MCP server to its own limit. (Claude Code's Esc does this.) Costs one look at a flag every 20 ms while a command runs.

- In a file, a diff or an answer you are reading, you can select more than a screen. A drag used to stop at the pane's edge, the wheel dropped what you had selected, and a key that scrolled left the highlight where it was, over other words, which Cmd+C then copied.
  Now the selection is on the text, as in a transcript: hold the drag past the edge and the document scrolls under it, scroll away and it stays on its words, Shift+click a page further down and it reaches there.
  What you copy is the file's text: no line numbers, no blame, no `↪`, a wrapped line in one piece, tabs as tabs, blanks at a line's end left out as in a terminal; a diff keeps its signs. A double click on a line number or a commit still takes that. A side-by-side diff copies as drawn. (Every editor does this.) Costs nothing until something is selected.

## Archive

### Shipped in v0.30.54 (rounds 47–51)

| Round | Lane | Merge | Title | Before → after |
|---|---|---|---|---|
| 47 | smith | ed8a9f78 | what the repair pass changed is said, and a repair that worked is remembered (v0.30.54) | real binary on a stub, main → this build, two tasks in a row that each break the check, one pass each. The file only the pass wrote: named nowhere → `task #1 repair pass · 1 file changed (+1 −0): + fir.ok`, between the two verdicts. The brief of the second failure: "This is the change the task made" → "The check passed before this change". Exit codes unchanged; no model call added. In the pane three rows more, only after a pass that changed something. 12 new tests, 15 mutants, all red in the end (2 survived until a test was added). A Sonnet review found a pass that died before an edit blamed on a "flaky" check, a stopped one that said nothing, an undo hint that promised less than undo does, and the whole turn's time worn as the pass's: all fixed; the older ones queued. Shots looked at on paper and glass for a finished pass only; the stopped and failed heads and the two "before it changed a file" lines were not. No live provider. Gate 10189 passed / 0 failed, 0 warnings, three groups at once; one earlier run hung on a test that reads the real stdin (queued) and was run again with `</dev/null` |
| 48 | ui | f692684d | a drag in smith's chat selects past the edge of the pane, and what is selected stays on its text (v0.30.54) | in process, a 37-row chat, a 60-paragraph reply at the live bottom, one drag held over the header for 10 s, main → this build: 19 lines copied → 108 (all there were over the press); with 200 cards over it 19 → 211. The wheel or a new reply over a finished selection: dropped, or lit on other text → lit and copied as selected. A tick with the pointer inside: 1–2 µs, nothing laid out; past the edge 0.3 ms (5.6 ms with 200 cards; a frame there is 18 ms), debug build. 21 new tests, 33 mutants, all red in the end (5 survived the first tests). A Sonnet review found ends sliding onto text nobody selected when a tool block moved or a reply landed inside, a click run on the blank over a short chat copying a line, a Shift+click after a double click on blank, one in the composer that threw the selection away, a stream's tail fighting the wheel, and a press on a card still sliding in; the advisor one more, a drag held over a line that redraws itself copying nothing: all fixed. Shots looked at on paper and glass. The real app was started in its own HOME and stayed up; the drag was not driven in it (no assistive access). Gate 10210 passed / 0 failed, 0 warnings, three groups at once (171 s with the build) |
| 49 | crew | 0b899a4d | what crew remembers about a pane's lines survives a change of width (v0.30.54) | the real app in its own HOME, v0.30.52 beside this build, a zsh pane, 30 long lines, two panes opened beside it, `crew pane capture --last-command`: "the pane was resized since" → the same 30 lines, byte for byte; panes closed while a command ran: refused → its 6 lines. In process through the layout's own call, 12 commands, 1000 px → 500, 330 and 240: border ticks, `/out` and jumps on the right lines 0 of 12 → 12 of 12; a picture 8 rows off its text → 0; with vim up as well. A resize with 10 000 lines of history: 4.1 ms narrower, 1.3 wider, both builds (release, median of 15). A fuzz follows every marked character through 1500 random buffers and three resizes each. 22 mutants, all red in the end (6 survived the first tests; one, a column clamp, was needless code and went). A Sonnet review found lines lost uncounted when a program leaves inside a synchronized update, rows cut by a shorter pane not told, and find's match left behind; the advisor a scrollback raised under a full-screen program that did not take: all fixed. Shot looked at, one palette. Live was only `--last-command`; the ticks, jumps, find and pictures were proved in process. Gate 10231 passed / 0 failed, 0 warnings, three groups at once (119 s) |
| 50 | ai | f1b841ce | a phone or a schedule may not write the files crew, git or the shell run by themselves (v0.30.54) | the real broker over stdio, a scripted model, 19 cases each as `channel:` and as `trigger:`, main → this build: a command nobody allowed ran in 15 → 0 of 19, for both (`.crew/check`, `.CREW/check`, one through a link and one from home, `.git/config`, `~/.gitconfig`, a folder made to look like a repository, `hooks.json` by both its names, two `mcp.json`, `AGENTS.md` with a `Makefile`, `~/.zshrc` by both its names and behind a dotfiles link). A plain file is written as before; the pane's run is the same as main's, line for line. 35 mutants, all red in the end (2 survived until a case was added). A Sonnet review found a Mac's second name for a folder, links not followed back, husky and the startup folders of Windows, a worktree's own README refused: fixed; a language server runs `build.rs` after a remote write, crew's own git calls have no backstop: queued. The advisor found a test that would have gone red on Windows alone. Windows was not type-checked here (no C headers): CI is the check. No live provider, no phone. Gate 10241 passed / 0 failed, 0 warnings, three groups at once |
| 51 | smith | 2fefde16 | a check that ran out of time starts no repair pass, and a killed command says what it had printed (v0.30.54) | the real binary on a stub, a check that never ends, limit 3 s, main → this build: repair passes 1 → 0, a file nobody asked for written → none, the limit waited out twice → once, and the line where it hung nowhere → under the verdict. A check that fails, is repaired and then never ends: "one pass was not enough" → "not known whether the pass fixed it"; exit 4 as before. A killed `!cmd` through `crew exec`: this build says what both streams had printed (the installed v0.30.52 never ended there, an older fault, so no baseline). 15 new tests, 23 mutants, all red in the end (1 survived until a test was added). A Sonnet review found a compiler's warning shown in place of the hung test, "0 of 41 tests failed" said of a killed run, and the end of a long `!cmd` cut from the thread: all fixed; the ledger would have kept a program's output: found in the round, fixed. Shots looked at on paper and glass. The window was not driven (no assistive access). No live provider. Gate 10256 passed / 0 failed, 0 warnings, three groups at once (130 s) |

**Round 51 (smith 7, "a check that did not finish still starts a repair pass", rounds 39 and 47): a check that ran out of time is not a failing one.** The project's check has 120 s. One still running then is killed and has
no verdict, crew says `did not finish`, and then goes on as if it had failed: the model is told "the project's own check failed after the change you just made", edits files unasked on no evidence, the check runs for its whole limit again, and the end is "one pass was not enough".
A slow suite pays that after every task. Now no verdict starts no pass. And the killed command's own words are kept, for the check, `!cmd` and the agent's `sys:run`: they were read and thrown away, and the last lines are what tells a slow run from a hung one.
A second check that ran out of time says it is not known whether the pass fixed it; a killed `!cmd` no longer says "did not run". Exit codes stay.
Measured: the real binary on a stub, a check that never ends, a limit of 1.5 s: model calls that edit, check runs, time, stderr, before → after. Rows on screen: `taking one pass`, the pass's card and the second verdict go; at most three lines of output come. Cut line: three red gates, then row 5.
Taken over row 3 (opening diet): the plate stands alone now and the snapshot hint is said once a session, so little of it is left.

**Round 50 (ai, "take first next" of round 46): a phone or a schedule may not write what crew runs or trusts.** A write is `Reversible`, so for a message or a schedule it runs unasked, while `sys:run` is refused. But crew runs some files by itself. Driven on main with the real
broker and a scripted model, as `channel:` and `trigger:`: a write to `.crew/check` (`.CREW/check` too), `hooks.json`, `.git/config` or `~/.gitconfig` (`core.fsmonitor`, at the next git call crew makes), `AGENTS.md` naming `make test`, `.crew/mcp.json`, crew's own `mcp.json`, `~/.zshrc` (the next broker's
shell probe) or a link to one of them each ran a command nobody allowed; so did a plain folder given a `HEAD` and a `config`, which git takes for a repository. Now such a write or edit is refused before any hook, for anyone but the person at the pane, the model is told what to do instead, and the ledger keeps it as a refusal. Judged as spelled and as it really is: links followed both ways, case folded, a folder known by its identity and not its name.
Refused: `.crew`, `.git`, `.husky`, `.githooks`, `.claude`, `.codex`, `.agents`, `.mcp.json` and the instruction files anywhere; a file called `HEAD` and what is in a bare repository; crew's config folder; hidden files at the top of the home folder; the startup folders there. Not in it: a check the user declared still runs the code a phone's task wrote; CLI agents (queued).
Measured: the same matrix, before → after; the pane and a plain file as controls. Rows on screen: none. Cut line: three red gates, then the OpenRouter `mandatory` row.

**Round 49 (crew 5, "a picture does not move with its text", and the same fault in everything else crew ties to a line): what crew remembers about a pane's lines survives a change of width.** Crew tiles by itself, so every pane that opens or closes
rewraps its neighbours. Each line number kept from before then names some other line: the command ticks and failed marks on the border, Cmd+Opt+Up/Down, `/out`, a picture; and copy-the-last-output refuses ("the pane was resized since"). (kitty, iTerm2 and Ghostty are said to keep theirs: from memory, not read this round.)
Now the resize hands out a map from old lines to new ones (`rewrap.rs`): a rewrap neither makes nor loses a LOGICAL line, and counted from the oldest line kept none is lost either once the history may grow for the length of the resize; it is cut, and counted, after. Marks, pictures, the app's command spans and find's current match go through it, on the alternate screen too
(vim up while a pane opens). A line cut off the bottom, by a shorter pane alone too, says it is gone; its picture goes. Not in it: the selection and copy mode.
Measured: of N commands, how many ticks name their own line after a pane opens, before → after; the rows a picture is off; the cost of a resize with a full history; the real app with two builds. Rows on screen: none. Cut line: three red gates, then crew row 3 (the test that reads stdin).

**Round 48 (ui 6, what round 20 left, with round 44's `Hold` as the content line it asked for): a drag in smith's chat selects past the edge of the pane.** A terminal and an edited document scroll under a held drag; a chat stops at the last
row, so a reply taller than its pane cannot be selected with the mouse at all, only copied whole. And what was selected was made of screen cells: the wheel drops it, a reply landing slides other text under it. Now a chat keeps its own
selection (`chatsel.rs`), each end a line of a card and a column: it is lit wherever that text is, copied from the laid lines whether or not they are on screen, and Shift+click carries it on after a scroll. Past the transcript's first or last row (the header,
the composer) the pane scrolls at the terminal's pace. It lapses when its card or its words are gone, a reply lands inside it, or the width, source or compact view changes. A press in the composer, under a popup or in a pane under 3 rows selects by cells as before; so do viewers, inbox, todo, Far.
Measured: lines copied by one drag from a 60-paragraph reply, before → after; a drag tick's cost, inside and past the edge; a shot. Rows on screen: none. Cut line: if the gate fails three times, drop it and take row 10.

**Round 47 (smith 7, left by rounds 23 and 39): what the repair pass changed is said, and what it achieved is remembered.** When the project's check fails after a task, crew edits files again, unasked, to
fix it. The receipt has gone out by then, so a file only the pass touched is named nowhere, in the pane or by `crew exec`, and its diff is never shown: the edits least asked for are the ones not told. Now the
pass gets a receipt of its own, `task #1 repair pass · 1 file changed (+1 −1): ~ src/lib.rs` over its diff, measured from the tree as the pass found it (not the task's: that would say the task's edits twice), and the second
verdict is filed into it. A pass that was stopped or failed half-way says so, and what "undo that" takes back. A pass that changed nothing says that: a check that then passes may be flaky. And a check the pass turned green is written to
the recall graph as passed (its last word stayed `failed`, so the next failure's brief could not say "passed before this change"); a second failure is not, or one breakage would count as two.
Measured: real binary on a stub, stderr and graph, before → after; a shot. Rows on screen: only after a pass that changed something, three (whose edit, the file, the folded diff) in the card the verdict had to itself.
Taken over row 3 (opening diet): this one is about edits the user cannot see.

Pending-release drafts:

- When crew repairs its own breakage, you see what it touched. A task that leaves your project's check failing gets one pass at a fix, but its list of changed files was already out by then: a file only the
  pass edited was named nowhere, in the pane or by `crew exec`. Now the pass has a card of its own, `repair pass · 1 file changed`, with its diff folded and the second verdict in it. Stopped or failed half-way, it says so, and
  that "undo that" takes the task's edits back too. If the pass changed nothing and the check went green anyway, crew says the check may be flaky. And a repair that worked is remembered as a pass, so the next time that check breaks, the agent is told
  "it passed before this change". No extra model call; nothing new on screen unless a pass changed something.
- You can select a whole reply with the mouse, however long it is. In smith's chat a drag stopped at the last row on screen; now hold it over the header or the composer and the transcript scrolls under it, taking the lines along,
  faster the further out, as in a terminal. What you selected stays on its text: the wheel used to drop it, and a new reply slid other words under the highlight. Shift+click carries it on after a scroll, by words after a double click.
  It goes when the message does, when a reply lands inside it, or when the pane changes width or view. Every terminal scrolls under a held drag; at rest it costs nothing.
- Opening a pane no longer makes crew forget what ran in the one beside it. Crew tiles by itself, so every pane that opens or closes changes its neighbours' width, their text wraps anew, and every line crew had noted was then some other line: the ticks and red marks
  on the border, Cmd+Opt+Up/Down and `/out` pointed at the wrong text, a picture sat on top of it, find jumped to another match, and Cmd+Shift+C and `crew pane capture --last-command` refused with "the pane was resized since". Now they all go with their text, at any width and back,
  with a full scrollback, and with vim up while it happens. Only lines a smaller pane really cut off are gone, and crew says so. A resize takes no longer than it did.
- A message from your phone, or a schedule, can no longer write the files that crew, git or your shell run by themselves. Neither may run a shell command, but both may write files, and writing one of these is running a command a step later: `.crew/check` after a task,
  `hooks.json` around a tool call, `.git/config` whenever crew asks git something, `AGENTS.md` naming a test command, `~/.zshrc` when the next session starts. Each of those, and more like them, ran a command nobody had allowed. Now crew refuses to write them for anyone but you at its own window, links, second names and
  upper case seen through; the agent does the rest and says what it would have put there, and `tools` on the phone lists the refusal. Everything else is written as before, and nothing changes in the pane. A check you declared yourself, and a language server, still run the project's code, a remote task's edits to it included.
- A check that is only slow is no longer taken for a broken one. Your project's check has two minutes after a task that changed files; one still running then was stopped, and crew went on as if it had failed: it told the model so, edited your files to fix what nobody had seen break, and waited the two minutes out again.
  Now a check with no verdict starts nothing. It says `did not finish` and shows the last lines it had printed, or the ones that name a failure, so you can tell a slow suite from one hung test. Agents get the same when a command of theirs is stopped at the limit, and so do you with `!cmd`; that output used to be thrown away.
  If the check runs out of time after a repair, crew says it does not know whether the repair worked. No model call added, and nothing changes for a check that finishes.

### Shipped in v0.30.53 (rounds 42–46)

| Round | Lane | Merge | Title | Before → after |
|---|---|---|---|---|
| 42 | ai | d31c622f | `crew exec` prints the whole answer when several agents gave it (v0.30.53) | real binary on a stub, main → this build. Two workers, the closing call cut or refused: exit 0 with the last worker's part alone on stdout → exit 0 with both, each under its title, whole. One worker failed as well: exit 0 with the other's part → exit 1, stdout empty, what finished on stderr in full. A fan (one agent on the stub's roster): exit 1, "ended with no answer", with its reply in → exit 0 and the reply. Merged and gap-named answers: unchanged; the same calls in all six. The receipt of an edit in a run that lost a part now reads `failed` (unit test). 14 new tests, 19 mutants: 18 red (one only after a test was added), one equivalent. A Sonnet review found a revision that finishes nothing leaving the first pass's card on stdout, and stale comments and docs: fixed; the older ones queued. Not seen on a live provider; the app starts in its own HOME, and the pane has no arm for the event (read in the code). Gate 10119 passed / 0 failed, 0 warnings, three groups at once (174 s) |
| 43 | smith | 857ae053 | `crew exec` ends when its prompt starts no task: commands, notes, `!cmd` (v0.30.53) | real binary, 16 prompts, main → this build. The 15 that start no task: all hung until `--timeout` (exit 1, stdout empty) → all end in about 2 s, 16 at once: `/help`, `/diff`, `/doctor`, `/model`, `/logout`, `/clear`, `/stop`, `#note` exit 0 with their words alone on stdout; `/goal …`, `/clear now`, a path as first word exit 1 with the reason on stderr. A markdown prompt (`# Task` and more lines): the whole of it in `.crew/memory.md`, no task → the task runs, nothing kept. `!echo hi`: `--yes` not asked → refused, exit 3; with `--yes` exit 0, and `!exit 3` exit 1. 12 new tests (5 end to end), 11 mutants red in two batches (one survived until a test was added). A Sonnet review found new tests sharing a process-wide inbox and the real home, and a manual line that promised too much: fixed; the older ones queued, the daemon's `!` first. Not driven: the pane, whose drain has no arm for the event (read), and a live provider. Gate 10131 passed / 0 failed, 0 warnings, three groups at once (174 s with the build); after it one line of test environment was added and `exec_e2e` re-run |
| 44 | ui | 2585aff7 | a transcript you scrolled back in stays where you are reading (v0.30.53) | in process, 60×24 chat, 12 lines back, a 20-paragraph reply streaming then settling. Line on the top row: `old 25` → `old 28` after one delta, `old 37` after ten, `new 6` after twenty (all that was being read is gone) → `old 25` throughout. Drawing a frame: 0.48 ms → 0.42 ms, debug build, the same within noise; at the live bottom nothing is looked up. The thumb, the click, the find wash and a find jump read the same function. 16 new tests, 19 mutants, all red (8 survived the first tests, and one of them led to a fault: a card landing over the blocks that stand after the last one moved them). A Sonnet review found two more: a find jump landed off the match while a reply was being typed, and `Esc` on the reply being read left the text sliding; both fixed. Not driven in the real window (no assistive access). Gate 10147 passed / 0 failed, 0 warnings, three groups at once (166 s with the build) |
| 45 | crew | 651f3502 | an emoji is one emoji for the programs that ask (mode 2027), and never shifts the text after it (v0.30.53) | the real app in its own HOME, v0.30.52 beside this build, opencode 1.19.6 typed into: `⚠️sX👍Y👨‍Z1W` (a stray letter, no skin tone, a third of the family) → `⚠️X👍🏽Y👨‍👩‍👧Z1W`. A program asking where the cursor went after `⚠️ 1️⃣ 👍🏽 👨‍👩‍👧 🏳️‍🌈`: 1 1 4 6 3, mode "not supported" → 2 2 2 2 2 with it on, 1 1 4 6 3 with it off. Mode off, a `z` after `👍🏽`: drawn at column 2, its cell is 4 → 4. 0.9 MB of output parsed in 26.1 → 26.6 ms, a full 200x60 read in 0.23 → 0.22 ms (release); a drawn cell is 44 → 68 bytes. 25 new tests, 30 mutants, all red in the end (10 survived the first tests; 2 of those conditions turned out to do nothing and went). A Sonnet review found four faults, the advisor one more: a copied row with a blank after the emoji, one shape cached for two widths, and three rows a pane snapshot did not give back, one of them older (`漢` at a row's end was erased); all fixed. Shots looked at on paper and glass, Hindi included. Gate 10171 passed / 0 failed, 0 warnings, three groups at once (171 s with the build) |
| 46 | ai | 54995f0a | a `!` line runs a shell command only for the person at this machine (v0.30.53) | the real daemon in its own HOME, a build from just before this round beside this one, a schedule already due whose text is `!touch …/ran.txt`: the file is made, nothing in the ledger → not made, and the ledger holds `deny · trigger:w1 · !touch …`. The real broker binary as a phone chat, a schedule and a misspelt requester: ran three times out of three → refused, with the reason as a message and `Answered` not ok; as the pane, named or not: runs in both. `![shot](a.png) what is wrong here?`: a shell command → a task. 5 new tests, 9 mutants: 8 red, the ninth showed a condition that did nothing, which went. A Sonnet review found the control test racing the broker's exit, an environment the harness did not clear, a Windows run that would write to the real ledger, and a manual line that promised too much: all fixed; two older holes queued (CLI agents have no gate of crew's, `.crew/check` can be written from a phone and is then run). No Telegram bot here, so no chat was driven; the pane was not looked at. Gate 10177 passed / 0 failed, 0 warnings, four groups at once (118 s) |

**Round 46 (ai, the row marked "take first next" in the smith queue, left by round 43; it is the harness's own gate): a `!` line runs a shell command only for the person at the pane.** `crew daemon` hands a
broker whatever an allowed Telegram chat, the microphone or a schedule said, as it is, and `!cmd` was run with no question: `bang.rs` holds that the person typed it here. The same phone asking a MODEL to run a
command is refused by the gate. Now the door reads who the broker works for (`approval::Requester`, which the daemon already sends) and runs the line only for a pane; anyone else is told why, and the ledger keeps the refusal. Refused, not asked:
found while reading, the gate's question about a tool call has never left the broker for a phone (queued under ai; the spend cap's does). Also here: a message that starts with a markdown picture, `![shot](x.png) …`, is a message, not a shell line,
in the pane and in `crew exec` too. User sees, in the pane: nothing new. Measured: the real broker binary, `!touch` as pane, channel, trigger and garbage, before → after. Rows on screen: none.

**Round 45 (crew, from the 2026-11-28 survey's row 4, deferred then because alacritty was not vendored): a program that asks for Unicode mode 2027 gets one emoji in one place.** opencode 1.19.6 (installed here, driven) sends
`?2027$p`, then `?2027h` whatever the reply, and from then on counts `👨‍👩‍👧` as 2 columns and writes the next character there. crew answers "not supported" and lays the family over 6: what is typed next lands on the second
emoji and the rest stay on the row. Now the core knows the mode (`vendor/alacritty_terminal`, `term/cluster.rs`): a skin tone, a joined emoji and VS16 go into the cell before them, which becomes two columns, by
unicode-width's own string width (what ratatui counts). OFF until asked: zsh here counts `⚠️` 1, `👍🏽` 4, the family 6, as crew does today, so a prompt must not change; a killed program's 2027 is dropped with its
mouse at the prompt, and by RIS. Claude Code never asks (captured) and puts each run at an absolute column, so it is not helped or hurt. Measured: opencode's own bytes through the core, stray cells before → after; the DECRQM reply; a shot. Rows on screen: none.
Found while looking at the shot, and in it: with the mode OFF the drawing was wrong too, in every shell and in smith's chat. The font joins the pieces of `👍🏽` into one picture, so the text after it was drawn two columns left of
its cells, and a keycap or a flag moved it one. Now an emoji's pieces are one run over the cells they own (`cellcols.rs`, the path Hindi takes), and nothing moves.

**Round 44 (ui 11): a transcript you scrolled back in stays where you are reading.** `ChatPane::scroll` counts lines up from the live bottom and nothing corrects it when the bottom
moves: each new line pushes the text you are reading up a row, and a stream's two-row tail takes two more. Now a scrolled-back pane remembers the message and line at the top of its window
(`chathold.rs`) and the window starts there, whatever grew, settled or was typed below; `scroll > 0` still means "scrolled back". Anchored on the message, not on the growth of the total: a settling
reply takes its tool block from under it to above it, and parallel cards change places. User sees: the text stands still, the thumb and the `↓ N new` pill move. Measured: the line on the top row
while a reply streams and settles, before → after. Rows on screen: none. At the live bottom nothing runs. Not in it: selecting by content line (row 6), which this makes possible.

**Round 43 (smith 7, left by round 39): `crew exec` ends when what it was given starts no task.** `/help`, any other command, a `#note` and `!cmd` are answered on the
broker's own loop, with no `Task` event, so exec waited for good. The broker now says the send is over and what was said (`PluginEvent::Answered`, by `seq`), in one event: the
words themselves are smith's bare ones, as the banner's are, and exec could not tell them apart. `ok` false when nothing was done (a retired or unknown command, a failed `/diff`): exit 1,
stdout empty, the words on stderr. `!cmd` runs a shell command and asks nobody, so a prompt from a pipe that starts with `!` did that without `--yes`: now it is refused, exit 3.
Found while reproducing: a piped markdown prompt starts with `# Task`, and the whole file went into `.crew/memory.md` as a note, for every later task to carry. A note is one line now;
more than one is a message, in the pane too. Measured: real binary, 16 prompts, before → after. Rows on screen: none.

**Round 42 (ai, left by round 34, widened): `crew exec` prints the whole answer when several agents gave it.** The last card a task
shows is taken for its answer. A swarm with no merge step ends on one worker's part when the closing call is cut, refused or not made at all (keyless, `CREW_INTENT=0`): stdout held that
part alone and the exit code was 0, also when another worker had failed. A fan marks every card as a sub-agent's, so it had no answer at all: exit 1 with everybody's reply in. crew's own thread
already says what the answer is there, every closing part under its title. Now the broker says so on the wire (`PluginEvent::Answer`), only when no one card is the answer: whole → stdout, exit 0;
a part missing → exit 1, stdout empty, what finished is on stderr. The receipt's head reads the same event. The pane draws nothing for it.
Not done: failing a clean run whose merge failed, since every part is there. Measured: real binary on a stub, before → after. Rows on screen: none.

Pending list of the release:

- `crew exec` prints the whole answer when several agents gave it. When a swarm had no merge step and the closing call failed, stdout held the last worker's
  part alone, with exit 0, even if another worker had failed. And "have every agent take a crack at it" printed nothing and exited 1 though everyone had answered. Now
  stdout holds every part under its own heading, in full. If a worker failed and no closing answer says so, the run exits 1, stdout stays empty and stderr has what
  finished; an edit's receipt says `failed` too. Costs nothing: no extra call, and the pane looks as it did.

- `crew exec` ends when there is no task to run. `crew exec /diff`, `/help`, `/doctor`, any other command and a `#note` were answered inside
  crew and never handed back: the script hung, for good if it had no `--timeout`. Now the words are on stdout and the exit code is 0, or 1 with the
  reason on stderr when nothing was done (a command crew does not have, `/diff` outside a git repository). Two things that hang had hidden are closed. A markdown prompt that starts with
  `# Title` was kept whole as a note for every later task, and never run: now it is the task, in the pane too, and a note is one line. A prompt that starts with `!` is
  a shell command, and it ran without asking: now it takes `--yes`. Costs no model call; the pane looks as it did, and is sent such an answer's words twice.

- A chat you scrolled back in stays where you are reading. The place was kept as a distance from the live end, so each line smith wrote pushed the text up a row, and a
  reply starting out of view took two more: a twenty-paragraph answer carried off the whole page you were on. Now the line at the top of the window stays there while replies stream,
  settle and change places below, as in every terminal. The scrollbar moves and `↓ N new` counts what landed; scroll to the bottom, or send, to follow again. A find jump stays
  on its match too. Costs nothing at the live end, and no more per frame when scrolled back.

- An emoji is one emoji. opencode, and other full-screen programs that lay emoji out as two columns, ask the terminal to do the same (Unicode mode 2027, from Contour, in Ghostty too); crew said no and gave a family six, so the next letter landed
  inside it and pieces stayed on the line. Now crew says yes: `⚠️`, `1️⃣`, `👍🏽` and `👨‍👩‍👧` are one picture in two columns. And everywhere else, smith's chat and your shell included, the text after such an emoji no longer slides off its columns, away
  from its highlight and the cursor. Shells count emoji their own way, so at a prompt the columns are as they were, and a program killed with the mode on does not leave it behind. Costs nothing measurable.

- A `!` line is a shell command only for you, at this machine. `!cargo test` in smith's composer runs with no question, since you typed it. But `crew daemon` hands on what your phone, the microphone or a schedule said word for word, so there a line
  that starts with `!` ran in a shell too, and nobody was asked: a schedule could do what the same schedule's agent is refused. Now it is refused, the answer says why, and `tools` lists the try. If you had scheduled a `!` line, it no longer
  runs: use cron for that. And a message that starts with a picture, `![shot](a.png) what is wrong?`, is a message, not a shell line. The pane is as it was.

### Shipped in v0.30.52 (rounds 37–41)

| Round | Lane | Merge | Title | Before → after |
|---|---|---|---|---|
| 37 | crew | 76e6a792 | A pane made taller leaves its text where it is: cleared lines do not come back (v0.30.52) | a real zsh in a pane, through the layout's own call: `seq 60`, Ctrl+L, `echo hi`, a pane opens below and closes. Main: 18 old lines back above the prompt (`44` … `60`, an old prompt) → the same three lines as before. A full screen is still filled from the history. History at its cap, under a full-screen program too: every line is kept (core test). Unread: the change alone would have put `17 new` on an unfocused pane that grew → 0, and a mark of 2 stays 2, under a full-screen program too (there the count was taken on a screen with no history). A resize no longer reads as "working" in a pane that is scrolled back. 12 new tests, 15 mutants red (two survived the first tests). A Sonnet review found the mark lost when a pane under vim is resized (this round's own fault) and the "working" flash: both fixed. alacritty's own tests pass on the patched crate. Driven live with `crew pane` (run, ctrl+l, three panes opened and closed, capture), each build in its own HOME: v0.30.50 brings 21 old lines back, the built branch none. This drives the real layout with no key events: use it again. The nav's unread badge was not looked at. Gate 10056 passed / 0 failed, 0 warnings, in two groups at once |
| 38 | ai | afa8ff85 | A turn whose every model was cut before a word has failed; the mark is no longer the answer (v0.30.52) | real binary on a stub where every model spends its reply thinking, main → this build. `crew exec`, at once: exit 0 with `… (cut off at the token limit)` on stdout → exit 1, stdout empty, the reason on stderr. After an edit: exit 0, receipt `task #1: 1 file changed` → exit 1, `task #1 failed · 1 file changed`, and what the agent wrote before is kept. A swarm: the cut worker's card is the mark → `✗ failed: …`, the same 7 calls (the first version re-planned it: 14, which the drive showed). "commit this", "apply", over the broker's wire: a commit titled `… (cut off at the token limit)` → `commit draft failed: …`, nothing committed. 6 new tests, 11 mutants red. A Sonnet review found the drafts, the control-line re-ask and the closing answer, all older: fixed; one queued. Not seen on a live provider; the pane not driven (denied), nothing drawn changed. Two comments were reworded after the gate. Gate 10062 passed / 0 failed, 0 warnings, in three groups at once, each with its own `TMPDIR` (138 s) |
| 39 | smith | 115e249f | `crew exec` exits 4 when the project's own check still fails after the repair pass (v0.30.52) | real binary on a stub, main → this build. A check that stays red: exit 0 → 4, and 4 again on a retry; the answer is on stdout both times. Turned green by the pass: 0 → 0. A check past its time limit: `FAILED` → `did not finish`, exit 0 both. In the graph a check that did not finish leaves nothing now (measured on the new build; that it was kept as `failed` is read from the code). A pass that ended in an error says the second verdict; a stop in the pass starts no second check (unit tests). 8 new tests, one of them end to end, 12 mutants red (one survived the first tests); the `ran` guard on the "seen before" line has no test. A Sonnet review found the graph write, the advisor counting on a check Windows never runs, and a doc that promised too much: fixed; one queued. CI, Windows and Coverage green on the merge; Windows' silence was not run on the Mac, no live provider, GUI not driven (denied), nothing drawn changed. Gate 10070 passed / 0 failed, 0 warnings, in three groups at once (172 s with the build); after it one test assertion changed and was re-run. Run a scripted gate with `</dev/null`: `askclient`'s hook test reads stdin and hung the first try for 10 min |
| 40 | ui | 1a1e4f25 | The mouse selects in a document being edited: drag, word, line, Shift+click (v0.30.52) | through the press, move and release calls, in a pane and in the window's mouse without its window. Main (read, not run): the press placed the caret and armed nothing, so all four gestures selected nothing → `beta gamma` by drag, `beta` by double click, the line by triple, `beta gamma` by Shift+click, the wash on the same letters, the clipboard untouched. Held past a pane's edge a 200-line list scrolls to its end and rests. 28 new tests, 22 mutants red (four survived the first tests). A Sonnet review found five faults of this round's own, all fixed: a drag over a table cell took the pipe, a click on the top row left the caret under the heading band, a slip on a double click took the neighbour, Esc under the button copied, a press on another program left the markers hidden; the last look before the merge found `i` with the heading fault too. Two shots looked at (held, let go). NOT driven: the built app starts and stays up in its own HOME, but mouse events are denied here, so the window's event arms (press, move, release, focus lost) are compiled and read only. Gate 10097 passed / 0 failed, 0 warnings, three groups at once (114 s) |
| 41 | crew | afab8dae | Option+drag copies the same block from any corner, and so does copy mode's Ctrl+V (v0.30.52) | up-right and down-left, over three rows: `c / C / x` → `bcd / BCD / wxy`; two columns wide: nothing → `cd / CD`. Through the real press, move and release calls, clipboard and wash: `lph / eco` → `alpha / secon`. Copy mode through its keys (Ctrl+V, k, l, l): `bcd / BCD` now, its old rule red in a core test. Shift+Option+drag under a mouse program takes the block, Option+drag alone stays the program's (tested). 8 new tests, 6 mutants red (one survived the first tests). A Sonnet review found the twin in copy mode and a fault of this round's own (a drag that a scroll region empties lost its anchor): both fixed; two older ones queued. The built app starts and answers `crew pane ls` in its own HOME; mouse events are denied here, so no drag was made by hand. The round began on bash prompt marks (crew 7), which auto mode blocked: parked for the user. Gate 10105 passed / 0 failed, 0 warnings, three groups at once (109 s) |

**Round 41 (ui 7, left by round 28): a block is the same rectangle from any corner.** Option+drag selects columns. alacritty trims a cell off an end by its
side, and for a block it orders the ends by column, not by reading order, which is how `sel_update` picked the sides. So two of the four directions, up-right and down-left, lost a column at each side,
and a block two columns wide was nothing at all. Now a block's sides go by column, then line, in one function (`modelsel::span`) for the mouse and for copy mode's Ctrl+V, which had the
same fault in its own copy. Option+drag was in neither manual: now it is in both. Measured: the four corners and the narrow ones, text and lit cells, before → after. Rows on screen: none. Taken after bash marks (crew 7) were blocked.

**Round 40 (ui 7, left by round 32, widened): the mouse selects in a document being edited.** Found while reading for the Shift+click row: a viewer pane
being edited and a document window take the press for the caret and arm nothing, so a drag, a double click and a triple click select nothing at all; only Shift+arrows do.
Now a drag selects, a double click takes the word, a triple the line, held they grow by words and lines, and Shift+click carries the selection. One set of rules in the pane
(`viewpane/mousesel.rs`) for both hosts; the grid pane rides the drag it already has, so the text scrolls under a pointer past its edge. The markers of the caret's block are shown on
RELEASE: shown on the press they moved the text under a held pointer. The view waits too: a press on the last row scrolled it. A caret can now stand after a table cell's last
letter and before a soft break, so a drag ends there and not past the pipe. Nothing is copied: in an editor a selection is often about to be pasted over (Shift+arrows copy nothing there either).
Out: scrolling past the edge in a document window. Measured: clicks through the real press, move and release calls, before → after. Rows on screen: none.

**Round 39 (smith 7, left by round 35): a check that still fails after the repair pass gives `crew exec` its own exit code, 4.** A script read exit 0
over a red project. The last verdict of the task decides, so a repair that worked is a 0. The question the row left open, a check that was red before the task:
history must not answer it. The graph's last verdict would excuse a failure the run before made, so a plain retry would go green, and a CI runner has no graph;
the only true baseline is a second run of the check. So a retry gives the same code, and it is not 1: the task did answer (stdout has it),
and a script that knows its tree is red accepts 4. A check with no verdict (the 120 s limit, no shell) is no failure: it was printed as `FAILED`, now
`did not finish`, and leaves the code alone. On Windows, where no check can run, crew is silent, as its own comment said. A pass that ended in an error hid the second
verdict: now it is said. Measured: real binary on a stub, before → after. Rows on screen: none.

**Round 37 (crew 5, left by round 29): a taller pane keeps its top when there is room under the text.** The core pulls history down
for every row a pane gains, so after Ctrl+L the cleared lines are back as soon as the pane below is closed. In an auto-tiled grid
that is every open and close. Now, with a blank row under all the text (round 29's rule for widths; Ghostty asks if the cursor is off the last row),
the new rows come in blank at the bottom; a full screen still fills from the history. `Term::resize` guesses the pull on its own to move the
selection, so both ask one function. `lines_seen` counts blank rows, so a neighbour that grew would say "10 new": the read mark moves with the resize, and is kept in the shell's
own lines (`shell_lines`), since a full-screen program's screen has no history to count.
Out: a shrink that cuts down to the cursor, then a grow, still pulls. Measured: a real zsh through Ctrl+L, shrink, grow, before → after. Rows on screen: none.

**Round 38 (ai, left by round 34): a turn whose every model was cut before a word has failed.** When no model of the chain gets a word
out, the reply is the bare marker `… (cut off at the token limit)`, and both loops of the harness took it for the answer: `crew exec` printed it
on stdout and exited 0, the receipt of an edit read as a finished turn's, a swarm handed it to the next worker as output, "commit this" held it as the message. Now it ends the turn as
any failed call does, billed first: what a relay's agent wrote above its calls is kept, with the reason under it (a swarm's worker gives the reason alone, as any failed one). The last word of a spent budget too. What the harness
does not run: a plain `call` (commit, pull request, stand-up, plan, verdict) gets an error, a re-ask for a control line keeps the answer it had, a swarm's closing answer is
none, and `turnend::unanswered` knows the bare mark. Such a worker is not
planned again unless work waits on it: the replacement would be cut at the same place, each model billed to its ceiling. Words followed by a cut stay an answer, marked. Measured: real binary on a
stub, at once and after an edit, before → after. Rows on screen: the error card in place of the marker's.

Pending list of the release:

- Option+drag copies the columns you dragged over, from any corner. Dragged up and to the right, or down and to the left, the rectangle came out one column
  short on each side, and one two columns wide copied nothing. Now all four directions give the same block, lit and copied, and so does Ctrl+V in copy mode. Costs nothing. It was in neither manual; it is now.

- The mouse selects in a document you are editing. In a viewer pane being edited and in a document window a click placed the caret and that was all: a
  drag, a double click and a Shift+click selected nothing, and only Shift+arrows did. Now a drag selects, a double click takes the word, a triple the line
  (held, they grow by words and lines), and Shift+click carries the selection to the pointer. Type or paste over it, cut it, make it bold. Selecting here
  copies nothing, so what you were about to paste is still on the clipboard; Cmd+C copies. The `**` and `#` of the block you press in wait until you let go, as in Obsidian, so
  the text holds still under your hand, and a drag over a **bold** word takes the word without its markers. Past a pane's edge the document scrolls. Costs nothing
  while the button is up.

- `crew exec` tells a script when the project is left broken. crew runs the project's own check after a task that changed files, and takes one
  pass at a failure, but a check that still failed exited 0. Now it exits 4: the task finished, its answer is on stdout, and the check
  fails. A pass that fixed it exits 0. A check that was failing before the task counts the same, on a retry too; a script that expects that accepts 4. A check that
  outlived its time limit is no longer called `FAILED`: it says `did not finish`, does not change the exit code and is not remembered as a failure. Costs nothing: no extra run of the check.

- A turn that got no answer says so. A model that thinks can spend its whole reply on it; when every model of the chain did, crew took the line
  "(cut off at the token limit)" for the answer. `crew exec` printed it and exited 0, and if the agent had edited a file first, the receipt read as
  a finished turn's. Now the turn fails, with the reason: `crew exec` exits 1 and prints nothing on stdout, the receipt says `failed`, and what the agent
  had written before is kept. In a swarm that worker is named as failed, and it is not planned again when nothing waits on it. "Commit this" and a pull request no longer
  hold that line as the draft, one "apply" from being committed. An answer that was cut half-way is still an
  answer, with the mark under it. Costs nothing: the same calls as before.

- Closing a pane no longer brings back what you cleared. When a terminal got taller, crew filled the new rows with old lines from the
  scrollback, so after Ctrl+L they were back as soon as the pane below closed. Now, if there is room under your prompt, the new rows
  come in blank at the bottom and nothing moves. A screen that is full to the last row still shows more of its history. A pane that changes size
  while you are in another one no longer counts the change as new lines, also when vim or another full-screen program is open in it. Costs nothing. The rule
  is Ghostty's.

### Shipped in v0.30.51 (rounds 32–36)

| Round | Lane | Merge | Title | Before → after |
|---|---|---|---|---|
| 32 | ui | dc04506e | Shift+click extends the selection in the panes made of screen cells (v0.30.51) | through the calls the events make, on built frames of an agent transcript: click `beta`, Shift+click the end of `gamma` → a plain click, nothing selected → `beta gamma` lit and copied; after a double click whole words either way, after a triple lines. Driven on a transcript and an inbox only; Far, the viewer, usage and dash take the same path, not driven. The clicked fold stays shut, a plan's `run` still answers, a view scrolled back stays put when Shift goes down. Text that moved under the first click (reply, fold, scroll) → a plain click. A triple click in an inbox mail copied the list's row (`about t`) → the mail's line. 10 new tests, 18 mutants red (five survived the first tests, which were tightened). A Sonnet review found the plan button losing its press and a fold toggling when the text moved before the release: both fixed. A press costs one build of the pane's cells: 14 ms on 1500 replies in a DEBUG build, whose frame is 44. GUI not driven live (denied); nothing new drawn. Gate 9985 passed / 0 failed, 0 warnings |
| 33 | crew | 8061f689, 879dccd2 | vim and tmux get the modified keys they ask for: xterm's modifyOtherKeys (v0.30.51) | real `/usr/bin/vim` in a crew pane, insert maps, keys through crew's own encoder, the old encoder's bytes → the new (both on the new core, which answers vim's query): Ctrl+I `[TAB]` → `[CTRL-I]`, Shift+Enter and Ctrl+Enter a blank line → `[S-CR]` `[C-CR]`, Ctrl+; `;` → `[C-SEMI]`, Ctrl+1 `1` → `[C-1]`, Ctrl+Shift+A → `[C-S-A]`; Tab, Shift+Tab, Shift+Space, Shift+Backspace and Ctrl+C as before, level 0 again after `:wq`. `CSI ? 4 m` was unanswered → `CSI > 4 ; 2 m` (the form read in xterm's source). Shell with prompt marks: a killed vim's level goes at the prompt; without marks it stays while the alternate screen does (queued). The first merge broke one thing, found after it and fixed in the second: once vim knows the level is on, a raw control byte fires no Ctrl map, and `/broadcast` still sent those; now each pane gets its own form. 16 new tests, 31 mutants red. A Sonnet review found the README promising emacs a key level 1 does not send, a deviation from xterm not written down, and Ctrl+Alt+Shift+A taken for AltGr off a Mac (kitty flag 1 too): all fixed. Built app in its own HOME, `crew pane keys` into vim: `[TAB][CTRL-I][C-CR][C-A]`. Not driven: tmux and emacs (not installed), and a live key press (events denied): no test reaches `otherkeys::key_event` or its line in `keyroute.rs`, and winit's answer for Ctrl+Shift+digit is read in its source, not seen. Nothing drawn changed. Gate 10001 passed / 0 failed, 0 warnings, in two groups at once |
| 34 | ai | 53977e8e | A model cut at its token limit before a word hands on to the next one (v0.30.51) | `crew exec` on a stub, first model cut, second good, v0.30.50 → built: answer `… (cut off at the token limit)` → the second model's answer, and `fell back to good · cut: cut off at the token limit before a word (4096 tokens)`; four requests both times, but the old ones all went to the cut model. All models cut: the same marker as before, exit 0 (queued), and the routing line says `the model hit its token limit before a word`, not `off-grammar`; one model alone: 4 requests → 2. Live, one run each, Flint (free, cannot stop thinking) before Nemotron: the router got nothing twice and fell back → routed by Nemotron; the turn itself was not cut in either run. The shape of a cut reply was captured live first. 15 new tests, 31 mutants: 30 red, the last (the router's wiring) is seen only in the driven run. On the Anthropic wire, stub only; there a rung that has only thought when it fails now walks on too, as on the OpenAI wire. A Sonnet review found an empty reply below a cut one restarting the whole walk up to three times, three untrue doc lines and a file at 201 lines: all fixed; its timeout finding and two corners where a cut reply's cost is lost are queued. GUI not driven (denied); nothing drawn changed. Gate 10016 passed / 0 failed, 0 warnings, in two groups at once (give the crew-app group `</dev/null`: the `crew hook` test reads stdin and hung on an open one) |
| 35 | smith | 19977ff7 | `crew exec` says how the task ended: the files it changed and how the check went (v0.30.51) | real binary on a stub provider, stderr before → after. An edit: nothing → `task #1: 1 file changed (+1 −0): + hi.txt`. A project check that fails: a second unexplained tool line → `check: false — FAILED`, `taking one pass at it`, `(one pass was not enough)`; exit 0 both times (queued). `--timeout` after the edit: `timed out` alone → `task #1 stopped · 1 file changed …` above it. stdout and exit codes the same in every run driven; a `✗` ending after a good reply (a crash) now exits 1, in a unit test only. In a repository where git knows nobody: no receipt and no check → both, in the new e2e. In the pane too: a stopped task no longer runs the project's check or a repair pass, and snapshots are authored by `crew`. 8 new tests; 15 mutants, 13 red at once, the 2 that survived (an untagged agent's note, a snapshot's parent) are red after a test each. A Sonnet review found the git identity, the check after a stop and a doc that promised too much: fixed; two more queued. A run in a pane was not driven (denied); nothing drawn changed. Gate 10024 passed / 0 failed, 0 warnings, in two groups at once |
| 36 | ui | 0161fe64 | `/out`, `/copy out`, the ticks, the failed mark and `??` work in a fresh pane and after `clear` (v0.30.51) | a real zsh with crew's marks, the poll's own steps, main → branch. Fresh pane, `seq 5` after a sleep: `nothing has run in this pane yet` → its 5 lines. `seq 200`: the same → all 200. Full screen, `echo one; sleep; echo two`: `$` (the prompt) → `one two`. After `clear`: `171`, a line of an older command → `a b`. `??` on a failure in a fresh pane: the three commands above it too → its own line. Without marks: the lines printed after the poll noticed (the rest is queued). `/out` with 10 000 lines of scrollback, debug build: 9.3 s of a frozen window → 48 µs. 23 new tests; 22 mutants, 19 red at once, the other 3 after a test each. The advisor and a Sonnet review both found vim's span covering the history above it (older, now fixed), the advisor a start mark that `exec fish` leaves open: each seen red first. Looked at one offscreen shot: ticks on the first output rows. The built app was run in its own HOME (`crew pane`: stays up through the new poll); `/out` was NOT typed in it, key events are denied. Gate 10044 passed / 0 failed, 0 warnings, in two groups at once |

**Round 36 (ui 9, found in round 24): a command's output is its own lines, whatever the screen looks like.** Both ends of a command were
stamped with `lines_seen`, the bottom of the SCREEN, which is the cursor's line only when the screen is full. In a fresh pane or after `clear` every
command began and ended below all it had printed: `/out` and `/copy out` said nothing had run, no tick or failed mark was drawn
and `??` got other commands' output. Now the lines are the shell's OSC 133 marks (exact, however late the poll), else the cursor's line
(`modelspan.rs`), and the text is read by line, not by paging the scrollback. A program another one started
has no mark of its own; one mark starts one command (`exec fish` leaves one open for ever). Full-screen programs wear no marks: with true
numbers a fresh pane would have drawn them over vim. Measured: a real zsh through the poll's own steps, before → after. Rows on screen: none; ticks and the failed
mark now appear in panes where they were missing.

**Round 35 (smith 7, found in round 27): `crew exec` hears how the task ended.** The broker sends smith's words about a task's end
(the receipt, the check's verdict, the repair pass, a `✗` line, a hook's refusal) without the `task:` tag, and exec dropped
every untagged message. So a CI log never said which files changed, nor that the project's check failed. Fixed on exec's side: one
broker runs one task, so an untagged smith note between its start and its end is about it. Not by tagging in the broker: that redraws
the pane (the receipt would chain under the reply) and the repair pass's own reply would become the answer. A log keeps
the receipt's head, not its patch, and no hint that only a pane can follow. After `--timeout` the stop's receipt is waited for. The review added two: a
snapshot no longer needs a git identity (a CI runner without one had no receipt, no check and no undo), and a stopped task runs no check and no repair. Out, queued: the exit code
of a check that still fails. Measured: real binary on a stub, before → after. Rows on screen: none.

**Round 34 (ai, found in round 18): a model cut at its token limit before a word hands on to the next.** A reasoning model can
spend its whole reply thinking. The host calls it a success, so the chain stopped and the answer was the bare cut-off
marker, with other models idle below it. Now such a reply is one more model that did not answer, on both wires. The rule for what comes back when nobody
answers: the FIRST cut reply, as before the change, whatever failed after it. Only a failure after words are on screen
stands, since no other model may write under them. The skipped replies were billed, so their tokens are summed and their cost taken at each model's
own price. A tool turn no longer asks a cut model a second time, except where the unstreamed ask changes what is said about thinking (DashScope).
The router asks once, not twice, when every model was cut. Rows on screen: the "fell back to" line, only when it happens.

**Round 33 (crew 6, new): a program that asks for xterm's modifyOtherKeys gets it.** vim (on any `xterm*` TERM), tmux with
`extended-keys` and emacs ask for modified keys with `CSI > 4 ; 1|2 m`; they do not speak the kitty protocol crew has. crew
dropped the request, so in vim Ctrl+I was Tab, and Ctrl+Enter, Ctrl+; and Ctrl+Shift+A could not be mapped. Captured first in a
crew pane: `/usr/bin/vim` sends `>4;2m` at start, `?4m` as a query, `>4;m` on exit. Now the level is kept (a third
patch in the vendored `Term`), the query answered, and keys go as `CSI 27 ; mods ; code ~`. Kitty flags win when both are on; under
`/broadcast` each pane gets the form it asked for. The off-switch is part of it: a killed vim's level goes where its kitty stack goes. Deviations from xterm, on purpose:
Shift alone never changes text (Shift+Space too), Shift+Tab stays `CSI Z`, Backspace keeps its byte (real vim turns
`27;5;127` into `^_`), level 1 sends only what has no old form. Taken ahead of the open S rows because it is what a
program in a pane sees daily; pane server step 4 waits on the user. Measured: real vim's maps, before → after. Rows on screen: none.

**Round 32 (ui 7, the rest of round 28): Shift+click extends the selection in every pane selected by screen cell.**
Agent transcripts, Far, the inbox, usage, dash, the viewer. There a Shift+click is a plain click: it clears what was
selected and starts nothing. A press now leaves a mark (`gridmark.rs`): the pressed cell and whether the
click run made it a cell, a word or a line. The extension is rebuilt from the mark, never from the old
selection's ends, so going back past a double-clicked word keeps that word. Nothing moves a screen cell with
its text, so the mark carries a witness, the glyphs of its row and the nearest rows with text round it, checked
when it is used: a new row, a fold, a keyboard scroll or a new width make the Shift+click a plain one.
An inbox keeps to its card. The click that extends does not toggle the fold it lands on. Terminals: unchanged.
Out: a document being edited (its clicks place a caret, `viewedit.rs`). Measured through the calls the events
make, on built frames. Rows on screen: none.

### Shipped in v0.30.50 (rounds 27–31)

| Round | Lane | Merge | Title | Before → after |
|---|---|---|---|---|
| 27 | smith | 95e744bf | A turn whose model died says `failed` on its receipt (v0.30.50) | built broker on a stub (one `sys:write_file`, then HTTP 400): receipt headed `task #1: …`, the same as a finished turn's → `task #1 failed · 1 file changed (+1 −0): + hi.txt — … “undo that” puts them back`; a finished turn's head is unchanged, and a cut turn that changed no file adds no line. The pane and `crew exec` now share one rule (`turnend.rs`). 8 new tests (4 end to end), 9 mutants red. A Sonnet review found the swarm route, the default for a plain task, still headed clean: fixed here (one worker, an edit, a 400: `task #1: …` → `task #1 failed · …`; `crew exec` on the built binary: exit 0 with `✗ failed: …` on stdout as the answer → exit 1, stdout empty); two narrower leftovers queued (smith 7). Gate 9926 passed / 0 failed, 0 warnings. CI went red on the first push: on Linux the broker writes its credential store into the e2e test's project mid-task and the receipt counted it; the test keeps the store in its own home now. A `/loop` cut in its last round is covered by the rule's unit test only, not driven. GUI not driven (denied); the pane drew `failed ·` heads already, nothing drawn changed |
| 28 | ui | 91b2a06a | Shift+click extends the selection to the click, in a terminal (v0.30.50) | on a real pty pane through the calls the events make: click `beta`, Shift+click the end of `gamma` → nothing selected, nothing copied → `beta gamma` lit and copied; after a double click whole words, either way. A press of Shift reported to a program (kitty flag 8) cleared the selection and snapped a scrolled-back view → neither. Two quick clicks 2+ cells apart selected a word → two clicks. A line printed between a press and its first move put the start a line low → on its text. 14 new tests, 16 mutants red; one survives: no test sends a real key event, so that `keyroute` calls the new write path for a bare Shift is read in the code, not proved. A Sonnet review found the kitty hole, a mark whose text had left a full scrollback (it would have copied the whole history) and two untrue doc lines: all fixed. `/keys` row folded, none added (shot looked at). Built binary run in its own HOME: starts, runs a command, exits 0; the gesture itself NOT driven live (events denied). Gate 9940 passed / 0 failed, 0 warnings |
| 29 | crew | 4960ba7f | A narrower pane wraps into its blank rows, not off the top (v0.30.50) | real shells in a pty pane, 100x16 → 45 columns after four long lines of output: zsh 5 lines off the top with 9 rows blank → 0; bash 7 with 5 blank → 2, the two that do not fit; back at 100 both are as they were. Core: a typed line longer than the narrow width left a blank screen on the way back → there, cursor on it (a shell's redraw hid that one). 19 new tests, two of them randomised (1000 texts), 26 mutants red. A Sonnet review found two faults, both fixed: widening a FULL screen cut a line off the bottom to follow the cursor (upstream's, which the first draft had widened), and a scrolled-back view lost its first line when the history in it wrapped; a cursor sent off the top of the screen was found by both of us. alacritty's own 132 tests pass on the patched crate. A second Sonnet read of the fixes found no panic and no lost text; two small things queued (crew 5). One case looks worse: a command half typed on the pane's TOP row in zsh now shows its stale first copy while the pane is narrow (it used to go into the history); one row down, and in bash, the copy was on screen before too. GUI not driven (denied); nothing drawn changed. Gate 9959 passed / 0 failed, 0 warnings |
| 30 | ai | 3c6788a5 | A spent free day stops at the first refusal and says when it ends (v0.30.50) | the real spent allowance, one question through `crew exec`: 26.8 s, router timed out at 12 s, "wait a minute" → 1.9 s, "today's free requests are spent until 00:00 UTC; /model picks another provider". On a loopback stub with four free models: 23 requests in 24.6 s → 2 in 0.9 s (one for the route, one for the turn). A paid model later in the chain is still asked, a busy minute still retried. The refusal's body was captured live first, which spent the key's free requests of 2026-12-30 (UTC). 9 new tests, 17 mutants red. A Sonnet review found two faults, both fixed: a busy PAID model followed by the spent day lost its second run in a swarm, and a paid model that failed for good hid when the day turns; the walk now reports the failure that may pass, else the day. Only the free-only chain was run live (the key has no credit); mixed chains are proved on loopback. Gate 9968 passed / 0 failed, 0 warnings |
| 31 | smith | 922f31e4 | A spent budget whose last word fails ends the turn as failed (v0.30.50) | `crew exec` against a stub that refuses the last word (HTTP 400), v0.30.49 → built branch, relay and swarm: exit 0 with `Now let me run the tests: [tool budget spent …]` on stdout → exit 1, stdout empty, the reason on stderr; requests unchanged (19 and 16). In the pane: receipt `task #1: 1 file changed` → `task #1 failed · 1 file changed`, plus one error card. An empty last word, or one that only asks for another tool, counts as none too. 11 new tests (3 end to end), 22 mutants: 21 red, the last was a clause that did nothing, removed. A Sonnet review found the re-plan rule too wide (it held back a merge step that needs no tools), a CLI agent's old error shown as the reason, and three old tests that had stopped testing their names: all fixed. Four tests of the removed text fallback went with it. `sys:explore` now returns an error in this case, not a bare note. Not measured: the second run a task gets when the refusal passes and the pool has rounds left (unit test only), and a swarm of several tasks losing one this way (existing `swarmgap` code, not run). No live model run; GUI not driven (denied), nothing drawn changed. Gate 9975 passed / 0 failed, 0 warnings; run in two groups at once (crew-app, the rest), each with its own TMPDIR |

**Round 27 (smith 7): a turn whose model died says `failed` on its receipt.** The relay keeps what an
agent had written when its model dies after a tool ran, and a swarm whose worker died returns `Ok` too, so the receipt of a
half-done edit was headed `task #3: 1 file changed`, word for word a finished turn's. `crew exec` learned to
tell them apart in round 23; the pane did not. One rule for both (`broker/turnend.rs`): the LAST reply of the
task decides (not smith's notes, not a sub-agent's card), so a revision or a peer that answers after a cut one
clears it. The review found the swarm half: a dead worker says `✗ failed: …`, which neither the pane nor
`crew exec` read as no answer. The receipt's head alone changes (`failed · 1 file changed`, with how to undo it, as any failure
has): no `✗` line, because the reply above it already gives the reason. Nothing changed = nothing added.
Measured on the built broker with a stub: one write, then a 400. Rows: +1 (the receipt's lead row) on such a
turn, 0 on any other.

**Round 28 (ui 7): Shift+click extends the selection to the click, in a terminal.** Every terminal has it
(xterm, Terminal.app, iTerm2, Ghostty, kitty); in crew a Shift+click was a plain click and cleared what was
selected. Now a plain press leaves a MARK, an empty selection in the terminal core: it draws nothing, copies
nothing, moves with output and goes with the text it is on. A Shift+click let go where it went down carries
the selection (or, with none, the mark) to that cell and copies it; words stay whole after a double click,
lines after a triple. Shift+drag still starts a fresh selection, so a program that has the mouse loses
nothing. Two quick clicks on different cells are two clicks, no longer a double click. The mark also fixes
the anchor drifting when output lands between a press and its first move. The review added: a program that
asks to hear Shift itself (kitty flag 8) got it through the typing path, which clears the selection and snaps
the view, so the gesture could never work there; a bare modifier is no longer typing. Other panes: queued. Measured
through the press/release calls the events make, on a real pty pane. Rows on screen: none.

**Round 29 (crew 5): a narrower pane wraps into its blank rows, not off the top.** Every new pane narrows the ones
beside it. alacritty's reflow is anchored at the bottom of the screen, so each line that wraps pushes the top line
into the history even with a dozen blank rows under the prompt. Measured first on real panes, 100x16 → 45 columns,
four long lines of output: zsh loses 5 lines off the top with 9 blank rows below, bash 7 with 5. The blank screen
of row 5 needs a typed line longer than the new width; the shell's redraw hides it (both shells). Fix: the blank rows under the
cursor are set aside before the reflow and what the wrapping did not use is put back; widening gives them back at the
bottom, so cleared lines do not come down from the history. When wrapping used up exactly every blank row, it cannot tell
that screen from a full one, and the history fills it. In the vendored grid, not crew's wrapper: only there is
the primary screen reachable while vim is up. A screen with no blank row below the cursor is
anchored at the bottom as before, but widening it no longer cuts text off there to follow a cursor higher up.
Rows on screen: none added; the rows shown are the user's own.

**Round 30 (ai, found live in round 23): a spent free day stops at the first refusal and says when it ends.**
OpenRouter's `:free` models share one allowance per account per UTC day (50 requests, 1000 with credits). Past it
every free model answers the same 429, and crew took it for a busy minute: each of the chain's four free
models asked three times with 1 s and 2 s between, the router timing out on the way, then "wait a minute".
Captured live first (58 answers, then the refusal): `metadata.limit_source` is `openrouter_free_tier_daily` and
`metadata.headers.X-RateLimit-Reset` the reset, in ms. One reader (`provider/daycap.rs`) for the retry, the swarm's second
run, the walk and the hint: no retry, no other free rung, a PAID rung still asked. Measured: requests and seconds to
the failure, on a stub and against the real spent allowance. Rows: none; the one line's advice changes.

**Round 31 (smith 7): a spent budget whose last word fails ends the turn as failed.** When the tool budget runs out the
harness asks once more, with no tools, for the answer (`lastword`). When THAT call failed (a 429, a 400) or said nothing, the
error was dropped and the turn answered with what stood above its last tool calls plus `[tool budget spent …]`, the same note
a good last word gets: a plain receipt, exit 0, and in a swarm a "finished" worker the closing answer was built on. It now ends
as any failed call does (`Ended::Failed`), the reason opening with the spent budget. No new marker and no new reader: the relay's
card, the receipt, `crew exec` and the swarm's MISSING list all read a failure already. One cost found on the stub and cut: the
swarm planned such a task again on an empty tool pool, 10 more requests for a worker with no rounds to work in; it does not
when nothing else was waiting. Measured on the built broker with a stub:
receipt head, reply, requests. Rows: +1 (the error card) on such a turn, 0 on any other.

- When the model dies halfway through a job, the receipt now says so. If smith had already changed a file when
  the model stopped answering (a rate limit, an outage), the card of what changed was headed exactly like a
  finished job's, and the reason sat in the reply above it. It now reads `failed · 1 file changed` and tells you
  how to put it back. `crew exec` had the same blind spot when the work went to a swarm: it printed the error as
  the answer and exited 0; it now exits 1. If a retry finishes the job, the receipt stays plain. Costs one row on a failed turn and
  nothing on any other.

- Shift+click in a terminal now extends the selection to where you clicked, and copies it, as in xterm, iTerm2 and
  Ghostty. It used to clear what you had selected. With nothing selected it runs from your last click, so a long
  stretch is a click, a scroll and a Shift+click; after a double click it grows by whole words. Shift+drag still starts a new
  selection, also in programs that take the mouse. Two quick clicks in different places no longer count as a
  double click, and pressing Shift no longer drops the selection in programs that ask to hear every key.
  Costs nothing.

- A pane that gets narrower no longer loses the top of its text while half of it is empty. Opening a pane beside one
  wraps its long lines, and every wrapped line pushed the first ones up into the history, blank rows under the prompt or
  not: four long lines of output took five off the top. The wrapped lines now use the blank rows first, and give
  them back when the pane widens again. It holds for the shell under a full-screen program too, and for a view that
  is scrolled back. Widening a full pane also no longer deletes its last lines when the cursor sits higher up in a
  wrapped line. One thing to know: a long command still being typed on the pane's top row shows twice in zsh while the
  pane is narrow, as it already did on any other row.

- When OpenRouter's free requests for the day run out, crew says so at once. Every free model shares one daily allowance, but
  crew took the refusal for a busy minute: it asked each free model three times, waited in between, and after
  half a minute told you to wait a minute. It now stops at the first refusal and says `today's free requests are spent until
  00:00 UTC`. A paid model in your chain is still asked. Costs nothing on any other error.

- When smith runs out of tool calls and then cannot get its closing answer, the job now counts as failed. Crew asks the model once more
  for an answer when the tool budget is spent; if that call was refused or came back empty, you got whatever smith had said
  last, often `Now let me run the tests:`, under a plain receipt, and `crew exec` printed it and exited 0. The reply now says
  `tool budget spent (8 rounds), then …` with the reason, the receipt reads `failed`, and `crew exec` exits 1. A swarm names the part
  it lost instead of building on it. Costs one card on such a turn and nothing on any other.

### Shipped in v0.30.49 (rounds 22–26)

| Round | Lane | Merge | Title | Before → after |
|---|---|---|---|---|
| 22 | ai | 983eba3a | On OpenRouter the router gets an answer again (v0.30.49) | a route, a verdict or a pick (128–384 tokens of reply) told the model to think up to 512 → told not to. Live, free Nemotron 3.5 Lightning, the router's own prompt: empty 3 of 3 (all 128 tokens spent thinking; 2 of 2 empty with the field left out) → a route 3 of 3. `crew exec` with a fresh OpenRouter key: installed 0.30.47 made two empty router calls, then no answer, exit 1 → routed by the model, file read, right answer, exit 0 (8.4 s; one run each, and part of that is round 19's `smith`). Calls with 1024 tokens or more still think: 2 of 2 stopped at 511 and answered. Free chain: 3 of 5 rungs answered 404 → 2 rungs that answered, a throttled one, and the 404 last; NOT four vendors any more, only NVIDIA and Google. A Sonnet review caught the first cut silencing reviews and plans too. 4 wire tests, 8 mutants red. Gate 9900 passed / 0 failed, 0 warnings. Not timed as a speed-up: calls took 1.7–9.2 s. GUI not driven (denied); nothing drawn changed |
| 23 | smith | 37a64a94 | `crew exec` fails when the model died in the middle (v0.30.49) | live on OpenRouter's free chain, 3 of 3 runs the provider cut after a tool ran: exit 0, "Now let me run the tests: / stopped — the model's next reply failed …" on stdout over an untested edit → exit 1, stdout empty, the whole text and reason on stderr. Before and after on a local stub (one write, then a 429): old binary exit 0, new exit 1; a turn that finishes still exits 0 with its answer. NOT re-run live: the before-probes spent the key's free daily cap. An empty reply after tools, a `/stop` and a spend-cap stop read the same way (unit tests, not driven). 2 new tests, 8 mutants red. A Sonnet review found the neighbour left open (a failed last word, smith 7). The pane's receipt still ends clean (smith 7). Gate 9902 passed / 0 failed, 0 warnings. Nothing drawn changed; GUI not driven (denied) |
| 24 | ui | 90db12e7 | One door to the clipboard, and the tests get their own (v0.30.49) | the suite wrote to the user's clipboard 24 times a run (counted at the new door, crew-app's tests; not run on main, which would have overwritten it again) → 0: macOS's change count stood at 596 before and after a full gate. 11 places that opened it → 1, held by a test. A copy the clipboard refused said "copied" in 6 of 8 places → "clipboard unavailable" in all. 6 new tests, 8 mutants red. A Sonnet review found nothing serious (two comments, fixed). NOT driven live: the real clipboard calls are the same arboard ones, but no test reaches them now. Gate 9908 passed / 0 failed, 0 warnings. Nothing drawn changed |
| 25 | crew | bd73c365 | A terminal is never narrower than two columns (v0.30.49) | the app's own frame at a 100 px window (nav rail) with `日本語 👍` in the shell never returned: 100% CPU, past 4 GB in 2 s, killed by the probe; printing a wide character at 1 column panicked → 2 columns, the frame returns, the text is still in the buffer after widening. With the nav panel open at its default width the shell is at the floor in any window of 324 px or less (8 px cells); nothing sets a smallest window. 6 new tests, 7 mutants red, none by hanging. A Sonnet review found no missed path and one cosmetic cost, accepted: a card under 5 cells wide draws its frame a column further out. Offscreen shots at 330 and 300 px looked at. NOT driven live (denied). Found and queued: narrowing pushes text into the history (crew 5). Gate 9914 passed / 0 failed, 0 warnings |
| 26 | ai | 56c466ba | A line that says "(none)" is not remembered (v0.30.49) | a router that filled its optional lines in with `(none)` (1 of 5 live runs, round 23) left `- (none)` in `.crew/memory.md`, in front of every later task → nothing is written. Built binary on a loopback stub, two tasks each: before, the file holds `- (none)`, both working calls carry it, and the pane adds three lines for it ("remembered for every task from now on: “(none)”", a "correction noted" per task) → no file, 0 of 2 calls, 0 lines. Also: a compaction's `ruled out: (none)` went into the recall graph unasked, and `Unsure: (none)` drew a row (unit tests, not driven). No memory file on this Mac held the line. 3 new tests and 3 widened, 5 mutants red. A Sonnet review found one comment that claimed too much (fixed) and the two leftovers now queued. NOT re-run live: OpenRouter's free daily cap is spent, the Gemini key is refused. Gate 9917 passed / 0 failed, 0 warnings. GUI not driven (denied); nothing drawn changed |

**Round 26 (ai): a line that says "(none)" is not remembered.** The router is told to leave `REMEMBER:`
and `CORRECTS:` out when they do not apply; a free model writes `(none)` in them. The reader knew `none`,
not `(none)`, so it became a standing preference in front of every later task, announced as one. One
predicate (`saysnothing.rs`): the whole clause, whatever brackets, quotes or dash are round it, is a word for
nothing; "no emojis" is still a preference. The compaction's `ruled out:` lines (kept without asking) and
the `Unsure:` row had the same gap and share it. Measured on a stub router, the binary before and after:
memory file, pane lines, what the next model call carries. Rows: two fewer on such a turn, none added.

**Round 25 (crew 2): a terminal is never narrower than two columns.** The queued row said a 1-column pane
panics on a wide character. Probed: worse. SHRINKING a pane that already shows one (`日`, an emoji) to one
column never returns: the core's reflow wraps the character's halves back and forth for ever and eats memory
until macOS kills the process, every pane with it. crew asks for one column whenever a card is under five
cells wide, and the window has no smallest size: with the nav open, a window about as wide as the nav does it.
The floor is the core's own (`MIN_COLUMNS`, 2), put where a size enters: the core, the pty's spawn, a hosted
pane, and `relayout_one`, so the pane's grid says what the core holds. Not a patch to the vendored loop: below
two columns is outside what it supports. Measured by the app's own frame at a narrow window, before and after,
under a time limit. Rows on screen: none. (Alacritty holds its window to the same floor.) Step 4 of the pane
server, the user's ask, was not taken: it waits on their word on one stream per pane.

**Round 24 (ui 8): one door to the clipboard, and the tests get their own.** Eleven places open the system
clipboard themselves, so every test that drags, double-clicks or copies overwrites whatever the user had
copied, once per gate, and a test that pastes would read it. `sysclip.rs` becomes the only file that
names `arboard`: `text`, `put`, `image`; under `cfg(test)` they answer from a slot on the test's own
thread, so a test can also assert WHAT was copied. Behind it, visible: six of the eight copies that report
ignore the clipboard's answer and say "copied" when it refused; all of them now ask. Measured without touching
the clipboard: macOS counts its changes (`NSPasteboard.changeCount`), read before and after a full gate.
Rows on screen: none. (ui 7, Shift+click, was designed first and is its own round: see the queue.)

**Round 23 (smith): `crew exec` fails when the model died in the middle.** Live, 3 of 3: smith edits a
file, the provider refuses the next call (rate limit), and the run prints "Now let me run the tests: /
stopped — the model's next reply failed …" on stdout with exit 0, so a script takes an untested edit for
a finished fix. `[error]` is seen (round 19), but the partial answer after it clears it. One predicate
beside the two writers of that line (`toolround`), read by `execevent`: such a reply is not an answer
(exit 1, whole text on stderr, stdout empty). A full answer after it (a judge's revision, a peer) still
exits 0. Measured on a stub: one tool round, then a 429; before = the binary of 9691167d. Rows: none.

**Round 22 (ai): on OpenRouter the router gets an answer again.** A call that does not stream told
OpenRouter to THINK, up to 512 tokens, even when its whole reply had room for 128 (the router, a
skill pick) or 384 (a judge). The free head model spent the lot thinking and answered nothing: 3 of 3
live, and 2 of 2 with the field left out. `thinking::opt_in` now takes the reply's room: no bigger
than the budget, and the call is told `reasoning: {enabled: false}`, whatever `CREW_THINKING` says.
Reviews, plans, the advisor and every streamed turn have the room and think as before (the first cut
silenced them too; the review caught it). A model that must think refuses with a 400 and is asked
once more without the field, so it can still come back empty (queued). The free chain is refreshed
from live calls: three of its five rungs answered 404. Rows on screen: none.

- On an OpenRouter key, crew decides how to handle your message again instead of guessing. It asked
  the model to think before it named a route, in a reply with room for 128 tokens; the free model
  spent all of them thinking and said nothing, so every message paid for a routing call and got the
  default. Those small calls (the route, a skill or tool pick, a judge's verdict) now say not to
  think. Reviews, plans and the replies you watch still do. The free fallback models are current
  again too: three of the five no longer answered. Costs nothing.
- `crew exec` no longer calls a half-done job a success. When the model died after smith had already
  changed a file (a rate limit, an empty reply) or a stop cut the turn, it printed whatever smith had
  said last, "Now let me run the tests:", as the answer and exited 0, so a script or a CI job took an
  untested edit for a finished fix. It now exits 1, keeps stdout empty and puts the reason on stderr.
  A run that recovers and finishes still exits 0. Costs nothing.
- Crew no longer says "copied" when nothing was. If the system clipboard refuses a copy, six of the eight
  ways to copy (a selection, the screen, the scrollback, `/copy out`, `/pwd`, a code block) said it had
  worked, and the next paste gave you something older. They now say "clipboard unavailable". And crew's own
  test suite stopped writing to the clipboard of whoever runs it. Costs nothing.
- Making the window very narrow no longer freezes crew. With the nav open, a window dragged down to little
  more than the nav's width left a shell one column of room, and if that shell showed a wide character (日, most
  emoji) crew stopped answering and took gigabytes of memory until macOS killed it, with every pane in it. A
  terminal now never goes under two columns, the least a wide character needs. Costs nothing. (Alacritty holds
  its window to the same floor.)
- Crew no longer remembers "(none)". For a plain request, a router model sometimes wrote "(none)" where it was
  meant to leave the line out, and crew kept it: "remembered for every task from now on: (none)", a line in
  `.crew/memory.md` sent with every later task, and a correction to keep or forget that said nothing. A line
  that only says none, whatever brackets or quotes it wears, is now no memory at all; "no emojis" still is
  one. If your `.crew/memory.md` has a `- (none)` line, delete it. Costs nothing.

**Found in round 1 — checked round 5, not a bug:** `CREW_SUBSCRIPTIONS=0` gates only the
signed-in-provider rung; installed CLIs still join the relay (`discover::roster_with` →
`agents::append_installed`), as `e2e_auth.rs` asserts and CREW.md documents. Probes need a PATH
without `claude`. With an invalid/empty API provider the chain fell to the `claude`
CLI despite `CREW_SUBSCRIPTIONS=0`, and that run wrote memory into `~/.claude/projects/<scratch>`
(deleted). Probes must not use a scratch dir that the claude CLI will adopt; check the rung switch.
An old unmerged `feat/sys-know` (517253ce, 2026-11-30, prunable worktree `../crew-close`) was the
base of this round; it can be deleted once the worktree entry is pruned.

### Rounds 1–21

**Round 18 (ai): a model with a shutdown date says so again.** The vendor sweep was five weeks old.
Two reads of the vendors' own pages (2026-12-28) found: Alibaba retires `qwen-max`, `qwen-plus`,
`qwen-flash` and `qwen3-coder-flash` on 2027-03-01 and takes no NEW account on them from 2026-12-30,
so crew's whole default DashScope chain would answer a new key with a refusal; Google replaced
`gemini-4-argon` on 2026-12-15; `gemini-3.8-flash` doubles on 2027-01-01; Fable 5.2 cache reads cost
$0.20, not the $0.80 crew billed. The dated rows go in `sunset.rs` (the picker badges them, smith
says it under a reply from 14 days out); a vendor that names no replacement gets no invented "next";
the two prices are fixed; the DashScope chain ends on `qwen3.8-max` (measured live, tools included,
2026-09-29), reached only when the three before it refuse. The head stays `qwen-max`. Measured by
rungs with a date, catalog rows badged, and tests + mutants. Rows on screen: none added.

**Round 19 (smith, spent on the ai queue's top row): smith answers the first question itself.**
With an API key, no agent CLI and no saved agents, the roster is empty, and nine doors end there: a
reply, a plan, a goal, a loop, a fan, a commit, a PR, a review and a standup all print "No specialists
yet" (a reply after paying for the router). The pane's first card says "No agents available", asks
for a key the user already gave, and its footer says "no agents". One built-in agent, `smith`, joins
in `discover::roster_with` when a provider resolves and nobody else is there; saved agents, manifests
and CLIs still outrank it, and it is never written to the store. An election with one candidate stops
asking a model whom to pick. Measured by the built binary on a loopback stub (exit code, calls, roster
event), one live question, tests + mutants. Rows: the card's key advice goes; nothing is added.

**Round 20 (ui): a selection drag that reaches past the pane.** Checked against every other
terminal: in crew a drag stops at the last cell it saw inside the pane, so text longer than the
screen cannot be selected by mouse, and a drag that slips off an edge comes up short. Now a held
drag keeps going: the end follows the pointer, held to the pane's nearest cell; above the first row
or below the last a TERMINAL scrolls, one row per 50 ms at the edge and one more per row further
out (cap 10), and the wheel under a held drag carries the end along. `dragscroll.rs`, one call in the
poll tick; nothing runs without a held drag and nothing repaints once the buffer's end is reached.
Behind it, an older fault: crew kept the anchor as a grid line that output moves, so a line printed
mid-drag shifted the start; it moves with alacritty's own selection now (a line count, the first
try, was wrong for the alternate screen, a taller window and a scroll region: review). Transcripts and viewers
select by screen cell, so they get the clamp, not the scroll (queued). Measured on real `/bin/sh`
panes: lines copied by a drag held at the edge of a 37-row pane. Rows on screen: none.

**Round 21 (crew, the user's open ask): pane-server step 3b-ii, `crewd` opens the door.**
A resident `crew daemon` hosts terminals: `HostOpen`, `HostList`, `HostClose` as JSON lines, and
`Attach`, whose connection becomes the pane's stream (round 17's `serve_pane`). They are served on
the connection's own thread (`daemon/host.rs`, a `Door` in front of the request loop), so an attach
never waits for the daemon's 250 ms beat or a channel poll. A lock file beside the socket is the second hijack guard:
two daemons starting together cannot both bind. Found on the way: `crew daemon run` never ran the
login-shell probe, so `hydrated_env()` there was launchd's bare PATH, for the agent sessions it
already runs too. Measured with the built binary: PATH under a bare environment, same `$$` after the
client is killed, key → echo through the daemon. No CLI verb (phase 2). Rows on screen: none.

### Shipped in v0.30.48 (rounds 16–21)

(Rounds since v0.30.47. Rounds 11–15 shipped in v0.30.45. The harness writes the CHANGELOG from
`git log`; these paragraphs are the house-voice draft for it.)

- (Not user-visible yet; for the notes.) The pane server's next piece: a pane that keeps running
  when nobody is looking at it. Crew can now host a terminal that viewers join and leave: each
  newcomer gets the screen, scrollback and modes as they are, then live output, and a viewer that
  stops reading costs at most 8 MiB and catches up in one step instead of replaying what it
  missed. Joining in the middle of an escape sequence no longer garbles the screen. Costs nothing
  until the server lands. (tmux/zellij re-attach; Rex's server.)
- (Not user-visible yet; for the notes.) The pane server's next piece: watching a running pane
  through a socket. The pane sleeps until its program prints, so an idle one costs nothing, and a
  key comes back through the socket in about 0.3 ms. A viewer that stops reading, leaves mid-word
  or sends nonsense is dropped or caught up without the program noticing, and Ctrl+C gets past a
  flood. Costs nothing until the server lands. (tmux/zellij; Rex's server.)
- Models that are about to be switched off say so. Alibaba retires `qwen-max`, `qwen-plus` and
  `qwen-flash` on March 1 and stops taking new accounts on them on December 30, and those three were
  crew's whole default DashScope chain, so a new key would have got nothing but refusals. The
  chain now ends on `qwen3.8-max`, which has no end date, and `/model` marks every dated Qwen, GPT
  and Gemini row; when a vendor names no replacement, crew doesn't guess one. Two prices are
  right again: cache reads on Claude Fable 5.2 were counted at four times their cost, and Gemini
  3.8 Flash doubles on January 1. An account that still has the old models sees no change and
  pays nothing extra; a new one pays three refused calls before each answer. (Vendor deprecation pages.)
- Your first question gets an answer. With an API key but no agent CLI and nothing saved yet, crew
  paid to route a plain question and then said "No specialists yet"; plans, reviews and commit
  messages ended the same way, and the pane asked for the key you had just given it. Now smith
  answers itself until a swarm has saved specialists for the project. `crew exec` no longer prints
  a refused API call as the answer with exit 0: it goes to stderr and the exit code is 1. With
  one agent on the roster, crew stops asking a model which one to pick. If you already have agents
  or a CLI installed, nothing changes. (Claude Code and Codex answer from the first line.)
- Select more than a screenful with the mouse. A drag used to stop at the last character it saw
  inside its pane, so a long log could not be selected past the screen, and a drag that slipped off
  the edge came up short. Now the end stays on the nearest character wherever the pointer goes, and
  holding it above the first row or below the last of a terminal scrolls the history under it, twenty rows
  a second at the edge and faster further out, until you let go or the buffer ends. Costs nothing
  without a held drag. Chats and viewers get the edge, not the scrolling, for now. (xterm,
  Ghostty, iTerm2, Alacritty.)
- A selection keeps its start when output arrives while you are still dragging. Each line printed
  used to push it one line further down the text. (Alacritty, whose selection moves with its text.)
- `crew daemon` finds your tools when it starts at login. It never asked your login shell for its
  PATH, so an agent session under launchd could miss every command line tool you installed. It asks
  now, before it answers anyone, and starts about a second later for it. Started from inside a crew
  pane, it no longer passes that pane's name on to what it runs. Two daemons started at the same
  moment can no longer both take the socket, and crew's sockets are yours alone whatever your umask.
- (Not user-visible yet; for the notes.) The pane server's next piece: `crew daemon` hosts
  terminals. A client opens one, leaves, even by crashing, and the next one finds the same shell with
  the same screen; a key comes back through the daemon in under half a millisecond. macOS and Linux.
  Costs nothing until the app uses it. (tmux/zellij; Rex's server.)

**Round 17 (crew, the user's open ask): pane-server step 3b-i, a hosted pane on a stream.**
Step 3b splits again: this round does everything on one stream, 3b-ii gives it a door in `crewd`
(registry, hello, `flock`). The pane gets a thread that owns it and sleeps until the pty's reader
wakes it, so an echo waits on no poll. A client's writer PULLS (writes a batch to the socket, then
asks for the next), so what a stalled client is owed stays in `HostedPane`'s capped queue. One
stream per pane, not one per GUI as the plan had it: a flood in one pane cannot sit in front of
another's echo. The user sees nothing yet. Measured over a real socketpair with `/bin/sh` panes:
the wake (idle tick set to minutes), a stalled client's cost, same pid and core after a rejoin,
frames cut at every byte, echo p50/p99 in release. Rows: none.

**Round 16 (crew, the user's open ask): pane-server step 3a, a hosted pane its clients can leave.**
Step 3 is too big for one round: this one takes the half that needs no socket. `HostedPane`
(crew-term) owns the program and answers its queries whether or not anyone is attached, and keeps
one queue per client: snapshot first, then output, resizes at their place in the stream, and the
exit once. A client that stops reading is capped (8 MiB) and gets ONE snapshot when it reads
again. The snapshot's tail comes from `Tail`, fed as the bytes go by; round 12's `pending_tail`
read the stream from byte 0 and disagreed with the parser. Measured by real `/bin/sh` panes (same
pid, identical core), cuts at every byte of 18 awkward streams, and mutants. Rows: none; nothing
uses it until 3b/4.

### Log of rounds 1–15

| Round | Lane | Merge | Title | Before → after |
|---|---|---|---|---|
| 1 | ai | 60ec675d | `sys:know`: the agent asks memory about a name (v0.30.43) | mid-task no way to ask the graph; Known: line ≤3 entities, 2 files each, once → on demand: kind, said-status, turn count + newest 3 requests with age, files, company, ≤1200 chars; a miss lists ≤4 names memory holds. Gate 9681 passed / 0 failed, 0 warnings; 4 mutants red (miss list, tier, dispatch arm, unseen issue); know tests green on CI (Coverage job). Live probe NOT run: Gemini key invalid ("API key not valid"), OpenRouter free tier answers empty, and the chain then falls to the `claude` CLI even with `CREW_SUBSCRIPTIONS=0` (worth a look) |
| 2 | smith (spent on red CI) | e0574c4a, ef43e8f1 | main's CI green: Linux bash fallback, Windows-absolute fixtures, LF skill guide (v0.30.43) | CI 2 failed, Windows 9 failed (red since 455c6679) → both green at ef43e8f1. Local gate 9681 passed / 0 failed, 0 warnings. The bash branch was forced locally on macOS (13/13 session-file tests). Windows cross-check impossible here (`ring` needs MSVC headers). A Sonnet review caught a 3rd `/work` test passing for the wrong reason on Windows (fixed, ef43e8f1). Not a smith feature: the smith queue is untouched |
| 3 | ui | c20470ad | Typing hides the pointer; the mouse brings it back (v0.30.43) | the arrow/I-beam stayed over the text being typed into → a typing key (not a bare modifier, not a Cmd/Ctrl chord, not synthetic, only while the pointer is over crew) hides it; a real move, press, wheel, leaving or blur shows it. Gate 9685 passed / 0 failed, 0 warnings (crew-app 5772/0 again after the review's `cursor_in` guard); 6 mutants red. Platform call (`set_cursor_visible`) NOT driven live: `window` is None in tests and screencapture is denied. A Sonnet review found no defect; its one plausible case (key typed while the pointer is over another app) is guarded, though winit's macOS source shows the hide is a cursor rect over crew's view only (`view.rs` `reset_cursor_rects`), so it could not leak. Whether the rect hides before the next move is unverified live (Alacritty's `hide_when_typing` uses the same call). Full workspace gate ran before the guard; after it, crew-app tests + workspace check + clippy |

| 4 | crew | 76a94c70 | A drag after a double/triple click widens by word or line (v0.30.43) | double click took the word, dropped the drag: moving selected nothing more, and with 2+ panes the drag picked the card up and swapped panes (reproduced: test red on main's code, uid 2 ≠ 1) → the drag stays armed; ends snap to whole words/lines both ways; a jitter in the word keeps the word; no card pick-up. 5 in-process tests on a real `/bin/sh` pane through `build_frame()` cells; 2 mutants red (old `drag = None`: 4/5 red; `sel_start` on the first move: 4/5 red). Gate 9691 passed / 0 failed, 0 warnings, after the last edit. A Sonnet review found no bug (added the `linkhover` guard it suggested). Chat/viewer panes: inert drag, not yet widening |

| 5 | ai | cbf70944 | Recall shows the newer of two near-equal memories (ontology 3b, recency half) (v0.30.43) | recency broke only exact float ties; on a scratch copy of this repo's graph (38 turns) 29/38 requests cleared >4 turns and 16 cut a turn within 20% of the 4th that was 7+ days newer → order is score × (1 + 0.25 × 0.5^(age/30 d)), age from the newest hit; floor untouched. Same graph: 7/38 top-4 sets change (8 turns swapped), mean age shown e.g. 65 → 43 d. 4 tests; 2 mutants red (plain score order: 1/4; inverted decay: 3/4). Gate 9695 passed / 0 failed, 0 warnings. A Sonnet review found no defect (2 doc nits fixed, test margin widened 0.5% → 2%). No live probe: no model call in the path |

| 6 | smith (user's ask) | 0dfdc16c | A todo's issue says where the work is: in progress, in review (labels; boards next) (v0.30.44) | an agent-run todo's issue showed nothing until it closed → each pass's existing `gh issue view` (widened: linked PRs, labels, board items) steps an open issue to `in progress` (run) or `in review` (a PR that closes it), forward only, past the stage crew last set (`TodoIssue.stage`); a label/board Status that already says it is recorded, not written; issues on a board untouched; a token with no `read:project` falls back to the old view (stage off, sync unchanged — the Sonnet review's catch). 7 pure tests; 4 mutants red (stored-stage guard, PR test, board guard, shown check). Gate 9702 passed / 0 failed, 0 warnings, re-run after the last edit (the fallback). Read-only gh probes on rdactd: #848 prs=1, #757 board ["Done"]. Label create/edit NOT driven live (no writes to real GitHub in an unattended round) |

| 7 | ui | a9fc167c, 70c9e598 | A drag after a double/triple click widens by word/line in every pane (v0.30.44) | chat/Far/settings panes kept the double click's word and ignored the drag (`select.rs` returned early) → each move selects the origin word/line (recomputed from the press cell) joined with the one under the pointer, anchor inside the origin; a separator/blank takes the bare cell; a blank origin stays inert. 8 pure tests + 5 app tests on a Far pane through `build_frame()` cells (copied text = washed glyphs); 4 mutants red (inert return 3/12, backward lo/hi 4/12, bare-cell origin 9/12, scroll drop 1/1). A Sonnet review caught 2: a same-cell move rebuilt the transcript's cells (now skipped via `Drag.at`) and a wheel mid-drag widened from stale coords (the drag now ends). Gate 9715 passed / 0 failed, 0 warnings, after the last edit. Nothing new drawn, so no shot; the live drag was NOT driven (screencapture denied), the hit path is proven in-process. Far-pane app tests unix-gated (70c9e598: they spawn `/bin/sh`) |

| 8 | crew | 700ee7ca, 23d40c4a | A password prompt turns on Secure Keyboard Entry (macOS) (v0.30.44) | `sudo`/`ssh`/`read -s` passwords typed into crew were readable by any app's key event tap → while crew is focused and the focused pane's pty reads a line with echo off (`ICANON` on, `ECHO` off; zle/readline prompts have both off, so never), crew holds `EnableSecureEventInput`; edges only (balanced), blur lets go. Checked each 16 ms poll tick (the Sonnet review's catch: `read -s -p` prints before echo goes off, so a frame-only check was one key late). 2 crew-term tests (real `/bin/sh`: `sleep` false, `stty -echo; sleep` true) + 2 app tests (edge calls `[on, off, on, off]` through blur/focus/end); 4 mutants red. Gate 9719 passed / 0 failed, 0 warnings, after the last edit. The Carbon call itself NOT driven live (tests count calls; no way to read another process's secure-input state unattended). Windows CI red on 76da9470 (the app tests import the unix-only pane fixture); unix-gated in 23d40c4a |

| 9 | ai | d5d72cd1 | `CREW_SYS_MODE=workspace` fences the shell too (macOS) (v0.30.44) | workspace mode fenced only the file tools; `sys:run`/`sys:spawn` ran plain `/bin/sh` and could write anywhere (CREW.md: "not an OS sandbox") → under the mode on macOS both run in `sandbox-exec`: writes refused outside the canonical cwd, `/private/tmp`, `/private/var/tmp`, `/private/var/folders`, `/dev`; reads + network open; an unresolvable cwd fences closed; a refused `sys:run` write says where it may write. 5 real-`sandbox-exec` tests (inside ok / outside refused + file absent / reads + temp ok / plain shell unfenced / literal escaping / hint); 5 mutants red (deny→allow, temp roots dropped, empty profile, hint inverted, no escaping). `cargo check -p crew-term`, `git status`, `npm --version` run fine under the profile by hand. Gate 9724 passed / 0 failed, 0 warnings, after the last edit. A Sonnet review found no blocker; took its fail-closed root, `/var/tmp` and name fixes. Not covered: `sys:logs` output gets no hint; the env → fence wiring (`root()`) has no test (process-wide env); no live probe (no model call in the path) |

| 10 | smith (user's ask) | c9489c5f | A boarded issue's card moves to In progress / In review (v0.30.44) | an issue on a Projects v2 board got no stage at all (round 6 left boards alone) → on a stage edge one GraphQL read (item, project, Status field, options in column order, current option) and `updateProjectV2ItemFieldValue` to the board's own In progress / In review option, on every board, only from a column LEFT of it or none (Done, a QA column to the right, an unlisted option: stay); a board without the column is logged once; tried once per issue+stage per run; a failed write still tries the other boards, then errs (stage not recorded); a blind token (no `read:project`) takes no step. 6 pure `pick` tests on the rdactd probe shape + the decide tests; 8 mutants red (order `>=`→`>`, unknown-column leave, Done-as-column, blind guard, Board→Label, shown-before-board, null-project skip, …). Read-only probes: the exact READ query on rdactd#757 (Done) and trinverse/jessi#55 (org board "Flourish Forward", In progress); mutation input/payload types by introspection. Gate 9730 passed / 0 failed, 0 warnings, after the last edit. A Sonnet review caught 2 real faults (one board's Status recorded the stage and froze the others; the first failed write stopped the rest), both fixed. The mutation NOT driven live (no writes to a real board unattended) |

| 11 | ui | 7ab80f5c | A password prompt's card says `secure` while Secure Keyboard Entry is held (v0.30.45) | the round-8 hold was silent: nothing said crew had taken secure input → the holding pane's top border says `secure` (accent, bold) ahead of the status badges, from `app.secure_input` + `app.focused` (`secure_pane()`, one reading for draw and hold); a zoomed card rebases the index; a card too narrow drops the word and keeps its legend; the hold's edge now asks for a frame. Unread/clock draw loops folded into one `word()` helper. 3 tests (real `/bin/sh` `stty -echo; sleep` through `build_frame()` borders: on, input-bar focus keeps it, blur drops it, read over drops it; grid 2 panes + zoomed = exactly 1 card; narrow/accent/bold/order on `pane_card`); 5 mutants red (never draw, grid gets None, zoom unrebased, no floor, always-on). Offscreen shots looked at: glass-night over lavender and neon-dark, word legible. Gate 9733 passed / 0 failed, 0 warnings. A Sonnet review found no blocker; left as is: on a pane-focus change the badge can sit on the new pane for ≤1 poll tick (16 ms) until the check re-runs, the same lag the hold has. Not driven live (screencapture denied) |

| 12 | crew (user's ask) | daf26da6 | Pane server step 2: the VT snapshot and its time-set cap (v0.30.45) | the serialiser lived only on the unmerged spike, ignored tests run with env flags, no cap → crew-term `HeadlessTerm::snapshot(cap, tail)`: flushes a held 2026 update, writes the state with the newest whole logical lines that fit, appends the parser tail; `SNAPSHOT_CAP` 4 MiB. Release, this Mac: 50k worst lines (101 MB) → 4.19 MB, write 25 ms, feed 116–122 ms alone (145 ms under parallel tests), budget 150; typical 50k (3.7 MB) untrimmed. Round trip un-ignored on 12 synthetic streams (debug 40 cuts + sampled mid-sequence, ~30 s; release 400, clean); 5 cap tests + two-cores (theme lock). 11 mutants red (fg colour, alt switch, tail, sync flush, mid-line cut, straddling line, budget ignores fixed, trimmed +1, overshoot, cursor shift, …). Gate 9740 passed / 0 failed, 0 warnings. A Sonnet review found no bug; its cursor gap (cap tests skipped the live cursor) fixed. Not driven live (no server yet: step 3) |

| 13 | ai | 1d9e5a8f | A whole-file write over a file changed since the task read it is refused (v0.30.45) | `readset` kept THAT a task read a file, not what it saw: read → another task / formatter / the user changes it → `sys:write_file` put the stale picture back, "success" → each entry holds size + mtime; a moved stamp refuses the write ("changed since this task read it — read it again"); the task's own `sys:edit` refreshes it only if the file had not changed before the edit (else stale until a re-read). Costs one `stat` per read/write/edit. 3 new surface tests (two tasks, same-size change by mtime, own edit vs edit over a foreign change); 5 mutants red (stamp ignored 3/9, no mtime, no edit refresh, no poison, refresh clears poison). Gate 9743 passed / 0 failed, 0 warnings, after the last edit. A Sonnet review caught 1 real fault (an edit over a foreign change re-stamped it and laundered the clobber; fixed with the STALE stamp); left as documented: a post-tool formatter hook makes the next whole write need a read; workers inside ONE task share one set (no lock between them). No live probe (no model call in the path). Worktree isolation (ai row 5) re-sized L |

| 14 | smith (spent on round 13's other half) | b84071df | An edit on a file that changed since the read says so (v0.30.45) | `sys:edit` on a file changed behind the task (a command, a hook, another task, the user) went quietly: a miss read as a bare "`old` is not in the file", a hit landed on unseen lines, and only a later whole-file write learned of it → the first such edit's result (Ok or error) carries "note: <path> changed since this task read it … read it again (sys:read_file)", decided in `check` before the edit with the STALE poison; once per change, a re-read re-arms; own edits and never-read files stay quiet. 2 surface tests (+ the write still refused after a noted miss); 5 mutants red (every edit, Ok-only, own edit noted, never, no poison). Gate 9745 passed / 0 failed, 0 warnings, after the last edit. A Sonnet review found no fault; left as is: a post-tool formatter hook makes the task's next edit carry the note (true, and names hooks), and workers in one task share the set (a race window can give a false note). No live probe (no model call in the path) |

| 15 | ui | 509e7db9 | Bold is bright: `bold_is_bright` draws bold colours 0–7 in the bright slots (v0.30.45) | `ESC[1;31m` drew slot 1, only heavier; nothing offered the old reading → `bold_is_bright = true` (default off; config + Settings → CANVAS checkbox) lifts a bold, not-dim fg from slot 0–7 (named or indexed) to 8–15 before resolution, so OSC 4 still wins; truecolour, 16–255, underline colour, cursor and the VT snapshot untouched. Measured: 160/160 slot×palette drawn colours change with it on (20 palettes × 8); offscreen shots looked at (dark: bold row = bright row; light: the paler bright slots, still floored) and the settings form at 3 widths (one row added to CANVAS). 5 tests (3 pure `lift`, a load round-trip, publish → `HeadlessTerm` cells); 4 mutants red (clamp drop, publish drop, dim-bold guard, lift off in `pair`). `theme_test_guard` saves/resets/restores the flag. Gate 9750 passed / 0 failed, 0 warnings. A Sonnet review found no code defect; its one doc catch (CREW.md's CANVAS sentence) fixed. Not driven live (screencapture denied) |
| 16 | crew | 904eca92 | A hosted pane its clients can leave and rejoin (pane server 3a, v0.30.48) | nothing could host a pane without a window; the old tail scanner made 45 bad cuts over 6 of 11 awkward streams → `HostedPane` with a queue per client (8 MiB cap, then one snapshot), `Tail` with 0 bad cuts. Not user-visible; `crewd` serves it in 3b. The unattended session was killed before its gate reported: gated and merged by hand 2026-12-28, 9841 passed / 0 failed, 0 warnings |
| 17 | crew (user's ask) | 9f93481e | A hosted pane served to one client over a socket (pane server 3b-i, v0.30.48) | a hosted pane had to be pumped by hand and had no wire → `PaneHandle` (its own thread, asleep until the pty's reader rings), `serve_pane` (one client, one Unix stream, the writer pulls), binary frames. Release, this Mac: key → echo through the socket p50 0.28 ms, p99 0.45 ms (budget 2 ms); a client that stops reading during 5 MB gets < 1.5 MB and catches up by snapshot; same pid and identical core after a rejoin. 13 tests + 1 ignored timing, the threaded ones clean 12/12 repeats; 13 mutants red. The tests caught a settle wait any message could cancel (a program hung on its question); a Sonnet review caught 4 real faults, all fixed: closing left a stalled client's threads behind, a 1-column size panics the core, Linux's ECONNRESET passed for an error, a test that could hang. Left as is, in the plan: what a client SENDS (keys, resizes) is uncapped; the reset arm has not run on Linux here. Gate 9854 passed / 0 failed, 0 warnings. Live: an isolated dev crew driven by `crew pane` (200k-line flood, output after 3 s idle, typing) runs on the changed reader thread; the server itself is reachable by nothing until 3b-ii |
| 18 | ai | 8efeac65 | Models with a shutdown date say so; the DashScope chain ends on one without (v0.30.48) | vendor facts 5 weeks old: 0 of 3 default DashScope rungs dated though all 3 retire 2027-03-01 and refuse new accounts from 2026-12-30 → 3 of 3 dated, `qwen3.8-max` (no date) added last; catalog rows badged 7 → 13; a vendor that names no replacement gets none invented. Prices: Fable 5.2 cache read $0.80 → $0.20/M, `gemini-3.8-flash` $0.75/$3.75 → $1.50/$7.50 (its 2027-01-01 rate, high for 4 days). Built binary against a local stub that refuses the 3 as DashScope does: old chain ends in the error, new chain answers (stream, 24 tools) and says "fell back to qwen3.8-max"; costs that account 3 refused calls per request. 3 new tests, 6 mutants red; `/model qwen` shot looked at. Gate 9857 passed / 0 failed, 0 warnings. A Sonnet review found stale comments (fixed) and the cheap-model cost (queued). NOT checked on real DashScope (the user's account 403s every model) |
| 19 | smith (spent on the ai queue's top row) | 173fac45 | Smith answers the first question itself (v0.30.48) | an API key with no saved agents and no agent CLI had an empty roster: 9 single-agent doors (reply, plan, goal, loop, fan, commit, PR, review, standup) said "No specialists yet", and the pane's card and footer asked for a key already given → one built-in agent, `smith`, on that roster only. Built binary on a stub: `crew exec` exit 1 with nothing after 1 paid call → exit 0 with the answer after 2; roster event 0 agents → 1. Live on OpenRouter: exit 1 → reads the file, right answer, exit 0 (17.7 s and 8.7 s, mostly the free router model timing out). Also: `crew exec` printed `[error] …` / `[stopped] …` as the answer with exit 0 → stderr, exit 1 (live, refused Gemini key); an election with one candidate makes no model call (was 1); `@smith` once a cast took over is routed, not handed to the first specialist; a provider pinned without its key says so. 10 new tests, 11 mutants red. A Sonnet review found the `@smith` dial and the wrong text (both fixed); left as is: `@smith+coder` after a cast took over still goes to the first specialist, and where `.crew/` cannot be written the pane lists the cast while the roster on disk is still smith. Gate 9867 passed / 0 failed, 0 warnings. NOT driven in the GUI: the card and footer are read from the roster event and existing tests |
| 20 | ui | d31e90f1 | A selection drag past the pane's edge scrolls (v0.30.48) | a drag stopped at the last cell it saw inside its pane, so at most one screen could be selected by mouse (by construction: `selection_drag` returned once the pointer was outside; no before-run) → the end holds to the nearest cell, and past a terminal's first or last row the poll tick scrolls: 68 lines copied from a 37-row pane after 1.6 s at the edge (31 rows scrolled, 50 ms a row; cap 10 rows a beat). No frames at the buffer's end, without a held drag, or unfocused. Also: output mid-drag no longer shifts the selection's start. 19 new tests, 18 mutants red. A Sonnet review found 8 faults in the first cut: the anchor's line count (alternate screen, taller window, scroll region), a slow clock, no grace, drags kept by index, an unfocused window (fixed); the rest queued (ui 6). The rework was not re-read by a reviewer. NOT driven live: this session may not post mouse events; the built app only smoke-tested (`pane run`/`capture`). The one line in `poll_panes` has no test (dead-code warning if removed). Gate 9886 passed / 0 failed, 0 warnings |
| 21 | crew (user's ask) | eb02e414 | `crew daemon` hosts terminals that outlive their clients (pane server 3b-ii, v0.30.48) | a hosted pane could be reached by nothing → `HostOpen`/`HostList`/`HostClose` and `Attach` on the daemon's socket, served on the connection's own thread. Built binary (debug, this Mac): login shell keeps its pid after its client is killed with -9; key → echo p50 0.07 ms, p99 0.31–0.37 ms (budget 2 ms); two daemons started at once leave exactly one, 6 of 6 (lock file); none of the 3 programs outlives a daemon killed with -9. Also: `crew daemon run` never ran the login-shell probe, so its agent sessions had launchd's PATH → login PATH, for a start 1.2 s in (up to about 4 s with a slow rc file); it passes on no `CREW_PANE` it inherited; sockets 0755 → 0600. 10 new tests, 11 mutants red. A Sonnet review found 7 faults, all fixed (a hosted shell's `crew pane` would have acted on the app's pane of the same number; a bad `cwd` ran the command in `$HOME`; the test daemon fired the user's reminders); the rework was not re-read by it. Windows: neither hosting nor the lock, refused by name; compile-checked, tests included. Live: an isolated app driven over its moved ask socket (`pane run/send/capture`). The app uses none of it until step 4. Gate 9896 passed / 0 failed, 0 warnings |

**Found in round 1 — checked round 5, not a bug:** `CREW_SUBSCRIPTIONS=0` gates only the
signed-in-provider rung; installed CLIs still join the relay (`discover::roster_with` →
`agents::append_installed`), as `e2e_auth.rs` asserts and CREW.md documents. Probes need a PATH
without `claude`. With an invalid/empty API provider the chain fell to the `claude`
CLI despite `CREW_SUBSCRIPTIONS=0`, and that run wrote memory into `~/.claude/projects/<scratch>`
(deleted). Probes must not use a scratch dir that the claude CLI will adopt; check the rung switch.
An old unmerged `feat/sys-know` (517253ce, 2026-11-30, prunable worktree `../crew-close`) was the
base of this round; it can be deleted once the worktree entry is pruned.

### Drafts of rounds 11–15

(Rounds since v0.30.44, which shipped rounds 6–10. The harness writes the CHANGELOG from `git log`;
these paragraphs are the house-voice draft for it.)

- When crew turns on Secure Keyboard Entry for a password prompt, the pane now says so: its top
  border reads `secure`, in the accent, for as long as the prompt waits, and the word goes the
  moment crew lets go (the prompt ends, or crew loses focus). Until now the shield was invisible,
  so nothing explained why another app's hotkey went quiet for a moment. It costs six border
  columns while a password prompt waits and nothing otherwise; a card too narrow for it keeps
  its name instead. (Ghostty's secure-input lock badge.)
- (Not user-visible yet; for the notes.) The pane server's groundwork: crew can now write a
  terminal back out as the bytes that rebuild it — screen, scrollback, cursor, modes — so a window
  that attaches to a running pane sees exactly what was there. A long, colourful history is cut to
  its newest lines so the attach stays near 120 ms (4 MiB); a usual 50,000-line session goes whole.
  Costs nothing until the server lands. (tmux/zellij re-attach; Rex's `capture --format vt`.)
- An agent no longer writes a file back from an out-of-date read. Crew already refused to replace a
  file the task had never read; but a read at minute one, then another task, a formatter or you in
  your editor changing the file, then a whole-file write at minute five put the old picture back
  over the new bytes, and said it succeeded. Now crew remembers each file's size and modification
  time as the task last saw it and refuses that write with "changed since this task read it — read
  it again"; the task's own edits keep its picture current, unless the file had already changed
  under them. It costs one `stat` per read, write and edit, and nothing on screen. (Claude Code's
  "file has been modified since read".)
- An agent now hears when a file changed under it. When a command, a formatter hook, another task
  or you in your editor changed a file after the agent read it, its next `sys:edit` there went through
  quietly: a miss looked like a typo, a hit landed next to lines it had never seen. Now that edit's
  result, success or failure, adds one line, "changed since this task read it … read it again", once
  per change. It costs nothing when no file moved, and nothing on screen. (Claude Code's "modified
  since read" reminder.)
- Bold text can now mean bright, the way older programs expect. Many prompts, `ls` colour
  schemes and tools like irssi and mutt say "bright red" as bold red (`ESC[1;31m`), written for
  terminals that lit the colour instead of thickening the glyph; in crew that came out the dark
  red, only heavier. Settings → Canvas → **Bold is bright** (`bold_is_bright = true`) draws bold
  text in colours 0–7 from the bright palette as well; truecolour, the 256-colour cube and a slot
  a program redefined keep their colour, and bold-and-dim stays dim. Off by default, as everywhere
  else; it costs nothing either way. (Ghostty's `bold-is-bright`, Alacritty, WezTerm, iTerm2.)

### Design notes of rounds 1–15

Design notes of rounds 1–15, moved here to keep the head short.

**Round 11 (ui): the card says `secure` while Secure Keyboard Entry is held.** Round 8 turns on
macOS secure input for a password prompt, silently: nothing told you crew had taken it, or why
another app's hotkey stopped working for a moment. Now, while the hold is on, the pane it is held
for says `secure` on its top border, first of the right-hand badges (before broadcast, bell,
unread, clock, git), in the accent, bold; it goes the frame the hold lets go. One reading for draw
and truth: `app.secure_input` + `app.focused`, the same pair `secure_input_check` sets. A word,
not a lock glyph: the embedded Lilex and the common mono faces carry no lock (probed `has_glyph`:
`has_glyph` reports none of U+1F512, U+26BF, U+F023 — no positive control was run). Measured by an offscreen shot (looked at) and border-cell
tests on `build_frame()`. Rows: none; six border columns only while a password prompt waits.
The unread and clock badges' copy-pasted draw loops fold into one helper. (Ghostty's lock badge.)

**Round 12 (crew, the user's open ask): pane-server phase 1 step 2, the serialiser and the cap.**
The spike's VT snapshot (`TermCore` written back as bytes a fresh core rebuilds from) moves from
`spike/pane-server` into crew-term behind ONE entry point, `HeadlessTerm::snapshot(cap, tail)`:
it flushes a held synchronized update, writes the snapshot, and appends the parser's unfinished
tail (`pending_tail`, re-exported for step 3's server, which must keep the bytes it fed). The cap
(user, 2026-12-16: "cap it", set by time) keeps only the newest whole logical lines of the primary
scrollback that fit; screen, alt screen and modes are never trimmed; the dropped row count rides
on `Snapshot.trimmed`, not in the grid. Measured by the round trip un-ignored on the 12 synthetic
streams (every cut, every compare), cap tests (kept rows = newest rows cell for cell, alt up, budget
below the fixed part) and an ignored release test timing the worst stream. Nothing on screen; no
rows.

**Round 13 (ai): a whole-file write over a file that changed since the task read it is refused.**
`readset.rs` remembered THAT a task read a file, not WHAT it read: a read at minute 1, then another
task, a formatter or the user changing the file, then `sys:write_file` at minute 5 wrote the stale
picture back over the new bytes, and said it succeeded (two background tasks share one cwd, no
isolation — Sonnet survey this round). Now the set keeps each file's size + mtime as the task last
saw it (its read, its write, its own `sys:edit`); a write over a file whose stamp moved is refused
with "changed since this task read it — read it again". Costs one `stat` per read/write/edit.
Limit: workers inside ONE task share one set, so one worker's write refreshes another's stamp.
Measured by surface tests (read, change behind its back, write refused, file intact) + mutants.
Rows: none. (Claude Code's Write/Edit "file has been modified since read".) Worktree isolation
(row 5) re-sized L: per-task root through every tool + merge back; not this round.

**Round 14 (smith lane, spent on round 13's other half): an edit on a file that changed since the
read says so.** Round 13 refuses a whole-file write from a stale read, but `sys:edit` is let
through (exact text, so no clobber) and only quietly poisons the picture: the model is never told
that what it remembers of the file is out of date, so a miss reads as a bare "`old` is not in the
file" and a hit lands on code it has not seen. Now the edit that FIRST finds the file moved since
the task last saw it carries one line, on its success or its error: "{path} changed since this
task read it (a command, a hook, another task or the user) — what you remember of it may be out of
date; read it again". Edge only (said once per change; a re-read re-arms it); decided in `check`
before the edit runs, the same decision that poisons the stamp. Measured by surface tests (foreign
change → edit hit says it, edit miss says it, second edit silent, own edit silent) + mutants.
Rows: none on screen; one line in one tool result per change. (Claude Code's "modified since read"
reminder.) Smith queue mined (Sonnet sweep): blast radius SHIPPED (`stalecallers.rs`,
`receiptreach.rs`); honest outcome PARTLY (`chatnofix.rs`, `replyverify.rs`); second-opinion review
PARTLY (manual `/review` only, nothing after a turn); opening diet PARTLY (`stdio.rs:180-190` still
sends roster, banner and opening line apart); debug route ABSENT (needs a live probe).

**Round 15 (ui): `bold_is_bright = true` draws bold text in the bright palette.** Older
programs (ls in some setups, irssi, mutt, old build tools, many `PS1`s) say "bright" with SGR 1
and colours 30–37, written for terminals that brightened bold; in crew they came out the dark
slot, merely heavier. Now the knob (default off, as Ghostty/Alacritty/WezTerm ship it) remaps the
FOREGROUND of a bold, not-dim cell from slot 0–7 (named or indexed) to its bright twin 8–15
before the colour resolves, so an OSC 4 redefinition still wins; truecolour and 16–255 untouched.
Measured by pure tests on `pair`, a load round-trip for `clamped()`, and a count over the 20
palettes of how many drawn colours actually change. Rows: none on screen; config-only (no Settings
checkbox this round).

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
kept the drag inert until round 7 widened them too. Measured by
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

**Round 6 (smith, the user's open ask): a todo's issue says where the work is.** The user asked
three times (2026-12-01) for a `@project` todo's issue to move to "In review" once an agent fixes
it. Filing, two-way sync and auto-run with `Fixes #N` exist; nothing marked progress. Now each
sync pass reads, from the SAME `gh issue view` it already makes (fields widened: linked PRs,
labels, board items — no extra call), whether the open issue has a PR that will close it, and
the todo whether an agent was handed it (`run`). Stage = In review (a linked PR) › In progress
(run, no PR) › none. Crew steps only forward and only past the stage it last set (stored on
`TodoIssue.stage`), so a manual move is never fought; a remote that already says it (label or a
board Status of In review/Done) is recorded, not written. On a repo with NO board it adds the
`in progress` / `in review` label (created once per repo; `in review` drops `in progress`).
Issues on a board are left alone this round (the Projects v2 mutation needs ids from GraphQL; next
smith row, not driven live). Measured by pure `stage.rs` tests + mutants, read-only gh probes on
rdactd (fields resolve: PR refs include MERGED ones; `projectItems[].status.name`). Rows: none on
screen; one Info log line per step. No writes to real GitHub this round.

**Round 7 (ui): a drag after a double/triple click widens by word/line in every pane.** Round 4
did it for terminals; chat, Far, settings and the other grid-selected panes kept the double
click's word and ignored the drag (`select.rs` returned early). Now the drag carries the mode
(word or line) and the selection is the union of the origin word/line (recomputed from
`drag.anchor` each move, so it never drifts) and the word/line under the pointer, anchored
inside the origin (`keeps()` reads the anchor for an inbox's card). A pointer on a separator or
blank takes the bare cell; a double click on blank stays inert. Pure span maths in a new
`gridwiden.rs`. Measured by pure tests and app-level tests on a Far pane through `build_frame()`
cells; mutants. Rows: none on screen (the wash exists), no shot needed.

**Round 8 (crew): a password prompt turns on Secure Keyboard Entry.** `sudo`, `ssh` and `read -s`
turn the tty's echo off and read a line: until now crew let every app with an event tap (any
keylogger, a text expander) read that password as it was typed. Now, while crew's window has
focus and the focused pane's pty reads a line with echo off (termios `ICANON` on, `ECHO` off —
a shell's line editor runs with both off, so a prompt never counts), crew holds macOS secure
event input (`EnableSecureEventInput`, Carbon); the next frame or blur that sees it gone lets it
go, edges only, so the counted calls stay balanced. Checked every poll tick (16 ms) on the focused pane
(one `tcgetattr`). Measured by a real `/bin/sh` pane (`stty -echo; sleep` reads true, a plain
`sleep` false) and pure edge tests. Rows: none on screen this round (Ghostty's lock badge is a
backlog row); no log line (crew-app has no logger). (Ghostty `macos-auto-secure-input`, iTerm2, Terminal.app.)

**Round 9 (ai): `CREW_SYS_MODE=workspace` fences the shell too (macOS).** Workspace mode
confines the file tools to the working directory, but `sys:run` and `sys:spawn` ran a plain
`/bin/sh -c`, so one `echo x > ~/.zshrc` walked past the fence (CREW.md said so: "not an OS
sandbox"). Now under that mode on macOS the shell runs inside `sandbox-exec` with a profile that
allows everything except writes outside the working directory, the temp dirs and `/dev`; reads and
the network stay open, so builds and tests still run. A write it stops says which roots it may
write. Elsewhere (Linux) nothing changes and the docs say so. No new knob: the mode already promised
this. Measured by real `sandbox-exec` runs in tests (inside writes, outside denied) + mutants.
Rows: none on screen. (Codex `workspace-write`, Claude Code's sandboxed Bash.) Picked over 3b
(no issue/repo nodes in ANY project's graph: 0/38 here, 0 in inbox/jessi/rdactd, so validity and
type weight change nothing measurable) and over row 4 (crew asks Anthropic's 5-minute cache, not
the 1-hour one, so "compact before the 1-hour expiry" has no premise).

**Round 10 (smith, the user's open ask): a boarded issue moves on its board.** Round 6 labelled
issues on repos with no board and left boarded ones alone. Now when `decide` takes a step for an
issue on a Projects v2 board, crew reads the board just then (one GraphQL query: each item's id,
the project's Status field, its options in column order, the item's current option) and sets
Status to the board's "In progress"/"In review" option, but only where the card sits in an
EARLIER column (or none): a card in a later or custom column (QA, Shipped, Blocked further right)
is left, so a person's move is never fought. Every board the issue is on is moved. A board with no
such column, or a failed write, is said once and skipped for the run; the stage is recorded when
nothing is left to move. A token that cannot read boards (`blind`) takes no step at all. Measured
by pure tests on the rdactd probe JSON + mutants; read-only GraphQL probes (rdactd, trinverse/jessi)
and the mutation's input type read by introspection. The mutation is NOT driven live (no writes to
a real board unattended). Rows: none on screen; one Info log line per move.

