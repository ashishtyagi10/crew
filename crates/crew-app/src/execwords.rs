//! The words `crew exec` reads and writes: which of smith's lines say a task went wrong, and how
//! much of a reply stderr gets.

/// Smith's end-of-task words for a failure or a stop (`broker::stdio`, `receipt::headline`).
pub(crate) fn ended_badly(text: &str) -> bool {
    let head = first_line(text);
    head.starts_with('\u{2717}')
        || head.strip_prefix("task #").is_some_and(|r| {
            let r = r.trim_start_matches(|c: char| c.is_ascii_digit());
            r.starts_with(" failed \u{b7}") || r.starts_with(" stopped \u{b7}")
        })
}

/// A reply as stderr names it: its first line, or all of a cut one, whose reason is its LAST line.
pub(crate) fn said(text: &str) -> &str {
    match crew_plugin::cut_short(text) {
        true => text,
        false => first_line(text),
    }
}

pub(crate) fn first_line(s: &str) -> &str {
    s.lines().next().unwrap_or("")
}

pub(crate) fn clip(s: &str, max: usize) -> String {
    let one = s.replace('\n', " ");
    match one.char_indices().nth(max) {
        Some((i, _)) => format!("{}\u{2026}", &one[..i]),
        None => one,
    }
}
