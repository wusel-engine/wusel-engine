// SPDX-License-Identifier: GPL-3.0-or-later

//! Which pages are open, and what an event does to them.

use crate::{
    before,
    out::{EditionStep, Out, OwnStep, PlacesStep, SetupStep},
    pages::{Pages, free::{ALL_RULES, Seated}, rest::DISCORD},
    words::{self, Say},
    world::*,
};
use std::{cell::RefCell, collections::{HashMap, HashSet}, rc::Rc};
use wusel_catalog::Description;
use wusel_formats::gfx::player_color;
use wusel_match::setup::COLORS;
use wusel_input::{action::Action, draw::Image};
use wusel_ui::{
    draw::Pic,
    node::{Id, Sign, id},
    page::*,
    ui::{Event, Place, Ui, What},
};

/// The pages, what is chosen on them, and what there is ([`World`]).
///
/// ```no_run
/// use wusel_menu::{Menu, words, world::World};
/// # fn client(ui: &mut wusel_ui::ui::Ui, input: &mut wusel_input::input::Input, now: f64) {
/// let mut menu = Menu::new(World::default(), words::of_file(words::ENGLISH));
/// menu.open(ui, "start");
/// // every frame
/// for e in ui.run(input, now) {
///     menu.event(ui, &e);
/// }
/// menu.follow_hand(ui);
/// for o in menu.take() {
///     // start a match, load a game, open a web page …
/// }
/// // whenever something has changed
/// menu.world.maps_done = true;
/// menu.refresh(ui);
/// # }
/// ```
///
/// Everything answers at once; what takes long is asked for with an [`Out`]
/// and comes back through `world` and `refresh`, or through
/// [`map_opened`](Menu::map_opened), [`described`](Menu::described),
/// [`pasted`](Menu::pasted) and [`error`](Menu::error).
pub struct Menu {
    pub world: World,
    say: Say,
    /// The lowest first. A kind is there once.
    stack: Vec<&'static str>,
    pub(crate) sheets: Vec<Sheet>,
    pub(crate) out: Vec<Out>,
    pub(crate) at: Pages,
    /// What the ids stand for.
    names: RefCell<HashMap<Id, Rc<str>>>,
    pictures: RefCell<HashMap<Pic, Picture>>,
    /// Of these nothing can be made.
    lacking: HashSet<Pic>,
    /// Whoever is here has a controller in the hand ([`Ui::shows_pad`]).
    pub(crate) with_pad: bool,
    /// Long lists, until something other than the focus changes.
    pub(crate) lists: RefCell<HashMap<&'static str, Items>>,
    /// Grows with every new language: what was written in another one is out of date.
    pub(crate) said: u32,
    pub(crate) shelf: RefCell<crate::pages::shelf::Known>,
    insert: Option<Box<dyn Insert>>,
    colors: bool,
    /// Beginning of all chance here.
    chance: u64,
    /// Something may be worth remembering, and somebody is still about to change it.
    pub(crate) touched: bool,
    pub(crate) holds: bool,
    /// What the client keeps.
    pub(crate) sent: Memory,
}

/// All kinds of pages.
pub const KINDS: [&str; 69] = [
    "start", "extras", "games", "campaigns", "campaign", "briefing", "free", "match-rules", "starts", "repeat", "modes", "maps", "map-sources", "library", "generator", "map-key", "symmetry", "online", "ranked", "saves", "saving", "replays",
    "options", "topic", "first-day", "places", "cleanup", "preset", "presets", "numbers", "compare", "balance", "chains", "controls", "files", "people", "editor", "new-map", "honours", "credits",
    "news", "welcome", "loading", "result", "minds", "mind", "duel", "help", "plans", "my-starts", "sources", "own-copies", "edition", "setup", "players", "report", "my-reports", "book", "update",
    "landscape", "account", "profile", "bought", "commands", "vote", "anew", "missing", "locked", "hosting",
];

/// The pages before the main menu, which look the same whatever the menus look like ([`before`](crate::before)); `games` and
/// `landscape` are kinds of their own there.
const BEFORE: [&str; 4] = ["setup", "bought", "anew", "missing"];

/// Nobody comes back to these.
const PASSING: [&str; 7] = ["loading", "welcome", "setup", "update", "bought", "landscape", "vote"];

/// The page below what stands beside a window of a match ([`Menu::open_house`]): nothing is on it.
pub const BESIDE: &str = "beside";

/// A page whose content comes from outside, such as the editor for computer
/// players: it stands among the others (`Menu::insert`), with the same way
/// back, the same sheets and the same skins.
pub trait Insert {
    /// The page as it is now. The menu sets its id, its kind and the way back.
    fn page(&self, world: &World, say: &Say) -> Page;

    /// What somebody did there, also in a sheet with a part of the page.
    /// `What::Back` comes too: the page may have several levels. `true`: it is
    /// done, go back.
    fn event(&mut self, ui: &mut Ui, world: &mut World, e: &Event) -> bool;
}

/// The quiet line at the end of a list that would be longer: there is more that is still being
/// tried out.
pub(crate) const EXPERIMENTS: &str = "experiments";
/// The one below the tribes of the match's own game: those of the other games, too, or not.
pub(crate) const FOREIGN: &str = "foreign";
/// The one that unfolds the tribes that only have other pictures.
pub(crate) const PICTURES: &str = "tribes-pictures";
/// The line that shows the colours without a name as well.
pub(crate) const COLORS_MORE: &str = "colors-more";
/// The question that tells what is new: its text has headings.
pub(crate) const TOLD: &str = "told";

/// A choice between more than these opens a list of them when its name is pressed.
const FEW: usize = 4;
/// The question that tells what did not work.
const WRONG: &str = "wrong";

/// The id of a button that opens a slot as a sheet over the page, for skins
/// that have no room for it. `*`: everything but `list`, `main`, `people`,
/// `tabs` and the first button.
pub fn behind(slot: &str) -> Id {
    id(&format!("behind:{slot}"))
}

/// Where people begin on a page that does not say so: at what it is about,
/// not at its tabs.
fn beginning(p: &Page) -> Id {
    let of = |slot: &str| match p.part(slot)? {
        Body::Items(l) => l.items.get(l.chosen.unwrap_or(0)).map(|i| i.id),
        Body::Options(o) => o.iter().find(|e| !e.off && !matches!(e.value, Value::Head)).map(|e| e.id),
        _ => None,
    };
    ["list", "main", "act", "more"].iter().find_map(|s| of(s)).unwrap_or(Id::NONE)
}

/// A question for [`Menu::ask`].
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Question {
    /// Comes back in `Out::Answer`.
    pub id: String,
    pub title: String,
    pub text: String,
    /// Something is typed: what is there, what stands in the empty field, how
    /// many letters.
    pub input: Option<(String, String, usize)>,
    /// It is no word: a phone's keyboard suggests and corrects nothing.
    pub code: bool,
    /// The first is where the focus begins: the harmless one. "Back" gives it.
    pub answers: Vec<String>,
    /// `text` is only the beginning of this: a button shows all of it.
    pub all: Option<String>,
}

pub(crate) struct Sheet {
    pub id: Id,
    /// Of one person, or everybody's.
    pub seat: Option<usize>,
    pub over: Over,
}

