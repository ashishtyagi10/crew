# Programs come back after a restart; agents know they are in crew

Status: planned 2026-12-06. **A1 done 2026-12-09** (`sessionfile.rs`: live
`session.toml` + `session.prev.toml` rotated once at GUI launch, skipped on a
`/restart`; atomic 0600 writes; `canvas/autosave.rs` saves on a pane change at
most every 2 s; `SavedPane` has uid/label/name/resume, `sessionresume.rs`;
the dedupe key includes the resume argv). Deviations: an existing config folder
keeps its mode (only a folder crew creates is 0700); an empty save writes an
empty file rather than deleting it; a shell `cd` that no OSC 7 reported is
saved only at quit. Rotation is also skipped while another crew of the same
instance answers its socket (unix). Known limits: (1) the first `/restart`
onto this build leaves the old build's `session.toml` unrotated, and the first
live save overwrites it, losing one pending `/restore` offer once; (2) **A6
must revisit keep-the-newer**: writing `tried = true` bumps prev's mtime, so
the rule would then delete the crashed restore run's live file, the opposite
of what "Restoring" above wants. Next: A2. The user decided open questions 1 and 4 on 2026-12-06 (see below). Items 3 and 4 of the
Rex comparison. **This plan needs `docs/plan/pane-control.md`**: stable pane ids
(step 1), `CREW_PANE` in pane shells (step 2), the `crew pane` verbs (steps 4–6)
and OSC 7501 (steps 7–9).

## Goal

3. **Resume.** After you quit crew, or crew crashes, or the Mac reboots,
   `/restore` brings back each pane **with the program it was running**. A
   Claude Code pane comes back as `claude --resume <its session> --model opus`,
   in the same folder, not as an empty shell. Programs tell crew how to restart
   them using Rex's open Program Resume Protocol (OSC 7577). Crew checks each
   report against rules the user controls, and runs nothing the rules don't
   allow.
4. **Agent skill.** `crew skill setup` installs, for Claude Code and Codex:
   - a skill that teaches the `crew pane` commands
   - a small hook that tells the agent which pane it is in, reports its
     status (file 1, part 2), and reports its resume command (part A).

   After that, an agent working in a crew pane can open a test pane next to
   itself, wait for it, read the failures, and close it.

## What crew has today (from the code, 2026-12-06)

| Piece | Where | Note |
|---|---|---|
| Save file | `sessionsave.rs` (258 lines, over the cap) → `~/Library/Application Support/crew/session.toml` | TOML: `SavedPane{kind, dir, min, remote, window, tab, tab_name}`. |
| When it saves | Only in the quit hook (`handler::exiting`) | **A crash, a kill, or a power loss saves nothing.** |
| What it saves | `shell`, `far`, `crew`, `todo`, `view` | It does **not** save the running command, its args, the pane label/name, or command panes as such. A todo-run Claude pane comes back as a bare `shell` in its folder. |
| Restore | `/restore` (`sessionrestore.rs:109`), pull-based and one-shot (it deletes the file) | Every pane comes back via `spawn_new_pane()`. The welcome screen shows a hint with the count. |
| Agent detection | `procname.rs` (foreground pid → name via sysinfo, about 1/s) | `TermPane.cmd = "claude"`. `panestate::glyph_of` knows claude, codex and gemini. |
| Crypto deps | `sha2`, `getrandom`, `base64` are workspace deps (`crew-hive` uses them) | Add `sha2` + `getrandom` to `crew-app`/`crew-term`. No new crates. |
| Skills | Nothing in `crates/` writes to `~/.claude` or `~/.codex` | Repo-local `.claude/skills/verify` and `.claude/commands/crew.md` are dev tools. The **name `crew` is taken** by that command and by the user's `crew` loop skill. |

## Part A: resume

### The protocol: OSC 7577, Rex's spec rev 0.6 (2026-12-01)

Pin this revision. It is five days old, so re-read
`superlogical.com/rex/docs/build/program-resume.md` before step A3.

