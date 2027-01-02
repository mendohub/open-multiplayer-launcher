# Architecture

One process, one window, one `.exe`. There is no browser, no async runtime, no service, and nothing stays running after closing it.

```text
ui/*.slint          Layout, look and simple state. Compiled by build.rs into Rust.
   |  callbacks          ^  properties and models
   v                     |
src/main.rs         State (data) + Ui (handles) + the event loop. UI thread only.
   |  std::thread::spawn ^  with_ui(...)
   v                     |
other src/*.rs      Network, disk, processes and Windows. In their own threads.
```

## The three pieces in `src/main.rs`

- **`MainWindow`**: generated from `ui/main.slint`. Rust reads and writes its properties with `get_x` and `set_x`, and listens to its callbacks with `on_x`.
- **`State`**: the data of the launcher. Servers, lists, what is selected, the saved settings (`store`) and the mods (`mods`). It is in an `Rc<RefCell<State>>`.
- **`Ui`**: the weak handle of the window, the shared `State`, the models of the lists, the timers, and the channel to the network thread. Most of the logic is in `impl Ui` blocks, which several modules add to.

Servers live in `State.servers`, where **nothing is ever removed**. Every other list (`listed`, `favorites`, `recent`, `rows`) holds indexes into it.

`ServerModel` builds the rows on demand, only the visible ones, so 1600 servers cost nothing.

## Threads

| Thread | What it does |
|---|---|
| UI (main) | The Slint event loop. Every property, `State` and `Ui` are only used here |
| Queries | `net::run`: one UDP socket for every server. It receives `net::Command` through a channel |
| Pipe | `links::listen`: what other launchers send to this one |
| Short ones | One per task: download, install, open a file picker, wait for the game... |

Rules:

1. Nothing that can take time runs in the UI thread: network, disk work of more than a small file, processes, and **file pickers** (`rfd` blocks).
2. A thread gets owned copies of what it needs, never `State` or the window.
3. It comes back with `with_ui(move |ui| ...)`, which runs the closure in the UI thread.
4. Never keep `state.borrow()` or `borrow_mut()` while calling another method of `Ui`, or setting a property with a handler: it can borrow again, and the launcher closes. Take what is needed inside a block `{ }`, and call after it.

The pattern, as in `Ui::create_shortcut`:

```rust
fn do_something(&self) {
    let what_it_needs = {
        let state = self.state.borrow();
        state.store.dir.clone()
    }; // The borrow ends here.
    std::thread::spawn(move || {
        let result = slow_work(&what_it_needs);
        with_ui(move |ui| match result {
            Ok(_) => ui.show_toast(Notice::Done, |texts| texts.done_something),
            Err(error) => {
                log::warn!("Could not do it: {error}");
                ui.show_toast(Notice::Warning, |texts| texts.error_something);
            }
        });
    });
}
```

## What happens when it opens

`main()` in `src/main.rs`, in this order:

1. `Args::parse`. Some arguments do one thing and leave without a window: `--help`, `--uninstall`, `--install-components`, and the complete data of a server (`join::launch_direct`), which stays until the game closes because the screenshots are saved from there.
2. `links::send_to_open_launcher`. If there is a launcher open, it gets the link or the server, and this one leaves.
3. `prepare_files`: adopts files with older names, and starts the log.
4. `Store::load`: reads `omp-launcher.json`, or imports the data of the previous launcher the first time.
5. Creates the window, `State` and `Ui`. Each module connects its callbacks in its own `connect(&window, &ui)`.
6. `go_online`: the public list, and looking for new versions. Not with `--play`, until the window is shown.
7. Starts the queries and pipe threads, and runs the event loop.
8. When it ends, it saves.

## Flow: the list and the pings

1. `load_list` (thread) → `net::fetch_servers` asks `api.open.mp` and SAMonitor at the same time. One is enough.
2. `net::without_repeated` joins the servers that are listed with several addresses.
3. `Ui::refresh_rows` applies tab, search, filter and order to `State.rows`.
4. The interface tells which rows are visible (`visible-changed`) → `Ui::send_visible` → `Command::Visible`. **Only the visible servers and the selected one are asked.**
5. The replies arrive in batches to `Ui::apply`.
6. A minimized window sends `Command::Pause(true)`: no queries at all.
7. The totals at the bottom are of the whole list, whatever the filters show (`Ui::refresh_totals`). The themes of the client of SA-MP show the ones of the filtered list instead, as that program did. Since only the servers on screen are asked, `Ui::refresh_counts` downloads the lists again every 10 minutes, and only takes the players of the rest. Not while the window is minimized.

## Flow: joining a server

