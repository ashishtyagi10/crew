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
of what "Restoring" above wants. **A2 done 2026-12-13** (crew-term `ptytoken.rs`: every `PtyTerm::spawn_with_env` makes a fresh 128-bit base64url token, 22 chars, drops any `OSC7577_TOKEN` from crew's env or the caller's `env`, hands the pane its own, and holds it on `PtyTerm.token` for A3; no `Debug`/`Display`; RNG failure = no token). Deviation: crew's own process env is not scrubbed with `remove_var` (racy across threads); non-pty children such as git may still inherit an outer terminal's token, which was never crew's. **A3 done 2026-12-13** (crew-term `osc7577.rs` check, `osc7577parse.rs` strict half, `pty/ptyresume.rs` records on `PtyTerm`, `PtyTerm::resume_records()`; the sniffer queues up to 16 raw bodies and `try_read` checks them with the pane's token, so the token never reaches `TermCore`). Spec re-read 2026-12-13: still rev 0.6; corrections below are folded into the check order. Choices: a 17th owner is not stored (a flood cannot push records out); the replay guard keeps the last accepted time for 64 pids and survives `clear`; no length cap past the sniffer's 4608-byte payload (the spec's 2048 is a minimum); `.`/`..` are not bare names; paths follow the host OS. A follow-up stamps a signed reject's time too (no replay of the report it replaced), keeps the newest bodies when the sniffer queue is full, and checks per chunk. Nothing reads the records yet (A4 adds owner checks and lifetime, A6 restore). **A4 done 2026-12-14** (crew-term `ptyowner.rs`: an owner must be alive, run as crew's real uid, and be the pane's first process or within 64 parent hops of it, read afresh per lookup through sysinfo behind a `Procs` trait; a process is pid + start time, so a reused pid is a new owner; zombies count as gone. `ptyresume.rs`: an owner that fails is **ignored** like a bad `mac` (nothing changes, no time stamped), crew's own choice, since the spec only says the pid check "should" happen and it is not a parse error; once vetted, an owner stays trusted while it is the same process, even reparented under pid 1; dead owners are pruned before the 16 cap; a record goes 2 s (`LINGER`) after crew first sees its owner gone, swept by the GUI's 1/s poll and before `crew pane resume` reads; root crew drops every report. crew-app `paneresumecards.rs` + `crew pane resume [PANE] [--json]`: owner, live/exited, cwd, argv, with no `rule`/`trusted` until A5 adds them as defaulted fields. Close discards for free: records live on the `PtyTerm`, and `/reopen` spawns a new pane). The GUI's sweep has no unit test (checked live: a killed owner's record was gone at the first read 5 s later); A6's saver must call `sweep_resume` before it reads. macOS's sysinfo never lists zombies, so the explicit zombie check only matters on Linux, where the unreaped-first-process test covers it. Consequence for B3: a reporter must outlive crew's next read of the pty, so a hook reports for a long-lived owner pid (the agent), never for itself. **A5 done 2026-12-14** (crew-app `resumeconf.rs` `[resume]` schema, `resumeshipped.rs` built-in rules, `resumecompile.rs` overlay + checks, `resumetrust.rs`/`resumeflags.rs`/`resumewords.rs`/`resumepath.rs` the pure matcher, a RESUME card in Settings, `crew pane resume` gains `trusted`/reason and the would-run command; crew-term `ptylaunch.rs` reads the owner's command line, name, exe, cwd and parent's name ONCE, when its first record is accepted, so a record lingering after its owner died still has it). Rex's `customize/resume-rules.md` re-read 2026-12-14 (no revision on the page); the design below was moved to its shape: `flags` is a map of flag → `keep`/`drop`/`refuse` with `values` (1, none, optional = next unless it starts with `-`, many), not keep/drop lists; a rule without `flags` never reads the start line (the codex rule: Codex is not installed, so its flags were not read and none is trusted); a table without `command` changes a built-in rule part by part, `defaults = false` drops them; a report that does not fit a rule whole is `no_rule` (Rex), not `extra_argument`/`flag_value`; added `launch_unreadable` and crew's own `resume_off`. The claude rule's flags are Claude Code 2.1.346's `--help` (45 keep, 14 drop). Program identity: `argv[0]`, the process name or exe basename is the program, or `node`/`bun`/`deno` running a script of that name; a reported absolute path must be argv[0]/the script/the exe as text (no symlink resolution: fails closed). `wrapped` = the parent is neither a shell nor the program itself, unless crew started it. The Settings switch writes `resume.trust.claude.flags."--dangerously-skip-permissions"`, and setting it back to keep removes the change. 21 mutations all red. A hand-written table of the wrong shape is kept raw and left out with a `warning:` line in `crew pane resume`, never failing the config load; a bare action keeps the built-in flag's value count; the switch leaves a whole user rule without `flags` alone. Verified a real `claude --model opus --verbose` shows its flags in the OS command line (no title rewrite). Checked live in a dev crew with a stand-in `claude` binary: trusted rebuild with flags from the OS and the prompt dropped, `-p` → `flag_not_listed`, a killed owner's record still trusted while it lingers, a config `drop` override honoured. The Settings card was NOT seen on screen (no Screen Recording permission); a test draws it off-screen. **A6 done 2026-12-14** (crew-app `sessionresumepick.rs` saver half: the OUTERMOST owner of a pane's records speaks for it — earliest start time, then the pane's first process, then pid; an untrusted outermost owner saves a plain shell, never a trusted descendant in its place; the saved `resume` holds the rule's rebuilt `argv` plus the report's own words as `asked`; `save_all` sweeps first, and the autosave signature hashes each pane's records, so a record accepted or dropped is written within 2 s. `sessionresumeopen.rs` restore half: the saved `argv` is judged AGAIN under the rules in force, standing in as its own launch line (identity and wrapper were checked at save time), so a flag set to `drop` since is dropped and `refuse`/`enabled = false` give a shell; it runs under `panerun::run_command` (the `crew pane run` wrapper: words as positional parameters, a shell left after), with the pane's label and `/name` put back and a fresh token. `sessiontried.rs`: `/restore` writes `tried = true` on every resume in `session.prev.toml` before ANY pane spawns (all at once, not per pane), and deletes the file after this window's panes spawn; if the mark can't be written nothing resumes. Keep-the-newer revisited: a prev holding a `tried` mark is spent, and the live file rotates over it whatever the mtimes. Restored-argv guard kept in memory (`CrewApp.resumed`, no hash in the file): a pane whose program reports the very command it was resumed with in its first 60 s saves `tried = true`. Status line: `restored 3 panes, 1 resumed, 2 as shells (dir_gone, tried)`. `/restart` strips `resume` (it reopens shells, as before; resuming on `/restart` is a possible follow-up for the user to decide), and `/reopen` never had it (close discards). Deviations: the owner's cwd is the one read when its record came in (A5's launch read), not at save time; a pane whose own folder is gone is still dropped by `load_at` rather than opened in `$HOME` (`dir_gone` applies to the resume's `cwd`); other windows of a multi-window session spawn on the next tick, after the file is deleted. 17 mutations all red, including a real-pty test that `a;b c` reaches the program as one argument. Checked live in a dev crew with the stand-in `claude`: a signed report reached `session.toml` with `argv`/`asked` within the debounce, left it ~5 s after the owner was killed, and after `kill -9` of crew the relaunch rotated it into `session.prev.toml`. `/restore` itself was NOT typed live: the key-injection PID guard aborted because the user's own crew took the front, and macOS will not hand focus to the dev window; `restore_session_at` (file marked tried during replay, deleted after) and the spawn path are covered by tests, the spawn on a real pty. A clean quit clears the in-memory restored-argv guard, so only a crash saves a fresh resume `tried`; `/restart` strips `resume` both when snapshotting and in `resume_window`. **B1 done 2026-12-15** (crew-app `skillcli.rs` + `skillguide.md`, `include_str!` into the binary: `crew skill show` prints the guide, then `You are in crew pane pane:N ($CREW_PANE).` or that `$CREW_PANE` is unset; `crew skill`/`help`/`-h` print usage, anything else exits 64; `crew skill show` in `crew --help` and CREW.md). Two recipe corrections from trying them live in a dev crew: `run --wait` prints no pane id unless `--json` (`{"code":C,"pane":"pane:N"}`), so the test recipe uses `--json`; `capture --last-command` needs the pane's shell to report command marks and says so otherwise, so the recipe reads `capture PANE --trim --lines 80` and names `--last-command` as the exact cut when marks exist. A test checks every `crew pane` verb, every flag and every `crew status` state the guide names against the commands' usage texts, and the exit codes against `crew pane`'s; 6 mutations all red. **B2 done 2026-12-15** (crew-app `skillsetup.rs` targets, command line and `status`; `skillchange.rs` setup/remove; `skillfiles.rs` reads and the atomic write; `skillhooks.rs`/`skillhookstate.rs` the settings.json merge; `skillstub.rs` the stub; `skilljson.rs` an ordered JSON value; `skilldiff.rs` the `--dry-run` diff; `hookcli.rs` a `crew hook` that exits 0 and prints nothing until B3, needed because an unknown first word falls through to launching the GUI). Choices: key order is kept by crew's own ordered value type, not by turning on serde_json's `preserve_order`, which would change key order for every crate; crew's hooks are one group per event appended after the user's groups, each `crew hook claude <Event> 2>/dev/null || true` with `timeout: 5` (Rex's shape without the `/bin/sh -c` wrapper), found again by the `crew hook claude ` lead; setup strips crew's old entries and appends, so twice = once; remove drops only groups, lists and the `hooks` key that removal emptied; a file that isn't JSON, or whose root/`hooks`/event list has another shape, is refused and nothing is written, and a refusal of either part writes neither file; a symlinked settings.json is written where it points and an existing file keeps its mode; the stub carries a marker line (`current` = exactly this crew's text, marker with other text = `outdated`, no marker or a folder of other files = `foreign`); `--force` replaces or deletes only SKILL.md and remove deletes the folder only when empty; `status` exits 0 only when both parts are current; `--agent codex` exits 64 (B4); `--project` uses the nearest folder up with `.git` and ignores `CLAUDE_CONFIG_DIR`. All six B3 events are installed now, so a later change to the set shows as `outdated`. 10 mutations all red (append instead of replace, sorted keys, dropping lists it did not empty, keeping an emptied `hooks`, status ignoring entry text, no foreign, replacing a symlink, dropping the mode, writing despite a refusal, `--project` ignoring `.git`). Checked live with the debug binary against a copy of the real `~/.claude/settings.json` in a temp `CLAUDE_CONFIG_DIR`: setup, status `current`, setup again writes nothing, remove gives the file back byte for byte, `crew hook claude Stop` exits 0 in 9 ms without opening the GUI. Setup was NOT run on the real account (the user's opt-in), and must not be until a crew with the `hook` word is the one on PATH (`~/.local/bin/crew`): an older crew opens the GUI for `crew hook`. A test holds `crew hook claude Stop` to exit 0 through the CLI dispatch (mutation: delete the arm). The round trip is by value and key order, not bytes: a file in another layout (compact, four spaces, CRLF) is reprinted in two-space form, and an empty `hooks` table or event list that existed before setup is gone after remove (tested by value with a compact file). Next: B3. **B4 done 2026-12-15** (crew-app `hookagent.rs`: an `Agent` (claude, codex) gives crew's hook lead `crew hook <agent> `, the hooked events, the resume command (`claude --resume <id>`, `codex resume <id>`) and the owner's process name; `skill setup|status|remove --agent codex` writes `~/.agents/skills/crew-panes/SKILL.md` (whatever `CODEX_HOME` says) and `$CODEX_HOME/hooks.json` (else `~/.codex`), `--project` the repo's `.agents/skills` and `.codex/hooks.json`; `crew hook codex SessionStart` prints the context and signs `codex resume <session_id>` for the nearest process named `codex`). Open question 3 closed from Codex's docs (developers.openai.com/codex/hooks, now learn.chatgpt.com/docs/hooks and build-skills), read 2026-12-15: hooks.json has Claude Code's event → groups → hooks shape, `timeout` in seconds; `SessionStart` gets `session_id`, `cwd`, `source`, `model` on stdin and its plain stdout becomes developer context; hooks are on by default (`[features] hooks = false` turns them off) and a new or changed hook is skipped until trusted in `/hooks`, which setup now says (it never edits config.toml or trust). Choice: Codex hooks only `SessionStart`. Its `SessionEnd` exists but its `reason` is always `other`, so a quit cannot be told from a closing pane, and a closing pane must keep the record; when Codex exits the record goes with its owner after the 2 s linger. Session ids are UUIDv7 (seen in this Mac's `~/.codex/session_index.jsonl`), which the built-in codex rule's `<uuid>` takes; a test runs the hook's own codex and claude argv through the shipped rules to a trusted rebuild. Setup's round trip is tested with this Mac's real Codex hooks.json shape (Rex's `/bin/sh -c` group with `statusMessage`). Checked live: `skill setup/status/remove --agent codex` on a scratch copy of this Mac's `~/.codex/hooks.json` (scratch `HOME` and `CODEX_HOME`): setup appends one group after Rex's, status `current`, setup again writes nothing, remove gives the file back byte for byte; and in a dev crew a stand-in `codex` binary (C, runs `printf payload | sh -c 'crew hook codex SessionStart …'` then sleeps) got the context line on stdout and a record `codex resume <v7 id>` that `crew pane resume` shows `trusted`, gone 5 s after the stand-in was killed. Test trap: `crew_hook_is_a_quiet_cli_word_not_a_gui_launch` (B3) runs the real env, so inside a crew pane (`CREW_PANE` set) it waits on stdin; run tests with `< /dev/null`. NOT verified: no Codex is installed here (`which codex` finds nothing), so no Codex has run the hook. Unknown: whether Codex hands `CREW_PANE`/`CREW_SOCKET`/`OSC7577_TOKEN` to hooks (if not, the hook does nothing, harmlessly), whether hooks have a tty (the socket needs none), and the running process's name (`codex` is assumed: the native binary; a node-only launcher would mean no owner, so no report). Known gap, pinned by a test: an npm Codex probably starts a `node` launcher that spawns the native `codex`; that owner's parent is `node`, which A5 calls `wrapped`, so it is not resumed (a Homebrew Codex run from a shell is). A fix would sign for the node launcher when its script is `codex`, but that needs a real install to confirm. First thing to check on a real Codex: whether its `shell_environment_policy` also filters hook env; a filter on names with `TOKEN` would drop `OSC7577_TOKEN`, so the context prints but no report goes. The skills folder was confirmed on this Mac: Rex's Codex skill is `~/.agents/skills/rex` (none in `~/.codex/skills`). Setup was not run on the real `~/.codex` or `~/.agents`. **A7 done 2026-12-16** (crew-term `ptyforeground.rs`: `PtyTerm::foreground_owner()` vets the foreground pid as an owner, `same_process` re-checks a vetted one in one lookup; crew-app `claudesessionfile.rs` find/refresh/sweep, cached on `TermPane.claude_file` by the 1 s poll's sweep loop; the saver and `crew pane resume` use it only for a pane with no record). Not a guess after all: Claude Code's `sessions/<pid>.json` maps the very pid to its session (see the section above). Off by default (`resume.claude_files`), no Settings switch. `TermPane` moved to `termpane.rs` with a `TermPane::new` (pane.rs fell under the line cap). The start-time check is one-sided (a file may be written any time after the process starts). 16 mutations all red, including "a report wins" in refresh, the saver and the cards, and the cached owner having to be the foreground pid (real-pty tests with a `cc`-built stand-in `claude` under `zsh -f -i`; macOS kills a copied `/bin/sleep`, and a symlink runs as `sleep`). Checked live with a REAL Claude Code 2.1.348 in a dev crew (`CLAUDE_CONFIG_DIR=~/.claude` for crew only; the pane's claude ran with it unset, or it shows first-run onboarding): its file appears at start (`startedAt` ~1 s after the OS start), nothing is listed until the first message writes the transcript, then `file ... trusted claude --resume <id>` and `session.toml` got it; `/clear` switched both to the new id within 5 s; `/exit` cleared them. Also checked with a stand-in: a `startedAt` 60 s early finds nothing. The user decided open questions 1 and 4 on 2026-12-06 (see below). Items 3 and 4 of the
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
report (A7, built 2026-12-16):

- Claude Code 2.1.348 writes `<config>/sessions/<pid>.json` for each running
  process (`pid`, `sessionId`, `cwd`, `startedAt` in ms, `procStart`, ...;
  seen on this Mac, where `<config>` is `$CLAUDE_CONFIG_DIR` or `~/.claude`),
  and keeps each session as `<config>/projects/<cwd-slug>/<uuid>.jsonl`.
- So this is not a guess. The 1 s poll reads the file named after the pane's
  **foreground** pid, vetted like an owner (crew's user, below the pane's
  first process). It uses the file only when its `pid` matches and its
  `startedAt` is no more than 2 s before the OS start time (an older
  process's file for a reused pid is ignored; a later one is fine, since
  Claude Code writes it once it is up, about 1 s after start). It also needs a UUID `sessionId`, an absolute
  `cwd`, and an existing transcript, since a session with no message cannot
  be resumed. Two Claude panes in one folder can't swap sessions, and a
  `/clear` inside Claude Code is followed: checked with a real Claude Code
  2.1.348, where `/clear` rewrites `sessionId` at once (`startedAt` kept)
  and the new transcript exists right away.
- It builds a **synthetic record**, `claude --resume <id>`, judged by the
  same trust rule with the process's own launch line, so its flags are
  rebuilt and a wrapper still means no resume.

It is used only when the pane holds no OSC 7577 record (a report always
wins). It is **off by default** (`resume.claude_files = false`), because the
files are Claude Code's internals and the hook makes it unnecessary. It is
marked `file` (state column) / `from_file` (JSON) in `crew pane resume`. The
slug rule (every character that is not an ASCII letter or digit becomes `-`)
is pinned by a test against a folder name seen on this Mac. Very long paths
get another name, so their transcript is not found and the pane is not
resumed: the code fails closed. Known gaps: a `claude` started through
`node` (an npm install) is never found, because the lookup wants the process
named `claude`, though the trust rule would accept it. A resume saved while
the switch was on still comes back once after it is turned off (the saved
argv is judged by the rules, not by the switch).

## Part B: the agent skill and hook

### `crew skill setup | status | remove | show`

- **The skill is named `crew-panes`, not `crew`.** `crew` would clash with
  `.claude/commands/crew.md` in this repo and with the user's `crew` loop
  skill.

**What gets installed** (opt-in only, never done on first launch):

| Agent | Skill | Hook |
|---|---|---|
| Claude Code (`--agent claude`) | `~/.claude/skills/crew-panes/SKILL.md` (honours `CLAUDE_CONFIG_DIR`) | `hooks` entries in `~/.claude/settings.json` |
| Codex (`--agent codex`) | `~/.agents/skills/crew-panes/SKILL.md` | `~/.codex/hooks.json` (honours `CODEX_HOME`); `SessionStart` only (B4) |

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

One small subcommand. It exits 0 at once if `$CREW_PANE` or `$CREW_SOCKET`
is unset, so it's harmless outside crew. When it runs it prints nothing
except context text, and always exits 0.

**As built (B3, 2026-12-15).** Only two events are hooked:

| Claude Code hook | What `crew hook` does |
|---|---|
| `SessionStart` | Prints context: "You are running in crew pane pane:N ($CREW_PANE). Run `crew skill show` …" (no label or tab: that would cost a socket round trip). Signs a resume report, `argv = claude --resume <session_id>`, `cwd` = the payload's `cwd`, with `$OSC7577_TOKEN`. The `pid` is the **nearest ancestor named `claude`**; with none (an npm install shows as `node`) no report is sent, never the parent's pid. |
| `SessionEnd` | `reason` `prompt_input_exit` or `logout`: a resume `clear=1`. Anything else (`clear`, `resume`, `other`) sends nothing. |

**Deviation from the table this plan had:** the status rows (`UserPromptSubmit`
and `PostToolUse` → working, `Notification` → blocked, `Stop` → done) were
dropped, and B2's event list shrank to these two. Claude Code 2.1.348 writes
OSC 7501 itself. A bare `claude` with no crew hooks, in a dev crew pane, went
idle → working → blocked → done. Its blocked record carried
`approve Bash: sleep 3; touch …` about 3 s after the prompt. At about 6 s the
`Notification` hook replaced it with "Claude needs your permission". The
status hooks were redundant, made the card worse, and cost a process on
every tool call. Claude Code does **not** send OSC 7577, so the resume pair
is the hook's whole job.

**Claude Code facts, verified 2026-12-15.** Checked with the hooks reference
(code.claude.com/docs/en/hooks) and with a hook that logged its stdin in a
dev crew pane, on Claude Code 2.1.348:

- **`SessionStart` payload.** It has `session_id`, `transcript_path`, `cwd`,
  `source` (`startup`, `resume`, `clear`, `compact`, `fork`) and `model`.
  After `/clear`, a new `SessionStart` comes with a new `session_id`. Seen
  live: the record moved to the new id.
- **`Notification`.** `notification_type` is `permission_prompt`,
  `idle_prompt`, `elicitation_dialog` and others. `permission_prompt` comes
  only after the prompt has waited about 6 s. `idle_prompt` comes about 60 s
  after `Stop`. `PermissionRequest` fires at once, but it is not needed now.
- **`PostToolUse`** fires after a tool the user approved runs. Seen live.
- **`SessionEnd` reasons.** `/exit` gives `prompt_input_exit`, `/clear` gives
  `clear`, and `kill -HUP` gives `other`. A pane closing or crew quitting
  sends SIGHUP, so restore keeps the record. After `/exit`, `crew pane resume`
  was empty within 1 s, which is the clear, not the 2 s linger.
- **No controlling tty.** The docs say: "command hooks run in their own
  session without a controlling terminal. The hook process and any child
  processes can't open `/dev/tty`." The spike showed `tty: not a tty` and
  `/dev/tty` failing. `crew status` cannot work from a hook.
- **The hook's parent.** It is `sh -c` when the command has `|| true`, as
  crew's does. When `sh` execs a bare command, the parent is `claude`
  itself. Claude's parent was the pane's `/bin/bash` wrapper.
- **Stdout.** Only `SessionStart` and `UserPromptSubmit` stdout reaches the
  conversation.
- **Timing.** `SessionEnd` hooks get 1.5 s by default. The hook takes about
  20 ms on a debug build: 16 ms of that is process start, plus the socket.
  The owner-name walk is checked on macOS only.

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

**Where the hook writes.** Over the crew socket only: `$CREW_SOCKET` as the
pane exported it, never a path derived from `HOME`, which a program in the
pane may have changed. The request is
`Pane{pane: $CREW_PANE, act: Report{seq}}`, and `seq` is the exact
`ESC ] 7577 ; … ESC \` sequence a program would have written.

- The pane checks it with the same code as a written one: `mac` with the
  pane's token, the time window, and an owner in the pane's tree. So it is
  no weaker. It never reaches the terminal's parser.
- A 7501 `?` is refused there, because its answer would go into the
  program's input.
- It is local only: the `Pane` op never crosses the relay (D7 in file 1).
- An older crew answers "does not know"; the hook ignores that and exits 0.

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
| B3 | `crew hook claude <event>`: context and resume report over the socket (status dropped: Claude Code sends OSC 7501 itself) | B2, A3, file 1 step 9 |
| B4 | Codex skill + hook | B3, open question 3 |
| A7 | (optional, off by default) resume a hookless `claude` from Claude Code's `sessions/<pid>.json` | A6 |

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
2. **ANSWERED 2026-12-15: no.** Claude Code hooks run without a
   controlling tty (docs and spike), so the socket is the hook's only path.
3. **ANSWERED 2026-12-15 from Codex's docs** (see B4 above). Same shape as
   Claude Code's; crew hooks `SessionStart` only. Not checked on a running
   Codex: none is installed here.
4. **DECIDED 2026-12-06: stay manual** (user: "Okay") until file 3 exists.
   The text below was the question.
   Should `/restore` stay manual, or happen automatically on launch? Crew is
   pull-based today. Auto-restore with resumed agents is much stronger: for
   example, a reboot brings back three Claude sessions running. Recommend
   keeping it manual until file 3 exists.
5. Not read: the text of Rex's guide (`rex __internal skill`), and what
   `rex __internal session-start` does with its payload. Both are on this Mac.
   Running them would start Rex's server, so it is the user's call.
