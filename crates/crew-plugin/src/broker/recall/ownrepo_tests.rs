use super::*;
use crate::broker::recall::node::Kind;
use crate::broker::recall::Recall;

fn temp(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "crew-ownrepo-{tag}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    ));
    std::fs::remove_dir_all(&dir).ok();
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn remote(name: &str, url: &str) -> String {
    format!("[core]\n\tbare = false\n[remote \"{name}\"]\n\turl = {url}\n\tfetch = +refs/*\n")
}

#[test]
fn every_spelling_of_a_github_url_names_the_repo() {
    for u in [
        "https://github.com/Own/Repo.git",
        "https://github.com/own/repo",
        "https://user@github.com/own/repo.git",
        "git@github.com:own/repo.git",
        "ssh://git@github.com/own/repo",
        "ssh://git@github.com/own/repo.git/",
    ] {
        assert_eq!(
            from_config(&remote("origin", u)).as_deref(),
            Some("own/repo"),
            "{u}"
        );
    }
}

#[test]
fn other_hosts_are_not_github() {
    for u in [
        "https://gitlab.com/own/repo.git",
        "git@bitbucket.org:own/repo.git",
        "https://notgithub.com/own/repo",
        "https://gitlab.com/github.com/own",
        "/srv/git/repo.git",
    ] {
        assert_eq!(from_config(&remote("origin", u)), None, "{u}");
    }
}

#[test]
fn origin_wins_else_the_only_remote_else_nothing() {
    let two = format!(
        "{}{}",
        remote("fork", "git@github.com:me/fork.git"),
        remote("origin", "git@github.com:own/repo.git")
    );
    assert_eq!(from_config(&two).as_deref(), Some("own/repo"));
    let one = remote("upstream", "https://github.com/up/stream");
    assert_eq!(from_config(&one).as_deref(), Some("up/stream"));
    let none = format!(
        "{}{}",
        remote("a", "https://github.com/a/a"),
        remote("b", "https://github.com/b/b")
    );
    assert_eq!(from_config(&none), None);
    assert_eq!(from_config("[core]\n\tbare = false\n"), None);
}

#[test]
fn a_checkout_and_a_worktree_both_find_the_repo() {
    let dir = temp("tree");
    let main = dir.join("main");
    std::fs::create_dir_all(main.join(".git/worktrees/w")).unwrap();
    std::fs::write(
        main.join(".git/config"),
        remote("origin", "git@github.com:own/repo.git"),
    )
    .unwrap();
    assert_eq!(of(&main).as_deref(), Some("own/repo"));
    let wt = dir.join("wt");
    std::fs::create_dir_all(&wt).unwrap();
    let gitdir = main.join(".git/worktrees/w");
    std::fs::write(wt.join(".git"), format!("gitdir: {}\n", gitdir.display())).unwrap();
    std::fs::write(gitdir.join("commondir"), "../..\n").unwrap();
    assert_eq!(of(&wt).as_deref(), Some("own/repo"));
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn a_tree_that_is_not_a_checkout_has_no_repo() {
    let dir = temp("plain");
    assert_eq!(of(&dir), None);
    std::fs::write(dir.join(".git"), "garbage").unwrap();
    assert_eq!(of(&dir), None);
    std::fs::remove_dir_all(&dir).ok();
}

fn keys(text: &str, own: Option<&str>, kind: Kind) -> Vec<String> {
    crate::broker::recall::extract::entities::find_in(text, own)
        .into_iter()
        .filter(|f| f.kind == kind)
        .map(|f| f.key)
        .collect()
}

#[test]
fn a_bare_number_is_an_issue_only_when_the_project_has_a_repo() {
    let t = "Fixes: #12 (#7), see  #3, #4.";
    assert!(keys(t, None, Kind::Issue).is_empty());
    assert_eq!(
        keys(t, Some("own/repo"), Kind::Issue),
        ["own/repo#12", "own/repo#7", "own/repo#3", "own/repo#4"]
    );
    assert_eq!(keys(t, Some("own/repo"), Kind::Repo), ["own/repo"]);
    assert_eq!(
        keys("#5 first", Some("own/repo"), Kind::Issue),
        ["own/repo#5"]
    );
}

#[test]
fn entities_html_sharps_and_headings_are_not_issues() {
    let own = Some("own/repo");
    for t in [
        "it&#39;s",
        "C#12",
        "# 12",
        "# Heading",
        "a#1",
        "#12abc",
        "#12345678",
        "x#",
        "the #1 cause",
        "step #2 then",
        "color: #000000",
        "fix #012",
        "fix #12.5",
        "closes #1234567",
        "now on #3 of 5",
        "in #2",
        "#111111 and #222222",
        "fix #333333",
    ] {
        assert!(keys(t, own, Kind::Issue).is_empty(), "{t}");
    }
}

#[test]
fn a_port_and_a_quoted_or_commented_url_still_name_the_repo() {
    assert_eq!(
        from_url("ssh://git@github.com:22/own/repo.git").as_deref(),
        Some("own/repo")
    );
    assert_eq!(
        from_url("https://github.com:443/own/repo").as_deref(),
        Some("own/repo")
    );
    let digits = from_url("git@github.com:1234/repo.git");
    assert_eq!(digits.as_deref(), Some("1234/repo"), "an all-digit owner");
    let cfg = "[Remote \"origin\"]\n\tURL = \"git@github.com:own/repo.git\"\t# mine\n";
    assert_eq!(from_config(cfg).as_deref(), Some("own/repo"));
}

#[test]
fn a_qualified_issue_is_not_also_an_own_issue() {
    let got = keys("see o/r#5 and own/repo#6", Some("own/repo"), Kind::Issue);
    assert_eq!(got, ["o/r#5", "own/repo#6"]);
}

#[test]
fn fix_12_recalls_the_turn_that_linked_the_issue_url() {
    let dir = temp("recall");
    std::fs::create_dir_all(dir.join(".git")).unwrap();
    std::fs::write(
        dir.join(".git/config"),
        remote("origin", "https://github.com/own/repo.git"),
    )
    .unwrap();
    let mut r = Recall::open_at(&dir);
    r.record(
        "why does the pane flicker? https://github.com/own/repo/issues/12",
        "It was a race in the redraw.",
    );
    r.record("rename the colour", "done");
    let b = r.context("fix #12", &[]).expect("recalled");
    assert!(b.contains("flicker"), "{b}");
    assert!(b.contains("Known: own/repo#12"), "{b}");
    let mut plain = Recall::open_at(&temp("nogit2"));
    plain.record(
        "why does the pane flicker? https://github.com/own/repo/issues/12",
        "race",
    );
    assert!(plain.context("fix #12", &[]).is_none());
    std::fs::remove_dir_all(&dir).ok();
}
