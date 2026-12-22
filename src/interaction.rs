use crate::Palette;
use gpui_kit::{Div, Stateful, prelude::*};
/// Whether the keyboard moved the focus last (Tab, the arrows), rather than a click: the
/// focus ring shows only then, as macOS and Windows do. A mouse down turns it off.
static KEYBOARD_FOCUS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn keyboard_focus() -> bool {
    KEYBOARD_FOCUS.load(std::sync::atomic::Ordering::Relaxed)
}

/// Sets `keyboard_focus`; whether it changed.
pub fn set_keyboard_focus(on: bool) -> bool {
    KEYBOARD_FOCUS.swap(on, std::sync::atomic::Ordering::Relaxed) != on
}

/// A control keeps a left press to itself: it never reaches what holds the control. Two
/// quick clicks on a button in a top bar are not a double-click on the title bar
/// (`app::drag_or_zoom`, which would zoom the window), and a press on a button in a row
/// neither picks nor drags the row.
pub trait OwnPress: InteractiveElement + Sized {
    fn own_press(self) -> Self {
        self.on_mouse_down(gpui_kit::MouseButton::Left, |_, _, cx| {
            cx.stop_propagation()
        })
    }
}

impl<E: InteractiveElement> OwnPress for E {}

/// The pressed look for anything clickable, so a click is felt the moment it lands.
pub trait Press {
    /// Icon buttons, rows and menu items: a firmer background while held.
    fn press(self, t: &Palette) -> Self;
    /// Text buttons (their own colours stay): dimmed a little while held.
    fn press_soft(self) -> Self;
}

impl Press for Stateful<Div> {
    fn press(self, t: &Palette) -> Self {
        let held = t.border;
        self.active(move |s| s.bg(held))
    }

    fn press_soft(self) -> Self {
        self.active(|s| s.opacity(0.72))
    }
}

thread_local! {static REDUCE_MOTION: std::cell::Cell<bool> = const {std::cell::Cell::new(false)};}
/// Set when the desktop motion preference changes on the UI thread.
pub fn set_reduced_motion(reduce: bool) {
    REDUCE_MOTION.set(reduce)
}
pub(crate) fn reduces_motion() -> bool {
    REDUCE_MOTION.get()
}