```
OSC 7577 ; pid=74877:time=1795543200:argv=<b64>,<b64>,…[:cwd=<b64>]:mac=<64 hex> ST
OSC 7577 ; pid=…:time=…:clear=1:mac=… ST
```

- **Token.**
  - Each pane gets its own random token: 22+ characters of `[A-Za-z0-9_-]`
    from `getrandom`, 128 bits or more.
  - It is set as `OSC7577_TOKEN` **only in the environment of the pane's first
    process**.
  - The token is never inherited from crew's own environment. That variable is
    removed before spawning, and the pane gets its own.
  - It is never shown and never logged.
  - Its presence is the only feature detection. There is no query and no reply.
- **`mac`.** `sha256(body_before_":mac=" + ":" + token)`, as lowercase hex. This
  is not HMAC. Use `sha2` and a constant-time compare.
- **Check order** (spec 2.1):
  1. `mac` and `time` first. A failure is *ignored*, with nothing changed.
     `time` must be within 60 s of now, and not older than the last report
     accepted for that `pid`.
  2. Then strict parsing. Any error *rejects* the report, which **removes every
     record of that owner**:
     - a malformed pair, or a key that appears twice
     - a missing `pid`/`time`/`mac`, or `mac` not last
     - both `argv` and `clear`, or neither
     - a first argv element that starts with `-` or is a relative path
     - an empty first element
     - argv over 64 elements, or a report over 2048 bytes
     - bad base64, or control characters
     - an unknown key named in `need`
- **`pid` check.** Required here, though the spec only says "should". The pid
  must be alive, owned by the same user, and **a descendant of the pane's first
  process** (walk parents with sysinfo). This stops another tty's program from
  claiming this pane.
- **Records.**
  - Up to 16 per pane, keyed by `pid`.
  - A record is cleared about 2 s after its owner pid exits. An owner that
    exited 1–2 s before crew quit still counts.
  - Not cleared by RIS, DECSTR, alt-screen switches or 133. The spec says so,
    because those sequences aren't token-protected.
  - Closing a pane on purpose (Cmd+W, `crew pane close`) discards its records.
    Quitting and crashing keep them.
- **Choosing which one restores.** An ancestor's record beats a descendant's.
  The cwd comes from the `cwd` key, else the owner's OS cwd at save time, else
  the pane's cwd.
- **Root or elevated crew.** Resume is off, as in Rex.

### Trust rules: the user's rules decide, not the report

Rex treats a report as a *request*. The command that actually runs is rebuilt
from a rule. Crew does the same, but keeps a smaller version of Rex's rule
language (`customize/resume-rules.md`, read 2026-12-06):

```toml
# ~/.config/crew/config.toml (CrewConfig; also a section in /settings)
[resume]
enabled = true            # false: panes restore as shells in their folders, nothing re-runs

[resume.trust.claude]
command = ["claude", "--resume", "<uuid>"]
dir     = []              # empty = any folder; else only under these
flags.keep = ["--model=1", "--permission-mode=1", "--add-dir=many", "--dangerously-skip-permissions", "--verbose"]
flags.drop = ["--continue", "-c", "--resume", "-r"]
except  = ["mcp", "ultrareview", "attach", "agents"]   # subcommands never resumed (Rex's list)

[resume.trust.codex]
command = ["codex", "resume", "<uuid>"]
```

How matching works:

- **Matchers in `command`.** `<uuid>`, `<id>` (1–128 characters of
  `[A-Za-z0-9_]`), and `<under:DIR>` (an absolute path inside DIR). Literal
  words must match exactly.
- **Flags.**
  - A flag in `keep` comes back, and `drop` leaves it out.
  - The **value count** follows `=1` / `=many` / `=optional`, as in Rex.
  - A flag in neither list means **the program is not resumed**. This stays
    strict, as in Rex.
  - A prompt or other positional, or anything after `--`, never comes back.
- **Crew's own agent panes must pass.** Todo runs start `claude "<task>"` and
  `codex "<task>"` (`agentpick::invocation`). They have no flags, and the
  prompt is positional, so it is dropped on resume. The shipped rules resume
  them, and a test pins this.
