use super::*;

const TOKEN: &str = "dummy-token-replace-me";
const NOW: u64 = 1795543200;

fn words(v: &[&str]) -> Vec<String> {
    v.iter().map(|s| s.to_string()).collect()
}

/// The body between `ESC ] 7577 ;` and `ESC \`.
fn body(seq: &str) -> &str {
    seq.strip_prefix(HEAD)
        .and_then(|s| s.strip_suffix(ST))
        .expect("framed")
}

#[test]
fn it_writes_the_spec_examples_byte_for_byte() {
    // Rev 0.6's own bodies and digests: the encoding is the spec's, not
    // merely one crew's checker happens to accept.
    let clear = resume_report(TOKEN, 74877, NOW, Resume::Clear).unwrap();
    assert_eq!(
        body(&clear),
        "pid=74877:time=1795543200:clear=1:\
         mac=c30603369f98fef581a4098be889175b0c74f0641e49f8b25f4326cb38f97c93"
    );
    let argv = words(&[
        "nvim",
        "-S",
        "/home/user/.local/state/nvim/sessions/8f2c1d.vim",
    ]);
    let nvim = resume_report(
        TOKEN,
        74877,
        NOW,
        Resume::Set {
            argv: &argv,
            cwd: None,
        },
    )
    .unwrap();
    assert_eq!(
        body(&nvim),
        "pid=74877:time=1795543200:argv=bnZpbQ==,LVM=,\
         L2hvbWUvdXNlci8ubG9jYWwvc3RhdGUvbnZpbS9zZXNzaW9ucy84ZjJjMWQudmlt:\
         mac=9dbb99bfb856749a87563839d7ce9062818d78cf25909db93f309e0cd3b1909b"
    );
    let argv = words(&["lazygit"]);
    let cwd = Some("/home/user/src/project");
    let lazygit = resume_report(TOKEN, 74877, NOW, Resume::Set { argv: &argv, cwd }).unwrap();
    assert_eq!(
        body(&lazygit),
        "pid=74877:time=1795543200:argv=bGF6eWdpdA==:cwd=L2hvbWUvdXNlci9zcmMvcHJvamVjdA==:\
         mac=35cb909805c380336efd3689a125acc774a9dec8422a1d21492ebec06ca758e1"
    );
}

#[test]
fn what_it_writes_a_pane_reads_back_whole() {
    let argv = words(&["claude", "--resume", "a b;c $(x)", "é"]);
    let cwd = Some("/tmp/a folder");
    let seq = resume_report(TOKEN, 4242, NOW, Resume::Set { argv: &argv, cwd }).unwrap();
    let got = check(body(&seq).as_bytes(), TOKEN, NOW, |_| None, false);
    assert_eq!(
        got,
        Verdict::Set(ResumeRecord {
            pid: 4242,
            time: NOW,
            argv,
            cwd: cwd.map(str::to_string),
        })
    );
}

#[test]
fn another_token_cannot_read_it() {
    let seq = resume_report(TOKEN, 4242, NOW, Resume::Clear).unwrap();
    let got = check(body(&seq).as_bytes(), "another-token", NOW, |_| None, false);
    assert_eq!(got, Verdict::Ignore);
}

#[test]
fn a_report_a_pane_would_not_take_is_an_error() {
    fn set(argv: &[String]) -> Resume<'_> {
        Resume::Set { argv, cwd: None }
    }
    let ok = words(&["claude"]);
    let dot = words(&["./claude"]);
    // pid 0 is not the spec's number: rejected.
    assert!(resume_report(TOKEN, 0, NOW, set(&ok)).is_err());
    // No time: ignored.
    assert!(resume_report(TOKEN, 1, 0, set(&ok)).is_err());
    // A program that is neither a bare name nor an absolute path.
    assert!(resume_report(TOKEN, 1, NOW, set(&dot)).is_err());
    assert!(resume_report(TOKEN, 1, NOW, set(&[])).is_err());
    // A relative folder.
    let rel = Resume::Set {
        argv: &ok,
        cwd: Some("src"),
    };
    assert!(resume_report(TOKEN, 1, NOW, rel).is_err());
}
