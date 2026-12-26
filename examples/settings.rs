//! Draws the settings panel off screen: `cargo run --example settings -- <directory>`.

use std::sync::Arc;

use gpui_kit::component::Root;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::*;
use gpui_widgets::shortcuts::{FixedKey, Shortcut, Shortcuts};
use gpui_widgets::{
    Highlight, INTERFACE_SIZES, Palette, SettingsPage, SettingsPanel, ShortcutsPage, Switch, group,
    highlight_row, interface_size_row, row,
};

actions!(settings_example, [Lock, Search, CopyPassword, Archive]);

struct Icons;

impl AssetSource for Icons {
    fn load(&self, path: &str) -> anyhow::Result<Option<std::borrow::Cow<'static, [u8]>>> {
        Ok(gpui_widgets::icon_asset(path).map(Into::into))
    }

    fn list(&self, _: &str) -> anyhow::Result<Vec<SharedString>> {
        Ok(Vec::new())
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Page {
    General,
    Appearance,
    Shortcuts,
}

struct Settings {
    page: Page,
    background: Hsla,
    highlight: Highlight,
    size: u16,
    shortcuts: Entity<ShortcutsPage>,
}

impl Settings {
    fn appearance(&self, p: &Palette, cx: &Context<Self>) -> AnyElement {
        let (view, sized) = (cx.entity(), cx.entity());
        let options = Highlight::ALL.map(|highlight| {
            let color = match highlight {
                Highlight::System => rgb(0xe6b450),
                Highlight::Blue => rgb(0x366ffb),
            };
            (highlight, highlight.label().into(), color.into())
        });
        let rows = vec![
            highlight_row(
                p,
                "System follows the Noctalia colours.",
                options,
                self.highlight,
                move |highlight, _, cx| view.update(cx, |view, _| view.highlight = highlight),
            ),
            interface_size_row(p, &INTERFACE_SIZES, self.size, 1.25, move |size, _, cx| {
                sized.update(cx, |view, _| view.size = size);
            }),
        ];
        group(p, None, rows)
    }

    fn general(&self, p: &Palette) -> AnyElement {
        let switch = |id: &'static str, on| Switch::new(id).palette(p).checked(on);
        let field = |text: &'static str| {
            use gpui_widgets::Metal as _;
            div()
                .w(px(240.))
                .h(px(34.))
                .px_3()
                .flex()
                .items_center()
                .rounded_md()
                .well(p, false)
                .child(text)
        };
        div()
            .flex()
            .flex_col()
            .gap_6()
            .child(group(
                p,
                Some("Applications"),
                vec![row(
                    p,
                    "Sort by most used",
                    "Show the applications used most first when the search is empty.",
                    switch("a", true),
                )],
            ))
            .child(group(
                p,
                Some("Launching"),
                vec![
                    row(
                        p,
                        "Terminal command",
                        "Starts a terminal application, for example xterm -e.",
                        field("kitty -e"),
                    ),
                    row(
                        p,
                        "Use app2unit",
                        "Start applications through app2unit.",
                        switch("b", false),
                    ),
                    row(
                        p,
                        "Use custom launch prefix",
                        "Start applications with the command below.",
                        switch("c", false),
                    ),
                    row(
                        p,
                        "Custom launch prefix",
                        "The command that starts each application.",
                        field(""),
                    ),
                ],
            ))
            .into_any_element()
    }
}

impl Render for Settings {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = Palette::of(cx);
        let view = cx.entity();
        let pages = vec![
            SettingsPage::new(Page::General, "General", "sliders-horizontal"),
            SettingsPage::new(Page::Appearance, "Appearance", "sun"),
            SettingsPage::new(Page::Shortcuts, "Shortcuts", "keyboard"),
        ];
        let content = match self.page {
            Page::General => self.general(&p),
            Page::Appearance => self.appearance(&p, cx),
            Page::Shortcuts => self.shortcuts.clone().into_any_element(),
        };
        let pick = move |page, _: &mut Window, cx: &mut App| {
            view.update(cx, |view, cx| {
                view.page = page;
                cx.notify();
            });
        };
        div()
            .size_full()
            .bg(self.background)
            .font_family("DM Sans")
            .child(
                SettingsPanel::new(pages, self.page, pick)
                    .done("Done", |_, _, _| {})
                    .child(content),
            )
    }
}