- **The launch line is read by crew**, not taken from the report. A program's
  start flags come from the OS (`sysinfo` cmdline of the owner pid, about 1/s
  via `procname.rs`). The report only says *which session* (`--resume <uuid>`).
  The rule then rebuilds `claude --resume <uuid> --model opus …`.
- **Process identity.** The owner pid's executable must be the rule's program:
  `claude`, `/opt/homebrew/bin/claude`, or `node …/claude`. A program under a
  non-shell wrapper is untrusted (reason `wrapped`).
- **Shipped rules.**
  - `claude` and `codex` only. Others wait until something reports for them.
  - `--dangerously-skip-permissions` ships in `keep`, as in Rex, because
    dropping it silently would change how the resumed agent behaves. Settings
    shows it with a one-line warning, and changing it to drop or refuse is one
    click.
  - **Decision for the user** (see open question 1).
- **No `detect` rules in v1.** Rex can re-run `ssh devbox` or `htop` without
  any report. That is useful, but the rule language for it (`run`,
  `rex.match.any`) is where "re-run anything" mistakes happen. It's left for a
  later plan.
- **Debugging.**
  - `crew pane resume [TARGET] [--json]` prints each record. The output has
    `owner`, `program`, `cwd`, `rule`, `trusted`, `untrusted_reason`, and the
    command that **would** run.
  - Reasons use Rex's names, so their docs explain crew's output too:
    `no_rule`, `dir_not_allowed`, `flag_not_listed`, `flag_value`,
    `word_excepted`, `extra_argument`, `program_differs`, `wrapped`.

### Saving: often, not only at quit

**File lifecycle.** Saving often must not overwrite the session `/restore` is
meant to bring back. So there are two files:

- **On launch**, before the first save, rename `session.toml` to
  `session.prev.toml`. If a `session.prev.toml` is already there and was never
  restored, keep the newer of the two.
  - `/restore` and the welcome-screen hint read **`session.prev.toml`**.
  - Live saves write **`session.toml`**.
  - Neither one ever overwrites the other.
- **`/restore`** writes `tried = true` into `session.prev.toml` per pane
  *before* spawning that pane. It deletes the file only after every pane has
  spawned.
  - A crash during the restore leaves the file with `tried = true`.
  - The next launch rotates `session.toml` (from the crashed run) over it.
- **Rex's "never tries twice" across that rotation.**
  - A resumed pane carries `restored_argv_hash` into the live file.
  - Suppose the program reports the **same** resume argv within 60 s of being
    restored, and crew then dies. The record is saved as `tried = true`.
  - So a program that crashes crew on resume can't loop across launches.

**When and how to save:**

- Save the session file **on every change that matters**: a pane opened or
  closed, a resume record accepted or cleared, a tab renamed. Debounce this to
  at most once every 2 s, and save on quit as today. That fixes "a crash saves
  nothing".
- Writes are atomic: temp file, then rename.
- The file and its directory are **0600/0700**. A kept flag can hold secrets,
  such as a system prompt. Rex has the same note and also plans encryption.
- **Format.**
  - `SavedPane` gains `uid`, `label`, `name` and
    `resume: Option<SavedResume{argv: Vec<String>, cwd, rule, tried: bool}>`.
  - These go in a new `sessionresume.rs`, because `sessionsave.rs` is over the
    line cap.
  - Old files without these fields still load, since every new field defaults.
- **What counts as saveable.** A run or todo pane that has a trusted resume
  record saves as `kind = "shell"` with `resume`.
  - Without a record it saves as a shell in its folder, which is today's
    behaviour.
  - The `MAX_PANES = 6` per tab / `MAX_TOTAL = 36` limits stay.

### Restoring

`/restore` stays pull-based. For a pane with `resume`:

1. **Set `tried = true` in the file before spawning.** Rex's "never tries
   twice": a resume that crashes crew on start can't loop.
