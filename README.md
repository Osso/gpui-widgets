# gpui-widgets

Bevelled-metal widgets shared by our GPUI apps, in the active theme's colours. For `gpui-kit` 1.1, on GPUI or GPUI Fast.

```toml
gpui-widgets = { git = "https://github.com/Osso/gpui-widgets", rev = "<commit>" }
```

Mix freely with gpui-kit: the surfaces work on any styled element, and `Button` takes the same builder calls as gpui-component's.

```rust
use gpui_widgets::{Button, Metal as _, Palette};

let p = &Palette::of(cx);
div()
    .plate(p) // a bevelled card
    .rounded_lg()
    .child(div().text_size(dp(28.)).text_color(p.text).child("Quick unlock"))
    .child(Input::new(&self.pin).bordered(false).well(p, focused)) // gpui-kit's own input
    .child(Button::new("unlock").label("Unlock").primary().on_click(unlock))
```

## Colours

`Palette::of(cx)` reads gpui-component's theme, so the accent, dark and light follow the app. An app without gpui-component (`default-features = false`) builds a `Palette` and calls `palette.install(cx)` whenever its colours change. A widget on a surface with other colours takes `.palette(&p)`.

Metal tones are worked out from the palette. Tests hold these rules for amber and blue, dark and light: words on the accent are at least as readable as on the flat accent (up to 4.5:1), and small accent text (`Palette::accent_text`) is readable on a card, and a state color passed through `Palette::text_on_selected_bar` is readable on a selected row.

## Rules for apps

- Do not set `.bg`, `.border_color` or `.shadow` on a widget from here: it replaces the metal.
- gpui-component's own `Button` loses a gradient on hover. Use this crate's `Button`.
- On gpui-kit's `Input` and `Textarea`, call `.bordered(false)` before `.well(&p, focused)` so only the well draws a focus ring.
- Buttons in gpui-kit's own alert dialogs and popup menus are drawn by gpui-kit and stay flat.
- Focus moves with Tab only inside gpui-kit's `Root`.

## Coming from gpui-component's `Button`

| There | Here |
|---|---|
| `.with_size(Size::XSmall)`, `Small`, `Large` | `.xsmall()`, `.small()`, `.large()` |
| `.with_size(Size::Medium)` | nothing: the default |
| `.outline()` | nothing: a neutral key has an edge |
| `.primary()`, `.danger()`, `.ghost()`, `.selected(..)`, `.disabled(..)`, `.tooltip(..)`, `.dropdown_caret(..)`, `.dropdown_menu(..)` | the same |

## Custom views

- For buttons that must remain a `Div` for the caller's `.id()` and event handlers, use `button(&p, ButtonKind::Secondary, "Close", Some("esc"))`. It shares the face and sizing of `Button`. For an eased primary, call `glow(&p, button.id(id), id, true)`.
- `list_row`, `icon_button` and `icon_button_nudged` take the name that accessibility clients read and set the role. `button` is only a face: give it an id, `.role(Role::Button)` and `.aria_label(..)`. An icon-only `Button` takes its name from `.tooltip(..)` or `.accessibility_label(..)`.
- For choices that can be on or off, or a list of choices that must wrap, use a row of `Button::option(on)`: tinted with a check mark while on. Do not make a chosen option `.primary()`. `.selected(..)` is for the button whose menu is open.
- `segmented` does not wrap. Where the options can be wider than the row, compare `segmented_width(..)` with the room and show a list instead.
- `icon` loads `icons/<name>.svg` from the app's `AssetSource`. For `kbd`'s key symbols and the callouts, let that source fall back to `icon_asset(path)`, which has this crate's own icons. Supply any other named icons yourself. `shown` converts Mac modifier notation to PC key names off macOS.
- Register `input::bind_keys(cx)` once or include `input::bindings()` in your own key map. Put `input::TextInput::new(cx, hint)` inside a `.well(&p, focused)` container. It draws in `Palette::of(cx)`, so it follows a change of theme while it is open.
- Call `set_reduced_motion` on the UI thread when the desktop setting changes. `glide` documents drag sources, slots, drop listeners and the window layer.

## Sidebar

Every place an app's sidebar goes to is a `nav_row`: the icon, the name and the selected look are the same in every app and in the settings' list of pages. It shows no key; the Shortcuts page lists the keys. A row that is dragged, dropped on, indented, or shows a picture, a coloured icon or a fold arrow is the app's own element with `nav_look`, and in it a `nav_label` and a `nav_count`; it sets no text size or colour itself, and a height (`.h(..)` after `nav_look`) only when it has two lines of text. `list_row` is for rows of content: messages, files, hosts.

- Embed the icons you name with `gpui_kit::assets::icon_assets!`: the default `Assets` has only some of the Lucide set, and a missing icon is blank without an error.
- Give the sidebar its padding and gaps in `gpui_widgets::dp`, so that the rows line up with the Settings row.

