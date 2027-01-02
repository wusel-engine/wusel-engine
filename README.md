<p align="center">
  <a href="https://wusel.warpzone.gg"><img src="https://raw.githubusercontent.com/wusel-engine/media/main/brand/banner.webp" width="100%" alt="Wusel Engine: settlers put up the golden letters of the name in their village"></a>
</p>

<h3 align="center">The Settlers IV on today's computers, phones and handhelds.<br>Free and open source. With a preview of Settlers III, and Settlers I and II as experiments.</h3>

<p align="center">
  <a href="https://github.com/wusel-engine/wusel-engine/releases/latest"><img src="https://img.shields.io/github/v/release/wusel-engine/wusel-engine?label=release&color=b45309" alt="Latest release"></a>
  <a href="#download"><img src="https://img.shields.io/badge/runs%20on-Windows%20%C2%B7%20Linux%20%C2%B7%20macOS%20%C2%B7%20Android-3080b2" alt="Runs on Windows, Linux, macOS and Android"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/licence-GPL--3.0--or--later-4e7a2a" alt="Licence: GPL-3.0 or later"></a>
</p>

<p align="center">
  <b><a href="https://wusel.warpzone.gg">Website</a></b> ·
  <a href="https://wusel.warpzone.gg/en/news">News</a> ·
  <a href="https://github.com/wusel-engine/wusel-engine/wiki">Wiki</a> ·
  <a href="https://discord.gg/fzqeXfgyVQ">Discord</a>
</p>

A new program for the games you own: it runs natively on Windows, Linux, macOS and Android, at any
resolution, alone or together. As close to the original as you like, with as many conveniences as
you want.

