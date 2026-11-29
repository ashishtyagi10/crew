//! crew-term: terminal model + PTY, behind a stable TermModel interface.
mod celldeco;
mod color;
mod contrast;
mod cursor;
mod graphics;
mod graphicscmd;
mod listener;
mod markpos;
mod model;
mod modelinverse;
mod modes;
mod osc;
mod osc99;
mod oscprogress;
mod pixelmouse;
mod pointershape;
mod pty;
mod ptyident;
mod ptylocale;
mod schemenotify;
mod shellint;
mod sixel;
#[cfg(test)]
mod testtheme;
mod wipescan;
pub use graphicscmd::ImageCmd;
pub use markpos::{CommandOutput, OutputErr};
pub use model::{
    ClipboardAsk, CopySel, FindSpan, GridSize, HeadlessTerm, PlacedImage, RenderCell, TermModel,
    COPY_SPACER, FIND_CAP,
};
pub use modes::InputModes;
pub use osc::{Progress, ShellMark};
pub use pty::PtyTerm;
pub use schemenotify::scheme_report;
pub use shellint::set_enabled as set_shell_integration;
pub use sixel::{decode as decode_sixel, size as sixel_size};
pub use wipescan::ImageWipe;
