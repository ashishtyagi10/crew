//! Super-chord (Cmd/Ctrl + key) dispatch, and stepping through the panes.
use crate::app::CrewApp;

/// Status label when toggling broadcast (input → all panes). The on-label
/// names the way out: the mode has no chord, so nothing you press by
/// reflex will undo it either.
pub(crate) fn broadcast_label(on: bool) -> &'static str {
    if on {
        "broadcast: typing goes to every terminal \u{2014} /broadcast turns it off"
    } else {
        "broadcast: off"
    }
}

/// The next index after `from` (wrapping) whose `active` flag is set, or `None`.
pub(crate) fn next_active_index(active: &[bool], from: usize) -> Option<usize> {
    let n = active.len();
    if n == 0 {
        return None;
    }
    (1..=n).map(|s| (from + s) % n).find(|&i| active[i])
}

impl CrewApp {
    /// Step focus to the previous/next VISIBLE pane (wrapping), skipping panes
    /// minimized into the nav — cycling is incidental traversal, so it must
    /// not restore them (the nav row and Cmd+digit are the explicit paths).
    pub(crate) fn focus_visible_step(&mut self, dir: i32) {
        let vis: Vec<usize> = (0..self.panes.len())
            .filter(|&i| !self.panes[i].hidden && self.in_active_tab(i))
            .collect();
        let Some(n) = i32::try_from(vis.len()).ok().filter(|&n| n > 0) else {
            return;
        };
        let pos = vis.iter().position(|&i| i == self.focused).unwrap_or(0) as i32;
        self.focused = vis[((pos + dir).rem_euclid(n)) as usize];
    }

    /// Focus the next pane (wrapping) that has unseen activity.
    pub(crate) fn focus_next_active(&mut self) {
        let active: Vec<bool> = self.panes.iter().map(|p| p.activity).collect();
        if let Some(i) = next_active_index(&active, self.focused) {
            self.focused = i;
            self.input.focused = false;
        }
    }

    /// Cmd+.: focus the next pane blocked on the user, wrapping (see
    /// [`crate::blocked`]); a status note when none is waiting.
    pub(crate) fn focus_next_blocked(&mut self) {
        let now = crate::anim::now_ms();
        let blocked: Vec<bool> = self
            .panes
            .iter()
            .map(|p| crate::blocked::pane_blocked(p, now))
            .collect();
        match next_active_index(&blocked, self.focused) {
            Some(i) => {
                self.focused = i;
                self.input.focused = false;
            }
            None => self.set_status("no pane is waiting"),
        }
    }

    /// Ctrl+Tab / Ctrl+Shift+Tab: the next or previous pane of the tab on
    /// screen, minimized ones included (wrapping).
    pub(crate) fn cycle_tab_panes(&mut self, dir: i32) {
        let mine: Vec<usize> = (0..self.panes.len())
            .filter(|&i| self.in_active_tab(i))
            .collect();
        let Some(n) = i32::try_from(mine.len()).ok().filter(|&n| n > 0) else {
            return;
        };
        let pos = mine.iter().position(|&i| i == self.focused).unwrap_or(0) as i32;
        self.input.focused = false;
        self.focused = mine[((pos + dir).rem_euclid(n)) as usize];
    }

