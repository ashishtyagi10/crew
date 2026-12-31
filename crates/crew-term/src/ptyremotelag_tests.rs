//! A view that falls behind, and what an attach costs.
use super::*;
use crate::ImageWipe;

/// The app stops reading (a stalled window, a sleeping Mac) while the program
/// prints 14 MB. The debt stays with the server, which catches the view up
/// with a snapshot; the view starts over and loses none of the app's settings.
#[test]
fn a_view_that_stops_reading_starts_over_from_the_screen_as_it_is() {
    let p = host(
        "echo go.; read a; head -c 14000000 /dev/zero | tr '\\0' x; echo; echo done.; read b",
        1 << 20,
    );
    let mut v = view(&p);
    v.pty.set_scrollback(500);
    v.pty.set_cell_px(9, 21);
    v.pty.watch_run("nonce".into());
    v.pty.set_watch_patterns(&["done.".into()]);
    v.read_to(&p, "go.");
    v.pty.start_capture();
    let _ = v.pty.take_image_wipes();
    let held = v.pty.shell_lines();
    v.keys("\n");
    wait_for("the program to print it all", || {
        p.look(|p| text(p.pty()).contains("done.")).unwrap()
    });
    v.until("the end of it", |p| text(p).contains("done."));

    let fed = v.pty.take_capture().len();
    // What this end queues, the server's megabyte, and what was in hand.
    assert!(fed < 11_000_000, "{fed} of 14000000 bytes were kept");
    assert!(
        v.pty.take_matches().is_empty(),
        "not seen printed, only shown"
    );
    // The app's settings, and its line numbers: none names a new line.
    assert_eq!(v.pty.history_lines(), 500);
    assert_eq!(v.pty.cell_px(), (9, 21));
    assert_eq!(v.pty.run_state(), Some(crate::RunState::Running));
    assert!(v.pty.screen_line() as usize - 500 >= held);
    assert!(v.pty.take_image_wipes().contains(&ImageWipe::All));

    // And it goes on from there.
    v.pty.set_scrollback(10_000);
    v.keys("\n");
    v.until("the end", PtyTerm::exited);
}

/// A measurement, never a gate:
/// `cargo test --release -p crew-term what_a_view_costs -- --ignored --nocapture`.
#[test]
#[ignore = "a timing, for a quiet machine"]
fn what_a_view_costs() {
    let p = host(
        "i=0; while [ $i -lt 12000 ]; do printf '\\033[3%dm%d some words of a build log\\033[0m\\n' \
         $((i%8)) $i; i=$((i+1)); done; stty raw -echo; echo up.; exec cat",
        1 << 20,
    );
    wait_for("the log", || {
        p.look(|p| text(p.pty()).contains("up.")).unwrap()
    });
    let mut took: Vec<Duration> = (0..20)
        .map(|_| {
            let t = Instant::now();
            let mut v = view(&p);
            while v.pty.history_lines() < 9_000 {
                v.pty.try_read();
            }
            t.elapsed()
        })
        .collect();
    took.sort();
    println!("attach, 10000 lines: p50 {:?} max {:?}", took[10], took[19]);
    let mut v = view(&p);
    v.read_to(&p, "up.");
    let mut took: Vec<Duration> = (0..2000)
        .map(|_| {
            std::thread::sleep(Duration::from_millis(2));
            let t = Instant::now();
            v.keys("k");
            while v.pty.try_read() == 0 {
                std::thread::yield_now();
            }
            t.elapsed()
        })
        .collect();
    took.sort();
    println!("key and back: p50 {:?} p99 {:?}", took[1000], took[1980]);
    p.close();
}
