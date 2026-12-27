//! The surfaces: bevelled plates and keys, and wells cut into them. Light falls from above.

use gpui_kit::{
    Background, BoxShadow, Hsla, Styled, black, linear_color_stop, linear_gradient, px, white,
};

use crate::color::{contrast, mix};
use crate::palette::Palette;

/// What a key is made of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    /// The one main action: the accent.
    Accent,
    Neutral,
    Danger,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Look {
    Rest,
    Hover,
    Pressed,
}

/// Metal surfaces for any styled element. Each sets the fill, the border colour and the
/// shadows, and leaves size, padding and radius to the element.
pub trait Metal: Styled + Sized {
    /// A bevelled card or dialog.
    fn plate(self, p: &Palette) -> Self {
        let (top, bottom) = plate_ends(p);
        let deep = if p.dark { 0.6 } else { 0.16 };
        self.border_1()
            .border_color(edge(p))
            .bg(vertical(top, bottom))
            .shadow(vec![
                drop(1., 2., 0., black().opacity(deep)),
                drop(8., 20., -6., black().opacity(deep)),
                inset(0., 0., 0.7, mix(top, white(), 0.12)),
                inset(1.2, 0., 0., white().opacity(shine(p) * 0.55)),
                inset(
                    -1.5,
                    0.,
                    0.,
                    black().opacity(if p.dark { 0.35 } else { 0.05 }),
                ),
            ])
    }

    /// A text field cut a little into the surface; `focused` colours its edge with the
    /// accent. No band around it: a message box has the focus nearly all the time.
    fn well(self, p: &Palette, focused: bool) -> Self {
        let border = if focused {
            mix(p.sunken, p.accent_mark(), 0.75)
        } else {
            black().opacity(if p.dark { 0.4 } else { 0.14 })
        };
        let depth = inset(
            1.,
            2.,
            0.,
            black().opacity(if p.dark { 0.25 } else { 0.06 }),
        );
        self.border_1()
            .border_color(border)
            .bg(p.sunken)
            .shadow(vec![depth])
    }

    /// The track of a switch or a segmented control: a shallow `well` filled with `floor`.
    fn groove(self, p: &Palette, floor: Hsla) -> Self {
        self.border_1()
            .border_color(edge(p))
            .bg(vertical(
                mix(floor, black(), if p.dark { 0.3 } else { 0.06 }),
                floor,
            ))
            .shadow(vec![
                lip(p),
                inset(2., 4., 0., black().opacity(if p.dark { 0.65 } else { 0.2 })),
            ])
    }

    /// A button's face.
    fn key(self, p: &Palette, tone: Tone, look: Look) -> Self {
        let level = if look == Look::Hover { 1. } else { 0. };
        let face = match look {
            Look::Pressed => {
                let (_, bottom) = key_ends(p, tone, 0.);
                vertical(mix(bottom, black(), 0.12), bottom)
            }
            Look::Rest | Look::Hover => key_fill(p, tone, level),
        };
        self.border_1()
            .border_color(key_edge(p, tone))
            .bg(face)
            .shadow(key_shadows(p, look))
    }

    /// `key` with the keyboard focus ring around it.
    fn key_focused(self, p: &Palette, tone: Tone) -> Self {
        let mut shadows = vec![ring(p)];
        shadows.extend(key_shadows(p, Look::Rest));
        self.key(p, tone, Look::Rest).shadow(shadows)
    }

    /// The selected row of a list: a raised bar tinted with the accent.
    fn selected_bar(self, p: &Palette) -> Self {
        let (top, bottom) = selected_ends(p);
        self.border_1()
            .border_color(edge(p))
            .bg(vertical(top, bottom))
            .shadow(vec![
                drop(
                    1.,
                    2.,
                    0.,
                    black().opacity(if p.dark { 0.45 } else { 0.14 }),
                ),
                inset(1., 0., 0., white().opacity(shine(p) * 0.8)),
                inset(
                    -1.,
                    0.,
                    0.,
                    black().opacity(if p.dark { 0.25 } else { 0.06 }),
                ),
            ])
    }
}

impl<E: Styled> Metal for E {}

/// A key's fill from at rest (`level` 0) to hovered (1), for a caller that eases it.
pub fn key_fill(p: &Palette, tone: Tone, level: f32) -> Background {
    let (top, bottom) = key_ends(p, tone, level);
    vertical(top, bottom)
}

