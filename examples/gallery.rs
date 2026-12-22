//! Draws every widget with GPUI, off screen, in dark and light with both accents:
//! `cargo run --example gallery -- <directory>` writes the PNGs there.

use std::sync::Arc;

use gpui_kit::component::Root;
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::*;
use gpui_widgets::{
    Button, Metal as _, Palette, Switch, dp, engraved, kbd, list_row, meta, overline, pill,
    segmented, tooltip,
};

struct Gallery {
    palette: Palette,
    window: Hsla,
    pin: Entity<InputState>,
    search: Entity<InputState>,
}

fn row(children: impl IntoIterator<Item = AnyElement>) -> Div {
    div().flex().items_center().gap(dp(12.)).children(children)
}

fn column() -> Div {
    div().flex().flex_col()
}

impl Gallery {
    fn unlock(&self) -> Div {
        let p = &self.palette;
        column()
            .plate(p)
            .rounded(dp(8.))
            .w(dp(340.))
            .p(dp(32.))
            .gap(dp(12.))
            .items_center()
            .child(engraved(p, "LOCKED", 11., p.accent_text()))
            .child(engraved(p, "Quick unlock", 28., p.text))
            .child(engraved(
                p,
                "The vault stays open behind this screen",
                14.,
                p.text_secondary,
            ))
            .child(
                div()
                    .w(dp(220.))
                    .child(Input::new(&self.pin).well(p, true).rounded(dp(6.))),
            )
            .child(row([
                Button::new("unlock")
                    .label("Unlock")
                    .primary()
                    .palette(p)
                    .into_any_element(),
                Button::new("full-lock")
                    .label("Full Lock")
                    .palette(p)
                    .into_any_element(),
            ]))
    }

    fn controls(&self) -> Div {
        let p = &self.palette;
        let button = |id: &'static str| Button::new(id).palette(p);
        let vaults = [(0, "All".into()), (1, "Home".into()), (2, "Work".into())];
        column()
            .w(dp(330.))
            .gap(dp(10.))
            .child(overline(p, "Primary"))
            .child(row(["rest", "hover", "press", "focus"].map(|id| {
                button(id)
                    .label("Save")
                    .primary()
                    .on_click(|_, _, _| {})
                    .into_any_element()
            })))
            .child(overline(p, "Neutral, danger, ghost, held, disabled"))
            .child(row([
                button("edit").label("Edit").into_any_element(),
                button("trash").label("Trash").danger().into_any_element(),
                button("ghost").label("Ghost").ghost().into_any_element(),
                button("held")
                    .label("Held")
                    .selected(true)
                    .into_any_element(),
                button("off").label("Off").disabled(true).into_any_element(),
            ]))
            .child(overline(p, "Sizes"))
            .child(row([
                button("xs").label("XSmall").xsmall().into_any_element(),
                button("s").label("Small").small().into_any_element(),
                button("m").label("Medium").into_any_element(),
                button("menu")
                    .label("Menu")
                    .dropdown_caret(true)
                    .into_any_element(),
            ]))
            .child(overline(p, "Field, options, switches"))
            .child(Input::new(&self.search).well(p, false).rounded(dp(6.)))
            .child(row([
                segmented("vaults", p, vaults, 0, |_, _, _| {}).into_any_element(),
                Switch::new("on")
                    .checked(true)
                    .palette(p)
                    .into_any_element(),
                Switch::new("off-switch").palette(p).into_any_element(),
            ]))
            .child(row([
                pill(p, "Family", p.accent).into_any_element(),
                kbd(p, "Ctrl+L").into_any_element(),
                tooltip::bubble(p, &"Lock".into(), &"Ctrl+L".into()).into_any_element(),
            ]))
    }

    fn list(&self) -> Div {
        let p = &self.palette;
        let items = [
            ("Citi Double Cash", "Home"),
            ("GitHub", "Work"),
            ("Home Assistant", "Home"),
        ];
        column()
            .plate(p)
            .rounded(dp(8.))
            .w(dp(280.))
            .p(dp(8.))
            .children(items.into_iter().enumerate().map(|(index, (name, vault))| {
                list_row(("item", index), p, index == 1)
                    .h(dp(38.))
                    .px(dp(10.))
                    .justify_between()
                    .text_size(dp(15.))
                    .child(name)
                    .child(meta(
                        vault,
                        if index == 1 {
                            p.text_secondary
                        } else {
                            p.text_muted
                        },
                    ))
            }))
    }
}

impl Render for Gallery {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .flex()
            .items_start()
            .gap(dp(40.))
            .p(dp(40.))
            .bg(self.window)
            .text_color(self.palette.text)
            .font_family("DM Sans")
            .child(self.unlock())
            .child(self.controls())
            .child(self.list())
    }
}

