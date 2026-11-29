use std::io::Write;
use std::path::Path;

use anyhow::Context;
use crew_render::CellView;
use crew_term::{GridSize, PtyTerm, TermModel};

use crate::chat::ChatPane;
use crate::dashpane::DashPane;
use crate::diskpane::DiskPane;
use crate::farpane::FarPane;
use crate::layout::Rect;
use crate::session::to_cellviews;
use crate::settingspane::SettingsPane;
use crate::swarmpane::SwarmPane;
use crate::todopane::TodoPane;
use crate::usagepane::UsagePane;
use crate::viewpane::ViewPane;

/// Raw terminal pane: owns its PTY and writer.
pub struct TermPane {
    pub pty: PtyTerm,
    pub input: Box<dyn Write + Send>,
    /// The foreground command (e.g. `claude`), shown beside the directory in
    /// the title; `None` when idle. Refreshed ~1×/s by `poll_panes`.
    pub cmd: Option<String>,
    /// When `cmd` started — gates "command finished" on a minimum runtime.
    pub cmd_since: Option<std::time::Instant>,
    /// The blocked-on-a-human detector: tail stability plus the last
    /// prompt-match verdict, stepped ~1×/s by [`crate::blocked::observe`].
    pub tail: crate::blocked::TailWatch,
    /// How many lines this pane's buffer held when you last read it — the
    /// boundary [`crate::unread`] draws, and what the card's `N new` counts
    /// from. Follows the tail while the pane is focused at its live bottom
    /// (watching is reading), and is stamped whenever you type into it
    /// (answering is reading) or scroll back down to the bottom.
    pub read_at: usize,
    /// Each command's output span ([`crate::cmdspan`]), for `/out`.
    pub spans: crate::cmdspan::Spans,
    /// Pictures this pane's program asked to show ([`crate::termimg`]).
    pub(crate) images: crate::termimg::TermImages,
    /// The caret's fading streak ([`crate::cursortrail`]), fed only while
    /// focused, so an unfocused program moving its cursor costs no frame.
    pub(crate) trail: crate::cursortrail::Trail,
    /// The Cmd+F find bar, while open ([`crate::termfind`]).
    pub(crate) find: Option<crate::termfind::TermFind>,
    /// Copy mode (vi keys, a caret, `y`), while on ([`crate::copymode`]).
    pub(crate) copy: Option<crate::copymode::CopyMode>,
}

/// Discriminated union of pane kinds. A handful of instances exist at once
/// (one per tile), so the size spread between variants is not worth the
/// match-site churn of boxing every large pane type.
#[allow(clippy::large_enum_variant)]
pub enum PaneContent {
    Terminal(Box<TermPane>),
    Chat(ChatPane),
    Settings(SettingsPane),
    Far(FarPane),
    Swarm(SwarmPane),
    View(ViewPane),
    Todo(TodoPane),
    /// `/usage` — the spend ledger, drawn (heatmap, split, cost per day).
    Usage(UsagePane),
    /// `/disk` — where the space went, as a treemap.
    Disk(DiskPane),
    /// `/dash` — the machine and the week, on one screen.
    Dash(DashPane),
    /// `/inbox` — Gmail, read-only, in a pane.
    Inbox(Box<crate::inbox::InboxPane>),
}

