//! Typing hides the mouse pointer; the mouse brings it back.
//!
//! The arrow (or I-beam) sat over the text being typed into, covering the cell under it, until
//! the hand went back to the mouse. Ghostty (`mouse-hide-while-typing`), kitty, iTerm2 and
//! Terminal.app all hide it on a typed key. crew does the same, for keys that TYPE: a bare
//! modifier never hides it, since Cmd-hover lights links and Option/Shift-click want the
//! pointer, and a Cmd chord (Ctrl off macOS) is a command, often followed by a click. A real
//! move, a press, a wheel, the pointer leaving the window or the window losing focus show it, and a key typed
//! while the pointer is over another window changes nothing. (`set_cursor_visible` is the call
//! Alacritty's `hide_when_typing` makes.)
use crate::app::CrewApp;
use winit::event::WindowEvent;
use winit::keyboard::{Key, ModifiersState, NamedKey};

/// Whether `key` is a modifier alone: nothing is typed by it.
pub(crate) fn is_modifier(key: &Key) -> bool {
    matches!(
        key,
        Key::Named(
            NamedKey::Shift
                | NamedKey::Control
                | NamedKey::Alt
                | NamedKey::AltGraph
                | NamedKey::Super
                | NamedKey::Meta
                | NamedKey::Hyper
                | NamedKey::Fn
                | NamedKey::CapsLock
        )
    )
}

/// Whether a pressed key types (and so hides the pointer).
pub(crate) fn types(key: &Key, mods: ModifiersState, synthetic: bool) -> bool {
    let chord = if cfg!(target_os = "macos") {
        mods.super_key()
    } else {
        mods.control_key()
    };
    !synthetic && !chord && !is_modifier(key)
}

impl CrewApp {
    /// Hide or show the pointer. Only an edge calls the platform.
    pub(crate) fn set_pointer_hidden(&mut self, hide: bool) {
        if self.pointer_hidden == hide {
            return;
        }
        self.pointer_hidden = hide;
        if let Some(w) = &self.window {
            w.set_cursor_visible(!hide);
        }
    }

    /// A move shows the pointer only when it went somewhere: a window relayout can report the
    /// pointer where it already was, and that is not the hand going back to the mouse.
    pub(crate) fn pointer_moved_to(&mut self, at: (f32, f32)) {
        if at != self.cursor {
            self.set_pointer_hidden(false);
        }
    }

    /// A pressed key: hide the pointer if it types and the pointer is over crew. winit's macOS
    /// hide is an invisible cursor rect over crew's view, so it cannot reach another app; the
    /// guard keeps the flag from saying "hidden" about a pointer that is somewhere else.
    pub(crate) fn pointer_typed(&mut self, key: &Key, synthetic: bool) {
        if self.cursor_in && types(key, self.mods.state(), synthetic) {
            self.set_pointer_hidden(true);
        }
    }

    /// The window event's say on the pointer, read BEFORE the event moves `self.cursor`.
    pub(crate) fn pointer_hide_on(&mut self, event: &WindowEvent) {
        match event {
            WindowEvent::KeyboardInput {
                event: k,
                is_synthetic,
                ..
            } if k.state.is_pressed() => self.pointer_typed(&k.logical_key, *is_synthetic),
            WindowEvent::CursorMoved { position, .. } => {
                self.pointer_moved_to((position.x as f32, position.y as f32))
            }
            WindowEvent::MouseInput { .. }
            | WindowEvent::MouseWheel { .. }
            | WindowEvent::CursorLeft { .. }
            | WindowEvent::Focused(false) => self.set_pointer_hidden(false),
            _ => {}
        }
    }
}

#[cfg(test)]
#[path = "pointerhide_tests.rs"]
mod tests;