> [!IMPORTANT]
> **You need your own copy of the game**, the History Edition from Ubisoft Connect or the edition
> from GOG ([where to buy them](#your-games)). Wusel Engine contains nothing of it: no picture, no
> sound, no map.

## Download

<p align="center">
  <a href="https://github.com/wusel-engine/wusel-engine/releases/latest/download/Wusel-Engine-Setup.exe"><img src="https://raw.githubusercontent.com/wusel-engine/media/main/brand/get-windows.webp" width="200" alt="Download for Windows: the setup, 64-bit"></a>
  <a href="https://github.com/wusel-engine/setup/releases/latest/download/Wusel-Engine-Online-Setup.exe"><img src="https://raw.githubusercontent.com/wusel-engine/media/main/brand/get-online.webp" width="200" alt="Online setup for Windows: a tiny file that loads the newest version"></a>
  <a href="https://github.com/wusel-engine/wusel-engine/releases/latest/download/Wusel-Engine-Linux.tar.gz"><img src="https://raw.githubusercontent.com/wusel-engine/media/main/brand/get-linux.webp" width="200" alt="Download for Linux and Steam Deck"></a>
  <a href="https://github.com/wusel-engine/wusel-engine/releases/latest/download/Wusel-Engine-macOS.zip"><img src="https://raw.githubusercontent.com/wusel-engine/media/main/brand/get-macos.webp" width="200" alt="Download for macOS, Apple Silicon and Intel"></a>
  <a href="https://github.com/wusel-engine/wusel-engine/releases/latest/download/Wusel-Engine-Android.apk"><img src="https://raw.githubusercontent.com/wusel-engine/media/main/brand/get-android.webp" width="200" alt="Download for Android phones and tablets"></a>
  <a href="https://github.com/wusel-engine/wusel-engine/releases/latest/download/Wusel-Engine-PortMaster.zip"><img src="https://raw.githubusercontent.com/wusel-engine/media/main/brand/get-portmaster.webp" width="200" alt="Download for handhelds with PortMaster, experimental"></a>
  <a href="https://warpzone.gg"><img src="https://raw.githubusercontent.com/wusel-engine/media/main/brand/get-warpzone.webp" width="200" alt="With the launcher of Warpzone, on all systems"></a>
  <a href="https://github.com/wusel-engine/wusel-engine/releases"><img src="https://raw.githubusercontent.com/wusel-engine/media/main/brand/get-files.webp" width="200" alt="All files and older versions"></a>
</p>

**Windows:** start the file, press *Install*. It needs no administrator and finds your games by
itself. The *online setup* does the same: a tiny file that loads the newest version first. The
programs are not signed with a company certificate, so Windows and macOS warn the first time; the
[wiki](https://github.com/wusel-engine/wusel-engine/wiki/Installing) explains what to do.

<details>
<summary><b>All files, and which one is for me?</b></summary>
<br>

The [latest release](https://github.com/wusel-engine/wusel-engine/releases/latest) has them all:

| System | File |
|---|---|
| **Windows** (64-bit) | `wusel-engine-…-setup.exe`: start it, press *Install* |
| Windows, a small file | [`Wusel-Engine-Online-Setup.exe`](https://github.com/wusel-engine/setup/releases/latest/download/Wusel-Engine-Online-Setup.exe): loads the newest setup, checks it and starts it. Its address never changes, and it has [a repository of its own](https://github.com/wusel-engine/setup) |
| Linux, Steam Deck | `wusel-engine-…-linux-x86_64.tar.gz`: unpack, start `wusel-engine`, or `wusel-engine-setup` for an entry in the menu |
| Linux and macOS, in one line | `curl -fsSL https://github.com/wusel-engine/setup/releases/latest/download/Wusel-Engine-Online-Setup.sh \| sh`: loads the newest version, checks it and puts it into your menu or your Applications |
| Linux, as one file | `wusel-engine-…-x86_64.AppImage`: put it where you like, allow it to be started, start it. It asks about the start menu and keeps itself up to date |
| macOS (Apple Silicon and Intel) | `wusel-engine-…-macos-universal.zip`: unpack, open *Wusel Engine*. It may come a little later than the others |
| Android (64-bit ARM) | `wusel-engine-…-android.apk` |
| Handhelds (PortMaster, experimental) | `wusel-engine-…-portmaster.zip` |

All of them hold the same program, and matches over the internet work in every one.

**With Warpzone's launcher:** if you play other games there, too, get it from
[warpzone.gg](https://warpzone.gg) (Windows, Linux, macOS, Android), pick *Wusel Engine* and
install it. The launcher keeps it up to date and finds your copy of The Settlers IV, which it asks
for at the moment; your other games are found by the engine itself.

People who make maps find a small program for a terminal beside them,
`wusel-tool-…-windows.zip` and `wusel-tool-…-linux.tar.gz`: it looks into maps and savegames and
takes pictures and sounds out of your copy of the game. Nobody needs it to play.

</details>

## Have a look

Settlers IV, played with Wusel Engine:

<table>
<tr>
<td width="50%" align="center" valign="top">
<a href="https://raw.githubusercontent.com/wusel-engine/media/main/screenshots/settlers-4-roman-town.jpg"><img src="https://raw.githubusercontent.com/wusel-engine/media/main/screenshots/settlers-4-roman-town.jpg" width="400" alt="A Roman town of Settlers IV with mines, workshops, a mill and a stream"></a><br>
<b>The game you know</b>, sharp at any resolution, as near or far as you like
</td>
<td width="50%" align="center" valign="top">
<a href="https://raw.githubusercontent.com/wusel-engine/media/main/screenshots/settlers-4-hd-patch-close-up.jpg"><img src="https://raw.githubusercontent.com/wusel-engine/media/main/screenshots/settlers-4-hd-patch-close-up.jpg" width="400" alt="A close look at the town with the HD graphics of WizzardMaker"></a><br>
<b>With the HD patch</b> <a href="https://settlers4-hd.com/">by WizzardMaker</a>, if you have it
</td>
</tr>
<tr>
<td width="50%" align="center" valign="top">
<a href="https://raw.githubusercontent.com/wusel-engine/media/main/screenshots/settlers-4-menu.jpg"><img src="https://raw.githubusercontent.com/wusel-engine/media/main/screenshots/settlers-4-menu.jpg" width="400" alt="The menu of Settlers IV: tutorial, single player, multiplayer, load"></a><br>
<b>A menu like the original's</b>, for mouse, touch and controller
</td>
<td width="50%" align="center" valign="top">
<a href="https://raw.githubusercontent.com/wusel-engine/media/main/screenshots/settlers-4-missing-goods-in-red.jpg"><img src="https://raw.githubusercontent.com/wusel-engine/media/main/screenshots/settlers-4-missing-goods-in-red.jpg" width="400" alt="A building site of Settlers IV: the goods it lacks are red"></a><br>
<b>See what is missing.</b> Goods that a building site lacks are red
</td>
</tr>
<tr>
<td width="50%" align="center" valign="top">
<a href="https://raw.githubusercontent.com/wusel-engine/media/main/screenshots/settlers-4-match-page.jpg"><img src="https://raw.githubusercontent.com/wusel-engine/media/main/screenshots/settlers-4-match-page.jpg" width="400" alt="The page before a match, with six players, their tribes and teams"></a><br>
<b>Set up a match</b>: computer players, tribes, teams and rules
</td>
<td width="50%" align="center" valign="top">
<a href="https://raw.githubusercontent.com/wusel-engine/media/main/screenshots/settlers-4-back-in-time.jpg"><img src="https://raw.githubusercontent.com/wusel-engine/media/main/screenshots/settlers-4-back-in-time.jpg" width="400" alt="A match of Settlers IV with a bar to go back in time"></a><br>
<b>Go back in time</b> in your own match, or in a replay, and play on from there
</td>
</tr>
<tr>
<td width="50%" align="center" valign="top">
<a href="https://raw.githubusercontent.com/wusel-engine/media/main/screenshots/settlers-4-map-editor.jpg"><img src="https://raw.githubusercontent.com/wusel-engine/media/main/screenshots/settlers-4-map-editor.jpg" width="400" alt="The map editor with an island map: tools on the left, a small map below"></a><br>
<b>A map editor</b>, and random maps in any size
</td>
<td width="50%" align="center" valign="top">
<a href="https://raw.githubusercontent.com/wusel-engine/media/main/screenshots/settlers-4-touch.jpg"><img src="https://raw.githubusercontent.com/wusel-engine/media/main/screenshots/settlers-4-touch.jpg" width="400" alt="Settlers IV on a phone, with buttons for the fingers"></a><br>
<b>On a phone or tablet</b>, with buttons for your fingers
</td>
</tr>
</table>

## Your games

One of them is enough.

| Game, and what you can play today | Where to get it |
|---|---|
| **The&nbsp;Settlers&nbsp;IV**<br>All tribes, campaigns, add-ons, free and network games | [Gold&nbsp;Edition](https://www.gog.com/en/game/the_settlers_4_gold_edition) (GOG)<br>[History&nbsp;Edition](https://www.ubisoft.com/en-gb/games/the-settlers-iv-history-edition) (Ubisoft) |
| **The&nbsp;Settlers&nbsp;III** (Preview)<br>Free games and missions, all four tribes, magic, machines of war, computer players, the original interface | [Ultimate&nbsp;Collection](https://www.gog.com/en/game/the_settlers_3_ultimate_collection) (GOG)<br>[History&nbsp;Edition](https://www.ubisoft.com/en-gb/games/the-settlers-iii-history-edition) (Ubisoft) |
| **The&nbsp;Settlers&nbsp;II** (Experimental)<br>Free games and all campaigns, war, seafaring, trade, computer players, the original interface | [Gold&nbsp;Edition](https://www.gog.com/en/game/the_settlers_2_gold_edition) (GOG)<br>[History&nbsp;Edition](https://www.ubisoft.com/en-gb/games/the-settlers-ii-veni-vidi-vici-history-edition) (Ubisoft) |
| **The&nbsp;Settlers (I)** (Experimental)<br>Every world by its number, the 30 missions and the training games, computer players, the original interface | [History&nbsp;Edition](https://www.ubisoft.com/en-gb/games/the-settlers-history-edition) (Ubisoft) |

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

## What you get

### <img src="https://raw.githubusercontent.com/wusel-engine/media/main/brand/emblem-free.webp" width="44" align="center" alt=""> The games you know

- Every tribe, campaign and mission with **the interface you know**, computer players, random maps
  and map scripts.
- **How close to the original is your choice**: *Classic* plays like it, with repaired faults and
  obvious conveniences, *Modern* goes a little further. A new installation begins with *UBO*: Modern
  with the numbers of the Ultimate Balance Option for Settlers IV. Every addition has a switch of its
  own, and one switch makes everything as in the original.
- **The menu of your game**, drawn anew, for mouse, touch and controller. There are other looks, too.
- **HD graphics** of Settlers IV, if you have the [HD patch](https://settlers4-hd.com/) of WizzardMaker
  in your game's folder: its films, too.

### <img src="https://raw.githubusercontent.com/wusel-engine/media/main/brand/emblem-people.webp" width="44" align="center" alt=""> Together

- **Without a server**: on your local network, or directly by address. If someone drops out, they
  rejoin into their own settlement; if the host leaves, another player takes over.
- **Online over [Warpzone](https://warpzone.gg)**: public and private rooms, friends, achievements,
  cloud saves, and watching running games. Nothing is sent there before you have said on the page
  *Join others* that you want to, and an option switches it off again.
- **On one screen**, with several mice and controllers.
- **Room for everybody**: a map for 4 becomes one for 16 when it is repeated side by side.
- **Signals to your allies**: look here, attack here, help here.
- **Rules you agree on**: peace at the beginning, the same tribe for a team, more ways to win, chosen
  start positions and much more.

### <img src="https://raw.githubusercontent.com/wusel-engine/media/main/brand/emblem-editor.webp" width="44" align="center" alt=""> Maps, and more of them

- **A map editor**: paint the land, plant, place players and build towns. It checks whether the map
  is fair, and you can try it at once.
- **A map generator**: from a few numbers, or from your rough sketch of land, water and mountains.
- **About 2,000 maps for Settlers III and IV** from the community's collections can be searched in
  the program. It opens the page of a map and shows which ones you have.
- **Games and add-ons**: where to find what players have made in more than 25 years, with their
  names and pages. What you downloaded, you hand over as it is.

### <img src="https://raw.githubusercontent.com/wusel-engine/media/main/brand/emblem-minds.webp" width="44" align="center" alt=""> Opponents and rules

- **Many computer players** to choose from, and an editor to build your own. One that cheats always
  says so.
- **Your own rules**: change the numbers of every building and unit. Rules, random maps and computer
  players can be shared as a short text.

### <img src="https://raw.githubusercontent.com/wusel-engine/media/main/brand/emblem-presets.webp" width="44" align="center" alt=""> Comfort

- **A help in every match**, and **production chains** for every tribe: who makes what of what, with
  times, workers and costs.
- **An economy that explains itself**: a workshop says how well it works and why it stands still.
- **If you want it**: Transport+ (carriers no longer jam on coal and other goods), no limit of
  settlers, selections of up to 2500 units, placing a building type several times in a row.
- **Any speed** from 0.1x to 60x when you play alone.

### <img src="https://raw.githubusercontent.com/wusel-engine/media/main/brand/emblem-replays.webp" width="44" align="center" alt=""> Replays and saves

- **Replays of every game** with a line of time you can pull, alone or together, as any of the
  players saw it. **Play on from any moment**, also with friends.
- **Turn back a match** that you play alone to any moment, and go another way from there. (No
  achievements after that.)
- **Try things out**: place houses, people and goods by hand, let computer players take over, and
  compare two ways. **Who wins?** lets two armies of your choice fight up to a thousand times.
- **Every match saves itself** while you play it: go on where you were or from an earlier moment, or watch it.
- **Saves that keep working**: a game saved with an older version loads in every newer one.
- **No fuss about versions**: if a match or a replay needs another one, one press fetches it.
- **A double click opens them**: matches (`.wuselmatch`), savegames (`.wuselsave`), replays (`.wuselreplay`) and
  maps (`.wuselmap`), on Windows and Linux once Wusel Engine is installed.

### <img src="https://raw.githubusercontent.com/wusel-engine/media/main/brand/emblem-controls.webp" width="44" align="center" alt=""> At home everywhere

- Mouse and keyboard, **touch**, and **game controllers**, also on the Steam Deck.
- **The same keys in every game**, or those of each original, and all of them can be changed.
- English, German, French, Spanish, Polish, Russian and Chinese.
- **Automatic updates** with a short summary of what is new.

## Also in the works (Experimental)

You can play all of this today, but expect rough edges:

- **The Settlers I and II** as whole games, each with its original interface.
- **Tribes of one game in another**: Settlers II, III and IV on one map, each with their own economy
  and rules. III and IV can lend each other their tribes, and the **Dark Tribe** can be played.
- **One game with the graphics of another**, and back again in the middle of a match.
- **[Widelands](https://www.widelands.org/)**, a free game in the style of Settlers II, as an add-on:
  switched on in the settings, and the engine fetches it for you.

<table>
<tr>
<td width="50%" align="center" valign="top">
<a href="https://raw.githubusercontent.com/wusel-engine/media/main/screenshots/settlers-2-town.jpg"><img src="https://raw.githubusercontent.com/wusel-engine/media/main/screenshots/settlers-2-town.jpg" width="400" alt="A Roman town of Settlers II by the sea"></a><br>
<b>Settlers II</b>
</td>
<td width="50%" align="center" valign="top">
<a href="https://raw.githubusercontent.com/wusel-engine/media/main/screenshots/settlers-2-town-with-pictures-of-iv.jpg"><img src="https://raw.githubusercontent.com/wusel-engine/media/main/screenshots/settlers-2-town-with-pictures-of-iv.jpg" width="400" alt="The same town of Settlers II, drawn with the pictures of Settlers IV"></a><br>
<b>The same town</b> with the graphics of IV
</td>
</tr>
<tr>
<td colspan="2" align="center" valign="top">
<a href="https://raw.githubusercontent.com/wusel-engine/media/main/screenshots/settlers-3-beside-4.jpg"><img src="https://raw.githubusercontent.com/wusel-engine/media/main/screenshots/settlers-3-beside-4.jpg" width="600" alt="A tribe of Settlers III and a tribe of Settlers IV on one map"></a><br>
<b>One match, two games</b>: a tribe of III beside one of IV
</td>
</tr>
</table>

Next: the tribes of Settlers I on one map with those of Settlers II, and ranked matches with leagues
and tournaments.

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

Matches over the internet **run through [warpzone.gg](https://warpzone.gg)**, an open-source
game platform. Everything else does not need it, and the engine can be built without it.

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
  with help from a few others — every settler, house and tree in high
  resolution. If you have it, our engine draws it; none of it comes with us.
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
them yet, [buy them](#your-games).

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
