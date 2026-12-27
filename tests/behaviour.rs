//! What the widgets do when clicked and driven from the keyboard.

use gpui_kit::component::Root;
use gpui_kit::{
    AnyElement, App, AppContext as _, Context, IntoElement, KeyDownEvent, KeyUpEvent, Keystroke,
    Modifiers, MouseButton, ParentElement as _, Render, Styled as _, TestAppContext,
    VisualTestContext, Window, div, point, px,
};
use gpui_widgets::{
    Button, Palette, SettingsPage, SettingsPanel, Switch, highlight_row, icon_button, list_row,
    segmented, segmented_width,
};
use std::cell::RefCell;
use std::rc::Rc;

type Log = Rc<RefCell<Vec<String>>>;

struct Host(Box<dyn Fn(&App) -> AnyElement>);

impl Render for Host {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div().size_full().items_start().flex().child((self.0)(cx))
    }
}

/// Shows what `build` makes at the top left of a window.
fn show(
    cx: &mut TestAppContext,
    build: impl Fn(&Log, &App) -> AnyElement + 'static,
) -> (Log, &mut VisualTestContext) {
    cx.update(gpui_kit::init);
    let log = Log::default();
    let shared = log.clone();
    let (_, cx) = cx.add_window_view(move |window, cx| {
        let host = cx.new(|_| Host(Box::new(move |cx| build(&shared, cx))));
        Root::new(host, window, cx)
    });
    cx.run_until_parked();
    (log, cx)
}

fn click(cx: &mut VisualTestContext, x: f32) {
    cx.simulate_mouse_down(point(px(x), px(14.)), MouseButton::Left, Modifiers::none());
    cx.simulate_mouse_up(point(px(x), px(14.)), MouseButton::Left, Modifiers::none());
}

/// Presses and releases each key; a button acts on the release.
fn press(cx: &mut VisualTestContext, keys: &'static str) {
    for key in keys.split(' ') {
        let keystroke = Keystroke::parse(key).unwrap();
        cx.simulate_event(KeyDownEvent {
            keystroke: keystroke.clone(),
            is_held: false,
            prefer_character_input: false,
        });
        cx.simulate_event(KeyUpEvent { keystroke });
    }
}

fn save_button(log: &Log, disabled: bool) -> AnyElement {
    let log = log.clone();
    Button::new("save")
        .label("Save")
        .primary()
        .disabled(disabled)
        .on_click(move |_, _, _| log.borrow_mut().push("saved".into()))
        .into_any_element()
}

#[gpui_kit::test]
fn a_button_answers_a_click_enter_and_space(cx: &mut TestAppContext) {
    let (log, cx) = show(cx, |log, _| save_button(log, false));
    click(cx, 20.);
    assert_eq!(log.borrow().len(), 1);
    press(cx, "tab enter");
    assert_eq!(log.borrow().len(), 2);
    press(cx, "space");
    assert_eq!(log.borrow().len(), 3);
}

#[gpui_kit::test]
fn tooltip_describes_only_buttons_with_another_name(cx: &mut TestAppContext) {
    let (_, cx) = show(cx, |_, _| {
        div()
            .child(
                Button::new("labelled")
                    .label("Save")
                    .tooltip("Save changes"),
            )
            .child(
                Button::new("named")
                    .accessibility_label("Close")
                    .tooltip("Close window"),
            )
            .child(Button::new("unnamed").tooltip("Search"))
            .into_any_element()
    });
    cx.update(|window, _| {
        for (id, label, description) in [
            ("labelled", "Save", Some("Save changes")),
            ("named", "Close", Some("Close window")),
            ("unnamed", "Search", None),
        ] {
            let button = gpui_kit::base::test_support::find(window, &[], &id.into())
                .expect("rendered button");
            assert_eq!(button.label(), Some(label), "{id}");
            assert_eq!(button.description(), description, "{id}");
        }
    });
}

#[gpui_kit::test]
fn button_tracks_hover_and_exposes_expansion(cx: &mut TestAppContext) {
    use gpui_kit::StatefulInteractiveElement as _;
    let (log, cx) = show(cx, |log, _| {
        let hover = log.clone();
        let click = log.clone();
        Button::new("menu")
            .label("Menu")
            .tooltip("Actions")
            .aria_expanded(true)
            .on_hover(move |inside, _, _| hover.borrow_mut().push(inside.to_string()))
            .on_click(move |_, _, _| click.borrow_mut().push("click".into()))
            .into_any_element()
    });
    cx.simulate_mouse_move(point(px(200.), px(14.)), None, Modifiers::none());
    log.borrow_mut().clear();
    cx.simulate_mouse_move(point(px(12.), px(14.)), None, Modifiers::none());
    click(cx, 12.);
    assert_eq!(*log.borrow(), ["true", "click"]);
    cx.update(|window, _| {
        let menu =
            gpui_kit::base::test_support::find(window, &[], &"menu".into()).expect("menu button");
        assert_eq!(menu.expanded(), Some(true));
        assert_eq!(menu.description(), Some("Actions"));
    });
}

