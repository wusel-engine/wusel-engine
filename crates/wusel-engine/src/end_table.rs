//! The table that ends a match of Settlers IV: economy and military of every
//! player (start screens, container 13), and all numbers of one player
//! (container 21); an economic contest ends with its seven goods instead
//! (container 22). Words and pictures are the game's own.

use crate::painter::{MCtl, own_control};
use crate::scene::Scene;
use crate::settings_ui::Key;
use std::collections::{BTreeMap, HashMap};
use wusel_formats::guidat::GuiDat;
use wusel_game::game::Game;
use wusel_game::ids::good;
use wusel_game::military::{DARK_TRIBE, bt};
use wusel_game::tally::Account;
use wusel_game::vehicle::vt;

/// Lines the table has room for.
const LINES: usize = 8;
/// Below the lines of a match with more players: which are shown, and the buttons to the others.
/// The game's files do not have them.
const WHICH: u16 = 60_001;
const BACK: u16 = 60_002;
const NEXT: u16 = 60_003;
/// Numbers of teams that the game has no picture of, one for each line.
const TEAMS: u16 = 60_010;
/// Rows of the page about one player.
const ROWS: usize = 10;
/// The numbers and the pictures of the seven goods of a contest.
const GOODS: [(u16, u16); 7] = [(2715, 2768), (2723, 2769), (2731, 2770), (2739, 2771), (2747, 2772), (2755, 2773), (2787, 2778)];

/// Pictures of the goods in the menu's file.
fn good_picture(g: u8) -> u16 {
    let g = wusel_game::folk::good_like(g);
    const OF: [u16; good::ORIGINAL] = [
        0, 281, 280, 279, 305, 304, 302, 314, 301, 299, 290, 298, 297, 296, 313, 295, 294, 293, 312, 292, 303, 278, 311, 283, 291, 310, 289,
        309, 308, 307, 288, 306, 300, 287, 284, 286, 285, 282, 330, 328, 329, 327, 331,
    ];
    OF.get(usize::from(g)).copied().unwrap_or(0)
}

fn said(s: String) -> MCtl {
    MCtl { text: Some(s), ..MCtl::default() }
}

fn shown(picture: u16) -> MCtl {
    MCtl { image: Some((picture, 0)), ..MCtl::default() }
}

fn hidden(yes: bool) -> MCtl {
    MCtl { hidden: yes, ..MCtl::default() }
}

fn team(t: u8) -> MCtl {
    MCtl { hidden: !(1..=8).contains(&t), ..shown(114 + u16::from(t)) }
}

/// The number of a team without a picture, over the place of the picture.
fn team_number(t: u8) -> MCtl {
    MCtl { hidden: t <= 8, font: Some(3), ..said(t.to_string()) }
}

fn outcome(won: Option<bool>) -> MCtl {
    shown(match won {
        None => 251,
        Some(false) => 252,
        Some(true) => 253,
    })
}

#[derive(Clone, Debug, Default)]
pub struct Table {
    pub map: String,
    /// "hh:mm:ss"
    pub time: String,
    /// Key of a generated map, to copy.
    pub key: Option<String>,
    /// The goods of an economic contest.
    pub contest: Option<[u8; 7]>,
    pub lines: Vec<Line>,
}

#[derive(Clone, Debug, Default)]
pub struct Line {
    pub name: String,
    pub tribe: u8,
    /// 1-based.
    pub team: u8,
    pub colour: u8,
    /// None: the match was left undecided.
    pub won: Option<bool>,
    pub account: Account,
    /// What the player has of the contest's goods.
    pub stock: [u32; 7],
    rows: Vec<Row>,
}

/// A row of the page about one player: words by their number in the game.
#[derive(Clone, Debug, PartialEq)]
enum Row {
    /// Large and small headings.
    Head(u16),
    Sub(u16),
    Rule,
    Gap,
    Number(u16, u32),
    Percent(u16, u32),
}

/// What is shown of the table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Look {
    /// The second of the two tabs: military, or the teams of a contest.
    pub second: bool,
    /// First player / first row shown.
    pub first: usize,
    /// All about this player.
    pub player: Option<usize>,
}

