// SPDX-License-Identifier: GPL-3.0-or-later

//! Goes through every window and every card, for everybody and every building one can select: all that a match has to
//! be told can be told from here, nothing lies on something else, and every word has room on every usual phone (with
//! the installed game only).
//!
//! What a finger does on the land has no button, so it is not in the lists below: one moves the land, two zoom, a tap
//! selects or sends, a second one takes all of the kind, one that waits and moves draws a box. A tap on an enemy, a
//! tower, a ferry or a manakopter attacks or boards; so does the small map move the view. (`scene/phone.rs`, `touch.rs`)
//!
//! Two lines of markets and ports come only while somebody is under way: who waits there is sent off, who has left is
//! called back. They are lines of the panel and come with its page (`pages.rs`).

use super::deeds::{Deed, FIND, HOUSES, Order, SHARES, SPELLS, Screen, WEAPONS, What};
use super::make::Make;
use super::{About, Phone};
use crate::keys::{Own, Which};
use crate::objects::Sets;
use crate::ui::fits::{DARK, dark_game, everything};
use crate::ui::{Local, Ui, sites};
use std::collections::{HashSet, VecDeque};
use std::sync::Arc;
use wusel_game::entity::Id;
use wusel_game::game::{Command, Game};
use wusel_game::ids::{building, settler};
use wusel_game::military::{TowerOp, wt};
use wusel_game::rules::Rules;
use wusel_input::action::Action;
use wusel_match::Match;
use wusel_phone::arrange::lay;
use wusel_phone::check::{faults, glasses};
use wusel_phone::page::{Block, Button, Page};
use wusel_phone::size::Glass;

/// A button that was there.
struct Seen {
    deed: Deed,
    /// What the files of the game call it, if it is one of the panel's.
    name: String,
}

type Is = fn(&Seen) -> bool;

