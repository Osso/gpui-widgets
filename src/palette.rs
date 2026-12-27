//! The colours the widgets are drawn in.

use gpui_kit::{App, Global, Hsla, SharedString};

use crate::color::{contrast, readable};
use crate::metal::{plate_ends, selected_ends};

/// The colours of one surface. Everything else (metal tones, edges) is worked
/// out from these, so a widget follows the app's accent and light or dark mode.
#[derive(Clone, Debug, PartialEq)]
pub struct Palette {
    pub dark: bool,
    /// Cards and dialogs, before they are bevelled.
    pub raised: Hsla,
    /// Inputs and tracks, cut into a surface.
    pub sunken: Hsla,
    /// A row or quiet button under the pointer.
    pub hover: Hsla,
    pub border: Hsla,
    pub text: Hsla,
    pub text_secondary: Hsla,
    pub text_muted: Hsla,
    pub accent: Hsla,
    /// Words and icons on `accent`.
    pub on_accent: Hsla,
    pub danger: Hsla,
    pub mono_font: SharedString,
}

impl Global for Palette {}

impl Palette {
    /// Makes this the palette of every widget not given its own, in place of
    /// gpui-component's theme.
    pub fn install(self, cx: &mut App) {
        cx.set_global(self);
    }

    /// The installed palette, or else the colours of gpui-component's active theme.
    pub fn of(cx: &App) -> Self {
        #[cfg(feature = "component")]
        return cx
            .try_global::<Self>()
            .cloned()
            .unwrap_or_else(|| Self::from_theme(cx));
        #[cfg(not(feature = "component"))]
        return cx.global::<Self>().clone();
    }

    /// The accent as small text on a card: lighter or darker where the plain accent would
    /// be hard to read.
    pub fn accent_text(&self) -> Hsla {
        let (top, bottom) = plate_ends(self);
        let hardest = if self.dark { top } else { bottom };
        readable(self.accent, hardest)
    }

    /// `color` as small text on a selected row (`Metal::selected_bar`), such as a red state name.
    pub fn text_on_selected_bar(&self, color: Hsla) -> Hsla {
        let (top, bottom) = selected_ends(self);
        // The tint can make either end the harder one.
        let opposite = if self.dark {
            gpui_kit::white()
        } else {
            gpui_kit::black()
        };
        let top_is_harder = contrast(opposite, top) < contrast(opposite, bottom);
        readable(color, if top_is_harder { top } else { bottom })
    }

    /// The accent as a focus border, a text cursor or another thin mark. On a light page the
    /// plain accent can be too pale for one (Ayu Light's orange); on a dark page it is not.
    pub fn accent_mark(&self) -> Hsla {
        if self.dark {
            self.accent
        } else {
            self.accent_text()
        }
    }

    #[cfg(feature = "component")]
    fn from_theme(cx: &App) -> Self {
        use gpui_kit::component::ActiveTheme as _;
        let theme = cx.theme();
        let dark = theme.is_dark();
        let deepest = if dark {
            gpui_kit::black()
        } else {
            theme.foreground
        };
        Self {
            dark,
            raised: theme.group_box,
            sunken: crate::mix(
                theme.colors.background,
                deepest,
                if dark { 0.28 } else { 0.03 },
            ),
            hover: theme.foreground.opacity(0.08),
            border: theme.border,
            text: theme.foreground,
            text_secondary: crate::mix(theme.foreground, theme.colors.background, 0.2),
            text_muted: theme.muted_foreground,
            accent: theme.primary,
            on_accent: theme.primary_foreground,
            danger: theme.danger,
            mono_font: theme.mono_font_family.clone(),
        }
    }
}
