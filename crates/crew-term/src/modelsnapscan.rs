//! Where a byte stream stops: the sequence it leaves unfinished.
//!
//! The pane server keeps the bytes it fed since the stream was last at
//! ground (step 3 owns that buffer) and passes this scanner's answer to
//! `snapshot` as the tail.

/// The bytes at the end of `s` that start a sequence not yet finished (an
/// escape, a control string, a UTF-8 character): what the parser holds
/// without having applied, which a snapshot must carry after itself.
/// Scans from byte 0, so the caller hands it the stream since a point it
/// knows was at ground, not a lone chunk (a sequence can span chunks).
pub fn pending_tail(s: &[u8]) -> &[u8] {
    #[derive(PartialEq)]
    enum St {
        Ground,
        Esc,
        Csi,
        Str,
        StrEsc,
        Utf8(u8),
    }
    let (mut st, mut start) = (St::Ground, 0);
    for (i, &b) in s.iter().enumerate() {
        st = match st {
            St::Ground | St::Utf8(_) if b == 0x1b => {
                start = i;
                St::Esc
            }
            St::Ground if b >= 0xc0 => {
                start = i;
                St::Utf8(if b >= 0xf0 {
                    3
                } else if b >= 0xe0 {
                    2
                } else {
                    1
                })
            }
            St::Ground => St::Ground,
            St::Utf8(n) if (0x80..0xc0).contains(&b) => match n {
                1 => St::Ground,
                n => St::Utf8(n - 1),
            },
            St::Utf8(_) => St::Ground,
            _ if b == 0x18 || b == 0x1a => St::Ground,
            St::Esc => match b {
                b'[' => St::Csi,
                b']' | b'P' | b'_' | b'^' | b'X' => St::Str,
                0x20..=0x2f => St::Esc,
                _ => St::Ground,
            },
            St::Csi => match b {
                0x40..=0x7e => St::Ground,
                0x1b => {
                    start = i;
                    St::Esc
                }
                _ => St::Csi,
            },
            St::Str => match b {
                0x07 => St::Ground,
                0x1b => St::StrEsc,
                _ => St::Str,
            },
            St::StrEsc => match b {
                b'\\' => St::Ground,
                _ => St::Str,
            },
        };
    }
    if st == St::Ground {
        &[]
    } else {
        &s[start..]
    }
}
