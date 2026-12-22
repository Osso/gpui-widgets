//! The Shortcuts page: finds an action, records a new key for it, and asks before it takes
//! one from another action.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Duration;

use gpui_kit::base::Button as BaseButton;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, AppContext as _, Context, Div, Entity, FocusHandle, Focusable as _,
    InteractiveElement as _, IntoElement, Keystroke, KeystrokeEvent, ParentElement as _, Render,
    ScrollHandle, SharedString, StatefulInteractiveElement as _, Styled as _, Subscription, Window,
    canvas, div, point, px,
};

use crate::input::{InputEvent, OS, TextInput};
use crate::metal::ring;
use crate::shortcuts::{self, Shortcuts, Taken, glyph, normalize, types_something};
use crate::{Button, Metal as _, Palette, dp, group, kbd, meta};

/// How long a plain key waits for a second one (G, then I).
const SECOND_STEP: Duration = Duration::from_millis(800);

struct Recording {
    id: &'static str,
    /// The first step typed, while a second may follow.
    first: Option<String>,
    /// Counts the keys typed, so a wait that is over late does nothing.
    typed: usize,
    /// Takes every key before the app does.
    _keys: Subscription,
}

/// A change that takes something away, waiting for a yes.
enum Ask {
    Give {
        id: &'static str,
        key: String,
        from: Vec<&'static str>,
    },
    Reset {
        id: &'static str,
        from: Vec<&'static str>,
    },
    ResetAll,
}