2. Spawn through the wrapper from file 1, which passes argv as positional
   parameters and never as shell source. The command is
   `bash -c 'set -m; "$@"; printf "\e]133;D;%d\a" $?; exec "$SHELL"' crew-resume claude --resume <uuid> --model opus`.
   - It runs with the login-shell `PATH` (`hydrated_env()`).
   - It uses a **new** environment, not the saved one.
   - When the program exits, you're left in a shell in the same folder.
3. Skip it if the folder is gone (`dir_gone`) or the rule no longer trusts the
   command because the rules changed since saving (`not_trusted`). In both
   cases the pane opens as a plain shell in its folder, or in `$HOME` when the
   folder is gone.
4. The pane keeps its label and `/name`, and gets a fresh `OSC7577_TOKEN`.

### A fallback that needs no hook: Claude Code's own session files

If no hook is installed, crew can still restore a Claude Code pane without any
report:

- Claude Code keeps each session as `~/.claude/projects/<cwd-slug>/<uuid>.jsonl`.
- At save time, for a pane whose foreground program is `claude`, crew picks
  the newest `.jsonl` in that folder's slug directory that was modified while
  the pane was alive.
- It then builds a **synthetic record** that goes through the same trust rule.

This is a guess. Two Claude panes in the same folder can swap sessions, so:

- it is **off by default** (`resume.claude_guess = false`)
- it is marked `guessed` in `crew pane resume`
- the hook makes it unnecessary

The slug format is Claude Code's internal detail and may change, so a test
pins it, and the code fails closed.

## Part B: the agent skill and hook

### `crew skill setup | status | remove | show`

- **The skill is named `crew-panes`, not `crew`.** `crew` would clash with
  `.claude/commands/crew.md` in this repo and with the user's `crew` loop
  skill.

**What gets installed** (opt-in only, never done on first launch):

| Agent | Skill | Hook |
|---|---|---|
| Claude Code (`--agent claude`) | `~/.claude/skills/crew-panes/SKILL.md` (honours `CLAUDE_CONFIG_DIR`) | `hooks` entries in `~/.claude/settings.json` |
| Codex (`--agent codex`) | `~/.agents/skills/crew-panes/SKILL.md` | `~/.codex/hooks.json` (honours `CODEX_HOME`); schema to be confirmed (open question 3) |

**How the files behave:**

- **The skill file is a stub.** It holds the frontmatter plus "run
  `crew skill show` and follow it". The real guide is built into the binary.
  Updating crew updates what agents know without re-running setup, as in Rex.
- **Editing settings files.** Parse the JSON, add or replace only crew's own
  entries, write atomically, and keep every other key and its order.
  - Entries are marked so they can be found again: the command is
    `crew hook claude <event>`, and `remove` matches on that prefix.
  - `--dry-run` prints the diff.
  - A `crew-panes` skill directory crew didn't write is reported as
    **`foreign`** and left alone unless `--force` is given.
  - `status` shows one of `current`, `outdated`, `missing` or `foreign`.
- **Scope.** `--project` installs into the current repo's `.claude/` instead
  of the account.

**Trust.** Claude Code asks you to trust a folder before it runs hooks, and
Codex asks through `/hooks`. Setup prints which approval is still needed. It
never edits trust settings.

### The guide (`crew skill show`)

The content, kept short so it costs few tokens:

- **Where you are.** Inside crew, `$CREW_PANE` is your pane. "here", "beside
  you" or no target means a new pane in your tab. A named pane means that
  label.
- **When you're outside crew.** If `$CREW_PANE` isn't set, run
  `crew pane ls` and pick one, or ask.
- **Recipes:**
  - Run tests beside you: `crew pane run --wait`, then `capture --last-command`.
  - Start a dev server hidden, then poll `capture` until it says it's
    listening.
  - Read another pane's screen.
  - Type into a REPL with `send --submit`.
  - Report your state with `crew status`.
- **Etiquette.**
  - Close only panes you opened.
  - Never `send` into a pane you didn't open unless the user asked.
  - Never steal focus.
  - Prefer `--hidden` for long-running servers.

### The hook (`crew hook claude <event>`)

One small subcommand. It reads the hook's JSON from stdin and exits 0 at once
if `$CREW_PANE` is unset, so it's harmless outside crew. When it runs it never
prints anything except context text, and finishes in under 50 ms.

