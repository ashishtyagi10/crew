use super::*;

/// A client that stops reading costs a bounded queue and one snapshot when
/// it returns; the one next to it never notices.
#[test]
fn a_stalled_client_is_capped_and_catches_up_with_one_snapshot() {
    let mut p = host("read a; i=0; while [ $i -lt 6000 ]; do echo \"row $i of a flood\"; i=$((i+1)); done; echo done; read b");
    p.cap = 16 << 10;
    let (mut slow, mut live) = (Mirror::attach(&mut p), Mirror::attach(&mut p));
    slow.sync(&mut p);
    live.sync(&mut p);
    send(&p, "\n");
    let mut most = 0;
    pump_until(
        &mut p,
        |p| {
            live.sync(p);
            let c = p.clients.iter().find(|c| c.id == slow.id).unwrap();
            let held: usize = c.queue.iter().map(PaneEvent::cost).sum();
            assert_eq!(held, c.cost, "the count is what the queue holds");
            most = most.max(held);
        },
        shows("done"),
    );
    assert!(most > 0 && most <= 16 << 10, "queued {most} bytes");
    slow.assert_level(&mut p, "the stalled client, back");
    live.assert_level(&mut p, "the live client");
    assert_eq!(slow.snaps, 2, "one to attach, one to catch up");
}

/// One-byte events are charged for their bookkeeping too.
#[test]
fn a_drip_of_tiny_events_still_fills_the_queue() {
    let mut p = host("read a");
    p.cap = 6400;
    let id = p.attach();
    p.take(id);
    for _ in 0..1000 {
        p.tell(PaneEvent::Output(b"x"[..].into()));
        assert!(p.clients[0].queue.len() <= 100);
    }
}
