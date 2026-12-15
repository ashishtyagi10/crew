use super::*;

const TOKEN: &str = "dummy-token-replace-me";
const NOW: u64 = 1795543200;

/// The spec's own examples (rev 0.6): body and digest, copied verbatim.
const SPEC: &[(&str, &str)] = &[
    ("pid=74877:time=1795543200:clear=1", "c30603369f98fef581a4098be889175b0c74f0641e49f8b25f4326cb38f97c93"),
    ("pid=74877:time=1795543200:argv=bnZpbQ==,LVM=,L2hvbWUvdXNlci8ubG9jYWwvc3RhdGUvbnZpbS9zZXNzaW9ucy84ZjJjMWQudmlt", "9dbb99bfb856749a87563839d7ce9062818d78cf25909db93f309e0cd3b1909b"),
    ("pid=74877:time=1795543200:argv=bGF6eWdpdA==:cwd=L2hvbWUvdXNlci9zcmMvcHJvamVjdA==", "35cb909805c380336efd3689a125acc774a9dec8422a1d21492ebec06ca758e1"),
    ("pid=90412:time=1795543200:argv=cmVzdW1lLXdyYXA=,c3No,ZGV2Ym94", "e76149d0ba54a83570ffab0583867dacdfa23928ba9d18604f0badea88b62b65"),
];

fn signed(body: &str) -> Vec<u8> {
    format!("{body}:mac={}", mac(body.as_bytes(), TOKEN)).into_bytes()
}

fn run(body: &[u8]) -> Verdict {
    check(body, TOKEN, NOW, |_| None, false)
}

fn b64(s: &str) -> String {
    base64::engine::general_purpose::STANDARD.encode(s)
}

#[test]
fn the_spec_digests_match() {
    for (body, want) in SPEC {
        assert_eq!(mac(body.as_bytes(), TOKEN), *want, "{body}");
    }
}

#[test]
fn the_spec_reports_are_accepted() {
    let v = |i: usize| run(format!("{}:mac={}", SPEC[i].0, SPEC[i].1).as_bytes());
    assert_eq!(
        v(0),
        Verdict::Clear {
            pid: 74877,
            time: NOW
        }
    );
    let Verdict::Set(r) = v(1) else {
        panic!("{:?}", v(1))
    };
    assert_eq!(
        r.argv,
        [
            "nvim",
            "-S",
            "/home/user/.local/state/nvim/sessions/8f2c1d.vim"
        ]
    );
    let Verdict::Set(r) = v(2) else {
        panic!("{:?}", v(2))
    };
    assert_eq!(
        (r.argv, r.cwd.as_deref()),
        (vec!["lazygit".into()], Some("/home/user/src/project"))
    );
    let Verdict::Set(r) = v(3) else {
        panic!("{:?}", v(3))
    };
    assert_eq!(
        (r.pid, r.argv),
        (
            90412,
            vec!["resume-wrap".to_string(), "ssh".into(), "devbox".into()]
        )
    );
}

#[test]
fn unsigned_or_stale_reports_are_ignored() {
    let mut flipped = format!("{}:mac={}", SPEC[0].0, SPEC[0].1).into_bytes();
    flipped[4] = b'8'; // pid=84877
    assert_eq!(run(&flipped), Verdict::Ignore);
    assert_eq!(run(b"?"), Verdict::Ignore);
    assert_eq!(run(b"pid=1:time=1795543200:clear=1"), Verdict::Ignore); // no mac
                                                                        // mac not last: a malformed signed body would reject, but this one is unsigned.
    assert_eq!(
        run(format!("{}:mac={}:x=1", SPEC[0].0, SPEC[0].1).as_bytes()),
        Verdict::Ignore
    );
    assert_eq!(run(&signed("pid=1:clear=1")), Verdict::Ignore); // no time
    assert_eq!(
        run(&signed(&format!("pid=1:time={}:clear=1", NOW - 61))),
        Verdict::Ignore
    );
    assert_eq!(
        run(&signed(&format!("pid=1:time={}:clear=1", NOW + 61))),
        Verdict::Ignore
    );
    // Older than the last accepted for that pid, though inside the window.
    let older = signed(&format!("pid=7:time={}:clear=1", NOW - 5));
    assert_eq!(
        check(&older, TOKEN, NOW, |_| Some(NOW - 4), false),
        Verdict::Ignore
    );
}

