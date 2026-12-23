//! The settings every app has: pages beside a list of them, the highlight and the interface
//! size. The app keeps the values, applies them and adds rows and pages of its own. The
//! Shortcuts page is [`crate::ShortcutsPage`].

use std::rc::Rc;

use gpui_kit::base::Button as BaseButton;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, ClickEvent, Div, FocusHandle, FontWeight, Hsla, InteractiveElement as _,
    IntoElement, ParentElement, Pixels, RenderOnce, Role, ScrollHandle, SharedString,
    StatefulInteractiveElement as _, Styled as _, Window, div, relative, transparent_black,
};
use serde::{Deserialize, Serialize};

use crate::metal::ring;
use crate::{Button, Look, Metal as _, Palette, Tone, dp, icon, kbd, row};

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

/// A page in the list of [`SettingsPanel`].
pub struct SettingsPage<T> {
    pub id: T,
    pub label: SharedString,
    icon: SharedString,
    trailing: Option<AnyElement>,
    focus: Option<FocusHandle>,
}

impl<T> SettingsPage<T> {
    /// `icon` is a name for [`icon`]. The common pages have the same one in every app:
    /// General "sliders-horizontal", Appearance "sun", Shortcuts "keyboard",
    /// Notifications "bell", About "info".
    pub fn new(id: T, label: impl Into<SharedString>, icon: impl Into<SharedString>) -> Self {
        Self {
            id,
            label: label.into(),
            icon: icon.into(),
            trailing: None,
            focus: None,
        }
    }

    /// After the label: a chevron, where the one page shown opens a menu of them all.
    pub fn trailing(mut self, element: impl IntoElement) -> Self {
        self.trailing = Some(element.into_any_element());
        self
    }

    /// For an app that moves the keyboard focus through the list itself.
    pub fn track_focus(mut self, focus: &FocusHandle) -> Self {
        self.focus = Some(focus.clone());
        self
    }
}

/// Below this width, at the interface's own scale, the list goes above the content.
const NARROW: f32 = 610.;

type Pick<T> = Rc<dyn Fn(T, &mut Window, &mut App)>;

/// The list of pages, and the picked one's groups (its children) scrolling beside it. It
/// fills its parent.
#[derive(IntoElement)]
pub struct SettingsPanel<T: Copy + PartialEq + 'static> {
    pages: Vec<SettingsPage<T>>,
    picked: T,
    pick: Pick<T>,
    done: Option<Button>,
    scroll: Option<ScrollHandle>,
    width: Option<Pixels>,
    content: Vec<AnyElement>,
}

impl<T: Copy + PartialEq + 'static> SettingsPanel<T> {
    pub fn new(
        pages: Vec<SettingsPage<T>>,
        picked: T,
        pick: impl Fn(T, &mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            pages,
            picked,
            pick: Rc::new(pick),
            done: None,
            scroll: None,
            width: None,
            content: Vec::new(),
        }
    }

    /// Settings cover the whole window, the app's sidebar too; `label` ("Done"), at the right
    /// end of the title's line, closes them.
    pub fn done(
        mut self,
        label: impl Into<SharedString>,
        close: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        let done = Button::new("settings-done").small().label(label);
        self.done = Some(done.on_click(close));
        self
    }

    /// Moves and reads how far the content is scrolled. Give each page its own handle.
    pub fn track_scroll(mut self, scroll: &ScrollHandle) -> Self {
        self.scroll = Some(scroll.clone());
        self
    }

    /// How wide the panel is, where it has less than the whole window: in a browser's tab.
    pub fn width(mut self, width: Pixels) -> Self {
        self.width = Some(width);
        self
    }
}

impl<T: Copy + PartialEq + 'static> ParentElement for SettingsPanel<T> {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.content.extend(elements);
    }
}

