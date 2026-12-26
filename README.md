<p align="center">
  <a href="https://wusel.warpzone.gg"><img src="https://raw.githubusercontent.com/wusel-engine/media/main/brand/banner.webp" width="100%" alt="Wusel Engine: settlers put up the golden letters of the name in their village"></a>
</p>

<h3 align="center">The Settlers I to IV and Widelands in one open-source engine,<br>on today's computers, phones and handhelds.</h3>

<p align="center">
  <a href="https://github.com/wusel-engine/wusel-engine/releases/latest"><img src="https://img.shields.io/github/v/release/wusel-engine/wusel-engine?label=release&color=b45309" alt="Latest release"></a>
  <a href="#download"><img src="https://img.shields.io/badge/runs%20on-Windows%20%C2%B7%20Linux%20%C2%B7%20macOS%20%C2%B7%20Android-3080b2" alt="Runs on Windows, Linux, macOS and Android"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/licence-GPL--3.0--or--later-4e7a2a" alt="Licence: GPL-3.0 or later"></a>
</p>

<p align="center">
  <b><a href="https://wusel.warpzone.gg">Website</a></b> ·
  <a href="https://wusel.warpzone.gg/en/news">News</a> ·
  <a href="https://github.com/wusel-engine/wusel-engine/wiki">Wiki</a> ·
  <a href="https://discord.gg/fzqeXfgyVQ">Discord</a> ·
  <a href="https://wusel.warpzone.gg/en/play">A little settlement to try in the browser</a>
</p>

Every game as you remember it, or with their rules, graphics and interfaces mixed. Written
anew, it runs natively, at any resolution, alone or together.

