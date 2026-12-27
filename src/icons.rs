use crate::{OwnPress, Palette, dp, mono};
use gpui_kit::{
    Div, ElementId, FontWeight, Hsla, Role, SharedString, Stateful, Svg, div, prelude::*, svg,
    white,
};
/// The library's own icons ("icons/key-up.svg"), for the app's `AssetSource` to answer
/// with where it has no file of that name.
pub fn icon_asset(path: &str) -> Option<&'static [u8]> {
    macro_rules! icons {
        ($($name:literal),*) => {
            match path.strip_prefix("icons/")?.strip_suffix(".svg")? {
                $($name => Some(include_bytes!(concat!("../assets/icons/", $name, ".svg"))),)*
                _ => None,
            }
        };
    }
    icons!(
        "alert",
        "bell",
        "check",
        "info",
        "key-backspace",
        "key-command",
        "key-delete",
        "key-down",
        "key-enter",
        "key-left",
        "key-option",
        "key-right",
        "key-shift",
        "key-tab",
        "key-up",
        "keyboard",
        "settings",
        "sliders-horizontal",
        "sun",
        "up"
    )
}

pub fn icon(name: &str, size: f32, color: Hsla) -> Svg {
    svg()
        .path(SharedString::from(format!("icons/{name}.svg")))
        .size(dp(size))
        .flex_none()
        .text_color(color)
}

/// An icon turning round once every `period` for as long as it is shown, a spinner. GPUI
/// turns it in the frame it already has: nothing else is laid out or drawn again for it, so
/// it costs next to nothing (an animation would draw the whole window each frame).
pub fn spinning(icon: Svg, period: std::time::Duration) -> Svg {
    icon.with_timed_transformation(gpui_kit::TimedTransformation::rotation(
        period,
        gpui_kit::Transformation::default(),
    ))
}
/// A key hint as it is shown: the Mac's own on a Mac ("⇧⌘F"); elsewhere written out, with
/// ⌘ as Ctrl ("Ctrl+Shift+F"), as `cmd` bindings are Ctrl ones there.
pub fn shown(hint: &str) -> String {
    if cfg!(target_os = "macos") {
        return hint.to_string();
    }
    hint.split(' ')
        .map(|step| {
            let rest = step.trim_start_matches(['⌃', '⌥', '⇧', '⌘']);
            let mods = &step[..step.len() - rest.len()];
            let mut parts: Vec<&str> = Vec::new();
            if mods.contains(['⌃', '⌘']) {
                parts.push("Ctrl");
            }
            if mods.contains('⌥') {
                parts.push("Alt");
            }
            if mods.contains('⇧') {
                parts.push("Shift");
            }
            let key = match rest {
                // A modifier alone (a hint drawn as ⌘ then J).
                "" => return parts.join("+"),
                "↵" => "Enter",
                "⌫" => "Backspace",
                "⌦" => "Del",
                "⇥" => "Tab",
                "esc" => "Esc",
                key => key,
            };
            parts.push(key);
            parts.join("+")
        })
        .collect::<Vec<_>>()
        .join(" ")
}
/// A key hint as `mono` text, its key symbols drawn as icons the letters' height: Geist
/// Mono has no ⌘, ⌥ or ⌃, so they came from a fallback font, smaller than the letters
/// and off their line, and its own ⇧, ↵, ⌫ and arrows don't match them.
pub(crate) fn key_label(p: &Palette, key: &str, color: Hsla) -> Div {
    // A hair between the symbols, and between them and the letters (⇧⌘↵, ⇧Space), as the
    // Mac's menus space them.
    let mut row = div().flex().flex_none().items_center().gap(dp(1.5));
    let mut run = String::new();
    for ch in shown(key).chars() {
        let Some(name) = key_symbol(ch) else {
            run.push(ch);
            continue;
        };
        if !run.is_empty() {
            row = row.child(mono(p, std::mem::take(&mut run), color));
        }
        // On the letters' line: GPUI sets Geist Mono's capitals a little above the middle of
        // the line the icons are centred on, but not on a Mac, where a glyph centred on the
        // line already sits on the capitals' middle (measured: lifting it 1pt left it 1pt high).
        let up = if cfg!(target_os = "macos") { 0. } else { 0.5 };
        row = row.child(icon(name, 11., color).relative().top(dp(-up)));
    }
    if !run.is_empty() {
        row = row.child(mono(p, run, color));
    }
    row
}

/// The icon a key hint draws for a key symbol (`key_label`), if `ch` is one.
pub fn key_symbol(ch: char) -> Option<&'static str> {
    Some(match ch {
        '⌘' => "key-command",
        '⇧' => "key-shift",
        '⌥' => "key-option",
        '⌃' => "up",
        '↵' => "key-enter",
        '⌫' => "key-backspace",
        '⌦' => "key-delete",
        '⇥' => "key-tab",
        '↑' => "key-up",
        '↓' => "key-down",
        '←' => "key-left",
        '→' => "key-right",
        _ => return None,
    })
}

pub fn avatar(fill: gpui_kit::Background, initials: &str, size: f32) -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(dp(size))
        .rounded_full()
        .bg(fill)
        .border_1()
        .border_color(white().opacity(0.18))
        .text_size(dp(size * 0.37))
        .line_height(dp(size * 0.5))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(gpui_kit::white())
        .child(initials.to_string())
}

/// The hairline on an avatar's edge, as a ring to lay over a picture of `size` points
/// (the initials' circle has it as its border, `avatar`). A ring rather than a border on
/// the picture's own box, which would move the picture in by its width at the top and
/// left, off centre.
pub fn avatar_ring(size: f32) -> Div {
    div()
        .absolute()
        .top_0()
        .left_0()
        .size(dp(size))
        .rounded_full()
        .border_1()
        .border_color(white().opacity(0.18))
}
/// A square icon button. On hover the background lights up and the icon brightens; give it
/// `.press(t)` for the pressed state.
///
/// `label` names the button for accessibility: say what a press does.
pub fn icon_button(
    t: &Palette,
    id: impl Into<ElementId>,
    name: &str,
    label: impl Into<SharedString>,
) -> Stateful<Div> {
    icon_button_nudged(t, id, name, label, 0., 0.)
}

/// `icon_button` with its glyph moved by `dx`, `dy` points in the box, for a glyph whose
/// weight is off its middle (the send plane's tip pulls it up and right).
pub fn icon_button_nudged(
    t: &Palette,
    id: impl Into<ElementId>,
    name: &str,
    label: impl Into<SharedString>,
    dx: f32,
    dy: f32,
) -> Stateful<Div> {
    let (hover, bright) = (t.hover, t.text);
    div()
        .id(id)
        .role(Role::Button)
        .aria_label(label)
        .group("icon-button")
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(dp(30.))
        .rounded(dp(8.))
        .cursor_pointer()
        .own_press()
        .on_any_mouse_down(|_, window, _| window.prevent_default())
        .hover(move |s| s.bg(hover))
        .child(
            icon(name, 16., t.text_secondary)
                .relative()
                .left(dp(dx))
                .top(dp(dy))
                .group_hover("icon-button", move |s| s.text_color(bright)),
        )
}