/// The help on a control.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tip {
    /// A text of the game by number.
    Text(u16),
    Good(u8),
    /// The players before those that are shown, or after them.
    Players(bool),
}

/// What a click on the table does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Click {
    Leave,
    Copy(String),
    None,
}

fn rows(g: &Game, player: u8, a: &Account) -> Vec<Row> {
    use Row::{Gap, Head, Number, Percent, Rule, Sub};
    let p = &g.players[usize::from(player) - 1];
    let had = |goods: &[u8]| g.had(player, goods);
    let house = |b: u16| p.tally.buildings.get(&b).copied().unwrap_or(0);
    let man = |s: u16| p.tally.people.get(&s).copied().unwrap_or(0);
    let dark = p.tribe == DARK_TRIBE;
    let mut r = vec![
        Head(2353),
        Rule,
        Number(2355, a.settlers),
        Number(2357, a.buildings),
        Percent(2359, a.land),
        Number(2361, a.mined),
        Number(2363, had(&[good::COAL])),
        Number(2365, had(&[good::IRONORE])),
        Number(2371, had(&[good::GOLDORE])),
        Number(2369, had(&[good::SULFUR])),
        Number(2373, a.food),
        Number(2377, had(&[good::FISH])),
        Number(2375, had(&[good::BREAD])),
        Number(2379, had(&[good::MEAT])),
        Number(2381, a.mana),
        Gap,
        Head(2385),
        Rule,
    ];
    let towers = [
        Sub(2391),
        Number(2389, house(bt::SMALL_TOWER)),
        Number(2393, house(bt::BIG_TOWER)),
        Number(2397, house(bt::CASTLE)),
        Gap,
    ];
    if dark {
        // (the one of the campaigns has no towers)
        if g.dark_playable(player) {
            r.extend(towers);
        }
        r.push(Number(2407, house(49)));
    } else {
        r.extend(towers);
        r.extend([
            Sub(2399),
            Number(2401, house(20)),
            Number(2403, house(19)),
            Number(2405, house(22)),
        ]);
    }
    r.push(Gap);
    // three levels of a kind of soldier
    let levels = |r: &mut Vec<Row>, name: u16, first: u16| {
        let of = |i: u16| Number(2411 + 2 * i, man(first + i));
        r.extend([Sub(name), of(0), of(1), of(2), Gap]);
    };
    if dark {
        r.extend([Number(2417, man(29)), Number(2421, man(32))]);
        let more = [(2352, 54), (2354, 52), (2356, 55)];
        r.extend(more.into_iter().filter(|(_, s)| man(*s) > 0).map(|(t, s)| Number(t, man(s))));
        r.push(Gap);
    } else {
        levels(&mut r, 2409, 29);
        levels(&mut r, 2419, 32);
        let (name, first) = match wusel_game::folk::kin(p.tribe) {
            0 => (2350, 35),
            1 => (2423, 38),
            2 => (2348, 41),
            _ => (282, 61),
        };
        let first = wusel_game::folk::get(p.tribe).map_or(first, |f| f.fighter);
        levels(&mut r, name, first);
        r.pop();
        r.extend([Number(2358, man(44)), Gap]);
    }
    let stats = g.veh.stats.get(usize::from(player) - 1).cloned().unwrap_or_default();
    let built = |kinds: &[u8]| kinds.iter().map(|k| stats.produced[usize::from(*k)]).sum();
    let mil = g.mil.players.get(usize::from(player) - 1);
    r.extend([
        Sub(2360),
        Number(2362, built(&[vt::WARSHIP])),
        Number(2364, built(&[vt::FERRY, vt::TRANSPORT])),
        Number(2366, built(&[vt::WARMACHINE])),
        Gap,
        Number(2372, a.beaten),
        Number(2370, a.fallen),
        Gap,
        Number(2374, stats.kills.iter().sum()),
        Number(2378, stats.losses.iter().sum()),
        Gap,
        Number(2376, mil.map_or(0, |m| m.towers_captured)),
        Number(2380, mil.map_or(0, |m| m.towers_lost)),
    ]);
    r
}

