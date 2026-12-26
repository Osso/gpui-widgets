//! Bevelled-metal widgets shared by our GPUI apps, in the active theme's colours.
//!
//! Three layers, each usable alone and beside any gpui-kit widget:
//!
//! - [`Palette`]: the colours, read from gpui-component's theme or given by the app.
//! - [`Metal`]: the surfaces (`plate`, `well`, `key`, ...) for any styled element, a
//!   gpui-kit `Input` included.
//! - Widgets built from both: [`Button`], [`Switch`], [`segmented`], text pieces.
//!
//! Only `gpui_kit` paths are used, so an app may run on GPUI or GPUI Fast.

mod button;
mod color;
mod controls;
mod dialog;
pub use dialog::{ButtonKind, dialog_buttons, glow, glow_hovered};
mod feedback;
pub use feedback::{
    LoadingLine, ai_dots, bar_fill, callout, error_callout, progress_bar, sentence, warning_callout,
};
pub mod glide;
mod icons;
mod rows;
pub use icons::{
    avatar, avatar_ring, icon, icon_asset, icon_button, icon_button_nudged, key_symbol, shown,
    spinning,
};
pub use rows::{ROW_TEXT_MIN, divided, group, group_divided, row, row_with};
pub mod input;
mod interaction;
use interaction::reduces_motion;
pub use interaction::{OwnPress, Press, keyboard_focus, set_keyboard_focus, set_reduced_motion};
mod metal;
mod palette;
mod settings;
pub mod shortcuts;
mod shortcuts_page;
mod text;
pub mod tooltip;

pub use button::{Button, Size, button};
pub use color::{contrast, mix, readable};
pub(crate) use controls::nav_frame;
pub use controls::{
    NAV_ICON, NAV_PAD, Switch, list_row, nav_count, nav_label, nav_look, nav_row, segmented,
    segmented_width,
};
pub use metal::{Look, Metal, Tone, key_fill};
pub use palette::Palette;
pub use settings::{
    Highlight, INTERFACE_SIZES, SettingsPage, SettingsPanel, highlight_row, interface_size_row,
    settings_entry, sidebar_footer,
};
pub use shortcuts_page::ShortcutsPage;
pub use text::{kbd, meta, mono, overline, pill};

use gpui_kit::{Rems, rems};

/// The line of a label that is clipped to its box: tall enough for the descenders of fonts
/// with tall lines (Noto Sans needs 1.36).
pub(crate) const LINE: f32 = 1.4;

/// `points` at the default 16 px text size, scaled with the window's rem size.
pub fn dp(points: f32) -> Rems {
    rems(points / 16.)
}