## Settings

Every app shows the same settings: `sidebar_footer` with `settings_entry` at the bottom of the sidebar, then `SettingsPanel` over the whole window (pages beside their content, above it in a narrow window), `highlight_row`, `interface_size_row` and `ShortcutsPage`. The app keeps and applies the highlight and the size, and adds its own rows (`group`, `row`) and pages. Groups are flat: thin lines, no box, and no side padding, so a row of your own must not set one.

```rust
gpui_widgets::input::bind_keys(cx);
Shortcuts::new(vec![Shortcut {
    id: "lock",             // its name in the file: never change it
    group: "Vault".into(),
    label: "Lock".into(),
    defaults: &["ctrl-l"],  // "g i" is two steps
    contexts: &["Vault"],   // none: anywhere
    action: || Box::new(Lock),
}])
.fixed(vec![FixedKey { keys: &["ctrl-q"], group: "App".into(), label: "Quit".into() }])
.install(config_dir.join("shortcuts.json"), cx)?;
```

- `install` binds the keys, so remove the app's own `KeyBinding`s for those actions. It leaves all other bindings alone; bind those first.
- Settings replace everything in the main window, the sidebar too: no card, no second window. `.done(..)` closes them, and so do Escape and the key that opened them.
- `SettingsPage::new` takes the page's icon by name; its documentation lists those of the common pages. The library has these and "settings": answer with `icon_asset(path)` in the app's `AssetSource`.
- Only settings in part of a window (the browser's tab) give `SettingsPanel` a `.width(..)`.
- Show keys with `shortcuts::hint("lock", cx)`, never as fixed text.
- `install` returns an error that names the saved entries it left out, or the file it could not read; show it. Everything else is bound, and an unreadable file is never written over.
- An app that keeps the changes with its other settings calls `.install_with(changes, save, cx)`. A change that `save` cannot store is not made. When that file is edited outside the app, call `shortcuts::replace(changes, cx)`.
- `.refuse(..)` keeps keys that the app uses itself (letters that find a file) from being picked. `.last(..)` holds bindings that must win over the table's.
- Share one `ScrollHandle` between `SettingsPanel::track_scroll` and `ShortcutsPage::track_scroll`, so Tab brings a key into view. On Escape, call `cancel_question` first; when the settings close, call `clear`.
- A key the user picks that types something does not run in text fields. If the app has text fields of its own, name their key contexts with `.inputs(..)`.
- `cargo run --example settings -- <directory>` draws the pages.

## When a widget changes

An app gets a change when it raises its pin, so the tests here do not show what breaks there. A new size moves everything below it, and an app's test may click at a fixed place. Before you send a new revision to the apps:

1. Run `cargo test --test settings --test behaviour` and look at the gallery and settings pictures.
2. Find who uses the widget: `rg -l '\bnav_row\b' ../../desktop-apps ../../system/portal-rs/dialog -g '*.rs'`. A checkout can be behind its remote (Pi Desktop and File Manager are released from another machine), so pull first. Every app below but the portal dialog draws `SettingsPanel`, which uses `nav_row`, `group` and `row`.
3. When the app raises its pin, run its tests from this table and look at the pictures they draw.

| App | Sidebar | Tests |
|---|---|---|
| browser | its own, no `nav_row` | `scripts/settings_check.py`, `scripts/config_check.py` |
| email-client | `nav_look` | `cargo test offscreen_main_and_every_settings_page`, `cargo test sidebar` |
| enpass | `settings_entry` | `cargo test settings`, `cargo test sidebar` |
| file-manager | `nav_look` | `cargo test render_tests` |
| osso-shell (shell-settings) | none | `tests/settings-app.sh` |
| phone | `nav_row` | `cargo test --bin phone-gui inbox_behavior` |
| pi-desktop | `nav_row` | `cargo test sidebar`, `cargo test settings` |
| portal-rs (dialog) | none; `list_row`, `segmented`, `Switch`, `TextInput` | `cargo test` in `dialog` |
| release-manager-desktop | `nav_row` | `cargo test render_monitor` |
| syncthing-app | `nav_row` | `cargo test pages_render_in_both_sizes` |
| youtube-music | `nav_row`, `nav_look` | `cargo test offscreen`, and `bin/test-native` for the tests that click at fixed places (`app::native_tests::keyboard::focus_return::overlays_return_focus_to_their_opener`, `app::native_tests::layout::listen_again_shelf_header_avatar_pins_and_sidebar_active_highlight`) |

Add an app here when it starts to use the library.

## Look at it

```sh
cargo run --example gallery -- /tmp/gallery
```

draws every widget off screen: dark and light, amber and blue, with a button hovered, pressed and focused.

MIT, including code derived from Nimbra by Luan Gjokaj (see LICENSE). `src/input.rs` adapts GPUI's Apache-2.0 input example (see LICENSE-APACHE).