impl Scene {
    /// The table of the match as it stands; `won`: how it ended.
    pub fn end_table(&self, won: Option<bool>, title: &str) -> Table {
        let g = self.game();
        let names = crate::table::names(&self.session, &crate::table::people(&self.session));
        let me = g.alliance(self.own_player());
        let lost = |p: u8| g.mil.players.get(usize::from(p) - 1).is_some_and(|m| m.lost);
        let all = 1..=g.players.len() as u8;
        let winners = won.map(|won| if won { me } else if let Some(team) = g.winner().filter(|t| *t != 0) { team } else { all.clone().find(|p| !lost(*p) && g.alliance(*p) != me).map_or(0, |p| g.alliance(p)) });
        let contest = (g.script.setup.mode == 3).then_some(g.script.setup.economy_goods);
        let stock = |p: u8| {
            let all = g.stock(p);
            contest.unwrap_or_default().map(|good| all.get(usize::from(good)).copied().unwrap_or(0))
        };
        let line = |(p, account): (u8, Account)| Line {
            name: names.get(&p).cloned().unwrap_or_else(|| self.computer_name(p)),
            tribe: g.players[usize::from(p) - 1].tribe,
            team: g.alliance(p),
            colour: self.ui.worn.drawn(p - 1) as u8,
            won: winners.map(|w| g.alliance(p) == w),
            rows: rows(g, p, &account),
            account,
            stock: stock(p),
        };
        let part = |p: &u8| g.script.setup.slots.get(usize::from(*p) - 1).is_none_or(|s| s.kind != 0 && s.team != 0);
        let seconds = crate::ui::script::game_seconds(g.clock());
        let map = &g.script.setup.script_name;
        let stem = std::path::Path::new(map).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        Table {
            key: wusel_game::randmap::key_of_name(&stem).map(str::to_owned),
            map: if title.is_empty() { stem } else { title.to_owned() },
            contest,
            time: format!("{:02}:{:02}:{:02}", seconds / 3600, seconds / 60 % 60, seconds % 60),
            lines: all.zip(g.accounts()).filter(|(p, _)| part(p)).map(line).collect(),
        }
    }

    /// A computer player is called as its map says, else as the game's list.
    fn computer_name(&self, player: u8) -> String {
        let i = usize::from(player) - 1;
        let names = &self.game().script.setup.names;
        let own = names.get(i).filter(|n| !n.is_empty()).cloned();
        // (the game has eight names: the others are told apart by their number)
        own.or_else(|| self.ui.ai_name(i)).unwrap_or_else(|| format!("{} {player}", tr!("sp-ai-player")))
    }
}

/// Adds the line that turns to the other players to the pages of the menu's file, and places for
/// the numbers of teams.
pub fn add(dat: &mut GuiDat) {
    for page in [13, 22] {
        let Some(c) = dat.containers.get_mut(page).and_then(Option::as_mut) else { continue };
        c.controls.push(own_control(WHICH, [324, 506, 152, 24], 4, (0, 0)));
        c.controls.push(own_control(BACK, [300, 506, 24, 24], 17, (111, 112)));
        c.controls.push(own_control(NEXT, [476, 506, 24, 24], 17, (113, 114)));
    }
    for (page, pictures) in [(13, 2594..=2601), (22, 2699..=2706), (21, 2138..=2138)] {
        let Some(c) = dat.containers.get_mut(page).and_then(Option::as_mut) else { continue };
        let places: Vec<_> = c.controls.iter().filter(|k| pictures.contains(&k.id)).map(|k| (k.id - pictures.start(), [k.x, k.y, k.width, k.height])).collect();
        c.controls.extend(places.into_iter().map(|(i, at)| own_control(TEAMS + i, at, 4, (0, 0))));
    }
}

/// The picture of a tribe on the menu's pages.
fn tribe(t: u8) -> u16 {
    crate::spmenu::race_image(t)
}

impl Table {
    /// How the page opens: on the military numbers, or on the two sides of a
    /// contest.
    pub fn look(&self) -> Look {
        Look { second: true, first: 0, player: None }
    }

