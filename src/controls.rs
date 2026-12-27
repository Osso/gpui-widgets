//! Switches, segmented controls and list rows.

use std::rc::Rc;

use gpui_kit::base::{Button as BaseButton, Switch as BaseSwitch};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    AnyElement, App, ClickEvent, Div, ElementId, FontWeight, InteractiveElement, IntoElement,
    ParentElement as _, RenderOnce, Role, SharedString, Stateful, StatefulInteractiveElement as _,
    Styled, Window, black, div, px, rgb,
};

use crate::metal::ring;
use crate::{Look, Metal as _, Palette, Tone, dp, mix};

/// An on/off switch. The app keeps the value and draws it back through `checked`.
#[derive(IntoElement)]
pub struct Switch {
    base: BaseSwitch,
    palette: Option<Palette>,
    checked: bool,
    disabled: bool,
}

impl gpui_kit::Styled for Switch {
    fn style(&mut self) -> &mut gpui_kit::StyleRefinement {
        self.base.style()
    }
}

impl Switch {
    pub fn track_focus(mut self, focus: &gpui_kit::FocusHandle) -> Self {
        self.base = self.base.track_focus(focus);
        self
    }

    pub fn tab_stop(mut self, enabled: bool) -> Self {
        self.base = self.base.tab_stop(enabled);
        self
    }

    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            base: BaseSwitch::new(id),
            palette: None,
            checked: false,
            disabled: false,
        }
    }

    pub fn palette(mut self, palette: &Palette) -> Self {
        self.palette = Some(palette.clone());
        self
    }

    pub fn checked(mut self, checked: bool) -> Self {
        self.checked = checked;
        self.base = self.base.checked(checked);
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self.base = self.base.disabled(disabled);
        self
    }

    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.base = self.base.accessibility_label(label);
        self
    }

    /// Called with the value the switch should take.
    pub fn on_change(
        mut self,
        handler: impl Fn(bool, &ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.base = self.base.on_change(handler);
        self
    }
}

impl RenderOnce for Switch {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = self.palette.unwrap_or_else(|| Palette::of(cx));
        let floor = if self.checked {
            mix(p.accent, black(), 0.1)
        } else {
            p.sunken
        };
        let around = ring(&p);
        self.base
            .flex()
            .flex_none()
            .items_center()
            .w(dp(38.))
            .h(dp(22.))
            .px(dp(1.5))
            .rounded_full()
            .groove(&p, floor)
            .when(self.checked, |track| track.justify_end())
            .when(self.disabled, |track| track.opacity(0.45))
            .when(!self.disabled, |track| track.cursor_pointer())
            .focus_visible(move |style| style.shadow(vec![around]))
            .child(knob())
    }
}

/// Bright metal in every palette, so it stands out from both tracks.
fn knob() -> Div {
    use gpui_kit::{BoxShadow, linear_color_stop, linear_gradient};
    let (top, bottom) = (rgb(0xffffff), rgb(0xa4a8ae));
    div()
        .size(dp(17.))
        .rounded_full()
        .border_1()
        .border_color(black().opacity(0.4))
        .bg(linear_gradient(
            180.,
            linear_color_stop(top, 0.),
            linear_color_stop(bottom, 1.),
        ))
        .shadow(vec![
            BoxShadow::new(px(0.), px(2.), black().opacity(0.5)).blur_radius(px(4.)),
        ])
}

/// One choice out of a few: a groove with the picked option raised in it.
pub fn segmented<T: Copy + PartialEq + 'static>(
    id: &'static str,
    p: &Palette,
    options: impl IntoIterator<Item = (T, SharedString)>,
    picked: T,
    pick: impl Fn(T, &mut Window, &mut App) + 'static,
) -> Div {
    let pick = Rc::new(pick);
    div()
        .flex()
        .p(dp(GROOVE_PADDING))
        .rounded(dp(8.))
        .groove(p, p.sunken)
        .children(
            options
                .into_iter()
                .enumerate()
                .map(|(index, (value, label))| {
                    let pick = pick.clone();
                    segment((id, index).into(), p, label, value == picked)
                        .on_click(move |_, window, cx| pick(value, window, cx))
                }),
        )
}

/// The width `segmented` takes for `labels`, in design points, to choose another control
/// where it does not fit. `measure` gives the width of a text in medium weight at a size.
pub fn segmented_width<'a>(
    labels: impl IntoIterator<Item = &'a str>,
    measure: impl Fn(&str, f32) -> f32,
) -> f32 {
    let options: f32 = labels
        .into_iter()
        .map(|label| measure(label, SEGMENT_TEXT).ceil() + 2. * (SEGMENT_PADDING + 1.))
        .sum();
    options + 2. * (GROOVE_PADDING + 1.)
}

const GROOVE_PADDING: f32 = 3.;
const SEGMENT_PADDING: f32 = 12.;
const SEGMENT_TEXT: f32 = 13.;

