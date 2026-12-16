//! crew's entries in an agent's hooks file (resume plan B2, B4): Claude
//! Code's settings.json `hooks`, or Codex's hooks.json, which has the same
//! event → groups → hooks shape. Add them, take them out, and say whether
//! they are there.
//!
//! crew's hooks sit in a group of their own appended to each event's list,
//! never inside the user's groups. One string builder, [`command`], makes
//! them, and [`is_crews`] finds them again by its lead, so setup, remove and
//! status agree on what is crew's. Everything else in the file keeps its
//! value and its key order (see `skilljson`).

use crate::hookagent::Agent;
use crate::skilljson::Json;

/// Seconds the agent waits for crew's hook (Rex's entry uses 5 too; both
/// agents count `timeout` in seconds).
const TIMEOUT: u64 = 5;

/// Every crew hook command for `agent` starts with this.
fn lead(agent: Agent) -> String {
    format!("crew hook {} ", agent.word())
}

/// The command crew's hook for `event` runs. A missing `crew` or a failing
/// hook prints nothing and never fails the agent's turn.
pub(crate) fn command(agent: Agent, event: &str) -> String {
    format!("{}{event} 2>/dev/null || true", lead(agent))
}

/// Whether a hook entry is one crew wrote for `agent` (its command has
/// crew's lead).
pub(crate) fn is_crews(agent: Agent, hook: &Json) -> bool {
    hook.get("command")
        .and_then(Json::str)
        .is_some_and(|c| c.starts_with(&lead(agent)))
}

/// The hook entry crew wants for `agent`'s `event`.
pub(crate) fn entry(agent: Agent, event: &str) -> Json {
    Json::Obj(vec![
        ("type".into(), Json::string("command")),
        ("command".into(), Json::string(&command(agent, event))),
        ("timeout".into(), Json::Leaf(TIMEOUT.into())),
    ])
}

/// A settings file crew will not edit, with why.
fn shape(what: &str) -> String {
    format!("{what} is not a JSON object; crew leaves the file alone")
}

/// The root object's `hooks` object, if any; an error if either has another
/// shape.
pub(crate) fn hooks_of(root: &Json) -> Result<Option<&Vec<(String, Json)>>, String> {
    let Json::Obj(_) = root else {
        return Err(shape("the file"));
    };
    match root.get("hooks") {
        None => Ok(None),
        Some(Json::Obj(kv)) => Ok(Some(kv)),
        Some(_) => Err(shape("“hooks”")),
    }
}

/// `root` with every crew hook for `agent` taken out. A group, event list
/// or `hooks` object that this emptied goes too; one that was empty
/// already stays.
pub(crate) fn strip(agent: Agent, root: &Json) -> Result<Json, String> {
    let Some(hooks) = hooks_of(root)? else {
        return Ok(root.clone());
    };
    let mut kept_events = Vec::new();
    for (event, list) in hooks {
        let Json::Arr(groups) = list else {
            kept_events.push((event.clone(), list.clone()));
            continue;
        };
        let mut kept_groups = Vec::new();
        for g in groups {
            kept_groups.extend(strip_group(agent, g));
        }
        if kept_groups.is_empty() && !groups.is_empty() {
            continue;
        }
        kept_events.push((event.clone(), Json::Arr(kept_groups)));
    }
    let Json::Obj(kv) = root else { unreachable!() };
    let mut out = Vec::new();
    for (k, v) in kv {
        if k != "hooks" {
            out.push((k.clone(), v.clone()));
        } else if !kept_events.is_empty() || hooks.is_empty() {
            out.push((k.clone(), Json::Obj(kept_events.clone())));
        }
    }
    Ok(Json::Obj(out))
}

/// A group with crew's hooks taken out; `None` when that emptied it.
fn strip_group(agent: Agent, g: &Json) -> Option<Json> {
    let Json::Obj(kv) = g else {
        return Some(g.clone());
    };
    let Some(Json::Arr(hooks)) = g.get("hooks") else {
        return Some(g.clone());
    };
    let kept: Vec<Json> = hooks
        .iter()
        .filter(|h| !is_crews(agent, h))
        .cloned()
        .collect();
    if kept.len() == hooks.len() {
        return Some(g.clone());
    }
    if kept.is_empty() {
        return None;
    }
    let kv = kv
        .iter()
        .map(|(k, v)| match k.as_str() {
            "hooks" => (k.clone(), Json::Arr(kept.clone())),
            _ => (k.clone(), v.clone()),
        })
        .collect();
    Some(Json::Obj(kv))
}

/// `root` with crew's hooks for `agent` in place: any old ones taken out,
/// then one group per event appended to that event's list. Running it
/// twice is running it once.
pub(crate) fn install(agent: Agent, root: &Json) -> Result<Json, String> {
    let Json::Obj(mut kv) = strip(agent, root)? else {
        unreachable!("strip keeps the root an object")
    };
    let at = match kv.iter().position(|(k, _)| k == "hooks") {
        Some(i) => i,
        None => {
            kv.push(("hooks".into(), Json::Obj(Vec::new())));
            kv.len() - 1
        }
    };
    let Json::Obj(events) = &mut kv[at].1 else {
        unreachable!("strip checked \"hooks\" is an object")
    };
    for &event in agent.events() {
        let i = match events.iter().position(|(k, _)| k == event) {
            Some(i) => i,
            None => {
                events.push((event.into(), Json::Arr(Vec::new())));
                events.len() - 1
            }
        };
        let Json::Arr(groups) = &mut events[i].1 else {
            return Err(shape(&format!("“hooks”.“{event}” is not a list, so it")));
        };
        groups.push(Json::Obj(vec![(
            "hooks".into(),
            Json::Arr(vec![entry(agent, event)]),
        )]));
    }
    Ok(Json::Obj(kv))
}

#[cfg(test)]
#[path = "skillhooks_tests.rs"]
pub(crate) mod tests;
