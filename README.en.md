<div align="center">

<img src="./docs/images/logo.png" alt="Open Multiplayer" width="120">

# Open Multiplayer Launcher

**A portable, fast and lightweight launcher, made in Rust, to play on SA-MP and open.mp servers**

[Español](./README.md) · **English**

[![Build](https://img.shields.io/github/actions/workflow/status/mendohub/open-multiplayer-launcher/build.yml?branch=master&style=flat-square&label=build)](https://github.com/mendohub/open-multiplayer-launcher/actions/workflows/build.yml)
![Windows 10 and 11](https://img.shields.io/badge/Windows-10%20%7C%2011-897AF1?style=flat-square)
![Rust](https://img.shields.io/badge/made%20with-Rust-897AF1?style=flat-square&logo=rust&logoColor=white)
![Portable](https://img.shields.io/badge/portable-13%20MB-897AF1?style=flat-square)
[![License](https://img.shields.io/badge/license-MPL--2.0%20%2B%20trademark-897AF1?style=flat-square)](./LICENSE)

[**Download**](https://github.com/mendohub/open-multiplayer-launcher/releases) · [Features](#features) · [Performance](#performance) · [Mods](#mods) · [FAQ](#faq) · [Build](#build)

<img src="./docs/images/en/servers.png" alt="Server list, with the players, rules and ping of the selected server" width="900">

</div>

> [!IMPORTANT]
> **This is a modified version, made by mendo4fun, and not an official open.mp release.** It is based on the [open.mp launcher](https://github.com/openmultiplayer/launcher) and keeps its name, logos and icons because its [license](./LICENSE) only allows modified versions to be distributed that way. It is not affiliated with or endorsed by the original team.

## Features

<table>
<tr>
<td width="33%" valign="top">
<img src="./docs/images/icons/players.svg" width="28" alt=""><br>
<b>Every server</b><br>
Search, order and filters, partners of open.mp, favorites, recently joined servers and servers added by address.
</td>
<td width="33%" valign="top">
<img src="./docs/images/icons/ping.svg" width="28" alt=""><br>
<b>Live ping</b><br>
Chart, average and jitter of the selected server, with its players and rules.
</td>
<td width="33%" valign="top">
<img src="./docs/images/icons/profiles.svg" width="28" alt=""><br>
<b>Profiles</b><br>
Several copies of the game, each with its SA-MP version and its mods.
</td>
</tr>
<tr>
<td valign="top">
<img src="./docs/images/icons/mods.svg" width="28" alt=""><br>
<b>Catalog of mods</b><br>
Install, repair, update and uninstall them with a click.
</td>
<td valign="top">
<img src="./docs/images/icons/features.svg" width="28" alt=""><br>
<b>A single file</b><br>
A portable executable, without an embedded browser and with nothing to install.
</td>
<td valign="top">
<img src="./docs/images/icons/update.svg" width="28" alt=""><br>
<b>You decide</b><br>
It tells you about new versions, but updates nothing without asking. No telemetry.
</td>
</tr>
</table>

Also:

- **While you play** it waits as an icon next to the clock, without using the network, and comes back when you close the game. If the game hangs while closing, it ends it.
- **Links** `samp://` and `omp://`, if you enable them in Settings > Advanced.
- **Imports** the settings and favorites of the original launcher, and the nickname and folder of SA-MP, the first time you open it.
- **Three languages:** English, Spanish and Portuguese.

## Performance

**The whole launcher is native code written in Rust, including the interface.** The original one already uses Rust inside, but its interface is a web page made with React, and it opens a browser, WebView2, to show it. Here [Slint](https://slint.dev) draws it in the same process, without a browser or JavaScript.

That leaves more memory and processor free for the game:

| | Original launcher 1.8.0 | This launcher | Difference |
|---|:---:|:---:|:---:|
| **Memory** with the list open | 170 MB | **8.5 MB** | 20 times less |
| **Memory** minimized | 152 MB | **5.8 MB** | 26 times less |
| **Processor** with the list open | 1.4% | **0.1%** | 10 times less |
| **Processor** minimized | 0.5% | **0%** | |
| **Processes** | 7 | **1** | |
| **Executable** | 8.9 MB, and needs WebView2 | 13 MB, with nothing else | |

<details>
<summary><b>How was it measured?</b></summary>
<br>

- **When and where:** on December 29, 2026, on Windows 11 with a Ryzen 3 3200G. The values change on other computers.
- **Versions:** the official 1.8.0 executable of open.mp and version 0.1.0 of this launcher.
- **Conditions:** both with the full server list, none selected, and a 1000 × 700 window. After waiting 15 seconds, they were measured for 16 seconds, and 10 more while minimized.
- **Values:** the average of three alternating runs of each one. They add up all of their processes, including the ones of WebView2.
- **Memory:** the private working set, which Task Manager shows as "Memory". The committed memory was 441 MB in the original one and 12 MB in this one.
- **Processor:** out of the total of the four cores.

</details>

## Download

1. Download `omp-launcher.exe` from [Releases](https://github.com/mendohub/open-multiplayer-launcher/releases).
2. Put it in any folder and open it.
3. Choose the folder of your GTA San Andreas and join a server.

You need Windows 10 or later and your own copy of GTA San Andreas. The launcher can install SA-MP.

## A quick look

### Join, and choose your SA-MP version

<table>
<tr>
<td width="46%"><img src="./docs/images/en/connect.png" alt="Window to join a server"></td>
<td width="54%"><img src="./docs/images/en/samp.png" alt="Window to change the SA-MP version"></td>
</tr>
<tr>
<td align="center">The details of the server before you join</td>
<td align="center">0.3.7-R1, R3-1, R5 or 0.3.DL</td>
</tr>
</table>

### Profiles

Keep a copy of the game for each purpose and switch between them with a button. The launcher also checks whether Windows is missing something that the game, SA-MP or the mods need (DirectX 9, Visual C++ or the graphics driver), and installs DirectX and Visual C++.

<div align="center">
<img src="./docs/images/en/profiles.png" alt="Profiles tab, with three copies of the game" width="850">
</div>

### Mods

Every mod shows its cover, its information and the compatible SA-MP versions. If it needs another one, both are installed. Uninstalling it brings back the files of the game that it had replaced.

<div align="center">
<img src="./docs/images/en/mods.png" alt="Mods tab, with the catalog" width="850">
<br><sub>Sample catalog. The available mods are the ones published in <a href="https://github.com/mendohub/open-multiplayer-launcher-mods">open-multiplayer-launcher-mods</a>.</sub>
</div>

### Your way

Skip the loading screen of the game, or let the launcher and the mods update on their own. The three options are off by default.

<div align="center">
<img src="./docs/images/en/settings.png" alt="Settings, Features section" width="850">
</div>

## FAQ

<details>
<summary><b>Which files does it create?</b></summary>
<br>

Everything stays next to the executable:

| File | Content |
|---|---|
| `omp-launcher.json` | Settings, favorites and recent servers, including saved server passwords |
| `omp-launcher.log` | Log of the last run |
| `omp-launcher-files/` | `omp-client.dll`, the catalog of mods and the SA-MP files that have been downloaded |

In the folder of a game it keeps `omp-launcher-mods.json`, with the mods that it installed there, and `omp-launcher-backup/`, with the files that they replaced.

If the folder of the launcher cannot be written, for example inside `Program Files`, it uses `%LOCALAPPDATA%\mp.open.launcher`. In the registry it only writes the model cache folder that SA-MP needs and, if you enable them, the links.

</details>

<details>
<summary><b>What does it connect to?</b></summary>
<br>

There is no telemetry. It only uses the network for this:

| What for | Where from |
|---|---|
| Server list | `api.open.mp` and [SAMonitor](https://sam.markski.ar). If one fails, it uses the other |
| `omp-client.dll` and SA-MP | `assets.open.mp`. Their MD5 is checked |
| DirectX and Visual C++ | `download.microsoft.com` and `download.visualstudio.microsoft.com`. Their MD5 is checked and Windows asks for permission |
| New versions and mods | The releases of this project on GitHub, never the ones of open.mp. Their SHA-256 is checked |
| Ping, players and rules | Directly from each server |

It looks for a new version of the launcher when it opens, and of the mods when you open their tab or if the game has some installed.

</details>

<details>
<summary><b>Does it modify the game?</b></summary>
<br>

Only when you install SA-MP or a mod. The option to skip the loading screen works in memory while the game starts, without changing any file.

The launcher adjusts a copy of `omp-client.dll` on your computer before loading it: it has no in-game launcher (F9), its settings are in the pause menu, and its loading screen, which could be left black, is fixed. The details are in `native/src/omp_client.rs`.

</details>

<details>
<summary><b>Is there an installer?</b></summary>
<br>

It is optional and is built with [`build_installer.bat`](./build_installer.bat). The `.msi` installs the launcher only for your user, without administrator permissions, in `%LOCALAPPDATA%\Programs\Open Multiplayer Launcher`, with shortcuts in the Start menu and on the desktop.

A newer installer updates the launcher and keeps the settings. Uninstalling removes the launcher, its downloads and its links, but leaves `omp-launcher.json`, to get your settings and favorites back if you install it again.

</details>

<details>
<summary><b>Can it be used from the command line?</b></summary>
<br>

```text
omp-launcher [samp://HOST:PORT]
omp-launcher --host HOST --port PORT --name NAME --gamepath PATH [--password PASSWORD] [--no-omp]
```

With all the data of a server, the game starts without showing the launcher.

</details>

## Build

You need:

- Rust, installed through [`rustup`](https://www.rust-lang.org/tools/install). `native/rust-toolchain.toml` chooses the version and the target.
- Microsoft C++ Build Tools, with **Desktop development with C++** and the Windows SDK.

Run [`build.bat`](./build.bat) and the launcher is left in `portable/omp-launcher.exe`. It is 32-bit (`i686-pc-windows-msvc`), like the game, because it has to load SA-MP in it.

<details>
<summary><b>Commands and project structure</b></summary>
<br>

During development, from `native/`:

| Command | Purpose |
|---|---|
| `cargo run` | Builds and opens the launcher |
| `cargo test` | Runs the tests |
| `cargo test -- --include-ignored` | Also the ones that use the network |
| `cargo fmt` | Formats the code |

`build_installer.bat` leaves the installer in `dist/omp-launcher-VERSION.msi`. The first time it downloads [WiX Toolset 3.14.1](https://github.com/wixtoolset/wix3/releases/tag/wix3141rtm) and checks its SHA-256.

```text
.
├── build.bat               # Builds portable/omp-launcher.exe
├── build_installer.bat     # Builds dist/omp-launcher-VERSION.msi
├── docs/                   # How to publish versions and mods, and images
├── installer/              # Definition, texts and images of the installer
└── native/
    ├── src/                # Launcher logic (Rust)
    │   └── texts.rs        # Texts in every language
    ├── ui/                 # Interface (Slint), icons and fonts
    └── vendor/             # Slint renderer, with patches for sharper text
```

To publish a version of the launcher or a mod, read [docs/publicar.md](./docs/publicar.md) (in Spanish).

</details>

## License and credits

- The original code is by the [open.mp](https://github.com/openmultiplayer) team, and its history is in the [original repository](https://github.com/openmultiplayer/launcher).
- It is distributed under [`LICENSE`](./LICENSE): MPL-2.0 with additional conditions about the trademark. Do not rename or rebrand the launcher without written permission from open.mp, and keep the copyright, license and attribution notices.
- The font is [Montserrat](https://github.com/JulietaUla/Montserrat), under the [SIL Open Font License](./native/ui/fonts/OFL.txt).

### Made with Slint

The interface uses [Slint](https://slint.dev) under its royalty-free license, which asks to show this badge on a public webpage when the launcher is distributed.

<a href="https://slint.dev"><picture><source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/slint-ui/slint/master/logo/MadeWithSlint-logo-dark.svg"><img alt="#MadeWithSlint" src="https://raw.githubusercontent.com/slint-ui/slint/master/logo/MadeWithSlint-logo-light.svg" height="97"></picture></a>
