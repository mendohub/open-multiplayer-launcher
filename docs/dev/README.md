# Developer documentation

Everything needed to understand and change the launcher. It is written for people and for AI agents of any size: each page can be read on its own, and every path, function and command in it exists in the code.

**The rules are in [`AGENTS.md`](../../AGENTS.md). Read it first: it wins over anything written here.**

**Continuing the project for the first time? Read [status.md](./status.md) too:** where it is, how its owner works, what has not been tested, and what is open.

## What this project is

A Windows launcher for SA-MP and open.mp, the multiplayer mods of GTA San Andreas. It is one portable 32-bit `.exe`, written in Rust, with its interface in Slint. It shows the public server list, and starts the game connected to the chosen server. It also manages several copies of the game (profiles), installs SA-MP and mods in them, and finds out why the game failed.

It is a fork of the open.mp launcher, keeps its name and logos, and is not official.

## Which page to read

| I want to... | Read |
|---|---|
| Know the state of the project, its versions and what is open | [status.md](./status.md) |
| Know which file to open for a task | [The table below](#where-is-each-thing) |
| Make a typical change, step by step | [recipes.md](./recipes.md) |
| Understand how the parts work together | [architecture.md](./architecture.md) |
| Know what a Rust file does and what it offers | [modules.md](./modules.md) |
| Change how something looks | [interface.md](./interface.md) |
| Know what is saved, where, and in which format | [data.md](./data.md) |
| Change something inside the game, or know how it works | [game.md](./game.md) |
| Build, test, or try it in the real window | [testing.md](./testing.md) |
| Avoid mistakes that were already made, or know why something is the way it is | [pitfalls.md](./pitfalls.md) |
| Publish a version or a mod (in Spanish) | [publicar.md](../publicar.md) |

## How to work on a change

1. Find the task in the table below, and open only those files.
2. If there is a [recipe](./recipes.md) for it, follow it in order.
3. Make the smallest change that does it. Copy the style of the code around it.
4. From `native/`, run `cargo check --target i686-pc-windows-msvc`. It also checks the interface.
5. Run `cargo test --target i686-pc-windows-msvc`. If it changed something that can be seen, [look at it in the real window](./testing.md#trying-it-in-the-real-window).
6. Update these pages and both READMEs if what they say changed.
7. Tell what was done, what was tested, and what was not. Do not commit or push unless the user asks.

## Where is each thing

Paths are from `native/`.

| To change... | Logic | Interface |
|---|---|---|
| Any text that the user reads | `src/texts.rs` | `Texts` in `ui/common.slint` |
| Colors, sizes, buttons, fields | | `Theme` and components in `ui/common.slint` |
| Themes | `apply_theme` in `src/main.rs` | `Theme.all` in `ui/common.slint`, `ThemeCard` in `ui/dialogs.slint` |
| The server list: rows, tabs, search, order | `src/main.rs` | `Row` and `MainWindow` in `ui/main.slint` |
| Where the list comes from, pings, queries | `src/net.rs` | |
| Strange characters in the names of servers | `src/text.rs` | |
| The filter | `src/filter.rs` | `FilterWindow` in `ui/dialogs.slint` |
| Ping chart, average and jitter | `src/connection.rs`, `refresh_chart` in `src/main.rs` | `ConnectionPanel` in `ui/main.slint` |
| Favorites and addresses written by hand | `src/favorites.rs`, `add_address` in `src/main.rs` | `AddWindow` in `ui/dialogs.slint` |
| The right-click menu of a server | `connect_list` in `src/main.rs` | `MenuItem` in `ui/main.slint` |
| Desktop shortcuts to a server | `src/shortcut.rs`, `play_now` in `src/join.rs` | |
| The window to join a server | `src/join.rs` | `JoinWindow` in `ui/dialogs.slint` |
| How the game is started | `src/game.rs`, then `src/inject.rs` | |
| The changes made to `omp-client.dll` | `src/omp_client.rs` | |
| Skipping the loading screen | `src/game.rs`, `src/omp_client.rs` | |
| The messages that the client writes in the chat | `src/client_texts.rs` | |
| What F8 does in the game, and its copies | `src/screenshots.rs`, [game.md](./game.md#the-screenshots) | `SettingsWindow` in `ui/dialogs.slint` |
| The pause menu of the game, and reconnecting | `src/pause_menu.rs`, [game.md](./game.md#the-pause-menu) | `SettingsWindow` in `ui/dialogs.slint` |
| The cameras of the game: first person, cinematic, field of view | `src/camera.rs`, [game.md](./game.md) | `SettingsWindow` in `ui/dialogs.slint` |
| Knowing that the game is open or closed | `src/running.rs` | |
| Why the game failed, and the report | `src/crash.rs`, `src/diagnosis.rs` | `CrashWindow` and Diagnosis in `ui/dialogs.slint` |
| Profiles | `src/profiles.rs` | `ui/profiles.slint` |
| Cloning a profile | `src/clone.rs` | `CloneWindow` in `ui/profiles.slint` |
| Installing SA-MP, and its versions | `src/samp.rs` | `InstallWindow` in `ui/profiles.slint` |
| DirectX, Visual C++ and the graphics driver | `src/components.rs` | `ComponentsWindow` in `ui/profiles.slint` |
| The Mods tab | `src/mods.rs` | `ui/mods.slint` |
| What the catalog has (`mod.json`) | `src/catalog.rs` | |
| Mods from a file of the user | `src/own_mods.rs`, `src/archives.rs` | `OwnModWindow` in `ui/mods.slint` |
| Putting and taking out the files of a mod | `src/packages.rs` | |
| Repositories that are trusted | `src/github.rs` | |
| Updating the launcher | `src/updates.rs` | `UpdateWindow` in `ui/dialogs.slint` |
| Downloads and their checksums | `src/files.rs` | |
| The Settings window | `src/settings.rs` | `SettingsWindow` in `ui/dialogs.slint` |
| The settings of SA-MP (`sa-mp.cfg`) | `src/samp_settings.rs`, `src/user_files.rs` | `SettingsWindow` in `ui/dialogs.slint` |
| Discord status of the game (`omp.cfg`) | `src/user_files.rs` | |
| Screenshots and chats | `src/gallery.rs` | `ui/gallery.slint` |
| What is saved in `omp-launcher.json` | `src/store.rs` | |
| The command line | `src/args.rs` | |
| `samp://` links, and having a single launcher open | `src/links.rs` | |
| The icon next to the clock | `src/tray.rs`, `hide_in_tray` in `src/main.rs` | |
| The log | `src/logger.rs` | |
| The window: corners and position | `src/corners.rs`, `src/screen.rs` | |
| The icon of the program | `icon.ico`, `build.rs` | `ui/window-icon.png` |
| The installer (from the root) | `installer/launcher.wxs`, `installer/build.ps1` | `installer/lang/` |
| What GitHub builds (from the root) | `.github/workflows/build.yml` | |
| The pictures, the measurements and the chart of the READMEs (from the root) | `docs/tools/launcher.py`, `docs/tools/chart.py` | |

## Words with a precise meaning here

| Word | Meaning |
|---|---|
| The game | GTA San Andreas, `gta_sa.exe` |
| SA-MP | The original multiplayer client, `samp.dll` |
| open.mp, omp | Its open successor. `omp-client.dll` is a plugin loaded next to `samp.dll`, not instead of it |
| Profile | A name and the folder of a copy of the game. Nothing else |
| Component | Something that Windows needs: DirectX, Visual C++ or the graphics driver |
| Catalog | The mods published in the releases of the mods repository |
| Own mod | One that the user installs from a `.zip`, `.7z` or `.rar`. Its identifier starts with `own_` |
| Package | The `.zip` of a mod |
| Manifest | `omp-launcher-mods.json`, the list of installed mods of a game folder |
| Keep | Files of a mod that are settings: they are not replaced once they are there |
| The list / listed | The public server list, as opposed to favorites and recent |
| Previous launcher | The official open.mp one (Tauri), whose settings are imported the first time |
