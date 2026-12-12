# UI polish: the gaps a review of crew's chrome found

Status: planned 2026-12-11. Source: a Grok Build review of crew's UI the same
day ("what can be improved in UI of crew"). The user then asked it to "make a
detail plan for each item, save it and start implementing sequentially"; Grok
hit its usage limit before it saved anything, so this file is that plan,
written against the code.

**Progress (2026-12-12): A–G merged to main**, each mutation-checked, the
full gate green. **None had a live check with the verify harness**: this
session's osascript has no Accessibility permission and screencapture no
Screen Recording permission. Step E's "confirm with a shot first" was answered
from `chatchecklist::split`'s arithmetic and a draw test instead. A follow-up
merge fixed three things a review found in A–C (the bell pulse dropped the
modern gradient ring mid-pulse; the on-screen dot marked unfocused
zoom-by-kind panes; a short local host name read as remote). **Step H built
(2026-12-12)** as option (b), the user having said "build H" without choosing:
the chords stay window-wide; `/font pane <n>` / `reset` sets the focused
SHELL's text size (chat and dashboards draw charts in the window's cell, so
they wait); not kept across a restart; a pane in its own size draws no row
marks on its border (they stand on frame rows its content no longer
shares). Checked headless (7 app + 3 renderer tests, 9 mutations red) and by
an offscreen GPU shot of two shells at two sizes
(`panefontshot_tests.rs`); not in the running app. Untested: the one line in
`build_frame` that measures the sizes through the renderer (tests have no
renderer and measure themselves). Left as it was: `rules.rs`'s one-entry
cache, which a frame mixing two sizes now misses once per scene (cost, not
correctness).

## Goal

The chrome stays as it is: auto-tiled grid, fieldset cards, activity bar, no
title bars, motion that stays in the palette. These items add orientation and
feedback on top of it.

## The review's list, checked against the code (2026-12-11)

| # | Item | Verdict | Where |
|---|---|---|---|
| 1 | Host badge on a pane's legend | Needed. OSC 7's host is parsed and thrown away | `crew-term/src/osc.rs:340 parse_file_uri`, `ptyview.rs:117 take_cwd`, legend in `viewpane/editable.rs:26 pane_legend` → `Pane::title_text` (`pane.rs:122`) |
| 2 | Bell visible on the card while crew is focused | Needed. A bell toasts and puts `!` on the border of an UNfocused pane only; attention markers pulse in the nav, never on the card. **A bell raises no OS banner** (`osnotify.rs:38 decide` passes only AgentDone/Failed), so a Dock bounce is new behaviour | `poll.rs:209,316-369`, `attention.rs`, `panecard.rs:276`, `cardcomet.rs`, `motion::level()` |
| 3 | Per-pane font size | Needed, and the expensive one: one `Renderer` owns the cell size (`applyconfig.rs:58 set_font_size`) | `chords.rs:174`, `scroll.rs:106`, `applyconfig.rs:108` |
| 4 | Option-click places the shell cursor | Needed. OSC 133 marks are kept (`crew-term/src/markpos.rs`), nothing uses Alt+click | `events.rs:~116`, `mouseroute.rs:40 report_press` |
| 5 | Progress survives a short tile | Partly. `chatchecklist::split` drops the plan's air row first, then the bar; confirm with a shot before changing anything | `chatplace.rs grants`, `chatchecklist.rs:55`, `chatturnbar.rs:60` |
| 6 | Activity-bar icon shows "pane on screen" too | Needed. Only "panel open" is drawn (`▎` stripe, accent ink) | `navicons.rs draw`, `navbar.rs:~105 bar_paint`, `navdrive.rs:79 content_shows` |
| 7 | Screen reader can operate the nav | Needed. The tree is read-only: window, pane groups, focused pane text | `a11y.rs`, `a11ytree.rs` |
| 8 | Settings previews appearance before Save | Needed. Only `SettingsAction::Apply` reaches `apply_settings`; Cancel just closes | `settingspane/press.rs:111`, `keys.rs:152`, `commit.rs` |
| 9 | Cmd-click `path:line` opens at the line | **Already done**: `linkclick.rs:96 open_path_token` → `strip_position` → `open_view` + `goto_last_view`, tested in `linkline_tests.rs`. Dropped | — |
| x | bash/fish shell marks; Dock bounce on a background bell | Later. Shell integration is zsh-only (`shellint.rs:11`) | — |

## Order (by cost, cheapest first)

2 → 6 → 1 → 4 → 5 → 8 → 7 → 3. Each is one `feat/<slug>` branch: sibling
`*_tests.rs` (mutation-checked), the full gate, a live check with the verify
harness, docs when a key changes, `--no-ff` merge to main. No CHANGELOG edit,
bump or tag; the daily release ships them.

## Steps

### Step A (item 2): the bell pulses the card's border

- A bell in ANY pane, focused or not, while the window has OS focus, starts a
  short border pulse on that card in the accent: two beats, about 600 ms, then
  the card is as before. Motion Off: no pulse (the `!` and the toast remain).
- One pulse per pane per 1 s, so a program spamming BEL doesn't strobe.
- The pulse state lives on `Pane` as a start instant; the draw reads it with
  the same clock as `attention.rs`. A frame is requested while a pulse runs.
- Tests: the pulse curve (0 at the ends, peak inside), the rate limit, Off.

