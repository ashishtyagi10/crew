use super::*;
use crate::model::GridSize;
use crate::ProgState::{Done, Working};
use std::io::Write;
use std::time::{Duration, Instant};

/// The pane's process ending drops what was live and keeps what is unseen.
#[test]
fn the_process_ending_drops_working_but_keeps_done() {
    let mut term = PtyTerm::spawn(GridSize { cols: 40, rows: 10 }, "sh").unwrap();
    let mut w = term.writer();
    let script = r"printf '\033]7501;state=working\007\033]7501;state=done:id=d\007'; exit";
    w.write_all(format!("{script}\n").as_bytes()).unwrap();
    w.flush().unwrap();
    let deadline = Instant::now() + Duration::from_secs(5);
    let mut changes = Vec::new();
    while !term.exited() && Instant::now() < deadline {
        term.try_read();
        changes.extend(term.take_status_changes());
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(term.exited(), "sh never exited");
    let root: Vec<_> = changes
        .iter()
        .filter(|c| c.id.is_empty())
        .map(|c| (c.before, c.after))
        .collect();
    assert_eq!(root, [(None, Some(Working)), (Some(Working), None)]);
    assert_eq!(term.status().get("d").map(|r| r.state), Some(Done));
}