> [!IMPORTANT]
> **You must own the original games.** Nothing of them is in Wusel Engine: no picture, no sound,
> no map. It reads them from your own installed copies, the History Editions from Ubisoft Connect
> or the editions from GOG ([where to buy them](https://wusel.warpzone.gg/download#own)). Only
> Widelands is free, and the engine fetches it for you.

## Download

<p align="center">
  <a href="https://github.com/wusel-engine/wusel-engine/releases/latest/download/Wusel-Engine-Setup.exe"><img src="https://raw.githubusercontent.com/wusel-engine/media/main/brand/get-windows.webp" width="264" alt="Download for Windows: the setup, 64-bit"></a>
  <a href="https://github.com/wusel-engine/wusel-engine/releases/latest/download/Wusel-Engine-Linux.tar.gz"><img src="https://raw.githubusercontent.com/wusel-engine/media/main/brand/get-linux.webp" width="264" alt="Download for Linux and Steam Deck"></a>
  <a href="https://github.com/wusel-engine/wusel-engine/releases/latest/download/Wusel-Engine-macOS.zip"><img src="https://raw.githubusercontent.com/wusel-engine/media/main/brand/get-macos.webp" width="264" alt="Download for macOS, Apple Silicon and Intel"></a>
  <a href="https://github.com/wusel-engine/wusel-engine/releases/latest/download/Wusel-Engine-Android.apk"><img src="https://raw.githubusercontent.com/wusel-engine/media/main/brand/get-android.webp" width="264" alt="Download for Android phones and tablets"></a>
  <a href="https://github.com/wusel-engine/wusel-engine/releases/latest/download/Wusel-Engine-PortMaster.zip"><img src="https://raw.githubusercontent.com/wusel-engine/media/main/brand/get-portmaster.webp" width="264" alt="Download for handhelds with PortMaster, experimental"></a>
  <a href="https://warpzone.gg"><img src="https://raw.githubusercontent.com/wusel-engine/media/main/brand/get-warpzone.webp" width="264" alt="With the launcher of Warpzone, on all systems"></a>
</p>

Windows: start the file, press *Install*. It needs no administrator, finds your games by itself
and is removed like any other program. The programs are not signed with a company certificate, so
Windows and macOS warn the first time; the
[wiki](https://github.com/wusel-engine/wusel-engine/wiki) explains what to do. There is a
[small online setup](https://github.com/wusel-engine/wusel-engine/releases/latest/download/Wusel-Engine-Online-Setup.exe),
too (0.6 MB, [as a ZIP](https://github.com/wusel-engine/wusel-engine/releases/latest/download/Wusel-Engine-Online-Setup.zip)):
it fetches the newest version and starts it, and is the same file in every release.

<details>
<summary><b>All files, and which one is for me?</b></summary>
<br>

The [latest release](https://github.com/wusel-engine/wusel-engine/releases/latest) has them all:

| System | File |
|---|---|
| **Windows** (64-bit) | `wusel-engine-…-setup.exe`: start it, press *Install* |
| Windows, a small file | `Wusel-Engine-Online-Setup.exe`: loads the newest setup, checks it and starts it |
| Windows, without installing | `wusel-engine-…-windows-x86_64.zip`: unpack, start `wusel-engine.exe` |
| Linux, Steam Deck | `wusel-engine-…-linux-x86_64.tar.gz`: unpack, start `wusel-engine`, or `wusel-engine-setup` for an entry in the menu |
| Linux, as one file | `wusel-engine-…-x86_64.AppImage`: put it where you like, allow it to be started, start it. It asks about the start menu and keeps itself up to date |
| macOS (Apple Silicon and Intel) | `wusel-engine-…-macos-universal.zip`: unpack, open *Wusel Engine*. It may come a little later than the others |
| Android (64-bit ARM) | `wusel-engine-…-android.apk` |
| Handhelds (PortMaster, experimental) | `wusel-engine-…-portmaster.zip` |

**With Warpzone:** get the launcher from [warpzone.gg](https://warpzone.gg) (Windows, Linux,
macOS, Android), pick *Wusel Engine* and install it. The launcher keeps it up to date and finds
your copy of The Settlers IV, which it asks for at the moment; your other games are found by the
engine itself.

People who make maps find a small program for a terminal beside them,
`wusel-tool-…-windows.zip` and `wusel-tool-…-linux.tar.gz`: it looks into maps and savegames and
takes pictures and sounds out of your copy of the game. Nobody needs it to play.

</details>

<details>
<summary><b>Everything in one folder, for a stick</b></summary>
<br>

Settings, savegames and downloads are kept in the usual place of your system. To have them beside
the program instead, choose it in the setup, make a folder named `portable` there (macOS: beside
the app), or let the options do it: *General*, *Expert options*, *Keep everything beside the program*.
Games in a folder `games` beside the program are found by themselves. `--home <folder>` names
another place for one start.

*My own edition*, in the same place, puts the program, your games, maps, settings and savegames
together in one folder or ZIP file: for a stick, for another computer or to keep. It is for you
alone, as the games in it belong to their makers.

</details>

## Your games

You need your own copy of at least one of them, Wusel Engine contains no game data. None at hand?
**Widelands** is free, and the engine downloads it for you.

| Game, and what you can play today | Where to get it |
|---|---|
| **The&nbsp;Settlers (I)**<br>Still young: every world by its number, the 30 missions and the training games, computer players, the original interface | [History&nbsp;Edition](https://www.ubisoft.com/en-gb/games/the-settlers-history-edition) (Ubisoft) |
| **The&nbsp;Settlers&nbsp;II**<br>Free games and all campaigns, war, seafaring, trade, computer players, the original interface | [Gold&nbsp;Edition](https://www.gog.com/en/game/the_settlers_2_gold_edition) (GOG)<br>[History&nbsp;Edition](https://www.ubisoft.com/en-gb/games/the-settlers-ii-veni-vidi-vici-history-edition) (Ubisoft) |
| **The&nbsp;Settlers&nbsp;III**<br>Still young: free games and missions, all four tribes, magic, machines of war, computer players, the original interface | [Ultimate&nbsp;Collection](https://www.gog.com/en/game/the_settlers_3_ultimate_collection) (GOG)<br>[History&nbsp;Edition](https://www.ubisoft.com/en-gb/games/the-settlers-iii-history-edition) (Ubisoft) |
| **The&nbsp;Settlers&nbsp;IV**<br>All tribes, campaigns, add-ons, free and network games | [Gold&nbsp;Edition](https://www.gog.com/en/game/the_settlers_4_gold_edition) (GOG)<br>[History&nbsp;Edition](https://www.ubisoft.com/en-gb/games/the-settlers-iv-history-edition) (Ubisoft) |
| **Widelands**<br>Still young: free games with all five tribes and every win condition, also on the maps of The Settlers II, the tutorials and campaigns, ships and expeditions, computer players, sounds and music, the original interface | Free: [widelands.org](https://www.widelands.org/), or one press in the game |

All of them together: [The Settlers History Collection](https://www.ubisoft.com/en-gb/games/the-settlers-history-collection)
at Ubisoft, the [Settlers Bundle](https://www.gog.com/en/game/settlers_bundle) at GOG. These are
plain links: nobody pays us for them.

<details>
<summary><b>My games are not found</b></summary>
<br>

On Windows and Linux an installed copy is usually found by itself. If not, the first page of the
menu lists the games and lets you choose their folders; later the page **Games and add-ons** does.
If you have a game more than once, for example as the History Edition and from GOG, choose there
which one is used: what it lacks (music, films, texts, maps) is read from the other. The setup of
a game that you downloaded from GOG can be handed over there as it is, without installing it. On a
Mac, copy the folders from another computer into `Games` in your home folder. On Android, copy them to the device, best into a folder named `WuselEngine`. The
[wiki](https://github.com/wusel-engine/wusel-engine/wiki/Game-files) has the details, also for
handhelds, and environment variables that name a folder.

</details>

## Have a look

<table>
<tr>
<td width="50%" align="center" valign="top">
<a href="https://raw.githubusercontent.com/wusel-engine/media/main/screenshots/two-games.jpg"><img src="https://raw.githubusercontent.com/wusel-engine/media/main/screenshots/two-games.jpg" width="400" alt="One match: Romans of Settlers II on the left, Mayans of Settlers IV on the right"></a><br>
<b>One match, two games.</b> Romans of II against Mayans of IV, each with its own economy, rules and screen
</td>
<td width="50%" align="center" valign="top">
<a href="https://raw.githubusercontent.com/wusel-engine/media/main/screenshots/two-styles.jpg"><img src="https://raw.githubusercontent.com/wusel-engine/media/main/screenshots/two-styles.jpg" width="400" alt="A town of Settlers II, half in its own graphics, half in those of Settlers IV"></a><br>
<b>One town, two styles.</b> Settlers II in its own graphics and in those of IV
</td>
</tr>
<tr>
<td width="50%" align="center" valign="top">
<a href="https://raw.githubusercontent.com/wusel-engine/media/main/screenshots/campaigns.jpg"><img src="https://raw.githubusercontent.com/wusel-engine/media/main/screenshots/campaigns.jpg" width="400" alt="The campaigns of all games in one book"></a><br>
<b>All campaigns</b> of all your games in one place
</td>
<td width="50%" align="center" valign="top">
<a href="https://raw.githubusercontent.com/wusel-engine/media/main/screenshots/split-screen.jpg"><img src="https://raw.githubusercontent.com/wusel-engine/media/main/screenshots/split-screen.jpg" width="400" alt="Four players of Settlers II on one screen"></a><br>
<b>Four friends, one screen</b>, everybody with a controller or mouse of their own
</td>
</tr>
<tr>
<td width="50%" align="center" valign="top">
<a href="https://raw.githubusercontent.com/wusel-engine/media/main/screenshots/settlers-3.jpg"><img src="https://raw.githubusercontent.com/wusel-engine/media/main/screenshots/settlers-3.jpg" width="400" alt="A Roman town in Settlers III"></a><br>
<b>Settlers III</b> with its own interface, at any resolution
</td>
<td width="50%" align="center" valign="top">
<a href="https://raw.githubusercontent.com/wusel-engine/media/main/screenshots/hd.jpg"><img src="https://raw.githubusercontent.com/wusel-engine/media/main/screenshots/hd.jpg" width="400" alt="Sawmills and a storage yard of Settlers IV with HD graphics, close up"></a><br>
<b>Settlers IV</b> with the HD patch of WizzardMaker and Cydra
</td>
</tr>
<tr>
<td width="50%" align="center" valign="top">
<a href="https://raw.githubusercontent.com/wusel-engine/media/main/screenshots/sketch.jpg"><img src="https://raw.githubusercontent.com/wusel-engine/media/main/screenshots/sketch.jpg" width="400" alt="A rough sketch of an island and the map made from it"></a><br>
<b>Sketch a map.</b> The generator adds coasts, hills, woods and fair starts
</td>
<td width="50%" align="center" valign="top">
<a href="https://raw.githubusercontent.com/wusel-engine/media/main/screenshots/map-editor.jpg"><img src="https://raw.githubusercontent.com/wusel-engine/media/main/screenshots/map-editor.jpg" width="400" alt="The map editor with an island of Settlers II"></a><br>
<b>One map editor</b> for Settlers I to IV and Widelands
</td>
</tr>
</table>

## What you get

### <img src="https://raw.githubusercontent.com/wusel-engine/media/main/brand/emblem-free.webp" width="44" align="center" alt=""> The games you know

- Every tribe, campaign and mission of Settlers I to IV with **the interface you know**, the
  computer players, random maps and map scripts.
- **How close to the original is your choice**: *Classic* plays like it, with obvious
  conveniences and repaired faults, *Modern* goes a little further. Every addition can be switched
  on or off on its own, and one switch makes everything exactly as in the original.
- **One menu for all games**, for mouse, touch and controller: a village in which every house is a
  part of the game. There are five more looks of ours, or take **the original menus** of your games.

### <img src="https://raw.githubusercontent.com/wusel-engine/media/main/brand/emblem-ranked.webp" width="44" align="center" alt=""> Mixed as you like

- **Tribe against tribe across the games**: Settlers II, III and IV on one map, each with their own
  economy, rules and screen.
- **One game with the graphics of another**: Settlers I, II or Widelands with those of II, III or
  IV, Settlers III with those of IV. Switch back and forth in the middle of a match.
- **More tribes for III and IV**: Vikings, Mayans, Trojans and Romans of IV live in III, and
  Egyptians, Asians, Amazons and Romans of III in IV, with their own buildings, drinks, special
  fighters, war machines and spells. The **Dark Tribe** can be played, too.
- **HD graphics** of Settlers IV, if you have the [HD patch](https://settlers4-hd.com/) (it also
  comes with [Settlers United](https://settlers-united.com/en/)) in your game's folder.

### <img src="https://raw.githubusercontent.com/wusel-engine/media/main/brand/emblem-people.webp" width="44" align="center" alt=""> Together

- **Without a server**: on your local network, or directly by address. If someone drops out, they
  rejoin into their own settlement; if the host leaves, another player takes over.
- **Online over [Warpzone](https://warpzone.gg)**: public and private rooms, friends, achievements,
  cloud saves, and watching running games.
- **On one screen**, with several mice and controllers.
- **Room for everybody**: no limit of 8 or 20 players any more. Repeat a map side by side, so that a
  map for 4 becomes one for 16, or let it grow while people join.
- **Signals to your allies** in every game: look here, attack here, help here.
- **Rules you agree on**: peace until a minute, mines that never fail, the same tribe for a team,
  more ways to win, chosen start positions and much more.

### <img src="https://raw.githubusercontent.com/wusel-engine/media/main/brand/emblem-editor.webp" width="44" align="center" alt=""> Maps, and more of them

- **A map editor for all five games**: click on a place to see and change what is there, or take a
  tool: paint the land, plant, place players, build towns that follow the rules of a match. It checks
  whether the map is fair, and you can try it at once. Settlers I never had an editor: open one of
  its numbered worlds and change it, or draw your own.
- **A map generator** for all five games. Draw a rough sketch of land, water and mountains, set a
  flag where every player begins, and it makes a natural looking map of it.
- **Games and add-ons**: where to find what players have made in more than 25 years, with their
  names and pages. 172 maps of Return to the Roots and 55 map packs for Widelands are loaded with
  one press, anything else you hand over as you downloaded it.
- **About 2,000 maps for Settlers III and IV** from the community's collections on GitHub can be
  searched and filtered in the program. It opens the page of a map and shows which ones you have.

### <img src="https://raw.githubusercontent.com/wusel-engine/media/main/brand/emblem-minds.webp" width="44" align="center" alt=""> Opponents and rules

- **Many computer players** to choose from, and an editor to build your own. One that cheats always
  says so.
- **Your own rules**: change the numbers of every building and unit, or take the pace of Return to
  the Roots for II and the balancing of monoSettlers for III. Rules, maps and computer players can
  be shared as a short text.

### <img src="https://raw.githubusercontent.com/wusel-engine/media/main/brand/emblem-presets.webp" width="44" align="center" alt=""> Comfort

- **A help in every match**, and **production chains** for every tribe: who makes what of what, with
  times, workers and costs, always as the rules of your match have them.
- **An economy that explains itself** in Settlers III and IV: a workshop says how well it works and
  why it stands still.
- **Settlers IV, if you want it**: Transport+ (carriers no longer jam on coal and other goods), no
  limit of settlers, selections of up to 2500 units, placing a building type several times in a row.
- **Any speed** from 0.1x to 60x when you play alone.

### <img src="https://raw.githubusercontent.com/wusel-engine/media/main/brand/emblem-replays.webp" width="44" align="center" alt=""> Replays and saves

- **Replays of every game** with a line of time you can pull, alone or together, as any of the
  players saw it. **Play on from any moment**, also with friends.
- **Turn back a match** that you play alone, in every game: by a step, a minute or to any place on
  the line, and give your next order there. The other way is kept until you leave. (No achievements
  after that.)
- **Try things out**: go on with a match as a simulation, place houses, people and goods by hand, let
  computer players take over, and compare two ways. **Who wins?** lets two armies of your choice
  fight up to a thousand times.
- **Saves that keep working**: a game saved with an older version loads in every newer one.
- **No fuss about versions**: whoever has the same rules can play together, even with different
  versions. If a match or a replay needs another one, one press fetches it.

### <img src="https://raw.githubusercontent.com/wusel-engine/media/main/brand/emblem-controls.webp" width="44" align="center" alt=""> At home everywhere

- Mouse and keyboard, **touch**, and **game controllers**, also on the Steam Deck.
- **The same keys in every game**, or those of each original, and all of them can be changed.
- English, German, French, Spanish, Russian and Chinese.
- **Automatic updates** with a short summary of what is new.

### What comes next

- The tribes of Widelands on the same map as those of Settlers II.
- Ranked matches with leagues, and tournaments.
- Tribes of the first Settlers on one map with those of Settlers II.

## Help and ideas

The [wiki](https://github.com/wusel-engine/wusel-engine/wiki) has everything else: installing on
each system, finding or copying the game files, settings and presets, network games (local
network, direct address, port forwarding), controls, troubleshooting, privacy (what updates and
crash reports send, and how to turn them off).

Found a bug or have an idea? [Open an issue](https://github.com/wusel-engine/wusel-engine/issues).

## How it is made

Wusel Engine is **AI-led**: AI agents, sent and supervised by a human
maintainer, write the code, review it, test it against the games' own data
and answer issues. The engine is written from the games' file formats, their
own data files, their observed behaviour and the open projects named below;
it does not contain code of the original games.

It also **runs through [warpzone.gg](https://warpzone.gg)**, an open-source
game platform, but does not need it.

If you want to work on it, or put it into a launcher or a package, begin with
[AGENTS.md](AGENTS.md).

## Thank you

This engine stands on years of work by people who love these games.

**Their code lives on in ours** (what exactly, and under which licence:
[NOTICE.md](NOTICE.md)):

- **[Return to the Roots](https://www.siedler25.org/)**
  ([s25client](https://github.com/Return-To-The-Roots/s25client),
  [libsiedler2](https://github.com/Return-To-The-Roots/libsiedler2),
  [s25edit](https://github.com/Return-To-The-Roots/s25edit)) — nearly all we
  know and do about Settlers II.
- **JSettlers** ([settlers-remake](https://github.com/jsettlers/settlers-remake)
  and [Paul Wedeck's fork](https://github.com/paulwedeck/settlers-remake),
  which we worked with) — the same for Settlers III.
- **[monoSettlers](https://github.com/meue/monogameSettlers)** — computer
  players with characters of their own for Settlers III, and ideas for the map
  generator.
- **[Settlers.ts](https://github.com/tomsoftware/Settlers.ts)** by Thomas
  Zeugner — it opened the files of Settlers IV for us.
- **[Widelands](https://www.widelands.org/)**
  ([source](https://github.com/widelands/widelands)) — the reader for its
  tribes, worlds and maps; a wonderful free game of its own.

**We learned from them, or work with what they made:**

- **[Freeserf](https://github.com/freeserf/freeserf)** — taught the world how
  the first Settlers works.
- **[Settlers United](https://settlers-united.com/en/)** — keeps Settlers III
  and IV alive with fixes and a lobby.
- **[The HD patch of Settlers IV](https://settlers4-hd.com/)** by WizzardMaker,
  Cydra and their helpers — every settler, house and tree in high resolution.
  If you have it, our engine draws it; none of it comes with us.
- **[The players' wiki of Settlers IV](https://docs.settlers-united.com/siedler-iv-wiki-de)**
  — years of counting and timing, by people who wanted to know exactly; we
  hold our rules against their numbers.
- **[PortMaster](https://portmaster.games/)** — brings games to handhelds.

**And everybody who makes maps, campaigns and graphics.** The page "Games and
add-ons" names them and leads to their pages. They have nothing to do with this
project, and we don't pass on their work: you load it from them. You are one of
them and something about you is wrong, or you don't want to be listed?
[Tell us](https://github.com/wusel-engine/wusel-engine/issues), and we change it.

**We build with** [Rust](https://www.rust-lang.org/),
[wgpu](https://github.com/gfx-rs/wgpu),
[winit](https://github.com/rust-windowing/winit),
[cpal](https://github.com/RustAudio/cpal),
[Symphonia](https://github.com/pdeljanov/Symphonia),
[gilrs](https://gitlab.com/gilrs-project/gilrs),
[Fluent](https://projectfluent.org/) and many more crates (see
[Cargo.lock](Cargo.lock)), with the fonts
[Liberation](https://github.com/liberationfonts/liberation-fonts),
[Noto Sans SC](https://github.com/notofonts/noto-cjk) and
[Bitter](https://github.com/solmatas/BitterPro).

And thank you to **Blue Byte** for the games themselves. If you do not own
them yet, [buy them](#the-games).

Did we forget you, or would you like to be named differently?
[Tell us](https://github.com/wusel-engine/wusel-engine/issues).

## Licence

Wusel Engine is free software under the
[GNU General Public License, version 3 or later](LICENSE). Parts of it come
from other open-source projects; see [NOTICE.md](NOTICE.md).

## Disclaimer

Wusel Engine is an independent open-source project. It is not affiliated
with, endorsed by or connected to Ubisoft, Blue Byte or any of the projects
named above. "The Settlers" is a trademark of Ubisoft Entertainment. Wusel
Engine contains no game data: you need your own copies of the games.
Screenshots show the original games' art, loaded from such copies.
