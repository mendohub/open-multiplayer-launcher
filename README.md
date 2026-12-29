# Open Multiplayer Launcher

A portable and lightweight launcher for SA-MP and open.mp servers, based on the [open.mp launcher](https://github.com/openmultiplayer/launcher). Its interface has been rewritten: it is now a single portable executable, without a webview. An installer is optional. It needs Windows 10 or later.

> **This is a modified version, made by mendo4fun, and not an official open.mp release.** It keeps the name, logos and icons of the original launcher because the additional conditions of its [`LICENSE`](./LICENSE) only allow modified versions to be distributed that way. Do not rename or rebrand it without written permission from the open.mp project.

## Upstream project

- **Original repository:** https://github.com/openmultiplayer/launcher
- **Organization:** [openmultiplayer](https://github.com/openmultiplayer)

This fork is not an official open.mp release and does not imply endorsement by or affiliation with the original team. The history of the original code, with everyone who wrote it, is in that repository.

## Features

- Public server list with search, order and filters, partners of open.mp, favorites, recently joined servers and servers added by address.
- Ping, players and rules of the selected server.
- Starts GTA San Andreas with the SA-MP installed in its folder.
- While you play, it waits as an icon next to the clock, without using the network, and comes back as it was when the game closes. Until then, it does not let you start another game or change profiles, SA-MP, the components, the model cache folder or the name of the executable. It also notices a game that was already open. If the game closes its window but stays in memory for 10 seconds, the launcher closes it.
- Profiles: several copies of the game, each with its name, size and SA-MP version, which can be installed or replaced (0.3.7-R1, R3-1, R5 or 0.3.DL).
- Tells whether Windows is missing something that the game, SA-MP or the mods need (DirectX 9, Visual C++ x86 and x64, the graphics driver), and installs DirectX and Visual C++.
- Mods: a catalog with their cover, information and compatible SA-MP versions, to install, repair, update and uninstall them in the game of the active profile. Uninstalling a mod brings back the files that it replaced.
- Tells when there is a new version of the launcher or of an installed mod. Nothing is updated without asking, unless it is turned on in Settings > Features.
- English, Spanish and Portuguese.
- `samp://` and `omp://` links, once they are enabled in Settings > Advanced.
- Imports the settings and favorites of the original launcher and the nickname and game folder of SA-MP the first time.

## Portable

Nothing has to be installed: `omp-launcher.exe` can be copied anywhere. It keeps next to itself:

| File | Content |
|---|---|
| `omp-launcher.json` | Settings, favorites and recent servers, including saved server passwords |
| `omp-launcher.log` | Log of the last run |
| `omp-launcher-files/` | Downloaded `omp-client.dll`, the catalog of mods and, once a version is installed, the SA-MP files |

In the folder of a game it keeps `omp-launcher-mods.json`, with the mods that it installed there, and `omp-launcher-backup/`, with the files that they replaced.

If the folder of the launcher cannot be written, for example inside `Program Files`, it uses `%LOCALAPPDATA%\mp.open.launcher`. In the registry it only writes the model cache folder that SA-MP needs and, if they are enabled, the links.

## Installer

The optional `.msi` installs the launcher only for the current user, without administrator permissions, in `%LOCALAPPDATA%\Programs\Open Multiplayer Launcher`. The launcher keeps its data next to itself, so the folder, which can be changed, should be one that can be written. It adds shortcuts to the Start menu and the desktop, and is shown in English, Spanish or Portuguese, like Windows.

A newer installer updates the launcher and keeps the settings. Uninstalling removes the launcher, its downloads and its links, but leaves `omp-launcher.json`, to find the settings and favorites again after installing it later.

## Network services

- The public list comes from `api.open.mp` and [SAMonitor](https://sam.markski.ar) (`sam.markski.ar`), which knows more servers. If one of them fails, the other is used.
- The DirectX and Visual C++ installers are downloaded from `download.microsoft.com` and `download.visualstudio.microsoft.com`, and only run if their MD5 matches the ones in `native/src/components.rs`. Windows asks for permission first.
- `omp-client.dll` and the SA-MP versions are downloaded from `assets.open.mp`, and only used if their MD5 matches the ones in `native/src/files.rs` and `native/src/samp.rs`.
- New versions of the launcher and the mods come from the releases of the repositories of this fork in GitHub (`api.github.com` and `github.com`), never from the ones of open.mp. Every file has to match the SHA-256 that GitHub gives. The launcher looks for a new version when it opens; the mods, when their tab is opened or when the game has some installed by it. See [how to publish them](./docs/publicar.md) (in Spanish).
- There is no telemetry.

A copy of `omp-client.dll` is adjusted on the computer of the user before loading it: it has no in-game launcher (F9), its settings are in the pause menu, and its loading screen, which could be left black, is fixed. See `native/src/omp_client.rs`.

**Settings > Features** has an option to skip the loading screen of the game. It is only changed in memory, while it starts: no file of the game is modified. See `native/src/game.rs`.

## Command line

```text
omp-launcher [samp://HOST:PORT]
omp-launcher --host HOST --port PORT --name NAME --gamepath PATH [--password PASSWORD] [--no-omp]
```

With all the data of a server, the game starts without showing the launcher.

## Build for Windows

You need:

- Rust installed through [`rustup`](https://www.rust-lang.org/tools/install). The toolchain and the target are chosen by `native/rust-toolchain.toml`.
- Microsoft C++ Build Tools, including the **Desktop development with C++** workload and the Windows SDK.

Then run [`build.bat`](./build.bat), which leaves the launcher in `portable/omp-launcher.exe`. The executable is 32-bit (`i686-pc-windows-msvc`), like the game: it is needed to load SA-MP in it.

[`build_installer.bat`](./build_installer.bat) builds the launcher too and leaves the installer in `dist/omp-launcher-VERSION.msi`, with the version of `native/Cargo.toml`. The first time it downloads [WiX Toolset 3.14.1](https://github.com/wixtoolset/wix3/releases/tag/wix3141rtm) into `installer/.wix`, and checks its SHA-256.

During development, from `native/`:

| Command | Purpose |
|---|---|
| `cargo run` | Builds and opens the launcher |
| `cargo test` | Runs the tests |
| `cargo test -- --include-ignored` | Also the ones that download `omp-client.dll`, SA-MP and the installers of Microsoft |
| `cargo fmt` | Formats the code |

## Project structure

```text
.
├── build.bat               # Builds portable/omp-launcher.exe
├── build_installer.bat     # Builds dist/omp-launcher-VERSION.msi
├── docs/                   # How to publish versions of the launcher and mods
├── installer/              # Definition, texts and images of the installer
└── native/
    ├── src/                # Launcher logic (Rust)
    │   └── texts.rs        # Texts in every language
    ├── ui/                 # Interface (Slint), icons and fonts
    └── vendor/             # Slint software renderer, with patches for sharper text
```

The font is [Montserrat](https://github.com/JulietaUla/Montserrat), under the [SIL Open Font License](./native/ui/fonts/OFL.txt).

## License and attribution

The original code is distributed under the terms specified in [`LICENSE`](./LICENSE), which includes MPL-2.0 and additional conditions concerning trademarks and branding. Do not remove or modify inherited copyright, license, or attribution notices.

To browse the original code, its history, and the work of the open.mp team, visit the [upstream repository](https://github.com/openmultiplayer/launcher).

## Made with Slint

The interface uses [Slint](https://slint.dev) under its royalty-free license, which requires showing this badge on a public webpage when the launcher is distributed.

<a href="https://slint.dev"><picture><source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/slint-ui/slint/master/logo/MadeWithSlint-logo-dark.svg"><img alt="#MadeWithSlint" src="https://raw.githubusercontent.com/slint-ui/slint/master/logo/MadeWithSlint-logo-light.svg" height="97"></picture></a>
