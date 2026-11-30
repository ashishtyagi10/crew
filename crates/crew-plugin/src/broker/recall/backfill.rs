//! Entities for turns recorded before crew read them.
//!
//! Typed entities (`entities`) are read from a turn as it is recorded, so a
//! project's memory from before that existed has topics and files but no
//! people, repos or issues — and would show no `Known:` line until weeks of
//! new turns built them up. Once, when a graph with turns opens holding no
//! entity at all, every stored turn is read the same model-free way. A
//! project that truly names none pays one pass over its turns per broker
//! start and writes nothing.
use super::ingest::Writer;
use super::node::Kind;
use super::Recall;

impl Recall {
    pub(crate) fn backfilled(mut self) -> Self {
        let typed = [Kind::Person, Kind::Repo, Kind::Issue];
        if !self.on || typed.iter().any(|k| self.g.count(*k) > 0) {
            return self;
        }
        let turns: Vec<_> = self
            .g
            .nodes()
            .filter(|(_, n)| n.kind == Kind::Turn)
            .map(|(id, n)| (id, n.text.clone(), n.last_ms))
            .collect();
        let mut w = Writer::default();
        for (id, text, ms) in turns {
            // Both sides, as a live record reads them (a `#12` opening either
            // counts); the answer was kept clipped, so its tail is not read.
            let (asked, answered) = text.split_once("\ncrew answered: ").unwrap_or((&text, ""));
            let asked = asked.strip_prefix("you asked: ").unwrap_or(asked);
            // Stamped with the turn's own time, so old work does not read as new.
            self.record_entities(&mut w, id, ms, [asked, answered]);
        }
        w.flush(&mut self);
        self
    }
}

#[cfg(test)]
#[path = "backfill_tests.rs"]
mod tests;