| Claude Code hook | What `crew hook` does |
|---|---|
| `SessionStart` | Prints context: "You are in crew pane pane:N (label L, tab T). `crew skill show` lists the pane commands." Reports resume with `argv = claude --resume <session_id>`, signed with `$OSC7577_TOKEN`. The `pid` is the **nearest `claude` ancestor**, not the hook's parent, which may be `/bin/sh` (Rex's own entry runs through `/bin/sh -c`). |
| `UserPromptSubmit` | `crew status working --app claude-code` |
| `PostToolUse` | `crew status working --app claude-code`. This moves the pane **out of `blocked`** after you approve a permission. Without it, the pane stays "waiting" until the turn ends. |
| `Notification` (permission / idle prompt) | `crew status blocked --kind permission --app claude-code --msg <message>` |
| `Stop` | `crew status done --app claude-code` |
| `SessionEnd` (user quit with `/exit` or Ctrl+D) | Resume `clear=1`. **Not** sent when the reason is SIGHUP or a closed terminal, per the spec. |

**Unverified Claude Code facts.** These were checked against neither the
Claude Code docs nor a spike. Confirm them before B3, using the
claude-code-guide agent and a throwaway hook that logs its stdin:

- the `session_id` field in the `SessionStart` payload
- the `Notification` subtypes for permission and idle prompts
- `PostToolUse` firing after an approved tool runs
- the `SessionEnd` `reason` values
- whether hooks have a controlling tty

**What Rex does, as installed on this Mac (2026-12-06).** Rex.app is installed
here, and `rex skill setup` has been run:

- `~/.claude/skills/rex/SKILL.md` is a stub: "Run
  `rex __internal skill --feature-session-naming=false` and follow the guide
  it prints". This confirms the stub-plus-guide-in-the-binary design.
- `~/.claude/settings.json` has exactly **one** Rex hook, on `SessionStart`:
  `/bin/sh -c 'rex __internal session-start --agent claude --feature-session-naming=false 2>/dev/null || true'`,
  with `timeout: 5`.
  - So Rex gets Claude's resume session from `SessionStart` alone.
  - It does **not** use hooks for working/blocked status.
- Copy the shape: `|| true`, a short timeout, errors to `/dev/null`.

  The guide text itself wasn't read. `rex` isn't on `PATH`, and running Rex's
  CLI would start Rex's server.

**Where the hook writes.** It writes escape sequences to `/dev/tty`, so they go
through the same token-checked OSC path as any program's. Hooks may run without
a controlling tty (open question 2). If opening `/dev/tty` fails, the hook
falls back to the crew socket: `PaneStatus{pane: $CREW_PANE, …}` and
`PaneResume{pane, report}`.

- The socket path still verifies the `mac` with the token, so it is no weaker.
- It is local only: D7 in file 1 keeps it off the relay.

**Token handling.** The hook must never print or log `OSC7577_TOKEN`. The
spec's "remove it from children" doesn't apply to it, because the hook execs
nothing.

## Steps

| # | Step | Needs |
|---|---|---|
| A1 | `SavedPane` gains uid/label/name/resume, 0600 file, debounced save on change | file 1 step 1 |
| A2 | Per-pane `OSC7577_TOKEN`, scrubbed from crew's own env | file 1 step 2 |
| A3 | crew-term `osc7577.rs`: parse, mac/time checks, strict reject, owner records | |
| A4 | Owner-pid checks (descendant, same user), record lifetime, `crew pane resume` | A3 |
| A5 | Trust rules: config schema, matcher, launch-line rebuild, shipped claude/codex rules, `/settings` section | A4 |
| A6 | `/restore` resumes: tried-once, wrapper, fallbacks, reasons | A1, A5, file 1 step 5 |
| B1 | `crew skill show` guide (from the binary) | file 1 steps 4–6 |
| B2 | `crew skill setup/status/remove` for Claude Code, settings.json merge | B1 |
| B3 | `crew hook claude <event>`: context, status, resume report, socket fallback | B2, A3, file 1 step 9 |
| B4 | Codex skill + hook | B3, open question 3 |
| A7 | (optional, off by default) Claude session-file guess | A6 |

