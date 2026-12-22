//! What `crew pane` asks of one pane (docs/plan/pane-control.md, step 4). The
//! wire shape of [`crate::ipc_types::Request::Pane`]'s `act`.
use serde::{Deserialize, Serialize};

/// One act on a pane.
#[derive(Serialize, Deserialize, Debug, PartialEq, Clone)]
pub enum PaneAct {
    /// Type `text`. With `submit`, as one paste (bracketed when the program
    /// asked for it) followed by Enter; without, the bytes go in raw.
    Send { text: String, submit: bool },
    /// Press `keys` in order: `ctrl+c`, `enter`, `up`, `shift+tab`, `f5`, `a`.
    Keys { keys: Vec<String> },
    /// Read the pane's text. With `unwrap`, a soft-wrapped row joins the
    /// next (the last command's output always comes unwrapped). Absent from
    /// an older `crew`, which reads as `false`; an older crew ignores it.
    Capture {
        what: CaptureWhat,
        #[serde(default)]
        unwrap: bool,
    },
    /// Open a pane running a command, near the target pane (step 5).
    Run(RunSpec),
    /// How the run in the target pane stands.
    Wait,
    /// The pane's program status records (OSC 7501).
    Status,
    /// The pane's resume records (OSC 7577).
    Resume,
    /// Close the pane and every pane `also` names. All are found before any
    /// closes: closing shifts positions, so `p0 p1` would close p0 and p2.
    Close { also: Vec<String> },
    /// Bring the pane forward (its window, tab, out of the nav) and give it
    /// the keyboard.
    Focus,
    /// Set the pane's label; `None` takes it off.
    Label { text: Option<String> },
    /// One OSC 7501 or 7577 sequence a program in the pane would have
    /// written to its terminal, had it one (`crew hook`: Claude Code runs
    /// hooks with no controlling tty). Checked as a written one is.
    Report { seq: String },
    /// Turn the pane's autopilot on with a goal, off, or say where it
    /// stands (`crew pane autopilot`, docs/plan/pane-autopilot.md step 5).
    Autopilot(AutoAct),
}

/// What `crew pane autopilot` asks.
#[derive(Serialize, Deserialize, Debug, PartialEq, Clone)]
pub enum AutoAct {
    On { goal: String },
    Off,
    Status,
}

/// What `crew pane run` opens.
#[derive(Serialize, Deserialize, Debug, PartialEq, Clone, Default)]
pub struct RunSpec {
    /// The command and its arguments, never joined into shell source.
    pub argv: Vec<String>,
    /// The pane's label; the command's name when `None`.
    pub label: Option<String>,
    pub place: Place,
    /// Where it starts; the CLI sends its own directory.
    pub cwd: Option<String>,
    /// Close the pane when the command ends, instead of dropping into a shell.
    pub close: bool,
    /// Run argv directly, with no wrapper shell (`--shell none`).
    pub direct: bool,
    /// Bring the new pane forward and give it the keyboard.
    pub focus: bool,
}

/// Where `run` opens its pane.
#[derive(Serialize, Deserialize, Debug, PartialEq, Clone, Copy, Default)]
pub enum Place {
    /// In the target pane's tab.
    #[default]
    Here,
    /// In a new tab.
    Tab,
    /// Minimized to the nav.
    Hidden,
}

/// Which text `capture` reads.
#[derive(Serialize, Deserialize, Debug, PartialEq, Clone, Copy)]
pub enum CaptureWhat {
    /// The live screen.
    Screen,
    /// The whole scrollback and the screen, capped at 50 000 lines.
    Scrollback,
    /// The last command's output (needs shell integration).
    LastCommand,
}
