//! A small line diff for `crew skill setup --dry-run`: what would change in a
//! file, as `-`/`+` lines with two lines of context around each change.

/// Lines of unchanged text shown around a change.
const CONTEXT: usize = 2;

/// `old` to `new` as diff lines, each ending in a newline; empty when the
/// texts are the same. Settings files are small, so a plain longest common
/// subsequence table is fine.
pub(crate) fn diff(old: &str, new: &str) -> String {
    let a: Vec<&str> = old.lines().collect();
    let b: Vec<&str> = new.lines().collect();
    // lcs[i][j]: common lines of a[i..] and b[j..].
    let mut lcs = vec![vec![0usize; b.len() + 1]; a.len() + 1];
    for i in (0..a.len()).rev() {
        for j in (0..b.len()).rev() {
            lcs[i][j] = match a[i] == b[j] {
                true => lcs[i + 1][j + 1] + 1,
                false => lcs[i + 1][j].max(lcs[i][j + 1]),
            };
        }
    }
    let mut ops: Vec<(char, &str)> = Vec::new();
    let (mut i, mut j) = (0, 0);
    while i < a.len() || j < b.len() {
        if i < a.len() && j < b.len() && a[i] == b[j] {
            ops.push((' ', a[i]));
            i += 1;
            j += 1;
        } else if i < a.len() && (j == b.len() || lcs[i + 1][j] >= lcs[i][j + 1]) {
            ops.push(('-', a[i]));
            i += 1;
        } else {
            ops.push(('+', b[j]));
            j += 1;
        }
    }
    let near = |k: usize| {
        let lo = k.saturating_sub(CONTEXT);
        let hi = (k + CONTEXT + 1).min(ops.len());
        ops[lo..hi].iter().any(|(c, _)| *c != ' ')
    };
    let mut out = String::new();
    let mut gap = false;
    for (k, (c, line)) in ops.iter().enumerate() {
        if near(k) {
            if gap && !out.is_empty() {
                out.push_str("...\n");
            }
            gap = false;
            out.push_str(&format!("{c}{line}\n"));
        } else {
            gap = true;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::diff;

    #[test]
    fn same_text_is_no_diff_and_a_change_shows_with_context() {
        assert_eq!(diff("a\nb\n", "a\nb\n"), "");
        let old = "1\n2\n3\n4\n5\n6\n7\n8\n";
        let new = "1\n2\n3\n4\nX\n5\n6\n7\n8\n";
        assert_eq!(diff(old, new), " 3\n 4\n+X\n 5\n 6\n");
        assert_eq!(diff("a\nb\nc\n", "a\nc\n"), " a\n-b\n c\n");
    }

    #[test]
    fn far_apart_changes_are_split_by_dots() {
        let old = "a\n1\n2\n3\n4\n5\n6\nz\n";
        let new = "A\n1\n2\n3\n4\n5\n6\nZ\n";
        assert_eq!(diff(old, new), "-a\n+A\n 1\n 2\n...\n 5\n 6\n-z\n+Z\n");
    }
}
