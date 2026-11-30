use crate::broker::recall::extract::entities::find;
use crate::broker::recall::node::Kind;

fn who(text: &str) -> Vec<String> {
    find(text)
        .into_iter()
        .filter(|f| f.kind == Kind::Person)
        .map(|f| f.key)
        .collect()
}

#[test]
fn bots_and_hosts_are_not_people() {
    for t in [
        "noreply@github.com",
        "no-reply@x.io",
        "12345+bob@users.noreply.github.com",
        "git@github.com:o/r.git",
        "git@gitlab.com",
    ] {
        assert!(who(t).is_empty(), "{t}");
    }
    assert_eq!(who("mail bob@x.com"), ["bob@x.com"]);
}

#[test]
fn trailer_lines_are_skipped_for_people_only() {
    let t =
        "fix nav\n\nCo-Authored-By: Ann <ann@x.com>\n  signed-off-by: Bo <bo@x.com>\nask @carol";
    assert_eq!(who(t), ["@carol"]);
}

#[test]
fn a_url_authority_is_not_an_email() {
    assert!(who("clone https://user:pw@host.com/x").is_empty());
    assert_eq!(who("or ann@host.com"), ["ann@host.com"]);
}

#[test]
fn asset_names_are_not_emails() {
    for t in [
        "logo@2x.png",
        "logo@2x.com",
        "icon@3x.svg",
        "a@b.js",
        "x@y.json",
        "pic2x@host.com",
    ] {
        assert!(who(t).is_empty(), "{t}");
    }
}

#[test]
fn leading_punctuation_is_trimmed_from_the_local_part() {
    assert_eq!(who("see...bob@x.com"), ["bob@x.com"]);
    assert_eq!(who("(_-bob@x.com)"), ["bob@x.com"]);
}

#[test]
fn decorators_at_rules_and_channel_pings_are_not_handles() {
    for w in [
        "claude",
        "codex",
        "smith",
        "Component",
        "Entity",
        "State",
        "property",
        "staticmethod",
        "classmethod",
        "dataclass",
        "media",
        "import",
        "keyframes",
        "objc",
        "font-face",
        "supports",
        "tailwind",
        "apply",
        "layer",
        "pytest",
        "mock",
        "patch",
        "app",
        "router",
        "click",
        "everyone",
        "channel",
    ] {
        assert!(who(&format!("x @{w} y")).is_empty(), "{w}");
    }
    assert!(who("@snake_case and @a_b").is_empty());
    assert_eq!(who("ask @octocat"), ["@octocat"]);
}

#[test]
fn an_ssh_remote_is_a_repo() {
    let repos = |t: &str| -> Vec<String> {
        find(t)
            .into_iter()
            .filter(|f| f.kind == Kind::Repo)
            .map(|f| f.key)
            .collect()
    };
    assert_eq!(
        repos("git clone git@github.com:Foo/bar.git now"),
        ["foo/bar"]
    );
    assert_eq!(repos("git@github.com:foo/baz"), ["foo/baz"]);
}
