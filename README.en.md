<div align="center">

<img src="./docs/images/logo.png" alt="Open Multiplayer" width="120">

# Open Multiplayer Launcher

**A portable, fast and lightweight launcher, made in Rust, to play on SA-MP and open.mp servers**

[Español](./README.md) · **English**

[![Build](https://img.shields.io/github/actions/workflow/status/mendohub/open-multiplayer-launcher/build.yml?branch=master&style=flat-square&label=build)](https://github.com/mendohub/open-multiplayer-launcher/actions/workflows/build.yml)
![Windows 7/10/11](https://img.shields.io/badge/Windows-7%2F10%2F11-897AF1?style=flat-square)
![Rust](https://img.shields.io/badge/made%20with-Rust-897AF1?style=flat-square&logo=rust&logoColor=white)
![Portable](https://img.shields.io/badge/portable-15.7%20MB-897AF1?style=flat-square)
[![License](https://img.shields.io/badge/license-MPL--2.0%20%2B%20trademark-897AF1?style=flat-square)](./LICENSE)

[**Download**](https://github.com/mendohub/open-multiplayer-launcher/releases/latest) · [Install](#download-and-install) · [Features](#features) · [Performance](#performance) · [Mods](#mods) · [FAQ](#faq) · [Build](#build)

<img src="./docs/images/en/servers.png" alt="Server list, with the players, rules and ping of the selected server" width="900">

</div>

> [!IMPORTANT]
> **This is a modified version and not an official open.mp release.** It is based on the [open.mp launcher](https://github.com/openmultiplayer/launcher) and keeps its name, logos and icons because its [license](./LICENSE) only allows modified versions to be distributed that way. It is not affiliated with or endorsed by the original team.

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
Several copies of the game, each with its SA-MP version and its mods. Clone them with a click and choose which one to use in each server.
</td>
</tr>
<tr>
<td valign="top">
<img src="./docs/images/icons/mods.svg" width="28" alt=""><br>
<b>Catalog of mods</b><br>
Install, repair, update, disable and uninstall them with a click.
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

- **While you play** it minimizes to the taskbar, without using resources, and comes back when you close the game. If the game hangs while closing, it ends the process automatically.
- **If the game closes because of an error**, it tells you which file failed and which mod it belongs to. "Settings" > "Diagnosis" checks what usually causes problems and prepares a report to ask for support.
- **SA-MP settings** without typing commands: FPS limit, chat lines and size, time of the messages and more.
- **Screenshots and chats** at hand, with a search for all the chats and the option to delete one or all of them. If you want, it saves the one of each game.
- **Time played** in each server.
- **Links** `samp://` and `omp://`, if you enable them in "Settings" > "Advanced".
- **Imports** the settings and favorites of the original launcher, and the nickname and folder of SA-MP, the first time you open it.
- **15 themes** in "Settings" > "Themes": colors, minimal and retro. They also change the buttons and the lists, and "Classic SA-MP" has everything where the original client had it.
- **Three languages:** English, Spanish and Portuguese, also in the messages that SA-MP writes in the chat.
- **Screenshots without a pause:** with F8 the game no longer freezes while the picture is saved.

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
| **Executable** | 8.9 MB, and uses WebView2 | 15.7 MB, with nothing else | |

## Download and install

There are two ways to use the launcher. They are the same program: choose one.

| | Portable | Installer |
|---|---|---|
| **File** | `omp-launcher.exe` | `omp-launcher-VERSION.msi` |
| **Who it is for** | You want a single file, or to install nothing | You want shortcuts, and to uninstall it from Windows |
| **Where it goes** | The folder you choose | `%LOCALAPPDATA%\Programs\Open Multiplayer Launcher` |
| **Administrator permissions** | No | No |

Both are in [**Releases**](https://github.com/mendohub/open-multiplayer-launcher/releases/latest). Only download them from there.

**You need** Windows 7 SP1 or later (32 or 64-bit) and your own copy of GTA San Andreas, with the `gta_sa.exe` of version 1.0 US. The launcher can install SA-MP.

> In Windows 7, only installing the launcher and its components has been tested (32-bit SP1). Launching the game has not been tested yet.

### Portable

1. Create a folder only for the launcher, for example `C:\Games\Launcher`.
2. Put `omp-launcher.exe` there and open it. The settings and downloads are saved next to it.
3. In **Profiles**, choose the folder of your GTA San Andreas. If it does not have SA-MP, use **Install SA-MP**.
4. Choose a server and join.

To move it, close it and move the whole folder. To remove it, disable the links in "Settings" > "Advanced", if you had enabled them, and delete the folder. To start again without removing it, use "Delete all data" in the same place: your games are not changed.

### Installer

1. Open `omp-launcher-VERSION.msi` and follow the steps. It is only installed for your user.
2. Open the launcher from the desktop or the Start menu.
3. Follow steps 3 and 4 of the portable one.

To remove it, go to "Settings" > "Apps" in Windows. It leaves `omp-launcher.json`, with your settings and favorites, in case you install it again.

### Recommendations to avoid conflicts

- **Do not use the portable and the installer at the same time.** Each has its own settings and favorites, and if one is open, opening the other shows the first one.
- **Do not put the portable one** in `Program Files`, in a synced folder (OneDrive, Google Drive) or inside the folder of the game.
- **Keep the game out of `Program Files`**, for example in `C:\Games`. That way neither playing nor installing mods needs administrator permissions.
- **If you already use the original open.mp launcher**, you can keep it. This one copies its settings and favorites the first time, without changing them. Close one before opening the other. The `samp://` links are opened by the last launcher that registered them.
- **Before installing mods**, make a copy of the folder of the game. If it already has mods added by hand, it is better to create another profile with a clean copy, or clone one that you already have.
- **If the game does not open**, check in "Profiles" > "Components" if DirectX or Visual C++ is missing. The launcher can install them.

### If Windows or your antivirus blocks it

It can happen for two reasons. The launcher **has no digital signature**, which has to be paid for, and Windows does not trust new programs. Also, to play it has to **load SA-MP inside the process of the game**, a technique that some viruses use too. For the same reason, CLEO, SAMPFUNCS, MoonLoader and other mods can give false positives.

**1. First check that the file is the original one.** Open PowerShell in the folder where you downloaded it and run:

```powershell
Get-FileHash .\omp-launcher.exe
```

The result has to be the same as the SHA-256 that the [release](https://github.com/mendohub/open-multiplayer-launcher/releases/latest) shows next to that file, whatever the case of the letters. **If it is not, delete it** and download it again from this repository.

**2. Depending on what you see:**

<details>
<summary><b>The browser says that it is not commonly downloaded</b></summary>
<br>

In the list of downloads, open the menu of the file and choose **Keep**.

</details>

<details>
<summary><b>"Windows protected your PC" (SmartScreen)</b></summary>
<br>

Press **More info** and then **Run anyway**. It only appears the first time.

</details>

<details>
<summary><b>Windows Defender deleted it or put it in quarantine</b></summary>
<br>

1. Open **Windows Security** > **Virus & threat protection** > **Protection history**.
2. Open the notice and check that the file is `omp-launcher.exe`, or the mod you have just installed.
3. In **Actions**, choose **Restore** or **Allow on device**.
4. If it happens again, add an exclusion, as explained below.

You can also [send the file to Microsoft](https://www.microsoft.com/wdsi/filesubmission) so that they fix the false positive.

</details>

<details>
<summary><b>How to add an exclusion in Windows Defender</b></summary>
<br>

Only do it if Defender blocks it and the SHA-256 matches. What is in an excluded folder is no longer scanned, so exclude **only the one of the launcher**: never `Downloads`, the whole disk or a folder with other programs.

1. Open **Windows Security** from the Start menu.
2. Go to **Virus & threat protection**.
3. Under **Virus & threat protection settings**, press **Manage settings**.
4. Scroll down to **Exclusions** and press **Add or remove exclusions**.
5. Press **Add an exclusion** > **Folder** and choose the one of the launcher:
   - **Portable:** the one you created, for example `C:\Games\Launcher`.
   - **Installer:** paste `%LOCALAPPDATA%\Programs\Open Multiplayer Launcher` in the bar of the window and press Enter.
6. If the file had been deleted, restore it or download it again to that folder.

If it deletes files of a mod that you installed from the launcher, you can also exclude the folder of that GTA San Andreas and use **Repair** in the Mods tab. Keep in mind that the mods you add by hand will not be scanned either.

To remove the exclusion, go back to the same place, open it and press **Remove**. You never have to turn off the antivirus.

</details>

<details>
<summary><b>"Smart App Control" blocked it (Windows 11)</b></summary>
<br>

That feature blocks programs without a signature and [allows no exceptions](https://support.microsoft.com/en-us/windows/security/threat-malware-protection/smart-app-control-frequently-asked-questions): the exclusions of Defender do not affect it. The only way to use the launcher is to turn it off in Windows Security > **App & browser control**. It protects the whole computer, and in some versions of Windows 11 it cannot be turned on again without reinstalling the system, so think about it first.

</details>

<details>
<summary><b>It does not save the settings or cannot write in the game</b></summary>
<br>

If you turned on **Controlled folder access** in Windows Security, allow `omp-launcher.exe` in **Allow an app through Controlled folder access**, or move the launcher and the game out of `Documents` and `Desktop`.

</details>

With another antivirus the steps are different, but the idea is the same: check the SHA-256, restore the file and exclude only its folder.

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

Keep a copy of the game for each purpose and switch between them with a button. To try something without risk, clone one with all its mods. When you join a server you can choose the profile to use, and the launcher remembers it for that server. To sort them, press and hold one and drag it; favorite servers are sorted the same way. The launcher also checks whether Windows is missing something that the game, SA-MP or the mods need (DirectX 9, Visual C++ or the graphics driver), and installs DirectX and Visual C++.

<div align="center">
<img src="./docs/images/en/profiles.png" alt="Profiles tab, with three copies of the game" width="850">
</div>

### Mods

Every mod shows its cover, its information and the compatible SA-MP versions, and all of them are sorted into categories. If it needs another one that you do not have, both are installed; if you already have it, in any version, it stays as it is. Uninstalling it brings back the files of the game that it had replaced. You can also disable it for a while: its files are kept aside and come back as they were. Before the first one, the launcher warns about the risks and asks to accept them: mods are used at your own risk.

To install one that is not in the catalog, press **Install your own** and choose its `.zip`, `.7z` or `.rar`. The launcher puts each file in its place, shows which ones it will replace and what else the mod needs, and can then disable or uninstall it like the others. Nobody has checked that file, so use only the ones you trust.

<div align="center">
<img src="./docs/images/en/mods.png" alt="Mods tab, with the catalog" width="850">
<br><sub>The mods are published in <a href="https://github.com/mendohub/open-multiplayer-launcher-mods">open-multiplayer-launcher-mods</a>.</sub>
</div>

### Your way

Add a first person view to the V key, on foot and in vehicles, skip the cinematic camera, and choose the field of view (from 20 to 120), which you can also change while you play with `/fov`. Each F8 screenshot can save three: the full one, one with only the chat and a transparent background, and one without HUD or chat. The pause menu has only what is used in SA-MP, with an option to reconnect to the server without closing the game, and you can go back to the original one. You can also skip the loading screen of the game, show on Discord which server you are playing on, or let the launcher and the mods update on their own. You choose what to turn on.

<div align="center">
<img src="./docs/images/en/settings.png" alt="Settings, Features section" width="850">
</div>

## FAQ

<details>
<summary><b>Which files does it create?</b></summary>
<br>

Everything stays next to the executable, except the shortcuts to servers that you create, which go to your desktop:

| File | Content |
|---|---|
| `omp-launcher.json` | Settings, favorites and recent servers, including saved server passwords |
| `omp-launcher.log` | Log of what the launcher does, to find the cause of a failure. It has no passwords, nicknames or your Windows user name. When it reaches 512 KB it becomes `omp-launcher.old.log`, so both of them are never over 1 MB |
| `omp-launcher-files/` | `omp-client.dll`, the catalog of mods and the SA-MP files that have been downloaded |
| `omp-launcher-chats/` | The chat of each game, only if you turn it on |

In the folder of a game it keeps `omp-launcher-mods.json`, with the mods that it installed there, `omp-launcher-backup/`, with the files that they replaced, and `omp-launcher-disabled/`, with the ones of the disabled mods. If you change the settings of SA-MP or Discord, it writes them where the game reads them: `sa-mp.cfg` and `omp.cfg`, in `Documents\GTA San Andreas User Files`.

If the folder of the launcher cannot be written, for example inside `Program Files`, it uses `%LOCALAPPDATA%\mp.open.launcher`. In the registry it only writes the model cache folder that SA-MP needs and, if you enable them, the links.

</details>

<details>
<summary><b>What does it connect to?</b></summary>
<br>

There is no telemetry. It only uses the network for this:

| What for | Where from |
|---|---|
| Server list | `api.open.mp` and [SAMonitor](https://sam.markski.ar). If one fails, it uses the other. A server that is listed with several addresses is shown only once |
| `omp-client.dll` and SA-MP | `assets.open.mp`. Their MD5 is checked |
| DirectX and Visual C++ | `download.microsoft.com` and `download.visualstudio.microsoft.com`. Their MD5 is checked and Windows asks for permission |
| New versions and mods | The releases of this project on GitHub and, for ModernCore, the ones of its author. Never the ones of open.mp. Their SHA-256 is checked |
| Ping, players and rules | Directly from each server |

It looks for a new version of the launcher when it opens, and of the mods when you open their tab or if the game has some installed.

</details>

<details>
<summary><b>Does it modify the game?</b></summary>
<br>

Only when you install SA-MP or a mod. The options to skip the loading screen and for the cameras, the pause menu, the screenshots and the translated messages work in memory while the game starts, without changing any file.

The launcher adjusts a copy of `omp-client.dll` on your computer before loading it: it has no in-game launcher (F9) and does not add its settings to the pause menu, because they are in Settings > Features, its loading screen, which could be left black, is fixed, and its messages are in your language. The details are in `native/src/omp_client.rs`.

</details>

<details>
<summary><b>Can it be used from the command line?</b></summary>
<br>

```text
omp-launcher [samp://HOST:PORT]
omp-launcher --play HOST:PORT
omp-launcher --host HOST --port PORT --name NAME --gamepath PATH [--password PASSWORD] [--no-omp]
```

`--play` enters that server with the nickname, the profile and the password that the launcher has saved for it, and only shows its window if something is missing. It is what the shortcuts use: right-click a server and choose **Create shortcut**.

With all the data of a server, as in the last line, the game starts without the launcher.

</details>

## Build

You need:

- Rust, installed through [`rustup`](https://www.rust-lang.org/tools/install). `native/rust-toolchain.toml` chooses the version and the target.
- Microsoft C++ Build Tools, with **Desktop development with C++** and the Windows SDK.

Run [`build.bat`](./build.bat) and the launcher is left in `portable/omp-launcher.exe`. It is 32-bit (`i686-win7-windows-msvc`), like the game, because it has to load SA-MP in it.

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

`build_installer.bat` leaves in `dist/omp-launcher-VERSION.msi` the same installer of the releases. The first time it downloads [WiX Toolset 3.14.1](https://github.com/wixtoolset/wix3/releases/tag/wix3141rtm) and checks its SHA-256.

```text
.
├── build.bat               # Builds portable/omp-launcher.exe
├── build_installer.bat     # Builds dist/omp-launcher-VERSION.msi
├── AGENTS.md               # Rules to work on the project, also for AI agents
├── docs/                   # How to publish versions and mods, and images
│   └── dev/                # Developer documentation
├── installer/              # Definition, texts and images of the installer
└── native/
    ├── src/                # Launcher logic (Rust)
    │   └── texts.rs        # Texts in every language
    ├── tests/              # Checks of the documentation, and files for the tests
    ├── ui/                 # Interface (Slint), icons and fonts
    └── vendor/             # Libraries with patches: sharper text, and Windows 7
```

To understand the code or change something, start with the [developer documentation](./docs/dev/README.md): what each file does, how the parts work together, and step-by-step recipes. To publish a version of the launcher or a mod, read [docs/publicar.md](./docs/publicar.md) (in Spanish).

</details>

## License and credits

- The original code is by the [open.mp](https://github.com/openmultiplayer) team, and its history is in the [original repository](https://github.com/openmultiplayer/launcher).
- It is distributed under [`LICENSE`](./LICENSE): MPL-2.0 with additional conditions about the trademark. Do not rename or rebrand the launcher without written permission from open.mp, and keep the copyright, license and attribution notices.
- The font is [Montserrat](https://github.com/JulietaUla/Montserrat), under the [SIL Open Font License](./native/ui/fonts/OFL.txt).

### Made with Slint

The interface uses [Slint](https://slint.dev) under its royalty-free license, which asks to show this badge on a public webpage when the launcher is distributed.

<a href="https://slint.dev"><picture><source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/slint-ui/slint/master/logo/MadeWithSlint-logo-dark.svg"><img alt="#MadeWithSlint" src="https://raw.githubusercontent.com/slint-ui/slint/master/logo/MadeWithSlint-logo-light.svg" height="97"></picture></a>
