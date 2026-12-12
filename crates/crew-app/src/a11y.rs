//! Screen-reader wiring: one AccessKit adapter per grid window, so VoiceOver,
//! Narrator and Orca can read crew. The tree itself is [`crate::a11ytree`].
//!
//! Event-loop-proxy mode: AccessKit calls its handlers from the platform's
//! accessibility thread, which cannot see app state, so they post a
//! [`UserEvent`] to the loop and the tree is built here, on the main thread.
//! Lazy: nothing is built or sent until assistive tech asks (`active`), and
//! even then at most [`EVERY_MS`] apart and only when something changed.
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::{Arc, OnceLock, Weak};

use accesskit_winit::{Adapter, WindowEvent as Ak};
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, EventLoop, EventLoopProxy};
use winit::window::{Window, WindowAttributes, WindowId};

use crate::a11ytree::Snapshot;
use crate::app::CrewApp;

/// The least time between two tree updates (a few a second).
const EVERY_MS: u64 = 250;

/// AccessKit's request, carried onto the event loop.
#[derive(Debug)]
pub struct UserEvent(accesskit_winit::Event);

impl From<accesskit_winit::Event> for UserEvent {
    fn from(e: accesskit_winit::Event) -> Self {
        Self(e)
    }
}

static PROXY: OnceLock<EventLoopProxy<UserEvent>> = OnceLock::new();

struct Slot {
    /// Weak: the canvas owns its window, and a window closes when its last
    /// `Arc` goes, so holding one here would keep a closed window open.
    window: Weak<Window>,
    adapter: Adapter,
    /// Assistive tech is attached and has asked for the tree.
    active: bool,
    /// What it was last sent; `None` sends the whole tree.
    sent: Option<Snapshot>,
    at_ms: u64,
}

thread_local! {
    // Main thread only: platform adapters are not `Send`.
    static SLOTS: RefCell<HashMap<WindowId, Slot>> = RefCell::new(HashMap::new());
}

/// The event loop, with the proxy AccessKit's handlers post through.
pub fn event_loop() -> anyhow::Result<EventLoop<UserEvent>> {
    let el = EventLoop::<UserEvent>::with_user_event().build()?;
    let _ = PROXY.set(el.create_proxy());
    Ok(el)
}

/// Create the grid window hidden, give it an adapter, then show it: AccessKit
/// must see a window before its first showing.
pub(crate) fn open(event_loop: &ActiveEventLoop, attrs: WindowAttributes) -> Arc<Window> {
    let window = Arc::new(
        event_loop
            .create_window(attrs.with_visible(false))
            .expect("create window"),
    );
    if let Some(proxy) = PROXY.get() {
        let adapter = Adapter::with_event_loop_proxy(event_loop, &window, proxy.clone());
        let slot = Slot {
            window: Arc::downgrade(&window),
            adapter,
            active: false,
            sent: None,
            at_ms: 0,
        };
        SLOTS.with(|s| s.borrow_mut().insert(window.id(), slot));
    }
    window.set_visible(true);
    window
}

/// The canvas owning window `id` is going: drop its adapter while the window
/// is still alive to be unhooked.
pub(crate) fn detach(id: WindowId) {
    SLOTS.with(|s| s.borrow_mut().remove(&id));
}

/// Every window event, once, before it is routed anywhere.
pub(crate) fn forward(id: WindowId, event: &WindowEvent) {
    SLOTS.with(|s| {
        let mut s = s.borrow_mut();
        match s
            .get_mut(&id)
            .and_then(|slot| Some((slot.window.upgrade()?, slot)))
        {
            Some((window, slot)) => slot.adapter.process_event(&window, event),
            None => {
                s.remove(&id);
            }
        }
    });
}

thread_local! {
    /// Activity-bar buttons a screen reader pressed, for their window's next tick: this
    /// handler cannot reach the app, the tick can.
    static PRESSED: RefCell<Vec<(WindowId, crate::navsection::NavSection)>> = const { RefCell::new(Vec::new()) };
}

/// AccessKit asked for something: the tree (resend it whole), to stop, or to press a button.
pub(crate) fn on_user_event(UserEvent(e): UserEvent) {
    let on = match e.window_event {
        Ak::InitialTreeRequested => true,
        Ak::AccessibilityDeactivated => false,
        Ak::ActionRequested(req) => {
            if let Some(s) = pressed(&req) {
                PRESSED.with_borrow_mut(|p| p.push((e.window_id, s)));
            }
            return;
        }
    };
    SLOTS.with(|s| {
        if let Some(slot) = s.borrow_mut().get_mut(&e.window_id) {
            (slot.active, slot.sent) = (on, None);
        }
    });
}

/// The section a request presses: a Click on one of the activity bar's buttons.
pub(crate) fn pressed(req: &accesskit::ActionRequest) -> Option<crate::navsection::NavSection> {
    (req.action == accesskit::Action::Click)
        .then(|| crate::a11ytree::section_at(req.target_node))
        .flatten()
}

/// One tick for this canvas: press what a screen reader pressed, and when its window is being
/// read, send what changed.
pub(crate) fn tick(app: &mut CrewApp, now_ms: u64) {
    let Some(id) = app.window.as_ref().map(|w| w.id()) else {
        return;
    };
    let mine: Vec<_> = PRESSED.with_borrow_mut(|p| {
        let (mine, rest): (Vec<_>, Vec<_>) = p.drain(..).partition(|(w, _)| *w == id);
        *p = rest;
        mine
    });
    for (_, s) in mine {
        app.press_nav_section(s);
        app.redraw();
    }
    let app = &*app;
    SLOTS.with(|s| {
        let mut s = s.borrow_mut();
        let Some(slot) = s.get_mut(&id).filter(|s| s.active) else {
            return;
        };
        if !due(slot.sent.is_some(), slot.at_ms, now_ms) {
            return;
        }
        slot.at_ms = now_ms;
        let snap = Snapshot::of(app);
        if slot.sent.as_ref() == Some(&snap) {
            return;
        }
        let mut called = false;
        slot.adapter.update_if_active(|| {
            called = true;
            crate::a11ytree::update(&snap)
        });
        if called {
            slot.sent = Some(snap);
        }
    });
}

/// Whether a tick may build the tree: the first send goes at once, after that
/// no sooner than [`EVERY_MS`]. (A window nobody reads never gets this far.)
pub(crate) fn due(has_sent: bool, last_ms: u64, now_ms: u64) -> bool {
    !has_sent || now_ms.saturating_sub(last_ms) >= EVERY_MS
}

#[cfg(test)]
#[path = "a11y_tests.rs"]
mod tests;