    /// Handle a Super-chord key.  Returns `true` if the app should exit.
    pub(crate) fn handle_super_chord(&mut self, s: &str) -> bool {
        match s {
            // Cmd+Enter: a reply being written in the inbox goes.
            "" if self.inbox_send() => {}
            "i" => self.input.focused = !self.input.focused,
            "," => self.spawn_settings_pane(),
            "g" => self.toggle_sidebar(),
            "t" => self.new_tab(),
            "d" => self.spawn_new_pane(),
            "M" => self.input.prefill("/tab move "),
            // Cmd+Shift+T, the browser's undo-close — the shifted character
            // arrives as its own logical key, exactly like `{` and `}` above.
            "T" => self.reopen_pane(),
            // The echo test pane where it is installed (a dev build); a
            // release ships only `crew`, and there Cmd+J opens agent smith
            // rather than an error toast about a binary it never had.
            "j" => {
                let cmd = Self::echo_plugin_cmd();
                match std::path::Path::new(&cmd).is_absolute()
                    && !std::path::Path::new(&cmd).exists()
                {
                    true => self.spawn_crew_pane(),
                    false => self.spawn_chat_pane(&cmd),
                }
            }
            // Cmd+O: agent smith. This used to spawn a chat pane on a
            // `crew-orchestrator-plugin` binary nothing builds any more — a
            // chord that opened a dead pane, listed nowhere.
            "o" => self.spawn_crew_pane(),
            // Cmd+;: hand the focused pane's failed command to smith.
            ";" => self.fix_focused_with_smith(),
            // Cmd+Shift+C: the last (or jumped-to) command's output, copied.
            "C" => self.copy_command_output(),
            "X" => self.copy_mode_toggle(),
            "w" => return self.request_close(self.focused),
            // Cmd+F: find-in-conversation on a focused chat pane (no-op
            // elsewhere, so the chord stays free for other pane kinds later).
            // Opening closes the other composer modals — one at a time, the
            // same rule `ChatPane::on_input` enforces; the histsearch close
            // restores the composer draft it saved.
            "f" => {
                if let Some(crate::pane::PaneContent::Chat(c)) =
                    self.panes.get_mut(self.focused).map(|p| &mut p.content)
                {
                    crate::chathistsearch::close_restoring(&mut c.histsearch, &mut c.input);
                    c.palette = None;
                    c.mention = None;
                    c.find = Some(crate::chatfind::ChatFind::default());
                } else if !self.term_find_open() {
                    // Not a terminal either: the bar's `/find`, typed and
                    // waiting, rather than a chord that silently misses.
                    self.input.prefill("/find ");
                }
            }
            // Cmd+P: go to file (VS Code, Zed, Cursor) — the `/view` picker,
            // which fuzzy-matches every file under the pane's folder.
            // The walk starts on the chord, so it has landed by the first
            // letter typed rather than one keystroke after it.
            "p" => {
                self.input.prefill("/view ");
                crate::pathtree::files(&self.input.cwd, crate::anim::now_ms());
            }
            // Cmd+E: label everything on the focused pane worth reaching —
            // URLs, file references, hashes — and reach it with one letter.
            "e" => self.open_hints(),
            "E" => self.explorer_keys_toggle(),
            // Cmd+N: another canvas — a whole crew window, with its own grid,
            // its own focus and its own input bar (see `canvas`).
            "n" => self.want_window = true,
            "k" => self.clear_focused_scrollback(),
            "m" => self.toggle_maximize(),
            "[" => self.focus_visible_step(-1),
            "]" => self.focus_visible_step(1),
            "{" => self.step_tab(-1),
            "}" => self.step_tab(1),
            "z" => self.toggle_zoom(),
            "a" => self.focus_next_active(),
            // Cmd+.: jump to the next pane waiting on the user (see `blocked`).
            "." => self.focus_next_blocked(),
            "c" => self.copy_screen(),
            // Cmd+S saves a focused settings form, and does nothing anywhere
            // else. It used to toggle broadcast — the chord every editor
            // uses for "save", pressed by habit inside a terminal, silently
            // mirrored the keystrokes that followed into every other shell
            // (a Claude Code session typed itself into its neighbour). A
            // mode that copies your typing is reached by name: `/broadcast`.
            // In the inbox's box it saves a Gmail draft.
            "s" if self.inbox_save_draft() => {}
            "s" => {
                self.save_focused_settings();
            }
            "v" => self.paste_or_find(),
            // Font zoom: Cmd+= / Cmd+- grow/shrink, Cmd+0 resets to default.
            "=" | "+" => self.set_font(self.config.font_size + 1.0),
            "-" | "_" => self.set_font(self.config.font_size - 1.0),
            "0" => self.set_font(14.0),
            // Cmd+/ (and Cmd+? on the shifted key): the keyboard-shortcuts
            // overlay, which for its whole life had no keyboard shortcut —
            // `/keys` typed into the bar was the only way to it. The chord
            // every other app on the machine uses for the same panel.
            "/" | "?" => self.open_help(),
            s if s.len() == 1 => {
                if let Some(d) = s.chars().next().and_then(|c| c.to_digit(10)) {
                    if d >= 1 {
                        let i = (d - 1) as usize;
                        if i < self.panes.len() {
                            self.focused = i;
                        }
                    }
                }
            }
            _ => {}
        }
        false
    }
}

#[cfg(test)]
#[path = "chords_tests.rs"]
mod tests;
