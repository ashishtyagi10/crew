//! The `<arg>` forms of the slash commands — one `else if let` chain, and the
//! "no such command" answer at the end of it.
//!
//! Split out of [`crate::dispatch`] for the line cap, and moved whole rather
//! than divided by subject: the chain's ORDER is load-bearing (`find ` must be
//! tried after `findall `, or `/findall x` routes to `/find`), and an order
//! spread across files is one nobody can read.
use crate::app::CrewApp;

impl CrewApp {
    /// Run a slash command that carries an argument, or say no such command
    /// exists — with the closest match, when there is one.
    pub(crate) fn run_slash_with_arg(&mut self, other: &str) {
        if let Some(a) = other.strip_prefix("look ") {
            self.look_command(a.trim());
        } else if let Some(a) = other.strip_prefix("inbox ") {
            self.inbox_command(a);
        } else if let Some(a) = other.strip_prefix("clear ") {
            match a.trim() {
                "all" => self.clear_all_scrollback(),
                "log" => self.clear_log(),
                x => self.set_status(format!("/clear has no \u{201c}{x}\u{201d} — all, log")),
            }
        } else if let Some(a) = other.strip_prefix("close ") {
            match a.trim() {
                "all" => self.close_all_panes(),
                "others" => self.close_other_panes(),
                x => self.set_status(format!("/close has no \u{201c}{x}\u{201d} — all, others")),
            }
        } else if let Some(a) = other.strip_prefix("errors ") {
            match a.trim() {
                "all" => self.find_errors_everywhere(),
                x => self.set_status(format!("/errors has no \u{201c}{x}\u{201d} — all")),
            }
        } else if let Some(a) = other.strip_prefix("todo ") {
            self.todo_command(a.trim());
        } else if let Some(term) = other.strip_prefix("findall ") {
            self.find_all(term);
        } else if let Some(term) = other.strip_prefix("find ") {
            // `/find all <text>` is the folded `/findall`; a search FOR the
            // word "all" is still reachable as `/find all` with nothing
            // after it meaning the hint, and `/findall all` meaning it.
            match term.trim().strip_prefix("all ") {
                Some(t) => self.find_all(t.trim()),
                None => self.find_in_terminal(term.trim()),
            }
        } else if let Some(a) = other.strip_prefix("tab ") {
            self.tab_command(a);
        } else if let Some(g) = other.strip_prefix("autopilot ") {
            self.autopilot_command(g);
        } else if let Some(n) = other.strip_prefix("name ") {
            self.name_focused_pane(n.trim());
        } else if let Some(c) = other.strip_prefix("run ") {
            self.run_in_pane(c);
        } else if let Some(f) = other.strip_prefix("dump ") {
            self.dump_focused_pane(f);
        } else if let Some(n) = other.strip_prefix("font ") {
            self.set_font_cmd(n);
        } else if let Some(g) = other.strip_prefix("goal ") {
            self.spawn_goal_pane(g.trim());
        } else if let Some(f) = other.strip_prefix("batch ") {
            self.spawn_batch_pane(f.trim());
        } else if let Some(f) = other.strip_prefix("md ") {
            // `/md` is the markdown-shaped door: a document, in a
            // window, where it can be edited. `/view` keeps opening a
            // pane, which is what Cmd+click on a path, `/diff` and
            // `/out` all want.
            self.queue_doc_window(f.trim());
        } else if let Some(f) = other.strip_prefix("view ") {
            // The three subjects are the viewer's own contents rather than a
            // path, so they are matched before anything is treated as one —
            // a file really called `diff` is still `/view ./diff`.
            match f.trim() {
                "diff" => self.diff_in_pane(),
                "blame" => self.blame_command(),
                "log" => self.open_log(),
                path => self.open_to_edit(path),
            }
        } else if let Some(f) = other.strip_prefix("doc ") {
            // The window is opened on the next tick: only a winit
            // callback holding the ACTIVE event loop can make one,
            // and a command dispatch is not one (see `docwin`).
            self.queue_doc_window(f.trim());
        } else if let Some(n) = other.strip_prefix("notify ") {
            self.notify_command(n.trim());
        } else if let Some(t) = other.strip_prefix("theme ") {
            self.set_theme_cmd(t.trim());
        } else if let Some(a) = other.strip_prefix("crt ") {
            self.crt_command(a.trim());
        } else if let Some(a) = other.strip_prefix("3d ") {
            self.backdrop_3d_command(a.trim());
        } else if let Some(w) = other.strip_prefix("weight ") {
            self.weight_command(w.trim());
        } else if let Some(s) = other.strip_prefix("smooth ") {
            self.smooth_command(s.trim());
        } else if let Some(s) = other.strip_prefix("gamma ") {
            self.gamma_command(s.trim());
        } else if let Some(f) = other.strip_prefix("tools ") {
            self.open_tools(f.trim());
        } else if let Some(a) = other.strip_prefix("watching ") {
            self.open_watching(a.trim());
        } else if let Some(n) = other.strip_prefix("out ") {
            match n.trim() {
                "list" => self.open_blocks(),
                arg => self.open_last_output(arg),
            }
        } else if let Some(m) = other.strip_prefix("marks ") {
            self.marks_command(m.trim());
        } else if let Some(m) = other.strip_prefix("motion ") {
            self.motion_command(m.trim());
        } else if let Some(d) = other.strip_prefix("density ") {
            self.density_command(d.trim());
        } else if let Some(d) = other.strip_prefix("nav ") {
            self.nav_command(d.trim());
        } else if let Some(d) = other.strip_prefix("weather ") {
            self.weather_command(d.trim());
        } else if let Some(v) = other.strip_prefix("invisibles ") {
            self.invisibles_command(v.trim());
        } else if let Some(l) = other.strip_prefix("leading ") {
            self.leading_command(l.trim());
        } else if let Some(c) = other.strip_prefix("contrast ") {
            self.contrast_command(c.trim());
        } else if let Some(v) = other.strip_prefix("shapes ") {
            self.shapes_command(v.trim());
        } else if let Some(g) = other.strip_prefix("gradient ") {
            self.gradient_command(g.trim());
        } else if let Some(m) = other.strip_prefix("model ") {
            self.set_model_cmd(m.trim());
        } else {
            // Nothing matched. This used to fall through in silence,
            // so a typo did nothing and looked exactly like a command
            // that ran and had nothing to say — and a palette row
            // whose arm was deleted would have looked the same. The
            // broker has always answered "unknown construct"; the app
            // owes the same courtesy.
            if let Some(msg) = pane_only(other) {
                self.set_status(msg);
                return;
            }
            let hint = crate::suggest::closest_command(other);
            self.set_status(match hint {
                Some(c) => format!("unknown command /{other} — did you mean {c}?"),
                None => format!("unknown command /{other}"),
            });
        }
    }
}

/// The answer for a construct the AGENT PANE's composer offers but the input
/// bar does not — `/doctor`, `/logout`, `/export` and the rest of
/// [`crate::chatcomplete::CONSTRUCTS`] that have no arm here.
///
/// Without this the fuzzy matcher had the floor, and `/doctor` was answered
/// with "did you mean /doc?" — the document window, a different thing
/// entirely. The command is real; it is standing in the wrong place that is
/// the problem, and the status should say where the right place is.
pub(crate) fn pane_only(typed: &str) -> Option<String> {
    let name = typed.split_whitespace().next()?.to_lowercase();
    let slash = format!("/{name}");
    crate::chatcomplete::CONSTRUCTS
        .contains(&slash.as_str())
        .then(|| format!("{slash} runs in an agent pane — open one with /smith and type it there"))
}
