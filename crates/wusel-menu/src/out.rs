// SPDX-License-Identifier: GPL-3.0-or-later

//! What the client has to do.

use crate::world::{Away, Board, Door, Mark, Memory, Mind, MyStart, Plan, Preset, Recipe};
use std::collections::BTreeSet;
use std::path::PathBuf;
use wusel_mapkeys::MapKey;
use wusel_catalog::campaigns::Difficulty;
use wusel_match::{
    GameId,
    duel::{Army, Place},
    season::{Entry, List},
    setup::{Setup, Tribe, Wish},
};

/// What another release is needed for.
#[derive(Clone, Debug, PartialEq)]
pub enum Errand {
    /// Id of a room.
    Room(String),
    /// A code or an address.
    Code(String),
    /// The room this machine is in.
    Lobby,
    /// Id of a replay.
    Replay(String),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Out {
    // ---- matches ----
    /// Go on with `World::last`.
    Continue,
    Mission { campaign: String, mission: String, difficulty: Option<Difficulty> },
    /// Read this map and answer with `Menu::map_opened`.
    OpenMap { game: GameId, path: PathBuf, name: String },
    /// The same with a random map of an original: there is no file. `teams`: into so many the
    /// players are divided ([`MapKey::teams`]), 0 for none.
    OpenKey { key: MapKey, teams: u8 },
    /// The same with a campaign's mission, to play it with others
    /// (`Setup::set_campaign`).
    OpenMission { campaign: String, mission: String, difficulty: Option<Difficulty> },
    /// Read the briefing of this mission aloud (campaign, mission: `Mission::speech`) without music;
    /// `None`: be silent. `World::speaking` says how it is.
    Speak(Option<(String, String)>),
    /// These missions can be played from now on, although nobody has won what leads to them.
    /// `World::progress` says so already.
    OpenAnyway { campaign: String, missions: Vec<String> },
    /// The same with the map of the generator.
    OpenGenerated(Recipe),
    /// Where people can begin on the map that is open: answer with `Menu::land`.
    Land,
    /// Begin. All tribes are drawn; `Setup::begin` can take it as it is.
    Start(Box<Setup>),
    /// The same, with the panel for whoever tries things in it (alone).
    Simulate(Box<Setup>),
    /// The same as a test match: all land is seen, and at the place of whoever sits here there is a
    /// computer player, too. They can give orders all the same.
    TestMatch(Box<Setup>),
    /// Let these armies fight so many times by the rules in force, beside the pages: how it stands
    /// goes to `World::duel`.
    Duel { armies: Box<[Army; 2]>, place: Place, runs: u32 },
    /// Nobody wants to know any more.
    EndDuel,
    /// The best lists.
    Season(SeasonStep),
    /// The host changed the match: tell the guests, and keep it for next time.
    Setup(Box<Setup>),
    /// A guest wants something: send it to the host.
    Wish(Wish),
    /// Who may join from now on; `Here`: close the room, or leave the host's.
    Door(Door),
    Say(String),
    // ---- other people's matches ----
    /// Look for rooms and friends while `true`.
    Look(bool),
    /// Id of a room. When it worked, fill `World::setup` and `machine` and
    /// call `Menu::open(ui, "free")`; else `Menu::error`.
    Join(String),
    /// A code or an address.
    JoinCode(String),
    Watch(String),
    /// Bring this release here if it is not yet, beside ours, and do it there (`Needs`). Show the
    /// page `loading` meanwhile.
    OtherRelease { version: String, errand: Errand },
    /// A rated match; `None`: stop looking.
    Seek(Option<GameId>),
    /// A name or friend code.
    AddFriend(String),
    AnswerFriend { id: String, yes: bool },
    RemoveFriend(String),
    /// What friends see of whoever plays here from now on (`Online::seen`).
    Seen(crate::world::Seen),
    /// Number in `Account::names`.
    Account(usize),
    /// A new account with this name, or the code of one on another machine. (With the code somebody
    /// who has not played over the internet yet says yes to that, too.)
    NewAccount(String),
    LinkAccount(String),
    /// Ask for a code with which another machine gets this account: `Menu::show_code`. Nobody but
    /// the people at the screen may read it: it goes into no log, report or file.
    ShowCode,
    /// Bring `Online::account` up to date: its page opens.
    LookAccount,
    /// Savegames and progress are in the account as well from now on, or not any more (`Keeps`).
    KeepSaves(bool),
    /// Delete what the account has of them, and switch it off.
    ForgetSaves,
    /// All savegames as a ZIP file into the player's downloads.
    ZipSaves,
    /// They want to play over the internet, under this name (empty: the one the service knows): open
    /// it, and say in `World::online` how it is then.
    GoOnline(String),
    // ---- savegames and replays ----
    Load(String),
    /// Host a saved network game: its players get their places back.
    HostSave(String),
    FetchSave(String),
    RenameSave { id: String, name: String },
    DeleteSave(String),
    /// The match under the pages, under this name; one of the same name is replaced.
    SaveMatch(String),
    WatchReplay(String),
    /// The same from this second on.
    WatchFrom(String, u32),
    /// The same, standing still shortly before its end: they play on from an earlier point.
    StartEarlier(String),
    /// The match behind the pages as a replay, from this second on (`Outcome::rewatch`).
    Rewatch(u32),
    /// Open a room in which everybody watches it together: show the page `loading` until it begins.
    ShowReplay { id: String, door: Door },
    /// The match goes on from a replay: back to that (`World::to_replay`).
    ToReplay,
    KeepReplay { id: String, keep: bool },
    RenameReplay { id: String, name: String },
    DeleteReplay(String),
    // ---- maps ----
    /// Read the description of a map and answer with `Menu::described`.
    Describe(PathBuf),
    /// What this tribe makes of what under the rules in force: put it into `World::chains` and
    /// call `Menu::refresh`.
    Economy(Tribe),
    ShowFolder(PathBuf),
    /// Away with this map, which lies in `World::maps_folder`.
    DeleteMap(PathBuf),
    /// Look for newer lists of maps by players; at most once a day unless `true`.
    Offers(bool),
    Download(String),
    StopDownload(String),
    Remove(String),
    /// Make a preview; the state goes to `World::generator`. Comes after every
    /// change: only the newest counts.
    Generate(Recipe),
    /// The same for a map the original's generator makes of this key; it goes to
    /// `World::generator`, too. Played on with `OpenKey`.
    MakeKey(MapKey),
    /// Other settings by chance, except those kept (by id): answer with
    /// `Menu::recipe`.
    Surprise(Recipe, BTreeSet<String>),
    /// The same map for another game, as far as it can be: answer with
    /// `Menu::recipe`.
    OtherGame(Recipe, GameId),
    /// Into the clipboard, as a text to share.
    CopyRecipe(Recipe),
    /// Somebody pasted such a text: read it and answer with
    /// `Menu::recipe_read`.
    ReadRecipe(serde_json::Value),
    /// Somebody wants to draw the sketch of this recipe: answer with
    /// `Menu::recipe`.
    Sketch(Recipe),
    EditMap(PathBuf),
    EditGenerated(Recipe),
    NewMap { game: GameId, width: u32, height: u32, players: u8, ground: String },
    /// The editor with an empty sheet, for a map of this kind.
    NewSketch { game: GameId, width: u32, height: u32, players: u8 },
    /// Look again which modes there are (`World::modes`), and refresh.
    Modes,
    // ---- computer players made here ----
    /// Open the editor for a new one, or for this one: answer with
    /// `Menu::insert`.
    NewMind,
    EditMind(String),
    CopyMind(String),
    DeleteMind(String),
    /// Somebody pasted the text of one: read it and answer with
    /// `Menu::mind_read`.
    ReadMind(serde_json::Value),
    /// Keep it.
    TakeMind(Box<Mind>),
    // ---- options ----
    /// A setting of this machine (`Opt::presets` is `None`). `World` has the
    /// new value already.
    Set { key: String, value: i32 },
    /// Write it. `World` has it already.
    SavePreset(Box<Preset>),
    /// Take it away, but keep it for some weeks with this id (nearly always its own). `None`: for ever,
    /// it goes on under another one.
    DeletePreset { id: String, kept: Option<String> },
    /// Bring back what was deleted, as `new`.
    RestorePreset { id: String, new: String },
    /// Stars, groups and when they were used, of all presets that have any: this is all there is.
    KeepMarks(Vec<(String, Mark)>),
    /// Write a text to share into a file of this name, where the player finds it.
    SaveText { name: String, text: String },
    /// It counts from now on.
    UsePreset(String),
    CampaignPreset(usize),
    /// The menu of this game is worn from now on, and the next time, too. `World::only` says so
    /// already.
    Original(GameId),
    /// Show the film this game begins with ([`GameFiles::intro`](crate::world::GameFiles::intro)).
    Intro(GameId),
    /// Show the film of this mission once more, before it or (`won`) after it (`Mission::films`).
    Film { campaign: String, mission: String, won: bool },
    /// Open the manual that came with this game ([`GameFiles::manual`](crate::world::GameFiles::manual)).
    Manual(GameId),
    /// Wait for a key or button and bind it to this control; put its id into
    /// `World::listening` meanwhile.
    Listen { id: String, pad: bool },
    /// Take all keys or buttons away.
    Unbind { id: String, pad: bool },
    ResetKey(String),
    /// Of one group, or all.
    ResetKeys(Option<String>),
    /// Those of the other program's file (`World::other_keys`).
    TakeKeys,
    /// Fill `World::first_day` anew.
    CountParts,
    /// Put these parts of it aside and start the program again.
    FirstDay(Vec<String>),
    /// The settings go because this release changes much (`World::starts_over`), and the program starts again.
    StartOver,
    /// Bring back what was put aside before ([`Aside`](crate::world::Aside), its id), and start again.
    BringBack(String),
    /// Show the system's window for folders (`s2`, `wl` …; empty: whatever is
    /// in there). If there is none, `Menu::type_folder` asks for it.
    ChooseFolder(String),
    /// The player typed one; empty: look for it again.
    Folder { tag: String, folder: String },
    /// This copy of the game (`World::copies`) from now on.
    UseCopy { tag: String, folder: PathBuf },
    /// Do not look for games in this folder any more.
    ForgetCopy(PathBuf),
    // ---- what the player has loaded ----
    /// Show the system's window for files, then do what `HandOver` does. With
    /// the source (`World::sources`) somebody was at.
    ChooseFile(Option<String>),
    /// The same for a folder with maps, graphics or a game.
    ChooseShelf(Option<String>),
    /// Find out what these files and folders are and take them in; tell how it
    /// went with `Menu::handed`. `copy`: also a folder, else it is read where
    /// it is.
    HandOver { files: Vec<PathBuf>, source: Option<String>, copy: bool },
    StopHanding,
    /// Do not look for the file of this source any more (`Source::waits`).
    StopWaiting(String),
    /// Look once through the player's downloads: `World::downloads`.
    LookInDownloads,
    /// Show what is there of this source in the game, or nothing of it.
    Switch { source: String, on: bool },
    /// Something handed over (its id) is a campaign, or is not.
    IsCampaign { id: String, yes: bool },
    /// Delete our copy of something handed over; a folder of the player's is
    /// only not read any more.
    Forget(String),
    /// Ask the system to let us see the files (`World::no_access`).
    AskAccess,
    Rescan,
    /// Somebody wants the help: keep a picture of what they see now (it goes with a report they may
    /// write from there), then call [`Menu::open_help`](crate::Menu::open_help).
    AskHelp,
    // ---- reports to the makers ----
    /// Somebody wants to report something: collect what goes with it, first of all a picture of what
    /// they see now, then fill `World::report` and open the page `report`.
    AskReport,
    SendReport(Box<Written>),
    /// These places on its picture are circled now: show it with them.
    Circle(Vec<Ring>),
    /// This one ([`MyReport::waits`](crate::world::MyReport::waits)) is not sent any more.
    DropReport(String),
    // ---- the next time ----
    /// Keep this for the next time the program runs: `World::memory`.
    Remember(Box<Memory>),
    /// Keep a match under its id. `World` has it already.
    SavePlan(Box<Plan>),
    /// Id of one that can go.
    DeletePlan(String),
    /// Keep what is set at the beginning of a match under its id. `World` has it already.
    SaveStart(Box<MyStart>),
    DeleteStart(String),
    // ---- people ----
    /// Whoever presses a button takes a seat of their own while `true`
    /// (`Seats::invite`); afterwards neither `open` nor, with one player, not `single`.
    Joining(bool),
    LeaveSeat(usize),
    // ---- the rest ----
    /// Open it in the browser.
    Web(String),
    /// Open the file of this source in the browser (`Source::browser`), or its
    /// page if nobody can say where the file is.
    Browser(String),
    Copy(String),
    /// Read the clipboard and answer with `Menu::pasted`.
    Paste,
    /// The answer to a question of the client's (`Menu::ask`).
    Answer { id: String, answer: usize, text: String },
    RestartNow,
    /// Copy everything of the player's beside the program and start again (`World::keeping`).
    KeepBeside,
    /// End here and begin again with the page `setup` (`World::keeping`).
    Install,
    /// The player has read what is new.
    NewsSeen,
    /// It has opened by itself: once is enough for this version, read or not.
    NewsTold,
    Welcomed,
    Extra,
    StopLoading,
    /// After a match.
    Next,
    Again,
    /// Of the match under the pages this player has had enough.
    GiveUp(u8),
    /// The match under the pages has ended (`World::ended`): away from it, or stay there.
    Ended { leave: bool },
    /// The window with the statistics is small from now on, or large (`world::Window::small`).
    WindowSmall(bool),
    /// It goes back to its usual place: the small one and the large one each to its own.
    WindowBack,
    /// It opens at once from now on, or the small one of the game does.
    WindowAlways(bool),
    /// Somebody was about to leave the match under the pages.
    Away(Away),
    /// Something for this player of the match below, one of `Somebody::tricks`; `debug`: the
    /// debug view, for whoever asks.
    Trick { player: u8, trick: String },
    /// Whether the first cheat of the match is to be done.
    Cheats(bool),
    /// What they say to cheats in a match with others.
    Vote(bool),
    /// This word is to stand in the line of the chat, for them to send.
    Type(String),
    /// Whether the land of the match is to be seen in 3D.
    Solid(bool),
    Quit,
    /// Past the page `update`: with the version that is here.
    PlayOld,
    /// Load the version of `World::update`.
    LoadUpdate,
    /// The program as its own setup (`World::installing`).
    Installing(SetupStep),
    /// Copies of the games in our own folder (`World::own_copies`).
    Own(OwnStep),
    /// Everything in one folder or file (`World::edition`).
    Edition(EditionStep),
    /// Where everything lies (`World::places`).
    Places(PlacesStep),
    /// Somebody was asked about the place where everything was before (`Keeping::old`); `true`: it
    /// may go.
    OldPlace(bool),
    /// Somebody was told that there is only one program now (`World::one`); `true`: the second one,
    /// which is installed, may go.
    One(bool),
    /// Somebody was told that their files of Settlers IV are not as we know them (`World::odd`); `true`: they go on with them,
    /// and the makers of the program are to hear which these are.
    OddTold(bool),
    /// Somebody opens the menu of this game for the first time: what the program does by itself for it may begin.
    Settling(GameId),
    /// And has gone on from there: nobody is asked about it again.
    Settled(GameId),
    /// Whoever plays has bought these games: our copies of them may be made.
    Confirmed(Vec<GameId>),
    /// They have gone on from the page that asks this: it does not come again by itself before they start the program the
    /// next time (`World::put_off`), also not after a match.
    PutOff,
    /// Load the finer pictures of Settlers IV (`finer`) or make our copy of the game, or not (`World::getting`).
    Fetch { finer: bool, on: bool },
    /// The answer to whether there shall be an icon on the desktop (`Keeping::asks_desktop`).
    DesktopIcon(bool),
}

/// What the page `seasons` asks for.
#[derive(Clone, Debug, PartialEq)]
pub enum SeasonStep {
    /// Somebody looks at this list: `World::season` shall be about it.
    Look(Board),
    /// Begin a match for a list: a map by its key, and the number of a tribe of Settlers IV.
    Play { map: String, list: List, tribe: u8 },
    /// Whether results go into the lists of everybody from now on.
    Enter(bool),
    /// Show the recording of this entry.
    Watch(Box<Entry>),
}

/// What the pages `places` and `cleanup` ask for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlacesStep {
    /// What there is and how large it is.
    Look,
    /// Away with what is ticked.
    Take,
}