#[gpui_kit::test]
fn an_option_says_whether_it_is_on_and_answers_a_click(cx: &mut TestAppContext) {
    let (log, cx) = show(cx, |log, _| {
        let log = log.clone();
        div()
            .child(
                Button::new("date")
                    .label("Date")
                    .option(true)
                    .on_click(move |_, _, _| log.borrow_mut().push("date".into())),
            )
            .child(Button::new("timer").label("Timer").option(false))
            .into_any_element()
    });
    click(cx, 12.);
    assert_eq!(*log.borrow(), ["date"]);
    cx.update(|window, _| {
        for (id, label, on) in [("date", "Date", true), ("timer", "Timer", false)] {
            let option = gpui_kit::base::test_support::find(window, &[], &id.into())
                .expect("rendered option");
            assert_eq!(option.label(), Some(label), "{id}");
            assert_eq!(option.toggled(), Some(on.into()), "{id}");
        }
    });
}

#[gpui_kit::test]
fn pointer_actions_keep_the_input_focused(cx: &mut TestAppContext) {
    use gpui_kit::{
        Focusable as _,
        component::input::{Input, InputState},
    };
    cx.update(gpui_kit::init);
    let log = Log::default();
    let record = log.clone();
    let mut field = None;
    let (_, cx) = cx.add_window_view(|window, cx| {
        let input = cx.new(|cx| InputState::new(window, cx));
        field = Some(input.focus_handle(cx));
        let host = cx.new(|_| {
            Host(Box::new(move |cx| {
                let buttons = record.clone();
                let picks = record.clone();
                div()
                    .flex()
                    .child(
                        Button::new("save")
                            .label("Save")
                            .w(px(80.))
                            .on_click(move |_, _, _| buttons.borrow_mut().push("save".into())),
                    )
                    .child(
                        segmented(
                            "choices",
                            &Palette::of(cx),
                            [(0, "A".into()), (1, "B".into())],
                            0,
                            move |n, _, _| picks.borrow_mut().push(n.to_string()),
                        )
                        .w(px(160.)),
                    )
                    .child(div().w(px(120.)).child(Input::new(&input)))
                    .into_any_element()
            }))
        });
        Root::new(host, window, cx)
    });
    let field = field.unwrap();
    cx.update(|window, cx| field.focus(window, cx));
    cx.run_until_parked();
    for x in [20., 200.] {
        click(cx, x);
        cx.update(|window, _| assert!(field.is_focused(window), "click at {x}"));
    }
    assert_eq!(*log.borrow(), ["save", "1"]);
}

#[gpui_kit::test]
fn a_disabled_button_answers_nothing(cx: &mut TestAppContext) {
    let (log, cx) = show(cx, |log, _| save_button(log, true));
    click(cx, 20.);
    press(cx, "tab enter space");
    assert!(log.borrow().is_empty());
}

#[gpui_kit::test]
fn a_switch_reports_the_value_to_take(cx: &mut TestAppContext) {
    let (log, cx) = show(cx, |log, _| {
        let log = log.clone();
        Switch::new("sync")
            .checked(true)
            .on_change(move |on, _, _, _| log.borrow_mut().push(on.to_string()))
            .into_any_element()
    });
    click(cx, 10.);
    assert_eq!(*log.borrow(), ["false"]);
}

#[gpui_kit::test]
fn a_segmented_control_reports_the_clicked_option(cx: &mut TestAppContext) {
    let (log, cx) = show(cx, |log, cx| {
        let log = log.clone();
        let options = [("system", "System".into()), ("blue", "Blue".into())];
        segmented(
            "highlight",
            &Palette::of(cx),
            options,
            "system",
            move |value, _, _| log.borrow_mut().push(value.into()),
        )
        .w(px(200.))
        .into_any_element()
    });
    click(cx, 150.);
    assert_eq!(*log.borrow(), ["blue"]);
    // The click no longer sets focus, so Tab starts on the first option.
    press(cx, "tab enter tab space shift-tab enter");
    assert_eq!(*log.borrow(), ["blue", "system", "blue", "system"]);
    cx.update(|window, _| {
        let picked = |index: usize| {
            gpui_kit::base::test_support::find(window, &[], &("highlight", index).into())
                .expect("rendered option")
                .selected()
        };
        assert_eq!([picked(0), picked(1)], [Some(true), Some(false)]);
    });
}

