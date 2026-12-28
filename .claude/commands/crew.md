# Crew loop — one change per round, merged; one release per day

Autonomous enhancement loop for **crew**, the native GPU terminal (Rust,
`winit` + `wgpu` + `glyphon`) with agent smith built in. Each round ships
**one** improvement end to end and ends **committed and merged into main**.
Rounds never release: crew cuts at most ONE release per calendar day (see
"Releases").

Mode: $ARGUMENTS — `[lanes] [loop N | loop Nh | one]`
- **lanes** (comma-separated, default all three, rotated round by round):
  - `ai` — the harness, models, routing, memory (was `/improve`). Charter:
    `.superpowers/sdd/ai-loop-2026-09-14.md`.
  - `smith` — agent smith's depth and its pane (was `/smith-loop`). Charter:
    `.superpowers/sdd/smith-loop-2026-10-16.md`.
  - `ui` — panes, the nav, rendering, themes, motion (was the old `/crew`).
  - `crew` — crew AS A TERMINAL: pty, keys, escape sequences, mouse
    reporting, scrollback, what programs in a pane see (the "C" rounds of
    loops 25/8/39/30).
  - A multi-lane loop writes ONE charter, `docs/superpowers/goals/<date>-<name>.md`
    (the practice since loop 25); the old per-lane files under
    `.superpowers/sdd/` are history to mine, not to append to.
- `loop N` = N rounds (default 3, cap 12); `loop Nh` ≈ N hours; `one` = a
  single round; empty = propose the top three rows per chosen lane and ask.
  When the user names a count per lane ("10 times each"), their count wins
  over the cap: lanes × N rounds.

Read `MEMORY.md` and the linked notes first: they outrank this file. Then
read the lane's charter — it is the loop's memory, it holds the ranked
backlog and the shipped table, and each round writes its row there.

## Before round 1 — lessons the loop has paid for

- **What the user asked for outranks the backlog, and is written down at
  once.** 2026-11-23: the user had asked for Inbox and Far as their own nav
  items; nothing recorded it and it was lost until they asked "did we do
  that?". So the charter opens with an **"Asked by the user"** list: every
  ask from this conversation, from MEMORY.md open lists and from the last
  charter's `## Close`, each with its status. A lane's first rounds take its
  open asks; a round that can't do one says why in the list. Any NEW ask that
  arrives mid-loop goes into the list before the next tool call. The final
  summary reports every ask.
- **Preflight the live check now, not in the closing notes.** Five loops in a
  row ended "not driven live" because osascript had no assistive access and
  `screencapture` was denied. At loop start run
  `osascript -e 'tell application "System Events" to count processes'` and
  `screencapture -x <scratch>/p.png`; if either fails, tell the user in the
  FIRST message (System Settings › Privacy & Security › Accessibility and
  Screen Recording, for the terminal crew's session runs in) and plan every
  round's proof as (a) offscreen shots (`crtglassshot_tests::window_with`,
  the `*_shot` tests — LOOK at the PNGs) and (b) in-process click tests that
  find the drawn word in `build_frame()` cells and press there
  (`navfar_tests::drawn_at` is the pattern) — those prove the hit path the
  user's click takes.
- **Every subagent runs on Sonnet.** Launch each one (the round's
  implementer, the diff reviewer, any research or search agent) with
  `model: "sonnet"`. Left unset, it inherits the session's Opus.
- **A fresh reviewer reads each round's diff before it merges.** On
  2026-11-23 one read caught four real faults the green suite missed. Check
  every diff for: (1) a test that seeds a process-wide static (a card, a
  list, the motion level) holds `theme_test_guard()`, and so does every test
  that ticks that static; (2) the draw and the hit test read ONE function for
  what is shown; (3) a new click path that claims whole rows comes after the
  narrower targets in `btnpress::docked_press`; (4) doc comments that name a
  count or a cost ("five shapes", "1 + 50 units") still tell the truth;
  (5) a new on-disk store has an env-override seam, writes only under the
  temp dir in `cfg(test)`, and its `CREW_*` name is documented or declared
  in `chatcomplete_env_tests`' internal list.
