//! Writing one OSC 7577 report: the other half of [`crate::osc7577`], for
//! `crew hook` (resume plan B3) and anything else in crew that signs one.
//!
//! The report is read back through the same check a pane runs before it is
//! handed out, so a body crew would ignore or reject is an `Err` here, never
//! a report that silently does nothing.
use base64::Engine as _;

use crate::osc7577::{check, mac, ResumeRecord, Verdict};

const HEAD: &str = "\x1b]7577;";
const ST: &str = "\x1b\\";

/// What a report asks for.
#[derive(Clone, Copy, Debug)]
pub enum Resume<'a> {
    /// Start `argv` again after a restart, in `cwd` when given.
    Set {
        argv: &'a [String],
        cwd: Option<&'a str>,
    },
    /// Forget the owner's record: the program ended on purpose.
    Clear,
}

/// The whole sequence (`ESC ] 7577 ; … ESC \`) for owner `pid` at `time`
/// (seconds since the epoch), signed with the pane's `token`. `Err` says why
/// a pane holding that token would not take it as asked.
pub fn resume_report(token: &str, pid: u32, time: u64, what: Resume) -> Result<String, String> {
    let b64 = base64::engine::general_purpose::STANDARD;
    let mut signed = format!("pid={pid}:time={time}");
    let want = match what {
        Resume::Set { argv, cwd } => {
            let elements: Vec<String> = argv.iter().map(|a| b64.encode(a)).collect();
            signed.push_str(":argv=");
            signed.push_str(&elements.join(","));
            if let Some(c) = cwd {
                signed.push_str(":cwd=");
                signed.push_str(&b64.encode(c));
            }
            Verdict::Set(ResumeRecord {
                pid,
                time,
                argv: argv.to_vec(),
                cwd: cwd.map(str::to_string),
            })
        }
        Resume::Clear => {
            signed.push_str(":clear=1");
            Verdict::Clear { pid, time }
        }
    };
    let body = format!("{signed}:mac={}", mac(signed.as_bytes(), token));
    match check(body.as_bytes(), token, time, |_| None, cfg!(windows)) {
        got if got == want => Ok(format!("{HEAD}{body}{ST}")),
        Verdict::Ignore => Err("a pane would ignore it (no token or a bad time)".into()),
        _ => Err("a pane would reject it (a bad pid, argv or cwd)".into()),
    }
}

#[cfg(test)]
#[path = "osc7577enc_tests.rs"]
mod tests;
