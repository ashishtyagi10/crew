use super::*;

/// No target: a test that reaches setup by mistake writes nothing.
fn nowhere(_: bool, _: crate::hookagent::Agent) -> Option<crate::skillsetup::Target> {
    None
}

fn args(v: &[&str]) -> Vec<String> {
    v.iter().map(|s| s.to_string()).collect()
}

#[test]
fn show_prints_the_guide_and_the_pane_it_ran_in() {
    let (out, code) = answer(&args(&["show"]), Some("pane:7"), nowhere);
    assert_eq!(code, 0);
    assert!(out.starts_with(GUIDE), "{out}");
    assert!(
        out.ends_with("You are in crew pane pane:7 ($CREW_PANE).\n"),
        "{out}"
    );
    for unset in [None, Some("")] {
        let (out, _) = answer(&args(&["show"]), unset, nowhere);
        assert!(out.ends_with("$CREW_PANE is not set: you are not in a crew pane.\n"));
    }
}

#[test]
fn help_is_usage_and_anything_else_is_a_bad_line() {
    for a in [&[][..], &["help"], &["--help"], &["-h"]] {
        assert_eq!(
            answer(&args(a), None, nowhere),
            (format!("{USAGE}\n"), 0),
            "{a:?}"
        );
    }
    let bad: [&[&str]; 6] = [
        &["setup", "--bogus"],
        &["status", "--force"],
        &["setup", "--agent", "gemini"],
        &["remove", "--agent"],
        &["show", "extra"],
        &["shw"],
    ];
    for a in bad {
        let (out, code) = answer(&args(a), None, nowhere);
        assert_eq!(code, 64, "{a:?}");
        assert!(out.contains(USAGE));
    }
}

/// Each word following `lead` in the guide, e.g. the verb after `crew pane `.
fn after<'a>(lead: &str) -> Vec<&'a str> {
    GUIDE
        .match_indices(lead)
        .filter_map(|(i, _)| GUIDE[i + lead.len()..].split([' ', '`', '\n', '"']).next())
        .collect()
}

/// The guide teaches only what the commands take: a verb, flag or state
/// renamed in a usage text and not here turns this red.
#[test]
fn the_guide_names_only_real_verbs_flags_and_states() {
    let pane = crate::panecli::USAGE;
    for verb in after("crew pane ") {
        assert!(
            pane.contains(&format!("crew pane {verb}")),
            "crew pane {verb}"
        );
    }
    let status = crate::statuscli::USAGE;
    let states = ["idle", "working", "done", "blocked", "error"];
    for state in after("crew status ") {
        let real = states.contains(&state) || status.contains(&format!("crew status {state}"));
        assert!(real && status.contains(state), "crew status {state}");
    }
    let flags: Vec<&str> = GUIDE
        .split(|c: char| !(c.is_ascii_alphanumeric() || c == '-'))
        .filter(|w| w.starts_with("--") && w.len() > 2)
        .collect();
    assert!(flags.len() >= 10, "{flags:?}");
    for f in flags {
        assert!(pane.contains(f) || status.contains(f), "{f}");
    }
    assert!(status.contains("question"), "--kind question");
    assert!(pane.contains("ctrl+c") && pane.contains("124"));
}

/// The exit codes it lists are `crew pane`'s.
#[test]
fn the_guide_s_exit_codes_are_crew_pane_s() {
    let pane = crate::panecli::USAGE.replace('\n', " ");
    for (n, what) in [
        ("0", "ok"),
        ("1", "the act failed"),
        ("2", "bad command line"),
        ("3", "no such pane"),
        ("4", "crew not running"),
    ] {
        let said = format!("{n} {what}");
        assert!(GUIDE.replace('\n', " ").contains(&said), "guide: {said}");
        assert!(pane.contains(&said), "usage: {said}");
    }
}