fn palette(dark: bool, accent: u32, on_accent: u32) -> (Palette, Hsla) {
    let pick = |on_dark: u32, on_light: u32| rgb(if dark { on_dark } else { on_light }).into();
    let palette = Palette {
        dark,
        raised: pick(0x2b2d30, 0xffffff),
        sunken: pick(0x161719, 0xebebed),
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

fn install_shortcuts(cx: &mut App) -> anyhow::Result<()> {
    let shortcut = |id, group: &str, label: &str, defaults, action| Shortcut {
        id,
        group: SharedString::from(group.to_owned()),
        label: SharedString::from(label.to_owned()),
        defaults,
        contexts: &[],
        action,
    };
    let file = std::env::temp_dir().join(format!("shortcuts-{}.json", std::process::id()));
    std::fs::write(&file, r#"{"search": ["ctrl-shift-f"]}"#)?;
    let installed = Shortcuts::new(vec![
        shortcut("lock", "Vault", "Lock the vault", &["ctrl-l"], || {
            Box::new(Lock)
        }),
        shortcut("search", "Vault", "Search", &["ctrl-f", "/"], || {
            Box::new(Search)
        }),
        shortcut("archive", "Items", "Archive", &["g a"], || {
            Box::new(Archive)
        }),
        shortcut("copy", "Items", "Copy password", &["ctrl-shift-c"], || {
            Box::new(CopyPassword)
        }),
    ])
    .fixed(vec![
        FixedKey {
            keys: &["ctrl-q"],
            group: "App".into(),
            label: "Quit".into(),
        },
        FixedKey {
            keys: &[
                "up",
                "down",
                "left",
                "right",
                "home",
                "end",
                "pageup",
                "pagedown",
                "ctrl-home",
                "ctrl-end",
            ],
            group: "App".into(),
            label: "Move in a list of items".into(),
        },
    ])
    .install(&file, cx);
    std::fs::remove_file(file)?;
    installed
}

fn draw(
    cx: &mut HeadlessAppContext,
    path: &str,
    colors: (Palette, Hsla),
    width: f32,
) -> anyhow::Result<()> {
    let (palette, background) = colors;
    cx.update(|cx| palette.install(cx));
    let window = cx.open_window(size(px(width), px(740.)), |window, cx| {
        let shortcuts = cx.new(ShortcutsPage::new);
        let settings = cx.new(|_| Settings {
            page: Page::Appearance,
            background,
            highlight: Highlight::System,
            size: 100,
            shortcuts,
        });
        cx.new(|cx| Root::new(settings, window, cx))
    })?;
    cx.simulate_window_scale_factor_change(window.into(), 2.);
    let shoot = |cx: &mut HeadlessAppContext, name: &str| -> anyhow::Result<()> {
        cx.run_until_parked();
        cx.update_window(window.into(), |_, window, cx| window.draw(cx).clear(cx))?;
        cx.capture_screenshot(window.into())?
            .save(format!("{path}{name}.png"))?;
        Ok(())
    };
    let click = |cx: &mut HeadlessAppContext, id: ElementId| {
        cx.update_window(window.into(), |_, window, cx| window.click(id, cx))
    };
    let press = |cx: &mut HeadlessAppContext, key: &'static str| {
        cx.update_window(window.into(), |_, window, cx| {
            window.dispatch_keystroke(Keystroke::parse(key).expect("a key"), cx);
        })
    };
    shoot(cx, "-appearance")?;
    click(cx, ("settings-page", 0_usize).into())?;
    shoot(cx, "-general")?;
    click(cx, ("settings-page", 2_usize).into())?;
    shoot(cx, "-shortcuts")?;
    click(cx, ("copy", 0_usize).into())?;
    shoot(cx, "-recording")?;
    press(cx, "ctrl-l")?;
    shoot(cx, "-question")?;
    Ok(())
}

fn main() -> anyhow::Result<()> {
    let directory = std::env::args().nth(1).expect("an output directory");
    let text = Arc::new(gpui_renderer_wgpu::CosmicTextSystem::new("DM Sans"));
    let mut cx = HeadlessAppContext::with_platform(
        text,
        Arc::new(Icons),
        gpui_kit::platform::current_headless_renderer,
    );
    cx.update(|cx| {
        gpui_kit::init(cx);
        pi_theme::init(cx)?;
        gpui_widgets::input::bind_keys(cx);
        install_shortcuts(cx)
    })?;
    draw(
        &mut cx,
        &format!("{directory}/dark"),
        palette(true, 0xe6b450, 0x0b0e14),
        900.,
    )?;
    draw(
        &mut cx,
        &format!("{directory}/narrow"),
        palette(true, 0x366ffb, 0xffffff),
        520.,
    )?;
    draw(
        &mut cx,
        &format!("{directory}/light"),
        palette(false, 0x366ffb, 0xffffff),
        900.,
    )
}