/// The page, for [`crate::SettingsPanel`] or anywhere else. The app installs its
/// [`Shortcuts`] and binds [`crate::input::bind_keys`] first.
pub struct ShortcutsPage {
    search: Entity<TextInput>,
    recording: Option<Recording>,
    ask: Option<Ask>,
    /// Why a key was not taken, and for which action.
    refused: Option<(&'static str, SharedString)>,
    /// The key fields, by action, so the keyboard can go back to one.
    fields: HashMap<&'static str, FocusHandle>,
    /// What the page scrolls in, and the field last brought into view there.
    scroll: Option<ScrollHandle>,
    revealed: Rc<RefCell<Option<FocusHandle>>>,
    _search: Subscription,
}

impl ShortcutsPage {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let p = Palette::of(cx);
        let search = cx.new(|cx| {
            let mut input = TextInput::new(cx, "Search shortcuts", &p);
            input.make_tab_stop();
            input.tab_moves_focus();
            input
        });
        let changed = cx.subscribe(&search, |_, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Changed) {
                cx.notify();
            }
        });
        Self {
            search,
            recording: None,
            ask: None,
            refused: None,
            fields: HashMap::new(),
            scroll: None,
            revealed: Rc::default(),
            _search: changed,
        }
    }

    /// The handle given to [`crate::SettingsPanel::track_scroll`]: a key the keyboard moves
    /// to is then brought into view.
    pub fn track_scroll(&mut self, scroll: &ScrollHandle) {
        self.scroll = Some(scroll.clone());
    }

    /// Answers an open question with no, for the app's Escape. Whether there was one.
    pub fn cancel_question(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(ask) = self.ask.take() else {
            return false;
        };
        self.focus_field(ask.id(), window, cx);
        cx.notify();
        true
    }

    /// Stops recording and forgets questions and errors: the page is closed or covered.
    pub fn clear(&mut self, cx: &mut Context<Self>) {
        self.recording = None;
        self.ask = None;
        self.refused = None;
        cx.notify();
    }

    /// Puts the keyboard on the key of `id`, or on the search: the button pressed is gone.
    fn focus_field(&self, id: Option<&str>, window: &mut Window, cx: &mut App) {
        let focus = id
            .and_then(|id| self.fields.get(id).cloned())
            .unwrap_or_else(|| self.search.focus_handle(cx));
        focus.focus(window, cx);
    }

    fn record(&mut self, id: &'static str, window: &mut Window, cx: &mut Context<Self>) {
        let page = cx.weak_entity();
        let here = window.window_handle();
        let keys = cx.intercept_keystrokes(move |event: &KeystrokeEvent, window, cx| {
            if window.window_handle() == here
                && page
                    .update(cx, |page, cx| page.take_key(&event.keystroke, cx))
                    .is_ok()
            {
                cx.stop_propagation();
            }
        });
        self.ask = None;
        self.refused = None;
        self.recording = Some(Recording {
            id,
            first: None,
            typed: 0,
            _keys: keys,
        });
        cx.notify();
    }

    fn stop_recording(&mut self, cx: &mut Context<Self>) {
        self.recording = None;
        cx.notify();
    }

    fn take_key(&mut self, key: &Keystroke, cx: &mut Context<Self>) {
        let Some(recording) = &mut self.recording else {
            return;
        };
        if key.key == "escape" && !key.modifiers.modified() {
            return self.stop_recording(cx);
        }
        let Some(step) = normalize(&key.unparse(OS)) else {
            return;
        };
        let id = recording.id;
        let first = recording.first.take();
        if first.is_none()
            && let Some(why) = cx.global::<Shortcuts>().refused(&step)
        {
            self.stop_recording(cx);
            self.refused = Some((id, why));
            return;
        }
        match first {
            Some(first) => self.give(id, format!("{first} {step}"), cx),
            None if types_something(&step) => {
                recording.first = Some(step);
                recording.typed += 1;
                let mark = recording_mark(recording);
                self.wait_for_second_step(mark, cx);
            }
            None => self.give(id, step, cx),
        }
    }

    fn wait_for_second_step(&mut self, mark: (&'static str, usize), cx: &mut Context<Self>) {
        cx.notify();
        cx.spawn(async move |page, cx| {
            cx.background_executor().timer(SECOND_STEP).await;
            let _ = page.update(cx, |page, cx| {
                let first = page
                    .recording
                    .as_mut()
                    .filter(|recording| recording_mark(recording) == mark)
                    .and_then(|recording| recording.first.take());
                if let Some(first) = first {
                    page.give(mark.0, first, cx);
                }
            });
        })
        .detach();
    }

    /// Gives `key` to `id`, asks when another action has it, or says why it cannot be.
    fn give(&mut self, id: &'static str, key: String, cx: &mut Context<Self>) {
        self.stop_recording(cx);
        match cx.global::<Shortcuts>().taken(id, &key, cx) {
            Ok(Taken::Free) => self.done(id, shortcuts::rebind(id, &key, cx)),
            Ok(Taken::Used(from)) => self.ask = Some(Ask::Give { id, key, from }),
            Ok(Taken::Refused(why)) => self.refused = Some((id, why)),
            Err(error) => self.done(id, Err(error)),
        }
    }

    fn reset(&mut self, id: &'static str, window: &mut Window, cx: &mut Context<Self>) {
        self.focus_field(Some(id), window, cx);
        self.refused = None;
        self.ask = None;
        match cx.global::<Shortcuts>().others_with_defaults_of(id) {
            Ok(from) if from.is_empty() => self.done(id, shortcuts::reset(id, cx)),
            Ok(from) => self.ask = Some(Ask::Reset { id, from }),
            Err(error) => self.done(id, Err(error)),
        }
        cx.notify();
    }

    fn confirm(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let ask = self.ask.take();
        self.focus_field(ask.as_ref().and_then(Ask::id), window, cx);
        match ask {
            Some(Ask::Give { id, key, .. }) => self.done(id, shortcuts::rebind(id, &key, cx)),
            Some(Ask::Reset { id, .. }) => self.done(id, shortcuts::reset(id, cx)),
            Some(Ask::ResetAll) => self.done("", shortcuts::reset_all(cx)),
            None => {}
        }
        cx.notify();
    }

    fn done(&mut self, id: &'static str, result: anyhow::Result<()>) {
        self.refused = result.err().map(|error| (id, format!("{error:#}").into()));
    }

    fn top_bar(&self, p: &Palette, window: &Window, cx: &mut Context<Self>) -> Div {
        let focused = self.search.focus_handle(cx).is_focused(window);
        let changed = cx.global::<Shortcuts>().any_changed();
        div()
            .flex()
            .items_center()
            .gap(dp(12.))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .h(dp(34.))
                    .px(dp(10.))
                    .rounded(dp(6.))
                    .well(p, focused)
                    .child(self.search.clone()),
            )
            .child(
                Button::new("reset-shortcuts")
                    .palette(p)
                    .label("Reset all")
                    .disabled(!changed)
                    .on_click(cx.listener(|page, _, _, cx| {
                        page.refused = None;
                        page.ask = Some(Ask::ResetAll);
                        cx.notify();
                    })),
            )
    }

    /// The groups that have something with every word of the search in its name or keys.
    fn groups(&mut self, p: &Palette, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let query = self.search.read(cx).text().to_lowercase();
        let found = |label: &str, keys: &str| {
            let text = format!("{label} {keys}").to_lowercase();
            query.split_whitespace().all(|word| text.contains(word))
        };
        let shortcuts = cx.global::<Shortcuts>();
        let mut lines: Vec<(SharedString, Line)> = Vec::new();
        for shortcut in shortcuts.table() {
            let keys: Vec<String> = shortcuts
                .keys_of(shortcut)
                .iter()
                .map(|k| glyph(k))
                .collect();
            if found(&shortcut.label, &keys.join(" ")) {
                let line = Line {
                    id: Some(shortcut.id),
                    label: shortcut.label.clone(),
                    keys,
                    changed: shortcuts.is_changed(shortcut.id),
                };
                lines.push((shortcut.group.clone(), line));
            }
        }
        for fixed in shortcuts.fixed_keys() {
            let keys: Vec<String> = fixed.keys.iter().map(|key| glyph(key)).collect();
            if found(&fixed.label, &keys.join(" ")) {
                let line = Line {
                    id: None,
                    label: fixed.label.clone(),
                    keys,
                    changed: false,
                };
                lines.push((fixed.group.clone(), line));
            }
        }
        let mut groups: Vec<(SharedString, Vec<AnyElement>)> = Vec::new();
        for (title, line) in lines {
            let row = self.line(p, line, cx);
            match groups.iter_mut().find(|(other, _)| *other == title) {
                Some((_, rows)) => rows.push(row),
                None => groups.push((title, vec![row])),
            }
        }
        if groups.is_empty() {
            let nothing = div()
                .p(dp(20.))
                .child(meta("No shortcut by that name", p.text_muted));
            return vec![group(p, None, vec![nothing.into_any_element()])];
        }
        groups
            .into_iter()
            .map(|(title, rows)| group(p, Some(&title), rows))
            .collect()
    }

    fn line(&mut self, p: &Palette, line: Line, cx: &mut Context<Self>) -> AnyElement {
        let Some(id) = line.id else {
            // Many keys take more lines and leave the label its room.
            let keys = key_caps(p, &line.keys)
                .flex_wrap()
                .justify_end()
                .max_w(gpui_kit::relative(0.6));
            return entry(line.label).child(keys).into_any_element();
        };
        let reset = line.changed.then(|| {
            Button::new((id, 1_usize))
                .palette(p)
                .small()
                .ghost()
                .label("Reset")
                .accessibility_label(format!("Reset {}", line.label))
                .on_click(cx.listener(move |page, _, window, cx| page.reset(id, window, cx)))
        });
        let ask = self.ask.as_ref().and_then(|ask| ask.question(id, cx));
        let refused = self.refused.as_ref().filter(|(other, _)| *other == id);
        let refused = refused.map(|(_, why)| refusal(p, why));
        div()
            .flex()
            .flex_col()
            .child(
                entry(line.label.clone())
                    .children(reset)
                    .child(self.key_field(p, id, &line, cx)),
            )
            .children(ask.map(|question| question_band(p, question, "Replace", cx)))
            .children(refused)
            .into_any_element()
    }

    /// The action's keys, pressed to record others.
    fn key_field(
        &mut self,
        p: &Palette,
        id: &'static str,
        line: &Line,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let focus = self
            .fields
            .entry(id)
            .or_insert_with(|| cx.focus_handle().tab_stop(true))
            .clone();
        let reveal = self
            .scroll
            .clone()
            .map(|scroll| reveal_when_focused(focus.clone(), scroll, self.revealed.clone()));
        let recording = self.recording.as_ref().filter(|r| r.id == id);
        let (around, bright) = (ring(p), p.accent);
        let content = match recording.map(|recording| &recording.first) {
            Some(Some(first)) => kbd(p, &glyph(first)),
            Some(None) => meta("Press a key…", p.text).px(dp(4.)),
            None if line.keys.is_empty() => meta("No key", p.text_muted).px(dp(4.)),
            None => key_caps(p, &line.keys),
        };
        let name = format!("{}: {}", line.label, line.keys.join(", "));
        // One element whether it records or not: the keyboard focus stays on it.
        BaseButton::new((id, 0_usize))
            .track_focus(&focus)
            .relative()
            .children(reveal)
            .accessibility_label(name)
            .aria_description("Press to record another key")
            .flex()
            .flex_none()
            .items_center()
            .min_h(dp(28.))
            .px(dp(6.))
            .rounded(dp(6.))
            .well(p, recording.is_some())
            .hover(move |style| style.border_color(bright))
            .focus_visible(move |style| style.shadow(vec![around]))
            .on_any_mouse_down(|_, window, _| window.prevent_default())
            .when(recording.is_some(), |field| {
                field.on_mouse_down_out(cx.listener(|page, _, _, cx| page.stop_recording(cx)))
            })
            .child(content)
            .on_click(cx.listener(move |page, _, window, cx| page.record(id, window, cx)))
            .into_any_element()
    }
}

