<p align="center"><img src="src-tauri/icons/icon.png" width="112" alt=""></p>
<h1 align="center">Leikora</h1>
<p align="center">All your games from every launcher in one library, with a store that compares prices.<br>Free and open source. No account, no API keys, no telemetry. For Windows 10 and 11.</p>
<p align="center">
<a href="https://github.com/Leikora/Leikora/releases/latest"><b>Download</b></a> ·
<a href="https://leikora.github.io/Leikora/">Website</a> ·
<a href="CHANGELOG.md">Changelog</a> ·
<a href="PRIVACY.md">Privacy</a> ·
<a href="CONTRIBUTING.md">Contributing</a>
</p>

<!-- pictures -->
![Library](docs/screens/library.png)

| | |
|---|---|
| ![Store](docs/screens/store.png)<br>Store | ![Sofa mode](docs/screens/sofa.png)<br>Sofa mode |
| ![Where your time went](docs/screens/time.png)<br>Where your time went | ![Statistics](docs/screens/stats.png)<br>Statistics |
| ![What should I play today?](docs/screens/today.png)<br>What should I play today? | ![Year in review](docs/screens/year.png)<br>Year in review |

*Real games, artwork and prices, invented library and playtimes. Artwork belongs to its owners.*
<!-- /pictures -->

## Contents

