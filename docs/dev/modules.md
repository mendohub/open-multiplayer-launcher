# Rust modules

Every file of `native/src/`, by area. The comment at the top of each file says the same in one line. "Uses the window" means that the module adds methods to `Ui`, so that part runs in the UI thread.

## Start and state

| File | What it does | Start reading at |
|---|---|---|
| `main.rs` | `main()`, `State`, `Ui`, the server list, its models, the right-click menu, the tray, resizing | `main`, `impl State`, `impl Ui`, `connect_list` |
| `args.rs` | Command line, and its help | `Args::parse`, `USAGE` |
| `store.rs` | `omp-launcher.json`: what is saved and how. Imports the previous launcher | `Data`, `Store::load`, `Store::save` |
| `settings.rs` | The Settings window. Folder picker. Uses the window | `connect`, `pick_folder` |
| `links.rs` | `samp://` and `omp://` in the registry, and the pipe between two launchers | `listen`, `send_to_open_launcher`, `enable` |
| `logger.rs` | `omp-launcher.log`, without data of the user | `start`, `without_user` |
| `errors.rs` | `LauncherError` and `Result`, the error type of the project | `LauncherError` |
| `constants.rs` | Names shared by several modules | |
| `system.rs` | Which Windows it is | `is_before_windows_10` |

## Servers

| File | What it does | Start reading at |
|---|---|---|
| `net.rs` | Public lists, HTTPS connections, and the SA-MP queries by UDP | `fetch_servers`, `run`, `ask_info`, `agent` |
| `connection.rs` | Ping history of the selected server: average, jitter, loss and the chart | `History` |
| `favorites.rs` | Reading addresses written by the user, and the file to export favorites | `parse_address` |
| `filter.rs` | The filter of the list | `Filter::allows` |
| `text.rs` | Guesses the encoding of names that are not UTF-8 | `decode`, `repair` |
| `shortcut.rs` | Desktop shortcuts (`.lnk`) that enter a server | `create` |

## Starting the game and following it

| File | What it does | Start reading at |
|---|---|---|
| `join.rs` | The window to join, what is checked before, and what happens after. Uses the window | `open_join`, `launch`, `play_now`, `game_closed` |
| `game.rs` | Starts `gta_sa.exe` with its arguments. Detects a wrong one. Model cache of SA-MP | `launch`, `has_wrong_exe` |
| `inject.rs` | Creates the process suspended and loads DLLs in it. Reads and writes its memory, with `Patch`es where it is code | `start`, `inject`, `apply`, `apply_all`, `read_library`, `write_constant`, `leave`, `go` |
| `camera.rs` | The cameras of the game: first person, without the cinematic one, and the field of view. See [game.md](./game.md) | `patches`, `apply` |
| `client_texts.rs` | The messages that SA-MP and `omp-client.dll` write in the chat, and the texts of the pause menu, in the language of the launcher | `SAMP`, `SHARED`, `OMP`, `PAUSE_MENU`, `translate_samp`, `translate_omp`, `saved`, `pause_menu` |
| `screenshots.rs` | Saves the screenshots of SA-MP without stopping the game, and the two copies. See [game.md](./game.md#the-screenshots) | `VERSIONS`, `start`, `finish` |
| `pause_menu.rs` | The pause menu of the game with only what is used in SA-MP, and the option to reconnect. See [game.md](./game.md#the-pause-menu) | `apply`, `connect` |
| `omp_client.rs` | Makes a patched copy of `omp-client.dll`, only for the exact known build | `PATCHES`, `prepare`, `is_patched` |
| `running.rs` | Finds an open game, waits until it closes, and ends one that stayed without a window | `find`, `Running::wait` |
| `crash.rs` | Reads the error messages of the game and the event log of Windows | `Watch`, `reported` |
| `diagnosis.rs` | The Diagnosis tab, the message after a failure, and the report to copy. Uses the window | `Cause`, `Subject::check`, `explain_close` |

## Game folders

| File | What it does | Start reading at |
|---|---|---|
| `profiles.rs` | The Profiles tab, and installing SA-MP from it. Uses the window | `connect`, `Details`, `check` |
| `clone.rs` | Copies a game to another folder as a new profile. Uses the window | `connect` |
| `samp.rs` | The known versions of SA-MP: which one is installed, and installing another | `VERSIONS`, `INSTALLABLE`, `install` |
| `components.rs` | DirectX, Visual C++ and the graphics driver: what is missing, and installing it. Uses the window | `COMPONENTS`, `missing`, `run_installers` |
| `user_files.rs` | The folder of the game in Documents, and its `name=value` files | `dir`, `Config` |
| `samp_settings.rs` | The SA-MP tab of Settings (`sa-mp.cfg`). Uses the window | `SWITCHES`, `load` |
| `gallery.rs` | Screenshots and chats. Uses the window | `connect`, `keep_chat` |

## Mods

| File | What it does | Start reading at |
|---|---|---|
| `mods.rs` | The Mods tab: what is shown, and the threads that install. Uses the window | `connect`, `check_mods`, `choose_own_mod` |
| `catalog.rs` | The mods that can be installed, from the releases of the mods repository | `Info` (the fields of `mod.json`), `load` |
| `packages.rs` | Puts files in the game folder and takes them out, with a way back | `install`, `uninstall`, `disable`, `enable`, `safe_path` |
| `own_mods.rs` | A mod from a file of the user: where each of its files goes | `look`, `Layout`, `OwnMod::install` |
| `archives.rs` | Opens `.zip`, `.7z` and `.rar`, always giving a `.zip` | `open` |

## Downloads and updates

| File | What it does | Start reading at |
|---|---|---|
| `github.rs` | The repositories that are trusted, and reading their releases | `LAUNCHER`, `MODS`, `AUTHORS` |
| `files.rs` | `omp-launcher-files/`: downloads, and their checksums | `ClientFiles`, `obtain_release` |
| `updates.rs` | New versions of the launcher. Uses the window | `check`, `install_update`, `restart` |

## Window and look

| File | What it does | Start reading at |
|---|---|---|
| `texts.rs` | Every text, in Spanish, Portuguese and English | `load` |
| `icons.rs` | Scales the images with smoothing, which the renderer does not do | `load`, `cover` |
| `corners.rs` | Rounded corners in every Windows, or square ones for some themes | `round_by_system`, `cut` |
| `screen.rs` | Centers the window in the screen, before showing it | `center` |
| `tray.rs` | The icon next to the clock | `add`, `remove` |

## Functions worth knowing

Use these instead of writing them again:

| Need | Use |
|---|---|
| Go back to the UI thread | `crate::with_ui` |
| Tell something short to the user | `Ui::show_toast(Notice::Done, \|texts\| texts.x)` |
| Show an error inside the open window | `Ui::show_error(\|texts\| texts.x)` |
| Not do something while the game is open | `if self.blocked_by_game() { return; }` |
| Ask for a folder | `settings::pick_folder` |
| Read `HOST:PORT` from the user | `favorites::parse_address` |
| An HTTPS request | `net::agent(timeout)` |
| Download a file and check it | `files::obtain_release` (SHA-256), `ClientFiles` (MD5) |
| Checksum of a file | `files::sha256_of`, `files::matches` |
| Check a path that comes from an archive | `packages::safe_path` |
| Check a file name that comes from outside | `packages::is_safe_name` |
| Know if there is a game or SA-MP in a folder | `game::has_game`, `game::has_samp` |
| Open a folder or a file | `diagnosis::open` |
| Write the time or the size for the user | `texts::duration`, `profiles::format_size` |
| Save the settings | Change `state.store.data`, then `Ui::save_later()` once the borrow ends |
