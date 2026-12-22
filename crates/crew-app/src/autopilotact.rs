//! What autopilot does with a decision that passed every check: press the
//! keys or type the line through the `crew pane` path, or stop, or hand the
//! question to the person with the reason.
use crate::app::CrewApp;
use crate::autopilotgrammar::Decision;
use crate::autopilotrecord::Rec;
use crate::ipc_types::Reply;
use crate::notify::NotifyKind;
use crate::paneops::PaneAct;

impl CrewApp {
    pub(crate) fn autopilot_act(
        &mut self,
        i: usize,
        uid: u32,
        hash: u64,
        d: Decision,
        now: u64,
    ) -> bool {
        let title = self.panes[i].title_text();
        let keys = matches!(d, Decision::Keys(_));
        let (act, said) = match d {
            Decision::Human(why) => return self.autopilot_handoff(i, uid, hash, why),
            Decision::Done(why) => {
                self.autopilot.retire(uid);
                self.autopilot_record(uid, "", Rec::Done { why: why.clone() });
                self.notify(
                    NotifyKind::AgentDone,
                    title,
                    format!("autopilot: goal met: {why}"),
                );
                return true;
            }
            Decision::Keys(keys) => (
                PaneAct::Keys { keys: keys.clone() },
                format!("pressed {}", keys.join(" ")),
            ),
            Decision::Say(text) => (
                PaneAct::Send {
                    text: text.clone(),
                    submit: true,
                },
                format!("said \u{201c}{text}\u{201d}"),
            ),
        };
        if let Reply::Failed { message } = self.pane_act(i, act) {
            return self.autopilot_handoff(i, uid, hash, message);
        }
        if let Some(ap) = self.autopilot.panes.get_mut(&uid) {
            ap.answered(hash, now, said.clone());
            let (asked, did) = (ap.asking.clone(), said.clone());
            self.autopilot_record(uid, &asked, Rec::Answered { keys, did });
        }
        self.set_status(format!("autopilot {said} in {title}"));
        true
    }

    /// Leave the question for the person, say why, and do not ask about this
    /// same screen again.
    pub(crate) fn autopilot_handoff(&mut self, i: usize, uid: u32, hash: u64, why: String) -> bool {
        let Some(ap) = self.autopilot.panes.get_mut(&uid) else {
            return false;
        };
        ap.handed = Some(hash);
        ap.note(format!("left for you: {why}"));
        let asked = ap.asking.clone();
        self.autopilot_record(uid, &asked, Rec::Handoff { why: why.clone() });
        let title = self.panes[i].title_text();
        self.notify(
            NotifyKind::Waiting,
            title,
            format!("autopilot needs you: {why}"),
        );
        true
    }
}
