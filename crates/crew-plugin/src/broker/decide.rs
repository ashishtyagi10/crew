//! The decisions note: exact constraints and choices a task must keep, held
//! outside compaction (`compact`). Its summary is model-written and lossy, so
//! "use parking_lot, not std Mutex" or "the API returns cents" can come back
//! paraphrased or gone, and a later hop redoes or contradicts it. A line the
//! agent files with `sys:decide` instead rides every hop's prompt verbatim.
//!
//! The note is hard-capped ([`MAX`] lines of [`WIDTH`] chars): it rides every
//! hop, so it must not become the thing that crowds the task out. At the cap
//! the OLDEST line goes: the newest decision is the one just settled, and the
//! agent is told which one went so it can re-file it if it still matters.
use std::sync::{Arc, Mutex, MutexGuard};

#[path = "decidelog.rs"]
pub(super) mod log;
#[path = "decidetool.rs"]
pub(crate) mod tool;

/// Decisions held at once.
pub(crate) const MAX: usize = 12;
/// Chars one decision may take.
pub(crate) const WIDTH: usize = 160;

#[derive(Default)]
struct Inner {
    items: Vec<String>,
    /// `◆ decided:` rows not yet shown: smith says them under the reply of
    /// the hop that filed them (`take_rows`, `Usage::decided`), like `? unsure:`.
    rows: Vec<String>,
    /// Where each change is written for `/resume` (`decidelog`); `None` keeps
    /// it off disk, as tests and a forked pane (which only reads) need.
    dir: Option<std::path::PathBuf>,
}

/// One session's decisions, shared by every surface built from it so each hop
/// of a relay, and the next task, sees the same note.
#[derive(Default)]
pub(crate) struct Decisions(Mutex<Inner>);

/// One line, control characters out: a newline becomes a space (so a pasted
/// paragraph stays one entry), every other control char is dropped, runs of
/// blanks collapse, and the rest is clipped to [`WIDTH`] chars ending in `…`.
pub(crate) fn clean(text: &str) -> String {
    let flat: String = text
        .chars()
        .map(|c| if c.is_whitespace() { ' ' } else { c })
        .filter(|c| !c.is_control())
        .collect();
    let line = flat.split_whitespace().collect::<Vec<_>>().join(" ");
    match line.chars().count() > WIDTH {
        true => line.chars().take(WIDTH - 1).chain(['…']).collect(),
        false => line,
    }
}

impl Decisions {
    /// A note that saves itself under `base` and, in a fork, starts from what
    /// the pane it was forked from holds (it never writes: that file is the
    /// parent's, as `sessionlog::append` leaves the log alone).
    pub(crate) fn live() -> Arc<Self> {
        match cfg!(test) {
            true => Arc::default(),
            false => Self::at(&super::sessionlog::base_dir(), super::forkseed::is_fork()),
        }
    }

    pub(crate) fn at(base: &std::path::Path, fork: bool) -> Arc<Self> {
        let d = Arc::new(Self::default());
        match fork {
            true => d.lock().items = log::load_live(base),
            false => d.lock().dir = Some(base.to_path_buf()),
        }
        d
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The rows for decisions filed since last asked, as smith's one line
    /// each. They ride the hop's `Usage` rather than going out mid-turn: the
    /// pane reads any message as "a reply landed", and one in the middle of a
    /// turn would settle it early.
    pub(crate) fn take_rows(&self) -> String {
        std::mem::take(&mut self.lock().rows).join("\n")
    }

    /// File one decision; the reply tells the agent what happened.
    pub(crate) fn add(&self, text: &str) -> Result<String, String> {
        let line = clean(text);
        if line.is_empty() {
            return Err("sys:decide needs \"text\": one decision, on one line".into());
        }
        let mut g = self.lock();
        if g.items.contains(&line) {
            return Ok(format!("already noted ({})", count(g.items.len())));
        }
        let gone = (g.items.len() >= MAX).then(|| g.items.remove(0));
        g.items.push(line.clone());
        save(&g);
        g.rows.push(format!("◆ decided: {line}"));
        let n = count(g.items.len());
        Ok(match gone {
            Some(old) => format!("noted ({n}; the cap is {MAX}, so the oldest went: {old})"),
            None => format!("noted ({n})"),
        })
    }

    /// Retire decision `n` (1-based, as the block numbers them).
    pub(crate) fn retire(&self, n: usize) -> Result<String, String> {
        let mut g = self.lock();
        match n.checked_sub(1).filter(|i| *i < g.items.len()) {
            Some(i) => {
                let old = g.items.remove(i);
                save(&g);
                Ok(format!("dropped {n}: {old} ({})", count(g.items.len())))
            }
            None => Err(format!(
                "no decision {n} \u{2014} there are {}",
                g.items.len()
            )),
        }
    }

    /// The note as a prompt block, or `""` when empty.
    pub(crate) fn block(&self) -> String {
        let g = self.lock();
        match g.items.is_empty() {
            true => String::new(),
            false => g
                .items
                .iter()
                .enumerate()
                .fold(String::from("Decisions (kept verbatim):"), |a, (i, d)| {
                    format!("{a}\n{}. {d}", i + 1)
                }),
        }
    }

    /// Entries a past session kept, ahead of any filed since (`/resume`),
    /// re-cleaned and capped like a fresh one.
    pub(crate) fn restore(&self, old: Vec<String>) {
        let mut g = self.lock();
        let mut all: Vec<String> = Vec::new();
        for d in old.iter().map(|d| clean(d)).chain(g.items.clone()) {
            if !d.is_empty() && !all.contains(&d) {
                all.push(d);
            }
        }
        all.drain(..all.len().saturating_sub(MAX));
        g.items = all;
        save(&g);
    }

    #[cfg(test)]
    pub(crate) fn items(&self) -> Vec<String> {
        self.lock().items.clone()
    }
}

fn count(n: usize) -> String {
    format!("{n} decision{}", if n == 1 { "" } else { "s" })
}

fn save(g: &Inner) {
    if let Some(dir) = &g.dir {
        log::save_live(dir, &g.items);
    }
}

/// The rows `d` owes the pane, for the hop's `Usage`; none without a note.
pub(crate) fn rows(d: Option<&Decisions>) -> String {
    d.map(Decisions::take_rows).unwrap_or_default()
}

/// `tail` with the note ahead of it: the compact block (`Compactor::tail`)
/// is model-written and clipped, so the note is joined AFTER it has run and
/// can never be folded into it.
pub(crate) fn with_block(d: Option<&Decisions>, tail: String) -> String {
    match d.map(Decisions::block).filter(|b| !b.is_empty()) {
        Some(b) if tail.is_empty() => b,
        Some(b) => format!("{b}\n\n{tail}"),
        None => tail,
    }
}

#[cfg(test)]
#[path = "decideprompt_tests.rs"]
mod prompt_tests;
#[cfg(test)]
#[path = "decide_tests.rs"]
mod tests;