#[test]
fn the_time_edges_are_accepted() {
    let at = |t: u64| signed(&format!("pid=7:time={t}:clear=1"));
    assert_eq!(
        run(&at(NOW + 59)),
        Verdict::Clear {
            pid: 7,
            time: NOW + 59
        }
    );
    assert_eq!(
        run(&at(NOW - 60)),
        Verdict::Clear {
            pid: 7,
            time: NOW - 60
        }
    );
    // The same second as the last accepted one (argv, then clear) is fine.
    let same = check(&at(NOW), TOKEN, NOW, |_| Some(NOW), false);
    assert_eq!(same, Verdict::Clear { pid: 7, time: NOW });
}

#[test]
fn signed_but_malformed_reports_reject_their_owner() {
    let t = format!("pid=7:time={NOW}");
    let nvim = b64("nvim");
    let bad = [
        format!("{t}:time={NOW}:clear=1"),           // repeated key
        format!("{t}:argv={nvim}:clear=1"),          // both
        t.clone(),                                   // neither
        format!("{t}:argv=Li9ydW4uc2g="),            // ./run.sh, relative
        format!("{t}:argv={nvim}:cwd=cHJvamVjdA=="), // cwd project, relative
        format!("{t}:argv="),                        // empty program
        format!("{t}:argv=,{nvim}"),                 // empty first element
        format!("{t}:argv={nvim}:need=later"),       // unknown need
        format!("{t}:argv=bnZpbQ="),                 // wrong padding
        format!("{t}:argv={}", b64("a\u{85}b")),     // C1 control
        format!("{t}:argv={}", b64("-c")),           // an option, not a program
        format!("{t}:argv={}", b64("..")),
        format!("{t}:argv={}", vec![nvim.as_str(); 65].join(",")),
        format!("{t}:clear=2"),
        format!("{t}:Argv={nvim}"), // key not [a-z]+
        format!("{t}:junk"),        // not a pair
    ];
    for body in bad {
        assert_eq!(
            run(&signed(&body)),
            Verdict::Reject {
                owner: Some(7),
                time: NOW
            },
            "{body}"
        );
    }
    // No usable pid: nothing to remove.
    assert_eq!(
        run(&signed(&format!("time={NOW}:clear=1"))),
        Verdict::Reject {
            owner: None,
            time: NOW
        }
    );
}

#[test]
fn the_lenient_corners_are_accepted() {
    let t = format!("pid=7:time={NOW}");
    let ok = [
        format!("{t}:argv={},", b64("nvim")), // trailing empty element
        format!("{t}:argv=bnZpbQ"),           // no padding
        format!("{t}:argv={}:need=argv,cwd", b64("nvim")),
        format!("{t}:argv={}:later=x", b64("nvim")), // unknown key, not needed
        format!("{t}:argv={}", vec![b64("nvim"); 64].join(",")),
        format!("{t}:argv={}", b64("/usr/bin/env")),
    ];
    for body in ok {
        assert!(matches!(run(&signed(&body)), Verdict::Set(_)), "{body}");
    }
}

#[test]
fn windows_paths_follow_rev_0_6() {
    use crate::osc7577parse::{absolute, bare};
    for p in [r"C:\Users\me", "C:/Users/me", r"\\server\share\code"] {
        assert!(absolute(p, true), "{p}");
    }
    for p in [r"\code", "/code", "C:code", "/C:/Users/me"] {
        assert!(!absolute(p, true), "{p}");
    }
    assert!(bare("claude", true) && !bare("C:claude", true) && !bare(r"bin\tool", true));
    assert!(bare("claude", false) && !bare("./run.sh", false) && !absolute("C:/x", false));
}
