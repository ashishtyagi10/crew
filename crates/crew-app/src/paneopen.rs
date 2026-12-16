//! Opening a labeled terminal pane without deciding focus: Cmd+D-style
//! spawns focus it ([`CrewApp::spawn_labeled_terminal_in`]), `crew pane run`
//! leaves the keyboard where it was unless asked ([`crate::panerun`]).
use crate::app::{CrewApp, FALLBACK_SIZE};
use crate::pane::{Pane, PaneContent, TermPane};
use crate::spawn::{hydrated_env, PLACEHOLDER_RECT};
use crew_term::PtyTerm;

impl CrewApp {
    /// Spawn `command args` in a new pane labeled `label`, starting in `cwd`
    /// (the inherited directory for `None`), and push it last. Focus, tab and
    /// visibility are the caller's. The new pane's index, or why it failed.
    pub(crate) fn open_terminal(
        &mut self,
        command: &str,
        args: &[String],
        label: String,
        cwd: Option<std::path::PathBuf>,
    ) -> Result<usize, String> {
        let grid = self
            .renderer
            .as_ref()
            .map(Self::current_grid)
            .unwrap_or(FALLBACK_SIZE);
        let uid = crate::paneaddr::next_uid();
        let mut env = hydrated_env();
        env.extend(crate::paneenv::vars(uid));
        let env = crate::paneenv::borrow(&env);
        let pty = PtyTerm::spawn_with_env(grid, command, args, cwd.as_deref(), &env)
            .map_err(|e| e.to_string())?;
        let input = pty.writer();
        // rect/grid are placeholders; build_frame's relayout sizes the pane
        // to the content area (right of the sidebar) on the next frame.
        let pane = Pane {
            glide: crate::glide::Glide::default(),
            content: PaneContent::Terminal(Box::new(TermPane {
                pty,
                input,
                cmd: None,
                cmd_since: None,
                tail: Default::default(),
                read_at: 0,
                spans: Default::default(),
                trail: Default::default(),
                find: None,
                copy: None,
                claude_file: None,
                images: Default::default(),
            })),
            grid,
            rect: PLACEHOLDER_RECT,
            label: Some(label),
            name: None,
            dir: cwd,
            activity: false,
            bell: false,
            hidden: false,
            attention: None,
            born_ms: crate::anim::now_ms(),
            uid,
            zoom: None,
            tab: 0,
        };
        self.panes.push(pane);
        self.apply_notify_patterns();
        self.apply_scrollback();
        Ok(self.panes.len() - 1)
    }
}
