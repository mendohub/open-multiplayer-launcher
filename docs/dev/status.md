# Status and handover

Where the project is, how its owner works, and what is open. It is for whoever continues it without having seen the previous work. Update it with each published version.

Last update: **January 2, 2027**, version **0.3.0**.

## Start here

1. Read [`AGENTS.md`](../../AGENTS.md), then this page, then [README.md](./README.md), which says which file to open for each task.
2. Check that everything works before changing anything, from `native/`: `cargo test --target i686-pc-windows-msvc`. What has to be installed is in [testing.md](./testing.md).
3. `git status --short` and `git log -5`: the last commits tell what was done, and why.

Nothing else is needed: there are no secrets, accounts or services in the project. Tests and tools that were only in a computer are not needed either; the useful ones are in `docs/tools/`.

## How the owner works

- The owner writes in Spanish, and is answered in Spanish, short and technical. The code, its comments, the commits and these pages are in English.
- After each request, the owner runs `build.bat` and tries the launcher in real servers. Say what was tested and what was not, so they know what to try.
- **Commits, pushes and releases only when they ask.** Commits go to `master`, with a short title in English that says what changes ("Add themes to the settings"), and a body with the reason.
- The owner publishes the files of a release, from a draft: the `.exe` is too big for most tools. Prepare the files and the notes.
- Look over speed: text has to be sharp, without colors on its edges, even if it costs a few MB.
- What was already decided, and what was refused, is in [pitfalls.md](./pitfalls.md#why-things-are-this-way). Do not propose it again.
- The READMEs have to convince a player: what they gain first, real numbers, pictures, and the download easy to find. The technical part goes at the end, and nothing is exaggerated.
- The interface has three languages. The notes of the releases are only in Spanish.
- No personal data in anything public: no names, paths, or parts of the computer of anyone, also in the pictures and in the measurements.

## Repositories

| Repository | What it is |
|---|---|
| `mendohub/open-multiplayer-launcher` | This one. Public. Only the branch `master` |
| `mendohub/open-multiplayer-launcher-mods` | The catalog: each release is a version of a mod. `categories.json` has the categories, and `.github/workflows/packs.yml` keeps Essentials Pack up to date |
| `openmultiplayer/launcher` | The original. Only to look at: nothing is pulled from there by itself, and its tags are never pushed here |

The history of this repository starts on December 29, 2026. What was before (the original launcher in Tauri, and the way to Rust) is not in it. A clone of the owner can have other branches and remotes with it: never push them here.

## Versions

| Version | Date | What it brought |
|---|---|---|
| 0.1.0 | 2026-12-31 | The first one: servers, profiles, mods, gallery, diagnosis |
| 0.1.1 | 2026-12-31 | Windows 7 and 8 |
| 0.1.2 | 2027-01-01 | Themes, own mods, shortcuts to servers |
| 0.3.0 | 2027-01-02 | First person, field of view, pause menu with reconnect, screenshots without a pause, messages of SA-MP in the language of the launcher, 15 themes |

**There is no 0.2.0.** One was published and removed on December 31, when the numbers started again. A few people have it, and the launcher only offers higher numbers, so the next one had to be above it. The installer does not go back to a lower number either.

How to publish one: [publicar.md](../publicar.md#una-versión-del-launcher).

## What has been tested, and what has not

| | State |
|---|---|
| Windows 10 and 11, 64 bits | Used every day |
| Windows 7 SP1, 32 bits | The launcher and the installation of its components, in a virtual machine. **Starting the game was not tested** |
| Windows 7 of 64 bits, Windows 8 | Not tested |
| SA-MP 0.3.7 R1, R3-1 and R5 | The game starts, and joins a server, with everything of 0.3.0 turned on |
| SA-MP 0.3.DL | The game starts with everything turned on, and connects to a server. **The first person, the screenshots and the pause menu were not tried in a server of 0.3.DL** |
| The installer of 0.3.0 | Its content and its tables were compared with 0.1.2: only the version and the executable change. It was not installed, because the owner has 0.1.2 installed in the computer where it is made |
| The original protected `gta_sa.exe` | It cannot be changed in memory: the game starts without those functions, and the log says so |
| Wine | Not tested |

## Open questions

- **A crash with ModernCore.** Before 0.3.0 was finished, the game closed twice when entering a second server after reconnecting, with ModernCore and the new pause menu turned on. A pointer of the material of an object had the number -1000.0. Nothing that the launcher writes has that value, and it could not be repeated in a test. It stopped when the changes of the launcher started to be made before the game runs (`game::prepare`), so the order was the likely cause, but it was not proved. If it comes back, ask for the report of the plugin CrashInfo, and compare the address.
- **What is inside of "Options" and "Map"** of the pause menu is in the language of the game, not of the launcher.
- **The letters `ã` and `õ`** do not exist in the fonts of the game, so the Portuguese menu avoids them.
- **Updating `omp-client.dll`** means finding every place again: see [recipes.md](./recipes.md#update-omp-clientdll). The same with a new version of SA-MP.

## Left for later by the owner

- A warning about servers that use the security hole of SA-MP.
- A digital signature for the executable. It is paid, and without it Windows and some antivirus programs distrust it. The READMEs explain what to do.
