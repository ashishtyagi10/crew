//! A router cut before a word is asked once and says what happened.
use std::cell::Cell;

use crew_hive::provider::cutoff::CUT_OFF;
use crew_hive::{Completion, Spent};

use super::super::decision::{decide_spent, Routing};
use super::super::world::World;
use super::super::Shape;
use super::said;

fn reply(text: &str, truncated: bool) -> Completion {
    Completion {
        text: text.into(),
        truncated,
        ..Default::default()
    }
}

/// Routes a message on a router that always replies `c`: the outcome, what
/// it cost, and how often it was asked.
fn routed(c: Completion) -> (Routing, Spent, u32) {
    let asks = Cell::new(0);
    let call = |_: &str| {
        asks.set(asks.get() + 1);
        let spent = Spent {
            output: 128,
            micros_usd: 7,
            ..Default::default()
        };
        Ok((said(c.clone()), spent))
    };
    let (routing, spent) = decide_spent("fix the parser", &World::default(), Some(&call));
    (routing, spent, asks.get())
}

#[test]
fn a_router_cut_before_a_word_is_asked_once_and_says_so() {
    let (routing, spent, asks) = routed(reply(" \n", true));
    assert_eq!(asks, 1, "the same ceiling cuts it again");
    assert_eq!(
        routing.line(),
        "routing: reply \u{2014} classifier failed: the model hit its token limit before a word"
    );
    assert_eq!(routing.decision().shape, Shape::Reply);
    // It was billed, and the turn's total still hears of it.
    assert_eq!((spent.output, spent.micros_usd), (128, 7));
}

/// An empty reply that was not cut may well be answered the second time.
#[test]
fn an_empty_reply_that_was_not_cut_is_asked_again() {
    let (routing, _, asks) = routed(reply("", false));
    assert_eq!((routing, asks), (Routing::OffGrammar, 2));
}

/// Cut after its first line, the shape is there: it is used, not refused.
#[test]
fn a_reply_cut_after_its_shape_still_routes() {
    let (routing, _, asks) = routed(reply("SHAPE: plan\nWHY: it is a la", true));
    assert_eq!((routing.decision().shape, asks), (Shape::Plan, 1));
    assert_ne!(said(reply("SHAPE: plan", true)), CUT_OFF);
}