    /// The container of the menu's file.
    pub fn page(&self, look: &Look) -> usize {
        match (look.player, self.contest) {
            (Some(_), _) => 21,
            (None, Some(_)) => 22,
            (None, None) => 13,
        }
    }

    /// The line that turns to the other players, if `n` are more than the page has lines for.
    fn others(&self, look: &Look, n: usize) -> [(u16, MCtl); 3] {
        let last = (look.first + LINES).min(n);
        let which = MCtl { font: Some(3), ..said(format!("{}-{last} / {n}", look.first + 1)) };
        let button = |end: bool| MCtl { disabled: end, ..MCtl::default() };
        let all = [(WHICH, which), (BACK, button(look.first == 0)), (NEXT, button(last == n))];
        all.map(|(id, c)| (id, MCtl { hidden: n <= LINES, ..c }))
    }

    /// A key turns the page: one line or a page up or down, to the first or the last.
    pub fn key(&self, look: &mut Look, key: Key) {
        let page = if look.player.is_some() { ROWS } else { LINES } as i32;
        let all = i32::from(u16::MAX);
        let by = match key {
            Key::Up => 1,
            Key::Down => -1,
            Key::PageUp => page,
            Key::PageDown => -page,
            Key::Home => all,
            Key::End => -all,
            _ => return,
        };
        self.scroll(look, by);
    }

    pub fn scroll(&self, look: &mut Look, by: i32) {
        let max = match look.player.and_then(|p| self.lines.get(p)) {
            Some(l) => l.rows.len().saturating_sub(ROWS),
            None => self.lines.len().saturating_sub(LINES),
        };
        look.first = (look.first as i32 - by).clamp(0, max as i32) as usize;
    }

    /// A click on control `id`.
    pub fn click(&self, look: &mut Look, id: u16) -> Click {
        match (look.player, id) {
            (None, 2567 | 2680) => return Click::Leave,
            (None, 2584 | 2690) => (look.second, look.first) = (false, 0),
            (None, 2585 | 2689) => (look.second, look.first) = (true, 0),
            (None, 2568..=2575) => {
                let p = look.first + usize::from(id - 2568);
                if p < self.lines.len() {
                    *look = Look { player: Some(p), first: 0, ..*look };
                }
            }
            (None, BACK) => self.scroll(look, LINES as i32),
            (None, NEXT) => self.scroll(look, -(LINES as i32)),
            (None, 2673 | 2795) => return self.key.clone().map_or(Click::None, Click::Copy),
            (Some(_), 2106) => *look = Look { player: None, first: 0, ..*look },
            (Some(_), 2135) => self.scroll(look, -1),
            (Some(_), 2136) => self.scroll(look, 1),
            _ => {}
        }
        Click::None
    }

    /// The help on control `id`.
    pub fn tip(&self, look: &Look, id: u16) -> Option<Tip> {
        if let (None, Some(goods)) = (look.player, self.contest)
            && let Some(i) = GOODS.iter().position(|g| g.1 == id)
        {
            return Some(Tip::Good(goods[i]));
        }
        if let BACK | NEXT = id {
            return Some(Tip::Players(id == NEXT));
        }
        let heads: [u16; 6] = if look.second { [871, 866, 868, 867, 869, 3842] } else { [860, 855, 857, 859, 856, 858] };
        let won = |first: u16| Some(self.lines.get(look.first + usize::from(id - first))?.won);
        Some(Tip::Text(match (look.player, id) {
            (None, 2584) => 854,
            (None, 2585) => 865,
            (None, 2567 | 2680) => 851,
            (None, 2662 | 2767) | (Some(_), 2111) => 861,
            (None, 2661 | 2766) => 864,
            (None, 2568..=2575 | 2779..=2786) => 872,
            (None, 2576..=2583 | 2681..=2688) | (Some(_), 2139) => 853,
            (None, 2586..=2593 | 2691..=2698) | (Some(_), 2137) => 873,
            (None, 2594..=2601 | 2699..=2706 | TEAMS..=60_017) | (Some(_), 2138 | TEAMS) => 874,
            (None, 2602..=2609 | 2707..=2714) => match won(if id < 2707 { 2602 } else { 2707 })? {
                None => 862,
                Some(false) => 863,
                Some(true) => 876,
            },
            (None, 2663..=2668) => heads[usize::from(id - 2663)],
            (Some(_), 2106) => 850,
            _ => return None,
        }))
    }

