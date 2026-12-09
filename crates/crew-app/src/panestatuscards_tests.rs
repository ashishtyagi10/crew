use super::*;

/// A root record and a child: the child inherits the root's app, its msg
/// loses the bidi override that would draw it reversed, root comes first,
/// and the words are the spec's.
#[cfg(unix)]
#[test]
fn records_carry_inherited_app_and_cleaned_words() {
    let script = "printf '\\033]7501;state=working:progress=40:app=builder\\007'; \
        printf '\\033]7501;id=build:state=blocked:kind=permission:msg=UnVuIOKArnJtPw==\\007'; \
        sleep 30";
    let p = crate::panerecord::tests::live(script, |t| t.pty.status().iter().count() == 2);
    let got = cards(&p);
    let root = StatusCard {
        id: String::new(),
        state: "working".into(),
        kind: None,
        progress: Some(40),
        app: Some("builder".into()),
        title: None,
        msg: None,
    };
    let child = StatusCard {
        id: "build".into(),
        state: "blocked".into(),
        kind: Some("permission".into()),
        progress: None,
        app: Some("builder".into()),
        title: None,
        msg: Some("Run rm?".into()),
    };
    assert_eq!(got, vec![root, child]);
}

/// A pane that is not a terminal has no programs, so no records.
#[test]
fn a_pane_that_is_not_a_terminal_has_none() {
    let p = crate::testpane::blank(
        PaneContent::Far(crate::farpane::FarPane::new(std::env::temp_dir())),
        crew_term::GridSize { cols: 80, rows: 24 },
    );
    assert!(cards(&p).is_empty());
}