/// A single pane: owns its content, grid size, and pixel rect.
pub struct Pane {
    pub content: PaneContent,
    pub grid: GridSize,
    pub rect: Rect,
    /// The springs behind `rect` during a grid reflow (see [`crate::glide`]).
    ///
    /// `rect` stays the rect the pane was DRAWN at, because that is what
    /// hit-testing, relayout and every other reader wants; this is the
    /// velocity that got it there, which is what lets a second grid change
    /// mid-reflow continue the motion instead of restarting it.
    pub glide: crate::glide::Glide,
    /// Optional label for routing host actions to this pane.
    pub label: Option<String>,
    /// User-set pane name (via `/name`), shown in the title bar when present.
    pub name: Option<String>,
    /// The pane's working directory, if known — its folder name is shown as the
    /// title (below a `/name` override). Seeded at spawn and kept live: a `cd`
    /// inside the pane (reported via OSC 7, see `poll_panes`) updates it.
    pub dir: Option<std::path::PathBuf>,
    /// Unseen output since this pane was last focused (drives the activity dot).
    pub activity: bool,
    /// The program rang the bell since this pane was last focused.
    pub bell: bool,
    /// User-minimized into the left-nav PANES list (the `[-]` border button):
    /// excluded from the grid (and the LRU strip) until focused again. Named
    /// `hidden` because "minimized" already means the LRU bottom strip.
    pub hidden: bool,
    /// A "needs you" marker (bell / watched pattern / command finished) raised
    /// while the pane wasn't focused — blinks on its nav row, then holds steady
    /// until the pane is focused again. See the `attention` module.
    pub attention: Option<crate::attention::Attention>,
    /// When this pane came into being, on the shared animation clock — the
    /// start of its assemble animation (see [`crate::panecard`]). A field on
    /// the pane, not a timeline in the app: panes are pushed, closed and
    /// reordered from a dozen places, so anything keyed on position or count
    /// animated the wrong card when two of those met in one frame.
    pub born_ms: u64,
    /// Cmd+Z's word on whether this pane takes the whole content area when
    /// focused; `None` leaves it to the kind ([`crate::panezoom`]).
    pub zoom: Option<bool>,
    /// The tab it lives in ([`crate::tabs`]); `0` until the next frame adopts it.
    pub tab: u32,
}

impl Pane {
    /// Short label for the pane's title bar: the user-set name if any, else the
    /// folder the pane was opened in, else the program-set title, else the kind.
    pub fn title_text(&self) -> String {
        if let Some(name) = &self.name {
            return name.clone();
        }
        match &self.content {
            PaneContent::Terminal(t) => {
                // Folder name, plus the foreground command when one is running
                // (`crew · claude`); the folder wins over an OSC title.
                let dir = self.dir.as_deref().and_then(dir_label);
                match (dir, t.cmd.as_deref()) {
                    (Some(dir), Some(cmd)) => format!("{dir} · {cmd}"),
                    (Some(dir), None) => dir,
                    (None, Some(cmd)) => cmd.to_string(),
                    (None, None) => {
                        let ti = t.pty.title();
                        if ti.is_empty() {
                            "shell".into()
                        } else {
                            ti
                        }
                    }
                }
            }
            PaneContent::Chat(c) => {
                if c.show_source {
                    "chat · source".into()
                } else {
                    "chat".into()
                }
            }
            PaneContent::Settings(_) => "settings".into(),
            PaneContent::Far(_) => "far".into(),
            PaneContent::Swarm(_) => "swarm".into(),
            PaneContent::View(v) => v.title(),
            PaneContent::Todo(_) => "todo".into(),
            PaneContent::Usage(_) => "usage".into(),
            PaneContent::Dash(_) => "dash".into(),
            PaneContent::Inbox(i) => i.legend(),
            // The map is always OF somewhere: the card's legend says which
            // folder, the way a terminal pane's does.
            PaneContent::Disk(d) => match d.root().file_name() {
                Some(n) => format!("disk · {}", n.to_string_lossy()),
                None => "disk".into(),
            },
        }
    }

    /// This pane as text — what copy, search and previews read. `focused`
    /// brightens the terminal cursor. A todo row keeps its `☐`/`☑` here; only
    /// the drawn frame swaps them for painted boxes.
    pub fn cells(&self, focused: bool) -> Vec<CellView> {
        match &self.content {
            PaneContent::Todo(t) => t.cells(self.grid.cols, self.grid.rows),
            _ => self.art(focused, 2.0).0,
        }
    }

