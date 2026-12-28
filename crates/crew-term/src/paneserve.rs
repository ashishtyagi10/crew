//! One client of one hosted pane, over a socket: a reader for what it types
//! and a writer for what the pane prints.
use std::io::{BufWriter, ErrorKind, Read, Result, Write};
use std::net::Shutdown;
use std::os::unix::net::UnixStream;

use crate::panethread::{Attached, PaneHandle};
use crate::{read_input, write_event, PaneInput};

/// Small events queued together leave in one write.
const WRITE_BUF: usize = 64 << 10;

/// Serve `pane` on `stream` until the client leaves (`Ok`), sends something
/// that is not a frame (`Err`), or the pane is closed. The program does not
/// notice any of them. `from` is the stream's reading end: whoever read the
/// line that asked for this pane may hold bytes that came after it.
///
/// A client that stops reading blocks only its own writer here. It then
/// costs the batch being written plus one [`crate::QUEUE_CAP`]. What a
/// client types is not capped: like a paste in the app today, it is held
/// until the program reads it.
pub fn serve(pane: &PaneHandle, mut from: impl Read, stream: UnixStream) -> Result<()> {
    // A client with nothing to type is not a dead one.
    stream.set_read_timeout(None)?;
    let mut out = BufWriter::with_capacity(WRITE_BUF, stream.try_clone()?);
    let line = stream.try_clone()?;
    // Ends a read or a write under way below, whatever ended the client.
    let gone = move || drop(line.shutdown(Shutdown::Both));
    let Some(Attached { id, mut input }) = pane.attach(gone) else {
        return Ok(());
    };
    std::thread::scope(|s| {
        s.spawn(|| {
            while let Some(evs) = pane.next(id) {
                let sent = evs.iter().try_for_each(|ev| write_event(&mut out, ev));
                if sent.and_then(|_| out.flush()).is_err() {
                    break;
                }
            }
        });
        let end = loop {
            match read_input(&mut from) {
                // A program that is gone cannot be typed into; the client
                // hears so from `Exited`.
                Ok(Some(PaneInput::Keys(b))) => drop(input.write_all(&b)),
                Ok(Some(PaneInput::Resize(size))) => pane.resize(size),
                Ok(None) => break Ok(()),
                // Linux's word for a client that left with output unread.
                Err(e) if e.kind() == ErrorKind::ConnectionReset => break Ok(()),
                Err(e) => break Err(e),
            }
        };
        pane.detach(id);
        end
    })
}

#[cfg(test)]
#[path = "paneserve_tests.rs"]
mod tests;