/// An empty layer over a field that scrolls it into view once the keyboard moves to it.
fn reveal_when_focused(
    focus: FocusHandle,
    scroll: ScrollHandle,
    revealed: Rc<RefCell<Option<FocusHandle>>>,
) -> impl IntoElement {
    canvas(
        move |bounds, window, _| {
            let here = Some(&focus);
            if !focus.is_focused(window) || revealed.borrow().as_ref() == here {
                return;
            }
            revealed.replace(Some(focus.clone()));
            let view = scroll.bounds();
            // Room above for the row and its group's title.
            let above = view.top() + bounds.size.height * 2. - bounds.top();
            let below = bounds.bottom() + bounds.size.height - view.bottom();
            let by = above.max(px(0.)) - below.max(px(0.));
            if by != px(0.) {
                let offset = scroll.offset();
                let y = (offset.y + by).clamp(-scroll.max_offset().y, px(0.));
                scroll.set_offset(point(offset.x, y));
                window.refresh();
            }
        },
        |_, _, _, _| (),
    )
    .absolute()
    .size_full()
}

/// What a row of the page shows. No `id`: a key that stays as it is.
struct Line {
    id: Option<&'static str>,
    label: SharedString,
    keys: Vec<String>,
    changed: bool,
}

impl Ask {
    /// The action it is about, unless it is about all of them.
    fn id(&self) -> Option<&'static str> {
        match self {
            Self::Give { id, .. } | Self::Reset { id, .. } => Some(id),
            Self::ResetAll => None,
        }
    }

    /// The question, when it is about `id`.
    fn question(&self, id: &str, cx: &App) -> Option<String> {
        let shortcuts = cx.global::<Shortcuts>();
        let names = |from: &[&'static str]| {
            let mut names: Vec<String> = from
                .iter()
                .take(2)
                .map(|id| shortcuts.label_of(id).to_string())
                .collect();
            if from.len() > 2 {
                names.push(format!("{} more", from.len() - 2));
            }
            names.join(", ")
        };
        match self {
            Self::Give { id: own, key, from } if *own == id => Some(format!(
                "{} is used by {}. Use it here instead?",
                glyph(key),
                names(from)
            )),
            Self::Reset { id: own, from } if *own == id => Some(format!(
                "The original key is used by {}. Take it back?",
                names(from)
            )),
            _ => None,
        }
    }
}