    /// Cells *and* the sub-cell paint under them ([`crew_render::Paint`], [`crate::plot`]);
    /// `aspect` is `cell_h / cell_w`. One call, not two: a chat pane's footer
    /// ticks animated readouts while it is built, and two builds would tick them twice.
    pub fn art(&self, focused: bool, aspect: f32) -> (Vec<CellView>, Vec<crew_render::Paint>) {
        match &self.content {
            PaneContent::Chat(c) => crate::popupband::art(c, focused, self.grid, aspect),
            PaneContent::Swarm(sw) => (
                sw.cells(self.grid.cols, self.grid.rows),
                sw.paint(self.grid.cols, self.grid.rows, aspect),
            ),
            PaneContent::Usage(u) => (
                u.cells(self.grid.cols, self.grid.rows),
                u.paint(self.grid.cols, self.grid.rows, aspect),
            ),
            PaneContent::Disk(d) => (
                d.cells(self.grid.cols, self.grid.rows),
                d.paint(self.grid.cols, self.grid.rows, aspect),
            ),
            PaneContent::Dash(d) => (
                d.cells(self.grid.cols, self.grid.rows),
                d.paint(self.grid.cols, self.grid.rows, aspect),
            ),
            PaneContent::View(v) => v.art(self.grid.cols, self.grid.rows, aspect),
            PaneContent::Todo(t) => t.art(self.grid.cols, self.grid.rows, aspect),
            PaneContent::Inbox(i) => i.art(self.grid.cols, self.grid.rows, aspect),
            _ => (self.cells_only(focused), Vec::new()),
        }
    }

    fn cells_only(&self, focused: bool) -> Vec<CellView> {
        match &self.content {
            PaneContent::Terminal(t) => to_cellviews(&t.pty.cells(focused)),
            PaneContent::Chat(c) => c.cells(self.grid.cols, self.grid.rows),
            PaneContent::Settings(s) => s.cells(self.grid.cols, self.grid.rows),
            PaneContent::Far(f) => f.cells_in(self.grid.cols, self.grid.rows, focused),
            PaneContent::Swarm(s) => s.cells(self.grid.cols, self.grid.rows),
            PaneContent::View(v) => v.cells(self.grid.cols, self.grid.rows),
            PaneContent::Todo(t) => t.cells(self.grid.cols, self.grid.rows),
            PaneContent::Usage(u) => u.cells(self.grid.cols, self.grid.rows),
            PaneContent::Disk(d) => d.cells(self.grid.cols, self.grid.rows),
            PaneContent::Dash(d) => d.cells(self.grid.cols, self.grid.rows),
            PaneContent::Inbox(i) => i.cells(self.grid.cols, self.grid.rows),
        }
    }
}

/// The folder name to display for a pane opened in `dir`: the last path
/// component (e.g. `~/code/crew` → `crew`), falling back to the whole path for
/// roots like `/`. `None` for an empty path.
fn dir_label(dir: &Path) -> Option<String> {
    if dir.as_os_str().is_empty() {
        return None;
    }
    Some(match dir.file_name() {
        Some(name) => name.to_string_lossy().into_owned(),
        None => dir.to_string_lossy().into_owned(),
    })
}

/// Spawn a terminal pane running a **login** shell (so the user's full shell
/// config — `.zprofile`/`.zshrc`, plugins, PATH — loads, like Ghostty/Terminal).
/// Tries `shell_primary` first and falls back to `shell_fallback`. When `cwd` is
/// given the shell starts in that directory.
pub fn spawn_pane(
    shell_primary: &str,
    shell_fallback: &str,
    grid: GridSize,
    cwd: Option<&Path>,
) -> anyhow::Result<Pane> {
    // Each shell its own start-up (`shellargs`): a login zsh, a PowerShell
    // with oh-my-posh, a cmd.exe with nothing.
    let args = crate::shellargs::for_pane;
    let pty = PtyTerm::spawn_in(grid, shell_primary, &args(shell_primary), cwd)
        .or_else(|_| PtyTerm::spawn_in(grid, shell_fallback, &args(shell_fallback), cwd))
        .with_context(|| format!("tried {shell_primary}, then {shell_fallback}"))?;
    let input = pty.writer();
    Ok(Pane {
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
            images: Default::default(),
        })),
        grid,
        rect: crate::spawn::PLACEHOLDER_RECT,
        label: None,
        name: None,
        dir: cwd.map(Path::to_path_buf),
        activity: false,
        bell: false,
        hidden: false,
        attention: None,
        born_ms: crate::anim::now_ms(),
        zoom: None,
        tab: 0,
    })
}

#[cfg(test)]
#[path = "pane_tests.rs"]
mod tests;