/// The top and bottom of a key's face. Where words on it are light, the metal is only ever
/// darkened at rest, so they stay as readable as on the flat colour.
pub(crate) fn key_ends(p: &Palette, tone: Tone, level: f32) -> (Hsla, Hsla) {
    let shade =
        |base: Hsla, lift: f32, drop: f32| (mix(base, white(), lift), mix(base, black(), drop));
    match tone {
        Tone::Accent if accent_label(p).l < 0.5 => {
            shade(p.accent, 0.24 + 0.12 * level, 0.12 - 0.08 * level)
        }
        Tone::Accent => shade(p.accent, 0.08 * level, 0.17 - 0.08 * level),
        Tone::Danger => (
            mix(p.danger, black(), 0.12 - 0.08 * level),
            mix(p.danger, black(), 0.24 - 0.08 * level),
        ),
        Tone::Neutral if p.dark => (
            mix(p.raised, white(), 0.19 + 0.06 * level),
            mix(p.raised, white(), 0.07 + 0.05 * level),
        ),
        Tone::Neutral => (
            mix(p.raised, white(), 0.8),
            mix(p.raised, black(), 0.08 - 0.04 * level),
        ),
    }
}

/// The words on an accent key: `on_accent`, or black or white where the shell's scheme gives
/// a colour that is hard to read on its own accent, as Ayu Light's white on orange.
fn accent_label(p: &Palette) -> Hsla {
    const LARGE_TEXT: f32 = 3.;
    if contrast(p.on_accent, p.accent) >= LARGE_TEXT {
        p.on_accent
    } else if contrast(black(), p.accent) > contrast(white(), p.accent) {
        black()
    } else {
        white()
    }
}

/// Words and icons on a key.
pub(crate) fn key_text(p: &Palette, tone: Tone) -> Hsla {
    match tone {
        Tone::Accent => accent_label(p),
        Tone::Neutral => p.text,
        Tone::Danger => white(),
    }
}

pub(crate) fn plate_ends(p: &Palette) -> (Hsla, Hsla) {
    if p.dark {
        (mix(p.raised, white(), 0.07), mix(p.raised, black(), 0.06))
    } else {
        (mix(p.raised, white(), 0.8), mix(p.raised, black(), 0.03))
    }
}

pub(crate) fn selected_ends(p: &Palette) -> (Hsla, Hsla) {
    let (top, bottom) = plate_ends(p);
    (
        top.blend(p.accent.opacity(0.28)),
        bottom.blend(p.accent.opacity(0.2)),
    )
}

/// The keyboard focus ring, for something filled: a shadow is painted under the whole element,
/// so it would show through a clear one. That gets an accent border.
pub(crate) fn ring(p: &Palette) -> BoxShadow {
    let strength = if p.dark { 0.6 } else { 1. };
    drop(0., 0., 2., p.accent_mark().opacity(strength))
}

fn key_shadows(p: &Palette, look: Look) -> Vec<BoxShadow> {
    if look == Look::Pressed {
        return vec![
            lip(p),
            inset(2., 5., 0., black().opacity(if p.dark { 0.5 } else { 0.3 })),
        ];
    }
    let under = if p.dark { 0.6 } else { 0.22 };
    vec![
        drop(1., 2., 0., black().opacity(under)),
        inset(1., 0., 0., white().opacity(shine(p))),
        inset(
            -1.,
            0.,
            0.,
            black().opacity(if p.dark { 0.28 } else { 0.08 }),
        ),
    ]
}

fn key_edge(p: &Palette, tone: Tone) -> Hsla {
    match tone {
        Tone::Accent => mix(p.accent, black(), if p.dark { 0.6 } else { 0.35 }),
        Tone::Danger => mix(p.danger, black(), if p.dark { 0.65 } else { 0.35 }),
        Tone::Neutral => edge(p),
    }
}

fn edge(p: &Palette) -> Hsla {
    black().opacity(if p.dark { 0.65 } else { 0.2 })
}

/// How bright the light along a top edge is.
fn shine(p: &Palette) -> f32 {
    if p.dark { 0.2 } else { 0.9 }
}

/// The light caught by the lower rim of something cut in.
fn lip(p: &Palette) -> BoxShadow {
    drop(1., 0., 0., white().opacity(if p.dark { 0.14 } else { 0.8 }))
}

fn vertical(top: Hsla, bottom: Hsla) -> Background {
    linear_gradient(
        180.,
        linear_color_stop(top, 0.),
        linear_color_stop(bottom, 1.),
    )
}

