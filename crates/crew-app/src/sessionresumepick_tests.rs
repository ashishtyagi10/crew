use super::*;

fn cand(start: u64, first: bool, pid: u32, run: Result<&[&str], Reason>) -> Cand {
    let words = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
    Cand {
        order: order(Some(start), first, pid),
        rule: Some("claude".into()),
        run: run.map(words),
        asked: vec![format!("asked-{pid}")],
        cwd: Some(format!("/w/{pid}")),
    }
}

/// The outermost owner (started first) speaks for the pane, whichever
/// order the records came in.
#[test]
fn the_ancestor_s_record_wins() {
    let sr = choose(vec![
        cand(200, false, 9, Ok(&["inner"])),
        cand(100, false, 5, Ok(&["outer"])),
    ])
    .unwrap();
    assert_eq!(sr.argv, ["outer"]);
    assert_eq!(sr.asked, ["asked-5"]);
    assert_eq!(sr.cwd.as_deref(), Some("/w/5"));
    assert!(!sr.tried);
}

/// An untrusted outermost owner saves a plain shell: a trusted
/// descendant does not stand in for it.
#[test]
fn an_untrusted_ancestor_saves_no_resume() {
    let got = choose(vec![
        cand(100, false, 5, Err(Reason::Wrapped)),
        cand(200, false, 9, Ok(&["inner"])),
    ]);
    assert_eq!(got, None);
}

/// Started in the same second: the pane's first process is the outer one.
#[test]
fn a_tie_goes_to_the_pane_s_first_process() {
    let sr = choose(vec![
        cand(100, false, 3, Ok(&["child"])),
        cand(100, true, 7, Ok(&["first"])),
    ])
    .unwrap();
    assert_eq!(sr.argv, ["first"]);
}
