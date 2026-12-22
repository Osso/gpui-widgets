//! The settings every app has: pages beside a list of them, the highlight and the interface
//! size. The app keeps the values, applies them and adds rows and pages of its own. The
//! Shortcuts page is [`crate::ShortcutsPage`].

use std::rc::Rc;

use gpui_kit::base::Button as BaseButton;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, Div, FontWeight, Hsla, InteractiveElement as _, IntoElement,
    ParentElement as _, Role, SharedString, StatefulInteractiveElement as _, Styled as _, Window,
    div, transparent_black,
};
use serde::{Deserialize, Serialize};

use crate::metal::ring;
use crate::{Button, Look, Metal as _, Palette, Tone, dp, row};

/// Where the accent comes from.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Highlight {
    /// The desktop shell's.
    #[default]
    System,
    Blue,
}

impl Highlight {
    pub const ALL: [Self; 2] = [Self::System, Self::Blue];

    pub fn label(self) -> &'static str {
        match self {
            Self::System => "System",
            Self::Blue => "Blue",
        }
    }
}

/// The interface sizes on offer, in percent.
pub const INTERFACE_SIZES: [u16; 13] = [70, 75, 80, 85, 90, 95, 100, 105, 110, 115, 120, 125, 130];

/// A page in the list of [`settings_panel`].
pub struct SettingsPage<T> {
    pub id: T,
    pub label: SharedString,
    pub icon: Option<AnyElement>,
}

impl<T> SettingsPage<T> {
    pub fn new(id: T, label: impl Into<SharedString>) -> Self {
        Self {
            id,
            label: label.into(),
            icon: None,
        }
    }

    pub fn icon(mut self, icon: impl IntoElement) -> Self {
        self.icon = Some(icon.into_any_element());
        self
    }
}