pub(crate) enum Over {
    /// A short list next to a cell: its name (`tribe:3`), and who opened it.
    Choose(Rc<str>, usize),
    Seat(u8),
    /// What can be done for this player of the match below.
    Tricks(u8),
    /// What can go along with a report, one part of it, and those that wait.
    ReportParts,
    ReportLook(&'static str),
    /// All places at once.
    Everybody,
    Behind(String),
    /// What a house needs and makes, or all about a good (`house:MILL`), beside its window in a match.
    House(String),
    Ask(Question, Then),
}

/// What an answer does.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Then {
    /// It belongs to the client.
    Client,
    Nothing,
    /// The folder for the program is too long: this shorter one, or choose another.
    Shorter(String),
    /// About odd files (`World::odd`): choose another copy, or go on with them.
    Odd,
    /// About maps that are missing: that is all, or tell the makers of the program.
    OddMaps,
    /// The one answer: begin with new settings. Whoever closes the window has not agreed.
    StartOver,
    /// The land in 3D: the client has all it needs.
    Solid,
    /// Games are missing for the land in 3D: this source (or game) has their folder, and these pages sell them.
    Buy(String, Vec<&'static str>),
    /// The finer pictures of Settlers IV: without them, the page of their makers, or load them, and then this step of them.
    Finer(Option<usize>),
    /// They did not come: without them, or once more.
    FinerAgain,
    /// The last answer is "yes": do this.
    Do(Vec<Out>),
    /// Whether there shall be an icon on the desktop: "no" is an answer, too.
    Desktop,
    /// Back from the page `free`: the first answer keeps the place in the room.
    Leave,
    /// About the build for matches over the internet: never again, or its page.
    Offer,
    /// Leave the room, and then do these.
    Apart(Vec<Out>),
    /// Kind of thing and its id.
    Rename(&'static str, String),
    /// Go to the page of all presets, to this one.
    ShowPreset(String),
    /// And the name of the group they come as.
    TakePresets(Vec<Preset>, String),
    /// What is typed is the new name of this group, or of a new one.
    Group(String),
    TakeRecipe(Recipe),
    /// What is typed is the name of what stands on the page.
    NamePlan,
    TakePlan(Box<Plan>),
    /// Somebody is sure that it can go.
    DropPlan(String),
    /// What is typed is the name of what is set in the match below.
    NameStart,
    /// It gets what is set in the match below.
    StartAgain(String),
    DropStart(String),
    /// And the row it will have.
    TakeMind(Box<Mind>, String),
    /// The usual value of an options line.
    Option(String),
    Control(String),
    Folder(String),
    ResetNumbers,
    /// What is typed is this of the balance somebody makes: its name, or a line about it.
    Balance(&'static str),
    /// They were about to leave their match.
    Away,
    /// They have read what is new.
    Read,
    /// They have read what did not work: this, which they can copy or report.
    Wrong(String),
    /// The version that is there, now.
    Update,
    /// The last answer: they do want to cheat in the match below.
    Cheats,
    /// They want to be the host of the secret match below, or to end it without a winner: "no" is an answer, too.
    Host,
    End,
    Account,
    /// What is typed is the code of an account that another machine shows.
    Link,
    /// Such a code of ours: it can be copied, or a new one shown when it is over (`true`).
    Code(bool),
    /// Over the internet, too, and then these. What is typed is the name there.
    GoOnline(Vec<Out>),
    /// What the page `sources` says about this game (`s2`) or source.
    Source(String),
    /// Campaign and mission: open all of them (answer 1), or this one.
    OpenAnyway(String, String),
    /// Show what is still being tried out, and choose this value of this option, which is a part of it.
    Experiments(Option<(&'static str, usize)>),
}

impl Menu {
    pub fn new(world: World, say: Say) -> Menu {
        // different every time, without asking for more than the standard library
        use std::hash::{BuildHasher, Hasher};
        let chance = std::collections::hash_map::RandomState::new().build_hasher().finish();
        let sent = world.memory.clone();
        let mut menu = Menu {
            world,
            say,
            stack: Vec::new(),
            sheets: Vec::new(),
            out: Vec::new(),
            at: Pages::default(),
            names: RefCell::default(),
            pictures: RefCell::default(),
            lacking: HashSet::new(),
            with_pad: false,
            lists: RefCell::default(),
            said: 1,
            shelf: RefCell::default(),
            insert: None,
            colors: false,
            chance,
            touched: false,
            holds: false,
            sent,
        };
        menu.recall_pages();
        menu
    }

    /// For tests: the same chance every time.
    pub fn seeded(mut self, chance: u64) -> Menu {
        self.chance = chance;
        self
    }

    /// Another language.
    pub fn speak(&mut self, ui: &mut Ui, say: Say) {
        self.say = say;
        self.said += 1;
        self.refresh(ui);
    }

    /// What there is to do since the last call.
    pub fn take(&mut self) -> Vec<Out> {
        self.remember();
        std::mem::take(&mut self.out)
    }

    pub(crate) fn out(&mut self, o: Out) {
        // of the same kind only the newest counts
        match (&o, self.out.last()) {
            (Out::Setup(_), Some(Out::Setup(_))) => _ = self.out.pop(),
            (Out::Generate(_) | Out::MakeKey(_), Some(Out::Generate(_) | Out::MakeKey(_))) => _ = self.out.pop(),
            _ => {}
        }
        self.out.push(o);
    }

    /// What a picture shows that `Ui::take_wanted` names; `None`: it is not
    /// ours.
    pub fn picture(&self, pic: Pic) -> Option<Picture> {
        self.pictures.borrow().get(&pic).cloned()
    }

    /// The pictures of the pages that one comes to from this one, as far as they are seen without moving a list: no frame
    /// is empty when such a page opens. The most urgent one is the last. For [`Ui::ahead`].
    pub fn pictures_ahead(&self) -> Vec<Pic> {
        /// Lines of a list that are seen at once.
        const SEEN: usize = 12;
        let next: &[&str] = match self.page() {
            _ if self.world.only.is_none() => &[],
            // (what is behind "Single player" is this page, too)
            "start" => &["saves", "campaigns", "maps"],
            _ => &[],
        };
        let mut all = Vec::new();
        for kind in next {
            let page = self.build(kind);
            for part in &page.parts {
                match &part.body {
                    Body::Items(l) => all.extend(l.items.iter().take(SEEN).rev().filter_map(|i| i.pic)),
                    Body::Story { pic, .. } => all.extend(*pic),
                    _ => {}
                }
            }
            all.extend(page.about.as_ref().and_then(|a| a.pic));
            if *kind == "maps" {
                all.extend(self.picture_at_first());
            }
        }
        all
    }

    /// Nothing can be made of what this one shows: the page does without it.
    pub fn no_picture(&mut self, ui: &mut Ui, pic: Pic) {
        if self.lacking.insert(pic) {
            self.refresh(ui);
        }
    }

    /// Pictures of this crate for the renderer (and `Ui::picture`): the plain
    /// colours `color:<n>`. Once.
    pub fn take_pictures(&mut self) -> Vec<(Pic, Image)> {
        if std::mem::replace(&mut self.colors, true) {
            return Vec::new();
        }
        let plain = |c: [u8; 3]| Image { w: 8, h: 8, rgba: [c[0], c[1], c[2], 255].repeat(64) };
        (0..usize::from(COLORS)).map(|n| (id(&format!("color:{n}")), plain(player_color(n)))).collect()
    }

    // ---- pages ----

    /// The page people see.
    pub fn page(&self) -> &'static str {
        self.stack.last().copied().unwrap_or("")
    }

    /// The page people came from.
    pub(crate) fn before(&self) -> &'static str {
        self.stack.iter().rev().nth(1).copied().unwrap_or("")
    }

    /// Nothing was before this page, so there is no way back.
    pub(crate) fn begins_with(&self, kind: &str) -> bool {
        self.stack.first() == Some(&kind)
    }

    /// `page` is open and was opened from the page `from`.
    pub(crate) fn comes_from(&self, page: &str, from: &str) -> bool {
        self.stack.windows(2).any(|s| s[0] == from && s[1] == page)
    }

    /// What an event has to name to reach what lies on top: a sheet, or else the page.
    pub fn top(&self) -> Id {
        self.sheets.last().map_or_else(|| id(self.page()), |s| s.id)
    }

    /// Go to a page. One that is open already is gone back to.
    pub fn open(&mut self, ui: &mut Ui, kind: &str) {
        let Some(kind) = KINDS.into_iter().chain([BESIDE]).find(|k| *k == kind) else { return };
        if kind == "start" {
            self.at.single = false;
            self.leave_test_match();
        }
        (self.at.awaits, self.at.dressing) = (None, None);
        for s in self.sheets.drain(..) {
            ui.close(s.id);
        }
        // what was waited for is there; the first questions are answered (where all begins anew, the
        // page below would be the one seen going: a question answered long ago)
        let anew = ["start", "welcome"].contains(&kind);
        // (whoever shows where a game lies comes back to the games that are set up)
        let beside = self.page() == "bought" && ["files", "sources"].contains(&kind);
        if self.stack.len() > 1 && !beside && PASSING.contains(&self.page()) && self.page() != kind && (!anew || self.stack.contains(&kind)) {
            self.leave(ui);
        }
        if self.stack.contains(&kind) {
            while self.page() != kind {
                self.leave(ui);
            }
            self.returned();
            return self.refresh(ui);
        }
        if let Some(under) = self.stack.last().filter(|k| ui.is_open(**k)) {
            // what is seen while it goes is as new as what comes
            let page = self.build(under);
            ui.set(*under, page);
        }
        self.stack.push(kind);
        // nobody goes back to those, also when nothing was before them, and nowhere from the start
        let first = anew || !beside && PASSING.contains(&self.stack[0]) && self.stack.len() == 2;
        if first {
            let before: Vec<_> = self.stack.drain(..self.stack.len() - 1).collect();
            before.into_iter().for_each(|k| self.gone(k));
        }
        self.lists.borrow_mut().clear();
        self.arrive(kind);
        ui.open(self.build(kind));
        if first {
            ui.forget_below();
        }
        if kind == "online" {
            self.came_online(ui);
        }
    }

    /// Open the page `mind` with content from outside.
    pub fn insert(&mut self, ui: &mut Ui, page: Box<dyn Insert>) {
        self.insert = Some(page);
        self.open(ui, "mind");
    }

    /// The start page is below what opens next, but nobody will see it: it is not even made.
    pub fn begin_unseen(&mut self) {
        self.stack = vec!["start"];
    }

    /// Back to the start page, from anywhere.
    pub fn home(&mut self, ui: &mut Ui) {
        self.open(ui, "start");
    }

    /// Before a page is made for the first time.
    fn arrive(&mut self, kind: &str) {
        self.mend_lists();
        match kind {
            "free" | "starts" | "repeat" | ALL_RULES => self.first_map(),
            "modes" => self.out(Out::Modes),
            "options" => self.at.options.told_changes.set(false),
            "maps" => self.describe(),
            "files" => self.first_game(),
            "generator" | "symmetry" => self.start_generator(),
            "map-key" => self.start_key(),
            "editor" => self.come_to_editor(),
            "chains" => self.ask_economy(),
            "book" => self.ask_houses(),
            "own-copies" => self.out(Out::Own(OwnStep::Look)),
            "duel" => self.first_armies(),
            "edition" => self.out(Out::Edition(EditionStep::Look)),
            "places" | "cleanup" => self.out(Out::Places(PlacesStep::Look)),
            "landscape" => self.begin_settling(),
            // (how large they are, and whether there is room)
            "bought" => self.out(Out::Own(OwnStep::Look)),
            "online" => self.out(Out::Look(true)),
            "library" | "map-sources" => self.out(Out::Offers(false)),
            "briefing" if !self.at.quiet => self.read_aloud(),
            "presets" => self.first_preset(),
            "first-day" => self.start_first_day(),
            "account" => self.out(Out::LookAccount),
            // (who is there now)
            "profile" => self.out(Out::Look(true)),
            "people" => {
                self.first_map();
                self.out(Out::Joining(true));
            }
            _ => {}
        }
    }

    fn gone(&mut self, kind: &str) {
        match kind {
            "online" => {
                self.out(Out::Look(false));
                if self.is_page_of_four() {
                    // (whoever comes again looks for a match)
                    self.at.online.tab = 0;
                }
            }
            "profile" => {
                self.at.online.face = 0;
                self.out(Out::Look(false));
            }
            "briefing" if self.world.speaking => self.out(Out::Speak(None)),
            "people" => self.out(Out::Joining(false)),
            "duel" => {
                self.world.duel = None;
                self.out(Out::EndDuel);
            }
            // back from the editor the next map is for a match again
            "editor" => (self.at.maps.for_editor, self.at.generator.for_editor) = (false, false),
            "controls" => self.world.listening = None,
            "mind" => self.insert = None,
            "saves" => self.at.save_folder = None,
            "report" => self.report_gone(),
            "options" | "topic" => self.left_options(),
            ALL_RULES => self.at.free.find.clear(),
            _ => {}
        }
    }

    /// The page people have gone back to. (Not in `gone`: whoever takes a map goes back over
    /// several pages, and that map must not give way to another one.)
    fn returned(&mut self) {
        match self.page() {
            "generator" | "symmetry" => self.start_generator(),
            "map-key" => self.start_key(),
            "editor" => self.come_to_editor(),
            "start" => self.leave_test_match(),
            // (a game may have come there)
            "bought" => self.look_at_copies(),
            _ => {}
        }
    }

    /// The same, but the way back leads here, also from a page that is open somewhere below this one.
    pub(crate) fn open_from_here(&mut self, ui: &mut Ui, kind: &str) {
        let here = self.page();
        // (nothing could be seen instead of the lowest one)
        if let Some(n) = self.stack.iter().position(|k| *k == kind).filter(|n| *n > 0 && here != kind) {
            while self.stack.len() > n {
                self.leave(ui);
            }
            self.open(ui, here);
        }
        self.open(ui, kind);
    }

    fn leave(&mut self, ui: &mut Ui) {
        if self.stack.len() < 2 {
            return;
        }
        for s in self.sheets.drain(..) {
            ui.close(s.id);
        }
        ui.back();
        if let Some(kind) = self.stack.pop() {
            self.gone(kind);
        }
    }

    /// "Back": the uppermost sheet, or the page.
    pub(crate) fn back(&mut self, ui: &mut Ui) {
        match self.page() {
            // these are left with their buttons, or by the client
            "loading" if self.world.loading.can_stop => return self.stop_loading(ui),
            "loading" | "welcome" => return,
            // (from all numbers to the page that they came from)
            "result" if self.leave_numbers() => return self.refresh(ui),
            // (whoever closes the window about a match that has ended stays there)
            "result" if self.world.over.is_some() && self.world.ended.is_some() => return self.out(Out::Ended { leave: false }),
            "start" if self.at.single => return self.open_single(ui, 0, false),
            // (out of the savegames of one map to those of all)
            "saves" if self.leave_save_folder() => return self.refresh(ui),
            // (out of the group first)
            "library" if !self.at.library.group.is_empty() && !self.one_page() => return self.open_group(ui, ""),
            // (from one's friends to the matches)
            "online" if self.at.online.tab == 1 && self.one_page() && !self.comes_from("online", "profile") => {
                self.at.online.tab = 0;
                return self.refresh(ui);
            }
            // (from the question whether it shall go to what one can do)
            "setup" if self.setup_back() => return self.refresh(ui),
            "setup" => return self.out(Out::Quit),
            "update" => return self.play_old(),
            // (everything has a good answer already)
            // (to which game it shall be)
            "landscape" => return self.open(ui, "games"),
            "bought" if self.world.have().is_empty() && self.world.can.quit => return self.ask_quit(ui),
            "bought" => return self.put_off(ui),
            _ => {}
        }
        if self.page() == "locked" && !self.at.leaving && self.world.opening.is_some() {
            let q = match self.world.host() {
                true => self.question("ask-close", "ask-close-text", &["no", "ask-close-yes"]),
                false => self.question("ask-leave", "ask-leave-text", &["no", "ask-leave-yes"]),
            };
            return self.over(ui, None, Place::Center, Over::Ask(q, Then::Leave));
        }
        if self.page() == "free" && !self.at.leaving && self.world.together() && self.others() {
            if !self.world.host() {
                let q = self.question("ask-leave", "ask-leave-text", &["no", "ask-leave-keep", "ask-leave-yes"]);
                return self.over(ui, None, Place::Center, Over::Ask(q, Then::Leave));
            }
            // the host looks for something else: the room stays open, and the start page says so
        }
        if self.stack.len() < 2 {
            if ["start", "files", "games"].contains(&self.page()) && self.world.can.quit {
                self.ask_quit(ui);
            }
            return;
        }
        self.leave(ui);
        self.returned();
        self.at.leaving = false;
        self.refresh(ui);
    }

    /// Whether they are sure that they want to leave the program.
    pub(crate) fn ask_quit(&mut self, ui: &mut Ui) {
        let q = self.question("ask-quit", "ask-quit-text", &["no", "quit"]);
        self.over(ui, None, Place::Center, Over::Ask(q, Then::Do(vec![Out::Quit])));
    }

    /// `world` has changed: show it. Focus, scrolling and what is typed stay.
    pub fn refresh(&mut self, ui: &mut Ui) {
        self.lists.borrow_mut().clear();
        self.mend_lists();
        self.first_map();
        if self.page() == "maps" {
            self.maps_came();
        }
        self.show(ui);
    }

    /// Make the pages anew that can be seen.
    fn show(&mut self, ui: &mut Ui) {
        let kind = self.page();
        if kind.is_empty() {
            return;
        }
        self.choose_bases();
        self.with_pad = ui.shows_pad();
        ui.set_colors(self.colors());
        ui.set_comma(words::has_comma(self.world.language));
        ui.set(kind, self.build(kind));
        // a sheet about something that is gone
        let gone: Vec<Id> = self.sheets.iter().filter(|s| self.sheet(s).is_none()).map(|s| s.id).collect();
        for id in gone {
            self.close(ui, id);
        }
        for s in &self.sheets {
            if let Some(p) = self.sheet(s) {
                ui.set(s.id, p);
            }
        }
    }

    /// The page as it is given to the skin, for tests of skins.
    pub fn shown(&self) -> Page {
        self.build(self.page())
    }

    /// What lies on top of it, if anything does.
    pub fn on_top(&self) -> Option<Page> {
        self.sheets.last().and_then(|s| self.sheet(s))
    }

    pub(crate) fn build(&self, kind: &str) -> Page {
        // (the match is to be seen there, below the question)
        if kind == "start" && (self.world.ended.is_some() || self.world.bare) {
            return Page { id: id(kind), kind: EMPTY.into(), ..Page::default() };
        }
        let mut p = match kind {
            "start" => self.start(),
            "extras" => self.extras(),
            "games" => self.games_page(),
            "landscape" => self.landscape(),
            "bought" => self.bought(),
            "missing" => self.missing(),
            "campaigns" => self.campaigns(),
            "campaign" => self.campaign(),
            "briefing" => self.briefing(),
            "free" => self.free(),
            ALL_RULES => self.match_rules(),
            "starts" => self.starts(),
            "repeat" => self.repeat(),
            "modes" => self.modes(),
            "maps" => self.maps(),
            "library" => self.library(),
            "map-sources" => self.map_sources_page(),
            "sources" => self.sources(),
            "generator" => self.generator(),
            "map-key" => self.map_key(),
            "symmetry" => self.symmetry(),
            "online" => self.online(),
            "ranked" => self.ranked(),
            "saves" => self.saves(),
            "saving" => self.saving(),
            "replays" => self.replays(),
            "options" => self.options(),
            "topic" => self.topic(),
            "first-day" => self.first_day(),
            "account" => self.account(),
            "preset" => self.preset_page(),
            "presets" => self.presets(),
            "numbers" => self.numbers(),
            "compare" => self.compare(),
            "balance" => self.balance(),
            "chains" => self.chains(),
            BESIDE => Page::new(BESIDE, BESIDE, ""),
            "help" => self.help_page(),
            "book" => self.book_page(),
            "controls" => self.controls(),
            "files" => self.files(),
            "people" => self.people(),
            "editor" => self.editor(),
            "new-map" => self.new_map(),
            "honours" => self.honours(),
            "credits" => self.credits(),
            "news" => self.news(),
            "welcome" => self.welcome(),
            "own-copies" => self.own_copies(),
            "anew" => self.anew(),
            "edition" => self.edition(),
            "places" => self.places(),
            "cleanup" => self.cleanup(),
            "setup" => self.setup(),
            "update" => self.update(),
            "loading" => self.loading(),
            "result" => self.result(),
            "minds" => self.minds(),
            "duel" => self.duel(),
            "plans" => self.plans(),
            "my-starts" => self.my_starts(),
            "players" => self.players(),
            "commands" => self.commands(),
            "vote" => self.vote(),
            "locked" => self.locked(),
            "hosting" => self.hosting(),
            "report" => self.report(),
            "my-reports" => self.my_reports(),
            "profile" => self.profile(),
            _ => self.insert.as_ref().map_or_else(Page::default, |i| i.page(&self.world, &self.say)),
        };
        // a skin may put any slot behind a button: see `behind`
        for slot in p.parts.iter().map(|p| p.slot).chain(["*"]) {
            self.id(&format!("behind:{slot}"));
        }
        // there is only one game: nobody chooses
        if self.world.alone().is_some() {
            p.parts.retain(|x| x.slot != "game");
        }
        let first = if p.first.is_none() { beginning(&p) } else { p.first };
        // (what has the same parts as the page of the first start looks like it, in every skin)
        let looks = match kind {
            "editor" => self.editor_looks(),
            _ if BEFORE.contains(&kind) => before::KIND,
            "own-copies" | "edition" | "update" => "welcome",
            "places" | "cleanup" | "account" => "first-day",
            // (a few lines to turn on and off)
            "my-starts" | ALL_RULES => "topic",
            // (over a match it is a window, and the match stays in sight around it)
            "help" if self.world.lookup.is_some() => crate::usual::HELPING,
            "result" if self.is_after() => if self.is_window() { crate::usual::AFTER_IT } else { crate::usual::AFTER },
            "result" if self.is_window() => crate::usual::STANDING,
            "commands" => crate::usual::TYPING,
            "vote" => crate::usual::VOTING,
            // (one row for each team or person, as for everybody at a screen)
            "locked" | "hosting" => "people",
            _ => kind,
        };
        let p = self.with_lists(p);
        let mut p = Page { id: id(kind), kind: looks.into(), first, folk: self.folk().into(), folks: self.folks(), ..p };
        if self.is_drawn() && crate::usual::blocks::has(&p) {
            // (our own menus for the games say what something does beside it, and keep no room for that)
            p.told = None;
            p.parts.retain(|x| !matches!(x.body, Body::Explain(_)));
        }
        if self.stack.len() > 1 && !PASSING.contains(&kind) { p.back(&self.t("back")) } else { p }
    }

    /// Whoever has many to choose between presses the name and sees all of them; the arrows stay. (What
    /// opens something of its own already, or is not ours, stays as it is.)
    fn with_lists(&self, mut p: Page) -> Page {
        let known = |of: Id| !self.name_of(of).is_empty();
        // (our own menus for the games have such a field for every choice, and arrows nowhere)
        let drawn = self.is_drawn() || self.is_before(&p.kind);
        let long = |of: Id, n: usize| n > if drawn { 1 } else { FEW } && known(of);
        let mut found = Vec::new();
        // (where there is little room the lines beside the players are buttons without arrows)
        let short = |e: &&Entry| matches!(&e.value, Value::Choice { names, .. } | Value::Few { names, .. } if names.len() <= FEW) && !e.off && known(e.id);
        let mut buttons = Vec::new();
        if p.id == id("free") && self.world.host() {
            for x in &p.parts {
                match &x.body {
                    Body::Pick(k) if !k.tabs && k.names.len() <= FEW && known(k.id) => buttons.push(k.id),
                    Body::Options(all) => buttons.extend(all.iter().filter(short).map(|e| e.id)),
                    _ => {}
                }
            }
        }
        let listed = |e: &&Entry| match &e.value {
            Value::Choice { names, .. } => long(e.id, names.len()),
            Value::Few { names, .. } => drawn && long(e.id, names.len()),
            _ => false,
        };
        for x in &p.parts {
            match &x.body {
                Body::Pick(k) if !k.tabs && long(k.id, k.names.len()) => found.push(k.id),
                Body::Options(all) => found.extend(all.iter().filter(listed).map(|e| e.id)),
                _ => {}
            }
        }
        found.retain(|i| !p.opens.contains(i));
        buttons.retain(|i| !p.opens.contains(i));
        p.opens.extend(&found);
        p.lists.extend(found.into_iter().chain(buttons));
        p
    }

    /// This page looks the same whatever the menus look like.
    fn is_before(&self, kind: &str) -> bool {
        BEFORE.contains(&kind) || before::is(kind)
    }

    /// The pages somebody can press something on, the uppermost first, without the lists of names over them.
    pub(crate) fn below_lists(&self) -> impl Iterator<Item = Page> {
        let over = self.sheets.iter().rev().filter(|s| !matches!(s.over, Over::Choose(..))).filter_map(|s| self.sheet(s));
        over.chain(std::iter::once_with(move || self.shown()))
    }

    /// The tribe of the first at this screen, chosen now or played last.
    fn folk(&self) -> String {
        let setup = self.world.setup.as_ref();
        let own = setup.and_then(|s| s.place(s.person(self.world.machine, 0)?.place?)?.tribe);
        own.map_or_else(|| self.world.last_tribe.clone(), crate::world::tribe_tag)
    }

    /// The tribes of the places and of the people at this screen, if they are not left to chance.
    fn folks(&self) -> Vec<(Id, Rc<str>)> {
        let Some(s) = &self.world.setup else { return Vec::new() };
        let of = |place: u8, row: String| Some((self.id(&row), crate::world::tribe_tag(s.place(place)?.tribe?).into()));
        let places = s.players().into_iter().filter_map(|n| of(n, format!("place:{n}")));
        let people = s.people.iter().filter(|p| p.machine == self.world.machine);
        places.chain(people.filter_map(|p| of(p.place?, format!("seat:{}", p.local)))).collect()
    }

    // ---- sheets ----

    pub(crate) fn over(&mut self, ui: &mut Ui, seat: Option<usize>, at: Place, over: Over) {
        let name = match &over {
            Over::Choose(..) => id("choose").at(seat.unwrap_or(0)),
            Over::Seat(_) | Over::Tricks(_) => id("seat"),
            Over::Everybody => id("everybody"),
            Over::Behind(_) | Over::ReportParts => id("behind"),
            Over::House(_) => id("house"),
            Over::ReportLook(_) => id("report-look"),
            Over::Ask(..) => id("message"),
        };
        // (a list of tribes opens as short as it can be)
        match &over {
            Over::Seat(n) => _ = self.at.free.pictures.remove(n),
            Over::Choose(cell, _) => _ = cell.strip_prefix("tribe:").and_then(|n| n.parse().ok()).and_then(|n: u8| self.at.free.pictures.remove(&n)),
            _ => {}
        }
        let sheet = Sheet { id: name, seat, over };
        let Some(page) = self.sheet(&sheet) else { return };
        self.sheets.retain(|s| s.id != name);
        self.sheets.push(sheet);
        ui.open_sheet(name, page, seat, at);
    }

    pub(crate) fn close(&mut self, ui: &mut Ui, sheet: Id) {
        self.sheets.retain(|s| s.id != sheet);
        ui.close(sheet);
    }

    fn sheet(&self, s: &Sheet) -> Option<Page> {
        let mut p = match &s.over {
            Over::Choose(cell, seat) => self.choose(cell, *seat)?,
            Over::Seat(place) => self.place_sheet(*place)?,
            Over::Tricks(player) => self.trick_sheet(*player)?,
            Over::ReportParts => self.report_parts_sheet(),
            Over::ReportLook(name) => self.report_look_sheet(name)?,
            Over::Everybody => self.all_sheet()?,
            Over::Ask(q, then) => {
                let mut p = self.message(q);
                // (what the large button deletes is gone, and it looks like that)
                let deletes = matches!(then, Then::Do(all) if all.iter().any(|o| matches!(o, Out::Forget(_) | Out::Installing(SetupStep::Remove { .. }))));
                for x in p.parts.iter_mut().filter(|x| deletes && x.slot == "act") {
                    let Body::Items(l) = &mut x.body else { continue };
                    l.items = l.items.iter().cloned().map(|i| Item { sign: (i.rank == Rank::Main).then_some(Sign::Cross), ..i }).collect();
                }
                p
            }
            Over::House(of) => self.house_sheet(of)?,
            Over::Behind(slot) if slot == "filters" => self.filter_sheet(),
            Over::Behind(slot) if slot == "land" => self.land_sheet()?,
            Over::Behind(slot) if slot == "free-rest" => self.free_rest_sheet()?,
            Over::Behind(slot) if slot == "map-rest" => self.map_rest_sheet()?,
            Over::Behind(slot) if slot == "options-rest" => self.options_rest_sheet()?,
            Over::Behind(slot) if slot == "campaign-rest" => self.campaign_rest_sheet()?,
            Over::Behind(slot) if slot == "library-rest" => self.library_rest_sheet()?,
            Over::Behind(slot) if slot == "plan-rest" => self.plan_rest_sheet()?,
            Over::Behind(slot) if slot == "after-rest" => self.after_rest_sheet()?,
            Over::Behind(slot) if slot == "save-rest" => self.save_rest_sheet()?,
            Over::Behind(slot) if slot == "replay-rest" => self.replay_rest_sheet()?,
            Over::Behind(slot) if slot == "several" => self.several_sheet()?,
            Over::Behind(slot) if slot.starts_with("value:") => self.value_sheet(&slot[6..])?,
            // (its front page has no place for them, only the way there)
            Over::Behind(slot) if slot == "rules" && self.page() == "start" => {
                Page::new("behind", "behind", &self.t("by-itself")).with("rules", Body::Options(self.own_doings().into()))
            }
            // (the picture is on the page, and here is all there is to read)
            Over::Behind(slot) if slot == "story" && ["maps", "library"].contains(&self.page()) => {
                let all = self.build(self.page());
                let Some(Body::Story { title, text, .. }) = all.part("story") else { return None };
                let story = Body::Story { title: "".into(), text: text.clone(), pic: None };
                Page::new("behind", "behind", title).with("story", story)
            }
            Over::Behind(slot) => {
                let all = self.build(self.page());
                let centre = ["list", "main", "people", "tabs", "help"];
                let mut parts = all.parts;
                if slot == "*" {
                    parts.retain(|p| !centre.contains(&p.slot) && !p.opens_itself());
                } else {
                    parts.retain(|p| p.slot == slot);
                }
                if parts.is_empty() {
                    return None;
                }
                let title = match slot.as_str() {
                    "support" => self.t("support").into(),
                    "rules" if self.page() == "free" => self.t("rules-word").into(),
                    "rules" if self.page() == "games" => self.t("by-itself").into(),
                    _ => all.title,
                };
                Page { parts, opens: all.opens, lists: all.lists, codes: all.codes, ..Page::new("behind", "behind", &title) }
            }
        };
        p = self.with_lists(p);
        p.id = s.id;
        // (over the pages before the menu, and about the files of a game, it looks as these do)
        let odd = matches!(&s.over, Over::Ask(_, Then::Odd | Then::OddMaps));
        if odd || self.is_before(self.page()) {
            match &*p.kind {
                "message" => p.kind = before::ASKING.into(),
                "choose" => p.kind = before::NAMES.into(),
                _ => {}
            }
        }
        // (somebody who presses beside a window has not read it yet; a list of names is no window)
        p.stays = !matches!(&s.over, Over::Choose(..) | Over::House(_)) && !matches!(&s.over, Over::Behind(slot) if slot == "land");
        // (a question is left by its first answer: a button beside it that does the same only makes one
        // wonder. What is new can be closed without having been read)
        Some(if matches!(&s.over, Over::Ask(q, _) if q.id != TOLD) { p } else { p.back(&self.t("close")) })
    }

    /// Ask people something. One question at a time: a new one takes the
    /// place of the old.
    pub fn ask(&mut self, ui: &mut Ui, q: Question) {
        self.over(ui, None, Place::Center, Over::Ask(q, Then::Client));
    }

    /// The name of the question that is open; a message has none (`""`).
    pub fn asking(&self) -> Option<&str> {
        self.sheets.iter().find_map(|s| match &s.over {
            Over::Ask(q, _) => Some(q.id.as_str()),
            _ => None,
        })
    }

    /// This page is open, or people come back to it from the one that is.
    pub fn is_on_way(&self, kind: &str) -> bool {
        self.stack.contains(&kind)
    }

    /// The key for the help, wherever they are: not while they have to answer something.
    fn ask_help(&mut self) {
        let page = self.page();
        let stays = ["", "help", "mind", BESIDE].contains(&page) || PASSING.contains(&page);
        // (from a report that was begun in the help "back" leads there)
        let stays = stays || page == "report" && self.is_on_way("help");
        if !stays && !self.world.bare && self.asking().is_none() {
            self.out(Out::AskHelp);
        }
    }

    /// The question is out of date.
    pub fn unask(&mut self, ui: &mut Ui, id: &str) {
        if self.asking() == Some(id) {
            self.close(ui, self::id("message"));
        }
    }

    /// Something did not work: what, and what one can do about it.
    pub fn error(&mut self, ui: &mut Ui, text: &str) {
        let q = Question { id: WRONG.into(), text: format!("{text}\n\n{}", self.t("error-do")), ..self.question("error", "", &["ok", "error-copy", "help-report"]) };
        self.over(ui, None, Place::Center, Over::Ask(q, Then::Wrong(text.into())));
    }

    /// Texts by key; an empty key is no text.
    pub(crate) fn question(&self, title: &str, text: &str, answers: &[&str]) -> Question {
        let t = |k: &str| if k.is_empty() { String::new() } else { self.t(k) };
        Question { title: t(title), text: t(text), answers: answers.iter().map(|a| t(a)).collect(), ..Question::default() }
    }

    fn message(&self, q: &Question) -> Page {
        // (the notes of a version come with their headings)
        let text = if q.id == TOLD { q.text.clone() } else { words::plain(&q.text) };
        let story = Body::Story { title: q.title.as_str().into(), text: text.into(), pic: None };
        let mut p = Page::new("message", "message", &q.title).with("story", story);
        if let Some((text, hint, _)) = &q.input {
            p = p.with("text", Body::Search { id: self.id("text"), text: text.as_str().into(), hint: hint.as_str().into() });
            if q.code {
                p = p.code(self.id("text"));
            }
        }
        let last = q.answers.len().saturating_sub(1);
        let answer = |(n, a): (usize, &String)| Item {
            rank: if n == last { Rank::Main } else { Rank::Small },
            first: n == 0 && q.input.is_none(),
            ..Item::new(self.id(&format!("answer:{n}")), a)
        };
        let all = q.all.iter().map(|_| Item { rank: Rank::Small, ..Item::new(self.id("show-all"), &self.t("update-all")) });
        let answers = all.chain(q.answers.iter().enumerate().map(answer)).collect();
        let p = p.with("act", Body::Items(Items::new("answers", answers)));
        if q.input.is_some() { p.first("text") } else { p }
    }

    fn sheet_event(&mut self, ui: &mut Ui, n: usize, e: &Event, name: &str) {
        let (sheet, owner) = (self.sheets[n].id, self.sheets[n].seat);
        let closes = e.what == What::Back || (matches!(e.what, What::Press | What::More) && e.id == BACK);
        match &mut self.sheets[n].over {
            Over::Ask(q, then) => {
                if let (What::Text(t), Some(i), "text") = (&e.what, &mut q.input, name) {
                    i.0 = t.chars().take(i.2).collect();
                    return self.show(ui);
                }
                if let (What::Press, Then::Wrong(text), "answer:1") = (&e.what, &*then, name) {
                    // (it stays there: they may want to read it once more)
                    let text = text.clone();
                    return self.copy(ui, text);
                }
                if let (What::Press, Then::Code(false), "answer:1") = (&e.what, &*then, name) {
                    // (it stays there: they have yet to type it elsewhere)
                    let code = q.title.clone();
                    return self.copy(ui, code);
                }
                if let (What::Press, Then::Buy(_, shops)) = (&e.what, &*then)
                    && let Some(shop) = name.strip_prefix("answer:").and_then(|n| shops.get(n.parse::<usize>().ok()?.checked_sub(2)?))
                {
                    // (it stays there: two games may be missing)
                    let shop = shop.to_string();
                    return self.out(Out::Web(shop));
                }
                if let (What::Press, Then::Finer(_), "answer:1") = (&e.what, &*then, name) {
                    // (it stays there, as above)
                    return self.out(Out::Web(crate::thanks::HD_PATCH.into()));
                }
                if let (What::Press, "show-all", Some(_)) = (&e.what, name, &q.all) {
                    q.text = q.all.take().unwrap_or_default();
                    return self.refresh(ui);
                }
                // (only its own button says that it has been read)
                if closes && [Then::Read, Then::StartOver].contains(then) {
                    self.close(ui, sheet);
                    return self.refresh(ui);
                }
                let answer = if closes { Some(0) } else { name.strip_prefix("answer:").and_then(|n| n.parse().ok()) };
                if let (Some(a), true) = (answer, closes || e.what == What::Press) {
                    let (q, then) = (q.clone(), then.clone());
                    self.close(ui, sheet);
                    self.answered(ui, q, then, a);
                    self.refresh(ui);
                }
            }
            // (nothing is below it but the match)
            Over::House(_) if closes => self.back(ui),
            Over::House(of) => {
                if let (What::Press, Some(to)) = (&e.what, name.strip_prefix("go:")) {
                    *of = crate::pages::chains::plain(to).into();
                    self.refresh(ui);
                } else if e.what == What::Press && name == "all-chains" {
                    let of = of.clone();
                    self.back(ui);
                    self.to_chains(ui, &of);
                }
            }
            _ if closes => self.close(ui, sheet),
            Over::Choose(cell, seat) => {
                let (cell, seat) = (cell.clone(), *seat);
                if let (What::Press, Some(n)) = (&e.what, name.strip_prefix("choice:").and_then(|n| n.parse().ok())) {
                    self.close(ui, sheet);
                    self.chosen(ui, &cell, seat, n);
                    self.refresh(ui);
                } else if let (What::Press, PICTURES, Some(place)) = (&e.what, name, cell.strip_prefix("tribe:").and_then(|n| n.parse().ok())) {
                    self.fold_pictures(place);
                    self.refresh(ui);
                } else if e.what == What::Press && name == COLORS_MORE {
                    self.at.free.all_colors = true;
                    self.refresh(ui);
                }
            }
            Over::Seat(place) => {
                let place = *place;
                if e.what == What::Press && name == "minds" {
                    self.close(ui, sheet);
                    return self.open(ui, "minds");
                }
                if matches!(e.what, What::Press | What::Choose(_) | What::Switch(_) | What::Slide(_)) && self.on_place(place, e, name) {
                    self.close(ui, sheet);
                }
                self.refresh(ui);
            }
            Over::Tricks(player) => {
                let player = *player;
                if e.what == What::Press {
                    self.close(ui, sheet);
                    self.on_trick(player, name);
                    self.refresh(ui);
                }
            }
            Over::ReportParts | Over::ReportLook(_) => {
                self.on_report_sheet(ui, e, name);
                self.refresh(ui);
            }
            Over::Everybody => {
                self.on_all(e, name);
                self.refresh(ui);
            }
            Over::Behind(slot) => {
                // it is the page's own; a button leads away from the sheet
                let slot = slot.clone();
                if e.what == What::Focus {
                    return;
                }
                let stays = matches!(&*slot, "search" | "people" | "list") || name.starts_with("go:") || slot == "filters" && (name.starts_with("filter:") || name == "unfilter");
                if self.page() == "mind" {
                    // (the page has buttons that change something in it, too)
                    self.on_insert(ui, e);
                    return self.refresh(ui);
                }
                if e.what == What::Press && !name.starts_with("opt:") && !stays {
                    self.close(ui, sheet);
                }
                self.on_page(ui, e, name, owner.unwrap_or(e.seat));
            }
        }
    }

    /// Somebody put the controller down and took the keys, or the other way round: the help names
    /// keys only for whoever has them. Once a frame, after the events: this change alone is none.
    pub fn follow_hand(&mut self, ui: &mut Ui) {
        if self.with_pad != ui.shows_pad() && self.page() == "help" {
            self.show(ui);
        }
    }

    // ---- events ----

    /// What somebody did. Give it everything `Ui::run` returns.
    pub fn event(&mut self, ui: &mut Ui, e: &Event) {
        self.do_event(ui, e);
        self.tell_changed(ui);
    }

    fn do_event(&mut self, ui: &mut Ui, e: &Event) {
        self.touch(&e.what);
        if let What::Seat(s) = e.what {
            self.seated(e.seat, Seated::from(s));
            return self.refresh(ui);
        }
        if e.what == What::Short {
            if let Some(i) = self.shown().item(e.id) {
                ui.notify(&self.tw("hold-to", &[("name", &i.name)]), 3.0);
            }
            return;
        }
        if e.what == What::Act(Action::Help) {
            return self.ask_help();
        }
        let name = self.name_of(e.id);
        // (the line stands in lists of several pages, and in those that lie over them)
        if &*name == EXPERIMENTS && e.what == What::Press {
            return self.ask_experiments(ui, e.page, None);
        }
        if &*name == TRIES && e.what == What::Press {
            let on = self.experiments();
            self.set_option(ui, "experimental", (!on).into());
            return self.refresh(ui);
        }
        if &*name == FOREIGN && e.what == What::Press {
            // (the list stays open, and is longer or shorter now)
            let on = self.switched("guests") == Some(true);
            self.set_option(ui, "guests", (!on).into());
            return self.refresh(ui);
        }
        if e.what == What::Press && self.below_lists().any(|p| p.id == e.page && p.lists.contains(&e.id)) {
            return self.over(ui, Some(e.seat), Place::At(e.id), Over::Choose(name.clone(), e.seat));
        }
        if let Some(n) = self.sheets.iter().position(|s| s.id == e.page) {
            return self.sheet_event(ui, n, e, &name);
        }
        if e.page != id(self.page()) {
            return;
        }
        if self.page() == "mind" && !name.starts_with("behind:") {
            if self.on_insert(ui, e) {
                self.back(ui);
            } else if e.what != What::Focus {
                self.refresh(ui);
            }
            return;
        }
        match &e.what {
            What::Back => self.back(ui),
            What::Press if e.id == BACK => self.back(ui),
            What::More if &*name == "behind:land" => self.over(ui, None, Place::Center, Over::Behind("land".into())),
            What::Press if name.starts_with("behind:") => self.over(ui, None, Place::Center, Over::Behind(name[7..].into())),
            _ => self.on_page(ui, e, &name, e.seat),
        }
    }

    /// `true`: the page from outside is done.
    fn on_insert(&mut self, ui: &mut Ui, e: &Event) -> bool {
        self.insert.as_mut().is_none_or(|i| i.event(ui, &mut self.world, e))
    }

    fn on_page(&mut self, ui: &mut Ui, e: &Event, name: &str, seat: usize) {
        let kind = self.page();
        if e.what == What::Focus {
            // with a controller there is no mark beside the one they are at: that one is chosen, too, and the
            // buttons beside the list take what is shown (somebody with a mouse passes others on the way there)
            let chosen = ui.steps(seat) && matches!(kind, "maps" | "campaign" | "saves" | "saving" | "replays" | "library" | "map-sources" | "editor" | "presets" | "plans" | "my-reports") && self.pick_row(kind, name);
            let changed = match kind {
                "chains" => self.look_by_steps("chains", ui.points(seat), &["house:", "thing:"], name),
                "help" => self.look_by_steps("help", ui.points(seat), &["look:"], name),
                "book" => self.look_by_steps("book", ui.points(seat), &["book:"], name),
                // (there a click leads on at once: what it is about is told before)
                "campaigns" | "preset" => self.look(kind, name),
                // whoever points passes others on the way: only a click shows another one (how they came here
                // counts, not whose buttons are shown: those change only after the mouse has gone a little way)
                _ => self.look(kind, if ui.steps(seat) { name } else { "" }),
            };
            if changed || chosen {
                if kind == "maps" {
                    self.describe();
                }
                self.show(ui);
            }
            return;
        }
        // "details" on something in a list: all about it, where there is no
        // room for the story
        if e.what == What::More && self.at.is_row(name) && kind != "files" {
            self.look(kind, name);
            self.show(ui);
            if self.build(kind).part("story").is_some() {
                self.over(ui, None, Place::Center, Over::Behind("story".into()));
            }
            return;
        }
        if e.what == What::Press && name == "discord" {
            return self.out(Out::Web(DISCORD.into()));
        }
        match kind {
            "start" | "extras" => self.on_start(ui, e, name),
            "games" => self.on_games(ui, e, name),
            "landscape" => self.on_landscape(ui, e, name),
            "bought" => self.on_bought(ui, e, name),
            "missing" => self.on_missing(ui, e, name),
            "anew" => self.on_anew(ui, e, name),
            "campaigns" | "campaign" => self.on_campaigns(ui, e, name),
            "briefing" => self.on_briefing(ui, e, name),
            "free" | ALL_RULES => self.on_free(ui, e, name, seat),
            "starts" => self.on_starts(ui, e, name),
            "repeat" => self.on_repeat(ui, e, name),
            "modes" => self.on_modes(ui, e, name),
            "maps" => self.on_maps(ui, e, name),
            "library" => self.on_library(ui, e, name),
            "map-sources" => self.on_map_sources(ui, e, name),
            "sources" => self.on_sources(ui, e, name),
            "generator" => self.on_generator(ui, e, name),
            "map-key" => self.on_map_key(ui, e, name),
            "symmetry" => self.on_symmetry(ui, e, name),
            "online" | "ranked" => self.on_online(ui, e, name),
            "saves" | "replays" => self.on_saves(ui, e, name),
            "saving" => self.on_saving(ui, e, name),
            "options" | "topic" => self.on_options(ui, e, name),
            "first-day" => self.on_first_day(ui, e, name),
            "account" => self.on_account(ui, e, name),
            "profile" => self.on_profile(ui, e, name),
            "preset" => self.on_preset(ui, e, name),
            "presets" => self.on_presets(ui, e, name),
            "numbers" | "compare" => self.on_numbers(ui, e, name),
            "balance" => self.on_balance(ui, e, name),
            "chains" => self.on_chains(ui, e, name),
            "help" => self.on_help(ui, e, name),
            "book" => self.on_book(ui, e, name),
            "controls" => self.on_controls(ui, e, name),
            "files" => self.on_files(ui, e, name),
            "own-copies" => self.on_own_copies(ui, e, name),
            "edition" => self.on_edition(ui, e, name),
            "places" => self.on_places(ui, e, name),
            "cleanup" => self.on_cleanup(ui, e, name),
            "setup" => self.on_setup(ui, e, name),
            "people" => self.on_people(ui, e, name, seat),
            "minds" => self.on_minds(ui, e, name),
            "duel" => self.on_duel(ui, e, name),
            "plans" => self.on_plans(ui, e, name),
            "my-starts" => self.on_my_starts(ui, e, name),
            "players" => self.on_players(ui, e, name),
            "commands" => self.on_commands(e, name),
            "vote" => self.on_vote(e, name),
            "locked" => self.on_locked(ui, e, name),
            "hosting" => self.on_hosting(ui, e, name),
            "report" => self.on_report(ui, e, name),
            "my-reports" => self.on_my_reports(ui, e, name),
            "editor" | "new-map" => self.on_editor(ui, e, name),
            _ => self.on_rest(ui, e, name),
        }
        self.refresh(ui);
        let other = match e.what {
            What::Text(_) => name == "search",
            What::Press => name.starts_with("sort:"),
            What::Choose(_) => ["map-from", "map-sea", "library-group", "library-players", "source-what"].contains(&&*name),
            _ => false,
        };
        if other {
            ui.to_top();
        }
    }

    /// Open the page of this name if it is one: many buttons are just that.
    pub(crate) fn follow(&mut self, ui: &mut Ui, e: &Event, name: &str) -> bool {
        if e.what == What::Press && name == "offer" {
            self.show_offer(ui);
            return true;
        }
        // (one page for whoever plays and their friends)
        let name = if name == "people" && self.page() == "start" && self.has_profile() { "profile" } else { name };
        let there = e.what == What::Press && KINDS.contains(&name);
        if there && !(name == "news" && self.tell_news(ui)) {
            self.open(ui, name);
        }
        there
    }

    // ---- pieces ----

    /// A text of the client's, if it has it.
    pub(crate) fn maybe(&self, key: &str) -> Option<String> {
        (self.say)(key, &[])
    }

    /// A text of this crate: `page-<key>`.
    pub(crate) fn t(&self, key: &str) -> String {
        self.tw(key, &[])
    }

    /// The same, filled in.
    pub(crate) fn tw(&self, key: &str, with: &[(&str, &str)]) -> String {
        self.known(key, with).unwrap_or_else(|| {
            log::warn!("no text for page-{key}");
            key.into()
        })
    }

    /// `None` if there is no such text.
    pub(crate) fn known(&self, key: &str, with: &[(&str, &str)]) -> Option<String> {
        let key = format!("page-{key}");
        (self.say)(&key, with).or_else(|| words::find(words::ENGLISH, &key, with))
    }

    /// A number like `1.5` as people write it in their language.
    pub(crate) fn decimal(&self, number: &str) -> String {
        words::decimal(self.world.language, number)
    }

    /// A text of the client's with something in it; `None` if there is no such text.
    pub(crate) fn theirs_with(&self, key: &str, with: &[(&str, &str)]) -> Option<String> {
        (self.say)(key, with)
    }

    /// A text of the client's.
    pub(crate) fn theirs(&self, key: &str) -> String {
        (self.say)(key, &[]).unwrap_or_else(|| key.into())
    }

    pub(crate) fn text(&self, t: &Text) -> String {
        match t {
            Text::Key(k) => self.theirs(k),
            Text::Is(s) => s.clone(),
        }
    }

    /// A text of the catalogue.
    pub(crate) fn cat(&self, t: &wusel_catalog::Text) -> String {
        use wusel_catalog::Text as T;
        match t {
            T::Game(s) => s.clone(),
            T::Own { key, number } => {
                let n = number.map_or(String::new(), |n| n.to_string());
                (self.say)(key, &[("number", &n)]).unwrap_or_else(|| t.show(self.world.language))
            }
        }
    }

    /// An id that events can be read from.
    pub(crate) fn id(&self, name: &str) -> Id {
        let id = id(name);
        self.names.borrow_mut().entry(id).or_insert_with(|| name.into());
        id
    }

    /// The text an id was made from, as in the table of this crate.
    pub fn name_of(&self, id: Id) -> Rc<str> {
        self.names.borrow().get(&id).cloned().unwrap_or_else(|| "".into())
    }

    pub(crate) fn pic(&self, p: Picture) -> Option<Pic> {
        // no frame that stays empty
        if !p.is_made() || p.game().is_some_and(|g| !self.world.installed(g)) {
            return None;
        }
        let pic = p.id();
        if self.lacking.contains(&pic) {
            return None;
        }
        self.pictures.borrow_mut().entry(pic).or_insert(p);
        Some(pic)
    }

    /// A button: its name is the text of `key`, and `<key>-help` its help.
    pub(crate) fn button(&self, name: &str, key: &str, sign: Option<Sign>, rank: Rank) -> Item {
        let help = self.known(&format!("{key}-help"), &[]).unwrap_or_default();
        Item { sign, rank, help: help.into(), ..Item::new(self.id(name), &self.t(key)) }
    }

    /// The button of a page: "extra" presses it from everywhere.
    pub(crate) fn main(&self, name: &str, key: &str, sign: Option<Sign>) -> Item {
        Item { key: Some(Action::Extra), ..self.button(name, key, sign, Rank::Main) }
    }

    /// The button for what is chosen in a list. Its help says what that is: a name on it would make it
    /// higher for one than for another, and everything beside the list would move.
    pub(crate) fn main_for(&self, name: &str, key: &str, sign: Option<Sign>, of: &str) -> Item {
        Item { help: of.into(), ..self.main(name, key, sign) }
    }

    /// A button that keeps its place where there is nothing for it to do with what is chosen. It says
    /// nothing then: by that a look knows that it may leave it out where there is little room.
    pub(crate) fn small_if(&self, can: bool, name: &str, key: &str, sign: Option<Sign>) -> Item {
        let button = self.small(name, key, sign);
        if can { button } else { Item { locked: true, help: "".into(), ..button } }
    }

    pub(crate) fn small(&self, name: &str, key: &str, sign: Option<Sign>) -> Item {
        self.button(name, key, sign, Rank::Small)
    }

    pub(crate) fn pick(&self, name: &str, label: &str, names: Vec<String>, at: usize) -> Pick {
        let label = if label.is_empty() { String::new() } else { self.t(label) };
        let help = self.known(&format!("{name}-pick-help"), &[]).unwrap_or_default();
        let names: Vec<Rc<str>> = names.into_iter().map(Rc::from).collect();
        let at = at.min(names.len().saturating_sub(1));
        Pick { id: self.id(name), name: label.into(), names, at, help: help.into(), tabs: false, key: None, notes: Vec::new(), heads: Vec::new() }
    }

    pub(crate) fn chance(&mut self) -> u64 {
        // splitmix64
        self.chance = self.chance.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.chance;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    /// The description of a map that `Out::Describe` asked for.
    pub fn described(&mut self, ui: &mut Ui, map: &std::path::Path, d: Option<Description>) {
        self.at.maps.described.insert(map.into(), d.unwrap_or_default());
        self.show(ui);
    }
}

/// One of the players' colours.
pub(crate) fn color(n: u8) -> [u8; 4] {
    let [r, g, b] = player_color(n.into());
    [r, g, b, 255]
}

