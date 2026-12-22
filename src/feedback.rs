use crate::{Palette, dp, icon};
use gpui_kit::{AnimationExt, Div, Hsla, SharedString, div, prelude::*};
pub fn bar_fill(t: &Palette) -> gpui_kit::Background {
    t.accent_text().into()
}
/// A progress bar `height` tall, its fill moving smoothly from `from` to `to` (each done of
/// all; `id` names the bar), not jumping.
pub fn progress_bar(t: &Palette, id: &'static str, (from, to): (f32, f32), height: f32) -> Div {
    let (from, to) = (from.clamp(0., 1.), to.clamp(0., 1.));
    div()
        .w_full()
        .h(dp(height))
        .rounded_full()
        .bg(t.hover)
        .child(
            div()
                .h_full()
                .rounded_full()
                .bg(bar_fill(t))
                .with_animation(
                    gpui_kit::ElementId::NamedInteger(id.into(), u64::from(to.to_bits())),
                    gpui_kit::Animation::new(std::time::Duration::from_millis(1200))
                        .with_easing(gpui_kit::ease_in_out),
                    move |fill, delta| fill.w(gpui_kit::relative(from + (to - from) * delta)),
                ),
        )
}

/// Whether a loading line shows, and for how long. A load that is over quickly never shows
/// it (`SHOW_AFTER`), and one that shows stays a moment at least (`SHOWN_FOR`), so a fast
/// load does not flicker it on and off. Once the load is over, the bar finishes the pass it
/// is on, out past the right edge, and only then does the line go.
#[derive(Default)]
pub struct LoadingLine {
    /// Loading since then (whether shown yet or not).
    since: Option<std::time::Instant>,
    /// Shown since then; the bar's first pass began then too. Its position is worked out
    /// from this, never from an animation's own state, so nothing (a redraw, the line
    /// moving in the tree) sends it back to the start before it has crossed the line.
    shown: Option<std::time::Instant>,
    /// The load is over: the line goes then, when the bar's pass ends.
    until: Option<std::time::Instant>,
    /// Waits this long before it shows, when longer than `SHOW_AFTER` (`patient`).
    show_after: Option<std::time::Duration>,
}

/// How long a load runs before its line shows.
const SHOW_AFTER: std::time::Duration = std::time::Duration::from_millis(150);
/// How long a line that showed stays, however soon the load is over.
const SHOWN_FOR: std::time::Duration = std::time::Duration::from_millis(600);
/// How long the strip under the bar takes to fade in, and out at the end of the last pass.
const LINE_FADE: std::time::Duration = std::time::Duration::from_millis(250);
/// One pass of the bar, from wholly off the left edge to wholly off the right one.
const PASS: std::time::Duration = std::time::Duration::from_millis(1400);
/// The bar's width, as a share of the line's.
const BAR: f32 = 0.45;
/// How far past each edge a pass starts and ends, so the bar's slow start and end happen
/// out of sight and what shows of it moves evenly.
const PAST_EDGE: f32 = 0.15;

impl LoadingLine {
    /// A line that shows only for a load that takes a while (`after`): one where a quick
    /// switch (an account, a tab) should never flash it.
    pub fn patient(after: std::time::Duration) -> Self {
        LoadingLine {
            show_after: Some(after),
            ..Default::default()
        }
    }

    /// Whether it is showing (the bar is on the line).
    pub fn showing(&self) -> bool {
        self.shown.is_some()
    }

    /// Called each frame with whether something is loading now. True while a frame is
    /// wanted for the line to change (to show, or to stop showing) on its own. While the
    /// line shows, its animation asks for the frames.
    pub fn update(&mut self, loading: bool) -> bool {
        let now = std::time::Instant::now();
        if loading {
            // Back before the line went: it goes on, the bar on the same pass.
            self.until = None;
            let since = *self.since.get_or_insert(now);
            if self.shown.is_none() && since.elapsed() >= self.show_after.unwrap_or(SHOW_AFTER) {
                self.shown = Some(now);
            }
            return self.shown.is_none();
        }
        self.since = None;
        let Some(shown) = self.shown else {
            return false;
        };
        let until = match self.until {
            Some(until) => until,
            None if now.saturating_duration_since(shown) < SHOWN_FOR => return true,
            None => *self.until.insert(Self::pass_end(shown, now)),
        };
        if now >= until {
            self.shown = None;
            self.until = None;
        }
        false
    }