1. `Ui::open_join` fills `JoinWindow` with the server, its profile and nickname. It tells in advance what is wrong with the game (`problem` in `src/join.rs`).
2. `Ui::launch` checks nickname, game and SA-MP, and starts a thread.
3. `game::launch` in that thread:
   - gets `omp-client.dll` (`ClientFiles::omp_client`) and makes its patched copy, with its messages translated (`omp_client::prepare`);
   - starts the game suspended and loads `samp.dll` in it (`inject::start`);
   - makes its changes in the memory of the game **before it runs** (`game::prepare`), each one only if the user has it on:
     - skips the loading screen (`inject::apply`), and changes the cameras (`camera::apply`);
     - translates the messages of `samp.dll` (`client_texts::translate_samp`), before the plugin, which looks for some of them;
     - makes the game leave its screenshots to the launcher (`screenshots::start`);
     - changes the pause menu (`pause_menu::apply`), before the plugin, which copies it, and before the mods, which move it;
   - lets the game run. If its executable unpacks itself, nothing could be changed yet, and `game::prepare` is tried once more;
   - loads `omp-client.dll` once the game is ready (`inject::inject`), and makes the option to reconnect call it (`pause_menu::connect`).

   A change that cannot be made is written in the log, and the game starts without it. It never stops the game from opening.
4. `Ui::launched`: the window minimizes to the tray, and the server goes to recent. On error, the window tells what happened and offers the action that solves it (`JoinAction`).
5. The same thread waits in `Running::wait` until the game closes. It also closes a game that stayed in memory without a window.
6. `Ui::game_closed`: adds the time played, keeps the chat (`keep_chat`), brings the window back and explains a failure (`explain_close`).

A game opened by something else, or by this launcher before closing it, is found with `running::find` in `Ui::watch_open_game`.

## Flow: a shortcut to a server

1. The menu calls `Ui::create_shortcut` → `shortcut::create`. The `.lnk` only has `--play HOST:PORT`: never the nickname or the password.
2. Opening it runs the launcher with `--play`. If another one is open, it gets the order through the pipe (`Ui::open_message`).
3. If not, `Ui.hidden` is true: the window exists but is not shown.
4. `Ui::play_now` asks the server whether it has a password (`net::ask_info`), and joins as if the user had pressed Connect.
5. If something is missing (nickname, password, game), `show_if_away` shows the window with the reason.
6. A launcher that was never shown closes with the game. Opening the launcher meanwhile shows it, and then it stays.

## Flow: mods

`src/mods.rs` is the tab, `src/catalog.rs` what is offered, and `src/packages.rs` the only one that touches the game folder.

1. `catalog::load` reads the releases of the mods repository (`github::MODS`) and each `mod.json`. The last list is kept for when there is no connection.
2. `Ui::check_mods` looks at the game of the active profile: what is installed, and which SA-MP it has.
3. The user confirms in `ModActionWindow`, which says in which profile it will be done.
4. The package is downloaded and its SHA-256 checked. Then `packages::install` does it as one operation:
   - extracts everything to `omp-launcher-mods.tmp/` in the game folder, checking every path (`safe_path`);
   - writes the manifest first;
   - moves the files of the user that it replaces to `omp-launcher-backup/`, and the new ones to their place;
   - if something fails, every move is undone.
5. `packages::uninstall` brings back what was there. `disable` and `enable` move the files of the mod to `omp-launcher-disabled/` and back.

**Own mods** (`src/own_mods.rs`) use the same `packages::install`:

1. `Ui::choose_own_mod` opens the file picker, and `look_at_own_mod` looks at the file in a thread.
2. `archives::open` turns a `.7z` or `.rar` into a temporary `.zip`, `omp-launcher-files/mods/own.zip`. It is deleted when `Archive` is dropped. The content decides the format, not the extension.
3. `own_mods::look` decides where each file goes (`Layout`): it leaves out wrapping folders, sends loose scripts to `cleo/` or `moonloader/`, and only-models mods to `modloader/<name>/`. It refuses the ones with `gta_sa.exe` or `samp.dll`.
4. `OwnModWindow` shows what will be copied, replaced, and what is missing (CLEO, Mod Loader...).
5. `OwnMod::install` installs it with the identifier `own_<name>`. The same name is the same mod, so it is how they are updated.

## Flow: updating the launcher

`updates::check` reads the last release of `github::LAUNCHER`. If its number is higher, the user can install it from `UpdateWindow`, or it is installed by itself if `auto_update_launcher` is on. The `.exe` in use is renamed to `.old` and the new one takes its place. `updates::remove_old` deletes it the next time.

## Files that change together

| If you change... | Also change... |
|---|---|
| The `Texts` struct in `ui/common.slint` | The three languages in `src/texts.rs` |
| A property or callback of a window in `ui/` | Its use in `ui/main.slint`, and `set_` / `on_` in Rust |
| The numbers of the tabs in `ui/main.slint` | `TAB_*` and `TAB_NAMES` in `src/main.rs` |
| The tabs of the settings in `ui/dialogs.slint` | `SETTINGS_DIAGNOSIS` in `src/main.rs` |
| The version in `Cargo.toml` | `Cargo.lock` (`cargo check` does it) |
| The MD5 of `omp-client.dll` in `src/files.rs` | The offsets and the MD5 in `src/omp_client.rs`, its texts in `src/client_texts.rs`, and `OMP_RECONNECT` in `src/pause_menu.rs` |
| `README.md` | `README.en.md`, with the same content |
| How something looks | The pictures in `docs/images/`, in both languages: [testing.md](./testing.md#pictures-of-the-readmes) |
| The version that is published | [status.md](./status.md) |
| The command line in `src/args.rs` | `USAGE`, both READMEs, and [data.md](./data.md) |
