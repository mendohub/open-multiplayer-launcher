# Data, files and formats

These formats are contracts: users already have these files. **A field can be added, but not renamed or removed**, unless the user asks for it.

## Next to the launcher

If its folder cannot be written, `%LOCALAPPDATA%\mp.open.launcher` is used (`store::data_dir`).

| File | What it is | Module |
|---|---|---|
| `omp-launcher.json` | Everything that is saved | `store.rs` |
| `omp-launcher.damaged.json` | One that could not be read. A new one is started | `store.rs` |
| `omp-launcher.log`, `omp-launcher.old.log` | The log, and the previous one. Up to 512 KB | `logger.rs` |
| `omp-launcher-files/omp/` | `omp-client.dll`, and its copy in `patched/` | `files.rs`, `omp_client.rs` |
| `omp-launcher-files/samp/` | The versions of SA-MP | `files.rs` |
| `omp-launcher-files/components/` | Installers of DirectX and Visual C++ | `files.rs` |
| `omp-launcher-files/mods/` | `catalog.json`, `categories.json`, and information and covers by SHA-256. `own.zip` while an own mod is open | `catalog.rs`, `archives.rs` |
| `omp-launcher-chats/` | Saved chats | `gallery.rs` |
| `omp-launcher.exe.old` | The previous version, until the next start | `updates.rs` |

`omp-launcher-files/` can be deleted at any time: it is downloaded again.

### `omp-launcher.json`

`Data` in `store.rs`. Every field has a default, so an older or incomplete file works.

| Key | Type | What it is |
|---|---|---|
| `nickName` | text | |
| `gtasaPath` | text | Folder of the game of the active profile |
| `profiles` | list of `name`, `gameDir` | |
| `customGameExe` | text | Name of the executable, if it is not `gta_sa.exe` |
| `language` | `es`, `pt`, `en` or empty | Empty: the one of Windows |
| `theme` | text | `code` of one of `Theme.all`, in `ui/common.slint`. Empty or unknown: the first one |
| `hideSideLists` | bool | Side panel of players and rules |
| `openLinks` | bool | The user enabled `samp://` links |
| `skipLoadingScreen` | bool | |
| `firstPerson` | bool | |
| `skipCinematicCamera` | bool | |
| `fieldOfView` | number or null | From 20 to 120. Null is off: the one of the game, and without the command `/fov` |
| `extraScreenshots` | bool | Three files for each F8: also `-chat.png` and `-clean.png` |
| `originalPauseMenu` | bool | The user turned off the pause menu for SA-MP, which is on by default |
| `autoUpdateLauncher`, `autoUpdateMods` | bool | Off by default |
| `acceptedModsNotice` | bool | The notice before the first mod was accepted |
| `recentNicknames` | list of text | |
| `favorites`, `recentlyJoined` | list of `ip`, `port`, `hostname`, `gameMode`, `language`, `password`, `usingOmp` | `password` is the one that the user wrote to enter, as plain text. Empty if there is none |
| `perServerSettings` | list of `ipPort`, `nickname`, `gameDir`, `playedSeconds` | What is different in a server |
| `session` | `ipPort`, `gameDir`, `started` | The game that is open, to count its time even if the launcher is closed |
| `saveChats` | bool | |

It is written to `omp-launcher.json.new` and then renamed, so it is never left incomplete.

The passwords of favorites and recent servers are in it, and in the file that exports the favorites. The READMEs say so. They must not appear anywhere else: the log, the report of the diagnosis, the pipe, a shortcut, or an error.

The launcher was called `samp-launcher` and `samp-evolved` before: `store::adopt_previous_names` renames those files.

## In the folder of the game

| File | What it is | Module |
|---|---|---|
| `omp-launcher-mods.json` | The manifest: installed mods, and the path, size and SHA-256 of each file | `packages.rs` |
| `omp-launcher-backup/` | Files of the user that a mod replaced | `packages.rs` |
| `omp-launcher-disabled/<id>/` | Files of the disabled mods | `packages.rs` |
| `omp-launcher-mods.tmp/` | Only while installing | `packages.rs` |
| `samp.dll.old`, `.old2`... | An unknown or modified SA-MP that was replaced | `samp.rs` |

