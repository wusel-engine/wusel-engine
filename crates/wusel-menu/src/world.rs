// SPDX-License-Identifier: GPL-3.0-or-later

//! What there is, as plain data: the client fills it and changes it whenever
//! something happened, then calls [`Menu::refresh`](crate::Menu::refresh).
//! Nothing here is read from disk or network by this crate.
//!
//! Texts that players or services wrote are taken as they are; everything else
//! is a key for the text function ([`crate::words`]).

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::{collections::BTreeMap, collections::HashMap, path::PathBuf, sync::Arc};
use wusel_chains::Economy;
use wusel_catalog::{Campaign, Language, MapEntry, Progress, SizeClass};
use wusel_input::{icon::Icon, kind::PadKind};
use wusel_match::{
    GameId,
    ai::Cheat,
    setup::{Device, RulesName, Setup, Tribe},
    starts::Spots,
};
pub use crate::memory::{Left, Memory, NewMap, Plan, Random};
pub use crate::pages::my_starts::{MOST as MOST_STARTS, MyStart};
pub use crate::pages::shelf::Kept;
pub use wusel_options::Mark;
use wusel_stats::{Changes, Stat, Subject, Unit};
pub use wusel_ui::page::Stand;

#[derive(Default)]
pub struct World {
    pub version: String,
    /// The number of the rules of each game: who has the same can play together, whatever their
    /// releases are.
    pub rules: Vec<(GameId, String)>,
    /// Of the texts in the catalogue.
    pub language: Language,
    pub can: Can,
    pub power: Power,
    pub games: Vec<GameFiles>,
    /// The games whose own menus are here ([`Out::Original`](crate::Out::Original)).
    pub originals: Vec<GameId>,
    /// The menu is that of this game: only what belongs to it is shown, unless the others are its
    /// guests ([`World::has_guests`]).
    pub only: Option<GameId>,
    /// The first page for all games is a painted place with a house for each way, as the looks for all games have it. The
    /// program has none of them in its menu any more: only their own crates and examples show that page.
    pub painted: bool,
    /// The original game chosen last, whatever the menu looks like now.
    pub home: Option<GameId>,

    pub campaigns: Vec<Campaign>,
    pub progress: Progress,
    /// The one preset of all campaigns: 0 Vanilla (exactly the original), 1 Classic, 2 Wusel.
    pub campaign_preset: usize,
    /// A briefing is being read aloud.
    pub speaking: bool,

    /// From `wusel_catalog::MapList`, in any order.
    pub maps: Vec<MapEntry>,
    /// All folders are read.
    pub maps_done: bool,
    /// Every map is in the list; what land some of them have may still be missing.
    pub maps_listed: bool,
    /// The folder of ours where the maps of the player lie: these they can delete.
    pub maps_folder: Option<PathBuf>,
    /// The map a new match begins with.
    pub last_map: Option<PathBuf>,
    /// The tribe somebody played last, `s4-1` ([`tribe_tag`]); empty: none yet.
    pub last_tribe: String,
    /// What was chosen last on all pages (`Out::Remember`): as it was when the menu is made.
    pub memory: Memory,
    /// Matches that somebody has given a name.
    pub plans: Vec<Plan>,
    /// What somebody sets in every match of Settlers IV, at most [`MOST_STARTS`].
    pub starts: Vec<MyStart>,
    /// What is set in the match below, for its people; `None`: there is no such match.
    pub start_now: Option<MyStart>,

    /// The match that is being arranged, alone or with others. The menu
    /// changes it for the host; for a guest the client puts in what the host
    /// sends.
    pub setup: Option<Setup>,
    /// The file here with this checksum ([`wusel_match::setup::Map`]): the map of
    /// the match, whatever it is called here.
    pub same_map: Option<(u64, PathBuf)>,
    /// Its land, when places are chosen on it (`Out::Land`).
    pub land: Option<Land>,
    /// This machine's number in the setup; 0: it is the host, or alone.
    pub machine: u32,
    pub lobby: Lobby,

    /// Whoever pressed a button here.
    pub people: Vec<Local>,

    pub last: Option<Last>,
    /// The newest first.
    pub saves: Vec<Save>,
    pub replays: Vec<Replay>,

    pub options: Vec<Opt>,
    /// The tabs of the page `options`.
    pub groups: Vec<OptTab>,
    /// Lines that set several options alike: `opt-<name>` in the client's texts, and keys.
    pub together: Vec<(String, Vec<String>)>,
    /// Options that belong together, each with a page of their own: a name (`page-topic-<name>`), and keys.
    pub topics: Vec<(String, Vec<String>)>,
    /// The pages lie over a match of this game: only its options are shown.
    pub over: Option<GameId>,
    /// The three built in come first. There may be thousands.
    pub presets: Vec<Preset>,
    pub preset: usize,
    /// Those that were deleted lately and can be brought back, the newest first.
    pub deleted: Vec<Preset>,
    /// Somebody else decides (a launcher, a running network game): the preset
    /// cannot be changed. The text says why.
    pub preset_fixed: Option<String>,
    /// The settings are open over a match that goes on from a replay, and the people here may go back
    /// to that.
    pub to_replay: bool,
    /// The statistics over a match: where they are, and what else can be said about that.
    pub window: Window,
    pub numbers: Vec<Numbers>,
    pub chains: Chains,
    /// For the page `duel`; `None`: these armies have not met yet.
    pub duel: Option<Fights>,
    /// For the page `help`, over a match only.
    pub lookup: Option<Box<Lookup>>,
    pub controls: Vec<Control>,
    pub first_day: FirstDay,
    /// Settlers United has a file with the player's keys for Settlers IV (`Out::TakeKeys`).
    pub other_keys: bool,
    pub pad: PadKind,
    /// Control (id) that waits for a key.
    pub listening: Option<String>,

    pub online: Online,
    pub library: Vec<Offer>,
    pub library_state: Net,
    /// Every copy of a game that was found, the page `sources` shows them.
    pub copies: Vec<GameCopy>,
    /// What there is for the games, and what of it is here.
    pub sources: Vec<Source>,
    /// Of maps that were handed over or loaded.
    pub origins: HashMap<PathBuf, Arc<Origin>>,
    pub downloads: Downloads,
    /// What is being read now, and how much of it (0 to 1).
    pub handing: Option<(String, f32)>,
    /// Why the last thing could not be taken, ready to read.
    pub handing_failed: Option<String>,
    /// Computer players people here have made or taken from others.
    pub minds: Vec<Mind>,
    /// Modes for matches (`wusel_match::modes::all`), and the folder with those of the player.
    pub modes: Vec<wusel_match::modes::Found>,
    pub modes_folder: Option<PathBuf>,
    pub generator: Generator,
    pub recent: Vec<Recent>,
    pub honours: Vec<Honour>,
    pub credits: Vec<Credit>,
    pub update: Update,
    /// It came while the program was running, not when it was started.
    pub update_came: bool,
    /// Whoever waits for it on the page `update` has waited for a while, and may go on without it.
    pub update_waits: bool,
    /// What every version brought, newest first.
    pub news: Vec<News>,
    /// What is new since the last time has not opened by itself yet, and may.
    pub news_opens: bool,
    /// Keys of the options that the page `welcome` asks about: what the program
    /// may do by itself.
    pub welcome: Vec<String>,
    /// That page is still to come, after the one about the games.
    pub first: bool,
    /// Nobody has said yet which ground of Settlers IV they want to see: its menu asks once.
    pub ground_is_open: bool,
    /// Games (`s4`) whose menu nobody has opened yet: they are set up first.
    pub unsettled: Vec<String>,
    /// Games that are here and that nobody has said they have bought: a copy of them is made only after that.
    pub to_confirm: Vec<GameId>,
    /// Somebody was asked about these since they started the program ([`Out::PutOff`](crate::Out::PutOff)): not now.
    pub put_off: bool,
    pub getting: Getting,
    /// What goes on by itself while a game is set up.
    pub settling: Option<Settles>,
    pub grounds: Grounds,
    /// The look of a game is drawn while the pages are seen, and the client says when it is there
    /// ([`Menu::look_comes`](crate::menu::Menu::look_comes)): the first menu opens in its own.
    pub dresses: bool,
    /// The system has not allowed us yet to see the files of the games.
    pub no_access: bool,
    pub keeping: Keeping,
    /// Until it was told.
    pub one: Option<OneNow>,
    /// Files of Settlers IV are not as in any edition we know. Until it was told.
    pub odd: Option<OddFiles>,
    /// This release changes much: whoever has played before begins once with new settings.
    pub starts_over: bool,
    /// The program runs as its own setup.
    pub installing: Option<Installing>,
    /// Copies of the games in a folder of ours; `None`: this is not the place for it.
    pub own_copies: Option<OwnCopies>,
    /// Those that an earlier version has made.
    pub anew: Anew,
    /// Everything in one folder, to take along. `None`: not here, as on a phone.
    pub edition: Option<Edition>,
    /// Where everything lies. `None`: there is nothing to say about it, as on a phone.
    pub places: Option<Places>,
    /// A button of the platform on the start page: name and help.
    pub extra: Option<(String, String)>,