## Tests that must be able to fail

- **mac.** The spec's sample (token `dummy-token-replace-me`, body
  `pid=74877:time=1795543200:clear=1`) hashes to exactly
  `c30603369f98fef581a4098be889175b0c74f0641e49f8b25f4326cb38f97c93`.
  Flipping one body byte must fail. Mutation: hash without the `:` separator.
- **Ignore vs reject.** Start from an owner with one record.
  - A bad `mac` leaves the record **in place**.
  - A good `mac` with a repeated key **removes** it.
  - Both outcomes need one fixture that starts with a record, or neither test
    can fail.
- **time.**
  - 61 s old → ignored.
  - Older than the last accepted report for that pid → ignored, even though
    it is within 60 s.
- **argv safety.** No rule trusts `sh`, so the injection attempt goes through
  the claude rule, with a session id argument of `$(touch /tmp/pwned)`.
  - It must fail `<uuid>`: reason `extra_argument`/`flag_value`.
  - A **trusted** argv element containing `;` must arrive as one argument.
    Spawn `printf '%s\n' "$@"` and read the grid.
- **Flag rebuild.** The launch line
  `claude --dangerously-skip-permissions --model opus -c "fix the tests"` plus
  a report for `<uuid>` gives
  `claude --resume <uuid> --dangerously-skip-permissions --model opus`,
  compared as a **whole vector**, in order.
  - An unknown flag `--foo` gives not resumed, with reason `flag_not_listed`.
- **Crew's own panes resume.** The launch line `claude "fix the login bug"`
  (exactly what `agentpick::invocation` builds) plus a report gives
  `claude --resume <uuid>`, with the prompt gone. Mutation: make positionals
  count as unknown flags, and the test must fail.
- **Try once.** Restore a record whose program exits non-zero at once, then
  restore again. The second time gives a plain shell. Assert the file says
  `tried = true` **before** the spawn call. Use an injected spawner that
  panics, and check the file afterwards.
- **Crash save.** Open a pane, wait for the debounce, then kill the app without
  the quit hook (test harness: drop without `exiting`). The file exists and
  holds the pane.
- **Permissions.** Check the file is 0600 with `metadata().mode() & 0o777`,
  on unix.
- **settings.json merge.**
  - Input with other hooks, `permissions` and odd key order: after setup and
    then remove, the output is byte-identical to the input, compared by
    parsed value and by key order.
  - Setup run twice is the same as once.
- **Hook outside crew.** With `CREW_PANE` unset, the exit code is 0, stdout is
  empty, and no socket is dialled (an injected dialler counts calls).

## Open questions (for the user)

1. **DECIDED 2026-12-06: keep** (user: "Yes"). The shipped claude rule keeps
   the flag, with a Settings toggle to drop or refuse it. The text below was
   the question.
   **`--dangerously-skip-permissions` on resume.** Rex keeps it by default.
   Crew could keep it (same behaviour as before the restart) or drop it (safer:
   a resumed agent asks again). Recommend **keep**, with a visible Settings
   toggle, because dropping it silently changes how the agent behaves.
2. Do Claude Code hooks run with a controlling tty, so that writing to
   `/dev/tty` works? Check with a spike hook before B3. The socket fallback
   covers the case where they don't.
3. Codex's `hooks.json` schema and events weren't read. Fetch them before B4,
   or ship B4 later.
4. **DECIDED 2026-12-06: stay manual** (user: "Okay") until file 3 exists.
   The text below was the question.
   Should `/restore` stay manual, or happen automatically on launch? Crew is
   pull-based today. Auto-restore with resumed agents is much stronger: for
   example, a reboot brings back three Claude sessions running. Recommend
   keeping it manual until file 3 exists.
5. Not read: the text of Rex's guide (`rex __internal skill`), and what
   `rex __internal session-start` does with its payload. Both are on this Mac.
   Running them would start Rex's server, so it is the user's call.
