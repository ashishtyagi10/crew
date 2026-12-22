//! `/autopilot <goal>`, `/autopilot off`, and `/autopilot` (where it stands),
//! for the focused pane.
use crate::app::CrewApp;
use crate::autopilot::Autopilot;
use crate::pane::PaneContent;

impl CrewApp {
    pub(crate) fn autopilot_command(&mut self, arg: &str) {
        let Some(p) = self.panes.get(self.focused) else {
            return self.set_status("autopilot: no pane is focused");
        };
        if !matches!(p.content, PaneContent::Terminal(_)) {
            return self
                .set_status("autopilot drives terminal panes: focus the one running the agent");
        }
        let (uid, title) = (p.uid, p.title_text());
        match arg.trim() {
            "" => {
                let msg = match self.autopilot.panes.get(&uid) {
                    None => {
                        "autopilot is off here \u{2014} /autopilot <goal> turns it on".to_string()
                    }
                    Some(ap) => status(ap),
                };
                self.set_status(msg);
            }
            "log" => self.autopilot_log(uid, &title),
            "off" => match self.autopilot.retire(uid) {
                true => self.set_status(format!("autopilot off for {title}")),
                false => self.set_status("autopilot was not on here"),
            },
            goal => {
                self.autopilot.retired.remove(&uid);
                self.autopilot.panes.insert(uid, Autopilot::new(goal));
                let mins = crate::autopilot::AWAY_AFTER_MS / 60_000;
                self.set_status(format!(
                    "autopilot on for {title}: after {mins} min away it answers its safe questions toward \u{201c}{goal}\u{201d}"
                ));
            }
        }
    }
}

impl CrewApp {
    /// `/autopilot log`: this pane's journal, in the viewer.
    fn autopilot_log(&mut self, uid: u32, title: &str) {
        let on = self.autopilot.panes.get(&uid);
        let Some(ap) = on.or_else(|| self.autopilot.retired.get(&uid)) else {
            return self.set_status("autopilot has not run here: nothing to show");
        };
        let text = crate::autopilotlog::listing(title, &ap.goal, ap.paused.as_deref(), &ap.log);
        let path = crate::lastout::temp_path(self.focused, "autopilot");
        if let Err(e) = std::fs::write(&path, text) {
            return self.set_status(format!("autopilot log: cannot write: {e}"));
        }
        let before = self.panes.len();
        self.open_view(&path.to_string_lossy());
        self.name_last_view("autopilot log");
        self.mark_last_view_ephemeral(before);
    }
}

fn status(ap: &Autopilot) -> String {
    let state = match &ap.paused {
        Some(why) => format!("paused ({why})"),
        None => "on".into(),
    };
    let last = ap
        .log
        .last()
        .map(|l| format!(" \u{b7} last: {}", l.did))
        .unwrap_or_default();
    format!(
        "autopilot {state} \u{b7} goal \u{201c}{}\u{201d} \u{b7} {} answers this hour{last}",
        ap.goal,
        ap.answers_this_hour()
    )
}
