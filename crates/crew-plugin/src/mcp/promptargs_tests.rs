//! The typed words as arguments: surplus words, named words, text that has an `=`.
use super::*;

fn arg(name: &str, required: bool) -> PromptArg {
    PromptArg {
        name: name.into(),
        description: String::new(),
        required,
    }
}

#[test]
fn surplus_words_join_the_last_unnamed_argument() {
    let one = [arg("question", true)];
    let m = map("d:ask", &one, "why is the sky blue").unwrap();
    assert_eq!(m["question"], "why is the sky blue");
    let two = [arg("a", true), arg("b", false)];
    let m = map("d:x", &two, "1 2 3 4").unwrap();
    assert_eq!(
        (m["a"].as_str(), m["b"].as_str()),
        (Some("1"), Some("2 3 4"))
    );
}

#[test]
fn words_that_do_not_fit_are_a_usage_error() {
    let e = map("d:none", &[], "stray").unwrap_err();
    assert_eq!(e, "usage: /d:none \u{2014} it takes no arguments");
    let e = map("d:one", &[arg("a", true)], "a=1 extra").unwrap_err();
    assert!(e.contains("takes 1 argument, all given"), "{e}");
}

#[test]
fn an_equals_word_for_an_undeclared_name_is_plain_text() {
    let m = map("d:open", &[arg("url", true)], "http://x/?q=1").unwrap();
    assert_eq!(m["url"], "http://x/?q=1");
    assert_eq!(
        usage("d:open", &[arg("url", true), arg("tab", false)]),
        "/d:open <url> [tab]"
    );
}
