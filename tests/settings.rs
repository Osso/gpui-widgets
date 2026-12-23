//! Changing an app's keys, from the page and from its file, and the common settings rows.

use std::cell::{Cell, RefCell};
use std::path::Path;
use std::rc::Rc;

use gpui_kit::component::Root;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{
    AnyWindowHandle, App, AppContext as _, Context, Entity, FocusHandle, InteractiveElement as _,
    IntoElement, KeyBinding, KeyDownEvent, KeyUpEvent, Keystroke, ParentElement as _, Pixels,
    PlatformInput, Render, ScrollHandle, StatefulInteractiveElement as _, Styled as _,
    TestAppContext, Window, actions, div, px, size,
};
use gpui_widgets::input::TextInput;
use gpui_widgets::shortcuts::{self, Changes, FixedKey, Shortcut, Shortcuts};
use gpui_widgets::{
    INTERFACE_SIZES, Palette, SettingsPage, SettingsPanel, ShortcutsPage, interface_size_row,
    settings_entry, sidebar_footer,
};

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
    scroll: ScrollHandle,
    height: f32,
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
            .child(
                div()
                    .id("scroller")
                    .h(px(self.height))
                    .overflow_y_scroll()
                    .track_scroll(&self.scroll)
                    .child(self.page.clone()),
            )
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

fn table() -> Shortcuts {
    Shortcuts::new(vec![
        shortcut("lock", "Lock", &["ctrl-l"], || Box::new(Lock)),
        shortcut("copy", "Copy password", &["ctrl-1"], || Box::new(Copy)),
        shortcut("archive", "Archive", &["g a"], || Box::new(Archive)),
    ])
    .fixed(vec![FixedKey {
        keys: &["ctrl-q"],
        group: "App".into(),
        label: "Quit".into(),
    }])
}

fn install(path: &Path, cx: &mut App) -> anyhow::Result<()> {
    table().install(path, cx)
}

struct TestApp {
    window: AnyWindowHandle,
    host: Entity<Host>,
    ran: Ran,
}

fn open(path: &Path, cx: &mut TestAppContext) -> TestApp {
    open_with(cx, |cx| install(path, cx).unwrap())
}

