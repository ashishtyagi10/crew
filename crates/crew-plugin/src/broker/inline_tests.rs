use std::sync::{Arc, Mutex};

use super::*;

/// What `line` is answered with at once, sent as `seq`; `None` when it is a task's. With the
/// tests' own environment, and in turn with those of `steer`: `/stop` empties its one inbox.
fn sent(line: &str, seq: u64) -> Option<Vec<PluginEvent>> {
    let _env = crate::broker::testenv::mock("unused");
    let _turn = crate::broker::steer::tests::turn();
    let got: Arc<Mutex<Vec<PluginEvent>>> = Arc::default();
    let sink = Arc::clone(&got);
    let emit: Emit = Arc::new(move |ev| {
        sink.lock().unwrap().push(ev);
        Ok(())
    });
    let took = answered(line, seq, &mut Session::new(), &Tasks::new(), &emit).unwrap();
    let evs = got.lock().unwrap().clone();
    assert!(
        took || evs.is_empty(),
        "said something, then a task: {evs:?}"
    );
    took.then_some(evs)
}

/// The end of a send: whether it was done, and the words, which are the pane's too.
fn end_of(line: &str) -> (bool, String) {
    let evs = sent(line, 7).unwrap_or_else(|| panic!("{line} is a task's"));
    let Some(PluginEvent::Answered { seq: 7, ok, text }) = evs.last() else {
        panic!("{line}: no end: {evs:?}");
    };
    let shown: Vec<&str> = evs
        .iter()
        .filter_map(|e| match e {
            PluginEvent::Message { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(
        shown.join("\n\n"),
        *text,
        "{line}: the pane was told as much"
    );
    (*ok, text.clone())
}

#[test]
fn an_answer_with_no_task_says_when_it_is_over() {
    for line in ["/help", "/stop", "/clear"] {
        let (ok, text) = end_of(line);
        assert!(ok && !text.is_empty(), "{line}: {text}");
    }
    assert!(end_of("/help").1.contains("/model"), "all of it");
}

#[test]
fn what_was_not_done_is_not_ok() {
    for (line, why) in [
        ("/goal ship it", "retired"),
        ("/zzzz", "unknown construct"),
        ("/Users/me/x.rs is wrong", "unknown construct"),
        ("/clear now", "takes nothing after it"),
        ("/stop #9", "no task #9"),
        ("/stop it", "usage: /stop"),
        ("/logout nobody", "no stored sign-in"),
        ("/model nobody gpt", "unknown agent"),
        ("/model all", "usage: /model all"),
        ("#", "usage: #"),
    ] {
        let (ok, text) = end_of(line);
        assert!(!ok && text.contains(why), "{line}: {ok} {text}");
    }
}

#[test]
fn a_task_is_left_alone_and_a_host_that_numbers_nothing_hears_no_end() {
    for line in [
        "fix the bug",
        "@smith hi",
        "/model openrouter",
        "/srv:prompt",
    ] {
        assert!(sent(line, 7).is_none(), "{line}");
    }
    let evs = sent("/help", 0).unwrap();
    assert_eq!(evs.len(), 1, "the words alone: {evs:?}");
}

/// A markdown document starts with a heading: a task, not a note to keep for good.
#[test]
fn a_note_is_one_line() {
    assert_eq!(note("#use pnpm"), Some("use pnpm"));
    assert_eq!(note("# use pnpm"), Some(" use pnpm"));
    assert_eq!(note("# Task\n\nfix the bug"), None);
    assert_eq!(note("use pnpm"), None);
    assert!(sent("# Task\n\nfix the bug", 7).is_none());
}

#[cfg(unix)]
#[test]
fn a_shell_command_says_its_own_end_and_whether_it_failed() {
    for (line, done, out) in [("!echo hi", true, "hi"), ("!echo no; exit 3", false, "no")] {
        let got: Arc<Mutex<Vec<PluginEvent>>> = Arc::default();
        let sink = Arc::clone(&got);
        let emit: Emit = Arc::new(move |ev| {
            sink.lock().unwrap().push(ev);
            Ok(())
        });
        assert!(answered(line, 7, &mut Session::new(), &Tasks::new(), &emit).unwrap());
        let until = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while got.lock().unwrap().len() < 2 && std::time::Instant::now() < until {
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        let evs = got.lock().unwrap();
        let [PluginEvent::Message { .. }, PluginEvent::Answered { seq: 7, ok, text }] = &evs[..]
        else {
            panic!("{line}: {evs:?}");
        };
        assert!(*ok == done && text.contains(out), "{line}: {ok} {text}");
    }
}

/// Bare `/logout`'s answer is a picker, which a reader of words gets as its rows.
#[test]
fn a_picker_is_said_in_words() {
    let row = |name: &str| -> crate::SignInOption {
        serde_json::from_value(serde_json::json!({ "name": name })).unwrap()
    };
    let ev = PluginEvent::SignOut {
        options: vec![row("a"), row("b")],
    };
    let said = words(&ev).unwrap();
    assert!(said.starts_with("signed in: a, b "), "{said}");
}
