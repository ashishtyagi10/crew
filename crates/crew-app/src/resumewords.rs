//! Whether one reported word fits one word of a rule (resume plan A5).
use crate::resumepath::Host;
use crate::resumerule::Matcher;

pub(crate) fn fits(m: &Matcher, w: &str, host: &Host) -> bool {
    match m {
        Matcher::Lit(ws) => ws.iter().any(|x| x == w),
        Matcher::Uuid => uuid(w),
        Matcher::Id => {
            (1..=128).contains(&w.len())
                && w.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
        }
        Matcher::Name => name(w),
        Matcher::Under(dir) => host.inside(w, dir, true),
    }
}

/// 8-4-4-4-12 hex digits.
pub(crate) fn uuid(w: &str) -> bool {
    let groups: Vec<&str> = w.split('-').collect();
    let sizes = [8, 4, 4, 4, 12];
    groups.len() == 5
        && groups
            .iter()
            .zip(sizes)
            .all(|(g, n)| g.len() == n && g.bytes().all(|b| b.is_ascii_hexdigit()))
}

/// Letters, digits and `_ - . /`, 1 to 128 of them, not starting with
/// `-`, `.` or `/`, with no empty, `.` or `..` part between slashes.
fn name(w: &str) -> bool {
    let ok = |b: u8| b.is_ascii_alphanumeric() || b"_-./".contains(&b);
    (1..=128).contains(&w.len())
        && w.bytes().all(ok)
        && !w.starts_with(['-', '.', '/'])
        && w.split('/').all(|p| !p.is_empty() && p != "." && p != "..")
}

#[cfg(test)]
#[path = "resumewords_tests.rs"]
mod tests;
