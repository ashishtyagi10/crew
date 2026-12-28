//! What crosses the stream between a hosted pane and one client, as binary
//! frames: `[kind u8][length u32][payload]`, numbers little-endian. A stream
//! carries ONE pane, so a flood in one never sits in front of another's echo.
//!
//! A reader gives `None` when the stream ends between two frames and an
//! error for anything else it cannot use: an unknown kind, a payload of the
//! wrong shape, a stream cut mid-frame.
use std::io::{Error, ErrorKind, Read, Result, Write};

use crate::{GridSize, PaneEvent, Snapshot};

/// What a client sends.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PaneInput {
    /// Bytes for the program, as typed or pasted.
    Keys(Vec<u8>),
    Resize(GridSize),
}

const SNAPSHOT: u8 = b'S';
const OUTPUT: u8 = b'O';
const RESIZED: u8 = b'R';
const EXITED: u8 = b'X';
const KEYS: u8 = b'K';
const RESIZE: u8 = b'Z';

/// The longest payload read. Past the attach cap on purpose: a snapshot
/// always holds the screens, however large they are.
const MAX_EVENT: u32 = 64 << 20;
/// Longer input is sent as several frames, in order.
const MAX_INPUT: usize = 1 << 20;
/// The sizes a pane can be. A core allocates its whole grid, and a full
/// scrollback at its width, so a nonsense size would take the server down
/// with every pane in it; and a wide character needs two columns, or the core
/// writes past the end of the row.
const COLS: std::ops::RangeInclusive<u16> = 2..=4096;
const ROWS: std::ops::RangeInclusive<u16> = 1..=4096;

/// What a client asking for this stream must name. Raised when a frame
/// changes shape; the requests around it have a version of their own.
pub const PANE_STREAM_V: u32 = 1;

/// Whether a pane can be hosted at this size (see [`COLS`]).
pub fn hostable(size: GridSize) -> bool {
    COLS.contains(&size.cols) && ROWS.contains(&size.rows)
}

/// Write one step of the pane's stream (server to client).
pub fn write_event(w: &mut impl Write, ev: &PaneEvent) -> Result<()> {
    match ev {
        PaneEvent::Snapshot { size, snap } => {
            let mut head = size_bytes(*size).to_vec();
            head.extend_from_slice(&(snap.trimmed as u64).to_le_bytes());
            frame(w, SNAPSHOT, &[&head, &snap.bytes])
        }
        PaneEvent::Output(b) => frame(w, OUTPUT, &[b]),
        PaneEvent::Resized(size) => frame(w, RESIZED, &[&size_bytes(*size)]),
        PaneEvent::Exited => frame(w, EXITED, &[]),
    }
}

/// Read what [`write_event`] wrote.
pub fn read_event(r: &mut impl Read) -> Result<Option<PaneEvent>> {
    let Some((kind, body)) = read_frame(r, MAX_EVENT)? else {
        return Ok(None);
    };
    Ok(Some(match kind {
        SNAPSHOT => {
            let (size, rest) = body.split_at_checked(4).ok_or_else(bad)?;
            let (trimmed, bytes) = rest.split_first_chunk::<8>().ok_or_else(bad)?;
            PaneEvent::Snapshot {
                size: read_size(size)?,
                snap: Snapshot {
                    bytes: bytes.to_vec(),
                    trimmed: u64::from_le_bytes(*trimmed) as usize,
                },
            }
        }
        OUTPUT => PaneEvent::Output(body.into()),
        RESIZED => PaneEvent::Resized(read_size(&body)?),
        EXITED if body.is_empty() => PaneEvent::Exited,
        _ => return Err(bad()),
    }))
}

/// Write what a client has to say (client to server).
pub fn write_input(w: &mut impl Write, input: &PaneInput) -> Result<()> {
    match input {
        PaneInput::Keys(b) => b.chunks(MAX_INPUT).try_for_each(|c| frame(w, KEYS, &[c])),
        PaneInput::Resize(size) => frame(w, RESIZE, &[&size_bytes(*size)]),
    }
}

/// Read what [`write_input`] wrote.
pub fn read_input(r: &mut impl Read) -> Result<Option<PaneInput>> {
    Ok(match read_frame(r, MAX_INPUT as u32)? {
        None => None,
        Some((KEYS, b)) => Some(PaneInput::Keys(b)),
        Some((RESIZE, b)) => Some(PaneInput::Resize(read_size(&b)?)),
        Some(_) => return Err(bad()),
    })
}

/// One write per frame, so a key is one wake for the other side.
fn frame(w: &mut impl Write, kind: u8, parts: &[&[u8]]) -> Result<()> {
    let len: usize = parts.iter().map(|p| p.len()).sum();
    let len32 = u32::try_from(len).map_err(|_| bad())?;
    let mut buf = Vec::with_capacity(5 + len);
    buf.push(kind);
    buf.extend_from_slice(&len32.to_le_bytes());
    parts.iter().for_each(|p| buf.extend_from_slice(p));
    w.write_all(&buf)
}

fn read_frame(r: &mut impl Read, max: u32) -> Result<Option<(u8, Vec<u8>)>> {
    let mut kind = [0];
    loop {
        match r.read(&mut kind) {
            Ok(0) => return Ok(None),
            Ok(_) => break,
            Err(e) if e.kind() == ErrorKind::Interrupted => {}
            Err(e) => return Err(e),
        }
    }
    let mut len = [0; 4];
    r.read_exact(&mut len)?;
    let len = u32::from_le_bytes(len);
    if len > max {
        return Err(bad());
    }
    // Grown as the bytes arrive, so a length alone reserves nothing.
    let mut body = Vec::new();
    r.by_ref().take(len.into()).read_to_end(&mut body)?;
    match body.len() == len as usize {
        true => Ok(Some((kind[0], body))),
        false => Err(ErrorKind::UnexpectedEof.into()),
    }
}

fn size_bytes(s: GridSize) -> [u8; 4] {
    let ([a, b], [c, d]) = (s.cols.to_le_bytes(), s.rows.to_le_bytes());
    [a, b, c, d]
}

fn read_size(b: &[u8]) -> Result<GridSize> {
    let &[a, b, c, d] = b else { return Err(bad()) };
    let (cols, rows) = (u16::from_le_bytes([a, b]), u16::from_le_bytes([c, d]));
    let size = GridSize { cols, rows };
    match hostable(size) {
        true => Ok(size),
        false => Err(bad()),
    }
}

fn bad() -> Error {
    Error::new(ErrorKind::InvalidData, "not a pane frame")
}

#[cfg(test)]
#[path = "paneframe_tests.rs"]
mod tests;
