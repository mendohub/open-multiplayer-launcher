# Recipes

Typical changes, step by step. Paths are from `native/`. After each one: `cargo check --target i686-pc-windows-msvc`, and [the tests](./testing.md).

The best model is always something alike that already exists. Each recipe names one: search for it (`rg auto_mods`, `rg auto-mods`) and do the same in every place where it appears.

- [Change or add a text](#change-or-add-a-text)
- [Add an on and off setting](#add-an-on-and-off-setting)
- [Save something new](#save-something-new)
- [Add a window over the launcher](#add-a-window-over-the-launcher)
- [Add an option to the right-click menu](#add-an-option-to-the-right-click-menu)
- [Add an icon](#add-an-icon)
- [Change a color or a size](#change-a-color-or-a-size)
- [Add a theme](#add-a-theme)
- [Add a tab](#add-a-tab)
- [Do something slow without blocking](#do-something-slow-without-blocking)
- [Ask something to the internet](#ask-something-to-the-internet)
- [Add a command line argument](#add-a-command-line-argument)
- [Use a function of Windows](#use-a-function-of-windows)
- [Add a check to the diagnosis](#add-a-check-to-the-diagnosis)
- [Accept another compressed format](#accept-another-compressed-format)
- [Recognize another type of own mod](#recognize-another-type-of-own-mod)
- [Add a mod, or an author, to the catalog](#add-a-mod-or-an-author-to-the-catalog)
- [Add or change a version of SA-MP](#add-or-change-a-version-of-sa-mp)
- [Update omp-client.dll](#update-omp-clientdll)
- [Add a language](#add-a-language)
- [Add a dependency](#add-a-dependency)
- [Update Slint](#update-slint)
- [Change something in the game](#change-something-in-the-game)
- [Publish a version](#publish-a-version)

## Change or add a text

Model: `done_shortcut`.

1. To change one, edit it in `src/texts.rs` **in the three languages**: Spanish, Portuguese and English.
2. To add one, first declare it in the `Texts` struct of `ui/common.slint`, with hyphens: `done-something: string,`.
3. Then give it in `src/texts.rs` in the three languages, with underscores: `done_something: "...",`. It does not compile if one is missing.
4. Use it: `App.texts.done-something` in Slint, or `|texts| texts.done_something` in Rust.

Keep texts short, and look at them in the window: the longest one decides the size.

## Add an on and off setting

Model: `auto_mods`. It is in every place that has to be touched:

1. **Saved value**: a field in `Data`, in `src/store.rs`. Its default has to keep the current behavior.
2. **Texts**: name, explanation, and the messages when it is turned on and off. See the recipe above.
3. **Window**: in `SettingsWindow` (`ui/dialogs.slint`), an `in property <bool> my-setting;`, a `callback toggle-my-setting;`, and a `Card` with a `SettingTitle` and a `Switch` in its tab.
4. **Connection**: in `ui/main.slint`, the same property and callback in `MainWindow`, and both lines inside `SettingsWindow { ... }`.
5. **Rust**: in `connect` of `src/settings.rs`, a `window.on_toggle_my_setting(...)`. It changes the value, sets the property, calls `save_later()` and shows a toast.
6. **First value**: set the property in `Ui::show_settings`, in `src/settings.rs`.
7. **Use it** where it has an effect: `state.store.data.my_setting`.

If it does not work, one of the two lines of step 4 is usually missing.

## Save something new

1. Add the field to `Data` in `src/store.rs`, or to `ServerSettings` if it is different in each server.
2. It needs a default: `Data` already has `#[serde(default)]`, so older files keep working.
3. Change it through `state.store.data`, and call `Ui::save_later()`. Several changes in a row are written once.
4. Add it to the table in [data.md](./data.md).

Never rename a field: users would lose it. If it is personal, it cannot reach the log nor the report.

## Add a window over the launcher

Model: `ResetWindow`, the smallest one.

1. In `ui/dialogs.slint` (or the file of its tab), `export component MyWindow inherits Modal { ... }`.
2. In `ui/main.slint`: import it, add `my-window` to the `Dialog` enum, and show it at the end, next to the others:

   ```slint
   if root.dialog == Dialog.my-window: MyWindow {
       x: 0;
       y: 0;
       width: root.width;
       height: root.height;
       close => { root.dialog = Dialog.none; }
   }
   ```

3. Open it with `root.dialog = Dialog.my-window;` in Slint, or `window.set_dialog(Dialog::MyWindow)` in Rust.
4. If it has something to clean when it closes, do it in `changed dialog` of `ui/main.slint`, as `own-mod-closed` does. It also works when it closes with Escape.

## Add an option to the right-click menu

Model: `create-shortcut`.

1. The text, and an icon if none of the existing ones fits.
2. In `ui/main.slint`, a `MenuItem` next to the others, and a `callback` in `MainWindow`.
3. In `src/main.rs`, its `window.on_...` inside `connect_list`, and a method in `impl Ui`.
4. The server is `state.servers[state.selected?]`. The menu selects the row that was clicked.
5. Look at the menu in the last rows of the list too: it must not be cut.

## Add an icon

1. An `.svg` in `ui/icons/`, like `exe.svg`: `viewBox="0 0 16 16"`, black strokes, without width or height.
2. Use it with `@image-url("icons/name.svg")`. It is inside the executable, so nothing else is needed.

The icon of the program is `icon.ico`. Windows keeps showing the old one for some time: `build.bat` tells it to look again.

## Change a color or a size

In `Theme`, in `ui/common.slint`. Search for who uses it before changing it (`rg "Theme.accent" ui`): it changes everywhere. The ones that change with the theme are in `Theme.all`, once for each.

## Add a theme

1. In `ui/common.slint`, one more in `Theme.all`. Its `code` is saved in the settings of the user: never change it later. Its `look` says how the buttons, tabs and lists are: see [interface.md](./interface.md#colors-and-sizes). `text` and `title` are only for the ones that need them.
2. Its name, like `theme-blue`: [add a text](#change-or-add-a-text).
3. Its group, in `Theme.groups`: each one shows the next `count` themes of the list, in rows of four. With more rows, look at whether the settings still fit in the window.
4. `cargo test --target i686-pc-windows-msvc --test themes` checks that it can be read, and that it is in a group.

## Add a tab

1. In `ui/main.slint`, one more in the list of `Tab`, and its content with `if root.tab == 6: ...`.
2. In `src/main.rs`, a `TAB_` constant and its name in `TAB_NAMES`.
3. Look at every `root.tab` in `ui/main.slint`, and every `TAB_` in `src/main.rs`: comparisons such as `<` or `>=` decide which tabs show the list.
4. If it is not at the end, every number after it changes in both files.

## Do something slow without blocking

Model: `Ui::create_shortcut` in `src/main.rs`. The pattern is in [architecture.md](./architecture.md#threads).

If it can be started twice, or has to be waited for before closing, look at how `mods.rs` uses its busy state, and at `Ui::is_installing`.

## Ask something to the internet

1. In its own thread, with `net::agent(Some(timeout))`. It is the one that works in Windows 7.
2. Limit the size of what is read, and do not trust what it has.
3. A file that is going to be used or run needs a checksum: `files::obtain_release`, or `ClientFiles`.
4. Without a connection everything else has to keep working.
5. A new address is a decision of the user. Add it to [data.md](./data.md#network).

## Add a command line argument

Model: `--play` in `src/args.rs`.

1. A constant, a field in `Args`, and its case in `Args::parse`.
2. If users can use it, `USAGE`, the command line section of both READMEs, and [data.md](./data.md#command-line).
3. Its effect in `main()`, before or after `send_to_open_launcher`, depending on whether an open launcher has to do it. If so, also in `Ui::open_message`.
4. A test, like the ones at the end of `args.rs`. Errors never repeat the value: it could be a password.

## Use a function of Windows

1. Look for it in `windows-sys` (already a dependency), and add its feature in `Cargo.toml`. `windows` is only for COM interfaces, as in `shortcut.rs`.
2. **Look at "Minimum supported client" in the documentation of Microsoft.** If it is after Windows 7, it cannot be called directly: the launcher would not open there. Use `GetProcAddress`, with an alternative. Model: `corners.rs`.
3. Every `unsafe` has a `// SAFETY:` comment that says why it is correct.
4. Check the executable as explained in [testing.md](./testing.md#windows-7).

## Add a check to the diagnosis

`Subject::check` in `src/diagnosis.rs` returns the rows. Add a `CheckRow` with its level, and its texts. It runs in a thread, so it can read the disk.

To recognize another cause of a failure, `Cause` in the same file.

## Accept another compressed format

`src/archives.rs`. Everything ends up as a `.zip`, so nothing else changes:

1. The extension in `EXTENSIONS`, and the first bytes of its files where the others are recognized.
2. A function that copies each file to the `.zip`, with the same limits as the others: number of files, size and memory. Links and passwords are refused.
3. Small example files in `tests/archives/`, and a test.
4. The name of the filter in `choose_own_mod` (`src/mods.rs`), and both READMEs.

## Recognize another type of own mod

`src/own_mods.rs`. What is usually enough:

| To... | Change |
|---|---|
| Recognize another folder of the game | `GAME_FOLDERS` |
| Send a loose file to a folder, by its extension | `script_folder` |
| Treat another extension as a model, for `modloader` | `RESOURCES` |
| Tell that it needs another mod | `LOADERS` |

If not, `Layout::of` decides and `Layout::place` gives the path of each file. Add a case to the test `knows_where_the_files_go` with the files of a real mod.

## Add a mod, or an author, to the catalog

A mod does not need any change in the launcher: it is a release of the mods repository. It is explained in [publicar.md](../publicar.md#un-mod), in Spanish.

One that is downloaded from its author needs the repository in `AUTHORS`, in `src/github.rs`, and a new version of the launcher. **Only the user decides which authors are trusted.**

## Add or change a version of SA-MP

`VERSIONS` in `src/samp.rs`: name, MD5 of its `samp.dll`, and entry point, which identifies modified copies. `INSTALLABLE` has the positions of the ones that are offered, so **do not change the order of `VERSIONS`**.

The files come from `samp_clients.7z` of open.mp: only what is inside can be installed. Check it with `cargo test -- --ignored installs_and_replaces_every_version`.

## Update omp-client.dll

1. The address and the MD5 in `src/files.rs`.
2. `src/omp_client.rs` has changes for **one exact build**, by position in the file. With another, every `offset` and `original` has to be found again with a disassembler, and then `PATCHED_BUILD_MD5` updated.
3. `cargo test -- --ignored fits_in_every_client` tells if its messages are still the ones of `src/client_texts.rs`, and `knows_the_menu_of_the_game` if `OMP_RECONNECT` of `src/pause_menu.rs` is still in the same place.
4. Without that, the new file is used without changes: the launcher works, but what those patches do is lost.
5. Try it in a real game: the pause menu, reconnecting from it, the loading screen, and that F9 does nothing.

## Add a language

1. `Language` in `src/texts.rs`: the enum, `ALL`, `code`, `from_code` and `language_names`. The compiler points to what is missing.
2. All the texts in `load`.
3. The list in the languages tab of `SettingsWindow`, in the same order as `ALL`.
4. Optional: the installer (`installer/lang/`, and `$languages` in `installer/build.ps1`).

## Add a dependency

Only if what is already there cannot do it, and explaining why. Before:

1. Does it work in 32 bits and in Windows 7? Many recent ones do not.
2. Does it build with Visual C++ alone, without CMake, NASM or Perl?
3. Is its license compatible, and is it maintained?
4. Can it panic with a damaged file? In the release build that closes the launcher (`panic = "abort"`).
5. How much does the executable grow?

`default-features = false`, and only the needed features. Do not run `cargo update`: it changes everything else.

## Update Slint

Only if the user asks. The renderer in `vendor/i-slint-renderer-software` has to be **of the same version**:

1. Look at the current changes: `rg "samp-launcher patch" vendor`.
2. Replace the folder with the new version, keeping its licenses, and make the same changes.
3. Look at the text in the real window, at 100 % and at 150 % of scale: wrong spaces between letters mean that a patch is missing.
4. `vendor/windows-link` is another crate, with its own patches for Windows 7. Check the executable [in Windows 7](./testing.md#windows-7).

## Change something in the game

Read [game.md](./game.md) first: its rules are not optional. Model: `patches` in `src/camera.rs`.

1. Find the function in gta-reversed, and check its address in a real 1.0 US `gta_sa.exe` with a disassembler.
2. Check that no `samp.dll`, nor `omp-client.dll`, nor the other modules of the launcher, change the same bytes.
3. Write each `Patch` with the bytes that it replaces, and its code in `global_asm!`. The free places are in [game.md](./game.md#rules-for-a-change).
4. Call it from `game::prepare`, behind a setting: [Add an on and off setting](#add-an-on-and-off-setting). Off by default.
5. A normal test that checks that the code fits in its place, and an ignored one that compares the original bytes with a real file.
6. Try it in a copy of the game: on foot, in a vehicle, aiming, with SA-MP, and with the mods of the catalog that touch the same thing.

## Publish a version

Only if the user asks. The steps are in [publicar.md](../publicar.md#una-versión-del-launcher), in Spanish. The short version: raise the number, build both files, test **those same files**, and publish them with the tag `vX.Y.Z`.

Before building, write it in [status.md](./status.md#versions), and look at whether the numbers and the pictures of the READMEs are still true.

The notes are only in Spanish, start with `## Changelog X.Y.Z`, and are shown almost as they are in the update window: simple headings and lists, without tables, links with text or HTML, and up to 3000 characters.
