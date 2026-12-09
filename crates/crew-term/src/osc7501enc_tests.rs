use super::*;

fn rec(state: ProgState) -> Record {
    Record {
        state,
        kind: None,
        progress: None,
        app: None,
        title: None,
        msg: None,
    }
}

/// The body between `7501;` and `ESC \`.
fn body(seq: &str) -> &str {
    seq.strip_prefix(HEAD).unwrap().strip_suffix(ST).unwrap()
}

/// Everything the spec's Terraform example carries comes back exactly.
#[test]
fn a_full_report_reads_back_as_written() {
    let r = Record {
        kind: Some(BlockKind::Permission),
        progress: Some(40),
        app: Some("terraform".into()),
        title: Some("Plan".into()),
        msg: Some("Apply 3 to add, 1 to change, 0 to destroy?".into()),
        ..rec(ProgState::Blocked)
    };
    let seq = status_report("deploy/plan", Some(&r)).unwrap();
    assert!(seq.starts_with("\x1b]7501;") && seq.ends_with("\x1b\\"));
    match parse(body(&seq).as_bytes(), 2) {
        Some(Report::Set(id, got)) => {
            assert_eq!(id, "deploy/plan");
            assert_eq!(got, r);
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn the_root_has_no_id_pair_and_clear_is_a_clear() {
    let seq = status_report("", Some(&rec(ProgState::Done))).unwrap();
    assert_eq!(body(&seq), "state=done");
    let seq = status_report("build", None).unwrap();
    assert_eq!(body(&seq), "id=build:state=clear");
    assert_eq!(body(&status_report("", None).unwrap()), "state=clear");
}

/// Each of these parses (the parser drops the bad field and keeps the
/// rest), so only the read-back comparison refuses them.
#[test]
fn a_field_the_parser_would_drop_is_refused() {
    let cases = [
        (
            Record {
                kind: Some(BlockKind::Question),
                ..rec(ProgState::Done)
            },
            "kind",
        ),
        (
            Record {
                progress: Some(50),
                ..rec(ProgState::Error)
            },
            "progress",
        ),
        (
            Record {
                progress: Some(101),
                ..rec(ProgState::Working)
            },
            "0 to 100",
        ),
        (
            Record {
                app: Some("a b".into()),
                ..rec(ProgState::Working)
            },
            "app",
        ),
    ];
    for (r, why) in cases {
        let err = status_report("", Some(&r)).unwrap_err();
        assert!(err.contains(why), "{r:?}: {err}");
    }
}

#[test]
fn a_report_the_parser_would_ignore_is_refused_with_its_reason() {
    let nl = Record {
        msg: Some("a\nb".into()),
        ..rec(ProgState::Done)
    };
    assert!(status_report("", Some(&nl))
        .unwrap_err()
        .contains("control"));
    let long = Record {
        msg: Some("x".repeat(2049)),
        ..rec(ProgState::Done)
    };
    assert!(status_report("", Some(&long)).unwrap_err().contains("2048"));
    let fits = Record {
        msg: Some("x".repeat(2048)),
        ..rec(ProgState::Done)
    };
    assert!(status_report("", Some(&fits)).is_ok());
    for id in ["a//b", "a b", &"x".repeat(33), "a/b/c/d/e/f/g/h/i"] {
        let err = status_report(id, Some(&rec(ProgState::Done))).unwrap_err();
        assert!(err.starts_with("id "), "{id}: {err}");
        assert!(status_report(id, None).is_err(), "clear {id}");
    }
}
