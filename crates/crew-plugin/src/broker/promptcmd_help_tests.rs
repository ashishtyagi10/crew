//! `/help` runs inline on the stdin loop, so it must never call a server.
#![cfg(unix)]
use super::tests::{host, reply, session_with};

#[test]
fn help_through_the_door_sends_no_prompts_list() {
    let (mut h, log) = host("nohelp", true);
    h.tools();
    let mut s = session_with(h);
    let ask = |log: &std::path::Path| {
        std::fs::read_to_string(log)
            .unwrap_or_default()
            .matches("prompts/list")
            .count()
    };
    for _ in 0..50 {
        if ask(&log) == 1 {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    let r = reply(&mut s, "/help");
    assert!(r.contains("/docs:review <file>"), "{r}");
    std::thread::sleep(std::time::Duration::from_millis(300));
    assert_eq!(ask(&log), 1, "only the listing after connect");
}
