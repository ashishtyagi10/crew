//! The types of [`crate::paneevents`] (split for the line cap).
use serde::{Deserialize, Serialize};

/// What happened.
#[derive(Serialize, Deserialize, Debug, PartialEq, Clone)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Kind {
    PaneOpened {
        label: Option<String>,
        kind: String,
    },
    PaneClosed {
        label: Option<String>,
        kind: String,
    },
    /// The foreground command the once-a-second poll saw start.
    CommandStarted {
        cmd: String,
    },
    /// A command ended; `code` when the shell said (OSC 133 `D`). `cmd` is
    /// `None` for one too fast for the poll to name, known only by its `D`.
    CommandFinished {
        cmd: Option<String>,
        code: Option<i32>,
    },
    /// A `crew pane run` command ended; `None` when it reported no code.
    RunFinished {
        code: Option<i32>,
    },
    /// The pane's state moved: `waiting`, `working`, `failed`, `done`,
    /// `exited` or `idle` (what the nav card shows, by stable names).
    StateChanged {
        from: String,
        to: String,
    },
    TitleChanged {
        title: String,
    },
    CwdChanged {
        cwd: String,
    },
    Bell,
    /// The program asked for a notification (OSC 9 / 777).
    Notify {
        title: String,
        body: String,
    },
    /// A program's status record (OSC 7501) was set or changed: `id` is
    /// `""` for the root; `app` inherited when the report sent none.
    StatusChanged {
        id: String,
        state: String,
        kind: Option<String>,
        app: Option<String>,
        msg: Option<String>,
    },
    /// A status record went: cleared, the program ended, or seen.
    StatusRemoved {
        id: String,
    },
    /// The keyboard moved to this pane. Only with `--all`.
    FocusChanged,
    /// Autopilot answered for you (`/autopilot`): what the pane asked, what
    /// it did (`pressed 1`, `said "…"`).
    AutopilotAnswered {
        asked: String,
        did: String,
    },
    /// Autopilot left the question for you, and why.
    AutopilotHandoff {
        asked: String,
        why: String,
    },
    /// Autopilot judged the goal met and turned itself off.
    AutopilotDone {
        why: String,
    },
}

impl Kind {
    /// Shown without `--all`: everything but focus moves, which every click makes.
    pub(crate) fn by_default(&self) -> bool {
        !matches!(self, Kind::FocusChanged)
    }
}