    /// Texts and pictures of the page's controls; `text` reads the game's
    /// words by number.
    pub fn states(&self, look: &Look, text: impl Fn(u16) -> String) -> HashMap<u16, MCtl> {
        match look.player.and_then(|p| self.lines.get(p)) {
            Some(l) => self.about(l, look.first, text),
            None if self.contest.is_some() => self.goods(look, text),
            None => self.overview(look, text),
        }
    }

    fn overview(&self, look: &Look, text: impl Fn(u16) -> String) -> HashMap<u16, MCtl> {
        let mut st: BTreeMap<u16, MCtl> = BTreeMap::new();
        for (id, t) in [(2658, 875), (2659, 864), (2660, 861)] {
            st.insert(id, said(text(t)));
        }
        st.insert(2661, said(self.map.clone()));
        st.insert(2662, said(self.time.clone()));
        st.insert(2584, MCtl { pressed: !look.second, ..MCtl::default() });
        st.insert(2585, MCtl { pressed: look.second, ..MCtl::default() });
        st.insert(2673, hidden(self.key.is_none()));
        let heads: [u16; 6] = if look.second { [246, 241, 243, 242, 244, 333] } else { [240, 235, 237, 239, 236, 238] };
        for (id, n) in (2663..).zip(heads) {
            st.insert(id, shown(n));
        }
        st.extend(self.others(look, self.lines.len()));
        let best = self.lines.iter().map(|l| l.account.score).max().unwrap_or(0);
        for i in 0..LINES as u16 {
            let Some(l) = self.lines.get(look.first + usize::from(i)) else {
                for first in [2568, 2576, 2586, 2594, 2602] {
                    st.insert(first + i, hidden(true));
                }
                continue;
            };
            st.insert(2568 + i, said(l.name.clone()));
            st.insert(2576 + i, shown(2 * u16::from(l.colour % 8)));
            st.insert(2586 + i, shown(tribe(l.tribe)));
            st.insert(2594 + i, team(l.team));
            st.insert(TEAMS + i, team_number(l.team));
            st.insert(2602 + i, outcome(l.won));
            let a = &l.account;
            let percent = |n: u32| format!("{n}%");
            let numbers = if look.second {
                [a.soldiers.to_string(), a.beaten.to_string(), percent(a.offence), percent(a.defence), a.towers.to_string(), a.score.to_string()]
            } else {
                [a.settlers.to_string(), a.buildings.to_string(), percent(a.land), a.mined.to_string(), a.food.to_string(), a.mana.to_string()]
            };
            for (first, n) in (2610..).step_by(LINES).zip(numbers) {
                st.insert(first + i, said(n));
            }
            // the highest score stands out
            let font = if a.score == best { 0 } else { 1 };
            if look.second && let Some(c) = st.get_mut(&(2650 + i)) {
                c.font = Some(font);
            }
        }
        st.into_iter().collect()
    }