    /// When the pass the bar is on at `now` ends, with the bar wholly past the right edge.
    fn pass_end(origin: std::time::Instant, now: std::time::Instant) -> std::time::Instant {
        let passes = now.saturating_duration_since(origin).as_nanos() / PASS.as_nanos() + 1;
        origin + PASS * passes as u32
    }

    /// The bar's left edge at `now`, as a share of the line's width: it goes one way only,
    /// from past the left edge to past the right one, and a pass starts again only once
    /// the last one has wholly left the line.
    fn bar_left(origin: std::time::Instant, now: std::time::Instant) -> f32 {
        let pass = PASS.as_secs_f32();
        let p = (now.saturating_duration_since(origin).as_secs_f32() % pass) / pass;
        let eased = 0.5 - 0.5 * (std::f32::consts::PI * p).cos();
        let (from, to) = (-BAR - PAST_EDGE, 1. + PAST_EDGE);
        from + (to - from) * eased
    }

    /// The strip under the bar: it fades in as the line shows, and out as the last pass
    /// ends (the bar is past the edge by then).
    fn strip_opacity(
        shown: std::time::Instant,
        until: Option<std::time::Instant>,
        now: std::time::Instant,
    ) -> f32 {
        let fade = LINE_FADE.as_secs_f32();
        let fade_in = (now.saturating_duration_since(shown).as_secs_f32() / fade).min(1.);
        let fade_out = until.map_or(1., |at| {
            (at.saturating_duration_since(now).as_secs_f32() / fade).min(1.)
        });
        fade_in.min(fade_out)
    }

    /// The thin line on a toolbar's bottom border: a bar glides along it, from one edge to
    /// the other, while something loads. Placed just under the border, it takes no room:
    /// its 2pt strip lies over the border, so nothing below it moves and no gap shows.
    /// `id` names its animation.
    pub fn view(&self, t: &Palette, id: &'static str) -> Div {
        div().relative().flex_none().h_0().child(
            self.drawn(t, Some(t.border), id)
                .absolute()
                .bottom_0()
                .left_0()
                .right_0(),
        )
    }

    /// The bar alone, over a line drawn by what holds it (the Inbox zero horizon).
    pub fn bar_only(&self, t: &Palette, id: &'static str) -> Div {
        self.drawn(t, None, id)
    }

    fn drawn(&self, t: &Palette, strip: Option<Hsla>, id: &'static str) -> Div {
        let line = div().relative().flex_none().h(dp(2.)).overflow_hidden();
        let Some(shown) = self.shown else {
            return line;
        };
        let until = self.until;
        let border = strip.unwrap_or(gpui_kit::transparent_black());
        let color = t.accent_text();
        let fill = gpui_kit::linear_gradient(
            90.,
            gpui_kit::linear_color_stop(color.opacity(0.), 0.),
            gpui_kit::linear_color_stop(color, 1.),
        );
        line.child(div().absolute().inset_0().with_animation(
            id,
            // Only asks for a frame each time: where the bar is and how much the strip
            // shows come from the clock. Each frame draws the whole window, so no more
            // than 60 a second, smooth still on a 120 Hz display.
            gpui_kit::Animation::new(PASS).repeat().with_max_fps(60.),
            move |line, _| {
                let now = std::time::Instant::now();
                line.child(
                    div()
                        .absolute()
                        .inset_0()
                        .bg(border)
                        .opacity(Self::strip_opacity(shown, until, now)),
                )
                .child(
                    div()
                        .absolute()
                        .top_0()
                        .h_full()
                        .w(gpui_kit::relative(BAR))
                        .rounded_full()
                        .bg(fill)
                        .left(gpui_kit::relative(Self::bar_left(shown, now))),
                )
            },
        ))
    }
}

