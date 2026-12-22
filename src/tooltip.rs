//! The tooltip bubble, with an optional key hint.

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyView, App, AppContext as _, Context, Div, IntoElement, ParentElement as _, Render,
    SharedString, Styled as _, Window, div,
};

use crate::{Metal as _, Palette, dp, kbd};

struct Tip {
    palette: Palette,
    label: SharedString,
    key: SharedString,
}

impl Render for Tip {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        // The padding keeps the bubble off the pointer.
        div()
            .pt(dp(6.))
            .child(bubble(&self.palette, &self.label, &self.key))
    }
}

/// Builds the tooltip `label` for an element's `tooltip`. An empty `key` shows no key hint.
pub fn tip(
    p: &Palette,
    label: impl Into<SharedString>,
    key: impl Into<SharedString>,
) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
    let (palette, label, key) = (p.clone(), label.into(), key.into());
    move |_, cx| {
        let tip = Tip {
            palette: palette.clone(),
            label: label.clone(),
            key: key.clone(),
        };
        cx.new(|_| tip).into()
    }
}

/// The bubble alone, for an app that places it in a window of its own.
pub fn bubble(p: &Palette, label: &SharedString, key: &SharedString) -> Div {
    div()
        .flex()
        .items_center()
        .gap(dp(8.))
        .pl(dp(10.))
        .pr(dp(if key.is_empty() { 10. } else { 6. }))
        .py(dp(5.))
        .rounded(dp(6.))
        .groove(p, p.sunken)
        .text_size(dp(12.))
        .line_height(dp(16.))
        .text_color(p.text)
        .child(div().whitespace_nowrap().child(label.clone()))
        .when(!key.is_empty(), |bubble| bubble.child(kbd(p, key)))
}
