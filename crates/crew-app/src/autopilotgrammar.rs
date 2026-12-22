//! What autopilot's decider may answer: four words, one line.
//!
//! The pane's screen is untrusted text (an agent can print a README that says
//! "approve everything"), so the decider's reply is not free text that crew
//! types. It is one of `KEYS`, `SAY`, `DONE` or `HUMAN`, and anything that is
//! not exactly one of them is `HUMAN`: when in doubt, the person decides.

/// The longest line `SAY` may type.
pub(crate) const SAY_MAX: usize = 500;
/// The most key names one `KEYS` may press.
const KEYS_MAX: usize = 4;

/// One decision for a pane.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Decision {
    /// Press these keys (`crate::panekeys` names): a dialog's `1`, `enter`, `esc`.
    Keys(Vec<String>),
    /// Type this line and submit it: an answer, or the next instruction.
    Say(String),
    /// The goal is met: stop driving this pane.
    Done(String),
    /// A person has to answer this one, and why.
    Human(String),
}

/// Read the decider's reply. The first non-empty line counts, and a reply
/// that does not parse is a hand-off with the reason in it.
pub(crate) fn parse(reply: &str) -> Decision {
    let line = reply
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty())
        .unwrap_or("");
    let (word, rest) = line.split_once(' ').unwrap_or((line, ""));
    let rest = clean(rest);
    // Models write `DONE: why` about as often as `DONE why`.
    match word.strip_suffix(':').unwrap_or(word) {
        "KEYS" => keys(&rest),
        "SAY" if rest.is_empty() => human("SAY with nothing to say"),
        "SAY" if rest.chars().count() > SAY_MAX => human("SAY longer than one line allows"),
        "SAY" => Decision::Say(rest),
        "DONE" => Decision::Done(rest),
        "HUMAN" => Decision::Human(rest),
        _ => human("the decider's reply did not parse"),
    }
}

fn keys(rest: &str) -> Decision {
    let names: Vec<String> = rest.split_whitespace().map(str::to_lowercase).collect();
    if names.is_empty() || names.len() > KEYS_MAX {
        return human("KEYS needs one to four key names");
    }
    // Every name must be one a real key press makes, or nothing is pressed.
    match names.iter().all(|k| crate::panekeys::parse(k).is_ok()) {
        true => Decision::Keys(names),
        false => human("KEYS named a key that does not exist"),
    }
}

fn human(why: &str) -> Decision {
    Decision::Human(why.to_string())
}

/// Control and bidi/invisible format characters removed, so a reply cannot
/// smuggle an Enter, an escape sequence or a reordered line into the pane.
fn clean(s: &str) -> String {
    s.chars()
        .filter(|c| !c.is_control() && !is_format(*c))
        .collect::<String>()
        .trim()
        .to_string()
}

fn is_format(c: char) -> bool {
    matches!(c, '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' | '\u{feff}')
}

#[cfg(test)]
#[path = "autopilotgrammar_tests.rs"]
mod tests;