fn segment(id: ElementId, p: &Palette, label: SharedString, on: bool) -> BaseButton {
    let (hover, around) = (p.hover, p.accent_mark());
    let pressed = p.clone();
    BaseButton::new(id)
        .role(Role::RadioButton)
        .accessibility_label(label.clone())
        .selected(on)
        .aria_toggled(on.into())
        .aria_selected(on)
        .cursor_pointer()
        .flex()
        .flex_1()
        .items_center()
        .justify_center()
        .h(dp(26.))
        .px(dp(SEGMENT_PADDING))
        .rounded(dp(6.))
        .border_1()
        .border_color(gpui_kit::transparent_black())
        .text_size(dp(SEGMENT_TEXT))
        .font_weight(FontWeight::MEDIUM)
        .whitespace_nowrap()
        .text_color(if on { p.text } else { p.text_secondary })
        .when(on, |option| option.key(p, Tone::Neutral, Look::Rest))
        .when(!on, |option| option.hover(move |style| style.bg(hover)))
        .active(move |style| style.key(&pressed, Tone::Neutral, Look::Pressed))
        .on_any_mouse_down(|_, window, _| window.prevent_default())
        .focus_visible(move |style| style.border_color(around))
        .child(label)
}

/// A selectable list or sidebar row; the caller sets its height and content.
///
/// `label` names the row for accessibility. Its role is a list option; set another with
/// `.role(..)` where the row is a link, a tab or a button.
pub fn list_row(
    id: impl Into<ElementId>,
    p: &Palette,
    label: impl Into<SharedString>,
    selected: bool,
) -> Stateful<Div> {
    let hover = p.hover;
    div()
        .id(id)
        .flex()
        .items_center()
        .rounded(dp(6.))
        .border_1()
        .border_color(gpui_kit::transparent_black())
        .role(Role::ListBoxOption)
        .aria_label(label)
        .aria_selected(selected)
        .when(selected, |row| row.selected_bar(p))
        .when(!selected, |row| row.hover(move |style| style.bg(hover)))
}

/// A place to go to, in an app's sidebar or in the settings: its icon and its name.
/// `on` is the place shown. The app adds `on_click`, and a [`nav_count`] as the last child.
pub fn nav_row(
    id: impl Into<ElementId>,
    p: &Palette,
    label: impl Into<SharedString>,
    icon: &str,
    on: bool,
) -> BaseButton {
    let label = label.into();
    let tint = if on {
        p.accent_text()
    } else {
        p.text_secondary
    };
    nav_frame(id, p, label.clone(), on)
        .justify_start()
        .child(crate::icon(icon, NAV_ICON, tint))
        .child(nav_label(label, None))
}

/// The size of the icon of a [`nav_row`].
pub const NAV_ICON: f32 = 16.;

/// The side padding of a [`nav_look`] row. With its border of 1, the content starts at 10, in
/// line with a section title there. A row further in has `.pl(dp(NAV_PAD + indent))`.
pub const NAV_PAD: f32 = 9.;

/// The look of a [`nav_row`] for a row of the app's own: one that is dragged or dropped on,
/// starts further in (`.pl(..)` after this), or shows a picture or a coloured icon. Its
/// children are the picture or icon ([`NAV_ICON`]), a [`nav_label`] and a [`nav_count`].
pub fn nav_look<E: Styled + InteractiveElement + FluentBuilder>(
    row: E,
    p: &Palette,
    on: bool,
) -> E {
    let hover = p.hover;
    row.cursor_pointer()
        .flex()
        .flex_none()
        .items_center()
        .gap(dp(10.))
        .h(dp(30.))
        .px(dp(NAV_PAD))
        .rounded(dp(8.))
        .border_1()
        .border_color(gpui_kit::transparent_black())
        .text_size(dp(13.))
        // The base button's own line is only as tall as the text, and the label is clipped to it.
        .line_height(gpui_kit::relative(crate::LINE))
        .text_color(if on { p.text } else { p.text_secondary })
        .when(on, |row| {
            row.selected_bar(p).font_weight(FontWeight::MEDIUM)
        })
        .when(!on, |row| row.hover(move |style| style.bg(hover)))
}

/// The name in a [`nav_look`] row, cut with … when it is long, and `after` just after its
/// words (an arrow that folds the rows under it).
pub fn nav_label(label: impl Into<SharedString>, after: Option<AnyElement>) -> Div {
    div()
        .flex_1()
        .min_w_0()
        .flex()
        .items_center()
        .gap(dp(4.))
        .child(div().min_w_0().truncate().child(label.into()))
        .children(after)
}

/// How many wait in a place, at the end of its row.
pub fn nav_count(p: &Palette, count: impl Into<SharedString>, on: bool) -> Div {
    let color = if on { p.accent_text() } else { p.text_muted };
    crate::mono(p, count, color)
}

/// A [`nav_row`] without its content.
pub(crate) fn nav_frame(
    id: impl Into<ElementId>,
    p: &Palette,
    label: SharedString,
    on: bool,
) -> BaseButton {
    let around = p.accent_mark();
    let button = BaseButton::new(id)
        .accessibility_label(label)
        .selected(on)
        .aria_selected(on);
    nav_look(button, p, on).focus_visible(move |style| style.border_color(around))
}
