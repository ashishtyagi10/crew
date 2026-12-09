//! `wait`'s polling loop against a real socket (split from
//! `panecli_run_tests` for the line cap).
use super::*;
use crate::panecli::parse;

fn line(args: &[&str]) -> Line {
    parse(&args.iter().map(|s| s.to_string()).collect::<Vec<_>>()).unwrap()
}

/// A crew that answers each request in turn with `replies`, checking every
/// request is a `Wait` on `pane:9`.
fn serve(tag: &str, replies: Vec<Reply>) -> (std::path::PathBuf, std::thread::JoinHandle<()>) {
    let path = std::env::temp_dir().join(format!("crew-follow-{tag}-{}.sock", std::process::id()));
    let handle = crate::ipc::spawn_at(path.clone()).expect("bind");
    let server = std::thread::spawn(move || {
        for reply in replies {
            let inc = handle.rx.recv_timeout(Duration::from_secs(5)).unwrap();
            let Request::Pane { pane, act, .. } = &inc.req else {
                panic!("want Pane, got {:?}", inc.req);
            };
            assert_eq!((pane.as_deref(), act), (Some("pane:9"), &PaneAct::Wait));
            inc.reply.send(reply).unwrap();
        }
    });
    (path, server)
}

fn running() -> Reply {
    Reply::Running {
        pane: "pane:9".into(),
    }
}

/// `wait` keeps asking while the run goes on, then exits with its code.
#[test]
fn wait_polls_until_the_run_ends() {
    let ended = Reply::Ended {
        pane: "pane:9".into(),
        code: Some(7),
    };
    let (path, server) = serve("wait", vec![running(), ended]);
    assert_eq!(follow(&path, Ok(running()), &line(&["wait", "pane:9"])), 7);
    server.join().unwrap();
}

/// `run --wait` watches the pane it opened.
#[test]
fn run_wait_watches_the_pane_it_opened() {
    let ended = Reply::Ended {
        pane: "pane:9".into(),
        code: Some(3),
    };
    let (path, server) = serve("run", vec![ended]);
    let opened = Reply::Done {
        pane: "pane:9".into(),
    };
    assert_eq!(follow(&path, Ok(opened), &line(&["run", "--wait", "x"])), 3);
    server.join().unwrap();
}

/// `--for` running out is 124, without asking again.
#[test]
fn for_running_out_is_124() {
    let path = std::env::temp_dir().join("crew-follow-none.sock");
    let l = line(&["wait", "--for", "0s", "pane:9"]);
    assert_eq!(follow(&path, Ok(running()), &l), TIMED_OUT);
}

/// A crew gone mid-wait is exit 4, as for every `crew pane` verb.
#[test]
fn a_crew_gone_mid_wait_is_4() {
    let path = std::env::temp_dir().join(format!("crew-follow-gone-{}.sock", std::process::id()));
    assert_eq!(follow(&path, Ok(running()), &line(&["wait", "pane:9"])), 4);
}