impl<T: Copy + PartialEq + 'static> RenderOnce for SettingsPanel<T> {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = Palette::of(cx);
        let width = self.width.unwrap_or(window.viewport_size().width);
        let narrow = width < dp(NARROW).to_pixels(window.rem_size());
        let at = self.pages.iter().position(|page| page.id == self.picked);
        let title = at
            .map(|at| self.pages[at].label.clone())
            .unwrap_or_default();
        let (picked, pick) = (self.picked, self.pick);
        let list = self.pages.into_iter().enumerate().map(|(index, page)| {
            let (id, pick) = (page.id, pick.clone());
            page_button(&p, index, page, id == picked)
                .on_click(move |_, window, cx| pick(id, window, cx))
        });
        let list = div()
            .id("settings-pages")
            .flex()
            .flex_none()
            .gap(dp(2.))
            .p(dp(12.))
            .border_color(p.border)
            .map(|pages| {
                if narrow {
                    pages.w_full().flex_wrap().border_b_1()
                } else {
                    let column = pages.h_full().w(dp(200.)).flex_col();
                    column.overflow_y_scroll().border_r_1()
                }
            })
            .children(list);
        let title_line = div()
            .flex()
            .items_center()
            .justify_between()
            .gap(dp(12.))
            .min_h(dp(32.))
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .text_size(dp(20.))
                    .line_height(relative(crate::LINE))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(title),
            )
            .children(self.done);
        // Each page scrolls on its own.
        let content = div()
            .id(("settings-content", at.unwrap_or_default()))
            .flex_1()
            .min_w_0()
            .min_h_0()
            .overflow_y_scroll()
            .when_some(self.scroll, |content, scroll| content.track_scroll(&scroll))
            .child(
                div()
                    .w_full()
                    .max_w(dp(720.))
                    .mx_auto()
                    .flex()
                    .flex_col()
                    .gap(dp(20.))
                    .p(dp(if narrow { 16. } else { 24. }))
                    .child(title_line)
                    .children(self.content),
            );
        div()
            .size_full()
            .min_h_0()
            .flex()
            .when(narrow, |panel| panel.flex_col())
            .text_color(p.text)
            .child(list)
            .child(content)
    }
}

fn page_button<T>(p: &Palette, index: usize, page: SettingsPage<T>, on: bool) -> BaseButton {
    let (hover, around) = (p.hover, ring(p));
    BaseButton::new(("settings-page", index))
        .role(Role::Tab)
        .when_some(page.focus, |button, focus| button.track_focus(&focus))
        .accessibility_label(page.label.clone())
        .selected(on)
        .aria_selected(on)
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
        // The base button's own line is only as tall as the text, and the label is clipped to it.
        .line_height(relative(crate::LINE))
        .text_color(if on { p.text } else { p.text_secondary })
        .when(on, |button| {
            button.selected_bar(p).font_weight(FontWeight::MEDIUM)
        })
        .when(!on, |button| button.hover(move |style| style.bg(hover)))
        .focus_visible(move |style| style.shadow(vec![around]))
        .child(icon(
            &page.icon,
            18.,
            if on {
                p.accent_text()
            } else {
                p.text_secondary
            },
        ))
        .child(div().min_w_0().truncate().child(page.label))
        .children(page.trailing)
}

/// The bottom of an app's sidebar: [`settings_entry`] below a line, always in view under the
/// scrolling rows. What else the app keeps there goes in it too.
pub fn sidebar_footer(p: &Palette) -> Div {
    div()
        .flex()
        .flex_col()
        .flex_none()
        .gap(dp(4.))
        .p(dp(10.))
        .border_t_1()
        .border_color(p.border)
}

/// `label` ("Settings") and its `key`, the same row in every app's [`sidebar_footer`]. The app
/// adds `on_click`. `compact` leaves the icon, for a sidebar of icons.
pub fn settings_entry(
    p: &Palette,
    label: impl Into<SharedString>,
    key: impl Into<SharedString>,
    compact: bool,
) -> BaseButton {
    let (label, key) = (label.into(), key.into());
    let (hover, around) = (p.hover, ring(p));
    let entry = BaseButton::new("sidebar-settings")
        .accessibility_label(label.clone())
        .flex()
        .flex_none()
        .items_center()
        .w_full()
        .gap(dp(10.))
        .h(dp(34.))
        .px(dp(10.))
        .rounded(dp(6.))
        .border_1()
        .border_color(transparent_black())
        .text_size(dp(14.))
        .line_height(relative(crate::LINE))
        .text_color(p.text)
        .hover(move |style| style.bg(hover))
        .focus_visible(move |style| style.shadow(vec![around]))
        .child(icon("settings", 18., p.text_secondary));
    if compact {
        let tip = crate::tooltip::tip(p, label, key);
        return entry.justify_center().tooltip(tip);
    }
    entry
        .justify_start()
        .child(div().flex_1().min_w_0().truncate().child(label))
        .when(!key.is_empty(), |entry| entry.child(kbd(p, &key)))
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
        .aria_toggled(on.into())
        .aria_selected(on)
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
