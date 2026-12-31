//! `C` (or `c`) with a thread open: a new mail under it, on no thread of its
//! own. Only the list had it, and beside an open thread (a wide pane always
//! has one) the reader's keys offered a reply and nothing else.
use std::sync::mpsc;

use winit::keyboard::{Key, NamedKey};

use crate::inbox::api::Mail;
use crate::inbox::compose::{Kind, On};
use crate::inbox::handoff::{Waiting, Wants};
use crate::inbox::ics::tests::{cal, GOOGLE};
use crate::inbox::wire::Thread;
use crate::inbox::worker::{Ask, Got, Worker};
use crate::inbox::{InboxPane, Reading, Stage};

/// A pane with `mail`'s thread, `t1`, open, and what it asks of Gmail.
fn reading(mail: Mail) -> (InboxPane, mpsc::Receiver<Ask>) {
    let (tx, asks) = mpsc::channel();
    let (_, rx) = mpsc::channel();
    let mut p = InboxPane::with(Stage::Ready(Worker { tx, rx }));
    let thread = Thread {
        id: "t1".into(),
        subject: "Lunch".into(),
        ..Thread::default()
    };
    p.rows = vec![thread.clone()];
    p.email = "me@y.org".into();
    p.reading = Some(Reading {
        mails: Some(vec![mail]),
        ..Reading::new(thread)
    });
    (p, asks)
}

fn invite() -> Mail {
    Mail {
        calendar: Some(cal("METHOD:REQUEST\r\n", GOOGLE)),
        ..Mail::default()
    }
}

fn typed(p: &mut InboxPane, s: &str) {
    for c in s.chars() {
        p.press(&Key::Character(c.to_string().into()), 160, 40);
    }
}

fn tab(p: &mut InboxPane) {
    p.press(&Key::Named(NamedKey::Tab), 160, 40);
}

fn kind(p: &InboxPane) -> Option<(Kind, On)> {
    p.compose.as_ref().map(|c| (c.kind, c.on))
}

#[test]
fn c_beside_an_open_thread_opens_a_new_mail_under_it() {
    for key in ["c", "C"] {
        let (mut p, _asks) = reading(Mail::default());
        typed(&mut p, key);
        assert_eq!(kind(&p), Some((Kind::New, On::To)), "{key}");
        assert!(p.reading.is_some(), "{key}: the mail stays open");
        let k = p.cards(160, 40);
        let (mail, new) = (k.mail.expect("the mail"), k.reply.expect("the box"));
        assert_eq!((new.col, new.row), (mail.col, mail.row + mail.h));
        let words: String = p.cells(160, 40).iter().map(|c| c.c).collect();
        assert!(words.contains("new mail") && words.contains("who it goes to"));
        p.press(&Key::Named(NamedKey::Escape), 160, 40);
        assert!(p.compose.is_none() && p.reading.is_some(), "{key}: esc");
    }
}

#[test]
fn on_an_invite_c_is_the_calendar_s_and_capital_c_still_composes() {
    let (mut p, asks) = reading(invite());
    p.take_cal(Got::OnCalendar("abc@google.com".into(), None));
    typed(&mut p, "c");
    assert_eq!(kind(&p), None);
    assert!(matches!(asks.try_recv(), Ok(Ask::AddEvent(_))));
    typed(&mut p, "C");
    assert_eq!(kind(&p), Some((Kind::New, On::To)));
}

#[test]
fn the_reader_s_foot_offers_compose_and_a_click_on_it_opens_the_box() {
    let (mut p, _asks) = reading(Mail::default());
    let at = (0..40u16)
        .flat_map(|r| (0..160u16).map(move |c| (r, c)))
        .find(|&(r, c)| p.foot_key_at(160, 40, r, c) == Some("C"));
    let (row, col) = at.expect("compose in the foot");
    p.click(160, 40, row, col);
    assert_eq!(kind(&p), Some((Kind::New, On::To)));
}

#[test]
fn a_new_mail_goes_on_no_thread_and_leaves_the_open_one_as_it_was() {
    let (mut p, asks) = reading(Mail::default());
    typed(&mut p, "C");
    typed(&mut p, "ed@x.org");
    p.compose.as_mut().unwrap().on = On::Body;
    typed(&mut p, "hi");
    p.send_reply();
    let sent = asks.try_iter().find_map(|a| match a {
        Ask::Send { thread_id, .. } => Some(thread_id),
        _ => None,
    });
    assert_eq!(sent.as_deref(), Some(""), "not a reply to the open thread");
    p.take(Got::Sent("ed@x.org".into()));
    assert!(p.compose.is_none());
    assert!(p.note.contains("sent to"), "{}", p.note);
    let r = p.reading.as_ref().expect("still open");
    assert!(!r.to_end, "not scrolled to a reply that is not there");
    assert!(asks.try_iter().all(|a| !matches!(a, Ask::Open(_))));
}

#[test]
fn smith_s_draft_lands_in_the_new_mail_and_one_for_the_thread_does_not() {
    let draft = || Some(vec!["<<<DRAFT\nHi Ed\nDRAFT>>>".to_string()]);
    let waiting = |thread: &str| {
        Some(Waiting {
            since: 0,
            at_ms: 0,
            wants: Wants::Draft,
            thread: thread.into(),
        })
    };
    let (mut p, _asks) = reading(Mail::default());
    typed(&mut p, "C");
    typed(&mut p, "ed@x.org");
    p.compose.as_mut().unwrap().on = On::Body;
    tab(&mut p);
    let ask = p.to_smith.take().expect("smith asked");
    assert!(ask.prompt.contains("to ed@x.org"), "{}", ask.prompt);
    p.waiting = waiting(&ask.thread);
    p.take_smith(draft());
    assert_eq!(p.compose.as_ref().unwrap().body.text, "Hi Ed", "{}", p.note);
    // A reply to the open thread, asked for before the box was this one.
    let (mut p, _asks) = reading(Mail::default());
    typed(&mut p, "C");
    p.waiting = waiting("t1");
    p.take_smith(draft());
    assert_eq!(p.compose.as_ref().unwrap().body.text, "", "{}", p.note);
}
