//! The metal button. Same builder calls as gpui-component's, so an app swaps the import.

use gpui_kit::base::{Button as BaseButton, Disableable, Selectable};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, ClickEvent, ElementId, FocusHandle, FontWeight, InteractiveElement,
    Interactivity, IntoElement, ParentElement, Refineable as _, RenderOnce, SharedString,
    StatefulInteractiveElement as _, StyleRefinement, Styled, Window, div, relative,
};
use smallvec::SmallVec;

use crate::metal::{key_text, ring};
use crate::{ButtonKind, Look, Metal as _, OwnPress as _, Palette, Tone, dp, icon, kbd, tooltip};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Size {
    XSmall,
    Small,
    #[default]
    Medium,
    Large,
}

impl Size {
    /// Height, side padding, text size and radius, in design points.
    fn metrics(self) -> (f32, f32, f32, f32) {
        match self {
            Self::XSmall => (20., 6., 12., 4.),
            Self::Small => (24., 8., 13., 5.),
            Self::Medium => (32., 12., 14., 6.),
            Self::Large => (38., 16., 15., 7.),
        }
    }
}

#[derive(IntoElement)]
pub struct Button {
    base: BaseButton,
    style: StyleRefinement,
    palette: Option<Palette>,
    tone: Tone,
    /// No metal until hovered: toolbar and row buttons.
    ghost: bool,
    size: Size,
    icon: Option<AnyElement>,
    label: Option<SharedString>,
    children: SmallVec<[AnyElement; 1]>,
    caret: bool,
    /// One of a few choices, on or off (`option`).
    option: bool,
    tooltip: Option<SharedString>,
    named: bool,
}

impl Button {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            base: BaseButton::new(id),
            style: StyleRefinement::default(),
            palette: None,
            tone: Tone::Neutral,
            ghost: false,
            size: Size::default(),
            icon: None,
            label: None,
            children: SmallVec::new(),
            caret: false,
            option: false,
            tooltip: None,
            named: false,
        }
    }

    /// Draws in `palette` instead of the active theme's colours.
    pub fn palette(mut self, palette: &Palette) -> Self {
        self.palette = Some(palette.clone());
        self
    }

    /// The one main action of a view.
    pub fn primary(self) -> Self {
        self.tone(Tone::Accent)
    }

    pub fn secondary(self) -> Self {
        self.tone(Tone::Neutral)
    }

    pub fn danger(self) -> Self {
        self.tone(Tone::Danger)
    }

    /// Flat until hovered.
    pub fn ghost(mut self) -> Self {
        self.ghost = true;
        self
    }

    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self.ghost = false;
        self
    }

    pub fn xsmall(self) -> Self {
        self.size(Size::XSmall)
    }

    pub fn small(self) -> Self {
        self.size(Size::Small)
    }

    pub fn large(self) -> Self {
        self.size(Size::Large)
    }

    pub fn size(mut self, size: Size) -> Self {
        self.size = size;
        self
    }

    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Any element; it takes the button's text colour and size unless it sets its own.
    pub fn icon(mut self, icon: impl IntoElement) -> Self {
        self.icon = Some(icon.into_any_element());
        self
    }

    /// A down arrow after the label, for a button that opens a menu.
    pub fn dropdown_caret(mut self, caret: bool) -> Self {
        self.caret = caret;
        self
    }

    /// Shown on hover, and the accessible name of a button with no label.
    pub fn tooltip(mut self, text: impl Into<SharedString>) -> Self {
        self.tooltip = Some(text.into());
        self
    }

    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.base = self.base.accessibility_label(label);
        self.named = true;
        self
    }

    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.base = self.base.on_click(handler);
        self
    }

    pub fn track_focus(mut self, focus: &FocusHandle) -> Self {
        self.base = self.base.track_focus(focus);
        self
    }

    pub fn tab_stop(mut self, tab_stop: bool) -> Self {
        self.base = self.base.tab_stop(tab_stop);
        self
    }

    /// Held down: the menu it opens is showing, or its option is on.
    pub fn selected(mut self, selected: bool) -> Self {
        self.base = self.base.selected(selected);
        self
    }

    /// A choice that can be on or off, one of a wrapping row of them: tinted with a check mark
    /// while it is on. For the menu or panel a button opens, use `selected`.
    pub fn option(mut self, on: bool) -> Self {
        self.base = self.base.selected(on).aria_toggled(on.into());
        self.option = true;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.base = self.base.disabled(disabled);
        self
    }

    fn accessible_name(&self) -> Option<SharedString> {
        if self.named {
            return None;
        }
        self.label.clone().or_else(|| self.tooltip.clone())
    }
}

impl Styled for Button {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl InteractiveElement for Button {
    fn interactivity(&mut self) -> &mut Interactivity {
        self.base.interactivity()
    }
}

impl gpui_kit::StatefulInteractiveElement for Button {}

impl ParentElement for Button {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl Selectable for Button {
    fn selected(self, selected: bool) -> Self {
        Button::selected(self, selected)
    }

