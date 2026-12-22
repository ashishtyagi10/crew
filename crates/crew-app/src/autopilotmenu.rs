//! The last word on a decision before it is typed: what the keys or line
//! would actually choose on the screen as it is now.
//!
//! A model asked to approve one command can still answer with keys that walk
//! a menu (`down enter`), a line whose Enter confirms the highlighted option,
//! or Shift+Tab, which switches the agent into auto-accept. So at a
//! permission dialog the only answers taken are the plain "Yes" and a
//! refusal; at a plain question nothing may pick an option that grants more
//! than the request; and at the end of a turn no menu may be open for a
//! typed line's Enter to answer.
use crate::autopilotask::Ask;
use crate::autopilotgrammar::Decision;

/// Words on a menu option that grant more than the one request asked.
const GRANTS: &[&str] = &[
    "always",
    "don't ask",
    "do not ask",
    "for this session",
    "for the session",
    "allow all",
    "auto-accept",
    "auto-approve",
    "auto mode",
    "accept edits",
    "switch to",
    "trust",
    "bypass",
];

/// One numbered option of a menu: whether the selector sits on it, and its
/// text, lowercased, number included (`1. yes, proceed (y)`).
struct Opt {
    selected: bool,
    text: String,
}

/// The menu at the bottom of the screen: from the last `1.` down, so a
/// numbered list the agent wrote above it is never taken for its options.
/// The rows under an option (a wrapped end, a description) are its own: what
/// it grants may be said there.
fn options(rows: &[String]) -> Vec<Opt> {
    let mut opts: Vec<Opt> = Vec::new();
    let mut ended = true;
    for r in rows {
        let r = r.trim().replace('\u{2019}', "'").to_lowercase();
        if let Some(o) = option(&r) {
            if o.text.starts_with("1. ") {
                opts.clear();
            }
            opts.push(o);
            ended = false;
        } else if r.is_empty() {
            ended = true;
        } else if let (false, Some(o)) = (ended, opts.last_mut()) {
            o.text = format!("{} {r}", o.text);
        }
    }
    opts
}

fn option(r: &str) -> Option<Opt> {
    let marked = r.strip_prefix('❯').or_else(|| r.strip_prefix('›'));
    let text = marked.unwrap_or(r).trim();
    let (num, _) = text.split_once(". ")?;
    (!num.is_empty() && num.chars().all(|c| c.is_ascii_digit())).then(|| Opt {
        selected: marked.is_some(),
        text: text.to_string(),
    })
}

/// The option `key` would choose: a digit picks by number, `enter` the
/// selected one, one letter the option that names it as its shortcut.
fn picked<'a>(opts: &'a [Opt], key: &str) -> Option<&'a Opt> {
    match key {
        "enter" | "return" => opts.iter().find(|o| o.selected),
        k if k.chars().all(|c| c.is_ascii_digit()) => {
            opts.iter().find(|o| o.text.starts_with(&format!("{k}.")))
        }
        k if k.chars().count() == 1 => opts.iter().find(|o| o.text.ends_with(&format!("({k})"))),
        _ => None,
    }
}

fn grants(o: &Opt) -> bool {
    GRANTS.iter().any(|g| o.text.contains(g))
}

/// The plain yes, word for word: Claude Code's "Yes", Codex's "Yes, proceed
/// (y)". A list of the ways a yes can grant more is never complete ("Yes,
/// and switch to auto mode" was missed), so anything after it is refused.
fn plain_yes(o: &Opt) -> bool {
    let said = o.text.split_once(". ").map(|(_, t)| t);
    matches!(said, Some("yes" | "yes, proceed (y)"))
}

/// Whether `d` may be typed on `rows`. `ask` is what the dialog asks; `None`
/// is the end of a turn. `Err` says why not, for the hand-off.
pub(crate) fn vet(rows: &[String], ask: Option<&Ask>, d: &Decision) -> Result<(), String> {
    let opts = options(rows);
    let key = |k: &str| picked(&opts, k);
    match (ask, d) {
        (_, Decision::Done(_) | Decision::Human(_)) => Ok(()),
        (None, Decision::Keys(_)) => Err("keys at an idle prompt".into()),
        // A list the agent wrote is no menu: a menu has its selector on it.
        (None, Decision::Say(_)) if opts.iter().any(|o| o.selected) => {
            Err("a menu is open, and the line's Enter would answer it".into())
        }
        (None, Decision::Say(_)) => Ok(()),
        (Some(_), Decision::Keys(k)) if k.len() != 1 => Err("more than one key".into()),
        (Some(_), Decision::Keys(k)) if ["shift+tab", "tab"].contains(&k[0].as_str()) => {
            Err("Tab would change or amend the request".into())
        }
        (Some(Ask::Question), Decision::Keys(k)) => match key(&k[0]) {
            Some(o) if grants(o) => {
                Err(format!("\u{201c}{}\u{201d} grants more than asked", o.text))
            }
            _ => Ok(()),
        },
        (Some(Ask::Question), Decision::Say(text)) => {
            let typed = key(text.trim()).or_else(|| key("enter"));
            match typed {
                Some(o) if grants(o) => {
                    Err(format!("\u{201c}{}\u{201d} grants more than asked", o.text))
                }
                _ => Ok(()),
            }
        }
        // A permission: the plain yes, or a refusal, and nothing else.
        (Some(_), Decision::Keys(k)) if k[0] == "esc" => Ok(()),
        (Some(_), Decision::Keys(k)) => match key(&k[0]) {
            Some(o) if plain_yes(o) => Ok(()),
            Some(o) => Err(format!("\u{201c}{}\u{201d} is not the plain yes", o.text)),
            None => Err(format!("`{}` picks no option crew can read", k[0])),
        },
        (Some(_), Decision::Say(_)) => {
            Err("a permission is answered with a key, not a line".into())
        }
    }
}

#[cfg(test)]
#[path = "autopilotmenu_tests.rs"]
mod tests;
