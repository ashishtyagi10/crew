use super::*;

const SIZE: GridSize = GridSize { cols: 80, rows: 24 };

fn events() -> Vec<PaneEvent> {
    let snap = Snapshot {
        bytes: b"\x1b[31mred\x1b[0m".to_vec(),
        trimmed: 70_000,
    };
    vec![
        PaneEvent::Snapshot { size: SIZE, snap },
        PaneEvent::Output(b"\x00\xffls\r\n"[..].into()),
        PaneEvent::Output(b""[..].into()),
        PaneEvent::Resized(GridSize { cols: 300, rows: 1 }),
        PaneEvent::Exited,
    ]
}

/// A stream that hands over one byte per read, as a socket may.
struct Drip<'a>(&'a [u8]);

impl Read for Drip<'_> {
    fn read(&mut self, buf: &mut [u8]) -> Result<usize> {
        let n = self.0.len().min(buf.len()).min(1);
        buf[..n].copy_from_slice(&self.0[..n]);
        self.0 = &self.0[n..];
        Ok(n)
    }
}

#[test]
fn every_event_comes_back_as_it_went_even_a_byte_at_a_time() {
    let mut wire = Vec::new();
    for ev in events() {
        write_event(&mut wire, &ev).unwrap();
    }
    let mut r = Drip(&wire);
    for ev in events() {
        assert_eq!(read_event(&mut r).unwrap(), Some(ev));
    }
    assert_eq!(read_event(&mut r).unwrap(), None);
}

/// A peer that dies mid-frame must not pass for one that left.
#[test]
fn a_stream_cut_anywhere_but_between_frames_is_an_error() {
    let (mut wire, mut ends) = (Vec::new(), vec![0]);
    for ev in events() {
        write_event(&mut wire, &ev).unwrap();
        ends.push(wire.len());
    }
    for cut in 0..=wire.len() {
        let mut r = &wire[..cut];
        let end = loop {
            match read_event(&mut r) {
                Ok(Some(_)) => {}
                Ok(None) => break true,
                Err(_) => break false,
            }
        };
        assert_eq!(end, ends.contains(&cut), "cut at {cut} of {}", wire.len());
    }
}

#[test]
fn a_paste_longer_than_a_frame_arrives_whole_and_in_order() {
    let paste: Vec<u8> = (0..MAX_INPUT * 2 + 7).map(|i| (i % 251) as u8).collect();
    let mut wire = Vec::new();
    write_input(&mut wire, &PaneInput::Keys(paste.clone())).unwrap();
    write_input(&mut wire, &PaneInput::Resize(SIZE)).unwrap();
    let (mut r, mut got, mut frames) = (&wire[..], Vec::new(), 0);
    while let Some(PaneInput::Keys(b)) = read_input(&mut r).unwrap() {
        got.extend(b);
        frames += 1;
    }
    assert!(got == paste, "{} of {} bytes", got.len(), paste.len());
    assert_eq!((frames, r.len()), (3, 0), "the resize came after the paste");
}

#[test]
fn what_is_not_a_frame_is_refused() {
    let raw = |kind: u8, len: u32, body: &[u8]| [&[kind][..], &len.to_le_bytes(), body].concat();
    let refused = |b: &[u8]| {
        let e = read_input(&mut &b[..]).unwrap_err();
        assert_eq!(e.kind(), ErrorKind::InvalidData, "{b:?}");
    };
    refused(&raw(b'?', 0, b""));
    refused(&raw(OUTPUT, 1, b"x"));
    refused(&raw(KEYS, u32::MAX, b"x"));
    refused(&raw(RESIZE, 3, &[80, 0, 24]));
    refused(&raw(RESIZE, 5, &[80, 0, 24, 0, 0]));
    refused(&raw(RESIZE, 4, &[0, 0, 24, 0]));
    refused(&raw(RESIZE, 4, &[1, 0, 24, 0]));
    refused(&raw(RESIZE, 4, &[0xff, 0xff, 1, 0]));
    refused(&raw(RESIZE, 4, &[80, 0, 0, 0]));
    let e = read_event(&mut &raw(SNAPSHOT, 6, &[80, 0, 24, 0, 1, 1])[..]).unwrap_err();
    assert_eq!(e.kind(), ErrorKind::InvalidData);
}
