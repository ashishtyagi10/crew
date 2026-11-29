//! Empty values and unclosed quotes in the typed words.
use super::*;

fn arg(name: &str, required: bool) -> PromptArg {
    PromptArg {
        name: name.into(),
        description: String::new(),
        required,
    }
}

#[test]
fn an_empty_value_does_not_fill_a_required_argument() {
    let two = [arg("file", true), arg("style", false)];
    for rest in ["file=", "file=\"\"", "\"\"", "style=x file="] {
        let e = map("d:r", &two, rest).unwrap_err();
        assert_eq!(
            e, "usage: /d:r <file> [style] \u{2014} missing file",
            "{rest}"
        );
    }
    let m = map("d:r", &two, "file= style=x").unwrap_err();
    assert!(m.ends_with("missing file"), "{m}");
}

#[test]
fn an_empty_optional_value_is_still_sent() {
    let m = map("d:r", &[arg("style", false)], "style=").unwrap();
    assert_eq!(m["style"], "");
}

#[test]
fn an_unclosed_quote_is_a_usage_error_not_the_rest_of_the_line() {
    let one = [arg("topic", true)];
    for rest in ["\"two words", "topic=\"two words", "a \"b c"] {
        let e = map("d:t", &one, rest).unwrap_err();
        assert_eq!(e, "usage: /d:t <topic> \u{2014} unclosed quote", "{rest}");
    }
    let m = map("d:t", &one, "topic=\"two words\"").unwrap();
    assert_eq!(m["topic"], "two words");
}
