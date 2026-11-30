//! What agent smith brings to a run, said once. The routing line says the
//! SHAPE; until this file nothing said what the run was starting WITH — that
//! two earlier turns ride in front of the task, that a saved note stands over
//! it, that a playbook was chosen, that forty tools are on the table, that the
//! tree it may touch already differs from HEAD. Each of those changes what the
//! model sees, and each was invisible until the run did something surprising.
//! So one quiet line after the routing line — `context: 2 earlier turns ·
//! recalled 2 turns from 3w ago · a note · skill code-review · 41 tools ·
//! tree dirty (3 files)` — only the parts that are non-empty, and NOTHING
//! when all are: a fresh session on a clean tree with a small tool surface
//! says nothing.
//!
//! This file REPORTS; it decides nothing. Every fact is read from where the
//! run itself reads it: the thread, the recall graph (the same query the arm
//! makes, so the line cannot claim a memory the run does not carry), the
//! memory files, the skill decider (the
//! same pick the arm will make on the same text, so its memo answers and the
//! model is asked once), the tool catalog against `toolpick::BUDGET`, and the
//! router's `World`.
use crate::broker::session::Session;

use super::world::World;
use super::Shape;

/// The facts, counted. A zero or an empty list is a part not said.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct ContextLine {
    /// Turns the thread carries in front of the task.
    pub(crate) turns: usize,
    /// Non-blank lines of standing memory (user file + project file).
    pub(crate) notes: usize,
    /// Whether plan-first is on for this session (`planfirst`): the run is
    /// a draft whatever the task says, which is the most important thing the
    /// line can tell you about what is ABOUT to happen.
    pub(crate) plan_first: bool,
    /// The repo's own instruction files, by name (`AGENTS.md`), carried in
    /// front of every task. Named rather than counted: which file a rule
    /// came from is the thing you need to know to change it.
    pub(crate) instructions: Vec<String>,
    /// The playbooks the arm will frame, by name.
    pub(crate) skills: Vec<String>,
    /// Tools on the table — said only past the choosing budget, where the
    /// model picks a subset (the `tools: chose …` line follows later).
    pub(crate) tools: usize,
    /// Paths that differ from HEAD.
    pub(crate) dirty: usize,
    /// What the recall graph put in front of this task: how many earlier
    /// turns, and how long ago the oldest of them was. `None` when the graph
    /// recalled nothing, which is also what a task on a cold project gets.
    ///
    /// Said out loud because memory that arrives silently is memory you
    /// cannot check: the run is carrying a paragraph from a session the user
    /// may not remember having, and the line is how they find out which one.
    pub(crate) recalled: Option<(usize, u64)>,
    /// The people, repos and issues that recall named (`Known:`), so the
    /// user sees WHO and WHAT the memory was about, not just how much.
    pub(crate) knows: Vec<String>,
}

impl ContextLine {
    /// The line for this session and world, or `None` when there is nothing
    /// to say. `skills` is the arm's pick, decided by [`skills_for`].
    pub(crate) fn gather(
        task: &str,
        session: &Session,
        world: &World,
        skills: &[String],
    ) -> Option<String> {
        Self::read(task, session, world, skills).line()
    }

    fn read(task: &str, session: &Session, world: &World, skills: &[String]) -> Self {
        // The same question the arm will ask, on the same text and the same
        // skip list, so the line cannot claim a recall the run does not get.
        let skip = crate::broker::thread::lock(&session.thread).asks();
        let r = crate::broker::recall::lock(&session.recall).recalled(task, &skip);
        let knows = r.as_ref().map(|r| r.knows.clone()).unwrap_or_default();
        ContextLine {
            recalled: r.map(|r| (r.turns, r.oldest_ms)),
            knows,
            plan_first: crate::broker::planfirst::on(session),
            instructions: crate::broker::agentsmd::block()
                .map(|(_, n)| n)
                .unwrap_or_default(),
            turns: crate::broker::thread::lock(&session.thread).len(),
            notes: crate::broker::memory::load()
                .map_or(0, |m| m.lines().filter(|l| !l.trim().is_empty()).count()),
            skills: skills.to_vec(),
            tools: session.tools().map_or(0, |t| t.specs().len()),
            dirty: world.dirty.unwrap_or(0),
        }
    }

    /// `context: <parts joined by · >`, or `None` when every part is empty.
    pub(crate) fn line(&self) -> Option<String> {
        let mut parts: Vec<String> = Vec::new();
        if self.turns > 0 {
            parts.push(format!(
                "{} earlier {}",
                self.turns,
                plural(self.turns, "turn")
            ));
        }
        if let Some((n, oldest_ms)) = self.recalled.filter(|(n, _)| *n > 0) {
            parts.push(format!(
                "recalled {n} {} from {}",
                plural(n, "turn"),
                crate::broker::recall::ago_now(oldest_ms)
            ));
            if !self.knows.is_empty() {
                parts.push(format!("knows {}", self.knows.join(", ")));
            }
        }
        if self.plan_first {
            parts.push("plan first".into());
        }
        if !self.instructions.is_empty() {
            parts.push(self.instructions.join(", "));
        }
        match self.notes {
            0 => {}
            1 => parts.push("a note".into()),
            n => parts.push(format!("{n} notes")),
        }
        if !self.skills.is_empty() {
            parts.push(format!(
                "{} {}",
                plural(self.skills.len(), "skill"),
                self.skills.join(", ")
            ));
        }
        if self.tools > crate::broker::toolpick::BUDGET {
            parts.push(format!("{} tools", self.tools));
        }
        if self.dirty > 0 {
            parts.push(format!(
                "tree dirty ({} {})",
                self.dirty,
                plural(self.dirty, "file")
            ));
        }
        if parts.is_empty() {
            return None;
        }
        Some(format!("context: {}", parts.join(" \u{b7} ")))
    }
}

/// `turn`/`turns` — the ending the count wants.
fn plural(n: usize, one: &str) -> String {
    format!("{one}{}", if n == 1 { "" } else { "s" })
}

/// The playbooks `shape`'s arm will frame for `task`, decided now so the
/// line can name them. It is the arm's own pick on the arm's own text — the
/// swarm, the relay and every loop or goal round all choose on the user's
/// request, however the body is wrapped — so the decider's memo (seeded by
/// the routing call when it chose) hands the arm the answer and the model is
/// asked at most once. The fan and the plan frame no skills; the git shapes
/// carry no task.
pub(crate) fn skills_for(shape: Shape, task: &str) -> Vec<String> {
    if !matches!(
        shape,
        Shape::Swarm | Shape::Loop | Shape::Goal | Shape::Reply
    ) {
        return Vec::new();
    }
    let skills = crate::broker::skills::load();
    crate::broker::skillchoice::decider()
        .pick(task, &skills)
        .skills
        .iter()
        .map(|s| s.name.clone())
        .collect()
}

/// What the run `shape` is about to start brings — the context line's words
/// without its `context: ` head, for the routing line to carry — or `None`
/// when it brings nothing worth a word.
pub(crate) fn words(shape: Shape, task: &str, session: &Session, world: &World) -> Option<String> {
    let skills = skills_for(shape, task);
    let line = ContextLine::gather(task, session, world, &skills)?;
    Some(line.strip_prefix("context: ").unwrap_or(&line).to_string())
}