fn recording_mark(recording: &Recording) -> (&'static str, usize) {
    (recording.id, recording.typed)
}

fn entry(label: SharedString) -> Div {
    div()
        .flex()
        .items_center()
        .gap(dp(8.))
        .min_h(dp(46.))
        .px(dp(16.))
        .py(dp(8.))
        .child(div().flex_1().min_w_0().text_size(dp(14.)).child(label))
}

fn key_caps(p: &Palette, keys: &[String]) -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .gap(dp(6.))
        .children(keys.iter().map(|key| kbd(p, key)))
}

fn refusal(p: &Palette, why: &SharedString) -> Div {
    let color = crate::readable(p.danger, p.raised);
    div()
        .px(dp(16.))
        .pb(dp(10.))
        .child(meta(why.clone(), color))
}

fn question_band(
    p: &Palette,
    question: String,
    yes: &'static str,
    cx: &mut Context<ShortcutsPage>,
) -> Div {
    div()
        .flex()
        .items_center()
        .gap(dp(8.))
        .mx(dp(8.))
        .mb(dp(8.))
        .px(dp(8.))
        .py(dp(8.))
        .rounded(dp(6.))
        .bg(p.accent.opacity(0.12))
        .child(div().flex_1().min_w_0().text_size(dp(13.)).child(question))
        .child(
            Button::new("shortcut-cancel")
                .palette(p)
                .small()
                .label("Cancel")
                .on_click(cx.listener(|page, _, window, cx| {
                    page.cancel_question(window, cx);
                })),
        )
        .child(
            Button::new("shortcut-confirm")
                .palette(p)
                .small()
                .primary()
                .label(yes)
                .on_click(cx.listener(|page, _, window, cx| page.confirm(window, cx))),
        )
}

impl Render for ShortcutsPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = Palette::of(cx);
        let reset_all = matches!(self.ask, Some(Ask::ResetAll)).then(|| {
            let question = "Give every action its original keys?".to_owned();
            question_band(&p, question, "Reset all", cx)
        });
        let refused = self.refused.as_ref().filter(|(id, _)| id.is_empty());
        div()
            .flex()
            .flex_col()
            .gap(dp(16.))
            .text_color(p.text)
            .child(self.top_bar(&p, window, cx))
            .children(reset_all)
            .children(refused.map(|(_, why)| refusal(&p, why)))
            .child(meta("Click a key to change it. Esc cancels.", p.text_muted))
            .children(self.groups(&p, cx))
    }
}
