# crew panes: a guide for agents

You are in crew, a terminal with panes. `crew pane` lets you open a pane
beside you, run something in it, read its screen and close it, without
taking the user's keyboard.

## Where you are

- `$CREW_PANE` is your own pane (`pane:N`). A `crew pane` command that names
  no pane acts on it, and `run` opens its new pane in your tab.
- "Here", "beside you" or no pane named means a new pane in your tab. A pane
  the user names is its label or name: `crew pane ls` lists them all.
- `$CREW_PANE` unset: you are not in a crew pane. Run `crew pane ls` and
  pick one, or ask the user.

## Recipes

Run the tests beside you and read the result:

    crew pane run --wait --json -- cargo test

prints `{"code":C,"pane":"pane:N"}` and exits with the command's code. Then:

    crew pane capture pane:N --trim --lines 80

`--last-command` instead of `--lines` cuts exactly the command's output, but
only when the pane's shell reports where commands start and end; otherwise
it says so and exits 1.

Start a server out of sight, then read it until it says it is listening:

    crew pane run --hidden --label devserver -- npm run dev
    crew pane capture devserver --trim --lines 20

- Read another pane: `crew pane capture NAME --trim` (`--scrollback` for
  its history).
- Type into a REPL or a prompt: `crew pane send -p NAME --submit 'text'`.
  Keys: `crew pane keys -p NAME ctrl+c`.
- Wait for a run you started: `crew pane wait pane:N --for 10m` (exit 124
  when the time runs out).
- Close what you opened: `crew pane close pane:N`.

Say what you are doing on your own pane's card:

    crew status working "running the tests"
    crew status blocked --kind question "which branch?"
    crew status done
    crew status clear

## Etiquette

- Close only panes you opened: keep the `pane:N` that `run` printed.
- Never `send` or `keys` into a pane you did not open unless the user asked.
- Never take the focus: no `--focus` and no `crew pane focus` unless asked.
- Use `--hidden` for servers and watchers that run for long.
- Exit codes: 0 ok, 1 the act failed, 2 bad command line, 3 no such pane (or
  more than one), 4 crew not running. `crew pane --help` lists every flag.
