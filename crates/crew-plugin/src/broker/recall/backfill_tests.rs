use crate::broker::recall::codec::node_line;
use crate::broker::recall::node::{Kind, Node};
use crate::broker::recall::{store, Recall};

fn temp(tag: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "crew-backfill-{tag}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn turn(key: &str, text: &str) -> String {
    node_line(&Node {
        kind: Kind::Turn,
        key: key.into(),
        text: text.into(),
        hits: 1,
        last_ms: 1_000,
    })
}

#[test]
fn turns_from_before_entities_get_them_once_at_open() {
    let dir = temp("old");
    let path = store::path_at(&dir);
    let lines = [
        turn(
            "1",
            "you asked: look at o/r#12\ncrew answered: ok, ask @octocat",
        ),
        turn("2", "you asked: @claude hi\ncrew answered: hello"),
    ];
    std::fs::create_dir_all(dir.join(".git")).unwrap();
    std::fs::write(
        dir.join(".git/config"),
        "[remote \"origin\"]\n url = https://github.com/o/r\n",
    )
    .unwrap();
    store::append(
        &path,
        &[turn("3", "you asked: x\ncrew answered: #7 is the one")],
    );
    store::append(&path, &lines);
    let r = Recall::open_at(&dir);
    let [.., people, repos, issues] = r.stats();
    assert_eq!(
        (people, repos, issues),
        (1, 1, 2),
        "@claude is an engine; #7 opens the answer"
    );
    let again = Recall::open_at(&dir);
    assert_eq!(again.stats(), r.stats(), "the second open adds nothing");
    let disk = std::fs::read_to_string(&path).unwrap();
    assert_eq!(
        disk.matches("\"k\":\"issue\"").count(),
        2,
        "each written once"
    );
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn a_graph_that_already_has_entities_is_left_alone() {
    let dir = temp("new");
    let path = store::path_at(&dir);
    let mut r = Recall::open_at(&dir);
    r.record("see o/r#1", "done");
    drop(r);
    store::append(&path, &[turn("9", "you asked: o/r#2\ncrew answered: x")]);
    let [.., issues] = Recall::open_at(&dir).stats();
    assert_eq!(issues, 1, "only the live record's issue; no re-scan");
    std::fs::remove_dir_all(&dir).ok();
}
