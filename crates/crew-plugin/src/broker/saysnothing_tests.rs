use super::says_nothing;

#[test]
fn a_word_for_nothing_is_nothing_however_it_is_dressed() {
    for c in [
        "",
        "  ",
        "-",
        "\u{2014}",
        "()",
        "none",
        "None.",
        "(none)",
        " (None). ",
        "[none]",
        "<none>",
        "**none**",
        "`none`",
        "\"none\"",
        "no",
        "(n/a)",
        "N/A",
        "nothing.",
    ] {
        assert!(says_nothing(c), "{c:?}");
    }
}

#[test]
fn a_clause_that_only_starts_like_nothing_is_a_clause() {
    for c in [
        "no emojis",
        "none of the tests may use the network",
        "nothing goes to main untested",
        "(no semicolons)",
        "\u{65e5}\u{672c}\u{8a9e}",
    ] {
        assert!(!says_nothing(c), "{c:?}");
    }
}
