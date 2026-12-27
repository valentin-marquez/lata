![lata](assets/banner.jpg)

[![Discord](https://img.shields.io/badge/Discord-join%20us-5865F2?logo=discord&logoColor=white)](https://discord.gg/jeGPaMkDbU)
[![Downloads](https://img.shields.io/github/downloads/valentin-marquez/lata/total?label=downloads)](https://github.com/valentin-marquez/lata/releases)
[![CI](https://img.shields.io/github/actions/workflow/status/valentin-marquez/lata/ci.yml?label=CI)](https://github.com/valentin-marquez/lata/actions/workflows/ci.yml)
[![License](https://img.shields.io/badge/license-GPL--3.0-blue)](LICENSE)

Keep several Project Zomboid installs side by side, each with its own game version, mods and saves.

> Early pre-release. Expect rough edges, and tell us about them on [Discord](https://discord.gg/jeGPaMkDbU).

The game and Workshop mods come straight from Steam, no SteamCMD needed.

![Library](assets/screenshots/library-dark.png)

## What it does

- Several installs side by side, each on the game version you pick: Build 41, Build 42, or an
  older release for when an update breaks your save or your mods.
- Bring in the game you already play through Steam, worlds and mods included.
- A Workshop tab inside lata: search mods, filter them by build and category, and install them
  into an instance.
- Mods per instance: turn them on or off, set the load order, update the ones you check, and roll
  one back when its newest version breaks your save.
- Workshop mods and whole collections installed from a link, with the
  [lata link](extension) browser extension.
- Java mods, with ZombieBuddy.
- Share an instance as a `.lata` pack: your friends get the same mods, settings and game version.
  The format is in [docs/pack.md](docs/pack.md).
- Worlds, screenshots and live game logs for each instance.
- English, Simplified Chinese and Russian. Light and dark themes.

| | |
|---|---|
| ![Mods of an instance](assets/screenshots/mods-dark.png) | ![Installing a collection](assets/screenshots/collection-dark.png) |
| ![Installing a mod, light theme](assets/screenshots/mod-light.png) | |

## Install

Download the file for your system from [Releases](https://github.com/valentin-marquez/lata/releases).
The builds aren't signed yet, so Windows and macOS warn the first time you open lata. `SHA256SUMS`
in each release lists every file's checksum.

### Linux

Unpack it somewhere you own (lata updates itself only where it can write) and run the script inside,
which adds lata to your app menu and makes it open the browser extension's `lata://` links:

```sh
mkdir -p ~/.local/opt && cd ~/.local/opt
tar xzf ~/Downloads/lata-launcher-v*-linux-x86_64.tar.gz
./lata-launcher-v*-linux-x86_64/packaging/linux/install-icons.sh
```

Then open **Lata** from the menu. It needs Vulkan (Mesa or your GPU's driver) and Wayland or X11.
lata updates itself when it starts.

### Windows

Download `lata-launcher-v*-windows-x86_64.exe`, put it in a folder of your own (lata updates itself
only where it can write) and run it. If SmartScreen stops it, choose **More info** and **Run anyway**.
To have the browser extension open lata, turn on **Open links from the browser** in Settings >
Behavior. lata updates itself when it starts.

### macOS (Apple silicon)

Open the `.dmg` and drag **Lata** into Applications. The first time, macOS blocks it: open
System Settings > Privacy & Security and choose **Open Anyway**. lata tells you when there is a new
version.

## Community

[![Join the lata Discord](https://img.shields.io/badge/Join%20the%20Discord-5865F2?style=for-the-badge&logo=discord&logoColor=white)](https://discord.gg/jeGPaMkDbU)

lata is young and is being shaped by the people who use it. On Discord you can:

- get help when something breaks, from the person who wrote it;
- tell us what's missing: most of each release comes from what people ask for there;
- hear about new versions first and share your instances and mod lists.

English and Spanish both welcome.

## Privacy

lata only talks to Steam, to download the game and Workshop mods, sign in, and show news and
mod pictures, and to GitHub, to check for a new version of lata. It sends no telemetry and no data
to anyone else. Your Steam login stays on your computer, in the system keyring.

## lata link

The browser extension adds an "Install in lata" button to Workshop pages.

[![Chrome Web Store](https://img.shields.io/chrome-web-store/v/fopkfokkcmmhgjjdlbjjmdgkffddjbpm?label=Chrome&logo=googlechrome&logoColor=white)](https://chromewebstore.google.com/detail/fopkfokkcmmhgjjdlbjjmdgkffddjbpm)
[![Firefox Add-ons](https://img.shields.io/amo/v/lata-link?label=Firefox&logo=firefoxbrowser&logoColor=white)](https://addons.mozilla.org/firefox/addon/lata-link/)

## Build

```sh
cargo run -p lata
```

## Credits

Icons: [Solar](https://www.figma.com/community/file/1166831539721848736) by 480 Design,
[CC BY 4.0](https://creativecommons.org/licenses/by/4.0/).

Banner background: a screenshot of [Project Zomboid](https://projectzomboid.com) by The Indie Stone,
from its Steam store page. lata is a fan project, not affiliated with The Indie Stone.

## License

The code is under the [GNU General Public License v3](LICENSE). The lata name and logo, and the
Project Zomboid material, are not: see [COPYING.md](COPYING.md).
