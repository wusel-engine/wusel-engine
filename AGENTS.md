# Working on Wusel Engine

Notes for everyone who changes the code — people and coding agents alike.

## The project

A clean-room engine for The Settlers IV, written in Rust, that plays the
game from the player's own installation.

| Path | What |
|---|---|
| `crates/wusel-formats` | Readers for the game's file formats (graphics, maps, saves, sounds, texts, videos) |
| `crates/wusel-game` | The simulation: deterministic, no rendering |
| `crates/wusel-script` | The map scripts' Lua dialect |
| `crates/wusel-net` | Lockstep multiplayer and its UDP transport |
| `crates/wusel-engine` | The game client (window, menus, rendering, sound, input) |
| `crates/wusel-tool` | `wusel-tool`: inspect and export the game's files |
| `android/` | The Android app around the client |
| `packaging/` | macOS bundle, PortMaster package, icon |

Build with `cargo build`; run `cargo test --workspace` before every pull
request. Tests that need the game's files skip themselves without them;
with an installation they run too (`WUSEL_DATA=<game folder>`).
`wusel-engine <map> --shot out.png --size 1280x720` renders a picture
without a window.

## Everything beyond the original is an option

The original game is the reference. Whatever the engine does differently —
a convenience, a fix of an original bug, better graphics, a new control, a
new mode — must be:

1. **in the settings menu and switchable**: one option, on its own, that
   turns it off completely;
2. **in the right category** of the settings list, with a name and a short
   description for players in every language the engine ships
   (`crates/wusel-engine/i18n/*.ftl`);
3. **in every built-in preset** with a deliberate value:
   - *Vanilla*: off — as close to the original as possible; nothing the
     original could not do;
   - *Vanilla+*: on only for obvious conveniences (any resolution …) and
     fixes of original bugs, so the game still feels the same;
   - *Recommended* (the default): on for non-obtrusive improvements of the
     interface and the picture, but no significant change of the gameplay.

When you add an option, look at the presets again: does each built-in
preset still match its description? An option that changes the simulation
is a game rule: in a network game the host's value applies to everybody.

## The simulation is deterministic

Every machine of a network game runs the same simulation from the same
commands. In `wusel-game`: integers only (no floats), the game's own random
generator only, a fixed order of everything (no iteration over hash maps),
no clocks, no threads. All player input goes through `Command`s. The game
state is serializable: savegames, resyncs and replays use it. When the saved
layout changes, the save-format test says so.

## Clean room

The engine is written from the game's own data files, from observed
behaviour and from documented facts about the file formats. No code of
the original program goes into this repository — not copied, not
translated from a disassembly, not paraphrased. No game files
either (graphics, sounds, maps, texts, executables): not in the repository,
not in releases, issues or test fixtures.

## Bundling the engine

The engine is meant to be easy to ship inside a launcher, a community
patch or a distribution package:

- a launcher that brings its own online play, accounts or saves plugs in
  through the `Platform` trait (`crates/wusel-engine/src/platform.rs`);
  multiplayer services implement `online::Online` and
  `wusel_net::transport::Link`;
- a package that updates the engine itself builds it with
  `WUSEL_UPDATES=off` (or its platform answers `manages_updates`);
- crash reports go to the address in `WUSEL_CRASH_URL` at build time
  (empty: none).

## Commits and releases

Every push to `main` is released for every platform. A commit that changes
something players notice carries a line for the release notes as a
trailer, in plain words for players:

    Changelog: Ships now unload at the nearest landing place.

Releases without such lines say "Small fixes and improvements".
