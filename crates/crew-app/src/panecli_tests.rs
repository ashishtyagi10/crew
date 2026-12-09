use super::*;
use crate::ipc_types::Reply;
use crate::ipc_types::{Request, PROTOCOL_V};
use crate::ipcwire::Miss;
use crate::panecli_req::request;
use crate::paneops::PaneAct;

fn line(args: &[&str]) -> Line {
    parse(&args.iter().map(|s| s.to_string()).collect::<Vec<_>>()).unwrap()
}

#[test]
fn the_command_line_parses() {
    let l = line(&["send", "-p", "pane:3", "--submit", "hello", "there"]);
    assert_eq!((l.pane.as_deref(), l.submit), (Some("pane:3"), true));
    assert_eq!(l.words, ["hello", "there"]);
    let l = line(&["capture", "--last-command", "--lines", "5"]);
    assert_eq!((l.what, l.lines), (Some(CaptureWhat::LastCommand), Some(5)));
    let l = line(&["send", "--", "--submit"]);
    assert_eq!(
        (l.submit, l.words.as_slice()),
        (false, ["--submit".to_string()].as_slice())
    );
    let bad = |a: &[&str]| parse(&a.iter().map(|s| s.to_string()).collect::<Vec<_>>()).is_err();
    assert!(bad(&["send", "--bogus"]) && bad(&["send", "-p"]) && bad(&[]));
}

/// `$CREW_PANE` names a pane of THIS crew: with `--instance` it would reach a
/// different pane that happens to have the same number.
#[test]
fn crew_pane_is_the_default_only_for_this_crew() {
    let here = Some("pane:7".to_string());
    assert_eq!(
        target(&line(&["keys", "enter"]), here.clone()).as_deref(),
        Some("pane:7")
    );
    let there = line(&["keys", "--instance", "beta", "enter"]);
    assert_eq!(target(&there, here.clone()), None);
    let both = line(&["keys", "--instance", "beta", "-p", "pane:2", "enter"]);
    assert_eq!(target(&both, here).as_deref(), Some("pane:2"));
    assert_eq!(target(&line(&["keys", "enter"]), Some(String::new())), None);
}

/// Empty text with no `--submit` is refused before anything is sent;
/// `--submit` alone is a bare Enter.
#[test]
fn an_empty_send_is_refused_unless_it_submits() {
    assert!(request(&line(&["send", ""])).is_err());
    let enter = request(&line(&["send", "--submit", ""])).unwrap();
    assert!(matches!(
        enter,
        Request::Pane {
            act: PaneAct::Send { submit: true, .. },
            ..
        }
    ));
}

/// Inside a pane of crew `alpha`, `crew pane` dials alpha, not the default.
#[test]
fn the_socket_follows_crew_instance_unless_told_otherwise() {
    use crate::ipc::socket_path_for;
    let alpha = Some("alpha".to_string());
    assert_eq!(
        socket_for(None, alpha.clone()),
        socket_path_for(Some("alpha"))
    );
    assert_eq!(
        socket_for(Some("beta"), alpha),
        socket_path_for(Some("beta"))
    );
    assert_eq!(socket_for(None, None), socket_path_for(None));
}

#[test]
fn exit_codes_follow_the_table() {
    let l = line(&["send", "x"]);
    let code = |got| outcome(got, &l).1;
    assert_eq!(
        code(Ok(Reply::Done {
            pane: "pane:1".into()
        })),
        0
    );
    assert_eq!(
        code(Ok(Reply::Failed {
            message: "is not a terminal pane".into()
        })),
        1
    );
    let no = Reply::NoPane {
        message: "two".into(),
        candidates: vec!["pane:1".into()],
    };
    assert_eq!(code(Ok(no)), 3);
    assert_eq!(code(Err(Miss::NotRunning)), 4);
    assert_eq!(code(Err(Miss::NoReply)), 4);
}

