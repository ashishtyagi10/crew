//! `crew pane autopilot` (docs/plan/pane-autopilot.md step 5): what
//! `/autopilot` does, for a script. Both ends live here: the request a line
//! sends, the app's answer, and what the answer prints.
//!
//! Turning it on or off needs the pane named with `-p`, never the default
//! (`$CREW_PANE`): a program in a pane switching on its own stand-in should
//! say so outright. It grants nothing `crew pane keys` does not already.
use crate::app::CrewApp;
use crate::autopilot::Autopilot;
use crate::ipc_cards::AutopilotCard;
use crate::ipc_types::{Reply, Request, PROTOCOL_V};
use crate::pane::PaneContent;
use crate::panecli::Line;
use crate::paneops::{AutoAct, PaneAct};

/// The act a `crew pane autopilot` line asks for, on which pane (`None`:
/// the default one).
fn act(l: &Line, here: Option<String>) -> Result<(Option<String>, AutoAct), String> {
    let goal = l.words.join(" ").trim().to_string();
    let words = l.words.len();
    let need = "autopilot needs -p PANE to turn it on or off";
    Ok(match (l.off, l.pane.clone(), goal.is_empty()) {
        (true, _, false) => return Err("autopilot takes GOAL or --off, not both".into()),
        (true, None, _) => return Err(need.into()),
        (true, Some(p), true) => (Some(p), AutoAct::Off),
        (false, Some(p), false) => (Some(p), AutoAct::On { goal }),
        (false, Some(p), true) => (Some(p), AutoAct::Status),
        (false, None, true) => (here, AutoAct::Status),
        (false, None, false) if words == 1 => (Some(goal), AutoAct::Status),
        (false, None, false) => return Err(need.into()),
    })
}

/// The request a `crew pane autopilot` line sends.
pub(crate) fn request(l: &Line, here: Option<String>) -> Result<Request, String> {
    let (pane, act) = act(l, here)?;
    Ok(Request::Pane {
        v: PROTOCOL_V,
        pane,
        act: PaneAct::Autopilot(act),
    })
}

impl CrewApp {
    /// Do `act` on pane `i`'s autopilot; the answer is where it stands after.
    pub(crate) fn pane_autopilot(&mut self, i: usize, act: AutoAct) -> Reply {
        let Some(p) = self.panes.get(i) else {
            return failed("the pane closed");
        };
        let (uid, pane) = (p.uid, crate::paneaddr::format(p.uid));
        match act {
            AutoAct::On { .. } | AutoAct::Off if !matches!(p.content, PaneContent::Terminal(_)) => {
                return failed(&format!("{pane}: autopilot drives terminal panes only"));
            }
            AutoAct::On { goal } => {
                self.autopilot.retired.remove(&uid);
                (self.autopilot.panes).insert(uid, Autopilot::new(&goal));
            }
            AutoAct::Off => drop(self.autopilot.retire(uid)),
            AutoAct::Status => {}
        }
        let card = self.autopilot.panes.get(&uid).map(card);
        Reply::Autopilot { pane, card }
    }
}

fn failed(message: &str) -> Reply {
    Reply::Failed {
        message: message.into(),
    }
}

fn card(ap: &Autopilot) -> AutopilotCard {
    AutopilotCard {
        goal: ap.goal.clone(),
        paused: ap.paused.clone(),
        answers: ap.log.answers,
        log: ap.log.lines(),
    }
}

/// What the answer prints, and the exit code: `status` of a pane whose
/// autopilot is off exits 1, so `if crew pane autopilot p0` reads right.
pub(crate) fn outcome(pane: &str, card: Option<AutopilotCard>, l: &Line) -> (String, i32) {
    let asked_status = matches!(act(l, None), Ok((_, AutoAct::Status)));
    let code = i32::from(asked_status && card.is_none());
    if l.json {
        let v = serde_json::json!({ "pane": pane, "autopilot": card });
        return (crate::panecli_out::json(&v), code);
    }
    let Some(c) = card else {
        return (format!("{pane} autopilot off\n"), code);
    };
    let state = match &c.paused {
        Some(why) => format!("paused ({why})"),
        None => "on".into(),
    };
    let mut out = format!(
        "{pane} autopilot {state} \u{b7} {} \u{b7} goal: {}\n",
        crate::wording::count(c.answers, "answer"),
        c.goal
    );
    for line in &c.log {
        out += &format!("  {line}\n");
    }
    (out, code)
}

#[cfg(test)]
#[path = "autopilotcli_tests.rs"]
mod tests;
