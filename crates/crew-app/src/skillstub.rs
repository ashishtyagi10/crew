//! The skill file `crew skill setup` writes: a stub that tells the agent to
//! run `crew skill show`, so the guide itself ships in the binary and a crew
//! update changes it without running setup again. A marker line says crew
//! wrote it; a `crew-panes` skill without one is someone else's.

/// The skill's folder name: not `crew`, which would clash with this repo's
/// `.claude/commands/crew.md` and the user's own `crew` loop skill.
pub(crate) const NAME: &str = "crew-panes";

/// The line that marks the file as crew's.
const MARKER: &str = "<!-- written by `crew skill setup`; `crew skill remove` deletes it -->";

/// SKILL.md as this crew writes it.
pub(crate) fn text() -> String {
    format!(
        "---\n\
         name: {NAME}\n\
         description: Use inside crew, the terminal ($CREW_PANE is set), to open a pane beside you, \
         run tests or a server in it, read another pane's screen, or report your status to the user.\n\
         ---\n\
         {MARKER}\n\
         \n\
         Run `crew skill show` and follow the guide it prints.\n"
    )
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum StubState {
    /// Exactly what this crew writes.
    Current,
    /// Crew's marker, other text: an older crew wrote it.
    Outdated,
    /// No skill folder, or an empty one.
    Missing,
    /// A folder or file crew didn't write: left alone unless `--force`.
    Foreign,
}

/// The skill's state from what its folder holds: `skill_md` is SKILL.md's
/// text if it exists, `other_files` whether the folder holds anything else.
pub(crate) fn state(skill_md: Option<&str>, other_files: bool) -> StubState {
    match skill_md {
        Some(t) if t == text() => StubState::Current,
        Some(t) if t.lines().any(|l| l == MARKER) => StubState::Outdated,
        Some(_) => StubState::Foreign,
        None if other_files => StubState::Foreign,
        None => StubState::Missing,
    }
}
