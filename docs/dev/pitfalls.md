# Pitfalls and decisions

What already went wrong, and what was already decided. Read the part of what you are going to change.

## Mistakes that are easy to make

| What happens | Why | What to do |
|---|---|---|
| It closes with `already borrowed` | `State` was borrowed while calling something that borrows it again. Setting a property can run a handler | Take what is needed in a block `{ }`, and call outside |
| The window freezes | Something slow in the UI thread, often a file picker | `std::thread::spawn` and `with_ui` |
| A button of a dialog does nothing | Its callback is not connected in `main.slint` | See [interface.md](./interface.md#names-between-slint-and-rust) |
| A property does not reach the window | The same, with the property | The same |
| `cannot find type` of a struct of Slint in Rust | It is not in `export { ... }` of `main.slint` | Add it |
| An icon looks broken or blurry | Its size is not in whole pixels, or its `viewBox` is not square | `Icon`, and a square SVG |
| A text is cut, or makes the window grow | Only seen in one language | Look at the three. `wrap: word-wrap` with `min-width: 0` |
| It does not open in Windows 7 | A new function or dependency | [testing.md](./testing.md#windows-7) |
| It opens, but it is the one of the user | Only one launcher is open at a time | `--new-instance` |
| The launcher closes with a strange file | A panic. In the release build there is no way to recover (`panic = "abort"`) | No `unwrap` with data from outside |
| `rg` does not find a name | It has hyphens in Slint and underscores in Rust | Search for both |
| A change in the game works only some of the times | It was made with the game already running, at the same time as the mods make theirs | Make it in `game::prepare` |
| The game starts black with the loading screen skipped | It was paused by its main menu, which opened before SA-MP started the game | `WAIT_FOR_SAMP`. See [game.md](./game.md#the-loading-screen) |
| A change in the game closes it for some people | Another mod changes the same place, or the version is another | Original bytes in every `Patch`, all or nothing with `inject::apply_all`, and ask for the report of CrashInfo |
| The same file is replaced by two mods | They share it | `packages.rs` already counts who uses each file. Do not delete by hand |

## Security

Everything from outside is untrusted: the lists, the answers of servers, links, the pipe, archives, `mod.json`, and the files in the game folder.

- **Paths from an archive** go through `packages::safe_path`. It refuses `..`, drives, and reserved names of Windows.
- **Links inside archives** are left out: they could write outside the folder.
- **Sizes and counts** have a limit: a few KB can be unpacked into GB.
- **Passwords of servers** are saved with their favorite or recent server, and nowhere else. Not in the log, the report, the pipe or a shortcut.
- **Commands**: `Command` with separate arguments, never a text made by joining.
- **Downloads** are checked before they take the place of anything.
- **The log** leaves out the name of the user (`logger::without_user`), because people share it.
- **No GitHub token**, neither in the launcher nor read from the computer.

## Why things are this way

| Decision | Reason |
|---|---|
| Rust and Slint instead of Tauri and React | One process without a webview, portable, and much less memory |
| **Stay with Slint** | GPUI was tried in January 2027: it needs Windows 10, and uses more memory. Already decided: do not propose it again |
| Software renderer | Less memory, and no problems with the graphics driver. So images are scaled in `icons.rs` |
| Gray text, without ClearType | The owner saw the colored edges as a failure |
| 32 bits | It has to load a 32-bit DLL in a 32-bit game |
| Windows 7 | The owner asked for it, for old computers. That is the reason for the `win7` target, the patched `windows-link`, and the own TLS of `net.rs` |
| `panic = "abort"` | Smaller executable |
| `opt-level = "s"`, `lto` | Smaller executable |
| Only the visible servers are asked | 1600 servers every few seconds would use network and processor for nothing |
| UDP in one thread, without async | It is enough, and there is no runtime to carry |
| A copy of `omp-client.dll` is patched, not the original | The original is checked by MD5, and can be used if the patch fails |
| The game is created suspended | `samp.dll` has to be loaded before the game starts, as SA-MP does |
| The manifest is in the game folder | It goes with the game when it is moved or cloned |
| Only repositories written in the code | Whoever changes a `mod.json` cannot make the launcher download from another place |
| Updates are optional, and off by default | The owner does not want anything to change by itself |
| Mods of the user are not checked | There is nothing to compare them with. The launcher warns, and never lets them replace `gta_sa.exe` or `samp.dll` |
| `sevenz-rust2` and `rars` | `sevenz-rust`, the previous one, only read LZMA, and closed the launcher with some damaged files. These were tried with 110 real archives and thousands of damaged ones |
| `.7z` and `.rar` become a `.zip` | So there is a single way to install, already tested |
| ModernCore comes from its author | The owner does not want to host nor change it. Here there is only its card |
| The version of SA-MP is found by MD5 | The name and the date of a file tell nothing |
| ModernCore is not copied nor changed, and the launcher has no DirectX 11 of its own | It had one, and the owner preferred the original, with all the credit for its author |
| The pause menu is on by default, and the rest of what changes the game is off | The owner asked for the first. The rest changes how the game feels, so each one decides |
| The screenshots are saved by the launcher, not by the game | The game was frozen while SA-MP made the `.png` |
| The themes are only colors and a `Look` | So a new one is a few lines, and everything follows it |
| There is no launcher over the game (F9) | The owner had it removed |
| There is no warning about servers that use the security hole of SA-MP | The owner left it for later |

## Project rules that are easy to forget

- The name, the logos and the icons of open.mp stay: its `LICENSE` only allows distributing modified versions with them. And it can never be said that this is the official one.
- The `#MadeWithSlint` badge stays in both READMEs: the license of Slint asks for it.
- `README.md` is in Spanish and `README.en.md` in English, with the same content.
- Commits, pushes and releases: only when the user asks.
- The repository is public. No personal data, paths of the computer of anyone, or keys.
