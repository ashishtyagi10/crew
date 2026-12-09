//! `Request::Pane` over the real socket (split from `ipcwire_tests` for the
//! line cap).
use super::*;
use crate::ipc_types::PROTOCOL_V;

/// A fresh socket path in the temp dir for one test.
fn temp_sock(tag: &str) -> std::path::PathBuf {
    std::env::temp_dir().join(format!("crew-wire-{tag}-{}.sock", std::process::id()))
}

/// `Request::Pane` and its replies cross a real socket unchanged: every act,
/// a missing pane, and each new reply.
#[test]
fn pane_requests_and_replies_cross_the_socket_whole() {
    use crate::paneops::{CaptureWhat, PaneAct, Place, RunSpec};
    let path = temp_sock("pane");
    let handle = crate::ipc::spawn_at(path.clone()).expect("bind");
    let acts = [
        PaneAct::Send {
            text: "a\nb\x03".into(),
            submit: true,
        },
        PaneAct::Keys {
            keys: vec!["ctrl+c".into(), "up".into()],
        },
        PaneAct::Capture {
            what: CaptureWhat::LastCommand,
            unwrap: false,
        },
        PaneAct::Run(RunSpec {
            argv: vec!["grep".into(), "a b".into(), "$(x)".into()],
            label: Some("srv".into()),
            place: Place::Hidden,
            cwd: Some("/tmp/a b".into()),
            close: true,
            direct: true,
            focus: true,
        }),
        PaneAct::Wait,
        PaneAct::Wait,
    ];
    let replies = [
        Reply::Done {
            pane: "pane:4".into(),
        },
        Reply::Text {
            pane: "pane:4".into(),
            text: "x  y\n".into(),
            dropped: 3,
        },
        Reply::NoPane {
            message: "two".into(),
            candidates: vec!["pane:1".into(), "pane:2".into()],
        },
        Reply::Done {
            pane: "pane:9".into(),
        },
        Reply::Running {
            pane: "pane:9".into(),
        },
        Reply::Ended {
            pane: "pane:9".into(),
            code: Some(-1),
        },
    ];
    for (i, (act, reply)) in acts.into_iter().zip(replies).enumerate() {
        let pane = (i != 0).then(|| "pane:4".to_string());
        let req = Request::Pane {
            v: PROTOCOL_V,
            pane,
            act,
        };
        let sent = serde_json::to_string(&req).unwrap();
        let p = path.clone();
        let client = std::thread::spawn(move || call(&p, &serde_json::from_str(&sent).unwrap()));
        let inc = handle
            .rx
            .recv_timeout(std::time::Duration::from_secs(5))
            .unwrap();
        assert_eq!(inc.req, req);
        let expect = serde_json::to_string(&reply).unwrap();
        inc.reply.send(reply).unwrap();
        let got = client.join().unwrap().expect("a reply");
        assert_eq!(serde_json::to_string(&got).unwrap(), expect);
    }
    let _ = std::fs::remove_file(&path);
}
