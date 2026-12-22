//! Changing an app's keys, from the page and from its file, and the common settings rows.

use std::cell::Cell;
use std::path::Path;
use std::rc::Rc;

use gpui_kit::component::Root;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{
    AnyWindowHandle, App, AppContext as _, Context, Entity, FocusHandle, InteractiveElement as _,
    IntoElement, KeyDownEvent, KeyUpEvent, Keystroke, ParentElement as _, PlatformInput, Render,
    Styled as _, TestAppContext, Window, actions, div, px, size,
};
use gpui_widgets::input::TextInput;
use gpui_widgets::shortcuts::{self, FixedKey, Shortcut, Shortcuts};
use gpui_widgets::{INTERFACE_SIZES, Palette, ShortcutsPage, interface_size_row};

actions!(settings_test, [Lock, Copy, Archive]);

#[derive(Clone, Default)]
struct Ran {
    lock: Rc<Cell<usize>>,
    copy: Rc<Cell<usize>>,
    archive: Rc<Cell<usize>>,
}

/// An app: its content with the page and a text field in it.
struct Host {
    page: Entity<ShortcutsPage>,
    field: Entity<TextInput>,
    focus: FocusHandle,
    ran: Ran,
}

impl Render for Host {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let count = |cell: &Rc<Cell<usize>>| {
            let cell = cell.clone();
            move || cell.set(cell.get() + 1)
        };
        let (lock, copy, archive) = (
            count(&self.ran.lock),
            count(&self.ran.copy),
            count(&self.ran.archive),
        );
        div()
            .key_context("App")
            .track_focus(&self.focus)
            .size_full()
            .on_action(move |_: &Lock, _, _| lock())
            .on_action(move |_: &Copy, _, _| copy())
            .on_action(move |_: &Archive, _, _| archive())
            .child(self.field.clone())
            .child(self.page.clone())
    }
}

fn shortcut(
    id: &'static str,
    label: &'static str,
    defaults: &'static [&'static str],
    action: fn() -> Box<dyn gpui_kit::Action>,
) -> Shortcut {
    Shortcut {
        id,
        group: "Vault".into(),
        label: label.into(),
        defaults,
        contexts: &["App"],
        action,
    }
}

fn install(path: &Path, cx: &mut App) -> anyhow::Result<()> {
    Shortcuts::new(vec![
        shortcut("lock", "Lock", &["ctrl-l"], || Box::new(Lock)),
        shortcut("copy", "Copy password", &["ctrl-1"], || Box::new(Copy)),
        shortcut("archive", "Archive", &["g a"], || Box::new(Archive)),
    ])
    .fixed(vec![FixedKey {
        key: "ctrl-q",
        group: "App".into(),
        label: "Quit".into(),
    }])
    .install(path, cx)
}

struct TestApp {
    window: AnyWindowHandle,
    host: Entity<Host>,
    ran: Ran,
}

fn open(path: &Path, cx: &mut TestAppContext) -> TestApp {
    cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_widgets::input::bind_keys(cx);
        install(path, cx).unwrap();
    });
    let ran = Ran::default();
    let shared = ran.clone();
    let mut host = None;
    let window = cx.open_window(size(px(900.), px(700.)), |window, cx| {
        let p = Palette::of(cx);
        let view = cx.new(|cx| Host {
            page: cx.new(ShortcutsPage::new),
            field: cx.new(|cx| TextInput::new(cx, "Note", &p)),
            focus: cx.focus_handle(),
            ran: shared,
        });
        view.read(cx).focus.clone().focus(window, cx);
        host = Some(view.clone());
        Root::new(view, window, cx)
    });
    cx.run_until_parked();
    TestApp {
        window: window.into(),
        host: host.unwrap(),
        ran,
    }
}

impl TestApp {
    fn click(&self, id: impl Into<gpui_kit::ElementId>, cx: &mut TestAppContext) {
        let id = id.into();
        cx.update_window(self.window, |_, window, cx| {
            window.draw(cx).clear(cx);
            window.click(id, cx);
            window.draw(cx).clear(cx);
        })
        .unwrap();
        cx.run_until_parked();
    }

