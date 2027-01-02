# Interface

It is made with [Slint](https://slint.dev) 1.19. `build.rs` compiles `ui/main.slint` and everything it imports, so **an error in the interface appears in `cargo check`**.

## Files of `native/ui/`

| File | What it has |
|---|---|
| `common.slint` | The `Texts` struct, every struct and enum shared with Rust, the globals `App` and `Theme`, and the shared components |
| `main.slint` | `MainWindow`: title bar, tabs, list, side panel, status bar, and where every dialog is opened. Its properties and callbacks are what Rust sees |
| `classic.slint` | The window of the themes that look like the client of SA-MP: menus, buttons, table, panel and tabs. Only how it is: what it does is in `main.slint` |
| `dialogs.slint` | Join, filter, add, link, settings, update, failure and reset windows |
| `profiles.slint` | Profiles tab, and its windows: edit, clone, install SA-MP, components |
| `mods.slint` | Mods tab, and its windows: a mod, confirm, first notice, own mod |
| `gallery.slint` | Screenshots and chats |
| `icons/` | SVG and PNG |
| `fonts/` | Montserrat, embedded |

## Names between Slint and Rust

Slint uses hyphens and Rust underscores:

| In `main.slint` | In Rust |
|---|---|
| `in property <bool> auto-mods` | `window.set_auto_mods(true)`, `window.get_auto_mods()` |
| `callback toggle-auto-mods` | `window.on_toggle_auto_mods(move \|\| ...)` |
| `App.texts.auto-mods` | `texts.auto_mods` |
| `Dialog.own-mod` | `Dialog::OwnMod` |
| `[string]` | `ModelRc<SharedString>` |

Only the properties and callbacks of `MainWindow`, and the globals, can be used from Rust. Those of a window inside it have to be connected in `main.slint`:

```slint
if root.dialog == Dialog.settings: SettingsWindow {
    auto-mods: root.auto-mods;                          // value, from Rust to the window
    toggle-auto-mods => { root.toggle-auto-mods(); }    // event, from the window to Rust
    tab <=> root.settings-tab;                          // both ways
}
```

`in` is only written from outside, `out` only from inside, `in-out` from both, and `private` is not seen outside. A struct or enum that Rust uses has to be in the `export { ... }` list of `main.slint`.

## Colors and sizes

The user chooses a theme, so a color written by hand looks wrong in some of them. Use the ones of `Theme`, in `common.slint`:

| Use | Name |
|---|---|
| Tabs, and what is selected | `Theme.accent`, and `Theme.on-accent` for what is written over it |
| The selected server | `Theme.selected`, and `Theme.on-selected` for what is written over it |
| Background of the window, of a box, of a field | `Theme.background`, `Theme.item`, `Theme.input` |
| Outline of the boxes and buttons, which some themes do not have | `Theme.edge` |
| Lines, and outline of the windows over the launcher | `Theme.border` |
| Text: normal, secondary, very dim | `Theme.text`, `Theme.placeholder`, `Theme.text-dim` |
| Buttons | `Theme.button`, `Theme.button-hover` |
| Icons, which are gray | `Theme.icon` |
| Connect | `Theme.play` for its icon, `Theme.green` for buttons |
| Text over `Theme.green` | `Theme.on-green` |
| Text over `Theme.danger` | `Theme.on-color`, never `Theme.text`: it is dark in the light themes |
| Fine, to look at, wrong, turned off | `Theme.good`, `Theme.warning`, `Theme.error`, `Theme.off` |
| Favorites, and what is removed | `Theme.favorite` |
| Ping | `Theme.signal-color(signal)` |
| Corners: of what is small, of a box, of a button | `Theme.radius`, `Theme.box-radius`, `Theme.button-radius` |
| Row height, and size of the text | `Theme.row-height`, `Theme.text-size`, `Theme.title-size` |

With `Theme.client`, `main.slint` uses the parts of `classic.slint` instead of its own title buttons, tabs, search, list and selected server. Something new there has to be in both.

Its two themes follow the legacy ones of the launcher of open.mp, in colors and in sizes: text of 11 px, rows of 19 px, boxes with their name over the outline. `Theme.panel`, `Theme.stripe` and the `Theme.tool-...` colors are only for them. The dark one has to stay right after the light one in `Theme.all`: "View" > "Dark mode" goes from one to the other. The sizes that the user gives to the lists with a `Splitter` are not saved.

The themes are in `Theme.all`. Each one only has what makes it different (`ThemeColors`); the rest depends on whether it is light and on its `look`. `Theme.current` is the chosen one, and everything follows it at once: `apply_theme` in `main.rs` sets it. Look at a new color in a dark theme and in a light one.

`Look` is how a theme draws everything besides its colors:

| `Look` | How it is |
|---|---|
| `outlined` | The usual one: boxes, buttons and tabs with an outline |
| `soft` | Without outlines, like the launcher of open.mp |
| `plain` | No boxes around the lists, underlined tabs and fields, round buttons |
| `classic` | The client of SA-MP: everything is where that program had it, from `classic.slint` |
| `bevel` | A table with small rows, and a title bar, with edges in relief, like Windows 98 |
| `terminal` | The same like a console: what is selected is filled with the accent |

Prefer a property of `Theme` that depends on the look (`Theme.edge`, `Theme.list`, `Theme.tab-color()`) to asking for the look in a component. Something to press that is not one of the shared buttons needs `if Theme.bevel: Bevel { sunken: touch.pressed; }`. The old looks use fonts of Windows (`Theme.font`): they are not in the launcher, and another one replaces them where they do not exist. A new component has to be looked at in one theme of each look.

## Shared components

All of them are in `common.slint`. Use them before making a new one.

| Component | For |
|---|---|
| `Label` | Text. Cut with `…` unless it has `wrap: word-wrap` and `min-width: 0` |
| `Icon` | One image, with a color and whole pixels |
| `IconBox`, `WindowButton` | A button that is only an icon. Always with a `tip` |
| `TextButton` | A button with text. `main: true` for the important one, `danger: true` for deleting |
| `InstallButton` | A button that shows its progress |
| `Field`, `NicknameField` | To write. The second one suggests the last nicknames |
| `Switch`, `CheckBox` | On and off |
| `PopupList` | To choose one of a list |
| `ThinScrollBar` | The only scroll bar used |
| `ErrorBox` | The red box with an error |
| `Title`, `Fact` | Icon with a title, and name with its value |
| `TipArea` | To give a tooltip to something that is not a button |
| `Tab`, `SignalBars` | A tab, and the bars of the ping |
| `Modal` | The base of every window over the launcher |

## Windows over the launcher

There are no second windows of the system. Each dialog is a `Modal` inside `MainWindow`, shown by `root.dialog`, which has a value of the `Dialog` enum (`main.slint`). `Dialog.none` closes it. From Rust: `window.set_dialog(Dialog::Settings)`.

The one to join a server is apart, with `join-open`, because it can be over another.

`Modal` closes with Escape, the cross, or a click outside, and calls `accepted` with Enter. It grows with its longest text up to `box-max-width`.

`dialog-error` is the text of the red box of the open dialog. It is set with `Ui::show_error`.

## Tabs

`root.tab` in `main.slint`, with the same numbers as `TAB_*` in `main.rs`:

| 0 | 1 | 2 | 3 | 4 | 5 |
|---|---|---|---|---|---|
| All | Partners | Favorites | Recent | Profiles | Mods |

The first four share the list. `settings-tab`, in the Settings window:

| 0 | 1 | 2 | 3 | 4 | 5 | 6 |
|---|---|---|---|---|---|---|
| Advanced | Features | SA-MP | Themes | Languages | Diagnosis | About |

## Rules of the renderer

The launcher draws with the processor, to use less memory. So:

- **Icons**: SVG with a square `viewBox`, one color (`black`; the color is given in the interface), and sizes in whole pixels. `ui/icons/exe.svg` is a good model.
- **Photos and covers** are not scaled by Slint: `icons::cover` gives them in their exact size.
- **Text** is gray on its edges, never with colors (ClearType). Avoid thin weights and very small sizes.
- There are no blurs, shadows or complicated gradients.
- A continuous animation uses the processor all the time. Do not leave one running.

## Before finishing a change of the interface

- Look at it in the real window, in the three languages. Portuguese and Spanish are longer than English.
- Look at it with the size that the window opens with, which is also the smallest, and maximized.
- Every button that is only an icon has a `tip`.
- Every text comes from `App.texts`.
- It closes with Escape.
