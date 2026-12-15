//! Each pane's resume token: `OSC7577_TOKEN` (docs/plan/resume-and-agent-skill.md,
//! part A; Rex's Program Resume Protocol, rev 0.6).
//!
//! A program proves an OSC 7577 resume report came from inside this pane by
//! signing it with the token only this pane's first process was handed. So:
//! - every pane gets its own, fresh from the OS RNG (128 bits, 22 characters
//!   of base64url);
//! - a token in crew's own environment (crew started from a Rex pane, or from
//!   another crew pane) is never passed on, nor one a caller put in `env`;
//! - it is never printed: [`Token`] has no `Debug` or `Display`.
//!
//! Its presence is the only feature detection: there is no query.
use base64::Engine as _;
use portable_pty::CommandBuilder;

/// The variable a pane's first process reads its token from.
pub(crate) const VAR: &str = "OSC7577_TOKEN";

/// One pane's secret. Deliberately not `Debug`/`Display`/`Clone`.
pub(crate) struct Token(String);

impl Token {
    /// A fresh token, or `None` when the OS RNG fails: then the pane gets no
    /// token at all (resume off for it), never a weaker one.
    pub(crate) fn fresh() -> Option<Self> {
        let mut bytes = [0u8; 16];
        getrandom::getrandom(&mut bytes).ok()?;
        Some(Self(
            base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(bytes),
        ))
    }

    /// The secret itself, for the OSC 7577 `mac` check (A3).
    pub(crate) fn expose(&self) -> &str {
        &self.0
    }
}

/// Hand `cmd` this pane's `token`, dropping any other first. Call it after
/// the caller's `env`, so neither crew's env nor the caller's can win.
pub(crate) fn hand(cmd: &mut CommandBuilder, token: Option<&Token>) {
    cmd.env_remove(VAR);
    if let Some(t) = token {
        cmd.env(VAR, &t.0);
    }
}

#[cfg(test)]
#[path = "ptytoken_tests.rs"]
mod tests;
