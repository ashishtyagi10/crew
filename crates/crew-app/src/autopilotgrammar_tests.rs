use super::*;

#[test]
fn the_four_words_parse() {
    assert_eq!(parse("KEYS 1"), Decision::Keys(vec!["1".into()]));
    assert_eq!(
        parse("KEYS shift+tab Enter"),
        Decision::Keys(vec!["shift+tab".into(), "enter".into()])
    );
    assert_eq!(
        parse("SAY run the tests"),
        Decision::Say("run the tests".into())
    );
    assert_eq!(parse("DONE all green"), Decision::Done("all green".into()));
    assert_eq!(
        parse("HUMAN it wants a token"),
        Decision::Human("it wants a token".into())
    );
}

#[test]
fn only_the_first_non_empty_line_counts() {
    assert_eq!(
        parse("\n  KEYS esc\nSAY rm -rf /"),
        Decision::Keys(vec!["esc".into()])
    );
}

#[test]
fn anything_else_goes_to_the_person() {
    for reply in [
        "",
        "yes",
        "keys 1",
        "Sure! KEYS 1",
        "SAY",
        "KEYS",
        "KEYS 1 2 3 4 5",
        "KEYS notakey",
    ] {
        assert!(
            matches!(parse(reply), Decision::Human(_)),
            "{reply:?} did not hand off"
        );
    }
}

#[test]
fn say_cannot_smuggle_an_enter_or_an_escape() {
    assert_eq!(
        parse("SAY yes\r\x1b[2J please"),
        Decision::Say("yes[2J please".into())
    );
    assert_eq!(parse("SAY a\u{202e}b"), Decision::Say("ab".into()));
}

#[test]
fn say_is_one_bounded_line() {
    let long = format!("SAY {}", "x".repeat(SAY_MAX + 1));
    assert!(matches!(parse(&long), Decision::Human(_)));
    let ok = format!("SAY {}", "x".repeat(SAY_MAX));
    assert!(matches!(parse(&ok), Decision::Say(_)));
}

#[test]
fn a_colon_after_the_word_is_the_same_word() {
    assert_eq!(parse("DONE: it passes"), Decision::Done("it passes".into()));
    assert_eq!(parse("SAY: run it"), Decision::Say("run it".into()));
    assert!(matches!(parse("DONE:: x"), Decision::Human(_)));
}
