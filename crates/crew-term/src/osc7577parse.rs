//! The strict half of the OSC 7577 check ([`crate::osc7577`]): run only on a
//! body whose `mac` and `time` passed. `None` = reject.
use crate::osc7577::{decode, number, ResumeRecord, Verdict, KNOWN, MAX_ARGV};

/// Parse the signed part (everything before `:mac=`).
pub(crate) fn strict(signed: &str, time: u64, windows: bool) -> Option<Verdict> {
    let mut seen: Vec<(&str, &str)> = Vec::new();
    for pair in signed.split(':') {
        let (k, v) = pair.split_once('=')?;
        let key_ok = !k.is_empty() && k.bytes().all(|b| b.is_ascii_lowercase());
        let val_ok = v
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_.,+/=-".contains(&b));
        if !key_ok || !val_ok || k == "mac" || seen.iter().any(|(s, _)| *s == k) {
            return None;
        }
        seen.push((k, v));
    }
    let get = |k: &str| seen.iter().find(|(s, _)| *s == k).map(|(_, v)| *v);
    let pid = number(get("pid")?)?;
    if let Some(need) = get("need") {
        if !need.split(',').all(|n| KNOWN.contains(&n)) {
            return None;
        }
    }
    match (get("argv"), get("clear")) {
        (None, Some("1")) => Some(Verdict::Clear { pid, time }),
        (Some(argv), None) => {
            let argv = elements(argv, windows)?;
            let cwd = match get("cwd") {
                Some(c) => Some(decode(c).filter(|p| absolute(p, windows))?),
                None => None,
            };
            Some(Verdict::Set(ResumeRecord {
                pid,
                time,
                argv,
                cwd,
            }))
        }
        _ => None,
    }
}

/// The argv elements: at most [`MAX_ARGV`], the first a bare command name
/// or an absolute path; later ones may be empty.
fn elements(argv: &str, windows: bool) -> Option<Vec<String>> {
    let parts: Vec<&str> = argv.split(',').collect();
    if parts.len() > MAX_ARGV {
        return None;
    }
    let out = parts.into_iter().map(decode).collect::<Option<Vec<_>>>()?;
    let program = out.first()?;
    (bare(program, windows) || absolute(program, windows)).then_some(out)
}

/// A drive letter and colon, as in `C:`.
fn drive(p: &str) -> bool {
    let b = p.as_bytes();
    b.len() >= 2 && b[0].is_ascii_alphabetic() && b[1] == b':'
}

/// An absolute path: `/…` on unix; on Windows `C:\…`, `C:/…` or `\\server\…`
/// (`\x`, `/x` and `C:x` are relative to a current drive or folder).
pub(crate) fn absolute(p: &str, windows: bool) -> bool {
    if !windows {
        return p.starts_with('/');
    }
    let b = p.as_bytes();
    (drive(p) && matches!(b.get(2), Some(b'\\' | b'/'))) || p.starts_with(r"\\")
}

/// A bare command name: no `/`, no `\`, no drive letter, not an option, and
/// not `.` or `..` (folders, not commands).
pub(crate) fn bare(p: &str, windows: bool) -> bool {
    let path = p.contains('/') || (windows && (p.contains('\\') || drive(p)));
    let odd = p.is_empty() || p.starts_with('-') || p == "." || p == "..";
    !path && !odd
}