/// What the page `own-copies` asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OwnStep {
    /// Which games there are and how large they are.
    Look,
    /// Copy those that are switched on.
    Make,
    /// Not now; it can go on later.
    Stop,
    /// Bring into the copies what another edition has besides.
    More,
    /// Make those of an earlier version anew (`World::anew`).
    Anew,
    /// Delete the copies and use the games where they were again.
    Drop,
}

/// What the page `edition` asks for; what is wanted is switched on in `World::edition`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditionStep {
    /// What there is and how large it is.
    Look,
    /// Where to.
    Choose,
    Make { zip: bool },
    /// From this folder onto the computer.
    Settle,
    Stop,
}

/// What the page `setup` asks for; the switches are in `World::installing`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SetupStep {
    /// Another folder.
    Choose,
    /// Or bring the installed one up to date.
    Install,
    /// The installed one, as it is.
    Open,
    /// What goes with it: everything in the folder for data, and the copies of games.
    Remove { settings: bool, copies: bool },
    /// It is installed: start it.
    Play,
    /// Nothing more to do.
    Close,
}

/// A line somebody has drawn around something, from place to place: parts of the picture, 0 to 1 to
/// the right and down.
pub type Ring = Vec<(f32, f32)>;

/// What somebody has written on the page `report`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Written {
    /// An idea, not a problem.
    pub idea: bool,
    pub text: String,
    /// Where an answer reaches them, if they have no account and want one.
    pub answer: String,
    /// The parts that go along (`ReportPart::name`), and no others.
    pub parts: Vec<&'static str>,
    /// What is circled on the picture, if that goes along.
    pub rings: Vec<Ring>,
}