    /// The goods of a contest: by player, or by the two sides.
    fn goods(&self, look: &Look, text: impl Fn(u16) -> String) -> HashMap<u16, MCtl> {
        let mut st = HashMap::new();
        for (id, t) in [(2763, 875), (2764, 864), (2765, 861)] {
            st.insert(id, said(text(t)));
        }
        st.insert(2766, said(self.map.clone()));
        st.insert(2767, said(self.time.clone()));
        // two players are the two sides already
        let sides_only = self.lines.len() < 3;
        st.insert(2689, MCtl { pressed: look.second && !sides_only, ..MCtl::default() });
        st.insert(2690, MCtl { pressed: !look.second, hidden: sides_only, ..MCtl::default() });
        st.insert(2795, hidden(self.key.is_none()));
        for ((_, id), g) in GOODS.into_iter().zip(self.contest.unwrap_or_default()) {
            st.insert(id, shown(good_picture(g)));
        }
        let sides: Vec<Line> = if look.second {
            let side = |first: bool| {
                let of = || self.lines.iter().filter(move |l| (l.team == 1) == first);
                let mut stock = [0; 7];
                of().for_each(|l| (0..7).for_each(|i| stock[i] += l.stock[i]));
                let number = if first { 1 } else { 2 };
                Line { name: format!("Team {number}"), team: number, won: of().next().and_then(|l| l.won), stock, ..Line::default() }
            };
            vec![side(true), side(false)]
        } else {
            self.lines.iter().skip(look.first).take(LINES).cloned().collect()
        };
        st.extend(self.others(look, if look.second { sides.len() } else { self.lines.len() }));
        let all: Vec<[u32; 7]> = if look.second { sides.iter().map(|l| l.stock).collect() } else { self.lines.iter().map(|l| l.stock).collect() };
        for i in 0..LINES {
            let id = i as u16;
            let Some(l) = sides.get(i) else {
                for first in [2779, 2681, 2691, 2699, 2707] {
                    st.insert(first + id, hidden(true));
                }
                continue;
            };
            st.insert(2779 + id, said(l.name.clone()));
            st.insert(2681 + id, MCtl { hidden: look.second, ..shown(2 * u16::from(l.colour % 8)) });
            st.insert(2691 + id, MCtl { hidden: look.second, ..shown(tribe(l.tribe)) });
            st.insert(2699 + id, team(l.team));
            st.insert(TEAMS + id, team_number(l.team));
            st.insert(2707 + id, outcome(l.won));
            for (k, (first, _)) in GOODS.into_iter().enumerate() {
                // white leads, red is behind
                let most = all.iter().map(|s| s[k]).max().unwrap_or(0);
                let font = if l.stock[k] == most { 1 } else { 2 };
                st.insert(first + id, MCtl { font: Some(font), ..said(l.stock[k].to_string()) });
            }
        }
        st
    }

    fn about(&self, l: &Line, first: usize, text: impl Fn(u16) -> String) -> HashMap<u16, MCtl> {
        let mut st = HashMap::new();
        for (id, t) in [(2107, 2347), (2109, 2349), (2108, 2351)] {
            st.insert(id, said(text(t)));
        }
        st.insert(2110, said(l.name.clone()));
        st.insert(2111, said(self.time.clone()));
        st.insert(2137, shown(tribe(l.tribe)));
        st.insert(2138, team(l.team));
        st.insert(TEAMS, team_number(l.team));
        st.insert(2139, shown(1 + 2 * u16::from(l.colour % 8)));
        for (i, r) in (0u16..).zip(l.rows.iter().skip(first).take(ROWS)) {
            let (word, number, font) = match *r {
                Row::Head(t) => (text(t), String::new(), 17),
                Row::Sub(t) => (text(t), String::new(), 0),
                Row::Number(t, n) => (text(t), n.to_string(), 1),
                Row::Percent(t, n) => (text(t), format!("{n}%"), 1),
                Row::Rule | Row::Gap => continue,
            };
            st.insert(2115 + i, MCtl { font: Some(font), ..said(word) });
            st.insert(2125 + i, said(number));
        }
        st
    }

