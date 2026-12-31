//! crew-term: terminal model + PTY, behind a stable TermModel interface.
mod boldbright;
mod celldeco;
mod color;
mod contrast;
mod cursor;
mod graphics;
mod graphicscmd;
mod gridfloor;
mod listener;
mod markpos;
mod model;
mod modelinverse;
mod modes;
mod osc;
mod osc7501;
mod osc7501enc;
mod osc7577;
mod osc7577enc;
mod osc7577parse;
mod osc99;
mod oscprogress;
mod paneframe;
#[cfg(unix)]
mod paneserve;
mod panethread;
mod pixelmouse;
mod pointershape;
mod progstatus;
mod pty;
mod ptyhost;
mod ptyident;
mod ptylaunch;
mod ptylocale;
mod ptyowner;
mod ptytext;
mod ptytoken;
mod rewrap;
mod runmark;
mod schemenotify;
mod shellint;
mod sixel;
#[cfg(test)]
mod testtheme;
mod wipescan;
pub use boldbright::{on as bold_is_bright, set as set_bold_is_bright};
pub use graphicscmd::ImageCmd;
pub use markpos::{CommandOutput, OutputErr};
pub use model::{
    ClipboardAsk, CopySel, FindSpan, GridSize, HeadlessTerm, PlacedImage, RenderCell, Snapshot,
    Tail, TermModel, TextRead, COPY_SPACER, FIND_CAP, SNAPSHOT_CAP,
};
pub use modes::InputModes;
pub use osc::{Progress, ShellMark};
pub use osc7501::{BlockKind, ProgState, Record};
pub use osc7501enc::{kind_word, state_word, status_report};
pub use osc7577::ResumeRecord;
pub use osc7577enc::{resume_report, Resume};
pub use paneframe::{
    hostable, read_event, read_input, write_event, write_input, PaneInput, PANE_STREAM_V,
};
#[cfg(unix)]
pub use paneserve::serve as serve_pane;
pub use panethread::{Attached, PaneHandle};
pub use progstatus::{StatusChange, StatusSet};
pub use pty::ptyforeground::{same_process, ForegroundOwner};
pub use pty::PtyTerm;
pub use ptyhost::{ClientId, HostedPane, PaneEvent, QUEUE_CAP};
pub use ptylaunch::OwnerLaunch;
pub use rewrap::Rewrap;
pub use runmark::RunState;
pub use schemenotify::scheme_report;
pub use shellint::set_enabled as set_shell_integration;
pub use sixel::{decode as decode_sixel, size as sixel_size};
pub use wipescan::ImageWipe;
#[cfg(test)]
#[path = "vendorpatch_tests.rs"]
mod vendorpatch_tests;