fn palette(dark: bool, accent: u32, on_accent: u32) -> (Palette, Hsla) {
    let pick = |on_dark: u32, on_light: u32| rgb(if dark { on_dark } else { on_light }).into();
    let palette = Palette {
        dark,
        raised: pick(0x2b2d30, 0xffffff),
        sunken: pick(0x111214, 0xececee),
        hover: pick(0x35373b, 0xe6e6ea),
        border: pick(0x43454a, 0xd5d5da),
        text: pick(0xdfe1e5, 0x17161c),
        text_secondary: pick(0xb8babe, 0x45434d),
        text_muted: pick(0x8e9093, 0x6b6974),
        accent: rgb(accent).into(),
        on_accent: rgb(on_accent).into(),
        danger: pick(0xdb5c5c, 0xd64545),
        mono_font: "Liberation Mono".into(),
    };
    (palette, pick(0x1e1f22, 0xf2f2f4))
}

/// Writes `<path>.png`, then the same with a button hovered, pressed and focused.
fn draw(
    cx: &mut HeadlessAppContext,
    path: &str,
    (palette, background): (Palette, Hsla),
) -> anyhow::Result<()> {
    let window = cx.open_window(size(px(1390.), px(500.)), |window, cx| {
        let mut input =
            |hint: &'static str| cx.new(|cx| InputState::new(window, cx).placeholder(hint));
        let (pin, search) = (input("Enter PIN"), input("Search"));
        let gallery = cx.new(|_| Gallery {
            palette,
            window: background,
            pin,
            search,
        });
        cx.new(|cx| Root::new(gallery, window, cx))
    })?;
    cx.simulate_window_scale_factor_change(window.into(), 2.);
    let shoot = |cx: &mut HeadlessAppContext, name: &str| -> anyhow::Result<()> {
        cx.run_until_parked();
        cx.update_window(window.into(), |_, window, cx| window.draw(cx).clear(cx))?;
        cx.capture_screenshot(window.into())?
            .save(format!("{path}{name}.png"))?;
        Ok(())
    };
    shoot(cx, "")?;
    let send = |cx: &mut HeadlessAppContext, input: PlatformInput| {
        cx.update_window(window.into(), |_, window, cx| {
            window.dispatch_event(input, cx);
        })
    };
    // On the first Save button.
    let hover = point(px(520.), px(80.));
    send(
        cx,
        PlatformInput::MouseMove(MouseMoveEvent {
            position: hover,
            ..Default::default()
        }),
    )?;
    shoot(cx, "-hover")?;
    send(
        cx,
        PlatformInput::MouseDown(MouseDownEvent {
            button: MouseButton::Left,
            position: hover,
            click_count: 1,
            ..Default::default()
        }),
    )?;
    shoot(cx, "-press")?;
    // The pointer does not move focus. Tab uses the Root's focus order.
    cx.update_window(window.into(), |_, window, cx| {
        window.dispatch_keystroke(Keystroke::parse("tab").expect("a key"), cx);
    })?;
    shoot(cx, "-focus")?;
    send(
        cx,
        PlatformInput::MouseUp(MouseUpEvent {
            button: MouseButton::Left,
            position: hover,
            click_count: 1,
            ..Default::default()
        }),
    )?;
    let segment = point(px(585.), px(400.));
    send(
        cx,
        PlatformInput::MouseMove(MouseMoveEvent {
            position: segment,
            ..Default::default()
        }),
    )?;
    send(
        cx,
        PlatformInput::MouseDown(MouseDownEvent {
            button: MouseButton::Left,
            position: segment,
            click_count: 1,
            ..Default::default()
        }),
    )?;
    shoot(cx, "-segment-press")?;
    Ok(())
}

fn main() -> anyhow::Result<()> {
    let directory = std::env::args().nth(1).expect("an output directory");
    let text = Arc::new(gpui_renderer_wgpu::CosmicTextSystem::new("DM Sans"));
    let mut cx = HeadlessAppContext::with_platform(
        text,
        Arc::new(gpui_kit::assets::Assets),
        gpui_kit::platform::current_headless_renderer,
    );
    cx.update(|cx| {
        gpui_kit::init(cx);
        pi_theme::init(cx)
    })?;
    for (name, dark, accent, on_accent) in [
        ("dark-amber", true, 0xe6b450, 0x0b0e14),
        ("dark-blue", true, 0x366ffb, 0xffffff),
        ("light-amber", false, 0xe6b450, 0x0b0e14),
        ("light-blue", false, 0x366ffb, 0xffffff),
    ] {
        let path = format!("{directory}/{name}");
        draw(&mut cx, &path, palette(dark, accent, on_accent))?;
    }
    Ok(())
}