/// What it is, how many different buttons there are for it at least, and which.
type Line = (&'static str, usize, Is);

fn own(s: &Seen) -> Option<Own> {
    if let Deed::Order(Order::Own(own)) = s.deed { Some(own) } else { None }
}

fn act(s: &Seen) -> Option<Action> {
    if let Deed::Order(Order::Act(act)) = s.deed { Some(act) } else { None }
}

fn sends(s: &Seen, which: fn(&Command) -> bool) -> bool {
    matches!(&s.deed, Deed::Send(all) if all.iter().any(which))
}

/// For everybody but the Dark Tribe.
const TABLE: &[Line] = &[
    // who is selected
    ("all of the kind, near and far", 2, |s| matches!(s.deed, Deed::Order(Order::Alike(_)))),
    ("taps add to those who are selected", 1, |s| matches!(s.deed, Deed::Adding)),
    ("all soldiers", 1, |s| act(s) == Some(Action::SelectSoldiers)),
    ("nobody any more", 1, |s| matches!(s.deed, Deed::Unselect)),
    ("the next and the one before", 2, |s| matches!(act(s), Some(Action::NextOfKind | Action::PreviousOfKind))),
    ("the next specialist without work", 1, |s| matches!(s.deed, Deed::Order(Order::Idle))),
    ("choose a group", 2, |s| matches!(s.deed, Deed::Group(_))),
    ("make a group", 9, |s| matches!(s.deed, Deed::MakeGroup(_))),
    ("a group comes along", 2, |s| matches!(s.deed, Deed::AddGroup(_))),
    // soldiers
    ("go and fight or work, only go, patrol", 3, |s| matches!(s.deed, Deed::Mode(_))),
    ("one way after the other", 1, |s| matches!(s.deed, Deed::Append)),
    ("halt", 1, |s| matches!(s.deed, Deed::Order(Order::Halt))),
    ("only one level", 3, |s| matches!(own(s), Some(Own::Only(Which::Level(1..=3))))),
    ("only the highest or the lowest one", 2, |s| matches!(own(s), Some(Own::Only(Which::Best | Which::Lowest)))),
    ("only one weapon", 3, |s| matches!(own(s), Some(Own::Only(Which::Arm(wt::SWORD | wt::BOW | wt::SPECIAL))))),
    ("only the wounded or the healthy", 2, |s| matches!(own(s), Some(Own::Wounded | Own::Healthy))),
    ("spells", 8, |s| matches!(s.deed, Deed::Press(SPELLS, _))),
    // specialists
    ("only one kind of specialists", 2, |s| matches!(s.deed, Deed::Local(Local::Take(_)))),
    ("carriers again", 1, |s| s.name == "GUI_CT_MORPH_TT"),
    // vehicles and ships
    ("fetch ammunition themselves", 1, |s| sends(s, |c| matches!(c, Command::SetVehicleAutoAmmo { .. }))),
    ("ammunition now", 1, |s| sends(s, |c| matches!(c, Command::RequestAmmo { .. }))),
    ("unload", 1, |s| s.name == "GUI_CT_UNLOAD_TT"),
    ("destroy", 1, |s| matches!(&s.deed, Deed::Sure(_, all) if all.iter().all(|c| matches!(c, Command::DestroyVehicle { .. })))),
    ("found a settlement", 1, |s| matches!(s.name.as_str(), "GUI_VEHICLE_NEWSETTLEMENT_TT" | "GUI_VEHICLE_FOUNDATION_TT")),
    // building
    ("the pages with houses", 4, |s| matches!(s.deed, Deed::Tab(Screen::Build(_)))),
    ("ornaments", 1, |s| matches!(s.deed, Deed::Open(Screen::Build(super::deeds::ORNAMENTS)))),
    ("houses", 30, |s| matches!(s.deed, Deed::House(_))),
    ("build it there", 1, |s| matches!(s.deed, Deed::Order(Order::Tick))),
    ("or not", 1, |s| matches!(s.deed, Deed::Order(Order::Cross))),
    ("several of them", 1, |s| matches!(s.deed, Deed::Local(Local::Turn { key: "repeat_build", .. }))),
    ("the same once more", 1, |s| act(s) == Some(Action::RepeatBuilding)),
    ("the next site and the one before", 2, |s| matches!(own(s), Some(Own::Site { .. }))),
    ("what lacks something", 1, |s| own(s) == Some(Own::Needy)),
    ("all sites together", 1, |s| own(s) == Some(Own::AllSites)),
    ("take back, give again", 2, |s| matches!(own(s), Some(Own::TakeBack | Own::GiveAgain))),
    // a building
    ("work stops", 1, |s| s.name == "GUI_CT_STPWRK_TT"),
    ("all of the kind stop", 1, |s| act(s) == Some(Action::StopWorkOfKind)),
    ("demolish, and the answers", 3, |s| matches!(s.deed, Deed::Crush | Deed::Crushed(_))),
    ("whether it asks", 1, |s| own(s) == Some(Own::AskCrush)),
    ("the working area", 1, |s| matches!(s.name.as_str(), "GUI_CT_WRKAR_TT" | "GUI_CTB_WORKAREA_TT")),
    ("a site comes first", 1, |s| s.name == "GUI_CT_HIGHPRIORITY_TT"),
    ("the sites of a kind, none, and the next", 3, |s| matches!(own(s), Some(Own::PriorityOfKind | Own::NoPriority | Own::PriorityNext))),
    ("what a storage yard takes", 8, |s| matches!(s.deed, Deed::Press(sites::GOODS, _))),
    ("fill a tower, empty it", 2, |s| matches!(s.name.as_str(), "GUI_CT_FULL_TT" | "GUI_CT_EMPTY_TT")),
    ("more in a tower", 2, |s| sends(s, |c| matches!(c, Command::TowerCommand { op: TowerOp::More { .. }, .. }))),
    ("fewer in a tower", 2, |s| sends(s, |c| matches!(c, Command::TowerCommand { op: TowerOp::Less { .. }, .. }))),
    ("goods of a market", 5, |s| matches!(s.deed, Deed::Press(sites::TRADE, _))),
    ("where they go", 1, |s| matches!(s.deed, Deed::Local(Local::TradePick(_))) || s.name == "GUI_CT_TARGET_TT"),
    ("with whom one trades", 1, |s| matches!(s.deed, Deed::Open(Screen::Page(sites::PARTNERS)))),
    // numbers
    ("five more or fewer, no end", 3, |s| matches!(s.deed, Deed::Want(_, -5 | 5, None) | Deed::Want(_, 0, Some(100)))),
    ("weapons, and how many", 7, |s| matches!(s.deed, Deed::Press(WEAPONS, _))),
    ("weapons by themselves", 1, |s| s.name == "GUI_CTW_AUTO_TT"),
    ("their shares", 2, |s| matches!(s.deed, Deed::Slide(WEAPONS, ..))),
    ("tools", 7, |s| matches!(s.deed, Deed::Press(sites::TOOLS, _))),
    ("soldiers, and how many", 14, |s| matches!(s.deed, Deed::Press(sites::SOLDIERS, _))),
    ("vehicles, and how many", 5, |s| matches!(s.deed, Deed::Press(sites::VEHICLES, _))),
    // settlers and goods
    ("the overview of all trades", 1, |s| matches!(s.deed, Deed::Open(Screen::Page(super::deeds::CROWD)))),
    ("builders and diggers", 2, |s| matches!(s.deed, Deed::Want(What::Trade(settler::BUILDER | settler::DIGGER), 1, None))),
    ("so many stay carriers", 2, |s| matches!(s.deed, Deed::Want(What::Carriers, -1 | 1, None))),
    ("all trades one can choose", 7, |s| matches!(s.deed, Deed::Want(What::Trade(_), 1, None))),
    ("look for somebody", 5, |s| matches!(s.deed, Deed::Press(FIND, _))),
    ("and go there", 3, |s| matches!(s.deed, Deed::Find(_))),
    ("so much is to be there", 10, |s| matches!(s.deed, Deed::Want(What::Target(_), 1, None))),
    ("who gets a good", 4, |s| matches!(s.deed, Deed::Press(SHARES, _))),
    ("how much of it", 2, |s| matches!(s.deed, Deed::Slide(SHARES, ..))),
    ("what is carried first", 4, |s| matches!(s.deed, Deed::Rank(_))),
    ("of which good", 10, |s| matches!(s.deed, Deed::RankGood(_))),
    ("here or everywhere", 1, |s| matches!(s.deed, Deed::Here)),
    // to a building
    ("workshops, barracks, temple", 6, |s| matches!(own(s), Some(Own::Workshop(_)))),
    // the view
    ("nearer, further away, as usual", 3, |s| matches!(act(s), Some(Action::ZoomIn | Action::ZoomOut | Action::ZoomReset))),
    ("where one began", 1, |s| act(s) == Some(Action::GoHome)),
    ("the last place, the next place", 2, |s| matches!(own(s), Some(Own::LastPlace | Own::NextPlace))),
    ("the last message", 1, |s| act(s) == Some(Action::LastMessage)),
    ("what the small map shows", 4, |s| matches!(s.deed, Deed::Marks(_))),
    ("the large map", 1, |s| act(s) == Some(Action::LargeMap)),
    ("other pictures", 1, |s| act(s) == Some(Action::SwitchLook)),
    ("nothing but the land", 1, |s| own(s) == Some(Own::OnlyLand)),
    ("the whole glass, a picture of it", 2, |s| matches!(act(s), Some(Action::Fullscreen | Action::Screenshot))),
    ("for left-handers", 1, |s| matches!(s.deed, Deed::Local(Local::Turn { key: "left_handed", .. }))),
    // the match
    ("pause and pace", 4, |s| matches!(act(s), Some(Action::Pause | Action::Faster | Action::Slower | Action::NormalSpeed))),
    ("a minute ahead", 1, |s| own(s) == Some(Own::SkipMinute)),
    ("save and load", 2, |s| matches!(s.deed, Deed::Local(Local::SaveNow | Local::Saves { .. }))),
    ("curves", 4, |s| matches!(s.deed, Deed::Tab(Screen::Numbers(_)))),
    ("everybody compared", 1, |s| matches!(s.deed, Deed::Local(Local::Standing))),
    ("the task", 1, |s| matches!(s.deed, Deed::Open(Screen::Task))),
    ("who plays", 1, |s| matches!(s.deed, Deed::Open(Screen::Page(super::deeds::PLAYERS)))),
    ("messages", 1, |s| matches!(s.deed, Deed::Thumb(Screen::Messages))),
    ("write, and to whom", 2, |s| matches!(s.deed, Deed::Write | Deed::Hearers)),
    ("signals", 7, |s| matches!(s.deed, Deed::Signal(_))),
    ("production chains", 1, |s| matches!(s.deed, Deed::Local(Local::Chains))),
    ("a mistake or an idea", 1, |s| matches!(s.deed, Deed::Local(Local::Report))),
    ("settings", 1, |s| matches!(s.deed, Deed::Local(Local::Settings))),
    ("give up, leave", 1, |s| matches!(s.deed, Deed::Local(Local::AskToLeave))),
];

/// What only the Dark Tribe has.
const DARK_TABLE: &[Line] = &[
    ("its houses", 3, |s| matches!(s.deed, Deed::House(_))),
    ("what its shamans can do", 3, |s| matches!(s.deed, Deed::Local(Local::ShamanCast(_)))),
    ("what its temple makes", 4, |s| sends(s, |c| matches!(c, Command::DarkTempleOrder { .. }))),
    ("fill its fortress, empty it", 2, |s| sends(s, |c| matches!(c, Command::TowerCommand { op: TowerOp::Fill | TowerOp::ReleaseAllButOne, .. }))),
    ("unload", 1, |s| s.name == "GUI_CT_UNLOAD_TT"),
    ("its great buildings", 3, |s| matches!(own(s), Some(Own::Workshop(_)))),
];

/// Who or what is selected.
#[derive(Clone, Debug)]
enum Who {
    Nobody,
    Units(Vec<Id>),
    House(Id),
    /// It is in hand.
    Placing(u16),
    /// The card says for what the next tap is.
    Signal,
}

struct Try {
    ui: Ui,
    sets: Sets,
    running: Match,
    phone: Phone,
}

impl Try {
    fn new(dir: &std::path::Path, g: Game) -> Try {
        let (tribe, start) = (g.players[0].tribe, g.players[0].start);
        let mut ui = Ui::new(dir, tribe, g.rules().names()).unwrap();
        (ui.player, ui.on_phone, ui.screen, ui.tries) = (1, true, (1200, 540), true);
        ui.view_center = Some(start);
        ui.ways = crate::home::saving::Ways { save: true, load: true, shared: true };
        ui.script.goal = vec!["…".into()];
        let sets = Sets::new(&wusel_formats::install::resolve(&dir.join("Gfx")));
        let glass = glasses().next().unwrap();
        Try { ui, sets, running: g.into(), phone: Phone::new(glass) }
    }

    /// What is to be seen now. (A page of the panel is there from the second time on.)
    fn look(&mut self) {
        let about = About {
            running: &self.running,
            paused: false,
            may_speed: true,
            may_skip: true,
            may_chat: true,
            has_friends: true,
            watches: false,
            typing: None,
            hearers: Some("…".into()),
            shown: true,
            fits: true,
            idle: true,
        };
        let g = self.running.only_s4().unwrap();
        for _ in 0..3 {
            self.ui.update(g, 1, &crate::audio::Settings::default());
            let make = Make::new(&mut self.ui, g, &mut self.sets, &about, &mut self.phone.pictures, &mut self.phone.state);
            self.phone.page = make.page();
        }
    }

    fn take(&mut self, deed: Deed) {
        let mut wishes = Vec::new();
        // (as far as it goes, that option means that nobody is asked)
        let asks = deed == Deed::Crush;
        crate::options::EVERY.set(Some(if asks { 0 } else { 3 }));
        self.phone.take(deed, &mut self.ui, &mut wishes);
        crate::options::EVERY.set(Some(3));
        // (what the map view would do)
        if wishes.iter().any(|w| matches!(w, super::Wish::Order(Order::Cross))) {
            self.ui.selected_building = None;
        }
    }

    fn select(&mut self, who: &Who) {
        self.phone.close(&mut self.ui);
        self.phone.state = Default::default();
        self.ui.leave_modes();
        self.ui.selected_building = None;
        self.ui.units.clear();
        self.ui.close_context();
        match who {
            Who::Nobody => {}
            Who::Units(units) => {
                self.ui.units = units.clone();
                self.ui.show_units();
            }
            Who::House(id) => self.ui.show_building(*id),
            Who::Placing(btype) => self.take(Deed::House(*btype)),
            Who::Signal => self.take(Deed::Signal(wusel_match::signals::Signal::Look)),
        }
        self.look();
    }

    /// Every window that can be opened while these are selected, one after the other; those in `known` only once.
    fn walk(&mut self, who: &Who, known: &mut HashSet<String>, mut see: impl FnMut(&mut Try, &str)) {
        let mut ways: VecDeque<Vec<Deed>> = VecDeque::from([Vec::new()]);
        let mut here = HashSet::new();
        while let Some(way) = ways.pop_front() {
            self.select(who);
            for deed in &way {
                self.take(deed.clone());
                self.look();
            }
            let name = format!("{:?}, {:?}", who, self.phone.state.window);
            see(self, &name);
            for button in gather(&self.phone.page) {
                let to = match button.0 {
                    Deed::Open(s) | Deed::Thumb(s) | Deed::Tab(s) => s,
                    // (the questions are windows, too)
                    Deed::Crush | Deed::Sure(..) => Screen::Sure,
                    Deed::Local(Local::AskToLeave) => Screen::Page(super::deeds::LEAVING),
                    _ => continue,
                };
                let of_them = matches!(to, Screen::Choose | Screen::Spells | Screen::Units | Screen::House | Screen::Groups | Screen::Sure);
                let name = match to {
                    Screen::Amount(what) => format!("{:?}", std::mem::discriminant(&what)),
                    _ => format!("{to:?}"),
                };
                let new = if of_them { here.insert(name) } else { known.insert(name) };
                if new && !button.1 {
                    ways.push_back(way.iter().cloned().chain([button.0]).collect());
                }
            }
        }
    }

    fn seen(&self, deed: Deed) -> Seen {
        let name = match deed {
            Deed::Press(page, id) => {
                let button = self.ui.container(page).and_then(|c| c.controls.iter().find(|k| k.id == id));
                button.map_or(String::new(), |k| self.ui.tname(k.tooltip).to_string())
            }
            _ => String::new(),
        };
        Seen { deed, name }
    }
}

/// What everything on a page does, and whether that is not possible now.
fn gather(page: &Page<Deed>) -> Vec<(Deed, bool)> {
    let of = |all: &[Button<Deed>]| all.iter().filter_map(|b| Some((b.deed.clone()?, b.dim))).collect::<Vec<_>>();
    let mut all = Vec::new();
    for buttons in [&page.groups, &page.corner, &page.thumbs, &page.news] {
        all.extend(of(buttons));
    }
    all.extend(page.all_groups.iter().filter_map(|b| Some((b.deed.clone()?, b.dim))));
    all.extend(page.card.iter().flat_map(|c| of(&c.buttons)));
    let Some(w) = &page.window else { return all };
    all.extend(w.back.clone().map(|d| (d, false)));
    all.extend(of(&w.tabs));
    all.extend(of(&w.keys));
    for block in &w.blocks {
        match block {
            Block::Tiles(buttons) | Block::Choices(buttons) => all.extend(of(buttons)),
            Block::Rows(rows) => {
                let deeds = rows.iter().flat_map(|r| [&r.less, &r.more, &r.exact, &r.deed]);
                all.extend(deeds.filter_map(|d| Some((d.clone()?, false))));
            }
            Block::Title(_) | Block::Text(_) | Block::Graph { .. } => {}
        }
    }
    all
}

/// Lines of a table for which there are not enough buttons.
fn missing(table: &[Line], seen: &[Seen]) -> Vec<String> {
    let mut all = Vec::new();
    for (what, least, is) in table {
        let mut different: Vec<&Deed> = Vec::new();
        for s in seen.iter().filter(|s| is(s)) {
            if !different.contains(&&s.deed) {
                different.push(&s.deed);
            }
        }
        if different.len() < *least {
            all.push(format!("{what}: {} of {least}", different.len()));
        }
    }
    all
}

/// A match in which player 1 has everything, a building site first of all, and whom or what one can select there.
fn full(mut g: Game) -> (Game, Vec<Who>) {
    g.tweaks.stock_targets = true;
    g.tweaks.level_first = true;
    let start = g.players[0].start;
    let sawmill = if g.players[0].tribe == DARK { None } else { Some(building::SAWMILL) };
    let near = wusel_game::grid::Spiral::get().up_to(40).iter().map(|s| start.offset(s.dx.into(), s.dy.into()));
    let site = sawmill.and_then(|b| near.into_iter().find(|&p| g.world.inside(p) && g.check_build(1, b, p).is_some()).and_then(|p| g.place_site(1, b, p)));
    let (houses, groups) = everything(&mut g);
    g.mil.players[0].groups.resize(10, Vec::new());
    for (n, units) in groups.iter().take(7).enumerate() {
        g.mil.players[0].groups[n + 1] = units.clone();
    }
    let shaman = start.offset(5, 5);
    let shaman = (g.players[0].tribe == DARK).then(|| g.spawn_settler(1, wusel_game::dark::SHAMAN, shaman)).flatten();
    if let Some(id) = shaman {
        g.make_unit(id);
    }
    let mut all = vec![Who::Nobody, Who::Signal];
    all.extend(sawmill.map(Who::Placing));
    all.extend(groups.into_iter().filter(|u| !u.is_empty()).map(Who::Units));
    all.extend(shaman.map(|id| Who::Units(vec![id])));
    all.extend(site.into_iter().chain(houses).map(Who::House));
    (g, all)
}

/// Of buildings that have the same page and the same column beside it one is enough.
fn different(t: &mut Try, all: Vec<Who>) -> Vec<Who> {
    let mut pages = HashSet::new();
    let mut out = Vec::new();
    for who in all {
        if let Who::House(_) = who {
            t.select(&who);
            let (page, side) = (t.ui.snap.ctx.container, t.ui.snap.ctx.sidebar);
            if !pages.insert((page, side)) {
                continue;
            }
        }
        out.push(who);
    }
    out
}

fn with_rules() -> Option<(std::path::PathBuf, Arc<Rules>)> {
    let dir = wusel_formats::install::find()?;
    let rules = Arc::new(Rules::load(&dir, false).ok()?);
    Some((dir, rules))
}

fn folk(dir: &std::path::Path, rules: &Arc<Rules>, tribe: u8) -> Option<(Try, Vec<Who>)> {
    let g = if tribe == DARK {
        dark_game(dir, rules)?
    } else {
        let map = wusel_formats::map::MapFile::open(&dir.join("Map/Campaign/roman01.map")).ok()?;
        let mut g = Game::from_map(&map, rules.clone()).ok()?;
        g.players[0].tribe = tribe;
        g
    };
    let (g, all) = full(g);
    let mut t = Try::new(dir, g);
    let all = different(&mut t, all);
    Some((t, all))
}

/// Every option as far as it goes, in this language, until it is dropped.
struct Options;

impl Options {
    fn all(lang: &'static str) -> Options {
        crate::options::EVERY.set(Some(3));
        crate::tr::SPOKEN.set(Some(lang));
        Options
    }
}

impl Drop for Options {
    fn drop(&mut self) {
        crate::options::EVERY.set(None);
        crate::tr::SPOKEN.set(None);
    }
}

#[test]
fn everything_can_be_done_from_here() {
    let Some((dir, rules)) = with_rules() else { return };
    let _options = Options::all("en");
    for (tribe, table) in [(0, TABLE), (DARK, DARK_TABLE)] {
        let Some((mut t, all)) = folk(&dir, &rules, tribe) else { continue };
        let (mut seen, mut known) = (Vec::new(), HashSet::new());
        for who in &all {
            t.walk(who, &mut known, |t, _| {
                for (deed, _) in gather(&t.phone.page) {
                    if !seen.iter().any(|s: &Seen| s.deed == deed) {
                        seen.push(t.seen(deed));
                    }
                }
            });
        }
        let missing = missing(table, &seen);
        assert!(missing.is_empty(), "tribe {tribe}, no button for:\n{}", missing.join("\n"));
        if tribe != DARK {
            let houses: Vec<u16> = HOUSES.iter().flat_map(|p| t.ui.houses_on(*p)).collect();
            let none: Vec<_> = houses.iter().filter(|b| !seen.iter().any(|s| s.deed == Deed::House(**b))).collect();
            assert!(none.is_empty(), "nobody can build {none:?}");
        }
    }
}

/// Each people has eight spells of its own.
#[test]
fn every_people_can_cast_its_spells() {
    let Some((dir, rules)) = with_rules() else { return };
    let _options = Options::all("en");
    for tribe in [0, 1, 2, 4] {
        let Some((mut t, _)) = folk(&dir, &rules, tribe) else { continue };
        let start = t.running.only_s4().unwrap().players[0].start;
        let g = t.running.s4_mut().unwrap();
        let priest = g.spawn_settler(1, settler::PRIEST, start.offset(6, 2)).unwrap();
        g.make_unit(priest);
        t.select(&Who::Units(vec![priest]));
        t.take(Deed::Open(Screen::Spells));
        t.look();
        let spells = gather(&t.phone.page).iter().filter(|d| matches!(d.0, Deed::Press(SPELLS, _))).count();
        assert_eq!(spells, 8, "tribe {tribe}");
    }
}

/// On every usual phone, in every language.
#[test]
fn every_window_has_room() {
    let Some((dir, rules)) = with_rules() else { return };
    let mut wrong: Vec<String> = Vec::new();
    for tribe in [0, DARK] {
        let options = Options::all("en");
        let Some((mut t, all)) = folk(&dir, &rules, tribe) else { continue };
        drop(options);
        for (lang, _) in crate::tr::CATALOGS {
            let _options = Options::all(lang);
            let mut known = HashSet::new();
            for who in &all {
                t.walk(who, &mut known, |t, name| {
                    for glass in glasses() {
                        let found = faults_of(t, glass);
                        // (one phone is enough to know)
                        if let Some(first) = found.first() {
                            wrong.push(format!("{lang}, tribe {tribe}, {} × {}, {name}: {first} ({} in all)", glass.w, glass.h, found.len()));
                            break;
                        }
                    }
                });
            }
        }
    }
    for w in &wrong {
        println!("{w}");
    }
    assert!(wrong.is_empty(), "{} windows are not as they should be", wrong.len());
}

fn faults_of(t: &mut Try, glass: Glass) -> Vec<String> {
    faults(&lay(&t.phone.page, glass, &mut t.phone.fonts, &[], 0.0), glass)
}
