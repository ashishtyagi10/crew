use super::*;

#[test]
fn federate_status_reflects_the_token() {
    let on = federate_status(Some("s3cret"), "0.0.0.0", 7733);
    assert!(on.contains("ON") && on.contains("0.0.0.0:7733") && on.contains("crew://"));
    let off = federate_status(None, "0.0.0.0", 7733);
    assert!(off.contains("OFF") && off.contains("CREW_FEDERATE_TOKEN"));
    assert!(federate_status(Some(""), "0.0.0.0", 7733).contains("OFF"));
}

/// No crew is exit 3; a crew that hung up without a reply is exit 4, so a
/// script can tell "start crew" from "update crew".
#[test]
fn no_reply_exits_4_and_no_crew_exits_3() {
    assert_eq!(outcome(Err(Miss::NotRunning)).1, 3);
    let (text, code) = outcome(Err(Miss::NoReply));
    assert_eq!(code, 4);
    assert!(text.contains("older"), "{text}");
    let ok = Reply::Answered { text: "hi".into() };
    assert_eq!(outcome(Ok(ok)).1, 0);
}

/// `crew hook …` is what installed Claude Code hooks run on every event: it
/// must be a CLI word, or it falls through to launching the GUI.
#[test]
fn crew_hook_is_a_quiet_cli_word_not_a_gui_launch() {
    let args: Vec<String> = ["hook", "claude", "Stop"].map(String::from).to_vec();
    assert_eq!(dispatch_args(&args), Some(0));
}
