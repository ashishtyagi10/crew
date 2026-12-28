//! Sizes too small for a terminal. The size is checked before any wide text
//! is reflowed: without the floor that never returns.
use crate::model::{TermCore, TermModel};
use crate::{GridSize, HeadlessTerm};

const TINY: [GridSize; 4] = [
    GridSize { cols: 0, rows: 0 },
    GridSize { cols: 1, rows: 1 },
    GridSize { cols: 1, rows: 5 },
    GridSize { cols: 9, rows: 0 },
];

fn held(core: &TermCore) -> (u16, u16) {
    let s = core.pty_size();
    (s.cols, s.rows)
}

fn asked_size_is(t: &mut HeadlessTerm, want: &str) {
    t.feed(b"\x1b[18t");
    assert_eq!(t.take_replies().as_deref(), Some(want));
}

#[test]
fn only_what_is_too_small_is_moved() {
    let floored = TINY.map(|s| (s.floored().cols, s.floored().rows));
    assert_eq!(floored, [(2, 1), (2, 1), (2, 5), (9, 1)]);
    let usual = GridSize { cols: 80, rows: 24 };
    assert_eq!(usual.floored(), usual);
}

#[test]
fn a_core_is_never_built_or_resized_under_the_floor() {
    for s in TINY {
        let want = (s.floored().cols, s.floored().rows);
        assert_eq!(held(&TermCore::new(s)), want, "built at {s:?}");
        let mut core = TermCore::new(GridSize { cols: 40, rows: 5 });
        core.resize(s);
        assert_eq!(held(&core), want, "resized to {s:?}");
    }
}

#[test]
fn wide_text_survives_the_smallest_size_and_back() {
    let one = GridSize { cols: 1, rows: 1 };
    let big = GridSize { cols: 40, rows: 5 };
    let mut t = HeadlessTerm::new(one);
    asked_size_is(&mut t, "\x1b[8;1;2t");
    t.feed("日本 👍".as_bytes());

    let mut t = HeadlessTerm::new(big);
    t.resize(one);
    asked_size_is(&mut t, "\x1b[8;1;2t");
    t.resize(big);
    t.feed("日本語 👍 end".as_bytes());
    t.resize(one);
    t.resize(big);
    let line = t.last_line().unwrap_or_default();
    assert!(line.contains('語') && line.contains("end"), "{line:?}");
}

/// The program is told the size the core holds, from its first look.
#[cfg(unix)]
#[test]
fn a_shell_started_too_small_reads_the_floor() {
    let script = ["-c".to_string(), "stty size; exec cat".to_string()];
    let one = GridSize { cols: 1, rows: 0 };
    let mut p = crate::PtyTerm::spawn_in(one, "/bin/sh", &script, None).unwrap();
    p.keep_output();
    let till = std::time::Instant::now() + std::time::Duration::from_secs(5);
    let mut said = Vec::new();
    while !said.contains(&b'\n') && std::time::Instant::now() < till {
        p.try_read();
        said.extend(p.take_output());
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert_eq!(String::from_utf8_lossy(&said).trim(), "1 2");
}

/// A hosted pane tells its clients the size its core took, not the one asked.
#[cfg(unix)]
#[test]
fn a_hosted_pane_says_the_size_it_holds() {
    let one = GridSize { cols: 1, rows: 1 };
    let pty = crate::PtyTerm::spawn_in(one, "/bin/cat", &[], None).unwrap();
    let mut p = crate::HostedPane::new(pty, one);
    assert_eq!(p.size(), GridSize::MIN);
    p.resize(GridSize { cols: 40, rows: 5 });
    p.resize(one);
    assert_eq!(p.size(), GridSize::MIN);
}
