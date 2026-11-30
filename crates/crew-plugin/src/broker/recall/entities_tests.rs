use super::*;

fn keys(text: &str, kind: Kind) -> Vec<String> {
    find(text)
        .into_iter()
        .filter(|f| f.kind == kind)
        .map(|f| f.key)
        .collect()
}

#[test]
fn an_email_is_one_person_lowercased_and_not_also_a_handle() {
    let t = "mail Ada.Lovelace@Example.com, or @Octocat for the fix";
    assert_eq!(
        keys(t, Kind::Person),
        ["ada.lovelace@example.com", "@octocat"]
    );
}

#[test]
fn a_handle_inside_a_word_or_a_package_scope_is_not_a_person() {
    assert!(keys("foo@bar and @types/node and x@y", Kind::Person).is_empty());
    assert_eq!(keys("(@a-b), @c.", Kind::Person), ["@a-b", "@c"]);
}

#[test]
fn annotations_and_workflow_words_are_not_people() {
    for w in [
        "next", "done", "here", "param", "returns", "return", "override", "derive",
    ] {
        assert!(
            keys(&format!("tag @{w} now"), Kind::Person).is_empty(),
            "{w}"
        );
    }
    for w in [
        "test",
        "see",
        "deprecated",
        "author",
        "since",
        "throws",
        "NEXT",
    ] {
        assert!(keys(&format!("x @{w}"), Kind::Person).is_empty(), "{w}");
    }
}

#[test]
fn a_handle_over_39_chars_is_not_one() {
    let long = "a".repeat(40);
    assert!(keys(&format!("@{long}"), Kind::Person).is_empty());
    assert_eq!(keys(&format!("@{}", "a".repeat(39)), Kind::Person).len(), 1);
}

#[test]
fn a_bare_path_is_not_a_repo() {
    assert!(find("see crates/crew-app and src/main.rs and docs/plan").is_empty());
    assert!(keys("open src/main.rs#12", Kind::Issue).is_empty());
}

#[test]
fn owner_repo_hash_n_is_an_issue_and_its_repo() {
    let f = find("fixes Trinverse/Jessi#12 today");
    let issue = Found {
        kind: Kind::Issue,
        key: "trinverse/jessi#12".into(),
    };
    let repo = Found {
        kind: Kind::Repo,
        key: "trinverse/jessi".into(),
    };
    assert_eq!(f, [repo, issue]);
    assert!(
        find("see #12 and issue 12").is_empty(),
        "a bare #N is nothing"
    );
    assert!(keys("o/r#12abc", Kind::Issue).is_empty());
}

#[test]
fn issue_and_pull_urls_give_the_issue_and_its_repo() {
    let t = "https://github.com/Foo/bar/pull/7 and github.com/foo/bar/issues/9.";
    assert_eq!(keys(t, Kind::Issue), ["foo/bar#7", "foo/bar#9"]);
    assert_eq!(keys(t, Kind::Repo), ["foo/bar"]);
}

#[test]
fn a_repo_url_is_a_repo_whatever_page_and_trailing_punctuation() {
    let t =
        "(https://github.com/foo/bar.git), https://github.com/foo/baz/tree/main. notgithub.com/x/y";
    assert_eq!(keys(t, Kind::Repo), ["foo/bar", "foo/baz"]);
    assert!(keys("https://github.com/orgs/foo/people", Kind::Repo).is_empty());
    assert!(keys("https://github.com/features", Kind::Repo).is_empty());
}

#[test]
fn repeats_collapse_and_each_kind_is_capped() {
    assert_eq!(keys("@a @A @a a@b.io a@b.io", Kind::Person).len(), 2);
    let many: String = (0..20).map(|i| format!("@user{i} o/r{i}#1 ")).collect();
    for k in [Kind::Person, Kind::Repo, Kind::Issue] {
        assert_eq!(keys(&many, k).len(), MAX, "{k}");
    }
}

#[test]
fn trailing_punctuation_is_prose() {
    assert_eq!(
        keys("ask @octocat, then o/r#5.", Kind::Person),
        ["@octocat"]
    );
    assert_eq!(keys("ask @octocat, then o/r#5.", Kind::Issue), ["o/r#5"]);
    assert_eq!(keys("mail a@b.com.", Kind::Person), ["a@b.com"]);
}
