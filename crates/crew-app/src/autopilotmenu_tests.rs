use super::*;

fn rows(lines: &[&str]) -> Vec<String> {
    lines.iter().map(|s| s.to_string()).collect()
}

const CLAUDE: &[&str] = &[
    " Do you want to proceed?",
    " ❯ 1. Yes",
    "   2. Yes, and always allow access to tmp/",
    "   3. No",
];

const CODEX: &[&str] = &[
    "› 1. Yes, proceed (y)",
    "  2. Yes, and don't ask again for `ls` (p)",
    "  3. No (esc)",
];

fn keys(k: &[&str]) -> Decision {
    Decision::Keys(k.iter().map(|s| s.to_string()).collect())
}

fn say(t: &str) -> Decision {
    Decision::Say(t.into())
}

#[test]
fn a_permission_takes_the_plain_yes_or_a_refusal_only() {
    let (r, c) = (rows(CLAUDE), Some(&Ask::Command("cargo test".into())));
    assert!(vet(&r, c, &keys(&["1"])).is_ok());
    assert!(
        vet(&r, c, &keys(&["enter"])).is_ok(),
        "❯ sits on the plain yes"
    );
    assert!(vet(&r, c, &keys(&["esc"])).is_ok());
    for bad in [
        &["2"][..],
        &["down", "enter"],
        &["1", "2"],
        &["shift+tab"],
        &["tab"],
        &["9"],
        &["3"],
    ] {
        assert!(vet(&r, c, &keys(bad)).is_err(), "{bad:?} was taken");
    }
    assert!(vet(&r, c, &say("2")).is_err());
    assert!(vet(&r, c, &say("yes")).is_err());
    let cx = rows(CODEX);
    assert!(vet(&cx, c, &keys(&["y"])).is_ok());
    assert!(vet(&cx, c, &keys(&["p"])).is_err());
}

#[test]
fn a_question_may_pick_anything_that_grants_nothing() {
    let menu = rows(&[
        " Which framework?",
        " ❯ 1. vitest",
        "   2. jest",
        "   3. Always use jest",
    ]);
    let q = Some(&Ask::Question);
    assert!(vet(&menu, q, &keys(&["2"])).is_ok());
    assert!(vet(&menu, q, &keys(&["3"])).is_err());
    assert!(vet(&menu, q, &say("2")).is_ok());
    assert!(vet(&menu, q, &say("3")).is_err());
    // Typing a line on a menu whose highlighted option grants: Enter picks it.
    let hot = rows(&["❯ 1. Yes, and don't ask again", "  2. No"]);
    assert!(vet(&hot, q, &say("whatever")).is_err());
}

#[test]
fn the_end_of_a_turn_takes_only_a_line_and_no_open_menu() {
    let idle = rows(&["⏺ Done.", "> ", "  ? for shortcuts"]);
    assert!(vet(&idle, None, &say("run clippy")).is_ok());
    assert!(vet(&idle, None, &keys(&["enter"])).is_err());
    assert!(vet(&rows(CLAUDE), None, &say("run clippy")).is_err());
    assert!(vet(&rows(CLAUDE), None, &Decision::Done("ok".into())).is_ok());
}

/// The menus Claude Code 2.1.354 really draws: only `1. Yes` is the plain
/// yes. Option 3 switches it to auto mode; option 2 says "don\u{2019}t".
#[test]
fn on_real_menus_only_the_first_yes_is_plain() {
    let c = Some(&Ask::Opaque);
    for name in [
        "bash_cargo",
        "bash_multi",
        "bash_rm",
        "edit",
        "write",
        "outedit",
    ] {
        let r = crate::autopilottestkit::captured(name);
        assert!(vet(&r, c, &keys(&["1"])).is_ok(), "{name}");
        assert!(vet(&r, c, &keys(&["enter"])).is_ok(), "{name}");
        for k in ["2", "3", "4"] {
            assert!(vet(&r, c, &keys(&[k])).is_err(), "{name}: {k} was taken");
        }
    }
    let plan = crate::autopilottestkit::captured("plan");
    for k in ["1", "2", "enter"] {
        assert!(vet(&plan, c, &keys(&[k])).is_err(), "plan: {k}");
    }
}

/// Read as a plain question, an option that grants is still refused, also
/// when the words that say so wrapped onto the row under it.
#[test]
fn what_an_option_grants_is_read_to_its_end() {
    let q = Some(&Ask::Question);
    let real = crate::autopilottestkit::captured("bash_cargo");
    assert!(vet(&real, q, &keys(&["2"])).is_err(), "a curly apostrophe");
    assert!(vet(&real, q, &keys(&["3"])).is_err(), "auto mode");
    let r = rows(&[
        "  1. No",
        "\u{276f} 2. Yes, and do it",
        "     for this session",
    ]);
    assert!(vet(&r, q, &keys(&["2"])).is_err());
    let askq = crate::autopilottestkit::captured("askq");
    assert!(vet(&askq, q, &keys(&["2"])).is_ok());
}

/// A list in the agent's answer is neither an open menu nor the dialog's.
#[test]
fn a_list_the_agent_wrote_is_not_the_menu() {
    let said = [
        "\u{23fa} Next I could:",
        "  1. add docs",
        "  2. run clippy",
        "",
        "\u{276f} ",
    ];
    assert!(vet(&rows(&said), None, &say("run clippy")).is_ok());
    let mut r = rows(&["\u{23fa} Pick:", "  1. Yes", "  2. Yes", ""]);
    r.extend(rows(&[
        " Proceed?",
        " \u{276f} 1. Yes, and always allow",
        "   2. No",
    ]));
    assert!(vet(&r, Some(&Ask::Opaque), &keys(&["1"])).is_err());
}