/// A soft box in `tone` with an alert icon, the message and `after` under it on the right
/// (a button): the error callout's look, still, for a warning that stays (an alias's mail
/// that may be treated as spam, in amber).
pub fn callout(
    t: &Palette,
    tone: gpui_kit::Hsla,
    message: impl Into<SharedString>,
    after: Option<gpui_kit::AnyElement>,
) -> gpui_kit::Div {
    div()
        // Read left to right wherever it sits, also in a centered column.
        .text_left()
        .flex()
        .items_start()
        .gap(dp(10.))
        .px(dp(12.))
        .py(dp(10.))
        .rounded(dp(10.))
        .bg(tone.opacity(0.1))
        .border_1()
        .border_color(tone.opacity(0.3))
        .child(div().pt(dp(1.)).child(icon("alert", 15., tone)))
        .child(
            div()
                .flex_1()
                .min_w(dp(0.))
                .flex()
                .flex_col()
                .gap(dp(8.))
                .child(
                    div()
                        .text_size(dp(12.5))
                        .line_height(dp(18.))
                        // Read from the left, even in a centred place (the welcome screen).
                        .text_left()
                        .text_color(t.text)
                        .child(sentence(message.into())),
                )
                .children(after.map(|after| div().flex().justify_end().child(after))),
        )
}

/// `text` starting with a capital, as a sentence does: an error's own words start lowercase
/// ("saving the sign-in to the system keychain: …"). Text that already does, or a script
/// without capitals, is left as it is.
pub fn sentence(text: SharedString) -> SharedString {
    let mut chars = text.chars();
    match chars.next() {
        Some(first) if first.is_lowercase() => {
            first.to_uppercase().chain(chars).collect::<String>().into()
        }
        _ => text,
    }
}

/// What went wrong, in a soft rose box with an alert icon (the Add account sheet, Settings ›
/// Privacy & Security › Contacts). It opens over a moment (its height and opacity) so what
/// holds it grows smoothly instead of jumping. `after`, if any, sits under the message on
/// the right (a button).
pub fn error_callout(
    t: &Palette,
    error: &SharedString,
    after: Option<gpui_kit::AnyElement>,
) -> gpui_kit::AnyElement {
    opening_callout(t, t.danger, error, after)
}

/// The error callout in amber: nothing failed, there is a choice to make first (a
/// certificate to use or trust, with its button under the message).
pub fn warning_callout(
    t: &Palette,
    warning: &SharedString,
    after: Option<gpui_kit::AnyElement>,
) -> gpui_kit::AnyElement {
    opening_callout(
        t,
        crate::readable(gpui_kit::rgb(0xc68616).into(), t.raised),
        warning,
        after,
    )
}

fn opening_callout(
    t: &Palette,
    tone: gpui_kit::Hsla,
    error: &SharedString,
    after: Option<gpui_kit::AnyElement>,
) -> gpui_kit::AnyElement {
    let callout = callout(t, tone, error.clone(), after);
    if crate::reduces_motion() {
        return callout.into_any_element();
    }
    // Each new message opens again (keyed by its text).
    let key = {
        use std::hash::{Hash, Hasher};
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        error.hash(&mut hasher);
        hasher.finish() as usize
    };
    div()
        .overflow_hidden()
        .child(callout)
        .with_animation(
            ("error-callout", key),
            gpui_kit::Animation::new(std::time::Duration::from_millis(280))
                .with_easing(gpui_kit::ease_out_quint()),
            // Grows to 240 while it opens, then has no cap at all, so a long message (a
            // certificate's fingerprint, a button under it) is never cut once open.
            |d, delta| {
                if delta < 1. {
                    d.max_h(dp(240. * delta)).opacity(delta)
                } else {
                    d
                }
            },
        )
        .into_any_element()
}

#[cfg(test)]
mod loading_line_tests {
    use super::*;
    use std::time::{Duration, Instant};

    #[test]
    fn a_load_over_at_once_never_shows_its_line() {
        let mut line = LoadingLine::default();
        // Loading, not shown yet: a frame is wanted for it to show later.
        assert!(line.update(true));
        assert!(line.shown.is_none());
        assert!(!line.update(false));
        assert!(line.shown.is_none() && line.until.is_none());
    }

