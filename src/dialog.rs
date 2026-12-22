use crate::{Palette, Tone, dp, key_fill};
use gpui_kit::{Div, Stateful, div, prelude::*};
/// A dialog's row of buttons: `leading` alone at the left (a way out that throws away, as
/// Discard), and `trailing` together at the right (Cancel, then what the dialog is for).
/// Where the dialog is too narrow for one row, the trailing buttons go to a line of their
/// own under it, still at the right, and wrap there too if they must: never cut off.
pub fn dialog_buttons(
    leading: Option<gpui_kit::AnyElement>,
    trailing: impl IntoIterator<Item = gpui_kit::AnyElement>,
) -> Div {
    div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap(dp(8.))
        .children(leading)
        .child(
            div()
                .ml_auto()
                .flex()
                .flex_wrap()
                .justify_end()
                .items_center()
                .gap(dp(8.))
                .children(trailing),
        )
}

pub enum ButtonKind {
    Primary,
    Secondary,
    Ghost,
}
/// Each primary button's glow, by key: whether the pointer is on it, and the fade toward
/// that (from `from`, since `since`).
#[derive(Clone, Copy, Default)]
struct Glow {
    hovered: bool,
    from: f32,
    since: Option<std::time::Instant>,
}

impl Glow {
    /// The glow's level now, 0 to 1, and whether it is still fading.
    fn level(&self) -> (f32, bool) {
        let to = if self.hovered { 1. } else { 0. };
        let Some(since) = self.since else {
            return (to, false);
        };
        let t = (since.elapsed().as_secs_f32() / GLOW_TIME.as_secs_f32()).min(1.);
        let eased = 1. - (1. - t).powi(3);
        (self.from + (to - self.from) * eased, t < 1.)
    }
}

thread_local! {
    static GLOWS: std::cell::RefCell<std::collections::HashMap<&'static str, Glow>> =
        Default::default();
}

const GLOW_TIME: std::time::Duration = std::time::Duration::from_millis(220);

/// Tells a primary button's glow whether the pointer is on it. For a button that has its
/// own hover listener (one per element); others use `glow`, which listens itself.
pub fn glow_hovered(key: &'static str, hovered: bool, window: &mut gpui_kit::Window) {
    GLOWS.with_borrow_mut(|glows| {
        let glow = glows.entry(key).or_default();
        if glow.hovered != hovered {
            *glow = Glow {
                hovered,
                from: glow.level().0,
                since: Some(std::time::Instant::now()),
            };
        }
    });
    window.refresh();
}

/// A primary button whose glow brightens and fades over a moment instead of jumping, from
/// wherever it is when the pointer comes or goes. `key` names it for its whole life.
///
/// The fade is timed by the clock, not by an animation element: one keyed by the hover's
/// changes would give the button a new identity as the pointer arrives, and a click whose
/// press and release land on two identities is lost.
pub fn glow(p: &Palette, button: Stateful<Div>, key: &'static str, listen: bool) -> Stateful<Div> {
    let now = GLOWS.with_borrow(|glows| glows.get(key).copied().unwrap_or_default());
    let (level, fading) = if crate::reduces_motion() {
        (if now.hovered { 1. } else { 0. }, false)
    } else {
        now.level()
    };
    let button = if listen {
        button.on_hover(move |hovered, window, _| glow_hovered(key, *hovered, window))
    } else {
        button
    };
    // A button gone while hovered (Send closes the message) is not hovered when it is back:
    // whenever it is drawn, where the pointer really is wins.
    let fill = key_fill(p, Tone::Accent, level);
    button.relative().bg(fill).child(
        gpui_kit::canvas(
            |_, _, _| (),
            move |bounds, _, window, _| {
                if now.hovered && !bounds.contains(&window.mouse_position()) {
                    // At rest at once: nobody saw it leave.
                    GLOWS.with_borrow_mut(|glows| {
                        glows.insert(key, Glow::default());
                    });
                    window.refresh();
                } else if fading {
                    window.request_animation_frame();
                }
            },
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full(),
    )
}
