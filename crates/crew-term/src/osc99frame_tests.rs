//! OSC 99 through the sniffer: framing, terminators, chunk boundaries.
use super::CAPS;
use crate::osc::OscScanner;

fn notify(chunks: &[&[u8]]) -> Option<(String, String, bool)> {
    let mut s = OscScanner::default();
    for c in chunks {
        s.feed(c);
    }
    s.take_notify()
}

#[test]
fn bel_and_st_both_terminate() {
    let want = Some(("hi".to_string(), String::new(), false));
    assert_eq!(notify(&[b"\x1b]99;i=1;hi\x07"]), want);
    assert_eq!(notify(&[b"\x1b]99;i=1;hi\x1b\\"]), want);
}

#[test]
fn split_inside_the_escape_and_the_terminator() {
    let want = Some(("hello".to_string(), "there".to_string(), false));
    let all = b"\x1b]99;i=2:d=0;hello\x1b\\\x1b]99;i=2:p=body;there\x1b\\";
    for cut in 1..all.len() {
        assert_eq!(notify(&[&all[..cut], &all[cut..]]), want, "cut at {cut}");
    }
}

#[test]
fn same_notify_slot_as_osc_777() {
    assert_eq!(
        notify(&[b"\x1b]777;notify;T;B\x07"]),
        Some(("T".into(), "B".into(), false))
    );
    assert_eq!(
        notify(&[b"\x1b]99;;T\x07"]),
        Some(("T".into(), String::new(), false))
    );
}

#[test]
fn a_query_leaves_an_earlier_notification_alone() {
    let got = notify(&[b"\x1b]9;pending\x07\x1b]99;i=1:p=?;\x07"]);
    assert_eq!(got, Some((String::new(), "pending".into(), false)));
}

#[test]
fn oversized_payload_is_dropped_not_buffered() {
    let mut big = b"\x1b]99;i=1;".to_vec();
    big.extend(std::iter::repeat_n(b'x', 10_000));
    big.push(7);
    assert_eq!(notify(&[&big]), None);
}

/// The query reply reaches the pty through the shared reply channel.
#[test]
fn query_reply_comes_out_of_the_terminal() {
    use crate::{GridSize, HeadlessTerm, TermModel};
    let mut t = HeadlessTerm::new(GridSize { cols: 20, rows: 4 });
    t.feed(b"\x1b]99;i=z:p=?;\x1b\\");
    assert_eq!(
        t.take_replies().as_deref(),
        Some(format!("\x1b]99;i=z:p=?;{CAPS}\x1b\\").as_str())
    );
    t.feed(b"\x1b]99;i=z;title\x07");
    assert_eq!(
        t.take_notify(),
        Some(("title".into(), String::new(), false))
    );
}
