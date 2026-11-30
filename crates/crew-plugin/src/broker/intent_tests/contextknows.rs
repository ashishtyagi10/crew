//! The context line names the people, repos and issues recall brought, right
//! after the recall it came with — and only with one.
use crate::broker::intent::context::ContextLine;

fn line(recalled: Option<(usize, u64)>, knows: &[&str]) -> Option<String> {
    let c = ContextLine {
        recalled,
        knows: knows.iter().map(|s| s.to_string()).collect(),
        ..ContextLine::default()
    };
    c.line()
}

#[test]
fn a_recall_with_entities_names_them() {
    let now = crate::broker::recall::now_ms();
    let got = line(Some((2, now)), &["o/r#12", "@octocat"]).unwrap();
    assert_eq!(
        got,
        "context: recalled 2 turns from just now \u{b7} knows o/r#12, @octocat"
    );
}

#[test]
fn names_without_a_recall_are_not_said() {
    assert_eq!(line(None, &["o/r#12"]), None);
    assert_eq!(line(Some((0, 0)), &["o/r#12"]), None);
}