    pub loading: Loading,
    pub result: Option<Outcome>,
    /// The pages lie over a match, and these players of it, by name, can give up.
    pub may_give_up: Vec<(u8, String)>,
    /// The pages lie over a match that has ended for the people at this screen, as `result` says.
    pub ended: Option<Ended>,
    /// Only a question lies over the match, so nothing stands on the first page.
    pub bare: bool,
    /// The match below, for the page with its savegames.
    pub saving: Option<Saving>,
    /// Everybody in the match below, where people may cheat; empty: they may not.
    pub players: Vec<Somebody>,
    /// Somebody in it wants cheats, and everybody is asked.
    pub vote: Option<Vote>,
    /// A savegame that needs the keys of all teams, in the room that is open for it.
    pub opening: Option<Opening>,
    /// The match below is a secret one: who its host is, and what its teams agree on.
    pub hosting: Option<Hosting>,
    /// What can be typed into the chat there, only what goes now.
    pub commands: Vec<Command>,
    /// They cannot have the debug view in that match.
    pub no_debug: bool,
    /// What goes with a report to the makers of the program ([`Out::AskReport`](crate::Out::AskReport)).
    pub report: Report,
}

/// A report that somebody is about to send, or has sent.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Report {
    /// This build can send none and writes a file instead.
    pub to_file: bool,
    /// The server it goes to: people read that before they send anything.
    pub to: String,
    /// They are signed in, so an answer reaches them.
    pub account: bool,
    /// The program ended by itself the last time, and nobody has said yet what they did.
    pub crashed: bool,
    /// The parts are still being collected.
    pub collecting: bool,
    /// What there is to send along.
    pub parts: Vec<ReportPart>,
    /// Width by height of the picture among them.
    pub ratio: f32,
    pub state: Reporting,
    /// What they have reported from here: first what waits to be sent, then the newest.
    pub mine: Vec<MyReport>,
}

/// `picture`, `match`, `log`, `system`, `setup` or `measured`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ReportPart {
    pub name: &'static str,
    pub bytes: u64,
    /// To look at; nothing for the picture and the match.
    pub text: Arc<str>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub enum Reporting {
    /// Nothing is on its way.
    #[default]
    Writing,
    Sending,
    /// With this number. `later`: picture and match follow.
    Sent { number: String, later: bool },
    /// There is no way to send it now: it is kept and sent later.
    Kept,
    /// The server does not take it, and why.
    Refused(String),
    /// Into this file.
    Written(String),
}

/// One of their own reports, as this machine knows it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MyReport {
    /// What the server calls it. Empty: it has not arrived.
    pub number: String,
    pub title: String,
    /// A wish, not a problem.
    pub idea: bool,
    /// The day it was written, in the reader's language.
    pub day: String,
    /// The version it was written in.
    pub version: String,
    pub state: ReportState,
    /// It waits to be sent under this name, whole or with what is large of it, and so many bytes of it.
    pub waits: Option<(String, u64)>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub enum ReportState {
    /// It is not sent yet.
    #[default]
    Waiting,
    Arrived,
    InWork,
    /// This version has it.
    Released(String),
}

/// See [`World::vote`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Vote {
    /// Who has asked, by name.
    pub by: String,
    pub seconds: u32,
    pub people: Vec<Voter>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Voter {
    pub player: u8,
    pub color: [u8; 4],
    pub name: String,
    pub yes: bool,
}

/// See [`World::opening`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Opening {
    pub map: String,
    /// So long it was played.
    pub seconds: u32,
    /// This machine has opened the room.
    pub host: bool,
    pub teams: Vec<KeyTeam>,
    /// Those in the room who are in none of the teams, by name.
    pub others: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct KeyTeam {
    /// 0: somebody who plays for themselves.
    pub number: u8,
    /// Its key is there.
    pub here: bool,
    pub people: Vec<KeyHolder>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct KeyHolder {
    pub name: String,
    pub there: bool,
    pub host: bool,
}

/// See [`World::hosting`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Hosting {
    /// Somebody at this screen is the host.
    pub own: bool,
    /// Everybody in it, team by team.
    pub people: Vec<Companion>,
    /// How many teams want to end it without a winner, of how many, and whether that of the people here is one of them.
    /// `None`: they have no say in it, or it is decided.
    pub end: Option<(usize, usize, bool)>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Companion {
    pub player: u8,
    pub color: [u8; 4],
    pub name: String,
    /// 0: they play for themselves.
    pub team: u8,
    pub host: bool,
    /// Whether they want to be it, they have not said yet.
    pub asked: bool,
    pub there: bool,
}

/// What somebody else in a secret match wants of the people here, with the names of who asks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SecretAsk {
    /// That they are the host from now on.
    Host(String),
    /// That it ends without a winner.
    End(String),
}

/// See [`World::commands`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Command {
    /// Its text is `typed-<key>`.
    pub key: &'static str,
    /// What is typed, without the sign before it, and other words for the same.
    pub word: &'static str,
    pub also: &'static str,
    /// Only for whoever may cheat.
    pub cheat: bool,
}

/// See [`World::players`].
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Somebody {
    /// Counted from 1.
    pub player: u8,
    pub name: String,
    pub tribe: Option<Tribe>,
    pub color: u8,
    pub computer: bool,
    /// Somebody at this screen plays it.
    pub own: bool,
    /// What there is to tell of it, in lines.
    pub about: Vec<String>,
    /// What can be done, by the name of its texts (`trick-<name>`), with what the original wants
    /// to be typed or pressed for it.
    pub tricks: Vec<(&'static str, String)>,
}

/// See [`World::ended`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Ended {
    /// It was a mission: whoever leaves it can go on with the next one.
    pub mission: bool,
}

/// The program puts itself on this computer.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Installing {
    /// The version that is there already.
    pub installed: Option<String>,
    /// Where it goes.
    pub folder: String,
    /// That is too long for the files of the games: a shorter one on the same disk.
    pub shorter: Option<String>,
    /// Entries in the system's menu and on the desktop, where the system has such.
    pub in_menu: Option<bool>,
    pub on_desktop: Option<bool>,
    /// Somebody has come to remove it.
    pub removing: bool,
    /// It was started from a folder where nothing stays for long.
    pub passing: bool,
    /// There is a newer version than the one in this file, and how many bytes it has.
    pub newest: Option<(String, u64)>,
    /// Somebody wants the one in this file all the same.
    pub keeps_own: bool,
    /// Settings and savegames from before that it would go on with, and whether they are put aside instead.
    pub before: Option<Older>,
    pub afresh: bool,
    /// Where the older ones are now.
    pub aside: Option<PathBuf>,
    /// The version that is there now, if it could not be the newest.
    pub got: Option<String>,
    /// It is being done: how much of it (0 to 1).
    pub part: Option<f32>,
    /// It is done; the player has not said yet how to go on.
    pub done: Option<Settled>,
    /// Why it did not work, ready to read.
    pub failed: Option<String>,
    /// There was no room for it: so many bytes are free where it was to go.
    pub full: Option<u64>,
    /// For whoever removes it: how large the program is, the copies of games it has made, and which of these could not be made
    /// again, as the original is gone.
    pub program: u64,
    pub copies: u64,
    pub only: Vec<String>,
    /// What goes with it.
    pub drops_settings: bool,
    pub drops_copies: bool,
}

/// Settings and savegames that are there already.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Older {
    pub folder: String,
    pub bytes: u64,
}

impl Installing {
    /// The newer version that goes there instead of the one in this file.
    pub fn takes(&self) -> Option<&str> {
        self.newest.as_ref().filter(|_| !self.keeps_own).map(|n| &*n.0)
    }
}

/// How the program has left this computer behind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Settled {
    There,
    Gone,
}

/// Where everything of the player's is kept.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Keeping {
    /// The folder now.
    pub here: String,
    /// The folder beside the program. Empty: there is none, as on a phone.
    pub beside: String,
    /// It is the one.
    pub is_beside: bool,
    /// The program can be installed on this computer: it is not yet.
    pub can_install: bool,
    /// Why it cannot be changed, ready to read.
    pub off: Option<String>,
    /// It is being copied: how much (0 to 1).
    pub progress: Option<f32>,
    /// Where everything was before, and how large that is, if nobody has said yet whether it may go.
    pub old: Option<(String, u64)>,
    /// The program is installed without an icon on the desktop, and nobody has said yet whether
    /// they want one.
    pub asks_desktop: bool,
}

/// There were two builds of the engine, one with a launcher's service and one without it. Now there is
/// one, and whoever comes from an older one is told so once.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct OneNow {
    /// There are achievements of theirs, too.
    pub achievements: bool,
    /// The same program once more on this device.
    pub second: Option<Second>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Second {
    /// Installed beside the launcher's, with the same settings and savegames: it can go.
    Installed,
    /// The launcher has one, which only the launcher takes away.
    Launcher,
    /// The launcher's own app on a phone, from before there was one for all: it gets no more updates,
    /// and only it can read its savegames.
    App,
}