    fn press(&self, keys: &str, cx: &mut TestAppContext) {
        cx.simulate_keystrokes(self.window, keys);
        cx.run_until_parked();
    }

    /// A button acts on the release.
    fn press_and_release(&self, key: &'static str, cx: &mut TestAppContext) {
        let keystroke = Keystroke::parse(key).unwrap();
        for event in [
            PlatformInput::KeyDown(KeyDownEvent {
                keystroke: keystroke.clone(),
                is_held: false,
                prefer_character_input: false,
            }),
            PlatformInput::KeyUp(KeyUpEvent { keystroke }),
        ] {
            cx.update_window(self.window, |_, window, cx| {
                window.draw(cx).clear(cx);
                window.dispatch_event(event, cx);
            })
            .unwrap();
            cx.run_until_parked();
        }
    }

    /// Records `keys` as the key of `id`, through the page.
    fn record(&self, id: &'static str, keys: &str, cx: &mut TestAppContext) {
        self.click((id, 0_usize), cx);
        self.press(keys, cx);
        cx.executor()
            .advance_clock(std::time::Duration::from_secs(1));
        cx.run_until_parked();
    }

    fn hint(&self, id: &str, cx: &mut TestAppContext) -> String {
        cx.update(|cx| shortcuts::hint(id, cx).to_string())
    }
}

#[gpui_kit::test]
fn a_recorded_key_runs_the_action_and_the_old_one_does_not(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let app = open(&dir.path().join("shortcuts.json"), cx);
    app.press("ctrl-l", cx);
    assert_eq!(app.ran.lock.get(), 1);

    app.record("lock", "ctrl-shift-k", cx);
    assert_eq!(app.ran.lock.get(), 1, "recording ran the action");
    assert_eq!(app.hint("lock", cx), "Ctrl+Shift+K");
    app.press("ctrl-l", cx);
    assert_eq!(app.ran.lock.get(), 1);
    app.press("ctrl-shift-k", cx);
    assert_eq!(app.ran.lock.get(), 2);
}

#[gpui_kit::test]
fn escape_keeps_the_key_and_gives_the_keyboard_back(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let app = open(&dir.path().join("shortcuts.json"), cx);
    app.record("lock", "escape", cx);
    assert_eq!(app.hint("lock", cx), "Ctrl+L");
    app.press("ctrl-l", cx);
    assert_eq!(app.ran.lock.get(), 1);
}

#[gpui_kit::test]
fn recording_from_the_keyboard_keeps_the_focus_on_the_key(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let app = open(&dir.path().join("shortcuts.json"), cx);
    // The search, then the key of Lock: Reset all is off, and the note takes no Tab.
    app.press("tab tab", cx);
    let focused = |cx: &mut TestAppContext| {
        cx.update_window(app.window, |_, window, cx| window.focused(cx))
            .unwrap()
    };
    let before = focused(cx);
    assert!(before.is_some());
    app.press_and_release("enter", cx);
    app.press("f8", cx);
    assert_eq!(app.hint("lock", cx), "F8");
    assert_eq!(focused(cx), before);
    app.press("f8", cx);
    assert_eq!(app.ran.lock.get(), 1);
}

#[gpui_kit::test]
fn a_key_of_another_action_moves_only_after_a_yes(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let app = open(&dir.path().join("shortcuts.json"), cx);
    app.record("lock", "ctrl-1", cx);
    assert_eq!(app.hint("lock", cx), "Ctrl+L");
    app.click("shortcut-cancel", cx);
    assert_eq!(app.hint("copy", cx), "Ctrl+1");

    app.record("lock", "ctrl-1", cx);
    app.click("shortcut-confirm", cx);
    assert_eq!(app.hint("lock", cx), "Ctrl+1");
    assert_eq!(app.hint("copy", cx), "");
    app.press("ctrl-1", cx);
    assert_eq!((app.ran.lock.get(), app.ran.copy.get()), (1, 0));

    // Its own key again, which means taking it back.
    app.click(("copy", 1_usize), cx);
    assert_eq!(app.hint("copy", cx), "");
    app.click("shortcut-confirm", cx);
    assert_eq!(app.hint("copy", cx), "Ctrl+1");
    assert_eq!(app.hint("lock", cx), "");
}

