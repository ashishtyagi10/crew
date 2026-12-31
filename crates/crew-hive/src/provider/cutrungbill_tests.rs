//! What a cut reply costs the walk, and which replies count as one.
use super::super::fellback::Walk;
use super::super::Completion;

fn used(text: &str, cost: u64) -> Completion {
    Completion {
        text: text.into(),
        input_tokens: 1_000,
        cached_input_tokens: 400,
        cache_write_tokens: 100,
        output_tokens: 2_000,
        cost_microusd: cost,
        truncated: text.is_empty(),
        ..Default::default()
    }
}

/// `model`'s own list price for one such reply.
fn price(model: &str) -> u64 {
    let c = crate::pricing::usage_cost(model, &used("", 0));
    assert!(c > 0, "{model} is not on the price list");
    c
}

/// A dear model's cut reply is billed at its own price, not at the cheap one's that answered.
#[test]
fn the_cost_of_both_is_summed_at_each_models_own_price() {
    let (dear, cheap) = ("claude-opus-5-6", "claude-haiku-5-5");
    let bill = |first: (&str, u64), then: (&str, u64)| {
        let mut walk = Walk::default();
        assert!(walk.took(first.0, Ok(used("", first.1))).is_none());
        let end = walk.took(then.0, Ok(used("ok", then.1)));
        end.expect("an answer ends the walk").unwrap()
    };
    let c = bill((dear, 0), (cheap, 0));
    assert_eq!(c.cost_microusd, price(dear) + price(cheap));
    assert_eq!((c.input_tokens, c.output_tokens), (2_000, 4_000));
    assert_eq!((c.cached_input_tokens, c.cache_write_tokens), (800, 200));
    // The host's own figure, where it gave one, is the one that counts.
    assert_eq!(bill((dear, 70), (cheap, 5)).cost_microusd, 75);
    assert_eq!(
        bill((dear, 70), (cheap, 0)).cost_microusd,
        70 + price(cheap)
    );
    // No price for one of them: whoever bills the reply prices the sum.
    assert_eq!(bill(("unlisted", 0), (cheap, 0)).cost_microusd, 0);
    assert_eq!(bill(("unlisted", 0), (cheap, 5)).cost_microusd, 5);
}

/// A walk that was never cut hands the reply over untouched, unpriced as it came.
#[test]
fn a_reply_with_no_cut_before_it_is_not_priced_here() {
    let c = Walk::default().answered("claude-opus-5-6", used("ok", 0));
    assert_eq!(c.unwrap().cost_microusd, 0);
}

/// Only a reply with nothing in it moves the chain on: half an answer is
/// continued by `cutoff`, and a cut call is asked for again by the harness.
#[test]
fn a_cut_reply_with_words_or_a_call_in_it_is_the_answer() {
    let call = crate::provider::ToolInvocation {
        id: "1".into(),
        name: "sys_run".into(),
        input: serde_json::json!({}),
        bad_args: None,
    };
    let words = Completion {
        truncated: true,
        ..used("half an ans", 0)
    };
    let called = Completion {
        calls: vec![call],
        ..used("", 0)
    };
    let done = Completion {
        truncated: false,
        ..used("", 0)
    };
    for c in [words, called, done] {
        assert!(Walk::default().took("m", Ok(c.clone())).is_some(), "{c:?}");
    }
}
