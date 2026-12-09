use super::*;

/// Spellings `paneaddr` reads as something else are refused, any case;
/// labels that only start like one are fine.
#[test]
fn a_label_spelled_like_an_address_is_refused() {
    for bad in ["pane:3", "PANE:3", "p0", "P12", "w1p0", "W2P3"] {
        assert!(check(Some(bad)).is_err(), "{bad} must be refused");
    }
    for ok in [
        "tests", "p", "p0x", "pane", "pane:", "web", "w1", "server 2",
    ] {
        assert_eq!(check(Some(ok)), Ok(()), "{ok} is a label");
    }
}

#[test]
fn empty_control_and_long_labels_are_refused_and_none_clears() {
    assert!(check(Some("  ")).is_err());
    assert!(check(Some("a\u{1b}[31m")).is_err());
    assert!(check(Some(&"x".repeat(MAX + 1))).is_err());
    assert_eq!(check(Some(&"x".repeat(MAX))), Ok(()));
    assert_eq!(check(None), Ok(()));
}