/// What this machine can bear, for warnings only.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Power {
    /// What it can give to a match, in MB; 0: not known.
    pub memory: u32,
    /// Of one core compared with a fast laptop, in per cent.
    pub speed: u32,
}

impl Default for Power {
    fn default() -> Self {
        Power { memory: 0, speed: 100 }
    }
}

/// What this build can do here. What it cannot is not shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Can {
    pub quit: bool,
    pub editor: bool,
    pub library: bool,
    /// That page has maps and campaigns by players, not only free game data.
    pub community: bool,
    /// Making computer players.
    pub minds: bool,
    pub generator: bool,
    /// Matches in the local network and by address.
    pub lan: bool,
    /// A service that lists matches.
    pub public: bool,
    pub friends: bool,
    /// Join with a code.
    pub code: bool,
    pub ranked: bool,
    pub watch: bool,
    /// Whoever reads the briefings aloud can be heard.
    pub speak: bool,
    /// The system has a window to choose a folder.
    pub folders: bool,
    /// And one to choose a file.
    pub files: bool,
    /// We can look through the player's downloads if they want that.
    pub downloads: bool,
    /// Somebody looks for mistakes (`--debug`): the start page has the test match.
    pub test_match: bool,
    /// A phone or tablet: the games come from a computer.
    pub phone: bool,
    /// Most people at this screen.
    pub people: usize,
}

impl Default for Can {
    fn default() -> Can {
        Can {
            quit: true,
            editor: true,
            library: true,
            community: true,
            minds: false,
            generator: true,
            lan: true,
            public: false,
            friends: false,
            code: false,
            ranked: false,
            watch: false,
            speak: true,
            folders: true,
            files: true,
            downloads: true,
            test_match: false,
            phone: false,
            people: 12,
        }
    }
}

/// What can be put aside so that everything is as on the first day.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FirstDay {
    /// Those that are there: the text `page-part-<name>`, and how many things it is (0: no number).
    /// Without any the page is not offered.
    pub parts: Vec<(String, usize)>,
    /// What was put aside before, the newest first.
    pub before: Vec<Aside>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Aside {
    pub id: String,
    /// The day, ready to read.
    pub when: String,
    /// As in [`FirstDay::parts`].
    pub parts: Vec<String>,
}

/// So begins what `Out::Forget` calls a copy of a game that the program has made; its folder follows.
pub const OWN_COPY: &str = "own-copy:";

/// What is odd about the files of a game.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct OddFiles {
    /// The game: `s4`.
    pub tag: String,
    pub folder: String,
    /// Files the game goes by.
    pub changed: Vec<String>,
    pub missing: Vec<String>,
    /// What does not work without those that are missing: the ends of the names of its texts (`page-odd-no-`…).
    pub lacks: Vec<&'static str>,
    /// Maps that every copy has, but not this one.
    pub maps: Vec<String>,
    /// With changed files people may play all the same.
    pub may_go_on: bool,
    /// It is our own copy, which is damaged, and the game that it could be put right from is not here.
    pub copy: bool,
    /// Of our copy, the graphics that the community has made.
    pub hd: bool,
}

/// Where the files of a game are.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GameFiles {
    /// `s1` to `s4`, `wl`.
    pub tag: String,
    /// "History Edition", if somebody knows.
    pub edition: String,
    /// Whether its last patch is in it, ready to read; empty if nobody knows.
    pub patch: String,
    pub folder: Option<PathBuf>,
    /// Why it cannot be played although it is there, ready to read.
    pub problem: Option<String>,
    /// It is our copy, and damaged, and the game that it could be made anew from is not here. (`problem` says so.)
    pub broken: bool,
    /// The program has made this folder, so it can delete it.
    pub made: bool,
    /// What it lacks although it can be played, ready to read.
    pub incomplete: Option<String>,
    /// The film it begins with is there and can be shown.
    pub intro: bool,
    /// So is its manual.
    pub manual: bool,
}

/// What the program does by itself for a game that is set up. `None`: there is nothing to do.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Settles {
    /// A copy of the game in our own folder.
    pub copy: Option<Fetch>,
}

/// How far the program is with what it makes of the games that are here, for the pages before the menu of a game.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Getting {
    /// Games that are read from our own copy.
    pub done: Vec<String>,
    /// Games whose copy is still to come, the one that is being made ([`OwnCopies::now`]) among them.
    pub waits: Vec<String>,
    /// The finer pictures of Settlers IV, and how many bytes they are. `None`: not offered here.
    pub finer: Option<Fetch>,
    pub finer_bytes: u64,
    /// The 10th Anniversary of Settlers II is here, whose things the land in 3D is made of.
    pub tenth: bool,
}

impl Getting {
    /// Something goes on.
    pub fn is_busy(&self) -> bool {
        !self.waits.is_empty() || matches!(self.finer, Some(Fetch::Coming(_)))
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Fetch {
    /// Not begun, or stopped.
    Away,
    /// So much is there, 0 to 1.
    Coming(f32),
    Here,
    /// Why, ready to read.
    Failed(String),
}

/// Copies of the games that we make in a folder of ours if somebody wants them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct OwnCopies {
    /// Where they go.
    pub folder: String,
    /// How much still fits there; `None`: the system does not tell.
    pub free: Option<u64>,
    pub rows: Vec<OwnCopy>,
    /// We are still looking how large they are.
    pub looking: bool,
    /// What is being copied (the tag of a row), and how much of all (0 to 1).
    pub now: Option<(String, f32)>,
    /// The program runs once more and is at the copies: it goes on when that one has ended.
    pub waits: bool,
    /// Why it did not work, ready to read.
    pub failed: Option<String>,
}

/// Copies as an earlier version made them, which are made anew once.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Anew {
    /// Their games.
    pub games: Vec<String>,
    /// The player has said yes, and it goes on until there are none left.
    pub begun: bool,
    /// They were asked: not again before the next start.
    pub told: bool,
    /// Why some are left, ready to read.
    pub failed: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct OwnCopy {
    /// The game, or `hd`: the graphics that the community has made for IV.
    pub tag: String,
    pub bytes: u64,
    /// Of them there already, from an earlier time.
    pub begun: u64,
    /// The copy is complete.
    pub done: bool,
    /// And the game is read from it.
    pub used: bool,
    /// The player wants one.
    pub on: bool,
    /// The folder it is from is not there any more.
    pub gone: bool,
    /// What another edition on this computer has besides, for a copy that is to stand alone.
    pub lacks: Option<Lacks>,
}

/// How many files of what.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Lacks {
    pub maps: usize,
    pub films: usize,
    pub sounds: usize,
    pub pictures: usize,
    /// Languages.
    pub texts: usize,
    pub manuals: usize,
    pub bytes: u64,
}

impl OwnCopies {
    /// The copies that another edition has more for.
    pub fn poorer(&self) -> impl Iterator<Item = (&OwnCopy, &Lacks)> {
        self.rows.iter().filter_map(|r| Some((r, r.lacks.as_ref()?)))
    }

    /// What is to be copied.
    pub fn wanted(&self) -> impl Iterator<Item = &OwnCopy> {
        self.rows.iter().filter(|r| r.on && !r.done)
    }

    /// It does not fit there.
    pub fn is_full(&self) -> bool {
        self.free.is_some_and(|f| f < self.wanted().map(OwnCopy::left).sum())
    }

    pub fn can_begin(&self) -> bool {
        self.now.is_none() && !self.looking && !self.is_full() && self.wanted().next().is_some()
    }
}

impl OwnCopy {
    pub fn left(&self) -> u64 {
        self.bytes.saturating_sub(self.begun)
    }
}

/// Where everything of ours lies on this computer.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Places {
    /// Program, settings, savegames …
    pub ours: Vec<Lies>,
    /// What can go.
    pub spare: Vec<Lies>,
    /// We are still looking how large it is.
    pub looking: bool,
    /// It is being taken away.
    pub busy: bool,
    /// Whether the player's downloads were looked through, too; `None`: there is no such folder.
    pub downloads: Option<bool>,
}

impl Places {
    pub fn ticked(&self) -> Vec<&Lies> {
        self.spare.iter().filter(|l| l.on).collect()
    }
}

/// Something of ours in a folder.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Lies {
    /// `saves`; of what can go `copy:<folder>`: the menu has a text for what is before the colon.
    pub id: String,
    /// A game, a version, a folder.
    pub name: String,
    pub folder: PathBuf,
    pub bytes: u64,
    /// Somebody would miss it: settings and savegames.
    pub dear: bool,
    /// Ticked.
    pub on: bool,
}

/// The program, the games and all that is the player's, in one folder or file.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Edition {
    /// Where it goes. Empty: nobody has said it yet.
    pub folder: String,
    /// How much still fits there; `None`: the system does not tell.
    pub free: Option<u64>,
    pub rows: Vec<EditionPart>,
    /// We are still looking how large they are.
    pub looking: bool,
    /// It is being made: how much of it is done (0 to 1).
    pub part: Option<f32>,
    /// Why it did not work, ready to read.
    pub failed: Option<String>,
    /// It is complete, and here.
    pub done: Option<PathBuf>,
    /// This program runs from such a folder. On this computer it would all go here.
    pub back: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct EditionPart {
    /// A game, `hd` as in [`OwnCopy`], or `program`, `fetched`, `settings`, `saves`.
    pub tag: String,
    pub bytes: u64,
    pub on: bool,
}