/// An older crew's "does not know" reply is exit 4: the wording the server
/// writes is the wording the client reads. One for a whole op it never heard
/// of, one for a Pane act it never heard of.
#[test]
fn an_older_crews_refusal_is_exit_4() {
    let l = line(&["send", "x"]);
    for wire in [
        r#"{"op":"Pane","v":3,"pane":null,"act":{"Teleport":{}}}"#,
        r#"{"op":"Frob","v":3}"#,
        // A unit act, as `Wait` is sent: a bare string.
        r#"{"op":"Pane","v":3,"pane":"pane:1","act":"Teleport"}"#,
    ] {
        let reply = crate::ipcwire::unknown_op(wire).expect("a reply");
        assert_eq!(outcome(Ok(reply), &l).1, 4, "{wire}");
    }
    let Some(Reply::Failed { message }) =
        crate::ipcwire::unknown_op(r#"{"op":"Pane","v":3,"pane":null,"act":{"Teleport":{}}}"#)
    else {
        unreachable!()
    };
    assert!(message.contains("does not know Pane Teleport"), "{message}");
}

#[test]
fn capture_text_honours_lines_and_json() {
    let text = |l: &Line| {
        let r = Reply::Text {
            pane: "pane:1".into(),
            text: "a\nb\nc".into(),
            dropped: 0,
        };
        outcome(Ok(r), l).0
    };
    assert_eq!(text(&line(&["capture", "--lines", "2"])), "b\nc\n");
    let json: serde_json::Value =
        serde_json::from_str(&text(&line(&["capture", "--json"]))).unwrap();
    assert_eq!(json["text"], "a\nb\nc");
}

/// `--help` answers wherever it is ours to read, but a command's own `--help`
/// after `--`, or after `run`'s CMD, goes to the command. Before this, a bare
/// `-h` was TEXT: `crew pane send -h` typed `-h` into the focused pane.
#[test]
fn help_is_ours_until_the_words_begin() {
    for a in [
        &["--help"][..],
        &["-h"],
        &["help"],
        &["send", "-h"],
        &["run", "--help"],
        &["keys", "-p", "pane:2", "--help"],
    ] {
        assert!(line(a).help, "{a:?} should ask for help");
    }
    for a in [
        &["run", "prog", "--help"][..],
        &["run", "--", "prog", "-h"],
        &["send", "--", "--help"],
    ] {
        let l = line(a);
        assert!(!l.help, "{a:?} belongs to the command");
        assert_eq!(l.words.last().map(String::as_str), a.last().copied());
    }
    // Help is printed and exits 0 without dialing any crew.
    let args = |a: &[&str]| a.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    assert_eq!(run(&args(&["--help"])), 0);
    assert_eq!(run(&args(&["send", "-h"])), 0);
}

/// `close`, `focus` and `label` act on a pane named outright, never the
/// focused one (the user's) or `$CREW_PANE` by default.
#[test]
fn close_focus_and_label_need_a_named_pane() {
    let req = |a: &[&str]| request(&line(a));
    assert!(req(&["close"]).is_err() && req(&["focus"]).is_err());
    assert!(req(&["label", "tests"]).is_err(), "label needs -p");
    assert!(
        req(&["label", "-p", "pane:1"]).is_err(),
        "no TEXT, no --clear"
    );
    assert!(req(&["label", "-p", "pane:1", "--clear", "x"]).is_err());
    assert!(req(&["label", "-p", "pane:1", "p0"]).is_err(), "an address");
    let close = req(&["close", "pane:1", "-p", "pane:2", "pane:3"]).unwrap();
    let also = vec!["pane:1".to_string(), "pane:3".to_string()];
    assert_eq!(
        close,
        Request::Pane {
            v: PROTOCOL_V,
            pane: Some("pane:2".into()),
            act: PaneAct::Close { also },
        }
    );
    let clear = req(&["label", "-p", "pane:1", "--clear"]).unwrap();
    assert!(matches!(
        clear,
        Request::Pane {
            act: PaneAct::Label { text: None },
            ..
        }
    ));
}
