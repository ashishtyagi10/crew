//! Reading the command line a program was started with against a rule's
//! `flags` (resume plan A5): which flags come back, in the order typed.
//! A prompt or other plain argument never comes back, nor does anything
//! after a bare `--`.
use std::collections::BTreeMap;

use crate::resumerule::{Action, Arity, Flag};
use crate::resumetrust::Reason;

/// The kept flags and their values from `args` (the command line after
/// the program), or why the program is not resumed.
pub(crate) fn kept(
    args: &[String],
    flags: &BTreeMap<String, Flag>,
    except: &[String],
) -> Result<Vec<String>, Reason> {
    let mut out = Vec::new();
    let mut plain_seen = false;
    let mut i = 0;
    while i < args.len() {
        let a = &args[i];
        i += 1;
        if a == "--" {
            break;
        }
        if !a.starts_with('-') || a == "-" {
            if !plain_seen && except.contains(a) {
                return Err(Reason::WordExcepted);
            }
            plain_seen = true;
            continue;
        }
        let (name, inline) = match a.split_once('=') {
            Some((n, v)) if a.starts_with("--") => (n, Some(v)),
            _ => (a.as_str(), None),
        };
        let flag = flags.get(name).ok_or(Reason::FlagNotListed)?;
        let mut vals: Vec<&String> = Vec::new();
        let follows = |j: usize| args.get(j).filter(|v| !v.starts_with('-'));
        match (flag.arity, inline) {
            (Arity::None, Some(_)) => return Err(Reason::FlagValue),
            (Arity::None, None) | (Arity::Optional, Some(_)) | (Arity::One, Some(_)) => {}
            (Arity::One, None) => {
                vals.push(args.get(i).ok_or(Reason::FlagValue)?);
                i += 1;
            }
            (Arity::Optional, None) => {
                if let Some(v) = follows(i) {
                    vals.push(v);
                    i += 1;
                }
            }
            (Arity::Many, _) => {
                while let Some(v) = follows(i) {
                    vals.push(v);
                    i += 1;
                }
            }
        }
        match flag.action {
            Action::Refuse => return Err(Reason::FlagNotListed),
            Action::Drop => {}
            Action::Keep => {
                let words = std::iter::once(a).chain(vals);
                if words.clone().any(|w| w.chars().any(char::is_control)) {
                    return Err(Reason::FlagValue);
                }
                out.extend(words.cloned());
            }
        }
    }
    Ok(out)
}

#[cfg(test)]
#[path = "resumeflags_tests.rs"]
mod tests;
