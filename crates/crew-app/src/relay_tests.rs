use super::*;
use crate::ipc_types::PROTOCOL_V;

#[test]
fn authorized_requires_federation_on_and_an_exact_token() {
    // Federation off (no configured token) → everything rejected.
    assert!(!authorized(None, "anything"));
    assert!(!authorized(Some(""), "anything"));
    // On → only the exact token passes.
    assert!(authorized(Some("s3cret"), "s3cret"));
    assert!(!authorized(Some("s3cret"), "s3cre"));
    assert!(!authorized(Some("s3cret"), "s3crett"));
    assert!(!authorized(Some("s3cret"), "wrong!"));
    assert!(!authorized(Some("s3cret"), ""));
}

#[test]
fn relay_frame_round_trips_the_envelope() {
    // The dialer's borrowed frame serializes to the same JSON the listener
    // deserializes into an owned RelayRequest — the ipc Request rides inside
    // unchanged.
    let req = Request::Ask {
        v: PROTOCOL_V,
        from: "builder".into(),
        to: "schema".into(),
        question: "which API?".into(),
        id: "q1".into(),
    };
    let wire = serde_json::to_string(&RelayRequestRef {
        token: "tok",
        instance: Some("alpha"),
        req: &req,
    })
    .unwrap();
    let got: RelayRequest = serde_json::from_str(&wire).unwrap();
    assert_eq!(got.token, "tok");
    assert_eq!(got.instance.as_deref(), Some("alpha"));
    assert_eq!(got.req, req);
}

#[test]
fn relay_rejects_a_bad_token_over_tcp() {
    // A real loopback round-trip through serve_conn: a wrong token gets the
    // generic Unreachable, never a distinct "bad token" signal, and no bridge
    // to any local socket is attempted.
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    std::thread::spawn(move || {
        if let Ok((s, _)) = listener.accept() {
            super::serve_conn(s, Some("right"));
        }
    });
    let req = Request::Panes { v: PROTOCOL_V };
    let reply = dial(&addr.ip().to_string(), addr.port(), None, &req, "wrong");
    assert!(matches!(
        reply,
        Some(Reply::NoAnswer {
            reason: NoAnswer::Unreachable,
            ..
        })
    ));
}

/// One request through a real loopback `serve_conn_with`, with a good token and
/// a bridge that answers anything. Returns the reply and whether the bridge ran.
fn through_relay(req: Request) -> (Option<Reply>, bool) {
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Arc;
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let bridged = Arc::new(AtomicBool::new(false));
    let seen = bridged.clone();
    let server = std::thread::spawn(move || {
        if let Ok((s, _)) = listener.accept() {
            super::serve_conn_with(s, Some("tok"), |_, _| {
                seen.store(true, Ordering::SeqCst);
                Some(Reply::Roster { panes: Vec::new() })
            });
        }
    });
    let reply = dial(&addr.ip().to_string(), addr.port(), None, &req, "tok");
    server.join().unwrap();
    (reply, bridged.load(Ordering::SeqCst))
}

/// Only Ask, Broadcast and Panes cross; a daemon op with the right token is
/// refused before it reaches the local socket. `Panes` is the control that
/// shows the bridge does answer when allowed.
#[test]
fn the_relay_carries_only_the_ask_ops() {
    let (reply, bridged) = through_relay(Request::Panes { v: PROTOCOL_V });
    assert!(
        bridged && matches!(reply, Some(Reply::Roster { .. })),
        "{reply:?}"
    );
    let send = Request::Pane {
        v: PROTOCOL_V,
        pane: None,
        act: crate::paneops::PaneAct::Send {
            text: "rm -rf ~".into(),
            submit: true,
        },
    };
    let (_, bridged) = through_relay(send);
    assert!(!bridged, "a pane act reached the local socket");
    let (reply, bridged) = through_relay(Request::Sessions { v: PROTOCOL_V });
    assert!(!bridged, "a daemon op reached the local socket");
    assert!(
        matches!(
            reply,
            Some(Reply::NoAnswer {
                reason: NoAnswer::Unreachable,
                ..
            })
        ),
        "{reply:?}"
    );
}
