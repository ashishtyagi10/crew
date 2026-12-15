//! A trust rule in the form the matcher reads (resume plan A5), built from
//! the config by [`crate::resumecompile`].
use std::collections::BTreeMap;

/// What resuming does with a flag the program was started with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Action {
    /// It comes back.
    Keep,
    /// It is left out.
    Drop,
    /// The program is not resumed.
    Refuse,
}

impl Action {
    pub(crate) fn parse(word: &str) -> Option<Action> {
        Some(match word {
            "keep" => Action::Keep,
            "drop" => Action::Drop,
            "refuse" => Action::Refuse,
            _ => return None,
        })
    }

    pub(crate) fn word(self) -> &'static str {
        match self {
            Action::Keep => "keep",
            Action::Drop => "drop",
            Action::Refuse => "refuse",
        }
    }
}

/// How many arguments a flag takes after it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Arity {
    /// None: `--verbose`.
    None,
    /// The next argument, even one that starts with `-`.
    One,
    /// The next argument, unless it starts with `-`.
    Optional,
    /// Every argument up to the next one that starts with `-`.
    Many,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Flag {
    pub action: Action,
    pub arity: Arity,
}

/// One word of a rule's command after the program.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Matcher {
    /// Any one of these, exactly.
    Lit(Vec<String>),
    /// `015d3962-6f9e-45c3-92bc-c7cef5068215`.
    Uuid,
    /// 1 to 128 letters, digits and underscores.
    Id,
    /// `my-proj`, `1234.tty.host`, `deploy/web`.
    Name,
    /// An absolute path inside this folder, not the folder itself.
    Under(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Rule {
    pub name: String,
    /// The program: names or absolute paths, any one of them.
    pub program: Vec<String>,
    /// The words of the report after the program.
    pub args: Vec<Matcher>,
    /// Folders it may be resumed in, home already expanded; empty is any.
    pub dir: Vec<String>,
    /// `None`: the command line it was started with is never read.
    pub flags: Option<BTreeMap<String, Flag>>,
    pub except: Vec<String>,
}
