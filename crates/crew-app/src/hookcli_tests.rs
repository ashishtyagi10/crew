use super::*;
use crew_term::{resume_report, Resume};

const TOKEN: &str = "tok-0123456789abcdefghij";
const NOW: u64 = 1_800_000_000;
const OWNER: u32 = 4242;
/// An absolute folder on this OS: `/work` is relative to a drive on Windows.
const WORK: &str = if cfg!(windows) { "C:/work" } else { "/work" };

#[derive(Default)]
struct Fake {
    stdin: String,
    owner: Option<u32>,
    sent: Vec<(PathBuf, Request)>,
    stdin_reads: usize,
    /// The agents whose owner was asked for.
    asked: Vec<Agent>,
}

impl World for Fake {
    fn stdin(&mut self) -> String {
        self.stdin_reads += 1;
        self.stdin.clone()
    }
    fn send(&mut self, socket: &Path, req: Request) {
        self.sent.push((socket.to_path_buf(), req));
    }
    fn owner(&mut self, agent: Agent) -> Option<u32> {
        self.asked.push(agent);
        self.owner
    }
    fn now(&mut self) -> u64 {
        NOW
    }
}

fn in_crew() -> Env {
    Env {
        pane: Some("pane:7".into()),
        socket: Some("/tmp/crew-test.sock".into()),
        token: Some(TOKEN.into()),
    }
}

fn args(event: &str) -> Vec<String> {
    vec!["claude".into(), event.into()]
}

fn fake(stdin: &str) -> Fake {
    Fake {
        stdin: stdin.into(),
        owner: Some(OWNER),
        ..Fake::default()
    }
}

/// The sequences sent, in order, each checked to go to pane:7 on the socket.
fn seqs(f: &Fake) -> Vec<String> {
    f.sent
        .iter()
        .map(|(socket, req)| {
            assert_eq!(socket, Path::new("/tmp/crew-test.sock"));
            match req {
                Request::Pane {
                    pane,
                    act: PaneAct::Report { seq },
                    ..
                } => {
                    assert_eq!(pane.as_deref(), Some("pane:7"));
                    seq.clone()
                }
                other => panic!("sent {other:?}"),
            }
        })
        .collect()
}

#[test]
fn outside_crew_it_does_nothing_at_all() {
    let start = r#"{"session_id":"s","cwd":"/tmp"}"#;
    for env in [
        Env::default(),
        Env {
            pane: None,
            ..in_crew()
        },
        Env {
            socket: None,
            ..in_crew()
        },
    ] {
        let mut f = fake(start);
        assert_eq!(hook(&args("SessionStart"), &env, &mut f), "");
        assert!(f.sent.is_empty(), "dialled outside crew");
        assert_eq!(f.stdin_reads, 0);
    }
    assert_eq!(run(&[]), 0);
}

#[test]
fn session_start_prints_context_and_signs_resume_for_the_claude_above() {
    let stdin = format!(r#"{{"session_id":"94730ddf","cwd":"{WORK}","source":"startup"}}"#);
    let mut f = fake(&stdin);
    let out = hook(&args("SessionStart"), &in_crew(), &mut f);
    assert!(out.contains("crew pane pane:7"), "{out}");
    assert!(out.contains("crew skill show"), "{out}");
    assert!(!out.contains(TOKEN), "the token reached stdout");
    let argv = ["claude", "--resume", "94730ddf"].map(String::from);
    let want = resume_report(
        TOKEN,
        OWNER,
        NOW,
        Resume::Set {
            argv: &argv,
            cwd: Some(WORK),
        },
    )
    .unwrap();
    assert_eq!(seqs(&f), [want]);
    assert_eq!(f.asked, [Agent::Claude]);
}

#[test]
fn no_claude_above_or_no_token_means_no_resume_report() {
    let start = &format!(r#"{{"session_id":"s","cwd":"{WORK}"}}"#);
    let mut f = Fake {
        owner: None,
        ..fake(start)
    };
    let out = hook(&args("SessionStart"), &in_crew(), &mut f);
    assert!(!out.is_empty(), "the context still prints");
    assert!(f.sent.is_empty());
    let mut f = fake(start);
    let env = Env {
        token: None,
        ..in_crew()
    };
    hook(&args("SessionStart"), &env, &mut f);
    assert!(f.sent.is_empty());
}

/// Claude Code reports its own status (OSC 7501): any other event, even
/// one a hand-written settings.json still routes here, sends nothing.
#[test]
fn other_events_send_nothing_and_print_nothing() {
    for event in [
        "UserPromptSubmit",
        "PostToolUse",
        "Notification",
        "Stop",
        "PreToolUse",
    ] {
        let stdin = r#"{"session_id":"s","cwd":"/w","notification_type":"permission_prompt"}"#;
        let mut f = fake(stdin);
        assert_eq!(
            hook(&args(event), &in_crew(), &mut f),
            "",
            "{event} printed"
        );
        assert!(f.sent.is_empty(), "{event} sent");
    }
}

#[test]
fn only_a_quit_clears_the_resume_record() {
    let clear = resume_report(TOKEN, OWNER, NOW, Resume::Clear).unwrap();
    for (reason, want) in [
        ("prompt_input_exit", vec![clear.clone()]),
        ("logout", vec![clear]),
        ("other", vec![]),
        ("clear", vec![]),
        ("resume", vec![]),
    ] {
        let mut f = fake(&format!(r#"{{"reason":"{reason}"}}"#));
        assert_eq!(hook(&args("SessionEnd"), &in_crew(), &mut f), "");
        assert_eq!(seqs(&f), want, "{reason}");
    }
}

const START: &str = r#"{"session_id":"s","cwd":"/w"}"#;

#[test]
fn bad_input_does_nothing() {
    for (a, stdin) in [
        (args("SessionStart"), "not json"),
        (vec!["gemini".into(), "SessionStart".into()], START),
        (vec!["claude".into()], START),
        (
            vec!["claude".into(), "SessionStart".into(), "x".into()],
            START,
        ),
    ] {
        let mut f = fake(stdin);
        assert_eq!(hook(&a, &in_crew(), &mut f), "");
        assert!(f.sent.is_empty(), "{a:?} {stdin}");
    }
}

#[path = "hookcli_codex_tests.rs"]
mod codex;
