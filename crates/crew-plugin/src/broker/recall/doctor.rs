//! `/doctor`'s recall line, apart from the graph it reports on.
use crate::broker::wording::count;

/// Node counts: turns, topics, files, pages, people, repos, issues.
pub(crate) type Stats = [usize; 7];

/// The counts named only once there are some: pages and the entities. Every
/// project has files; one that has never sent crew to the web, or never named
/// a person or an issue, should not read as one missing something.
pub(crate) fn extras(s: Stats) -> Vec<String> {
    let [_, _, _, pages, people, repos, issues] = s;
    let who = format!("{people} {}", if people == 1 { "person" } else { "people" });
    [
        (pages, count(pages, "page")),
        (people, who),
        (repos, count(repos, "repo")),
        (issues, count(issues, "issue")),
    ]
    .into_iter()
    .filter(|(n, _)| *n > 0)
    .map(|(_, s)| s)
    .collect()
}

/// `/doctor`'s line: the mark and the detail.
pub(crate) fn doctor_line(s: Stats) -> (char, String) {
    let [turns, topics, files, ..] = s;
    let mark = if turns > 0 { '\u{2713}' } else { '\u{2013}' };
    let extra: String = extras(s).iter().map(|e| format!(", {e}")).collect();
    (
        mark,
        format!(
            "{}, {}, {}{extra} in the recall graph",
            count(turns, "turn"),
            count(topics, "topic"),
            count(files, "file")
        ),
    )
}