/// The list of pages, and `content`, the picked one's groups, scrolling beside it. It fills
/// its parent.
pub fn settings_panel<T: Copy + PartialEq + 'static>(
    p: &Palette,
    pages: Vec<SettingsPage<T>>,
    picked: T,
    pick: impl Fn(T, &mut Window, &mut App) + 'static,
    content: impl IntoIterator<Item = AnyElement>,
) -> Div {
    let title = pages
        .iter()
        .find(|page| page.id == picked)
        .map(|page| page.label.clone());
    let pick = Rc::new(pick);
    let list = pages.into_iter().enumerate().map(|(index, page)| {
        let (id, pick) = (page.id, pick.clone());
        page_button(p, index, page, id == picked)
            .on_click(move |_, window, cx| pick(id, window, cx))
    });
    div()
        .size_full()
        .min_h_0()
        .flex()
        .text_color(p.text)
        .child(
            div()
                .id("settings-pages")
                .h_full()
                .w(dp(200.))
                .flex_none()
                .flex()
                .flex_col()
                .gap(dp(2.))
                .p(dp(12.))
                .overflow_y_scroll()
                .border_r_1()
                .border_color(p.border)
                .children(list),
        )
        .child(
            div()
                .id("settings-content")
                .h_full()
                .flex_1()
                .min_w_0()
                .overflow_y_scroll()
                .child(
                    div()
                        .w_full()
                        .max_w(dp(720.))
                        .mx_auto()
                        .flex()
                        .flex_col()
                        .gap(dp(20.))
                        .p(dp(24.))
                        .children(title.map(|title| {
                            div()
                                .text_size(dp(20.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(title)
                        }))
                        .children(content),
                ),
        )
}

fn page_button<T>(p: &Palette, index: usize, page: SettingsPage<T>, on: bool) -> BaseButton {
    let (hover, around) = (p.hover, ring(p));
    BaseButton::new(("settings-page", index))
        .role(Role::Tab)
        .accessibility_label(page.label.clone())
        .selected(on)
        .flex()
        .flex_none()
        .items_center()
        .justify_start()
        .gap(dp(10.))
        .h(dp(34.))
        .px(dp(10.))
        .rounded(dp(6.))
        .border_1()
        .border_color(transparent_black())
        .text_size(dp(14.))
        .text_color(if on { p.text } else { p.text_secondary })
        .when(on, |button| {
            button.selected_bar(p).font_weight(FontWeight::MEDIUM)
        })
        .when(!on, |button| button.hover(move |style| style.bg(hover)))
        .focus_visible(move |style| style.shadow(vec![around]))
        .children(page.icon)
        .child(div().min_w_0().truncate().child(page.label))
}

/// The accent, picked from `options`: each a value, its name and its colour.
pub fn highlight_row<T: Copy + PartialEq + 'static>(
    p: &Palette,
    detail: &str,
    options: impl IntoIterator<Item = (T, SharedString, Hsla)>,
    picked: T,
    pick: impl Fn(T, &mut Window, &mut App) + 'static,
) -> AnyElement {
    let pick = Rc::new(pick);
    let options = options
        .into_iter()
        .enumerate()
        .map(|(index, (value, label, color))| {
            let pick = pick.clone();
            swatch(p, index, label, color, value == picked)
                .on_click(move |_, window, cx| pick(value, window, cx))
        });
    let control = div()
        .flex()
        .flex_wrap()
        .gap(dp(2.))
        .p(dp(3.))
        .rounded(dp(8.))
        .groove(p, p.sunken)
        .children(options);
    row(p, "Highlight", detail, control)
}

fn swatch(p: &Palette, index: usize, label: SharedString, color: Hsla, on: bool) -> BaseButton {
    let (hover, around) = (p.hover, ring(p));
    BaseButton::new(("highlight", index))
        .role(Role::RadioButton)
        .accessibility_label(label.clone())
        .selected(on)
        .flex()
        .flex_none()
        .items_center()
        .gap(dp(7.))
        .h(dp(26.))
        .px(dp(10.))
        .rounded(dp(6.))
        .border_1()
        .border_color(transparent_black())
        .text_size(dp(13.))
        .font_weight(FontWeight::MEDIUM)
        .text_color(if on { p.text } else { p.text_secondary })
        .when(on, |option| option.key(p, Tone::Neutral, Look::Rest))
        .when(!on, |option| option.hover(move |style| style.bg(hover)))
        .on_any_mouse_down(|_, window, _| window.prevent_default())
        .focus_visible(move |style| style.shadow(vec![around]))
        .child(
            div()
                .size(dp(10.))
                .flex_none()
                .rounded_full()
                .border_1()
                .border_color(gpui_kit::black().opacity(0.35))
                .bg(color),
        )
        .child(label)
}

/// The interface size, moved through `sizes` (percent, smallest first). `text_scale` is the
/// desktop's, which multiplies it.
pub fn interface_size_row(
    p: &Palette,
    sizes: &[u16],
    size: u16,
    text_scale: f32,
    pick: impl Fn(u16, &mut Window, &mut App) + 'static,
) -> AnyElement {
    let smaller = sizes.iter().rev().find(|step| **step < size).copied();
    let larger = sizes.iter().find(|step| **step > size).copied();
    let pick = Rc::new(pick);
    let step = |id: &'static str, sign: &'static str, name: &'static str, to: Option<u16>| {
        let pick = pick.clone();
        Button::new(id)
            .palette(p)
            .small()
            .label(sign)
            .accessibility_label(name)
            .disabled(to.is_none())
            .on_click(move |_, window, cx| {
                if let Some(size) = to {
                    pick(size, window, cx);
                }
            })
    };
    let control = div()
        .flex()
        .flex_none()
        .items_center()
        .gap(dp(4.))
        .p(dp(3.))
        .rounded(dp(8.))
        .groove(p, p.sunken)
        .child(step("size-smaller", "−", "Smaller", smaller))
        .child(
            div()
                .w(dp(52.))
                .text_center()
                .text_size(dp(13.))
                .font_weight(FontWeight::MEDIUM)
                .child(format!("{size}%")),
        )
        .child(step("size-larger", "+", "Larger", larger));
    row(p, "Interface size", &size_detail(size, text_scale), control)
}

fn size_detail(size: u16, text_scale: f32) -> String {
    if (text_scale - 1.).abs() <= f32::EPSILON {
        return "Text, controls and icons together.".into();
    }
    let drawn = (f32::from(size) * text_scale).round();
    format!("The desktop's text scale applies too: {size}% draws at {drawn}%.")
}
