//! Pictures inside a terminal pane: the app's half of the graphics protocol.
//!
//! `crew_term` lifts the escape sequence out of the byte stream and says where
//! in the buffer it landed (`PlacedImage`); everything after that is here,
//! because everything after that is presentation and threads.
//!
//! Two rules shape it. **Nothing decodes on the winit thread** — a screenshot
//! arrives inside a `try_read`, and running a PNG decoder there would freeze
//! every pane in the grid, agents included; so each picture goes to a worker
//! and arrives back over a channel. And **a picture belongs to the text it
//! arrived in**: the anchor is an absolute buffer line, so it scrolls with the
//! output, off the top of the screen and back again, instead of hanging at a
//! screen position the session left minutes ago.
use std::sync::mpsc::{self, Receiver};

use crew_render::Paint;
use crew_term::{ImageWipe, PlacedImage};

use crate::viewpane::bitmap::{self, Bitmap};

/// How many pictures one pane keeps. A pane that draws a chart every second
/// would otherwise hold every chart it ever drew; the oldest go first, which
/// are also the ones furthest up the scrollback.
const KEEP: usize = 32;

/// A picture on its way to the screen.
enum Art {
    Loading(Receiver<Option<Bitmap>>),
    Ready(Bitmap),
    /// Decoded to nothing — a truncated transmission, or a format this build
    /// cannot read. Kept as a placeholder so the row it reserved is not
    /// silently reused by the next picture's bookkeeping.
    Failed,
}

struct Shown {
    line: u64,
    /// Placed on the alternate screen (see `crew_term::ImageWipe`).
    alt: bool,
    /// The kitty id it was sent with (0 for none), for a delete by id.
    id: u32,
    col: u16,
    cells: (u16, u16),
    art: Art,
}

/// Every picture a terminal pane is holding.
#[derive(Default)]
pub(crate) struct TermImages {
    shown: Vec<Shown>,
    /// The pane is on its alternate screen: only pictures placed there show.
    alt: bool,
}

impl TermImages {
    /// Drop what the program threw away (`clear`, leaving a full-screen
    /// program), then take what it asked to show since. In that order: the
    /// new pictures already had the same wipes applied in `crew_term`.
    pub(crate) fn sync(&mut self, wipes: Vec<ImageWipe>, placed: Vec<PlacedImage>) {
        for w in wipes {
            self.shown.retain(|s| w.keeps(s.line, s.alt, s.id));
            if let ImageWipe::Alt(on) = w {
                self.alt = on;
            }
        }
        self.collect(placed);
    }

    /// Take what the program asked to show since the last call and start
    /// decoding it. Called where the pane's bytes are read.
    pub(crate) fn collect(&mut self, placed: Vec<PlacedImage>) {
        for p in placed {
            let (tx, rx) = mpsc::channel();
            let id = p.cmd.id;
            std::thread::spawn(move || {
                let _ = tx.send(decode(&p.cmd));
            });
            self.shown.push(Shown {
                line: p.line,
                alt: p.alt,
                id,
                col: p.col,
                cells: p.cells,
                art: Art::Loading(rx),
            });
        }
        let over = self.shown.len().saturating_sub(KEEP);
        self.shown.drain(..over);
    }

    /// The pane's width changed: each picture goes where its text went, and
    /// one whose text is gone goes with it.
    pub(crate) fn rewrapped(&mut self, map: &crew_term::Rewrap) {
        self.shown
            .retain_mut(|s| map.carry(s.alt, &mut s.line, &mut s.col));
    }

    /// Land any picture whose worker has finished. Returns whether one did —
    /// which is a frame owed, since nothing else changed to ask for it.
    pub(crate) fn poll(&mut self) -> bool {
        let mut landed = false;
        for s in self.shown.iter_mut() {
            let Art::Loading(rx) = &s.art else { continue };
            match rx.try_recv() {
                Ok(Some(bm)) => {
                    s.art = Art::Ready(bm);
                    landed = true;
                }
                Ok(None) | Err(mpsc::TryRecvError::Disconnected) => {
                    s.art = Art::Failed;
                    landed = true;
                }
                Err(mpsc::TryRecvError::Empty) => {}
            }
        }
        landed
    }

    /// Whether a worker is still out — the term that keeps frames coming
    /// until every picture has landed, and stops as soon as they have.
    pub(crate) fn loading(&self) -> bool {
        self.shown.iter().any(|s| matches!(s.art, Art::Loading(_)))
    }

    /// The pictures visible in this pane's viewport, as paint.
    ///
    /// `screen` is the absolute line of the live screen's top row
    /// (`PtyTerm::screen_line`, which keeps counting after the scrollback is
    /// full) and `offset` how far back the view is: together they say which
    /// absolute line the top row is showing, which is the whole mapping from
    /// "where the picture arrived" to "where it is now".
    pub(crate) fn paint(
        &self,
        screen: u64,
        offset: usize,
        cols: u16,
        rows: u16,
        aspect: f32,
    ) -> Vec<Paint> {
        let top = screen as i64 - offset as i64;
        let (cw, ch) = (f32::from(cols), f32::from(rows));
        let mut out = Vec::new();
        for s in &self.shown {
            let Art::Ready(bm) = &s.art else { continue };
            if s.alt != self.alt {
                continue;
            }
            let row = s.line as i64 - top;
            // Entirely above or below the window: not merely invisible but
            // not worth rasterizing, which is most of a long session's worth.
            if row + i64::from(s.cells.1) <= 0 || row >= i64::from(rows) {
                continue;
            }
            out.extend(bitmap::paint_at(
                bm,
                f32::from(s.col),
                row as f32,
                f32::from(s.cells.0),
                f32::from(s.cells.1),
                aspect,
                (0.0, 0.0, cw, ch),
            ));
        }
        out
    }
}

/// Turn one command's payload into pixels. Runs on a worker.
fn decode(cmd: &crew_term::ImageCmd) -> Option<Bitmap> {
    // Sixel is pixels painted from a stream, not a file: `crew_term` turns it
    // into RGBA (transparent where nothing was drawn) at the size the
    // terminal already reserved rows for.
    if cmd.sixel {
        let (w, h, rgba) = crew_term::decode_sixel(&cmd.data)?;
        return bitmap::from_raw(&rgba, w, h, 4);
    }
    if let Some(path) = cmd.path() {
        let bytes = std::fs::read(path).ok()?;
        return bitmap::decode(&bytes);
    }
    match cmd.format {
        // A file in a transmission: PNG is the only one the protocol names,
        // and `decode` sniffs the bytes anyway, so anything else a producer
        // sends still works.
        100 => bitmap::decode(&cmd.data),
        24 | 32 => {
            let (w, h) = cmd.pixel_size()?;
            bitmap::from_raw(&cmd.data, w, h, (cmd.format / 8) as usize)
        }
        _ => None,
    }
}

#[cfg(test)]
#[path = "termimg_tests.rs"]
mod termimg_tests;
#[cfg(test)]
#[path = "termsixel_tests.rs"]
mod termsixel_tests;
