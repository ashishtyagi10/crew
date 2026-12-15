//! The trust rules in force (resume plan A5): crew's built-in ones with
//! the config's changes laid over them, each checked. A rule with a
//! mistake is left out, so a typo trusts less, never more; a mistake in a
//! change to a built-in rule leaves out the whole built-in rule, as in Rex.

use crate::resumeconf::{FlagEntry, ResumeConfig, RuleEntry, Values, Word};
use crate::resumeoverlay::{laid_over, parsed};
use crate::resumepath::Host;
use crate::resumerule::{Action, Arity, Flag, Matcher, Rule};

/// The rules in force, built-in ones first.
pub(crate) fn rules(cfg: &ResumeConfig, host: &Host) -> Vec<Rule> {
    compile_all(cfg, host).0
}

/// The rules in force, and one line for each rule left out.
pub(crate) fn compile_all(cfg: &ResumeConfig, host: &Host) -> (Vec<Rule>, Vec<String>) {
    let mut entries: Vec<(String, RuleEntry)> = Vec::new();
    let shipped = crate::resumeshipped::entries();
    let mut out = Vec::new();
    let mut warn = Vec::new();
    if cfg.defaults {
        for (name, base) in &shipped {
            let e = match cfg.trust.get(*name).map(|v| parsed(name, v, &mut warn)) {
                None => base.clone(),
                Some(None) => continue,
                Some(Some(m)) if m.command.is_some() => m,
                Some(Some(m)) => laid_over(base, &m),
            };
            entries.push((name.to_string(), e));
        }
    }
    for (name, e) in &cfg.trust {
        let built_in = shipped.iter().any(|(n, _)| n == name);
        if built_in && cfg.defaults {
            continue;
        }
        let Some(e) = parsed(name, e, &mut warn) else {
            continue;
        };
        if e.command.is_none() {
            warn.push(format!(
                "resume.trust.{name}: no command, and no built-in rule to change"
            ));
            continue;
        }
        entries.push((name.clone(), e));
    }
    for (name, e) in entries {
        match compile(&name, &e, host) {
            Ok(r) => out.push(r),
            Err(why) => warn.push(format!("resume.trust.{name}: {why}")),
        }
    }
    (out, warn)
}

pub(crate) fn compile(name: &str, e: &RuleEntry, host: &Host) -> Result<Rule, String> {
    if name.is_empty() || name.contains('.') {
        return Err("a rule name cannot be empty or hold a dot".into());
    }
    let words = e.command.as_deref().unwrap_or_default();
    let (first, rest) = words.split_first().ok_or("an empty command")?;
    let program = match first {
        Word::One(p) => vec![p.clone()],
        Word::Any(ps) => ps.clone(),
    };
    if program.is_empty() || program.iter().any(|p| !host.bare(p) && !host.absolute(p)) {
        return Err("the program must be a name or an absolute path".into());
    }
    let args = rest
        .iter()
        .map(|w| matcher(w, host))
        .collect::<Result<_, _>>()?;
    let mut dir = Vec::new();
    for d in e.dir.iter().flat_map(|d| d.words()) {
        dir.push(
            host.expand(&d)
                .ok_or_else(|| format!("dir `{d}` is not absolute"))?,
        );
    }
    let flags = match &e.flags {
        None => None,
        Some(f) => Some(
            f.iter()
                .map(|(k, v)| flag(k, v))
                .collect::<Result<_, _>>()?,
        ),
    };
    let except = e.except.as_ref().map(|x| x.words()).unwrap_or_default();
    if except
        .iter()
        .any(|w| w.is_empty() || w.starts_with('-') || w.contains(' '))
    {
        return Err("an except word is empty, a flag, or holds a space".into());
    }
    if !except.is_empty() && flags.is_none() {
        return Err("a rule with except needs flags".into());
    }
    Ok(Rule {
        name: name.to_string(),
        program,
        args,
        dir,
        flags,
        except,
    })
}

fn matcher(w: &Word, host: &Host) -> Result<Matcher, String> {
    let one = match w {
        Word::Any(ws) if ws.is_empty() || ws.iter().any(|s| s.starts_with('<')) => {
            return Err("a list of words holds a matcher or nothing".into())
        }
        Word::Any(ws) => return Ok(Matcher::Lit(ws.clone())),
        Word::One(s) => s,
    };
    Ok(match one.as_str() {
        "<uuid>" => Matcher::Uuid,
        "<id>" => Matcher::Id,
        "<name>" => Matcher::Name,
        s => match s.strip_prefix("<under:").and_then(|r| r.strip_suffix('>')) {
            Some(d) => Matcher::Under(host.expand(d).ok_or("<under:DIR> needs an absolute DIR")?),
            None if s.starts_with('<') => return Err(format!("unknown matcher `{s}`")),
            None => Matcher::Lit(vec![s.to_string()]),
        },
    })
}

fn flag(name: &str, e: &FlagEntry) -> Result<(String, Flag), String> {
    if !name.starts_with('-') || name.len() < 2 || name == "--" || name.contains('=') {
        return Err(format!("`{name}` is not a flag"));
    }
    let bad =
        || format!("flag `{name}`: say keep, drop or refuse, and values 1, none, optional or many");
    let (action, values) = match e {
        FlagEntry::Action(a) => (Action::parse(a).ok_or_else(bad)?, None),
        FlagEntry::Off(false) => (Action::Refuse, None),
        FlagEntry::Off(true) => return Err(bad()),
        FlagEntry::Full { action, values } => {
            (Action::parse(action).ok_or_else(bad)?, values.as_ref())
        }
    };
    let arity = match values {
        None => Arity::None,
        Some(Values::Count(1)) => Arity::One,
        Some(Values::Word(w)) if w == "none" => Arity::None,
        Some(Values::Word(w)) if w == "optional" => Arity::Optional,
        Some(Values::Word(w)) if w == "many" => Arity::Many,
        Some(_) => return Err(bad()),
    };
    Ok((name.to_string(), Flag { action, arity }))
}

#[cfg(test)]
#[path = "resumecompile_tests.rs"]
mod tests;