- [Why Leikora](#why-leikora)
- [Features](#features)
- [Supported platforms](#supported-platforms)
- [Shops and prices](#shops-and-prices)
- [Installing](#installing)
- [First steps](#first-steps)
- [Privacy and security](#privacy-and-security)
- [Languages and countries](#languages-and-countries)
- [Links and shortcuts](#links-and-shortcuts)
- [Building it yourself](#building-it-yourself)
- [How it is built](#how-it-is-built)
- [Limits](#limits)
- [Questions](#questions)
- [Helping](#helping)
- [Made with AI](#made-with-ai)
- [License and credits](#license-and-credits)

## Why Leikora

Your games are spread over many launchers. Each one has its own library, its own wishlist and its own shop, and none of them tells you that the game is cheaper next door or that you already own it somewhere else.

Leikora puts them together. It shows everything you own in one place, starts it through the launcher it belongs to, and checks what a game costs across the shops you use. It runs on your PC and has no account of its own.

## Features

### Library
- Games from over a dozen platforms and your emulators in one list, with covers, backgrounds and logos. A game you own in several places is one entry, and you choose which copy starts.
- Install, start and uninstall through the launcher the game belongs to.
- Lists, tags, favourites, ratings, notes and a status such as playing, finished or planned, for one game or many at once.
- Lists that fill themselves by rules, seasonal shelves, and a view of duplicates and hidden games.
- Your own programs, DRM-free games and games on disc.
- Pending updates of installed games from Steam, Epic and GOG in one list.
- Game series: which parts you own, which are missing and what they cost.
- Expansions of Steam games: which ones you have, what the rest costs and whether a complete edition is cheaper.
- “What should I play today?” suggests a game for the time and mood you have.

### Store
- One search and one price comparison across your shops, in the currency each shop really charges.
- Deals of every connected shop, picked for your taste, without games you already own.
- Free games in one place, with a note when there is a new one.
- **Hidden gems**: at least 95 percent positive Steam reviews from 500 to 12,000 players, in price ranges.
- Release calendar, demos, studios to follow and a trailer cinema.
- **Game showcases** such as Nintendo Direct, State of Play or The Game Awards: when they air, what was shown, and what was in it for you.
- Early Access check: when a game was last updated, with a warning when it has gone quiet.
- Bundle check, and a co-op round that finds the game that costs least for you and your friends together.

### Wishlist
- One wishlist for all shops, with folders, filters and the total price.
- Imports your wishlists from Steam, Epic, GOG, Xbox, PlayStation and Nintendo. If you want, changes go back to those shops.
- Price alerts, and notes about sales, releases and new demos.

### Your gaming life
- Playtimes from the platforms, plus the time Leikora measures itself, with idle time kept apart.
- Play sessions from the Steam log on your PC, often years back.
- Statistics, records, a calendar of the year and “On this day”.
- Achievements from six platforms, a weekly goal and the ones you almost have.
- Spending: import your purchases, see cost per hour and what you bought but never played.
- Diary, screenshots, milestones and 20 badges that count what you play, not what you own.
- A yearly review as a picture, sized for posts, stories or Discord.

### Playing
- **Friends list** as a sidebar: friends from Steam, Xbox, PlayStation, Epic, GOG, EA and Ubisoft in one place, with who is online and what they are playing where the platform tells it. Link the accounts of one person and get a notification when they come online.
- **Sofa mode**: the entire app with a controller, at a size made for the television, with its own on-screen keyboard.
- Emulators are found automatically. Regions, revisions and discs of a game become one entry.
- Launch profiles per game: programs to start along, display and volume.
- Time reminder, controller battery and a quick launcher on a keyboard shortcut.
- Optional Discord status, off by default.

### Look and feel
- Sixteen themes and your own colours. The background follows the artwork of the game.
- Covers are kept on your PC, so they appear at once and work offline.
- Starts with Windows if you like: in the notification area, minimized or with its window open.

## Supported platforms

| Platform | Installed games | Whole collection | Playtimes | Achievements | Wishlist | Purchases |
|---|:-:|:-:|:-:|:-:|:-:|:-:|
| Steam | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| Epic Games | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| GOG | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| Xbox | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| EA | ✓ | ✓ | ✓ | ✓ | | ✓ |
| PlayStation | | ✓ | ✓ | ✓ | ✓ | ✓ |
| Nintendo | | ✓ | ✓ | | ✓ | ✓ |
| Ubisoft | ✓ | ✓ | ✓ | | | |
| Battle.net | ✓ | ✓ | | | | ✓ |
| Amazon Games | ✓ | ✓ | | | | ✓ |
| Humble Bundle | ✓ | ✓ | | | | ✓ |
| itch.io, IndieGala | ✓ | from their app | | | | |
| Riot Games | ✓ | ✓ | | | | |
| Rockstar, HoYoPlay, Wargaming, Paradox, Minecraft | ✓ | | | | | |
| Emulators | from your game folders | | | | | |

Leikora also measures playtime itself, no matter whether you start a game from Leikora, its launcher or the desktop. It has to be running for that, the notification area is enough. Emulators count when you start them from Leikora. For Steam, it also adds sessions from the log on your PC, from before you installed Leikora or while it was not running.

An info symbol next to each platform in the app says what Leikora can do with it. The collection of Xbox covers games you bought or played, that of PlayStation the PS4 and PS5 games you played, and that of Nintendo digital purchases and cartridges you played.

## Shops and prices

| Shop | Where the price comes from |
|---|---|
| Steam, Epic Games, GOG, Microsoft Store | the shop itself |
| PlayStation Store | the shop itself, in around 60 countries |
| Nintendo eShop | the shop itself, in the euro area, the United Kingdom, the United States, Canada, Japan and parts of Latin America |
| Fanatical, GamersGate | the shop itself |
| Gamesplanet, Green Man Gaming, IndieGala | their public price lists |
| Instant Gaming | its product pages, in the price comparison only |

The store shows the shops you connected. Extra shops such as Fanatical or Instant Gaming can be switched on. Leikora earns nothing from any of them: there are no referral links and no ads.

## Installing

1. Download `Leikora_…_x64-setup.exe` from the [latest release](https://github.com/Leikora/Leikora/releases/latest).
2. Run it. It installs for your Windows account and needs no administrator rights.
3. Windows may show “Windows protected your PC”, because the installer does not carry a Windows certificate yet. Choose “More info”, then “Run anyway”. If you would rather not, you can [build it yourself](#building-it-yourself).

You need Windows 10 or 11, 64-bit. Leikora uses Microsoft Edge WebView2, which Windows normally has already. If not, the installer fetches it.

Leikora looks for a new version once a day and installs it with one click. Updates are signed, and it refuses any that do not match its own key. You can turn the check off.

To uninstall, use the Windows settings. Your data stays in `%LOCALAPPDATA%\Leikora\data` unless you tick “Delete the application data”.

## First steps

1. A setup assistant asks for your name, your platforms and the shops you want to see.
2. Choose **Connect** for a platform and sign in on its own website, in a window Leikora opens. Installed games appear without signing in.
3. Covers, genres and playtimes follow over the next minutes.
4. A short tour shows the most important places. You can repeat it under Settings, About and help.

## Privacy and security

- No Leikora account, no telemetry, no ads.
- Your library, playtimes, purchases and notes stay on your PC.
- You sign in on the website of the platform. Leikora does not see your password. The sign-in tokens it receives are encrypted with Windows (DPAPI) and tied to your Windows account.
- Leikora talks directly to the platforms and shops. The only server of its own offers a public list of game showcases to download and receives nothing about you.
- Error reports are created only when you ask, leave out credentials and names, are shown to you in full, and are sent only if you do it yourself.

[PRIVACY.md](PRIVACY.md) lists every service Leikora talks to and why. Report security problems as described in [SECURITY.md](SECURITY.md).

## Languages and countries

German, English, French, Spanish, Italian, Brazilian Portuguese, Polish, Dutch, Czech, Turkish, Russian, Ukrainian, Japanese, Korean, Simplified Chinese, Arabic and Hebrew, the last two with a mirrored layout. Leikora starts in the language of Windows, or in English if it does not know it.

The translations were made with AI, and native speakers have not checked them yet. If something sounds wrong, choose Settings, About and help, “Improve the translation”, click the text and write a better one. It opens as a prepared issue on GitHub.

Your country decides which shops appear and which prices apply. More than 200 countries are supported.

## Links and shortcuts

`leikora://` addresses start games and open pages from a Stream Deck, a browser or a script:

| Address | What it does |
|---|---|
| `leikora://play/<name>` | starts a game |
| `leikora://library`, `store`, `wishlist`, `profile` | opens that page |
| `leikora://today` | opens “What should I play today?” |
| `leikora://sofa` | opens sofa mode |
| `leikora://cinema` | opens the trailer cinema |

Copy the address of a game on its page under **Manage**, where you can also put a shortcut on your desktop. Windows learns about these addresses when you copy the first one.

## Building it yourself

You need Windows 10 or 11 and [Rust](https://rustup.rs) with the Visual Studio C++ build tools. Node.js is not needed.

```bat
git clone https://github.com/Leikora/Leikora.git
cd Leikora
build.bat
```

`build.bat` creates a single `dist\Leikora.exe` for trying things out, `installer.bat` creates the installer. Use the installer for daily use, because Windows Defender treats autostart from a temporary folder as an attack.

The tests run against a simulated PC and simulated shops, on Linux or WSL:

```sh
cargo test
cargo run -p leikora-core --example devserver
```

The second command shows the interface with sample data at `http://127.0.0.1:8787`.

## How it is built

Leikora is written in Rust with [Tauri 2](https://tauri.app). The interface is plain JavaScript without a framework or a build step.

| Folder | Content |
|---|---|
| `crates/core` | library, platforms, shops, notifications and the database (SQLite). Runs without a window, so it can be tested. |
| `crates/core/src/platforms` | one file per platform |
| `crates/core/lang` | one file per language, keyed by the English text |
| `src-tauri` | windows, sign-in, notification area, taskbar and updates |
| `ui` | the interface, one file per topic |
| `server` | the optional script that prepares the list of game showcases |
| `docs` | the [website](https://leikora.github.io/Leikora/), and notes for publishing and signing in German |

The interface calls the core through a single function, and the core talks to the platforms. That is why the whole app can run in a normal browser during development.

## Limits

- Only Steam offers an official way to read your library. For the others, Leikora uses the same connections as their own launchers and websites. If a provider changes something, that platform shows an error and keeps its last state until Leikora is updated.
- Prices are a snapshot. What counts is what the shop shows at checkout.
- Leikora does not replace the launchers. Games still need the one they came from.
- Windows only for now.

## Questions

**Does it cost anything?** No, and there is no paid version.

**Can my platform account get into trouble?** Leikora reads your data and does not change games or bypass copy protection. Most providers have no official way for this though, so nobody can promise how they see it. You decide which platforms you connect.

**Does it change anything in my accounts?** Only if you ask for it: wishlist changes, if you turned that on. It never buys anything.

**Why is a game missing?** Choose Settings, Platforms, “Sync all now”. Games you only played through Game Pass or EA Play appear once you select that subscription.

**Where is my data?** In `%LOCALAPPDATA%\Leikora\data`.

## Helping

- [Report a bug](https://github.com/Leikora/Leikora/issues/new) or suggest an idea, in English or German. For bugs, please attach the report from Settings, About and help.
- Improve a translation from inside the app.
- For code, see [CONTRIBUTING.md](CONTRIBUTING.md).

## Made with AI

Leikora is a project by Scarala. The idea, the concept, the structure, the choice of features and all decisions about how the app looks and behaves come from him, and so does the testing on real accounts and a real PC.

The code was written by AI to his specifications: Claude by Anthropic, model **Claude Opus 5.6**. The interface texts, the translations and this documentation were written with it as well.

The code is open so that anyone can check it. If you find a mistake, please [report it](https://github.com/Leikora/Leikora/issues/new).

## License and credits

Leikora is free software under the [GPL-3.0](LICENSE).

It includes [hls.js](https://github.com/video-dev/hls.js) (Apache License 2.0) and the typeface [Onest](https://github.com/googlefonts/onest) (SIL Open Font License 1.1). Data comes from the shops and from [IGDB.com](https://www.igdb.com), [Wikidata](https://www.wikidata.org), [GamerPower](https://www.gamerpower.com), [libretro-thumbnails](https://github.com/libretro-thumbnails/libretro-thumbnails) and [exchange-api](https://github.com/fawazahmed0/exchange-api).

Leikora is not affiliated with Valve, Epic Games, GOG, Microsoft, Electronic Arts, Ubisoft, Blizzard, Amazon, Sony, Nintendo, Discord or any other provider. Names, logos and artwork belong to their owners.