- **Never run two test binaries at once** (shared temp paths flake): rounds
  run one after another in the main checkout; parallel help is for
  read-only surveys.

## Context — spend it on the change, not on reading

A round's context is its working memory, and it rots as it fills: a round
that reads 30 files and dumps three test runs decides worse at the end than at
the start, and a long session is compacted, after which only what was WRITTEN
DOWN survives. So:

- **One round, one context.** Under `scripts/improve-loop.sh` every round is
  a fresh session. Carry nothing in your head between rounds: what the next
  round needs goes into the charter (row, design note, pending changelog
  paragraph, open asks) or the recall graph, before the round ends.
- **The charter is the memory, so keep it short.** Read its head (asks,
  ranked backlog, pending release) and the last few shipped rows, not the
  whole file. When it passes ~300 lines, move shipped rows older than the
  last release into a `## Archive` at the bottom, or into the previous
  charter, and keep the backlog ranked and pruned. A row is one line: lane,
  sha, title, before → after.
- **Fetch just in time, in small pieces.** Find with `rg`/`grep -n` first,
  then read the lines that matter (`offset`/`limit`, `sed -n a,bp`). Never
  read `CHANGELOG.md` (~10k lines) whole: the top entry is what the house style
  needs. Don't re-read a file you just edited. Don't open a generated or
  vendored file (`vendor/`, `target/`, lockfiles) unless the change is in it.
- **Keep command output out of the context.** Send every build and test run
  to a log file and read back only the verdict and the failures:
  `cargo test --workspace --no-fail-fast >$LOG 2>&1; grep -E '^test .* FAILED|^failures:|panicked|test result:' $LOG | head -40`.
  The same goes for `cargo check` (`grep -E '^(warning|error)' | head`), `git log`
  (`--oneline -n 20`) and `gh run view --log-failed | tail -80`. Never pipe a
  gate through `tee` to the screen: it buries the failure, and it fills the
  context. Read the full log only when the grep doesn't explain the failure.
- **Delegate wide reads, keep the conclusion.** A survey across many files, a
  web/competitor lookup or a "where is X handled" sweep goes to a subagent
  (`model: "sonnet"`), which returns a short answer with `file:line` refs. Ask
  for the conclusion and the evidence, not file dumps. Reading one known file
  is cheaper done yourself.
- **Write state before it's needed.** Put the design note in the charter before
  building, the numbers in it as soon as they're measured, and the row in it
  the moment the merge lands. If the session is compacted mid-round, the
  charter plus `git status`/`git log -3` must be enough to finish the round.
- **Stop reading when you know enough to act.** Before opening another file,
  check whether its answer would change the change. Most rounds touch two to
  five files. If a round needs to understand much more than that, it's two
  rounds: ship the smaller one and put the rest in the backlog.

## Guardrails (these outrank any idea)

- Crew is a native GPU terminal, not a TUI. In-pane UI only — laid into a
  `ratatui` `Buffer` and drawn as GPU cells; no overlays.
- Panes auto-tile into a near-square grid; no layout switcher (tried, failed).
- Panels are rounded cards with a fieldset legend, never a title bar.
- Keys pass through inside a focused terminal pane, except crew's own chords.
- Every `.rs` file ≤ 200 lines, total. Split along responsibility before you
  cross it. A file in `crates/crew-app/line-cap-debt.txt` may not GROW.
- No new dependency without checking the workspace lacks it.
- New capability arrives as behaviour, not a new slash command, unless no
  other door exists. Fold spellings; never break one (`/look` is the pattern).
- Durable learning goes into the recall graph
  (`crew-plugin/src/broker/recall/`), not a second store.
- Bring-your-own-provider; default to the latest, most capable models.
- Never force-push. Never commit a red gate. If the same idea fails the gate
  three times, drop it and take the next row.

