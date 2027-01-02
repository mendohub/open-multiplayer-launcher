<div align="center">

<img src="./docs/images/logo.png" alt="Open Multiplayer" width="120">

# Open Multiplayer Launcher

### Open it, pick a server and play. Your PC, for the game.

A launcher for **SA-MP and open.mp** that is tiny, installs nothing, and does what you always did by hand:<br>
one-click mods, several copies of the game, reconnecting without closing it, and screenshots without freezes.

[![Download for Windows](https://img.shields.io/badge/Download%20for%20Windows-omp--launcher.exe-2ea043?style=for-the-badge)](https://github.com/mendohub/open-multiplayer-launcher/releases/latest/download/omp-launcher.exe)
[![.msi installer](https://img.shields.io/badge/Installer-.msi-897AF1?style=for-the-badge)](https://github.com/mendohub/open-multiplayer-launcher/releases/latest)

[Español](./README.md) · **English**

[![Version](https://img.shields.io/github/v/release/mendohub/open-multiplayer-launcher?style=flat-square&label=version&color=897AF1)](https://github.com/mendohub/open-multiplayer-launcher/releases/latest)
[![Build](https://img.shields.io/github/actions/workflow/status/mendohub/open-multiplayer-launcher/build.yml?branch=master&style=flat-square&label=build)](https://github.com/mendohub/open-multiplayer-launcher/actions/workflows/build.yml)
![Windows 7/10/11](https://img.shields.io/badge/Windows-7%2F10%2F11-897AF1?style=flat-square)
![Made with Rust](https://img.shields.io/badge/made%20with-Rust-897AF1?style=flat-square&logo=rust&logoColor=white)
[![License](https://img.shields.io/badge/license-MPL--2.0%20%2B%20trademark-897AF1?style=flat-square)](./LICENSE)

<img src="./docs/images/en/servers.png" alt="Server list, with the players, rules and ping of the selected server" width="900">

[Why use it](#why-you-will-like-it) · [Performance](#performance) · [Features](#everything-you-can-do) · [Themes](#themes) · [**Install**](#download-and-install) · [FAQ](#faq) · [Build](#build)

</div>

> [!IMPORTANT]
> **This is a modified version and not an official open.mp release.** It is based on the [open.mp launcher](https://github.com/openmultiplayer/launcher) and keeps its name, logos and icons because its [license](./LICENSE) only allows modified versions to be distributed that way. It is not affiliated with or endorsed by the original team.

<table align="center">
<tr>
<td align="center" valign="top" width="20%"><h3>20×</h3>less memory than the original launcher</td>
<td align="center" valign="top" width="20%"><h3>1</h3>file of 17.1 MB, with nothing to install</td>
<td align="center" valign="top" width="20%"><h3>14</h3>mods ready to install with one click</td>
<td align="center" valign="top" width="20%"><h3>15</h3>themes, also with the classic look of SA-MP</td>
<td align="center" valign="top" width="20%"><h3>0</h3>telemetry: it sends nothing about you</td>
</tr>
</table>

## Why you will like it

<table>
<tr>
<td width="33%" valign="top">
<img src="./docs/images/icons/ping.svg" width="28" alt=""><br>
<b>More PC for the game</b><br>
It takes about 8.6 MB of memory with the list open. While you play it minimizes and uses almost nothing.
</td>
<td width="33%" valign="top">
<img src="./docs/images/icons/features.svg" width="28" alt=""><br>
<b>Straight to the server</b><br>
Create a shortcut on the desktop and join with a double click. It remembers your name, your profile and the password of each server.
</td>
<td width="33%" valign="top">
<img src="./docs/images/icons/update.svg" width="28" alt=""><br>
<b>Disconnected? Reconnect</b><br>
Press ESC and choose <b>Reconnect</b>. You are back in the server without closing the game or waiting for GTA to load again.
</td>
</tr>
<tr>
<td valign="top">
<img src="./docs/images/icons/mods.svg" width="28" alt=""><br>
<b>SA-MP and mods with one click</b><br>
No more copying files by hand. The launcher installs, disables and removes them, and brings back the files they replaced.
</td>
<td valign="top">
<img src="./docs/images/icons/profiles.svg" width="28" alt=""><br>
<b>A copy for each thing</b><br>
One for roleplay, one to try mods, one with 0.3.DL. Switch between them with a button.
</td>
<td valign="top">
<img src="./docs/images/icons/info.svg" width="28" alt=""><br>
<b>It tells you what failed</b><br>
If the game closes because of an error, you see which file caused it and which mod it belongs to, instead of guessing.
</td>
</tr>
</table>

## Performance

While you play, every MB that the launcher does not use is left for GTA. This is what each one takes, measured on the same computer and in the same way:

<div align="center">
<picture>
<source media="(prefers-color-scheme: dark)" srcset="./docs/images/en/memory-dark.svg">
<img src="./docs/images/en/memory-light.svg" alt="Memory used. With the list open: original launcher 170 MB, this launcher 8.6 MB. Minimized: original launcher 152 MB, this launcher 5.8 MB." width="760">
</picture>
</div>

| | Original launcher 1.8.0 | This launcher 0.3.0 | Difference |
|---|:---:|:---:|:---:|
| **Memory** with the list open | 170 MB | **8.6 MB** | 20 times less |
| **Memory** minimized | 152 MB | **5.8 MB** | 26 times less |
| **Processor** with the list open | 1.4% | **0.4%** | 3 times less |
| **Processor** minimized | 0.5% | **0%** | |
| **Processes** | 7 | **1** | |
| **Executable** | 8.9 MB, and uses WebView2 | 17.1 MB, with nothing else | |

**Why such a difference?** The interface of the original one is a web page, and it opens a browser (WebView2) to show it. Here everything is native code written in Rust: [Slint](https://slint.dev) draws the window in the same process, without a browser or JavaScript.

<details>
<summary><b>How was it measured?</b></summary>
<br>

With the published version of each one, windows of the same size and the server list loaded. The memory is the private one, which is not shared with other programs, adding all the processes of each launcher. The processor is the average over the whole computer. The original one was measured on December 29, 2026, and this one on January 2, 2027. The numbers can be different on your computer. To repeat it with this launcher there is [`docs/tools/launcher.py`](./docs/tools/launcher.py).

</details>

## Everything you can do

### Find your server

More than 1,500 SA-MP and open.mp servers, with search, order and filters. Select one and see **who is inside, its rules and its live ping** before you join. Keep your favorites, go back to the recent ones or add one by its address. The launcher also counts the time you have played in each one.

<table>
<tr>
<td width="46%"><img src="./docs/images/en/connect.png" alt="Window to join a server, with the profile and the nickname"></td>
<td width="54%"><img src="./docs/images/en/samp.png" alt="Window to change the SA-MP version"></td>
</tr>
<tr>
<td align="center">Choose the profile and the name to join with.<br>Next time it remembers them</td>
<td align="center">No SA-MP, or another version? Install<br>0.3.7-R1, R3-1, R5 or 0.3.DL from here</td>
</tr>
</table>

### A pause menu made for SA-MP

The one of GTA has options that are useless online. This one only has the ones you use, in your language, and the one that was always missing: **Reconnect**. If you prefer the original, a switch brings it back.

<div align="center">
<img src="./docs/images/en/pause.png" alt="Pause menu with Continue, Reconnect, View map, Options and Quit the game" width="850">
</div>

### Play your way

Each feature is a switch. Turn on only what you want:

- **First person** with the V key, on foot and in vehicles.
- **Field of view** from 20 to 120. You can also change it while you play, with `/fov`.
- **No cinematic camera:** the V key goes straight to the next view.
- **No loading screen**, to join the server sooner.
- **SA-MP messages in your language:** English, Spanish or Portuguese.
- **Discord:** show which server you are playing on.
- **SA-MP settings** without typing commands: FPS limit, chat lines and size, time of the messages and more.

<div align="center">
<img src="./docs/images/en/settings.png" alt="Settings, Features section, with a switch for each one" width="800">
</div>

### Mods without the hassle

**14 chosen mods, sorted into categories**, with their cover, their author and the compatible SA-MP versions. Install, update, repair, disable or remove each one with a click. If it needs another one, both are installed. Removing it brings back the files that it had replaced.

Yours is not there? Press **Install your own** and choose its `.zip`, `.7z` or `.rar`: the launcher puts each file in its place, and shows you first which ones it will replace. Nobody has checked that file, so use only the ones you trust.

<div align="center">
<img src="./docs/images/en/mods.png" alt="Mods tab, with the catalog" width="850">
<br><sub>The mods are published in <a href="https://github.com/mendohub/open-multiplayer-launcher-mods">open-multiplayer-launcher-mods</a>. They are used at your own risk.</sub>
</div>

### Profiles: a copy of the game for each thing

Each profile has its SA-MP version and its mods. Want to try something without risk? **Clone** a whole one with a click. The launcher remembers which one you use in each server, and checks whether Windows is missing DirectX 9 or Visual C++, to install them for you.

<div align="center">
<img src="./docs/images/en/profiles.png" alt="Profiles tab, with three copies of the game" width="850">
</div>

### Screenshots without freezing

With F8 the game no longer stops while it saves the picture. And if you want, **each screenshot saves three**: the full one, one without HUD or chat, and one with only the chat and a transparent background, ready to edit. You see them all in the gallery, together with your chats, which have their own search.

<div align="center">
<img src="./docs/images/en/gallery.png" alt="Gallery with the screenshots of the game" width="800">
</div>

### When something fails, you know

**Diagnosis** checks what usually stops the game from opening and prepares a report to ask for help, without passwords or your user name. And if the game hangs while closing, the launcher ends the process for you.

<div align="center">
<img src="./docs/images/en/diagnosis.png" alt="Diagnosis, with the check of the game, SA-MP, the mods and the Windows components" width="800">
</div>

## Themes

Do you miss the good old client? **Classic SA-MP** has everything where the original one had it, and there is a dark version too.

<table>
<tr>
<td width="50%"><img src="./docs/images/en/theme-classic.png" alt="Classic SA-MP theme"></td>
<td width="50%"><img src="./docs/images/en/theme-classic-dark.png" alt="Dark SA-MP theme"></td>
</tr>
<tr>
<td align="center"><b>Classic SA-MP</b></td>
<td align="center"><b>Dark SA-MP</b></td>
</tr>
<tr>
<td><img src="./docs/images/en/theme-98.png" alt="Retro 98 theme"></td>
<td><img src="./docs/images/en/theme-olive.png" alt="Olive theme"></td>
</tr>
<tr>
<td align="center"><b>Retro 98</b></td>
<td align="center"><b>Olive</b></td>
</tr>
<tr>
<td colspan="2" align="center"><img src="./docs/images/en/theme-terminal.png" alt="Terminal theme" width="50%"></td>
</tr>
<tr>
<td colspan="2" align="center"><b>Terminal</b></td>
</tr>
</table>

**And there are ten more:** Original (the one in the other pictures), Black, Blue, Green, Orange, Pink, open.mp, open.mp light, Mono and Paper. They change at once in "Settings" > "Themes".

## Download and install

**You need** Windows 7 SP1 or later (32 or 64-bit) and your own copy of GTA San Andreas, with the `gta_sa.exe` of version 1.0 US. The launcher can install SA-MP.

1. **Download** [`omp-launcher.exe`](https://github.com/mendohub/open-multiplayer-launcher/releases/latest/download/omp-launcher.exe) and put it in a folder only for it, for example `C:\Games\Launcher`.
2. **Open it.** If you already used the original launcher, it copies its settings and favorites without changing them.
3. In **Profiles**, choose the folder of your GTA San Andreas. If it does not have SA-MP, use **Install SA-MP**.
4. **Pick a server and play.**

Does Windows or your antivirus complain? It is normal in a new program without a signature: [here is why, and what to do](#if-windows-or-your-antivirus-blocks-it).

### Portable or installer

They are the same program: choose one. Only download them from [**Releases**](https://github.com/mendohub/open-multiplayer-launcher/releases/latest).

| | Portable | Installer |
|---|---|---|
| **File** | `omp-launcher.exe` | `omp-launcher-VERSION.msi` |
| **Who it is for** | You want a single file, or to install nothing | You want shortcuts, and to uninstall it from Windows |
| **Where it goes** | The folder you choose, with its settings and downloads next to it | `%LOCALAPPDATA%\Programs\Open Multiplayer Launcher` |
| **Administrator permissions** | No | No |
| **To remove it** | Delete the folder. If you enabled the links, disable them first in "Settings" > "Advanced" | In "Settings" > "Apps" in Windows. It leaves `omp-launcher.json`, with your settings and favorites |

> In Windows 7, only installing the launcher and its components has been tested (32-bit SP1). Launching the game has not been tested yet.

<details>
<summary><b>Recommendations to avoid conflicts</b></summary>
<br>

- **Do not use the portable and the installer at the same time.** Each has its own settings and favorites, and if one is open, opening the other shows the first one.
- **Do not put the portable one** in `Program Files`, in a synced folder (OneDrive, Google Drive) or inside the folder of the game. To move it, close it and move the whole folder.
- **Keep the game out of `Program Files`**, for example in `C:\Games`. That way neither playing nor installing mods needs administrator permissions.
- **If you already use the original open.mp launcher**, you can keep it. Close one before opening the other. The `samp://` links are opened by the last launcher that registered them.
- **Before installing mods**, make a copy of the folder of the game. If it already has mods added by hand, it is better to create another profile with a clean copy, or clone one that you already have.
- **If the game does not open**, check in "Profiles" > "Components" if DirectX or Visual C++ is missing. The launcher can install them.
- **To start again**, use "Delete all data" in "Settings" > "Advanced". Your games are not changed.

</details>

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

## FAQ

<details>
<summary><b>Can I go back to the original launcher?</b></summary>
<br>

Whenever you want. This one does not uninstall it or change its settings: it only copies them the first time. You can have both and use one at a time.

</details>

<details>
<summary><b>What does the original have that this one does not?</b></summary>
<br>

It is the official one, backed by the open.mp team. It is also translated into more than 30 languages, while this one has English, Spanish and Portuguese, and it supports Wine, where this one has not been tested.

</details>

<details>
<summary><b>Can I get banned for using it?</b></summary>
<br>

No feature gives information or actions that the server does not allow. Even so, each server has its rules, and some do not accept certain mods, the first person view or another field of view. If in doubt, ask its team. Almost all of those options are off by default.

</details>

<details>
<summary><b>Does it update itself?</b></summary>
<br>

Only if you want. It tells you when there is a new version of the launcher or of a mod, and you decide. If you would rather not think about it, turn on the automatic updates in "Settings" > "Features".

</details>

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
<summary><b>Does it open <code>samp://</code> links?</b></summary>
<br>

Yes, and `omp://` ones, if you enable them in "Settings" > "Advanced". It is off by default, so it does not take them from another launcher without asking you.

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

The code is open: you can read it, build it and suggest changes.

<details>
<summary><b>Requirements, commands and project structure</b></summary>
<br>

You need:

- Rust, installed through [`rustup`](https://www.rust-lang.org/tools/install). `native/rust-toolchain.toml` chooses the version and the target.
- Microsoft C++ Build Tools, with **Desktop development with C++** and the Windows SDK.

Run [`build.bat`](./build.bat) and the launcher is left in `portable/omp-launcher.exe`. It is 32-bit (`i686-win7-windows-msvc`), like the game, because it has to load SA-MP in it.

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
│   ├── dev/                # Developer documentation
│   └── tools/              # Makes the pictures, the chart and the measurements of this page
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
- The interface uses [Slint](https://slint.dev) under its royalty-free license, which asks to show this badge on a public webpage when the launcher is distributed.

<a href="https://slint.dev"><picture><source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/slint-ui/slint/master/logo/MadeWithSlint-logo-dark.svg"><img alt="#MadeWithSlint" src="https://raw.githubusercontent.com/slint-ui/slint/master/logo/MadeWithSlint-logo-light.svg" height="97"></picture></a>

<div align="center">

**Ready to play?**

[![Download for Windows](https://img.shields.io/badge/Download%20for%20Windows-omp--launcher.exe-2ea043?style=for-the-badge)](https://github.com/mendohub/open-multiplayer-launcher/releases/latest/download/omp-launcher.exe)

</div>
