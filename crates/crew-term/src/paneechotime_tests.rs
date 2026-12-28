use super::*;

/// What the hop costs a keystroke. A measurement, never a gate:
/// `cargo test --release -p crew-term echo_through -- --ignored --nocapture`.
#[test]
#[ignore = "a timing, for a quiet machine"]
fn echo_through_the_socket() {
    let p = host("stty raw -echo; echo up.; exec cat", 1 << 20);
    let mut c = Remote::join(&p);
    c.read_to(&p, "up.");
    let mut took: Vec<Duration> = (0..2000)
        .map(|_| {
            // Idle between keys, as typing is: the thread has to wake.
            std::thread::sleep(Duration::from_millis(2));
            let (t, had) = (Instant::now(), c.out);
            c.keys("k");
            while c.out == had {
                c.step();
            }
            t.elapsed()
        })
        .collect();
    took.sort();
    println!("echo p50 {:?} p99 {:?}", took[1000], took[1980]);
    p.close();
}