    fn is_selected(&self) -> bool {
        self.base.is_selected()
    }
}

impl Disableable for Button {
    fn disabled(self, disabled: bool) -> Self {
        Button::disabled(self, disabled)
    }
}

/// A button face for views that supply their own id and interaction handlers.
pub fn button(p: &Palette, kind: ButtonKind, label: &str, key: Option<&str>) -> gpui_kit::Div {
    let tone = if matches!(kind, ButtonKind::Primary) {
        Tone::Accent
    } else {
        Tone::Neutral
    };
    faced(
        div(),
        p,
        tone,
        matches!(kind, ButtonKind::Ghost),
        false,
        Size::Medium,
        false,
    )
    .cursor_pointer()
    .own_press()
    .on_any_mouse_down(|_, window, _| window.prevent_default())
    .child(button_label(label.to_owned().into()))
    .children(key.map(|key| kbd(p, key)))
}

fn button_label(label: SharedString) -> gpui_kit::Div {
    div().min_w_0().truncate().child(label)
}

fn faced<E: InteractiveElement + Styled + gpui_kit::prelude::FluentBuilder>(
    base: E,
    p: &Palette,
    tone: Tone,
    ghost: bool,
    held: bool,
    size: Size,
    icon_only: bool,
) -> E {
    let (height, padding, text, radius) = size.metrics();
    let base = base
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .gap(dp(6.))
        .h(dp(height))
        .rounded(dp(radius))
        .text_size(dp(text))
        .line_height(relative(crate::LINE))
        .font_weight(FontWeight::MEDIUM)
        .whitespace_nowrap()
        .map(|button| {
            if icon_only {
                button.w(dp(height))
            } else {
                button.px(dp(padding))
            }
        });
    let hovered = p.clone();
    if ghost {
        return base
            .text_color(p.text_secondary)
            .when(held, |button| button.bg(p.border))
            .hover(move |style| style.bg(hovered.hover).text_color(hovered.text));
    }
    let look = if held { Look::Pressed } else { Look::Rest };
    base.text_color(key_text(p, tone))
        .key(p, tone, look)
        .when(!held && tone != Tone::Accent, |button| {
            button.hover(move |style| style.key(&hovered, tone, Look::Hover))
        })
}

fn interactive(base: BaseButton, p: &Palette, tone: Tone, ghost: bool) -> BaseButton {
    let (pressed, focused) = (p.clone(), p.clone());
    if ghost {
        return base
            .active(move |style| style.bg(pressed.border))
            .focus_visible(move |style| style.shadow(vec![ring(&focused)]));
    }
    let hover = p.clone();
    let accent_hover = !base.is_selected() && tone == Tone::Accent;
    base.when(accent_hover, |button| {
        button.hover(move |style| style.key(&hover, tone, Look::Hover))
    })
    .active(move |style| style.key(&pressed, tone, Look::Pressed))
    .focus_visible(move |style| style.key_focused(&focused, tone))
}

/// The tint and check mark of an option that is on.
fn turned_on(button: BaseButton, p: &Palette, size: Size) -> BaseButton {
    let (_, _, text, _) = size.metrics();
    let (hovered, around) = (p.clone(), p.accent_mark());
    button
        .selected_bar(p)
        .hover(move |style| style.selected_bar(&hovered))
        .focus_visible(move |style| style.border_color(around))
        .child(icon("check", text, p.accent_text()))
}

impl RenderOnce for Button {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let name = self.accessible_name();
        let disabled = self.base.is_disabled();
        let p = self.palette.unwrap_or_else(|| Palette::of(cx));
        let held = self.base.is_selected();
        let icon_only = self.label.is_none() && self.children.is_empty();
        let description = if self.named || self.label.is_some() {
            self.tooltip.clone()
        } else {
            None
        };
        let tip = self.tooltip.map(|label| tooltip::tip(&p, label, ""));
        let on = self.option && held;
        let face = faced(
            self.base,
            &p,
            self.tone,
            self.ghost,
            held && !on,
            self.size,
            icon_only,
        );
        let mut button = interactive(face, &p, self.tone, self.ghost)
            .when(on, |button| turned_on(button, &p, self.size))
            .when(disabled, |button| button.opacity(0.45))
            .when(!disabled, |button| button.cursor_pointer())
            .on_any_mouse_down(|_, window, _| window.prevent_default())
            .when_some(name, |button, name| button.accessibility_label(name))
            .when_some(description, |button, text| button.aria_description(text))
            .when_some(tip, |button, tip| button.tooltip(tip))
            .children(self.icon)
            .children(self.label.map(button_label))
            .children(self.children)
            .when(self.caret, |button| button.child(div().child("▾")));
        button.style().refine(&self.style);
        button
    }
}

#[cfg(feature = "component")]
impl gpui_kit::component::menu::DropdownMenu for Button {}