#[gpui_kit::test]
fn fixed_and_text_editing_keys_are_refused(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let app = open(&dir.path().join("shortcuts.json"), cx);
    app.record("lock", "ctrl-q", cx);
    assert_eq!(app.hint("lock", cx), "Ctrl+L");
    let error = cx.update(|cx| shortcuts::rebind("lock", "ctrl-a", cx).unwrap_err());
    assert_eq!(error.to_string(), "Ctrl+A is used for editing text.");
}

#[gpui_kit::test]
fn a_recorded_letter_still_types_itself_in_a_field(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let app = open(&dir.path().join("shortcuts.json"), cx);
    app.record("lock", "k", cx);
    assert_eq!(app.hint("lock", cx), "K");
    app.press("k", cx);
    assert_eq!(app.ran.lock.get(), 1);

    let field = app.host.read_with(cx, |host, _| host.field.clone());
    cx.update_window(app.window, |_, window, cx| {
        gpui_kit::Focusable::focus_handle(field.read(cx), cx).focus(window, cx);
        window.draw(cx).clear(cx);
    })
    .unwrap();
    app.press("k", cx);
    assert_eq!(app.ran.lock.get(), 1);
    assert_eq!(field.read_with(cx, |field, _| field.text()), "k");
}

#[gpui_kit::test]
fn a_two_step_key_is_recorded_and_runs(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let app = open(&dir.path().join("shortcuts.json"), cx);
    app.press("g a", cx);
    assert_eq!(app.ran.archive.get(), 1);
    app.record("archive", "g e", cx);
    assert_eq!(app.hint("archive", cx), "G E");
    app.press("g e", cx);
    assert_eq!(app.ran.archive.get(), 2);
}

#[gpui_kit::test]
fn changes_survive_a_restart_and_reset_all_removes_them(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("shortcuts.json");
    let app = open(&path, cx);
    app.record("lock", "f9", cx);
    cx.update(|cx| install(&path, cx).unwrap());
    assert_eq!(app.hint("lock", cx), "F9");

    app.click("reset-shortcuts", cx);
    app.click("shortcut-confirm", cx);
    assert_eq!(app.hint("lock", cx), "Ctrl+L");
    cx.update(|cx| install(&path, cx).unwrap());
    assert_eq!(app.hint("lock", cx), "Ctrl+L");
}

#[gpui_kit::test]
fn an_unreadable_file_is_reported_and_never_written_over(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("shortcuts.json");
    std::fs::write(&path, "{ not json").unwrap();
    cx.update(|cx| {
        gpui_kit::init(cx);
        assert!(install(&path, cx).is_err());
        assert_eq!(shortcuts::hint("lock", cx), "Ctrl+L");
        assert!(shortcuts::rebind("lock", "f9", cx).is_err());
    });
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "{ not json");
}

struct Sizes(u16);

impl Render for Sizes {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view = cx.entity();
        let p = Palette::of(cx);
        let pick = move |size, _: &mut Window, cx: &mut App| {
            view.update(cx, |view, cx| {
                view.0 = size;
                cx.notify();
            });
        };
        div()
            .size_full()
            .child(interface_size_row(&p, &INTERFACE_SIZES, self.0, 1.25, pick))
    }
}

#[gpui_kit::test]
fn the_interface_size_moves_by_a_step_and_stops_at_the_end(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let window = cx.open_window(size(px(700.), px(200.)), |_, _| Sizes(120));
    let mut step = |id: &'static str| {
        cx.update_window(window.into(), |_, window, cx| {
            window.draw(cx).clear(cx);
            window.click(id, cx);
        })
        .unwrap();
        window.read_with(cx, |view, _| view.0).unwrap()
    };
    assert_eq!(step("size-larger"), 125);
    assert_eq!(step("size-larger"), 130);
    assert_eq!(step("size-larger"), 130);
    assert_eq!(step("size-smaller"), 125);
}