    #[test]
    fn a_line_that_showed_stays_a_moment_then_ends_with_its_pass() {
        let mut line = LoadingLine {
            since: Some(Instant::now() - SHOW_AFTER),
            ..Default::default()
        };
        assert!(!line.update(true));
        assert!(line.shown.is_some());
        // Done at once: it stays its moment.
        assert!(line.update(false));
        assert!(line.until.is_none());
        // Past its moment: it stays until the pass it is on is over, not a moment less.
        let start = Instant::now() - SHOWN_FOR;
        line.shown = Some(start);
        line.update(false);
        let until = line.until.expect("ending");
        assert!(line.shown.is_some());
        assert_eq!(until, start + PASS);
        // Once the pass is over, the line goes.
        line.until = Some(Instant::now() - Duration::from_millis(1));
        line.update(false);
        assert!(line.shown.is_none() && line.until.is_none());
    }

    #[test]
    fn the_line_ends_only_when_the_bar_is_past_the_right_edge() {
        let origin = Instant::now();
        for ms in [0u64, 300, 700, 1399, 1400, 2100, 5000] {
            let now = origin + Duration::from_millis(ms);
            let end = LoadingLine::pass_end(origin, now);
            assert!(end > now, "ends before {ms}ms");
            assert!(end - now <= PASS);
            // Just before the end the bar is wholly past the right edge.
            assert!(LoadingLine::bar_left(origin, end - Duration::from_millis(1)) >= 1.);
        }
    }

    #[test]
    fn the_bar_crosses_the_whole_line_one_way_before_it_starts_again() {
        let origin = Instant::now();
        let at = |ms: u64| LoadingLine::bar_left(origin, origin + Duration::from_millis(ms));
        let pass = PASS.as_millis() as u64;
        // A pass starts with the bar wholly off the left edge ...
        assert!(at(0) + BAR <= 0.);
        // ... only ever moves right ...
        let mut last = at(0);
        for ms in (10..pass).step_by(10) {
            let left = at(ms);
            assert!(left >= last, "went back at {ms}ms");
            last = left;
        }
        // ... and has wholly left the right edge before the next one starts.
        assert!(at(pass - 1) >= 1.);
        assert!(at(pass) + BAR <= 0.);
    }

    #[test]
    fn a_load_back_before_the_line_ends_keeps_the_bar_going() {
        let start = Instant::now() - SHOWN_FOR;
        let mut line = LoadingLine {
            shown: Some(start),
            ..Default::default()
        };
        line.update(false);
        assert!(line.until.is_some());
        line.update(true);
        assert!(line.until.is_none());
        assert_eq!(line.shown, Some(start));
    }
}

#[cfg(test)]
mod callout_tests {
    use super::sentence;

    #[test]
    fn a_callout_message_reads_as_a_sentence() {
        assert_eq!(
            sentence("saving the sign-in: Attribute too long".into()).as_ref(),
            "Saving the sign-in: Attribute too long"
        );
        assert_eq!(sentence("Already one".into()).as_ref(), "Already one");
        assert_eq!(sentence("ébauche".into()).as_ref(), "Ébauche");
        assert_eq!(sentence("「日本」".into()).as_ref(), "「日本」");
        assert_eq!(sentence("".into()).as_ref(), "");
    }
}

/// Three dots that rise and brighten in turn: the sign that writing help is at work,
/// wherever it is (the reader's card, the composer's, Settings). Still, when the system
/// asks for less motion.
pub fn ai_dots(color: gpui_kit::Hsla) -> gpui_kit::AnyElement {
    let still = crate::reduces_motion();
    div()
        .flex()
        .flex_none()
        .items_center()
        .gap(dp(3.))
        .h(dp(14.))
        .children((0..3usize).map(move |i| {
            let dot = div().size(dp(5.)).rounded_full().bg(color);
            if still {
                return dot.opacity(0.7).into_any_element();
            }
            dot.with_animation(
                ("ai-dot", i),
                gpui_kit::Animation::new(std::time::Duration::from_millis(1200)).repeat(),
                move |dot, delta| {
                    // Each dot a sixth of a cycle after the one before: up and back once.
                    let phase = (delta - i as f32 / 6.).rem_euclid(1.);
                    let level = if phase < 0.5 {
                        (phase * std::f32::consts::TAU).sin()
                    } else {
                        0.
                    };
                    dot.opacity(0.35 + 0.65 * level).mt(dp(-3. * level))
                },
            )
            .into_any_element()
        }))
        .into_any_element()
}