They are in the game folder so they go with it if it is moved or cloned. Mods cannot touch any of them, nor `gta_sa.exe` or `samp.dll` (`PROTECTED`).

## In Documents

`Documents\GTA San Andreas User Files`, which belongs to the user:

| File | Use |
|---|---|
| `SAMP\sa-mp.cfg` | SA-MP tab of Settings. Lines that are not understood stay as they are |
| `omp.cfg` | Discord status: `OMP_DIS` in the `game` section |
| `SAMP\screens\`, `SAMP\chatlog.txt`, `SAMP\chatlog\` | Screenshots and chats. Deleting goes to the recycle bin |

## Registry

Always `HKEY_CURRENT_USER`, without administrator permissions:

| Key | When |
|---|---|
| `Software\SAMP`, value `model_cache` | When starting the game, because SA-MP needs it, or if the user changes it |
| `Software\Classes\samp`, `Software\Classes\omp` | Only if the user enables the links |
| `Software\omp-launcher` | Only the `.msi` writes it |

## Command line

| Arguments | What it does |
|---|---|
| `samp://HOST:PORT`, `omp://HOST:PORT` | Opens the launcher with that server |
| `--play HOST:PORT` | Enters with what is saved for it. The window is only shown if something is missing |
| `--host`, `--port`, `--name`, `--gamepath`, and optionally `--password`, `--no-omp` | Starts the game without the launcher |
| `--help` | Shows the help |
| `--new-instance` | Opens another launcher even if there is one |
| `--uninstall` | Internal, for the `.msi`: removes links and downloads |
| `--install-components`, `--components-dir` | Internal: the copy with administrator permissions that runs the installers |

`-h` is `--host`, not the help. It comes from the previous launcher.

## Network

| Address | For |
|---|---|
| `api.open.mp` | Public list |
| `sam.markski.ar` (SAMonitor) | Public list |
| `assets.open.mp` | `omp-client.dll` and the SA-MP versions, checked by MD5 |
| `api.github.com`, `github.com` | Releases of `github.rs`, checked by SHA-256 |
| `download.microsoft.com`, `download.visualstudio.microsoft.com` | Components, checked by MD5 |
| The servers, by UDP | SA-MP queries |

There is no telemetry, and none can be added. The launcher identifies itself only as `omp-launcher`.

### SA-MP query

UDP, to the same port as the server. Request: `SAMP`, the 4 bytes of the IP, 2 of the port (the low one first), and the type. The answer starts with the same 11 bytes.

| Type | What it gives |
|---|---|
| `p` | The same 4 bytes that were sent. To measure the ping |
| `i` | Whether it has a password, players, name, mode and language |
| `c` | Players with their score. Crowded servers do not answer it |
| `r` | Rules |

Texts have no encoding: see `text.rs`.

## Pipe

`\\.\pipe\omp-launcher-USERNAME`. A launcher that finds another open sends it a line of text: nothing (show yourself), a link, or `--play HOST:PORT`. What is received is checked like anything from outside.

## Releases and `mod.json`

Explained in Spanish in [publicar.md](../publicar.md), with a template in [mod.json](../mod.json). The fields are the ones of `Info` in `catalog.rs`.

## Environment variables

Only for development:

| Variable | When | What it does |
|---|---|---|
| `OMP_LAUNCHER_TEST_SERVER` | Building | Reads the releases from that address instead of GitHub. Never in something that is distributed |
| `OMP_LAUNCHER_TEST_DOCUMENTS` | Running, only in debug builds | Uses that folder instead of Documents |
| `GTA_EXES`, `GTA_WRONG`, `FAILED_PROGRAM`, `SERVERS` | Running some tests | See [testing.md](./testing.md) |
