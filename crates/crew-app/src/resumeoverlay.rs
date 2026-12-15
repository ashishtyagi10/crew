//! A config table laid over a built-in trust rule (resume plan A5), and
//! a hand-written table read as a rule. Split from `resumecompile`.
use std::collections::BTreeMap;

use crate::resumeconf::{FlagEntry, RuleEntry, Values};

/// `v` as a rule table, or a warning that it is not one.
pub(crate) fn parsed(name: &str, v: &toml::Value, warn: &mut Vec<String>) -> Option<RuleEntry> {
    match v.clone().try_into::<RuleEntry>() {
        Ok(e) => Some(e),
        Err(err) => {
            let why = err
                .to_string()
                .lines()
                .next()
                .unwrap_or_default()
                .to_string();
            warn.push(format!("resume.trust.{name}: not a rule table: {why}"));
            None
        }
    }
}

/// `base` with each part `mine` sets replaced, flag by flag. A flag given
/// only an action (`"drop"`) keeps the value count it had, as in Rex.
pub(crate) fn laid_over(base: &RuleEntry, mine: &RuleEntry) -> RuleEntry {
    let mut e = base.clone();
    if mine.dir.is_some() {
        e.dir.clone_from(&mine.dir);
    }
    if mine.except.is_some() {
        e.except.clone_from(&mine.except);
    }
    if let Some(changes) = &mine.flags {
        let flags = e.flags.get_or_insert_with(BTreeMap::new);
        for (k, v) in changes {
            let had = flags.get(k).and_then(values_of).cloned();
            let action = match v {
                FlagEntry::Action(a) => Some(a.clone()),
                FlagEntry::Off(false) => Some("refuse".to_string()),
                _ => None,
            };
            let e = match (action, had) {
                (Some(action), Some(values)) => FlagEntry::Full {
                    action,
                    values: Some(values),
                },
                _ => v.clone(),
            };
            flags.insert(k.clone(), e);
        }
    }
    e
}

fn values_of(e: &FlagEntry) -> Option<&Values> {
    match e {
        FlagEntry::Full { values, .. } => values.as_ref(),
        _ => None,
    }
}
