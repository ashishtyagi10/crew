//! The system clipboard, and the only file in crew that opens it.
//!
//! One door, for two reasons. A copy can be refused (no display, another
//! program holding it), and [`CrewApp::copy_saying`] says so, where most
//! copies used to answer "copied" whatever came of it. And a test must not
//! touch the real one: the suite drags, double-clicks and copies, and every
//! run of it left some test's word where the user's last copy had been. Under
//! test the door opens onto a slot on the test's own thread, so tests running
//! side by side cannot read each other's, and can assert what was copied.
use crate::app::CrewApp;

#[cfg(test)]
pub(crate) use fake::{image, put, refuse, text};
#[cfg(not(test))]
pub(crate) use os::{image, put, text};

#[cfg(not(test))]
mod os {
    use arboard::{Clipboard, ImageData};

    /// The clipboard's text, or `None` when it holds none (or won't open).
    pub(crate) fn text() -> Option<String> {
        Clipboard::new().ok()?.get_text().ok()
    }

    /// The clipboard's picture, or `None` when it holds none.
    pub(crate) fn image() -> Option<ImageData<'static>> {
        Clipboard::new().ok()?.get_image().ok()
    }

    /// Put `text` on the clipboard. Returns whether it was taken.
    pub(crate) fn put(text: String) -> bool {
        Clipboard::new().is_ok_and(|mut cb| cb.set_text(text).is_ok())
    }
}

#[cfg(test)]
mod fake {
    use std::cell::{Cell, RefCell};

    thread_local! {
        static SLOT: RefCell<Option<String>> = const { RefCell::new(None) };
        static REFUSE: Cell<bool> = const { Cell::new(false) };
    }

    pub(crate) fn text() -> Option<String> {
        SLOT.with_borrow(Clone::clone)
    }

    /// No test pastes a picture; the real one's must not reach any.
    pub(crate) fn image() -> Option<arboard::ImageData<'static>> {
        None
    }

    pub(crate) fn put(text: String) -> bool {
        let taken = !REFUSE.get();
        if taken {
            SLOT.set(Some(text));
        }
        taken
    }

    /// From here on, this thread's clipboard takes nothing (or does again).
    pub(crate) fn refuse(on: bool) {
        REFUSE.set(on);
    }
}

impl CrewApp {
    /// Copy `text` and flash `said`, or that the clipboard would not take it.
    pub(crate) fn copy_saying(&mut self, text: String, said: String) {
        match put(text) {
            true => self.set_status(said),
            false => self.set_status("clipboard unavailable"),
        }
    }
}

#[cfg(test)]
#[path = "sysclip_tests.rs"]
mod tests;
