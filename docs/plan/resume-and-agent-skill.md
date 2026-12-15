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
of what "Restoring" above wants. **A2 done 2026-12-13** (crew-term `ptytoken.rs`: every `PtyTerm::spawn_with_env` makes a fresh 128-bit base64url token, 22 chars, drops any `OSC7577_TOKEN` from crew's env or the caller's `env`, hands the pane its own, and holds it on `PtyTerm.token` for A3; no `Debug`/`Display`; RNG failure = no token). Deviation: crew's own process env is not scrubbed with `remove_var` (racy across threads); non-pty children such as git may still inherit an outer terminal's token, which was never crew's. **A3 done 2026-12-13** (crew-term `osc7577.rs` check, `osc7577parse.rs` strict half, `pty/ptyresume.rs` records on `PtyTerm`, `PtyTerm::resume_records()`; the sniffer queues up to 16 raw bodies and `try_read` checks them with the pane's token, so the token never reaches `TermCore`). Spec re-read 2026-12-13: still rev 0.6; corrections below are folded into the check order. Choices: a 17th owner is not stored (a flood cannot push records out); the replay guard keeps the last accepted time for 64 pids and survives `clear`; no length cap past the sniffer's 4608-byte payload (the spec's 2048 is a minimum); `.`/`..` are not bare names; paths follow the host OS. A follow-up stamps a signed reject's time too (no replay of the report it replaced), keeps the newest bodies when the sniffer queue is full, and checks per chunk. Nothing reads the records yet (A4 adds owner checks and lifetime, A6 restore). **A4 done 2026-12-14** (crew-term `ptyowner.rs`: an owner must be alive, run as crew's real uid, and be the pane's first process or within 64 parent hops of it, read afresh per lookup through sysinfo behind a `Procs` trait; a process is pid + start time, so a reused pid is a new owner; zombies count as gone. `ptyresume.rs`: an owner that fails is **ignored** like a bad `mac` (nothing changes, no time stamped), crew's own choice, since the spec only says the pid check "should" happen and it is not a parse error; once vetted, an owner stays trusted while it is the same process, even reparented under pid 1; dead owners are pruned before the 16 cap; a record goes 2 s (`LINGER`) after crew first sees its owner gone, swept by the GUI's 1/s poll and before `crew pane resume` reads; root crew drops every report. crew-app `paneresumecards.rs` + `crew pane resume [PANE] [--json]`: owner, live/exited, cwd, argv, with no `rule`/`trusted` until A5 adds them as defaulted fields. Close discards for free: records live on the `PtyTerm`, and `/reopen` spawns a new pane). The GUI's sweep has no unit test (checked live: a killed owner's record was gone at the first read 5 s later); A6's saver must call `sweep_resume` before it reads. macOS's sysinfo never lists zombies, so the explicit zombie check only matters on Linux, where the unreaped-first-process test covers it. Consequence for B3: a reporter must outlive crew's next read of the pty, so a hook reports for a long-lived owner pid (the agent), never for itself. **A5 done 2026-12-14** (crew-app `resumeconf.rs` `[resume]` schema, `resumeshipped.rs` built-in rules, `resumecompile.rs` overlay + checks, `resumetrust.rs`/`resumeflags.rs`/`resumewords.rs`/`resumepath.rs` the pure matcher, a RESUME card in Settings, `crew pane resume` gains `trusted`/reason and the would-run command; crew-term `ptylaunch.rs` reads the owner's command line, name, exe, cwd and parent's name ONCE, when its first record is accepted, so a record lingering after its owner died still has it). Rex's `customize/resume-rules.md` re-read 2026-12-14 (no revision on the page); the design below was moved to its shape: `flags` is a map of flag → `keep`/`drop`/`refuse` with `values` (1, none, optional = next unless it starts with `-`, many), not keep/drop lists; a rule without `flags` never reads the start line (the codex rule: Codex is not installed, so its flags were not read and none is trusted); a table without `command` changes a built-in rule part by part, `defaults = false` drops them; a report that does not fit a rule whole is `no_rule` (Rex), not `extra_argument`/`flag_value`; added `launch_unreadable` and crew's own `resume_off`. The claude rule's flags are Claude Code 2.1.346's `--help` (45 keep, 14 drop). Program identity: `argv[0]`, the process name or exe basename is the program, or `node`/`bun`/`deno` running a script of that name; a reported absolute path must be argv[0]/the script/the exe as text (no symlink resolution: fails closed). `wrapped` = the parent is neither a shell nor the program itself, unless crew started it. The Settings switch writes `resume.trust.claude.flags."--dangerously-skip-permissions"`, and setting it back to keep removes the change. 21 mutations all red. A hand-written table of the wrong shape is kept raw and left out with a `warning:` line in `crew pane resume`, never failing the config load; a bare action keeps the built-in flag's value count; the switch leaves a whole user rule without `flags` alone. Verified a real `claude --model opus --verbose` shows its flags in the OS command line (no title rewrite). Checked live in a dev crew with a stand-in `claude` binary: trusted rebuild with flags from the OS and the prompt dropped, `-p` → `flag_not_listed`, a killed owner's record still trusted while it lingers, a config `drop` override honoured. The Settings card was NOT seen on screen (no Screen Recording permission); a test draws it off-screen. **A6 done 2026-12-14** (crew-app `sessionresumepick.rs` saver half: the OUTERMOST owner of a pane's records speaks for it — earliest start time, then the pane's first process, then pid; an untrusted outermost owner saves a plain shell, never a trusted descendant in its place; the saved `resume` holds the rule's rebuilt `argv` plus the report's own words as `asked`; `save_all` sweeps first, and the autosave signature hashes each pane's records, so a record accepted or dropped is written within 2 s. `sessionresumeopen.rs` restore half: the saved `argv` is judged AGAIN under the rules in force, standing in as its own launch line (identity and wrapper were checked at save time), so a flag set to `drop` since is dropped and `refuse`/`enabled = false` give a shell; it runs under `panerun::run_command` (the `crew pane run` wrapper: words as positional parameters, a shell left after), with the pane's label and `/name` put back and a fresh token. `sessiontried.rs`: `/restore` writes `tried = true` on every resume in `session.prev.toml` before ANY pane spawns (all at once, not per pane), and deletes the file after this window's panes spawn; if the mark can't be written nothing resumes. Keep-the-newer revisited: a prev holding a `tried` mark is spent, and the live file rotates over it whatever the mtimes. Restored-argv guard kept in memory (`CrewApp.resumed`, no hash in the file): a pane whose program reports the very command it was resumed with in its first 60 s saves `tried = true`. Status line: `restored 3 panes, 1 resumed, 2 as shells (dir_gone, tried)`. `/restart` strips `resume` (it reopens shells, as before; resuming on `/restart` is a possible follow-up for the user to decide), and `/reopen` never had it (close discards). Deviations: the owner's cwd is the one read when its record came in (A5's launch read), not at save time; a pane whose own folder is gone is still dropped by `load_at` rather than opened in `$HOME` (`dir_gone` applies to the resume's `cwd`); other windows of a multi-window session spawn on the next tick, after the file is deleted. 17 mutations all red, including a real-pty test that `a;b c` reaches the program as one argument. Checked live in a dev crew with the stand-in `claude`: a signed report reached `session.toml` with `argv`/`asked` within the debounce, left it ~5 s after the owner was killed, and after `kill -9` of crew the relaunch rotated it into `session.prev.toml`. `/restore` itself was NOT typed live: the key-injection PID guard aborted because the user's own crew took the front, and macOS will not hand focus to the dev window; `restore_session_at` (file marked tried during replay, deleted after) and the spawn path are covered by tests, the spawn on a real pty. A clean quit clears the in-memory restored-argv guard, so only a crash saves a fresh resume `tried`; `/restart` strips `resume` both when snapshotting and in `resume_window`. Next: B1 (or A7). The user decided open questions 1 and 4 on 2026-12-06 (see below). Items 3 and 4 of the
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
     accepted for that `pid`. Also ignored (spec, re-read 2026-12-13): a body of
     `?`, a missing `mac` or `mac` not last, a missing `time`, a report the
     parser cannot hold whole.
  2. Then strict parsing. Any error *rejects* the report, which **removes every
     record of that owner**:
     - a malformed pair, or a key that appears twice
     - a missing `pid` (rejects with no owner, so it removes nothing)
     - both `argv` and `clear`, or neither
     - a first argv element that starts with `-` or is a relative path, or a
       relative `cwd` (Windows: `C:\` / `C:/` / `\\server` are absolute; `\x`,
       `/x`, `C:x` are not)
     - an empty first element
     - argv over 64 elements (2048 bytes is the spec's minimum, not a cap)
     - bad base64 (standard alphabet, padding optional but correct), not
       UTF-8, or control characters (C0, DEL, C1)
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
# config.toml (CrewConfig.resume, `resumeconf.rs`); built-in rules live in code
[resume]
enabled = true            # false: panes restore as shells in their folders, nothing re-runs
defaults = true           # false: drop crew's built-in claude/codex rules

# A table without `command` changes a built-in rule part by part:
[resume.trust.claude]
dir = "~/code"            # one folder or a list; absent = anywhere
[resume.trust.claude.flags]
"--dangerously-skip-permissions" = "drop"   # a bare action keeps the flag's value count

# A table with `command` is a whole rule, replacing any built-in one:
[resume.trust.opencode]
command = ["opencode", "--session", "<id>"]
```

As built in A5 (Rex's `customize/resume-rules.md`, re-read 2026-12-14):

- **Matchers in `command`.** `<uuid>`, `<id>` (1–128 characters of
  `[A-Za-z0-9_]`), `<name>`, `<under:DIR>` (an absolute path inside DIR,
  compared by component; `.`/`..` never match), a literal, or a list of
  literals. The first word is the program: a name or absolute path, or a list.
  A report must fit a rule whole, or it is `no_rule`.
- **Flags.** `flags` maps each flag to `"keep"`, `"drop"`, `"refuse"` (or
  `false`), or `{ action, values }`, where `values` is `1` (the next argument,
  even one starting with `-`), `"none"`, `"optional"` (the next unless it
  starts with `-`) or `"many"` (up to the next that starts with `-`).
  `--flag=value` works for long flags. A flag that isn't listed, or is
  refused, gives `flag_not_listed`. A prompt or other positional, or anything
  after `--`, never comes back. `except` checks the first plain argument.
  A rule **without** `flags` never reads the start line (the shipped codex
  rule). A launch line that starts with the rule's own words skips them.
- **A rule with a mistake is left out**, and `crew pane resume` prints a
  `warning:` line for it. Hand-written tables are kept as raw TOML, so a wrong
  shape never makes the whole config fail to load.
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
- **Debugging.** `crew pane resume [TARGET] [--json]` prints each record with
  its verdict and the command that would run; `--json` has `rule`, `trusted`,
  `untrusted_reason`, `run` and `warnings`. Reasons: `no_rule`,
  `program_differs`, `wrapped`, `dir_not_allowed`, `flag_not_listed`,
  `flag_value`, `word_excepted`, `launch_unreadable` (Rex's names), and
  `resume_off`.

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
  - It must fail `<uuid>`: reason `no_rule` (as built; Rex's name for a
    report no rule fits).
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
