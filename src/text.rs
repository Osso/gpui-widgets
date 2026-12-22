//! Small text pieces.

use gpui_kit::{Div, FontWeight, Hsla, ParentElement as _, SharedString, Styled as _, div, px};
use gpui_kit::{black, white};

use crate::{Palette, dp};

/// `text` cut into metal. GPUI has no text shadow, so a shaded copy sits one pixel off the
/// words: above them on dark metal, below them on light.
pub fn engraved(p: &Palette, text: impl Into<SharedString>, size: f32, color: Hsla) -> Div {
    let text = text.into();
    let (offset, shade) = if p.dark {
        (-1., black().opacity(0.7))
    } else {
        (1., white().opacity(0.9))
    };
    div()
        .relative()
        .text_size(dp(size))
        .text_color(color)
        .child(
            div()
                .absolute()
                .top(px(offset))
                .left_0()
                .size_full()
                .text_color(shade)
                .child(text.clone()),
        )
        .child(div().relative().child(text))
}

pub fn mono(p: &Palette, text: impl Into<SharedString>, color: Hsla) -> Div {
    div()
        .flex_none()
        .font_family(p.mono_font.clone())
        .font_weight(FontWeight::MEDIUM)
        .text_size(dp(11.))
        .line_height(dp(14.))
        .text_color(color)
        .child(text.into())
}

/// A small heading over a group.
pub fn overline(p: &Palette, text: impl Into<SharedString>) -> Div {
    div()
        .text_size(dp(11.))
        .line_height(dp(14.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(p.text_muted)
        .child(text.into())
}

pub fn meta(text: impl Into<SharedString>, color: Hsla) -> Div {
    div()
        .text_size(dp(12.))
        .line_height(dp(16.))
        .text_color(color)
        .child(text.into())
}

/// A key hint, as a small key cap.
pub fn kbd(p: &Palette, key: &str) -> Div {
    use crate::{Look, Metal as _, Tone};
    div()
        .flex()
        .flex_none()
        .justify_center()
        .min_w(dp(18.))
        .px(dp(5.))
        .py(dp(1.))
        .rounded(dp(4.))
        .key(p, Tone::Neutral, Look::Rest)
        .child(crate::icons::key_label(p, key, p.text))
}

/// A rounded label with a coloured dot.
pub fn pill(p: &Palette, label: impl Into<SharedString>, dot: Hsla) -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .gap(dp(6.))
        .pl(dp(7.))
        .pr(dp(9.))
        .py(dp(2.))
        .rounded_full()
        .bg(p.hover)
        .border_1()
        .border_color(p.border)
        .child(div().size(dp(6.)).rounded_full().bg(dot))
        .child(meta(label, p.text_secondary))
}