impl Edition {
    /// Of what is wanted.
    pub fn bytes(&self) -> u64 {
        self.rows.iter().filter(|r| r.on).map(|r| r.bytes).sum()
    }

    pub fn is_full(&self) -> bool {
        self.free.is_some_and(|f| f < self.bytes())
    }
}

/// One copy of a game: many people have several.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GameCopy {
    pub tag: String,
    /// "History Edition"; empty: nobody knows.
    pub edition: String,
    /// "Deutsch, English"; empty: not known.
    pub languages: String,
    pub folder: PathBuf,
    /// It is the one that is played.
    pub used: bool,
    /// The player has shown us this folder; it can be forgotten.
    pub added: bool,
    /// We have unpacked it ourselves and can delete it: the id for `Out::Forget`.
    pub ours: Option<String>,
    /// What it lacks, if it cannot be played.
    pub lacks: Option<String>,
    /// Not in use, but this is read from it, as the copy in use lacks it.
    pub lends: Lends,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Lends {
    pub music: bool,
    pub films: bool,
    pub texts: bool,
    pub maps: usize,
}

/// The parts of the page `sources` beside the games.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Group {
    Pictures,
    /// Music and what plays it.
    Sounds,
    #[default]
    Maps,
    Campaigns,
    /// For Widelands.
    AddOns,
}

/// Something that people have made for the games and keep on a page of their
/// own, or what the player has handed over without anybody knowing where it
/// is from.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Source {
    /// Stays the same for ever.
    pub id: String,
    pub group: Group,
    /// `s1` to `s4`, `wl`.
    pub games: Vec<String>,
    pub name: String,
    /// What it is, in one or two sentences.
    pub about: String,
    /// What else has to be said.
    pub note: String,
    pub people: Vec<String>,
    /// `None`: not stated.
    pub licence: Option<String>,
    pub page: Option<String>,
    /// How to get it, one after the other.
    pub steps: Vec<String>,
    /// Its licence allows us to load it: it is on the page `library`.
    pub press: bool,
    /// Its makers let a button lead straight to the file, for the browser
    /// (`Out::Browser`): how large it is.
    pub browser: Option<u64>,
    /// So is a list of its maps, but they are loaded on their pages.
    pub listed: bool,
    /// Our own.
    pub built_in: bool,
    /// Handed over, and not from a source that is known.
    pub own: bool,
    pub on: bool,
    pub here: Vec<Here>,
    /// How many of its things have a newer version.
    pub newer: usize,
    /// It is being taken in: how much of it (0 to 1).
    pub busy: Option<f32>,
    /// The player's browser loads it (`Out::Browser`), and the program looks for the file.
    pub waits: Option<Waits>,
}

/// What is missing until a file of the player's browser is taken in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Waits {
    ForFile,
    /// It is there; so many bytes it needs when unpacked, and so many are free.
    ForRoom { needs: u64, free: u64 },
}

/// Something of a source that is here.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Here {
    /// For `Out::Forget`. Empty: it belongs to a game and goes with it.
    pub id: String,
    pub title: String,
    pub group: Group,
    pub tag: String,
    pub folder: PathBuf,
    /// The player's own folder; else a copy of ours.
    pub watched: bool,
    /// The folder is not there now.
    pub gone: bool,
    pub maps: usize,
    pub bytes: u64,
    /// The date.
    pub when: String,
    /// The player says that its maps are a campaign.
    pub campaign: bool,
}

/// Where a map is from.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Origin {
    /// Id of a [`Source`].
    pub source: String,
    pub people: Vec<String>,
    pub licence: Option<String>,
    /// It is a copy of ours, and the map came alone: its id for [`Out::Forget`](crate::Out::Forget).
    pub alone: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Downloads {
    /// Somebody has asked for it.
    pub looked: bool,
    pub state: Net,
    pub files: Vec<Found>,
}

/// Something among the player's downloads that we can use.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Found {
    pub path: PathBuf,
    pub name: String,
    /// "Maps for The Settlers II", ready to read.
    pub what: String,
    pub tag: String,
    /// The source it is probably from.
    pub source: Option<String>,
    pub bytes: u64,
    /// It has been taken in.
    pub here: bool,
}

/// The land of the map that is open.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Land {
    pub spots: Arc<Spots>,
    /// For [`Picture::Land`].
    pub picture: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Local {
    pub seat: usize,
    pub name: String,
    pub device: Device,
}

/// The game "Continue" goes on with.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Last {
    /// Campaign or map.
    pub title: String,
    /// Mission, time, date.
    pub note: String,
    /// Id of the save with the picture.
    pub save: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Save {
    /// Unique, stays the same.
    pub id: String,
    pub name: String,
    pub map: String,
    pub games: Vec<GameId>,
    /// Date and time as people here write them.
    pub when: String,
    pub seconds: u64,
    pub auto: bool,
    /// Of a network game: it can be hosted again.
    pub network: bool,
    /// On another machine of the player's.
    pub elsewhere: bool,
    /// Another build of the program on this machine has written it, called like this. It can be
    /// loaded and deleted; whoever saves gets one of their own.
    pub build: Option<String>,
    /// Why it cannot be loaded.
    pub broken: Option<String>,
    /// Of the map it is from, if that is here.
    pub picture: Option<Picture>,
    /// Somebody cheated in the match.
    pub cheated: bool,
    /// So many play in it; 0: nobody knows.
    pub players: u8,
    /// Of a match that was left without saving it: it stands before all others.
    pub unsaved: bool,
    /// The match itself with all that was played of it, and not what somebody has saved of it once. What can be
    /// watched of it is the [`Replay`] with the same id.
    pub whole: bool,
    /// So many files has it besides, with how it went before somebody went back. They go with it.
    pub courses: usize,
    /// Seconds since 1970, to compare them.
    pub written: u64,
    /// What the rules of the match are called. (Older ones do not say it.)
    pub rules: Option<RulesName>,
    /// Of a secret match: only somebody of every team together can open it.
    pub secret: bool,
}

/// What somebody says who was about to leave the match below the pages.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Away {
    /// They play on.
    Stay,
    Leave,
    /// Save it, and then leave.
    Save,
}

/// The savegames of the match below the pages (page `saving`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Saving {
    /// The games that are played in it; empty: savegames of all games are shown.
    pub games: Vec<GameId>,
    /// It is played in a network: its savegames are those of network games.
    pub network: bool,
    /// Another one can take its place.
    pub can_load: bool,
    /// As savegames name its map: those of the same one come first.
    pub map: String,
    /// The name of a new one, if nobody types another. Empty: it cannot be saved.
    pub name: String,
    /// What is lost when another one is loaded; empty: nothing worth a question.
    pub lost: String,
    /// So long it has been played.
    pub seconds: u64,
    /// Id of the [`Save`] that it writes itself. Empty: it has none.
    pub file: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Replay {
    pub id: String,
    pub name: String,
    pub map: String,
    pub games: Vec<GameId>,
    pub when: String,
    pub seconds: u64,
    pub network: bool,
    pub players: Vec<String>,
    /// Never deleted to make room.
    pub kept: bool,
    /// As in [`Save`].
    pub picture: Option<Picture>,
    /// Another release made it, and only that one can show it.
    pub needs: Option<Needs>,
    /// When the match began that people played on from (empty: nobody knows), and the seconds
    /// into it.
    pub parent: Option<(String, u64)>,
    pub still: Still,
    /// As in [`Save`].
    pub cheated: bool,
}

impl Replay {
    /// The match itself can go on from it, whichever release made it. (With others it does so from its
    /// savegame.)
    pub fn goes_on(&self) -> bool {
        !self.network && self.still == Still::Over
    }
}

/// A replay shows what the match hides from its players.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Still {
    #[default]
    Over,
    /// The match is being played at this machine right now: nobody can watch it yet.
    Here,
    /// It was left before its end. Whoever watches it cannot go back into the match.
    Left,
    /// It is a secret match that is not decided as far as this machine knows: nobody can watch it.
    Secret,
}

impl Still {
    /// It can be watched.
    pub fn opens(self) -> bool {
        !matches!(self, Still::Here | Still::Secret)
    }
}

