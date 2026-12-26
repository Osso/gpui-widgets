use crate::{Palette, dp, meta, overline};
use gpui_kit::{AnyElement, FontWeight, div, prelude::*};
/// A flat group of rows: a line under the title and between the rows, no box. Rows have no
/// side padding, so their text is in line with the title.
pub fn group(t: &Palette, title: Option<&str>, rows: Vec<AnyElement>) -> AnyElement {
    let count = rows.len();
    let rows = rows
        .into_iter()
        .enumerate()
        .map(|(i, row)| {
            div()
                .when(i + 1 < count, |d| d.border_b_1().border_color(t.border))
                .child(row)
                .into_any_element()
        })
        .collect();
    group_divided(t, title, rows)
}

/// A group whose rows draw their own lines between them (`divided`): rows that slide while
/// another is dragged past them (`glide::slot`) take their line with them, instead of
/// sliding under one that stays.
pub fn group_divided(t: &Palette, title: Option<&str>, rows: Vec<AnyElement>) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .gap(dp(8.))
        .children(title.map(|title| overline(t, title.to_uppercase())))
        .child(
            div()
                .flex()
                .flex_col()
                .border_t_1()
                .border_color(t.border)
                .children(rows),
        )
        .into_any_element()
}

/// A row of a `group_divided`, with the line above it when `lined` (none above the first:
/// `glide::lined` for a row that can be dragged).
pub fn divided(t: &Palette, lined: bool, row: impl IntoElement) -> gpui_kit::Div {
    div()
        .w_full()
        .when(lined, |d| d.border_t_1().border_color(t.border))
        .child(row)
}

/// A row: label and explanation on the left, the control on the right.
pub fn row(t: &Palette, label: &str, detail: &str, control: impl IntoElement) -> AnyElement {
    row_with(
        t,
        div()
            .font_weight(FontWeight::MEDIUM)
            .child(label.to_string())
            .into_any_element(),
        detail,
        control,
    )
}
pub fn row_with(
    t: &Palette,
    label: AnyElement,
    detail: &str,
    control: impl IntoElement,
) -> AnyElement {
    div()
        .flex()
        // When the text would get narrower than it reads well beside the control (a narrow
        // window, a wide Select or field), the control goes under it and the text takes the
        // whole width. Switches and small Selects stay beside it.
        .flex_wrap()
        .items_center()
        .gap_x(dp(16.))
        .gap_y(dp(10.))
        // One height for every row of a group, whatever its control.
        .min_h(dp(48.))
        .py(dp(10.))
        .child(
            div()
                .flex_grow(1.)
                .flex_basis(dp(ROW_TEXT_MIN))
                .min_w(dp(0.))
                .flex()
                .flex_col()
                .gap(dp(2.))
                .child(label)
                .when(!detail.is_empty(), |d| {
                    d.child(meta(detail.to_string(), t.text_muted))
                }),
        )
        .child(control)
        .into_any_element()
}

/// The narrowest a row's text gets beside its control before the control goes under it.
pub const ROW_TEXT_MIN: f32 = 240.;