#[gpui_kit::test]
fn settings_say_which_page_and_highlight_are_picked(cx: &mut TestAppContext) {
    let (_, cx) = show(cx, |_, cx| {
        let p = Palette::of(cx);
        let options = [(0, "System".into(), p.accent), (1, "Blue".into(), p.accent)];
        let pages = vec![
            SettingsPage::new(0, "Appearance", "sun"),
            SettingsPage::new(1, "Shortcuts", "keyboard"),
        ];
        SettingsPanel::new(pages, 0, |_, _, _| {})
            .child(highlight_row(&p, "", options, 1, |_, _, _| {}))
            .into_any_element()
    });
    cx.update(|window, _| {
        let picked = |name: &'static str, index: usize| {
            gpui_kit::base::test_support::find(window, &[], &(name, index).into())
                .expect("rendered choice")
                .selected()
        };
        for (name, first) in [("settings-page", true), ("highlight", false)] {
            assert_eq!(picked(name, 0), Some(first), "{name}");
            assert_eq!(picked(name, 1), Some(!first), "{name}");
        }
    });
}

#[gpui_kit::test]
fn rows_and_icon_buttons_report_a_role_and_a_name(cx: &mut TestAppContext) {
    use gpui_kit::{Role, StatefulInteractiveElement as _, TestSupportExt as _};
    let (_, cx) = show(cx, |_, cx| {
        let p = Palette::of(cx);
        div()
            .child(
                icon_button(&p, "star", "star", "Add star")
                    .on_click(|_, _, _| {})
                    .test_support(),
            )
            .child(
                list_row("inbox", &p, "Inbox", true)
                    .on_click(|_, _, _| {})
                    .test_support(),
            )
            .child(
                list_row("home", &p, "Home", false)
                    .role(Role::Link)
                    .test_support(),
            )
            .into_any_element()
    });
    cx.update(|window, _| {
        for (id, role, label, selected) in [
            ("star", Role::Button, "Add star", None),
            ("inbox", Role::ListBoxOption, "Inbox", Some(true)),
            ("home", Role::Link, "Home", Some(false)),
        ] {
            let item =
                gpui_kit::base::test_support::find(window, &[], &id.into()).expect("rendered item");
            assert_eq!(item.role(), Some(role), "{id}");
            assert_eq!(item.label(), Some(label), "{id}");
            assert_eq!(item.selected(), selected, "{id}");
        }
    });
}

#[gpui_kit::test]
fn a_segmented_control_is_as_wide_as_it_says(cx: &mut TestAppContext) {
    use gpui_kit::{FontWeight, InteractiveElement as _, TestSupportExt as _};
    const LABELS: [&str; 3] = ["3 months", "2 years", "Everything"];
    let (_, cx) = show(cx, |_, cx| {
        let options = LABELS.map(|label| (label, label.into()));
        segmented("keep", &Palette::of(cx), options, "2 years", |_, _, _| {})
            .id("whole")
            .flex_none()
            .test_support()
            .into_any_element()
    });
    cx.update(|window, _| {
        let drawn = gpui_kit::base::test_support::find(window, &[], &"whole".into())
            .expect("rendered control")
            .bounds()
            .size
            .width;
        let mut medium = window.text_style().font();
        medium.weight = FontWeight::MEDIUM;
        let said = segmented_width(LABELS, |label, size| {
            let run = gpui_kit::TextRun {
                len: label.len(),
                font: medium.clone(),
                ..Default::default()
            };
            window
                .text_system()
                .shape_line(label.into(), px(size), &[run], None)
                .width()
                .into()
        });
        assert!(
            (said - f32::from(drawn)).abs() <= LABELS.len() as f32,
            "said {said}, drawn {drawn:?}"
        );
    });
}

#[gpui_kit::test]
fn an_installed_palette_wins_over_the_theme(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        let mut palette = Palette::of(cx);
        palette.accent = gpui_kit::red();
        palette.install(cx);
        assert_eq!(Palette::of(cx).accent, gpui_kit::red());
    });
}