/// A match or a replay is of a release whose rules or messages are not ours.
#[derive(Clone, Debug, PartialEq)]
pub struct Needs {
    /// That release.
    pub version: String,
    pub way: Way,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Way {
    /// It can be brought here, beside this one (`Out::OtherRelease`).
    Fetch,
    /// It is here already.
    Here,
    /// It is the newer version that this program is about to get anyway: to stay, not beside it.
    Update,
    /// There is no way from here: what to do instead, ready to read.
    Instead(String),
}

/// Who may join a match.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Door {
    #[default]
    Here,
    /// Everybody in the local network, and whoever knows the address.
    Lan,
    Friends,
    Public,
    /// Only with its code.
    Code,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Lobby {
    pub door: Door,
    pub state: Net,
    pub code: Option<String>,
    pub address: Option<String>,
    /// Name and line, the newest last.
    pub chat: Vec<(String, String)>,
    pub may_chat: bool,
    /// How it is with the other machines, by their number in the setup;
    /// whoever is missing is there.
    pub stands: Vec<(u32, Stand)>,
    /// Since when their first people have an account ([`Friend::since`]), by number, too.
    pub since: Vec<(u32, String)>,
    /// The host has left the page of the match to look for something else to
    /// play. The room stays open meanwhile.
    pub chooses: bool,
    /// What a guest needs if the setup says that the rules here are others (`Problem::Release`).
    pub needs: Option<Needs>,
}

/// How far something with a network behind it is.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Net {
    #[default]
    Ready,
    Busy,
    Failed(String),
}

/// A tab of the page `options`: `page-options-tab-<name>`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct OptTab {
    /// `general`, `match`, or the tag of a game.
    pub name: String,
    /// What it shows at first: headings (`page-options-<heading>`, none for an empty one), and keys of
    /// options or names of [`World::together`].
    pub first: Vec<(String, Vec<String>)>,
    /// More that is here, whatever games it is for. All other options stand in the groups of their
    /// games, those of all games in `general`.
    pub more: Vec<String>,
}

/// An option. Its name is the text `opt-<key>`, its help (one or two sentences) `opt-<key>-desc`
/// (`_` in keys becomes `-`).
#[derive(Clone, Debug, PartialEq)]
pub struct Opt {
    pub key: String,
    /// Text key of the category (`optcat-sound`); categories appear in the
    /// order in which they come first.
    pub category: String,
    /// Empty: all games.
    pub games: Vec<GameId>,
    pub kind: OptKind,
    /// In the three built-in presets. `None`: a setting of this machine that
    /// belongs to no preset; then `value` counts.
    pub presets: Option<[i32; 3]>,
    pub value: i32,
    /// The same for everybody in a match: the host's counts.
    pub rule: bool,
    /// The lobby shows it too.
    pub lobby: bool,
    /// Counts from the next start.
    pub restart: bool,
    /// Why nobody can change it now.
    pub off: Option<String>,
    /// The source with the pictures it needs, if they are not here: pressing
    /// the option shows how to get them.
    pub lacks: Option<String>,
    /// For a choice of peoples: whom each value names. They are chosen by their pictures.
    pub peoples: Vec<Option<Tribe>>,
    /// For a choice whose values are seen in another order than they are counted, or not in all games:
    /// each value with the games that have it (none: all).
    pub row: Vec<(i32, Vec<GameId>)>,
}

impl Opt {
    /// The values of a choice one after the other, in a match of this game (`""`: of any).
    pub fn values(&self, game: &str) -> Vec<i32> {
        let has = |of: &[GameId]| of.is_empty() || game.is_empty() || of.iter().any(|g| tag(*g) == game);
        match &self.kind {
            OptKind::Choice(all) if self.row.is_empty() => (0..all.len() as i32).collect(),
            OptKind::Choice(_) => self.row.iter().filter(|r| has(&r.1)).map(|r| r.0).collect(),
            _ => Vec::new(),
        }
    }