    /// Rows of the page about one player that are a line.
    pub fn rules(&self, look: &Look) -> Vec<u16> {
        let Some(l) = look.player.and_then(|p| self.lines.get(p)) else { return Vec::new() };
        (2115..).zip(l.rows.iter().skip(look.first).take(ROWS)).filter(|(_, r)| **r == Row::Rule).map(|(id, _)| id).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table(players: usize) -> Table {
        let line = |i: usize| Line {
            name: format!("P{i}"),
            team: (1 + i) as u8,
            colour: i as u8,
            account: Account { score: 10 * i as u32, ..Account::default() },
            rows: vec![Row::Head(1), Row::Rule, Row::Number(2, 3)].into_iter().cycle().take(14).collect(),
            ..Line::default()
        };
        Table { lines: (0..players).map(line).collect(), ..Table::default() }
    }

    #[test]
    fn a_line_for_everybody_and_a_page_for_each() {
        let t = table(10);
        let mut look = t.look();
        assert_eq!((t.page(&look), look.second), (13, true));
        let text = |n: u16| n.to_string();
        assert_eq!(t.states(&look, text)[&2568].text.as_deref(), Some("P0"));
        t.scroll(&mut look, -5);
        assert_eq!(look.first, 2);
        let st = t.states(&look, text);
        assert_eq!((st[&2575].text.as_deref(), st[&2657].font), (Some("P9"), Some(0)));
        assert_eq!(t.click(&mut look, 2569), Click::None);
        assert_eq!((look.player, look.first), (Some(3), 0));
        assert_eq!(t.rules(&look), [2116, 2119, 2122]);
        for _ in 0..9 {
            t.click(&mut look, 2135);
        }
        assert_eq!(look.first, 4);
        assert_eq!(t.click(&mut look, 2567), Click::None, "the overview's button is not on this page");
        t.click(&mut look, 2106);
        assert_eq!(t.click(&mut look, 2567), Click::Leave);
    }

    #[test]
    fn everybody_can_be_reached() {
        let text = |n: u16| n.to_string();
        for (n, contest) in [(2, None), (8, None), (12, None), (40, Some([20; 7])), (250, None), (250, Some([20; 7]))] {
            let t = Table { contest, ..table(n) };
            // (the contest's page opens on the two sides, which are never more than eight)
            let mut look = Look { second: contest.is_none(), ..t.look() };
            assert_eq!(t.states(&look, text)[&WHICH].hidden, n <= 8, "{n} players");
            let first = if contest.is_some() { 2779 } else { 2568 };
            let mut seen = std::collections::BTreeSet::new();
            loop {
                let st = t.states(&look, text);
                seen.extend((first..first + 8).filter_map(|id| st[&id].text.clone()));
                if st[&NEXT].hidden || st[&NEXT].disabled {
                    break;
                }
                t.click(&mut look, NEXT);
            }
            assert_eq!(seen.len(), n);
            t.key(&mut look, Key::Home);
            assert_eq!(look.first, 0);
            t.key(&mut look, Key::PageDown);
            assert_eq!(look.first, n.saturating_sub(8).min(8));
            t.click(&mut look, BACK);
            assert_eq!(look.first, 0);
        }
    }

    #[test]
    fn unused_lines_are_empty() {
        let t = table(2);
        let st = t.states(&Look { second: false, ..t.look() }, |n| n.to_string());
        assert!(st[&2570].hidden && st[&2604].hidden && !st[&2569].hidden);
        assert!(st[&2584].pressed && st[&2673].hidden);
    }

    #[test]
    fn a_contest_by_player_and_by_side() {
        let mut t = Table { contest: Some([20, 21, 22, 7, 9, 10, 11]), ..table(3) };
        for (i, l) in t.lines.iter_mut().enumerate() {
            l.stock[0] = 5 * i as u32;
        }
        let mut look = t.look();
        assert_eq!((t.page(&look), look.second), (22, true));
        assert_eq!(t.click(&mut look, 2690), Click::None);
        assert!(!look.second);
        let text = |n: u16| n.to_string();
        let st = t.states(&look, text);
        assert_eq!((st[&2717].text.as_deref(), st[&2717].font, st[&2716].font), (Some("10"), Some(1), Some(2)));
        assert!(st[&2782].hidden && !st[&2690].hidden);
        assert_eq!(t.tip(&look, 2768), Some(Tip::Good(20)));
        assert_eq!(t.click(&mut look, 2689), Click::None);
        let st = t.states(&look, text);
        assert_eq!((st[&2715].text.as_deref(), st[&2716].text.as_deref()), (Some("0"), Some("15")));
        assert!(st[&2781].hidden && st[&2691].hidden);
        assert_eq!(t.click(&mut look, 2680), Click::Leave);
    }
}
