//! Colour arithmetic behind the metal tones.

use gpui_kit::{Hsla, Rgba};

/// `amount` of the way from `from` to `to`, per RGB channel, keeping `from`'s alpha.
pub fn mix(from: Hsla, to: Hsla, amount: f32) -> Hsla {
    let (a, b) = (Rgba::from(from), Rgba::from(to));
    let channel = |a: f32, b: f32| a + (b - a) * amount;
    Rgba {
        r: channel(a.r, b.r),
        g: channel(a.g, b.g),
        b: channel(a.b, b.b),
        a: a.a,
    }
    .into()
}

fn luminance(color: Hsla) -> f32 {
    let rgb = Rgba::from(color);
    let linear = |channel: f32| {
        if channel <= 0.04045 {
            channel / 12.92
        } else {
            ((channel + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * linear(rgb.r) + 0.7152 * linear(rgb.g) + 0.0722 * linear(rgb.b)
}

/// The WCAG contrast ratio of two opaque colours, 1 to 21.
pub fn contrast(a: Hsla, b: Hsla) -> f32 {
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// `color`, moved toward white or black only as far as small text on `background` needs
/// (4.5:1).
pub fn readable(color: Hsla, background: Hsla) -> Hsla {
    const SMALL_TEXT: f32 = 4.5;
    let (white, black) = (gpui_kit::white(), gpui_kit::black());
    let end = if contrast(white, background) > contrast(black, background) {
        white
    } else {
        black
    };
    (0..=20)
        .map(|step| mix(color, end, step as f32 / 20.))
        .find(|candidate| contrast(*candidate, background) >= SMALL_TEXT)
        .unwrap_or(end)
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui_kit::rgb;

    #[test]
    fn contrast_runs_from_one_to_twenty_one() {
        let (white, black) = (gpui_kit::white(), gpui_kit::black());
        assert!((contrast(white, black) - 21.).abs() < 0.01);
        assert_eq!(contrast(white, white), 1.);
    }

    #[test]
    fn readable_lightens_blue_on_a_dark_plate_and_leaves_amber_alone() {
        let plate = rgb(0x43464b).into();
        let blue: Hsla = rgb(0x366ffb).into();
        assert!(contrast(blue, plate) < 4.5);
        assert!(contrast(readable(blue, plate), plate) >= 4.5);
        let amber: Hsla = rgb(0xe6b450).into();
        assert_eq!(readable(amber, plate), mix(amber, gpui_kit::white(), 0.));
    }
}