    /// What a value comes to there: one that this game does not have is as in the original.
    pub fn in_game(&self, value: i32, game: &str) -> i32 {
        if self.row.is_empty() || self.values(game).contains(&value) { value } else { 0 }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum OptKind {
    Switch,
    Choice(Vec<Named>),
    Amount { from: i32, to: i32, step: i32, unit: String },
}

/// A name for ever and what people read: a text key, or ready text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Named {
    pub id: String,
    pub text: Text,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Text {
    Key(String),
    Is(String),
}

impl Named {
    pub fn key(id: &str, key: &str) -> Named {
        Named { id: id.into(), text: Text::Key(key.into()) }
    }

    pub fn is(id: &str, text: &str) -> Named {
        Named { id: id.into(), text: Text::Is(text.into()) }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Preset {
    /// `vanilla`, `vanilla-plus`, `recommended`, one of `wusel_options::balances`,
    /// `wusel_options::working_id`, or anything unique.
    pub id: String,
    /// Built-in ones have the texts `preset-<id>` and `preset-<id>-desc`.
    pub name: String,
    pub author: String,
    pub description: String,
    pub built_in: bool,
    /// A built-in one with a balance that others made: the day this version of it is from, as people
    /// write it.
    pub since: String,
    /// It stays with this version, whatever is newer: there are many of them.
    pub stays: bool,
    /// 0 to 2: what counts for options it does not name.
    pub base: usize,
    /// What is not as in its base; see [`set`](Preset::set).
    pub values: BTreeMap<String, i32>,
    /// By game (`s2`), or as a game of a later version is called.
    pub numbers: BTreeMap<String, Changes>,
    /// What this version does not know, from a text or a file: kept and passed on.
    pub unknown: Map<String, Value>,
    /// What people here did with it: [`Out::KeepMarks`](crate::Out::KeepMarks).
    pub mark: Mark,
    /// What the pages have worked out about it.
    pub facts: Kept,
}

impl Preset {
    fn usual(&self, o: &Opt) -> i32 {
        o.presets.map_or(o.value, |p| p[self.base.min(2)])
    }

    pub fn value(&self, o: &Opt) -> i32 {
        self.values.get(&o.key).map_or_else(|| self.usual(o), |v| o.kind.limit(*v))
    }

    pub fn set(&mut self, o: &Opt, value: i32) {
        if value == self.usual(o) {
            self.values.remove(&o.key);
        } else {
            self.values.insert(o.key.clone(), value);
        }
        // the player's own word is stronger than one this version did not understand
        if let Some(Value::Object(unknown)) = self.unknown.get_mut("values") {
            unknown.remove(&o.key);
        }
    }
}

impl OptKind {
    pub fn limit(&self, v: i32) -> i32 {
        match self {
            OptKind::Switch => v.clamp(0, 1),
            OptKind::Choice(c) => v.clamp(0, c.len().saturating_sub(1) as i32),
            OptKind::Amount { from, to, .. } => v.clamp(*from, (*to).max(*from)),
        }
    }
}

/// The numbers of one game's buildings and units.
#[derive(Clone, Debug, Default)]
pub struct Numbers {
    pub tag: String,
    pub stats: Vec<Stat>,
    /// Their numbers, see [`wusel_match::setup::Tribe`].
    pub tribes: Vec<u8>,
    /// What a subject is called, by [`Stat::of`], or by `building:Woodcutter`
    /// where a building and a unit have the same name. Without one the name
    /// itself is shown in a readable way.
    pub titles: HashMap<String, String>,
    /// The same for [`Stat::field`], such as `cost.boards`. Else the text
    /// `stat-cost-boards`.
    pub fields: HashMap<String, String>,
    /// What a number means: `wusel_catalog::numbers::Words::helps`.
    pub helps: HashMap<String, String>,
    /// Options ([`Opt::key`]) that give the game other usual numbers, each with
    /// those that differ.
    pub bases: Vec<(String, Changes)>,
    /// Which of them [`Numbers::stats`] has now, and what it had at first.
    pub on: Vec<bool>,
    pub usual: Vec<i32>,
    /// The balance (`wusel_options::balances`) that [`Numbers::stats`] has now; 0: none.
    pub balance: i32,
}

impl Numbers {
    pub(crate) fn help(&self, s: &Stat) -> Option<&str> {
        wusel_catalog::numbers::help_of(&self.helps, s)
    }

    /// Makes the numbers of those bases that are `on` the usual ones, and those of a balance on
    /// top of them. False if they were already.
    pub(crate) fn choose_bases(&mut self, on: Vec<bool>, balance: i32) -> bool {
        if (self.bases.is_empty() || on == self.on) && balance == self.balance {
            return false;
        }
        if self.usual.len() != self.stats.len() {
            self.usual = self.stats.iter().map(|s| s.original).collect();
        }
        self.on = on;
        for at in 0..self.stats.len() {
            self.stats[at].original = self.usual_with(at, balance);
        }
        self.balance = balance;
        true
    }

    /// What the number at this place is with a balance (0: none) as long as nobody changes it.
    pub(crate) fn usual_with(&self, at: usize, balance: i32) -> i32 {
        let first = self.usual.get(at).copied().unwrap_or(self.stats[at].original);
        let mut s = Stat { original: first, ..self.stats[at].clone() };
        for ((_, base), _) in self.bases.iter().zip(&self.on).filter(|(_, on)| **on) {
            s.original = base.value(&s);
        }
        let balance = wusel_options::balances::find(&self.tag, balance).filter(|_| s.unit != Unit::Balance);
        balance.map_or(s.original, |b| b.changes.value(&s))
    }
}

/// Two armies that fight many times.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Fights {
    pub tally: wusel_match::duel::Tally,
    pub all: u32,
    /// Nothing more comes.
    pub over: bool,
}

/// For the page `chains`.
#[derive(Clone, Debug, Default)]
pub struct Chains {
    /// Those of a running match, the player's own first. Empty: all tribes of the games that are
    /// here.
    pub tribes: Vec<Tribe>,
    /// Each tribe once, see `Out::Economy`.
    pub known: Vec<Known>,
    /// What is played with the pictures of other games, each with a number for the choice: with
    /// another one the pictures are others.
    pub dressed: Vec<(GameId, Subject, u32)>,
}

/// What a tribe makes of what.
#[derive(Clone, Debug)]
pub struct Known {
    pub tribe: Tribe,
    /// `None`: its files cannot be read.
    pub economy: Option<Arc<Economy>>,
    /// What things are called: `building:MILL`, `good:FLOUR`, `unit:MILLER`. Without one the
    /// name itself is shown in a readable way.
    pub names: Arc<HashMap<String, String>>,
}

impl Chains {
    /// In the place of what was known before.
    pub fn learn(&mut self, new: Known) {
        self.known.retain(|k| k.tribe != new.tribe);
        self.known.push(new);
    }
}

/// What somebody in a match can look up, for the page `help`. Buildings and goods are in
/// [`World::chains`], whose first tribe is the player's, and keys in [`World::controls`].
#[derive(Clone, Debug, Default)]
pub struct Lookup {
    /// The game they play, `s4`: its keys count.
    pub game: String,
    /// The name of the window or page that was open.
    pub open: String,
    /// What was on the screen, in the order of reading; first what they pointed at.
    pub seen: Vec<Sight>,
    /// They pointed at the first of [`Self::seen`].
    pub pointed: bool,
    /// The kind of building (its name in the rules) whose window was open.
    pub house: Option<String>,
    /// Titles (or nothing) and texts.
    pub goal: Vec<(String, String)>,
    /// That is a goal of its own, as in a mission: not the one that every match has.
    pub own_goal: bool,
    /// What the map or the mission is called.
    pub map: String,
    /// The options of the match that are not as in the original, as in [`Preset::value`].
    pub rules: Vec<(String, i32)>,
    /// Of every game in the match, for the tribes in it, and what is changed.
    pub numbers: Vec<(Numbers, Changes)>,
    pub tables: Vec<Table>,
    /// The game came with a manual that can be opened here.
    pub manual: bool,
}

/// Something that can be pressed in the match.
#[derive(Clone, Debug, Default)]
pub struct Sight {
    pub name: String,
    pub note: String,
    /// The client has its picture: [`Picture::Seen`] with its number.
    pub pictured: bool,
}

/// Numbers that belong together, ready to read.
#[derive(Clone, Debug, Default)]
pub struct Table {
    pub title: String,
    pub text: String,
    pub lines: Vec<(String, String)>,
}

/// Something a key or button does.
#[derive(Clone, Debug, Default)]
pub struct Control {
    pub id: String,
    /// Text key of the context.
    pub group: String,
    pub name: String,
    pub keys: Vec<Vec<Icon>>,
    pub buttons: Vec<Vec<Icon>>,
    /// The same in words.
    pub words: [String; 2],
    /// Only a controller can do this.
    pub only_pad: bool,
    pub changed: bool,
    /// What else has the same key, ready to read.
    pub clash: Option<String>,
    /// All games have it, and this line is about one of them: it comes last.
    pub common: bool,
    /// The games that have another key for what is one line for all.
    pub others: Option<String>,
}

/// How it is with the service for matches over the internet.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Service {
    /// This program has none, only the local network.
    #[default]
    None,
    /// Nobody here has said yet that they want it: `Menu::ask_online` asks them. `about` says who
    /// runs it and what goes there; `name` is what they could be called there, if it asks for one.
    New { about: String, name: Option<String> },
    On,
    /// Switched off (the option `online_service`).
    Off,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Online {
    /// The one for matches over the internet.
    pub service: Service,
    pub state: Net,
    pub rooms: Vec<Room>,
    pub friends: Vec<Friend>,
    /// Id and name.
    pub incoming: Vec<(String, String)>,
    pub outgoing: Vec<(String, String)>,
    /// The month in which the account of somebody who asks was made ([`Friend::since`]), by name.
    pub since: std::collections::BTreeMap<String, String>,
    pub friend_code: Option<String>,
    /// What friends see of whoever plays here; `None`: the service has no such thing.
    pub seen: Option<Seen>,
    pub account: Option<Account>,
    pub ladders: Vec<Ladder>,
    /// Looking for somebody to play a rated match: how many do.
    pub seeking: Option<(GameId, u32)>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Room {
    pub id: String,
    pub name: String,
    pub map: String,
    /// All games whose files are needed, the map's first.
    pub games: Vec<GameId>,
    pub players: u32,
    pub most: u32,
    pub version: String,
    pub lan: bool,
    pub friends: bool,
    pub modded: bool,
    pub watchable: bool,
    pub running: bool,
    /// People watch a replay together there: `players` are those who watch.
    pub replay: bool,
    /// The rules of the match allow cheats.
    pub cheats: bool,
    /// Only another release can take part.
    pub needs: Option<Needs>,
    /// Who is there, the host first, and since when each has an account ([`Friend::since`]).
    pub people: Vec<(String, String)>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Friend {
    pub id: String,
    pub name: String,
    /// The month in which the account was made, as it stands after "since"; empty: not known.
    pub since: String,
    pub state: Presence,
    /// There, but nobody should expect a quick answer.
    pub away: bool,
}

/// What somebody lets their friends see of them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Seen {
    #[default]
    Online,
    /// Friends need not expect a quick answer.
    Away,
    /// Friends see them as offline.
    Invisible,
}

impl Seen {
    pub const ALL: [Self; 3] = [Self::Online, Self::Away, Self::Invisible];

    pub fn word(self) -> &'static str {
        match self {
            Self::Online => "online",
            Self::Away => "away",
            Self::Invisible => "invisible",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Presence {
    Offline,
    Online,
    /// Plays something else.
    Elsewhere(String),
    Here,
    /// In a match one may join.
    In(Room),
}

/// Who is signed in at a service.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Account {
    pub names: Vec<String>,
    pub at: usize,
    /// Whether saves and progress are in the account as well; `None`: it cannot have them.
    pub keeps: Option<Keeps>,
    /// It has no name yet, or not the one it wanted: until then nothing can be kept there.
    pub nameless: Option<Nameless>,
}

/// What somebody without a name is asked, as in [`Service::New`].
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Nameless {
    pub about: String,
    /// The one to offer.
    pub name: String,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Keeps {
    pub on: bool,
    /// It did not take everything.
    pub full: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Ladder {
    pub game: GameId,
    /// Place and rating of the player.
    pub own: Option<(u32, i32)>,
    pub rows: Vec<Rung>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Rung {
    pub name: String,
    pub rating: i32,
    pub won: u32,
    pub played: u32,
}

/// Something to load: a map or campaign of the community, or the files of a
/// free game.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Offer {
    pub id: String,
    pub kind: OfferKind,
    pub title: String,
    pub authors: Vec<String>,
    /// The part of its collection it is in, and who put that together.
    pub group: String,
    pub collector: Option<String>,
    /// `s1` to `s4`, `wl`.
    pub tag: String,
    /// Of a campaign.
    pub missions: u32,
    pub players: u8,
    pub size: (u32, u32),
    /// As the list of installed maps counts it.
    pub class: Option<SizeClass>,
    pub single_player: bool,
    pub scripted: bool,
    /// Made by chance, the same for everybody.
    pub random: bool,
    /// `2024-04-26`, if anybody says.
    pub date: Option<String>,
    pub text: String,
    /// Name of the site, and the page of this map there.
    pub site: String,
    pub page: String,
    /// Id of the [`Source`] with that site: a file handed over is from there.
    pub from: Option<String>,
    /// It can be loaded here with one press; else only on its page.
    pub press: bool,
    pub licence: Option<String>,
    /// Where the source of it is, if the licence wants that said.
    pub source: Option<String>,
    pub bytes: u64,
    /// There is a picture of it.
    pub drawn: bool,
    pub state: OfferState,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum OfferKind {
    #[default]
    Map,
    Campaign,
    /// Tribes, worlds, graphics of a free game such as Widelands, or an
    /// add-on for it.
    Data,
    /// Pictures or models for a game that its own files do not have.
    Pictures,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub enum OfferState {
    #[default]
    Away,
    /// Nobody has allowed us to load it: only its page can be opened.
    Linked,
    Loading(f32),
    /// Its map file; other things have none. `own`: files of the player that
    /// were found on this machine and are not ours to remove.
    Here { map: Option<PathBuf>, newer: bool, own: bool },
    Failed(String),
}

/// A computer player that somebody made in the game: numbers, a plan and
/// rules, no program.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Mind {
    /// [`wusel_match::ai::About::id`].
    pub id: String,
    pub name: String,
    pub author: String,
    pub text: String,
    pub tribes: Vec<Tribe>,
    /// How it always cheats, and from which level on.
    pub cheats: Vec<(u8, Cheat)>,
    /// Made here: it can be changed. Others can be copied.
    pub own: bool,
    /// What goes into a shared text (`wusel_share::Kind::Ai`).
    pub recipe: Value,
}

/// The random map generator, described by itself.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Generator {
    /// Games there can be random maps for.
    pub games: Vec<GameId>,
    /// The settings of the game of the newest recipe.
    pub dials: Vec<Dial>,
    /// Ready-made settings for that game, only what differs from the usual
    /// values.
    pub presets: Vec<(Named, BTreeMap<String, Setting>)>,
    /// What the page of each game began with in earlier releases ([`crate::memory::BEGINNING`]).
    pub former: Vec<BTreeMap<String, Setting>>,
    /// The largest maps are too much for this device: its pages begin with less.
    pub modest: bool,
    pub state: Net,
    /// Counts up with every new picture.
    pub picture: u64,
    /// What came out: name and value, ready to read.
    pub facts: Vec<(String, String)>,
    /// What could not be done as it was asked for, a line for each.
    pub notes: Vec<String>,
    /// How equal the start places are, 0 to 100.
    pub fairness: Option<u8>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Dial {
    pub id: String,
    /// Text key of the group.
    pub group: String,
    pub name: Text,
    pub help: Text,
    pub kind: DialKind,
    pub usual: Setting,
    /// "Surprise me" leaves it alone until somebody says otherwise.
    pub kept: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum DialKind {
    Switch,
    Choice(Vec<Named>),
    Amount { from: i32, to: i32, step: i32, unit: String },
}

/// Choices by name: codes must work in later versions.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Setting {
    On(bool),
    Number(i32),
    Name(String),
}

/// What a random map is made from. How it becomes a text to share is the
/// generator's business.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Recipe {
    pub game: GameId,
    pub seed: String,
    /// Of the generator it was made with, 0 = the newest: a shared map stays
    /// the same map.
    pub version: u32,
    /// All settings of the game, also those with their usual value.
    pub values: BTreeMap<String, Setting>,
    /// A rough drawing the map follows, as the generator writes it.
    pub sketch: Option<String>,
}

impl Default for Recipe {
    fn default() -> Self {
        Recipe { game: GameId::S4, seed: String::new(), version: 0, values: BTreeMap::new(), sketch: None }
    }
}

/// A map in the editor.
#[derive(Clone, Debug, PartialEq)]
pub struct Recent {
    pub path: PathBuf,
    pub name: String,
    pub game: GameId,
    pub when: String,
    /// Left over from an editor that ended before it was saved.
    pub is_copy: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Honour {
    pub id: String,
    pub name: String,
    pub text: String,
    pub done: bool,
    pub progress: Option<f32>,
}

/// Somebody to thank, besides those this crate knows
/// ([`crate::thanks::ALL`]) and the authors of loaded maps.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Credit {
    pub name: String,
    pub text: String,
    pub page: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub enum Update {
    #[default]
    None,
    /// There is this version, and somebody has to say that it is to be loaded.
    There(String),
    /// How much of it is here (0 to 1).
    Loading(String, f32),
    /// This version starts next time.
    Ready(String),
    /// There is this version, but nothing can be written to where the program lies.
    Closed(String),
    /// There is this version, but no room for it: so many bytes are missing.
    Full(String, u64),
}

impl Update {
    /// The version that can take the place of this one.
    pub fn version(&self) -> Option<&str> {
        match self {
            Update::There(v) | Update::Loading(v, _) | Update::Ready(v) => Some(v),
            Update::None | Update::Closed(_) | Update::Full(..) => None,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Loading {
    pub title: String,
    pub tip: String,
    /// What the picture shows.
    pub picture: Option<Picture>,
    pub part: Option<f32>,
    pub can_stop: bool,
    /// A match with others begins: whoever wants to leave is asked first.
    pub begins: bool,
}

/// After a match.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Outcome {
    /// `None`: watched, or left.
    pub won: Option<bool>,
    pub title: String,
    pub text: String,
    pub seconds: u64,
    /// It still goes on, or it is a replay: this is how it stands.
    pub running: bool,
    /// Those who play together one after another; the winners first, then who lasted longest.
    pub players: Vec<Contender>,
    /// The second it was decided, if anybody knows.
    pub decided: Option<u32>,
    /// What the goal of the match counts, by player, if it had one of its own.
    pub goal: Option<(String, Vec<(u8, String)>)>,
    /// Their numbers now, and in the course of the match. Who has none there keeps them secret.
    pub courses: Vec<Course>,
    /// The same for the page `result`, which tells much more: all that is counted, in groups.
    pub groups: Vec<Figures>,
    /// The numbers of some are kept from those here until the match ends.
    pub secret: bool,
    /// The people here can go to any moment of it.
    pub rewatch: bool,
    /// The others play on in secret, and the people here, whose team is beaten, can see all of it 15 minutes later.
    /// `Some(false)`: not yet.
    pub later: Option<bool>,
    /// The campaign goes on.
    pub next: bool,
    pub again: bool,
    /// Id of its replay.
    pub replay: Option<String>,
    /// Its map, where anybody knows it.
    pub picture: Option<Picture>,
    /// Somebody cheated: it counts for nothing.
    pub cheated: bool,
}

/// Somebody who plays or played in a match.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Contender {
    pub number: u8,
    pub name: String,
    /// `gfx::player_color`
    pub color: u8,
    pub tribe: Option<Tribe>,
    /// 0: alone.
    pub team: u8,
    pub won: bool,
    /// The second they were out of it; 0: nobody knows when.
    pub out: Option<u32>,
    /// One of the people at this screen.
    pub here: bool,
}

/// The window with the statistics over a match.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Window {
    /// How far to the right and down in what is free, 0 to 1. `None`: in the middle, nobody has moved it.
    pub spot: Option<(f32, f32)>,
    /// While the match goes on: only the curves of one number, small enough to stay there while people play.
    pub small: bool,
    /// Where the small one is. `None`: at the right below, over what the game itself has at the lower edge.
    pub small_spot: Option<(f32, f32)>,
    /// How much of the height that is, 0 to 1.
    pub clear: f32,
    /// It opens at once in place of the small one of the game. `None`: there is no small one.
    pub always: Option<bool>,
}

/// Numbers that belong together, below each other.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Figures {
    pub name: String,
    pub all: Vec<Figure>,
    /// There are so many that only the one that is shown has its parts below it.
    pub folded: bool,
}

/// A number that a match counts for everybody.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Figure {
    /// The same in every match and language.
    pub key: &'static str,
    pub name: String,
    /// It is a part of the last one before it that is none.
    pub part: bool,
    /// It only grows, so that it can be told how much came in a minute.
    pub counts: bool,
    /// In percent: a team has the average.
    pub percent: bool,
    /// By player number: seconds since the start and the number then, whenever it changed, and how it
    /// is now. Whoever is missing keeps it secret, or their game does not count it.
    pub lines: Vec<(u8, Vec<(u32, u32)>)>,
    /// The same by team, for those whose players all keep theirs secret: what they have together.
    pub teams: Vec<(u8, Vec<(u32, u32)>)>,
}

/// A number of everybody in the course of the match.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Course {
    pub name: String,
    /// Over its column in the table; empty: the name.
    pub short: String,
    /// Behind every number: `%`.
    pub unit: &'static str,
    /// Those of a team can be added.
    pub sums: bool,
    /// Where the table has no room for all numbers, those with the highest go first; 0: never.
    pub spare: u8,
    /// Everybody's part of what all have together, in percent, one above the other. All lines
    /// have the same times then.
    pub shares: bool,
    /// What else is known about it.
    pub more: More,
    pub lines: Vec<Line>,
}

/// Another way to look at a number, one press away from its curves.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum More {
    #[default]
    Nothing,
    /// Curves again: shares of the whole, or how many in a minute.
    Course(Box<Course>),
    /// What it is made of now.
    Table(Score),
}

impl More {
    pub fn name(&self) -> Option<&str> {
        match self {
            More::Nothing => None,
            More::Course(c) => Some(&c.name),
            More::Table(t) => Some(&t.name),
        }
    }
}

/// A table of everybody.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Score {
    pub name: String,
    pub columns: Vec<String>,
    /// Player number, name, colour (`gfx::player_color`), a number for each column.
    pub rows: Vec<(u8, String, u8, Vec<u32>)>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Line {
    /// Player number, name, colour (`gfx::player_color`).
    pub who: (u8, String, u8),
    /// Seconds since the start, number.
    pub points: Vec<(u32, u32)>,
}

/// What a picture shows. The client makes it (and says so with
/// `Ui::picture`).
#[derive(Clone, Debug, PartialEq)]
pub enum Picture {
    /// The land of a campaign, for places on it, and those of its missions that are won.
    Campaign(String, Vec<String>),
    /// The sign of a people on its colour, by the names of `wusel_drawings::emblems`.
    Emblem(&'static str),
    /// Of a campaign, by its id: what the game itself has painted of that, from its files; where it
    /// has nothing this emblem.
    Painting(String, &'static str),
    /// Campaign, mission.
    Mission(String, String),
    /// The same with everybody's place on it.
    Briefing(String, String),
    Map(PathBuf),
    /// The same with more pixels, for the one card that shows the map of the match.
    MapLarge(PathBuf),
    /// The map of the match several times side by side, whole and without borders
    /// (`wusel_catalog::Ground::whole`).
    Repeated {
        /// `Setup::map`
        map: String,
        /// Where this machine has it; `None`: it is the map that is open.
        path: Option<PathBuf>,
        across: u16,
        down: u16,
        mirrored: bool,
    },
    /// The map that is open, whole and without borders (`wusel_catalog::whole`), as `Land::picture`
    /// counts them.
    Land(u64),
    /// `Offer::id`.
    Offer(String),
    Save(String),
    Replay(String),
    /// Game (`s2`), its number for the tribe if one is chosen, what kind of thing, name in the
    /// rules ([`Stat::of`]).
    Subject(String, Option<u8>, Subject, String),
    /// The same in the pictures of other games, for whoever plays with them; the number of the
    /// tribe is known. Last the number of the choice, see [`Chains::dressed`].
    Dressed(String, u8, Subject, String, u32),
    Tribe(Tribe),
    /// The map of the generator, `Generator::picture`.
    Generated(u64),
    /// How the parts of a map repeat: game (`s2`), and one of the choices of the generator's setting
    /// `symmetry` (`wusel_map::pattern`).
    Symmetry(String, String),
    Honour(String),
    /// A game (`s2`) from the player's own files: the icon of their edition, or its name as it writes it
    /// itself.
    Game(String),
    /// Our own sign for it ([`crate::choice::drawing`]); `false`: the game is not here.
    Sign(String, bool),
    /// What was seen in the match: the number in [`Lookup::seen`]. The client brings these along.
    Seen(usize),
    /// Of the report: what was on the screen when somebody asked for it.
    Report,
    /// The same piece of land on each ground of Settlers IV, by the values of the option `ground_set`.
    Ground(u8),
    /// What the map does while the mouse pulls it: it goes with the mouse, or against it.
    Drag(bool),
}

impl Picture {
    /// What a page calls it.
    pub fn id(&self) -> wusel_ui::draw::Pic {
        wusel_ui::node::id(&format!("{self:?}"))
    }

    /// Nothing makes the others yet: pages leave their place out.
    pub fn is_made(&self) -> bool {
        use Picture::*;
        match self {
            Campaign(..) | Emblem(_) | Painting(..) | Mission(..) | Briefing(..) | Map(_) | MapLarge(_) | Repeated { .. } | Land(_) | Offer(_) | Generated(_) | Symmetry(..) => true,
            Save(_) | Replay(_) | Tribe(_) | Seen(_) | Game(_) | Sign(..) | Picture::Report | Ground(_) | Drag(_) => true,
            Subject(_, _, kind, _) | Dressed(_, _, kind, ..) => matches!(kind, self::Subject::Building | self::Subject::Unit | self::Subject::Good),
            Honour(_) => false,
        }
    }

    /// The game whose files it is made from, if it needs a certain one.
    pub fn game(&self) -> Option<&str> {
        match self {
            Picture::Tribe(t) => Some(tag(t.home().game)),
            Picture::Subject(game, ..) | Picture::Dressed(game, ..) | Picture::Game(game) => Some(game),
            Picture::Ground(_) => Some("s4"),
            _ => None,
        }
    }
}

pub fn tag(g: GameId) -> &'static str {
    match g {
        GameId::S1 => "s1",
        GameId::S2 => "s2",
        GameId::S3 => "s3",
        GameId::S4 => "s4",
        GameId::Wl => "wl",
    }
}

/// The option that brings Widelands into the menu, see [`World::offers`].
pub(crate) const WIDELANDS: &str = "widelands";

/// Games that are still being tried out as a whole: a flask and the word stand beside them where one
/// chooses a game, in the room of a match and at whoever plays one of their tribes. Nothing of them is
/// hidden for that. This table is the one place that decides it. (What is tried out when games are
/// mixed has its flask whatever stands here.)
const ON_TRIAL: [(GameId, bool); 5] = [(GameId::S1, false), (GameId::S2, false), (GameId::S3, false), (GameId::S4, false), (GameId::Wl, true)];

/// Whether a whole game is still being tried out.
pub fn is_on_trial(g: GameId) -> bool {
    ON_TRIAL.contains(&(g, true))
}

/// `s4-1`: the Vikings of Settlers IV.
pub fn tribe_tag(t: wusel_match::setup::Tribe) -> String {
    let t = t.home();
    format!("{}-{}", tag(t.game), t.number)
}

pub fn badge(tag: &str) -> &'static str {
    match tag {
        "s1" => "I",
        "s2" => "II",
        "s3" => "III",
        "s4" => "IV",
        "wl" => "W",
        _ => "",
    }
}

/// `1:02:03`, `4:05`.
pub fn clock(seconds: u64) -> String {
    let (h, m, s) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    if h > 0 { format!("{h}:{m:02}:{s:02}") } else { format!("{m}:{s:02}") }
}

impl World {
    /// `result` tells how the match below stands, and it goes on.
    pub fn is_running(&self) -> bool {
        self.over.is_some() && self.ended.is_none() && self.result.as_ref().is_some_and(|r| r.running)
    }

    /// Whether every map that is here is in the list.
    pub fn knows_maps(&self) -> bool {
        self.maps_done || self.maps_listed
    }

    /// The page with the first questions: which game and whose interface, or without a game only how
    /// somebody wants to play.
    pub fn questions(&self) -> &'static str {
        if self.at_hand().next().is_some() { "games" } else { "welcome" }
    }

    /// The only game here with a menu of its own: nobody is asked which one they want. (Widelands is no
    /// choice beside another one.)
    pub fn only_one(&self) -> Option<GameId> {
        let (free, here): (Vec<_>, Vec<_>) = self.at_hand().partition(|g| *g == GameId::Wl);
        match &here[..] {
            [] => free.first().copied(),
            [one] => Some(*one),
            _ => None,
        }
    }

    /// Somebody can have a new version now that was not there when they came.
    pub fn is_new(&self) -> bool {
        self.update_came && matches!(self.update, Update::Ready(_) | Update::There(_))
    }

    /// There is something new that nobody has read.
    pub fn is_unread(&self) -> bool {
        self.news.iter().any(|n| n.new)
    }

    pub fn installed(&self, tag: &str) -> bool {
        self.games.iter().any(|g| g.tag == tag && g.folder.is_some() && g.problem.is_none())
    }

    /// Whether the menu speaks of this game at all. Widelands is an add-on: only whoever has switched it
    /// on (the option `widelands`) sees it, or whoever is in a match of it. Every list of games asks here;
    /// what somebody opens (a savegame, a room, a shared match) does not, and neither does a match of
    /// Settlers II, which can always have its economy.
    pub fn offers(&self, tag: &str) -> bool {
        let on = || self.options.iter().all(|o| o.key != WIDELANDS || o.value != 0);
        tag != self::tag(GameId::Wl) || self.over == Some(GameId::Wl) || on()
    }

    /// Something of these games is to be seen: of one that is offered, or of all of them (none named).
    pub fn offers_any(&self, games: &[GameId]) -> bool {
        games.is_empty() || games.iter().any(|g| self.offers(tag(*g)))
    }

    /// The games that are offered and whose files are here.
    pub fn have(&self) -> Vec<GameId> {
        self.can_play().into_iter().filter(|g| self.offers(tag(*g))).collect()
    }

    /// The games whose files are here, offered or not: what others hear of this machine.
    pub fn can_play(&self) -> Vec<GameId> {
        GameId::ALL.into_iter().filter(|g| self.installed(tag(*g))).collect()
    }

    /// Those of them with a menu of their own.
    fn at_hand(&self) -> impl Iterator<Item = GameId> + '_ {
        self.originals.iter().copied().filter(|g| self.installed(tag(*g)) && self.offers(tag(*g)))
    }

    /// The menu of one game also has the campaigns, maps and tribes of the others (the option
    /// `guests`).
    pub fn has_guests(&self) -> bool {
        self.only.is_some() && self.options.iter().any(|o| o.key == "guests" && o.value != 0)
    }

    /// The one game whose things are shown; `None`: those of all.
    pub fn alone(&self) -> Option<GameId> {
        self.only.filter(|_| !self.has_guests())
    }

    pub fn host(&self) -> bool {
        self.machine == 0
    }

    /// Others take part, or may.
    pub fn together(&self) -> bool {
        self.machine != 0 || self.lobby.door != Door::Here
    }
}

/// The pictures of the grounds of Settlers IV ([`Picture::Ground`]). Nobody is asked which one they want
/// to see without them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Grounds {
    /// Nobody has asked for them.
    #[default]
    Away,
    /// They are being made.
    Coming,
    There,
    /// They cannot be made here.
    Never,
}

/// What a version of the program brought.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct News {
    pub version: String,
    /// As people here write it; empty: not known.
    pub date: String,
    /// As they are to be read, with the dots before the points of a list.
    pub lines: Vec<String>,
    /// The same by what it is about; empty: to be found in the lines.
    pub changes: Vec<crate::telling::Change>,
    /// The player has not seen it yet.
    pub new: bool,
}