### Step B (item 6): the activity-bar icon says the pane is on screen

- When a section's full pane is on screen, its icon carries a second mark
  (a dot under the glyph), independent of the `▎` "panel open" stripe.
- `bar_paint` gains the flag in its arguments AND its cache key.
- Tests: the mark appears for exactly the sections whose pane shows; the cache
  key changes with it.

### Step C (item 1): the host badge

- Keep OSC 7's host (`parse_file_uri` returns it). Store it on `Pane`.
- Badge only when the host is not this machine (OSC 7 from a local shell
  carries the local hostname; `localhost` and empty count as local).
- The host is text a program supplied: strip control/bidi/format characters
  (as `navcard::detail_of` does) and cap it at 24 chars.
- The legend reads `host: dir · cmd`; the badge's ink is the pane's hue.

### Step D (item 4): Option-click moves the shell cursor (macOS)

- macOS only: on Windows Alt+Click opens a URL/file (`docs/plan/window-keys.md`).
- Fires only when the click is on the live prompt's input line (after the last
  133 `B` mark, at or below it), not on the alt screen, and not when the
  program reports the mouse. Sends left/right arrow keys for the column
  difference.

### Step E (item 5): progress in a short tile

- First take a shot of four chat panes in a quarter tile to see what is lost.
  Only if the turn bar is lost while the code line survives, swap the order in
  `chatchecklist::split` so the bar outlasts the plan's steps.

### Step F (item 8): live preview in Settings

- Appearance fields (glass, motion, density, contrast, accent, theme) apply on
  change without being written to disk. Snapshot the live config when the form
  opens; Cancel, Esc and closing the pane restore it. Save persists the draft.
- Read `project-clamped-config-field-drop` first: `clamped()` has dropped
  fields before.

### Step G (item 7): screen reader can operate the nav

- Add the activity bar's sections as `Role::Button` nodes with names, and the
  tabs; handle accesskit's `Action::Click` by calling `press_nav_section`.

### Step H (item 3): per-pane font size

Needs its own design before code: the renderer's cell is window-wide, and
borders, nav and hit testing are measured in it. Write a short design here
first (per-pane cell metrics in `crew-render`, how the pty resizes, how hit
testing maps), and ask before building.

#### Design (2026-12-12, from a read of the renderer; built as (b), see Progress)

**Today.** One `CellGrid` holds the window's metrics (`cellgrid.rs:108`,
`cell_metrics` at `celltext.rs:522`: `cell_w = round(font*0.6)`,
`cell_h = round(font*leading)`). `set_scene` builds ONE `FontParams` and
`build_both`/`build_scene` take ONE `(cell_w, cell_h)` for every pane
(`scene.rs:149`); quads, borders, corners, relief, stretch, pictures and the
holo layer all read it. `TextArea.scale` is hard-coded 1.0 (`textprep.rs:31`).
No frame draws two text sizes today. App side, `frame_geometry()` hands ~40
sites the global `cw, ch`; the pane-content ones are `panefit::relayout_one`
(grid + `pty.resize` + `set_cell_px`), `openurl::cursor_rowcol` +
`panefit::content_origin` (hit testing), `mousepixel::pane_px`,
`cardmarks`, `failmark`. Cmd+= / Cmd+- / Cmd+0 / Cmd+wheel / `/font` all go
through `set_font` → `apply_settings`: window-wide and persisted.

**Shape.**
1. `Pane.font: Option<f32>` (logical pt; `None` = the window's). Not
   persisted in the first cut.
2. `PaneScene.font: Option<FontParams>` / `cell: Option<(f32, f32)>`;
   `build_scene` uses the pane's when present, else the global ones — the
   SAME values, so a frame with no override is byte-identical (assert it:
   scene hash with every `font: None` equals today's).
3. The FRAME stays on the window grid: the card's border, legend, buttons
   and the gutter keep the global cell (`card_inner_cells`, `layout.rs:30`'s
   "can never disagree" contract is untouched). Only the inside — the
   content rect `content_origin` returns — is measured in the pane's cell:
   `relayout_one` sizes the grid and the pty from the inner rect / pane cell,
   `cursor_rowcol` and `pane_px` divide by the pane cell.
4. A `metrics(pane) -> (cw, ch)` helper that every pane-content site calls
   instead of `frame_geometry()`'s pair; the nav, input bar and popups keep
   the global one.
5. Renderer caches: `rules.rs` `LAST` (one entry) becomes a small map;
   prewarm stays global-only (an override's first frame rasterizes lazily);
   `set_font_size` must not run for a per-pane change (it clears the swash
   cache for everyone).

**Open decision (ask before building).** What do the chords mean once panes
can differ? (a) Cmd+= / Cmd+- / Cmd+0 change the FOCUSED pane, a new
chord (or `/font all`) changes the window — what iTerm2 and kitty do; or
(b) the chords stay window-wide and a per-pane size is only `/font pane N`.
(a) changes long-standing keys; (b) adds nothing to the keys. Also: does an
override survive restart (session file)?

**Cost.** crew-render: `PaneScene` + `build_scene` plumbing and the caches
(medium, the risky part — every geometry site in `scene.rs` must take the
pane's cell). crew-app: ~6 pane-content sites + the chord/command. Verify
needs the live harness: byte-identical-when-unset is testable headless, a
mixed-size frame is not.