fn drop(down: f32, blur: f32, spread: f32, color: Hsla) -> BoxShadow {
    BoxShadow::new(px(0.), px(down), color)
        .blur_radius(px(blur))
        .spread_radius(px(spread))
}

fn inset(down: f32, blur: f32, spread: f32, color: Hsla) -> BoxShadow {
    drop(down, blur, spread, color).inset()
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui_kit::rgb;

    fn palette(dark: bool, accent: u32, on_accent: u32) -> Palette {
        let pick = |on_dark: u32, on_light: u32| rgb(if dark { on_dark } else { on_light }).into();
        Palette {
            dark,
            raised: pick(0x2b2d30, 0xffffff),
            sunken: pick(0x111214, 0xf0f0f1),
            hover: pick(0x3a3c40, 0xeeeeee),
            border: pick(0x3a3c40, 0xdddddd),
            text: pick(0xdfe1e5, 0x17161c),
            text_secondary: pick(0xb8babe, 0x45434d),
            text_muted: pick(0x8e9093, 0x75737e),
            accent: rgb(accent).into(),
            on_accent: rgb(on_accent).into(),
            danger: rgb(0xdb5c5c).into(),
            mono_font: "Liberation Mono".into(),
        }
    }

    /// Noctalia's amber and pi's blue, in dark and light.
    fn palettes() -> [Palette; 4] {
        [
            palette(true, 0xe6b450, 0x0b0e14),
            palette(true, 0x366ffb, 0xffffff),
            palette(false, 0xe6b450, 0x0b0e14),
            palette(false, 0x366ffb, 0xffffff),
        ]
    }

    #[test]
    fn metal_never_makes_words_on_the_accent_harder_to_read_than_the_flat_accent_does() {
        for p in palettes() {
            let floor = contrast(p.on_accent, p.accent).min(4.5) - 0.01;
            let (top, bottom) = key_ends(&p, Tone::Accent, 0.);
            assert!(contrast(p.on_accent, top) >= floor, "{p:?} top");
            assert!(contrast(p.on_accent, bottom) >= floor, "{p:?} bottom");
        }
    }

    #[test]
    fn a_label_the_scheme_makes_unreadable_on_its_accent_is_replaced() {
        let ayu_light = palette(false, 0xff8f40, 0xf8f9fa);
        let (top, bottom) = key_ends(&ayu_light, Tone::Accent, 0.);
        for end in [top, bottom] {
            assert!(contrast(key_text(&ayu_light, Tone::Accent), end) >= 4.5);
        }
        let blue = palette(false, 0x366ffb, 0xffffff);
        assert_eq!(key_text(&blue, Tone::Accent), white());
    }

    #[test]
    fn focus_marks_stand_out_on_a_light_page_and_keep_the_accent_on_a_dark_one() {
        let orange = palette(false, 0xff8f40, 0xf8f9fa);
        for page in [orange.raised, orange.sunken] {
            assert!(contrast(ring(&orange).color, page) >= 3.);
            assert!(contrast(orange.accent_mark(), page) >= 3.);
        }
        let amber = palette(true, 0xe6b450, 0x0b0e14);
        assert_eq!(amber.accent_mark(), amber.accent);
    }

    #[test]
    fn words_on_neutral_and_danger_keys_are_readable_at_mid_height() {
        for p in palettes() {
            for tone in [Tone::Neutral, Tone::Danger] {
                let (top, bottom) = key_ends(&p, tone, 0.);
                let ratio = contrast(key_text(&p, tone), mix(top, bottom, 0.5));
                assert!(ratio >= 4.5, "{tone:?} {ratio} dark={}", p.dark);
            }
        }
    }

    #[test]
    fn accent_text_is_readable_on_a_plate() {
        for p in palettes() {
            let (top, bottom) = plate_ends(&p);
            for end in [top, bottom] {
                assert!(contrast(p.accent_text(), end) >= 4.4, "dark={}", p.dark);
            }
        }
    }

    #[test]
    fn state_colors_are_readable_on_a_selected_bar() {
        for p in palettes() {
            let (top, bottom) = selected_ends(&p);
            let green = gpui_kit::rgb(0x00843a).into();
            let bright_green = gpui_kit::rgb(0x00c878).into();
            for color in [p.danger, p.accent, green, bright_green] {
                let text = p.text_on_selected_bar(color);
                for end in [top, bottom] {
                    let ratio = contrast(text, end);
                    assert!(ratio >= 4.5, "{ratio} dark={}", p.dark);
                }
            }
        }
    }
}
