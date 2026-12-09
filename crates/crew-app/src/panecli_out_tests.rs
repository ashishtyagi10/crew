use super::*;

/// `--trim` drops blank lines at both ends and trailing spaces, and keeps
/// blank lines and indentation inside.
#[test]
fn trim_takes_the_blank_edges_and_keeps_the_middle() {
    assert_eq!(
        trimmed("\n  \nfirst  \n\n  second\n \n"),
        "first\n\n  second"
    );
    assert_eq!(trimmed(" \n\n"), "");
}
