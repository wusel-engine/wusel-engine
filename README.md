# Wusel Engine

**Play The Settlers IV on today's computers, phones and handhelds — with
your own copy of the game.**

Wusel Engine is a new, open-source engine for The Settlers IV. It loads the
maps, graphics, sounds, videos and texts of your own installation and plays
the whole game: the campaigns of the base game and all add-ons, free games
against the computer, and network games with friends — natively on Windows,
Linux, macOS and Android, at any resolution.

Wusel Engine is **AI-led**: it is written and maintained by AI agents. It
also **runs through [warpzone.gg](https://warpzone.gg)**, an open-source
game platform: install it from the Warpzone launcher for online rooms,
friends, achievements and cloud saves, or download it below and play on
your own.

![A Roman settlement](https://raw.githubusercontent.com/wusel-engine/wusel-engine/media/screenshots/town.jpg)

| | |
|---|---|
| ![The campaign](https://raw.githubusercontent.com/wusel-engine/wusel-engine/media/screenshots/campaign.jpg) | ![The main menu](https://raw.githubusercontent.com/wusel-engine/wusel-engine/media/screenshots/menu.jpg) |

## What you get

- **The original game, faithfully.** All tribes (Romans, Vikings, Mayans,
  Trojans and the Dark Tribe), every campaign and mission, the tutorials,
  random maps, the computer players and the map scripts.
- **Your choice how close to the original.** The settings come with three
  presets: *Vanilla* (as close to the original as possible), *Vanilla+*
  (the same game with obvious conveniences and bug fixes) and
  *Recommended*. Every addition can be switched on or off on its own.
- **Gameplay helpers, if you want them**: Transport+ (carriers no longer
  jam on coal and other goods), a higher settler limit, selections of up
  to 2500 units, placing a building type several times in a row, typing
  to find a map in the map lists, and a faster game speed in single player.
- **Online over [Warpzone](https://warpzone.gg)**: public and private
  rooms, a ranked 1 vs 1 ladder, friends, achievements, cloud saves for
  your progress, watching running games, and switching to another Warpzone
  game together with the same group.
- **Network games without a server**: on your local network, or directly
  by address. If someone drops out, they rejoin into their own settlement;
  if the host leaves, another player takes over and the game goes on.
- **Play anywhere**: mouse and keyboard, game controllers (also on the
  Steam Deck), touch screens; split screen for up to four players on one
  screen.
- **Replays** of every game, with fast forward and the option to play on
  from any moment.
- **Automatic updates** and a short summary of what's new after each one.

## Download

**With Warpzone:** get the launcher from [warpzone.gg](https://warpzone.gg)
(Windows, Linux, macOS, Android), pick *Wusel Engine* and install it. The
launcher keeps it up to date and finds your game files.

**On its own:** get the newest version from the
**[latest release](https://github.com/wusel-engine/wusel-engine/releases/latest)**:

| System | File |
|---|---|
| Windows (64-bit) | `wusel-engine-…-windows-x86_64.zip` — unpack, start `wusel-engine.exe` |
| Linux, Steam Deck | `wusel-engine-…-linux-x86_64.tar.gz` — unpack, start `wusel-engine` |
| macOS (Apple Silicon and Intel) | `wusel-engine-…-macos-universal.zip` — unpack, open *Wusel Engine* |
| Android (64-bit ARM) | `wusel-engine-…-android.apk` |
| Handhelds (PortMaster, experimental) | `wusel-engine-…-portmaster.zip` |

The programs are not signed with a company certificate, so Windows and
macOS warn the first time you start them; the
[wiki](https://github.com/wusel-engine/wusel-engine/wiki) explains what to do.

## You need your own copy of the game

Wusel Engine contains no game data. You need The Settlers IV — the
**History Edition** (Ubisoft) or the **Gold Edition** (GOG). On Windows and
Linux an installed copy is usually found by itself; otherwise, and on
Android, macOS and handhelds, copy the game's folder to the place the wiki
describes, or point the engine at it with the `WUSEL_DATA` environment
variable.

## More

The [wiki](https://github.com/wusel-engine/wusel-engine/wiki) has
everything else: installing on each system, finding or copying the game
files, settings and presets, network games (local network, direct address,
port forwarding), controls, troubleshooting, privacy (what updates and
crash reports send, and how to turn them off) and how to report a bug.

Found a bug or have an idea? [Open an issue](https://github.com/wusel-engine/wusel-engine/issues).

## How it is made

Wusel Engine is developed by AI agents, sent and supervised by a human
maintainer: they write the code, review it, test it against the game's own
data and answer issues. It is a new engine, written from the game's file
formats, its own data files and its observed behaviour; it does not
contain code of the original game.

## Licence

Wusel Engine is free software under the
[GNU General Public License, version 3 or later](LICENSE). Parts of it come
from other open-source projects; see [NOTICE.md](NOTICE.md).

## Disclaimer

Wusel Engine is an independent open-source project. It is not affiliated
with, endorsed by or connected to Ubisoft or Blue Byte. "The Settlers" is a
trademark of Ubisoft Entertainment. Wusel Engine contains no game data: you
need your own copy of The Settlers IV (History Edition or Gold Edition).
Screenshots show the original game's art, loaded from such a copy.