fn open_with(cx: &mut TestAppContext, install: impl FnOnce(&mut App)) -> TestApp {
    cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_widgets::input::bind_keys(cx);
        install(cx);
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
            scroll: ScrollHandle::new(),
            height: 600.,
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

    fn focused(&self, cx: &mut TestAppContext) -> Option<FocusHandle> {
        cx.update_window(self.window, |_, window, cx| window.focused(cx))
            .unwrap()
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
    let before = app.focused(cx);
    assert!(before.is_some());
    app.press_and_release("enter", cx);
    app.press("f8", cx);
    assert_eq!(app.hint("lock", cx), "F8");
    assert_eq!(app.focused(cx), before);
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

fn changes(entries: &[(&str, &[&str])]) -> Changes {
    let keys = |keys: &[&str]| keys.iter().map(|key| key.to_string()).collect();
    entries
        .iter()
        .map(|(id, k)| (id.to_string(), keys(k)))
        .collect()
}

#[gpui_kit::test]
fn an_app_can_keep_the_changes_and_one_it_cannot_save_is_not_made(cx: &mut TestAppContext) {
    let saved = Rc::new(RefCell::new(None));
    let kept = saved.clone();
    let app = open_with(cx, |cx| {
        let save = move |next: &Changes, _: &mut App| {
            anyhow::ensure!(!next.contains_key("copy"), "The disk is full");
            kept.replace(Some(next.clone()));
            Ok(())
        };
        let start = changes(&[("lock", &["ctrl-k"])]);
        table().install_with(start, save, cx).unwrap();
    });
    assert_eq!(app.hint("lock", cx), "Ctrl+K");
    cx.update(|cx| shortcuts::rebind("lock", "f8", cx)).unwrap();
    assert_eq!(*saved.borrow(), Some(changes(&[("lock", &["f8"])])));
    let error = cx.update(|cx| shortcuts::rebind("copy", "f9", cx).unwrap_err());
    assert_eq!(error.to_string(), "The disk is full");
    assert_eq!(app.hint("copy", cx), "Ctrl+1");
}

#[gpui_kit::test]
fn changes_from_outside_take_effect_at_once(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("shortcuts.json");
    let app = open(&path, cx);
    // Lock and Copy trade keys.
    let trade = changes(&[("lock", &["ctrl-1"]), ("copy", &["ctrl-l"])]);
    cx.update(|cx| shortcuts::replace(trade, cx)).unwrap();
    app.press("ctrl-1", cx);
    assert_eq!((app.ran.lock.get(), app.ran.copy.get()), (1, 0));
    app.press("ctrl-l", cx);
    assert_eq!((app.ran.lock.get(), app.ran.copy.get()), (1, 1));
    assert!(!path.exists());
}

#[gpui_kit::test]
fn saved_entries_that_cannot_be_used_are_named_and_the_rest_works(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let app = open(&dir.path().join("shortcuts.json"), cx);
    let bad = changes(&[
        ("archive", &["ctrl-nokey-x", "f7"]),
        ("copy", &["ctrl-q"]),
        ("gone", &["f6"]),
        ("lock", &["f7"]),
    ]);
    let error = cx.update(|cx| shortcuts::replace(bad, cx).unwrap_err());
    let error = error.to_string();
    for part in [
        "ctrl-nokey-x is not a key (archive)",
        "Ctrl+Q is always Quit. (copy)",
        "there is no action gone",
        "f7 is set for both archive and lock",
    ] {
        assert!(error.contains(part), "{part} is not in: {error}");
    }
    app.press("f7", cx);
    assert_eq!((app.ran.archive.get(), app.ran.lock.get()), (1, 0));
    // With nothing usable an action keeps its defaults; an empty list takes them away.
    assert_eq!(
        (app.hint("copy", cx), app.hint("lock", cx)),
        ("Ctrl+1".into(), "Ctrl+L".into())
    );
    cx.update(|cx| shortcuts::replace(changes(&[("copy", &[])]), cx))
        .unwrap();
    assert_eq!(app.hint("copy", cx), "");
}

#[gpui_kit::test]
fn a_key_the_app_refuses_is_refused_at_its_first_step(cx: &mut TestAppContext) {
    let app = open_with(cx, |cx| {
        let plain = |key: &str| (key.len() == 1).then(|| "Letters find files.".into());
        table()
            .refuse(plain)
            .install_with(Changes::new(), |_, _| Ok(()), cx)
            .unwrap();
    });
    app.click(("lock", 0_usize), cx);
    app.press("g", cx);
    // No wait for a second step: the app has its keys back.
    app.press("ctrl-l", cx);
    assert_eq!(app.ran.lock.get(), 1);
    assert_eq!(app.hint("lock", cx), "Ctrl+L");
}

#[gpui_kit::test]
fn a_default_that_a_field_also_uses_can_be_recorded_again(cx: &mut TestAppContext) {
    let app = open_with(cx, |cx| {
        let all = shortcut("all", "Select all", &["ctrl-a"], || Box::new(Copy));
        let lock = shortcut("lock", "Lock", &["ctrl-l"], || Box::new(Lock));
        let table = Shortcuts::new(vec![all, lock]);
        table
            .install_with(Changes::new(), |_, _| Ok(()), cx)
            .unwrap();
    });
    app.record("all", "f8", cx);
    assert_eq!(app.hint("all", cx), "F8");
    app.record("all", "ctrl-a", cx);
    assert_eq!(app.hint("all", cx), "Ctrl+A");
    // Another action can take it over.
    app.record("lock", "ctrl-a", cx);
    app.click("shortcut-confirm", cx);
    assert_eq!(app.hint("lock", cx), "Ctrl+A");
}

#[gpui_kit::test]
fn bindings_kept_last_still_win_after_a_change(cx: &mut TestAppContext) {
    let app = open_with(cx, |cx| {
        let last = vec![KeyBinding::new("f8", Archive, Some("App"))];
        table()
            .last(last)
            .install_with(Changes::new(), |_, _| Ok(()), cx)
            .unwrap();
    });
    app.record("lock", "f8", cx);
    app.press("f8", cx);
    assert_eq!((app.ran.archive.get(), app.ran.lock.get()), (1, 0));
}

#[gpui_kit::test]
fn an_answered_question_gives_the_keyboard_back_to_the_key(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let app = open(&dir.path().join("shortcuts.json"), cx);
    app.press("tab tab", cx);
    let key = app.focused(cx);
    app.click(("lock", 0_usize), cx);
    app.press("ctrl-1", cx);
    let page = app.host.read_with(cx, |host, _| host.page.clone());
    let cancel = |cx: &mut TestAppContext| {
        cx.update_window(app.window, |_, window, cx| {
            page.update(cx, |page, cx| page.cancel_question(window, cx))
        })
        .unwrap()
    };
    assert!(cancel(cx));
    assert!(!cancel(cx));
    assert_eq!(app.focused(cx), key);

    app.record("lock", "ctrl-1", cx);
    app.click("shortcut-confirm", cx);
    assert_eq!(app.focused(cx), key);
    app.click(("lock", 1_usize), cx);
    assert_eq!(app.hint("lock", cx), "Ctrl+L");
    assert_eq!(app.focused(cx), key);
}

#[gpui_kit::test]
fn a_key_the_keyboard_moves_to_is_scrolled_into_view(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let app = open(&dir.path().join("shortcuts.json"), cx);
    let scroll = app.host.read_with(cx, |host, _| host.scroll.clone());
    app.host.update(cx, |host, cx| {
        host.height = 160.;
        let scroll = host.scroll.clone();
        host.page.update(cx, |page, _| page.track_scroll(&scroll));
        cx.notify();
    });
    let steps = |keys: &str, cx: &mut TestAppContext| {
        app.press(keys, cx);
        cx.update_window(app.window, |_, window, cx| window.draw(cx).clear(cx))
            .unwrap();
        scroll.offset().y
    };
    // The search, then the keys of Lock, Copy password and Archive.
    assert_eq!(steps("tab", cx), px(0.));
    let low = steps("tab tab tab", cx);
    assert!(low < px(0.), "Archive stayed out of view");
    assert!(steps("shift-tab shift-tab", cx) > low);
}

#[test]
fn the_librarys_icons_are_there_for_the_app_to_serve() {
    let svg = gpui_widgets::icon_asset("icons/key-up.svg").unwrap();
    assert!(svg.starts_with(b"<svg"));
    assert_eq!(gpui_widgets::icon_asset("icons/other.svg"), None);
}

struct Settings {
    width: Option<Pixels>,
    scroll: ScrollHandle,
}

impl Render for Settings {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let panel = SettingsPanel::new(
            vec![SettingsPage::new(0, "General", "sliders-horizontal")],
            0,
            |_, _, _| {},
        );
        let panel = panel.track_scroll(&self.scroll).child("Rows");
        div().size_full().child(match self.width {
            Some(width) => panel.width(width),
            None => panel,
        })
    }
}

#[gpui_kit::test]
fn a_panel_told_it_is_narrow_puts_the_pages_above_the_content(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let mut content_left = |width| {
        let scroll = ScrollHandle::new();
        let shared = scroll.clone();
        cx.open_window(size(px(900.), px(700.)), |_, _| Settings {
            width,
            scroll: shared,
        });
        cx.run_until_parked();
        scroll.bounds().left()
    };
    assert_eq!(content_left(Some(px(450.))), px(0.));
    assert!(content_left(None) > px(100.));
}

/// An app whose sidebar gives way to its settings.
#[derive(Default)]
struct Covered {
    open: bool,
}

impl Render for Covered {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = Palette::of(cx);
        let toggle = cx.listener(|this, _, _, cx| {
            this.open = !this.open;
            cx.notify();
        });
        let page = SettingsPage::new(0, "General", "sliders-horizontal");
        div().size_full().child(if self.open {
            SettingsPanel::new(vec![page], 0, |_, _, _| {})
                .done("Done", toggle)
                .into_any_element()
        } else {
            sidebar_footer(&p)
                .child(settings_entry(&p, "Settings", "Ctrl+,", false).on_click(toggle))
                .into_any_element()
        })
    }
}

#[gpui_kit::test]
fn the_sidebar_row_opens_the_settings_and_done_closes_them(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let (view, cx) = cx.add_window_view(|_, _| Covered::default());
    cx.update(|window, cx| window.click("sidebar-settings", cx));
    cx.run_until_parked();
    assert!(view.read_with(cx, |view, _| view.open));
    cx.update(|window, cx| window.click("settings-done", cx));
    cx.run_until_parked();
    assert!(!view.read_with(cx, |view, _| view.open));
}
