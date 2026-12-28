//! Whether an optional line a model filled in says there is nothing to say.
//!
//! WHY: a model told to leave a line out often writes it anyway, with "none"
//! in it, and not always bare: `REMEMBER: (none)` came back live (1 of 5
//! routes, 2026-12-28), did not match the word `none`, and was kept as a
//! preference in front of every later task. The readers
//! that keep or show such a line (`CORRECTS:`, `REMEMBER:`, `ruled out:`,
//! `Unsure:`) each had their own list of words; this is the one they share.

/// `clause` holds no more than a word for "nothing", in whatever brackets,
/// quotes, emphasis or dash the model put round it. The WHOLE clause has to
/// be that word: "no emojis" and "none of the tests may use the network" are
/// things a user says.
pub(crate) fn says_nothing(clause: &str) -> bool {
    let bare = clause.trim_matches(|c: char| !c.is_alphanumeric());
    let bare = bare.to_ascii_lowercase();
    matches!(bare.as_str(), "" | "none" | "no" | "n/a" | "nothing")
}

#[cfg(test)]
#[path = "saysnothing_tests.rs"]
mod tests;
