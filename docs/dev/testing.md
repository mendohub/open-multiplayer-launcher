# Building and testing

Everything runs from `native/`, in Windows. What is needed: [rustup](https://rustup.rs) and the C++ tools of Visual Studio. `rust-toolchain.toml` installs the rest.

## Commands

| Command | For |
|---|---|
| `cargo check --target i686-pc-windows-msvc` | The fastest check, of Rust and of the interface |
| `cargo test --target i686-pc-windows-msvc` | Every normal test. It also checks these documents |
| `cargo test --target i686-pc-windows-msvc NAME` | Only the ones with that name |
| `cargo run --target i686-pc-windows-msvc` | Builds it and opens it |
| `cargo fmt` | Formats the code |
| `..\build.bat` | Release build, in `portable\omp-launcher.exe`. The owner runs it |
| `..\build_installer.bat` | Release build and the `.msi`, in `dist\`. It does not touch `portable\` |

Always with the 32-bit target: SA-MP is 32-bit, and so is the launcher. The release build takes several minutes, so it is not for checking a change. With `CI=1`, the `.bat` files do not wait for a key.

There are two targets:

| Target | For |
|---|---|
| `i686-pc-windows-msvc` | Development and tests |
| `i686-win7-windows-msvc` | What is distributed. It builds the standard library of Rust, which needs `RUSTC_BOOTSTRAP=1` and `-Z build-std`. Use the `.bat` files |

## Tests

They are at the end of each module, in `mod tests`, next to the private functions that they use. `tests/docs.rs` checks that this documentation matches the code, and `tests/archives/` has small files for `archives.rs`.

What they need to know:

- Each test makes its own folder in the temporary one, and deletes it.
- They do not use the internet, nor the real game, nor the documents of the user.
- A change in the logic needs a test that fails without it.

### The ones that are ignored

They use the internet or this computer. Run the one of what was changed: `cargo test --target i686-pc-windows-msvc -- --ignored NAME`.

| Name | When | Needs |
|---|---|---|
| `connects_in_every_windows` | `net.rs`, TLS | Internet |
| `downloads_the_plugin` | `files.rs` | Internet |
| `downloads_from_a_real_release` | `github.rs` | Internet |
| `downloads_every_installer` | `COMPONENTS` in `components.rs` | Internet, many MB |
| `installs_and_replaces_every_version` | `samp.rs`, `.7z` | Internet, many MB |
| `checks_real_games` | `game.rs` | `GTA_EXES`: game folders separated by `;`. With `GTA_WRONG`, the ones that must be refused |
| `knows_the_code_of_the_game` | `camera.rs` | `GTA_SA_EXE`: an unpacked 1.0 US `gta_sa.exe` |
| `knows_the_commands_of_samp` | `camera.rs` | `SAMP_DLLS`: a folder with a folder for each version, each with its `samp.dll`, as `omp-launcher-files/samp` |
| `fits_in_every_client` | `client_texts.rs` | `SAMP_DLLS`, as above, and `OMP_CLIENT`: the original `omp-client.dll` |
| `knows_every_samp` | `screenshots.rs` | `SAMP_DLLS`, as above |
| `knows_the_menu_of_the_game` | `pause_menu.rs` | `GTA_SA_EXE` and `OMP_CLIENT`, as above |
| `opens_the_game_with_the_cameras` | `camera.rs` | `GTA_SA_EXE`, of a copy of the game. It opens it. See [game.md](./game.md#trying-it) |
| `finds_real_events` | `crash.rs` | `FAILED_PROGRAM`: name of a program that failed in this computer |

`real_list`, in `text.rs`, prints how the names of a list in `SERVERS` change.

## Trying it in the real window

Tests do not see the interface. To try a change **without touching the data of the user**:

1. `cargo build --target i686-pc-windows-msvc`.
2. Copy `target/i686-pc-windows-msvc/debug/omp-launcher.exe` to a new folder, outside the project, with a file `omp-launcher.json` that only has `{}`. It saves everything next to it. Without that file it imports the settings of the previous launcher, **which can lead to a real game of the user**.
3. Open it with `--new-instance`. Without it, if the user has their launcher open, it shows that one and closes.
4. For anything that reads or writes in Documents, set `OMP_LAUNCHER_TEST_DOCUMENTS` to another folder.
5. Close only the process that was opened for the test.

Never, in a test:

- use `portable/`: it has the real settings of the owner;
- change a real copy of the game: make a folder with a copy, or a false `gta_sa.exe`;
- close the launcher or the game of the user;
- leave links, shortcuts or registry keys behind.

`omp-launcher.log`, next to the executable, has what happened, including every message that the user saw (`Told the user`).

### Testing mods and updates without publishing

Build with `OMP_LAUNCHER_TEST_SERVER=http://127.0.0.1:8765`, and serve there the same paths as `api.github.com` and `github.com`. See `github.rs`. Build again without the variable when finished.

## Pictures of the READMEs

`docs/tools/launcher.py` opens a copy of the launcher in a new folder, clicks where it is told and saves the window, also if something is over it. Its first lines explain how to use it. They are made a bit larger (`--scale`, 1.25 by default), so they look sharp; the window has to fit in the screen, or part of it is left black:

```powershell
python docs/tools/launcher.py shot native/target/i686-pc-windows-msvc/debug/omp-launcher.exe servers.png w12 --theme classic
```

- They are in `docs/images/es` and `docs/images/en`, with the same names, and both READMEs use all of them.
- The name of the player is always `Carl_Johnson`. The profiles need `--settings`, with folders that do not have the name of anyone: `subst G: FOLDER` gives a clean path.
- The covers of the mods come from the internet: wait a few seconds (`w16`), or give the ones already downloaded with `--files`, because GitHub only answers 60 questions an hour. The gallery needs the same wait in the debug build.
- The ones of the themes are the window just opened, at `--scale 1`. The ones of a dialog are cut by its border.
- There are no pictures of the first person: the owner does not want them. The one of the pause menu is from the game in a window.
- Look at each one before publishing it. Nothing of the computer can be in it: no taskbar, folders, or names of its parts.

## Measurements of the READMEs

```powershell
python docs/tools/launcher.py measure native/target/i686-win7-windows-msvc/release/omp-launcher.exe
```

It gives the memory (private working set, the one that the Task Manager shows) and the processor, with the list open and minimized. Always with the release build, with nothing else working in the computer, and three times. The original launcher was measured in the same way in December 2026, adding all of its processes, also the ones of WebView2. It is only compared with its last version: if there is a new one, measure it again.

The processor changes a lot from one time to another, because Windows counts it in steps of 15 ms: for 0.3.0 it was between 0.2 % and 0.5 %, and the average is published. To know if a version uses more than another, compare cycles (`QueryProcessCycleTime`) of several copies open at the same time: 0.1.2 and 0.3.0 use the same.

With new numbers, draw the chart again, and change the tables and the text under the chart in both READMEs:

```powershell
python docs/tools/chart.py 8.6 5.8
```

The READMEs give the numbers and how they were taken, **never the parts of the computer**: the owner asked for it.

## Windows 7

The launcher is made to work since Windows 7, also the 32-bit one. Opening it, and installing its components, was tested in a virtual machine with Windows 7 SP1 of 32 bits. Starting the game there was not.

What breaks it is a function that Windows 7 does not have: then Windows does not even open the program. Look at what the **release** executable asks for:

```powershell
dumpbin /imports native\target\i686-win7-windows-msvc\release\omp-launcher.exe
```

`dumpbin` is in the "x86 Native Tools Command Prompt" of Visual Studio. There must be no `combase.dll` nor `api-ms-win-core-*`, and no functions from after Windows 7 such as `ProcessPrng`, `WaitOnAddress`, `GetDpiForWindow` or `GetSystemTimePreciseAsFileTime`.

## GitHub

`.github/workflows/build.yml` runs the tests and the release build with each push to `master`, unless only `.md` files of the root or `docs/` change. It does not publish anything.
