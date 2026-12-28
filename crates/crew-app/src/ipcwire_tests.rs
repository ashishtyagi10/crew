use super::*;
use crate::ipc_types::{CastMode, PROTOCOL_V};

/// One of every op. A new op cannot hide from `op()` or `crosses_relay()`
/// (their matches are exhaustive), but it must be added here to be tested.
fn every_op() -> Vec<Request> {
    let v = PROTOCOL_V;
    let s = String::new;
    vec![
        Request::Ask {
            v,
            from: s(),
            to: s(),
            question: s(),
            id: s(),
        },
        Request::Broadcast {
            v,
            from: s(),
            question: s(),
            id: s(),
            mode: CastMode::All,
        },
        Request::Panes { v },
        Request::OpenSession {
            v,
            label: s(),
            cwd: None,
        },
        Request::Sessions { v },
        Request::CloseSession { v, id: s() },
        Request::SessionSend {
            v,
            id: s(),
            line: s(),
        },
        Request::SessionPoll {
            v,
            id: s(),
            after: 0,
        },
        Request::Channels { v },
        Request::Say {
            v,
            to: s(),
            text: s(),
        },
        Request::Watch {
            v,
            text: s(),
            to: s(),
            fire_ms: 0,
            repeat_secs: None,
        },
        Request::Press { v, kind: s() },
        Request::Watching { v },
        Request::Unwatch { v, id: s() },
        Request::Snooze {
            v,
            id: s(),
            delay_ms: 0,
        },
        Request::DaemonStatus { v },
        Request::Pane {
            v,
            pane: None,
            act: crate::paneops::PaneAct::Keys { keys: Vec::new() },
        },
        Request::PaneEvents {
            v,
            after: None,
            pane: None,
            all: false,
        },
        Request::HostOpen {
            v,
            argv: Vec::new(),
            label: None,
            cwd: None,
            cols: 80,
            rows: 24,
        },
        Request::HostList { v },
        Request::HostClose { v, pane: s() },
        Request::Attach {
            v,
            pane: s(),
            stream: 1,
        },
    ]
}

/// `op()` is the wire's own `"op"` tag, so a Failed message names what the
/// client actually sent.
#[test]
fn every_op_is_named_as_the_wire_spells_it() {
    for req in every_op() {
        let wire: serde_json::Value = serde_json::to_value(&req).unwrap();
        assert_eq!(wire["op"].as_str(), Some(req.op()), "{req:?}");
    }
}

/// The relay allow-list, by name: anything else crossing is remote control
/// of this machine over plaintext TCP.
#[test]
fn only_the_ask_ops_cross_the_relay() {
    let crossing: Vec<&str> = every_op()
        .iter()
        .filter(|r| r.crosses_relay())
        .map(Request::op)
        .collect();
    assert_eq!(crossing, ["Ask", "Broadcast", "Panes"]);
}

#[test]
fn a_line_without_an_op_gets_no_reply() {
    assert_eq!(unknown_op("not json"), None);
    assert_eq!(unknown_op(r#"{"v":2}"#), None);
}

/// A known op with a missing field is not called unknown: this crew may well
/// be the newer side, so "update crew" would point the wrong way.
#[test]
fn a_malformed_known_op_is_not_called_unknown() {
    let text = |line: &str| match unknown_op(line) {
        Some(Reply::Failed { message }) => message,
        other => panic!("want Failed, got {other:?}"),
    };
    let bad = text(r#"{"op":"Ask","v":2}"#);
    assert!(bad.contains("could not read this Ask"), "{bad}");
    assert!(!bad.contains("does not know"), "{bad}");
    assert!(text(r#"{"op":"Frobnicate","v":3}"#).contains("does not know Frobnicate"));
}

/// A fresh socket path in the temp dir for one test.
#[cfg(unix)]
fn temp_sock(tag: &str) -> std::path::PathBuf {
    std::env::temp_dir().join(format!("crew-wire-{tag}-{}.sock", std::process::id()))
}

/// A newer `crew` sends an op this crew has never heard of: the real socket
/// handler answers `Failed` naming it, instead of closing in silence.
#[cfg(unix)]
#[test]
fn an_unknown_op_is_answered_by_name() {
    use std::io::{BufRead, BufReader, Write};
    let path = temp_sock("unknown");
    let _handle = crate::ipc::spawn_at(path.clone()).expect("bind");
    let mut client = crate::ipc::IpcStream::connect(&path).expect("connect");
    client
        .write_all(b"{\"op\":\"Frobnicate\",\"v\":3}\n")
        .unwrap();
    client.flush().unwrap();
    let mut line = String::new();
    BufReader::new(&mut client).read_line(&mut line).unwrap();
    let _ = std::fs::remove_file(&path);
    let reply: Reply = serde_json::from_str(line.trim()).expect("a reply line");
    match reply {
        Reply::Failed { message } => assert!(message.contains("Frobnicate"), "{message}"),
        other => panic!("want Failed, got {other:?}"),
    }
}

/// Nothing listening is `NotRunning`; a listener that closes without a word
/// (an older crew that could not parse the op) is `NoReply`.
#[cfg(unix)]
#[test]
fn no_crew_and_no_reply_are_told_apart() {
    let req = Request::Panes { v: PROTOCOL_V };
    let gone = temp_sock("gone");
    let _ = std::fs::remove_file(&gone);
    assert_eq!(call(&gone, &req), Err(Miss::NotRunning));

    let mute = temp_sock("mute");
    let _ = std::fs::remove_file(&mute);
    let listener = std::os::unix::net::UnixListener::bind(&mute).unwrap();
    let server = std::thread::spawn(move || {
        use std::io::BufRead;
        let (s, _) = listener.accept().unwrap();
        let mut line = String::new();
        let _ = std::io::BufReader::new(&s).read_line(&mut line);
        drop(s); // read the request, then hang up
    });
    let got = call(&mute, &req);
    server.join().unwrap();
    let _ = std::fs::remove_file(&mute);
    assert_eq!(got, Err(Miss::NoReply));
}
