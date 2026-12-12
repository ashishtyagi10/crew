//! Settings shows a look before you save it.
//!
//! Only Save used to reach the live config, so choosing a theme, glass or accent in the form
//! changed nothing on screen until the form was gone — you picked blind. Now each edit to an
//! APPEARANCE field is applied to the window at once, and NOT written: Cancel, Esc, the `[x]`
//! or any other way the form closes puts back the look it opened on; Save keeps the draft's.
//!
//! The preview is held per window ([`CrewApp::look_base`]): another
//! window shows the preview too (`share_config`), but has nothing to put back. And while a
//! preview is up, any save of the config — a nav resize, a model pick — writes the look from
//! before it ([`persisted`]), so a preview never reaches the disk unless you press Save.
use std::sync::Mutex;

use crate::app::CrewApp;
use crate::config::CrewConfig;
use crate::pane::PaneContent;

/// The fields the form previews — theme, accent, glass, motion, density, contrast — as one
/// slot each, so each is tracked on its own.
pub(crate) type Look = [Option<String>; 6];

pub(crate) fn look(c: &CrewConfig) -> Look {
    let s = |v: &String| Some(v.clone());
    [
        c.theme.clone(),
        c.accent.clone(),
        s(&c.glass),
        s(&c.motion),
        s(&c.density),
        s(&c.contrast),
    ]
}

/// `c` wearing look `l`, every other field as it was.
pub(crate) fn wear(l: &Look, c: &CrewConfig) -> CrewConfig {
    let s = |v: &Option<String>| v.clone().unwrap_or_default();
    CrewConfig {
        theme: l[0].clone(),
        accent: l[1].clone(),
        glass: s(&l[2]),
        motion: s(&l[3]),
        density: s(&l[4]),
        contrast: s(&l[5]),
        ..c.clone()
    }
}

/// One window's preview, field by field.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Preview {
    /// What each field was before the form touched it: what Cancel puts back.
    base: Look,
    /// What each field wears now.
    shown: Look,
    /// The draft as last seen: a field the draft did not change is not re-applied, so a look
    /// changed from elsewhere (`/theme`, Ctrl+Shift+L) while the form is open stays.
    seen: Look,
}

/// `(base, shown)` while a preview is up, for [`persisted`].
static SAVED: Mutex<Option<(Look, Look)>> = Mutex::new(None);

fn set_saved(v: Option<(Look, Look)>) {
    *SAVED.lock().unwrap_or_else(|e| e.into_inner()) = v;
}

/// Each field of `live` that still wears the preview, back at its base; the rest as `live`.
fn settle(live: &Look, base: &Look, shown: &Look) -> Look {
    std::array::from_fn(|k| match live[k] == shown[k] {
        true => base[k].clone(),
        false => live[k].clone(),
    })
}

/// What a save of `c` writes: `c`, less any preview it is wearing.
pub(crate) fn persisted(c: &CrewConfig) -> std::borrow::Cow<'_, CrewConfig> {
    match SAVED.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
        Some((base, shown)) => std::borrow::Cow::Owned(wear(&settle(&look(c), base, shown), c)),
        None => std::borrow::Cow::Borrowed(c),
    }
}

impl CrewApp {
    /// Once a tick: wear what the open form's draft changed, or put back what the preview
    /// changed once no form is open.
    pub(crate) fn settings_preview_sync(&mut self) {
        let draft = self.panes.iter().find_map(|p| match &p.content {
            PaneContent::Settings(s) => Some(look(&s.draft)),
            _ => None,
        });
        let live = look(&self.config);
        let want = match (draft, self.look_base.take()) {
            (Some(d), st) => {
                let mut st = st.unwrap_or_else(|| Preview {
                    base: live.clone(),
                    shown: live.clone(),
                    // The form opened on the live look: whatever the draft differs in, it
                    // changed.
                    seen: live.clone(),
                });
                for k in 0..live.len() {
                    if live[k] != st.shown[k] {
                        // Changed from elsewhere: that is the look now, kept on close.
                        (st.base[k], st.shown[k]) = (live[k].clone(), live[k].clone());
                    }
                    if d[k] != st.seen[k] {
                        (st.shown[k], st.seen[k]) = (d[k].clone(), d[k].clone());
                    }
                }
                set_saved(Some((st.base.clone(), st.shown.clone())));
                let want = st.shown.clone();
                self.look_base = Some(st);
                want
            }
            (None, Some(st)) => {
                set_saved(None);
                settle(&live, &st.base, &st.shown)
            }
            (None, None) => return,
        };
        if want != live {
            self.apply_config(wear(&want, &self.config));
        }
    }

    /// Save from the form: the draft's look is the one kept, so nothing is put back.
    pub(crate) fn save_settings(&mut self, cfg: CrewConfig) {
        self.look_base = None;
        set_saved(None);
        self.apply_settings(cfg);
    }
}

#[cfg(test)]
#[path = "settingspreview_tests.rs"]
mod tests;
