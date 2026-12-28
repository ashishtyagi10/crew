//! The pty's reader thread says when it has something, so whoever drains a
//! hosted pane can sleep until then instead of polling (child module of
//! `pty`). The GUI polls and never sets one: each chunk then costs one
//! uncontended lock.
use std::sync::{Arc, Mutex};

type Ring = Box<dyn Fn() + Send>;

#[derive(Clone, Default)]
pub(super) struct Wake(Arc<Mutex<Option<Ring>>>);

impl Wake {
    pub(super) fn ring(&self) {
        if let Some(f) = self.0.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
            f();
        }
    }
}

impl super::PtyTerm {
    /// Call `f` on the reader thread after every chunk it queues, and once
    /// more when the output has ended. It is called here as well, for what
    /// was queued before now.
    pub(crate) fn on_output(&self, f: impl Fn() + Send + 'static) {
        *self.wake.0.lock().unwrap_or_else(|e| e.into_inner()) = Some(Box::new(f));
        self.wake.ring();
    }
}