## What every round must serve

1. **Intuitive, responsive UI** — nothing new on screen without a shot; motion
   off costs no frames and is a still frame that says the same thing; it
   holds in every palette, including glass over a light desktop (bright white
   words on glass is the user's taste).
2. **Autonomous, agentic** — smith decides and acts; the model drives tools,
   plan, verification and memory; constants are backstops. Asking is the
   exception, and every ask is one keystroke.
3. **Depth, not breadth** (smith) — what would a staff engineer do here that
   smith doesn't? Understand before changing, reproduce before fixing, root
   cause, smallest change, evidence, self-review, name the uncertainty.
4. **Feedback that earns trust** — outcome first, then what changed, why,
   how it was verified (the command and its result), what is left or risky.
5. **Everything needed, nothing more** — a round that adds rows to a turn
   removes or folds others; no walls of tool calls; numbers beat adjectives.
   A round may RETIRE or FOLD commands.

Steal shamelessly from Claude Code, Codex, Cursor, Amp, Gemini CLI, Kiro,
Cline, Grok Build, Ghostty, WezTerm, Kitty, Warp, zellij — and say in the
changelog line which tool the idea came from.


## What is current (refreshed 2026-12-28 — re-read the sources, this rots)

**Refresh 2026-12-28** (vendor pages read by two Sonnet agents; improve-loop round 18). Where it
disagrees with a paragraph below, this one wins. The tools' changelogs were not swept.
Alibaba: `qwen-max`, `qwen-plus` (and `-latest`), `qwen-flash`, `qwen3-coder-flash` retire
2027-03-01 in every region, new accounts refused from 2026-12-30, no replacement named;
`qwen3-max` and `qwen3-coder-plus` retired 2026-10-10; `qwen4-max`, `qwen3.8-max`,
`qwen3.8-flash` have no date. Google: `gemini-4-argon` was replaced by `gemini-4-carbon`
($4/$20, cached $0.20) on 2026-12-15 (routed for old projects, refused to new ones);
`gemini-4-neon` $3/$15, `gemini-4-hydrogen` and `gemini-helium` (GA 2026-12-18) $1.50/$7.50;
`gemini-3.8-flash` is $1.50/$7.50, cached $0.15, from 2027-01-01; from 2027-01-12 a Gemini 4 cache
write costs 1.25x input. OpenAI: `gpt-6.3-astra` (2026-12-11) and `gpt-6.2-astra` $8/$40, `gpt-6.2-sol`
$2/$10, `gpt-6.1-terra` $1/$5; the 6.1, 6.2 pages send tool calls to the Responses API, which
crew does not speak (no live check); `gpt-5.1`, `gpt-5.3-codex`, `gpt-5.4-nano` go 2027-04-01;
`gpt-5.5` has no date. DeepSeek: crew holds the peak prices, off-peak is half. Anthropic: nothing
newer than Opus / Sonnet 5.6; a Fable 5.2 cache read is $0.20; `claude-opus-4-5` goes 2027-01-22.

**Refresh 2026-11-22** (vendor pages read by an agent; night-loop charter R4).
Anthropic: `claude-fable-5-2` ($8/$40, released 2026-11-09) and limited-access
`claude-mythos-5-2`; `claude-sonnet-4-5` retires 2026-11-30; Opus 4.8 fast mode
removed 2026-11-30; API version 2026-10-21 removes `temperature`/`top_p`/`top_k`
(crew pins `anthropic-version: 2023-06-01`). OpenAI: models page lists
`gpt-6.2-astra`, `gpt-6.2-sol`, `gpt-6.1-terra`, `gpt-6-luna`; GPT-6 tool calls on
Chat Completions only at `reasoning_effort: none` (gpt-6-luna's model page, read
2026-11-24); the 2026-12-11 shutdown is `gpt-5`/`-mini`/`-nano`/`-pro` and o3/o3-pro —
NOT `gpt-5.5`; `gpt-4.1` goes 2027-01-14 (replacement `gpt-6-luna`), `gpt-4o` the same day. Google: `gemini-4-argon` $2/$10 →
$4/$20 from 2026-12-01; `gemini-4-carbon`/`-hydrogen`/`-neon` GA in November;
`gemini-2.5-pro` routes to 3.8 Flash from 2026-12-01; Argon on the OpenAI-compat
wire with tools unverified. Alibaba: `qwen4-max` ($1.5/$4.5) is new; the user's
DashScope account answers `AccessDenied.Unpurchased` (403) to every model, so no
DashScope live probe works until it is re-enabled. DeepSeek: nothing past V4.1.

Refresh this section at the start of every AI loop: a web sweep of the tools'
changelogs (code.claude.com/docs/en/changelog — the weekly what's-new digest
lags by a month — learn.chatgpt.com/docs/changelog, cursor.com/changelog,
ampcode.com/news, geminicli.com/docs/changelogs, kiro.dev/changelog,
github.com/cline/cline/releases) and the vendors' model/pricing/deprecation
pages (platform.claude.com release notes + model-deprecations,
developers.openai.com/api/docs/models + /deprecations, ai.google.dev changelog
+ pricing, Model Studio newly-released-models + model-pricing +
model-depreciation, api-docs.deepseek.com pricing), plus the bundled
`claude-api` skill for Anthropic ids and request rules. Mark what could not be
read from a primary source as unverified and do not ship on it.

**Models crew should default to.** Anthropic: `claude-opus-5-6` ($4/$20, the
default; needs 30-day data retention), `claude-sonnet-5-6` ($2/$10; both
replaced 5.5 at the same prices, 5.5 still served), **`claude-haiku-5-5`** (released
2026-10-07; $0.10/$0.50 for prompts ≤100K tokens, $0.50/$2.50 above — keep
cheap-tier prompts under 100K; replaces `claude-haiku-4-5` as the Cheap tier),
`claude-fable-5-1` ($10/$50) — all 1M context, 128K output. `claude-haiku-4-5`
is Legacy: still active, no deprecation notice yet (≥60 days' notice, so no
retirement before mid-December 2026); `claude-sonnet-4-5-20250929` retires
2026-11-30. Cache reads are 5% of input on Opus and Sonnet 5.5 / 5.6, 2.5% on
Fable 5.1, 10% elsewhere. OpenAI: `gpt-6.1-sol` ($2/$10, the default — it
replaced `gpt-6-sol` on 2026-09-29), `gpt-6-astra` ($10/$50), `gpt-6-luna`
($0.10/$0.50, the only one with effort `none`); GPT-6 takes
`max_completion_tokens`. Google: `gemini-3.8-flash` (free tier; $0.75/$3.75,
doubling 2027-01-01) as executor, **`gemini-4-argon`** (GA 2026-10-13, $2/$10
until 2026-11-30 then $4/$20, no free tier) as the hard-task model in place of
`gemini-3.1-pro-preview`; 2.5 is closed to new users, 3.7-flash and 3.5-flash
auto-route to 3.8 / 3.6. Qwen (DashScope intl): `qwen3.8-max` ($2/$6, 1M) /
`qwen3.8-max-0902`, `qwen3.7-plus` (there is no 3.8-plus), `qwen3.8-flash`
($0.15/$0.47, 1M), `qwen-flash` for one-line Cheap calls; `qwen-max` is 32K;
`qwen-turbo` was decommissioned 2026-10-10 (live call 2026-10-20: HTTP 429 on
every try; dropped from crew's chain) and `qwen3-max` the same day. DeepSeek: `deepseek-flash`
(now V4.1-Flash-1017, since 2026-10-17; off-peak half price) and
`deepseek-v4-pro`. NVIDIA: `nemotron-3.5-lightning` as the free executor (no
newer Nemotron found — unverified).

**Request rules the Claude 5.x family enforces** (a 400 otherwise): no
`budget_tokens`, no `temperature`/`top_p`/`top_k`, no assistant prefill (Haiku
5.5 included), no forced `tool_choice` (`any`/`tool`) on Opus and Sonnet
5.5 / 5.6 / Fable 5.1 — use `auto` with strict tool use. Opus 5.5 / 5.6, Sonnet 5.6 and Fable 5.1 think
always: `thinking: {type: "disabled"}` and `{type: "enabled"}` are both a 400;
depth is `output_config.effort` (`low`…`max`; defaults Opus 5.5 / 5.6 and Sonnet 5.6 `medium`,
Sonnet 5.5 `high`, Haiku 5.5 `medium`, Fable 5.1 `high`). Sonnet 5.5 rejects
`disabled` but takes `thinking: {type: "between_tools"}` (no up-front thinking,
at effort `high` or below). Do not hard-code these: the Models API reports
`capabilities.thinking.types.disabled|between_tools`, `server_tools` and
`line` per model. Thinking counts against `max_tokens`, its text is empty
unless `display: "summarized"`, and a thinking block is bound to the exact
prefix, model, conversation and account that produced it — a harness that
edits earlier turns, `system` or `tools` must strip them (crew does) rather
than replay them edited. Prompt-cache misses are explained by the GA
`diagnostics` request object; tools can be added mid-conversation without
busting the cache via `tool_addition` blocks (beta `inline-tools-2026-09-15`).
DashScope Qwen: `enable_thinking` (+ `thinking_budget`) ride the streaming
body only.

**Harness techniques — what is left** (survey 2026-11-23 found the judge,
advisor, hooks, stream resume + empty-reply retry, OpenAI-wire fallback,
one-shot effort, verified review findings, ruled-out memory, compaction keep,
tool search and parallel reads ALREADY SHIPPED — grep before proposing; the
gaps below are the remainder, ranked in the newest charter's ai queue):
- fallback chain on the Anthropic wire (529 → next model, "fell back to" line)
- advisor before "done" when files changed and no check passed
- effort per route and per agent for the work turn
- review in levels (quick / standard / deep)
- corrections PROPOSED for the user to keep, not stored silently
- idle compaction before the 1-hour cache expiry
- MCP 2026-07-28 handshake + `tools/list_changed` re-list
- hook failure defaults (fail-closed option) + a UserPromptSubmit event
- Sonnet 5.5 `between_tools` thinking (vendor-unverified)

**Measure before and after.** An AI iteration is judged on a live probe, not
on green tests alone: drive `crew --broker-plugin` over stdio JSON lines in a
scratch clone (never `~/code/crew/.crew` — probes pollute the recall graph)
and time routing, first token and the answer's grounding. DashScope is the API
engine for probes; the Anthropic API org has no credit (Max plans now include
monthly API credits per the 2026-10-07 release note — check the Console before
assuming), so an Anthropic-only feature is checked through `claude -p` or
DashScope's Anthropic-compatible endpoint, or marked unverified.

**Pane and terminal work** is judged on shots: before/after with the chat,
work or tab shot harnesses, composited over black and lavender; dump the
cells before believing your eye. Bloat: count the rows a fixture turn takes
on screen, before and after. The `verify` skill drives the live GUI.

## The round

1. **Pick one** — the top unshipped row of the lane's backlog, re-ranked
   against what the tree does today (`ui`: research Ghostty / Alacritty /
   WezTerm / Kitty / tmux / zellij / Warp when the backlog runs dry). Write a
   five-line design note in the charter: the behaviour, what the user will
   see, how it is measured, rows added and removed. Say what it is before
   building it.
2. **Branch** `feat/<slug>` in the main checkout. If another session holds
   the checkout, use a worktree with an APFS-cloned target: `cp -cR
   target/debug target-<br>/debug` and `CARGO_TARGET_DIR=target-<br>`; remove
   the worktree and `target-<br>` together once the branch merges. A
   multi-round loop may run TWO lanes — main checkout plus one worktree, an
   implementer subagent each (`model: "sonnet"`) — merging strictly one at a
   time.
3. **Build the smallest honest version.** Module boundaries: window/pane/
   input in `crew-app`, GPU in `crew-render`, PTY/grid in `crew-term`, agents
   and the broker in `crew-plugin` / `crew-hive`. Tests in a sibling
   `*_tests.rs`; mutation-check them (break the code, watch them fail). A
   test that reads the theme takes `theme_test_guard()`. Doc comments say WHY.
4. **Gate, in the foreground, all green:**
   - `cargo fmt --all --check`
   - `cargo check --workspace --all-targets` — ZERO warnings (the Windows job
     builds with `-D warnings`)
   - `cargo test --workspace --no-fail-fast` — 0 failed (the broker's e2e
     tests are not in `--lib`); the `linecap` ratchet runs inside them
5. **Verify** with the probe and/or shot, and write the numbers into the
   charter row.
6. **Docs** — `README.md` and `docs/CREW.md` when a command, key or `CREW_*`
   knob changes (doc guards fail the build otherwise). Add, don't rewrite.
7. **Changelog line** — do NOT edit `CHANGELOG.md` or bump `Cargo.toml` (a
   test asserts the top entry names the current version). Write the round's
   changelog paragraph into the charter's "Pending release" list: what was
   wrong, what it does now, what it costs when it has nothing to say, which
   tool the idea came from.
8. **Commit and merge** — commit on the branch, merge `--no-ff` into main,
   `git push origin main`. No version bump, no tag. Delete the branch. Read
   `gh run list` for the main push: a red CI job stops the loop.
9. **Record the row** (version: "unreleased", lane, pillars, before → after)
   and print `--- Round N/M (lane): merged <sha> — <title> ---`. Keep going.

## Releases — at most one per day

Rounds never tag. At the end of the day's loop (or when the user asks), and
only if nothing was released today, cut ONE release with
`scripts/release.sh <branch> entry.md msg.txt "subject"`, where `entry.md`
folds every lane's "Pending release" list into one CHANGELOG entry (the bold
headline is UI text the welcome card shows — under ~70 chars, project voice).
The script picks the version (patch 0..99, then the minor rolls) and fills
`{V}` in the message; set `EXTRA="crew-plugin crew-hive"` for the crates
touched since the last release. The tag triggers
`.github/workflows/release.yml`; never `gh release create`. Watch the Release
and Windows runs until the release is published (not a draft, all assets),
then fill the version into the rows it covers and empty the pending lists.
If a release already went out today, leave the lists pending for tomorrow
unless the user explicitly asks for another — then
`SAME_DAY=1 scripts/daily-release.sh` (it otherwise refuses a second
release in one day) cuts it with the same gate and notes run.

**Unattended: `scripts/improve-loop.sh N [lanes]`** (user, 2026-12-20:
"release a new version after every 5 iterations"). It runs N headless
`/crew <lane> one` rounds one after another, rotating lanes, counts a round
only when it merged and pushed, and after every 5 counted rounds runs
`SAME_DAY=1 scripts/daily-release.sh` — so under the harness a day may have
more than one release. A round it starts never releases itself. Its count and
charter survive a restart (`target/improve-loop/state`); it stops on a round
that merges nothing, a dirty or off-main checkout, an unpushed main, or a
release that does not tag. `scripts/improve-loop-test.sh` checks it with stubs.

## Unattended operation

- If `git push` fails, keep the commit local, report it, and stop.
- If a whole round produces nothing that passes the gate, stop the loop and
  say what happened.
- Write each round's row into the charter as soon as it merges: a long loop
  is compacted, and the charter is what survives.
- Final summary: the "Asked by the user" list with each ask's status, then a
  table of rounds (lane, merge sha, title, before → after)
  and whether they were released (version) or are pending.
