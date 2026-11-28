use super::*;
use std::sync::{Arc, Mutex};

fn shared() -> SharedThread {
    Arc::new(Mutex::new(thread::Thread::default()))
}

fn temp(name: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("crew-forkseed-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(d.join(".crew")).unwrap();
    d
}

#[test]
fn a_seeded_thread_is_what_the_next_task_carries() {
    let t = shared();
    seed(
        &t,
        vec![
            ("fix the parser".into(), "fixed it in parse.rs".into()),
            ("now add tests".into(), "tests added".into()),
        ],
    );
    let task = thread::with_context(&t, "and the docs");
    assert!(
        task.contains("you asked: fix the parser") && task.contains("tests added"),
        "{task}"
    );
    assert!(task.ends_with("Now:\nand the docs"), "{task}");
}

#[test]
fn seeding_replaces_and_follows_the_threads_own_bounds() {
    let t = shared();
    thread::lock(&t).record("old ask", "old answer");
    let many = (0..thread::TURNS_MAX + 3)
        .map(|i| (format!("ask {i}"), format!("answer {i}")))
        .collect();
    seed(&t, many);
    let g = thread::lock(&t);
    assert_eq!(g.len(), thread::TURNS_MAX);
    assert!(!g.asks().iter().any(|a| a == "old ask"));
    assert_eq!(
        g.asks().last().unwrap(),
        &format!("ask {}", thread::TURNS_MAX + 2)
    );
}

#[test]
fn a_fork_leaves_the_projects_log_to_the_pane_still_writing_it() {
    let base = temp("log");
    let live = base.join(".crew").join("session-live.md");
    std::fs::write(&live, "user: hello\n").unwrap();
    std::fs::write(
        base.join(".crew").join("last-session.md"),
        "user: earlier\n",
    )
    .unwrap();
    rotate_at(true, &base);
    assert!(live.exists(), "the original pane's live log must stay");
    assert_eq!(resume_offer_at(true, &base), None);
    assert!(resume_offer_at(false, &base).is_some());
    rotate_at(false, &base);
    assert!(!live.exists(), "an ordinary broker still rotates");
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn seeding_forgets_what_was_there_before() {
    let t = shared();
    thread::lock(&t).record("old ask", "old answer");
    seed(&t, vec![("new ask".into(), "new answer".into())]);
    assert_eq!(thread::lock(&t).asks(), ["new ask"]);
}
