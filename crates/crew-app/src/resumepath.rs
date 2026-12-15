//! Paths and program names as the trust rules compare them (resume plan
//! A5). The host is a parameter, so the Windows rules are tested on a Mac.
//! Paths are compared as text, by whole components: `/a/bc` is not inside
//! `/a/b`, and a path with `.` or `..` in it is inside nothing.

/// What the comparisons need to know about the machine.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Host {
    /// The home folder `~` stands for.
    pub home: Option<String>,
    /// Windows paths and names: `\` is `/`, case is ignored, and `.exe`
    /// is not part of a program's name.
    pub windows: bool,
}

impl Host {
    pub(crate) fn here() -> Host {
        Host {
            home: dirs::home_dir().map(|h| h.to_string_lossy().into_owned()),
            windows: cfg!(windows),
        }
    }

    /// `dir` with a leading `~` replaced by home; `None` unless the
    /// result is absolute.
    pub(crate) fn expand(&self, dir: &str) -> Option<String> {
        let rest = dir.strip_prefix('~');
        let full = match rest {
            Some(r) if r.is_empty() || r.starts_with(['/', '\\']) => {
                format!("{}{r}", self.home.as_deref()?)
            }
            Some(_) => return None,
            None => dir.to_string(),
        };
        self.absolute(&full).then_some(full)
    }

    pub(crate) fn absolute(&self, p: &str) -> bool {
        if !self.windows {
            return p.starts_with('/');
        }
        let b = p.as_bytes();
        let drive = b.len() >= 3 && b[0].is_ascii_alphabetic() && b[1] == b':';
        (drive && matches!(b[2], b'/' | b'\\')) || p.starts_with("\\\\") || p.starts_with("//")
    }

    /// Whether `path` is `dir` or below it; only below when `strict`.
    pub(crate) fn inside(&self, path: &str, dir: &str, strict: bool) -> bool {
        if !self.absolute(path) || !self.absolute(dir) {
            return false;
        }
        let (p, d) = (self.parts(path), self.parts(dir));
        let odd = |s: &String| s == "." || s == "..";
        if p.iter().any(odd) || d.iter().any(odd) {
            return false;
        }
        p.len() >= d.len() + usize::from(strict) && p.starts_with(&d)
    }

    fn parts(&self, p: &str) -> Vec<String> {
        let seps: &[char] = if self.windows { &['/', '\\'] } else { &['/'] };
        p.split(seps)
            .filter(|s| !s.is_empty())
            .map(|s| self.fold(s))
            .collect()
    }

    fn fold(&self, s: &str) -> String {
        if self.windows {
            s.to_ascii_lowercase()
        } else {
            s.to_string()
        }
    }

    /// The program name in `word`: its last path component, and on
    /// Windows in lower case without an `.exe`-like ending.
    pub(crate) fn base(&self, word: &str) -> String {
        let seps: &[char] = if self.windows { &['/', '\\'] } else { &['/'] };
        let last = word.rsplit(seps).next().unwrap_or(word);
        let name = self.fold(last);
        if !self.windows {
            return name;
        }
        for ext in [".exe", ".cmd", ".bat", ".com"] {
            if let Some(stem) = name.strip_suffix(ext) {
                return stem.to_string();
            }
        }
        name
    }

    /// Whether `word` names a program by name alone (no folder in it).
    pub(crate) fn bare(&self, word: &str) -> bool {
        let seps: &[char] = if self.windows { &['/', '\\'] } else { &['/'] };
        !word.is_empty() && !word.contains(seps)
    }
}

#[cfg(test)]
#[path = "resumepath_tests.rs"]
mod tests;
