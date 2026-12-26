// SPDX-License-Identifier: GPL-3.0-or-later

//! "My start" ([`MyStart`]): what somebody has set for the economy in one match of Settlers IV, and
//! the ordinary orders that set it again when the next one begins. The files are in
//! [`remembered`](crate::remembered).

use crate::{options, session::Session};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Mutex};
use wusel_formats::{defines, own};
use wusel_game::{
    game::Command,
    habits::{Habits, PARTS, Part},
    ids::settler::CARRIER,
};
use wusel_match::{GameId, Match, files, setup::Tribe};
use wusel_menu::world::{MyStart, tribe_tag};

/// So many goods of the order of transport are named.
const NAMED: usize = 8;

/// What is in [`MyStart::habits`].
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Kept {
    /// Whose match it was, and the goods they have: several peoples have words of their own.
    tribe: u8,
    goods: Vec<u8>,
    #[serde(flatten)]
    habits: Habits,
}

/// Whether there is such a match, and whose it is: the first one at this screen.
fn player_of(session: &Session) -> Option<u8> {
    let g = session.running().only_s4()?;
    session.local_players().into_iter().find(|p| *p > 0 && usize::from(*p) <= g.players.len())
}

/// What is set in this match now, with the people it is for.
pub fn of_match(session: &Session) -> Option<MyStart> {
    let player = player_of(session)?;
    let g = session.running().only_s4()?;
    let habits = g.habits_of(player)?;
    let p = &g.players[usize::from(player) - 1];
    let mut goods = p.transport.clone();
    goods.sort_unstable();
    let kept = Kept { tribe: p.tribe, goods, habits };
    let peoples = [tag_of(p.tribe)].into();
    Some(MyStart { peoples, told: told(&kept), habits: serde_json::to_value(kept).ok()?, ..MyStart::default() })
}

fn tag_of(tribe: u8) -> String {
    tribe_tag(Tribe { game: GameId::S4, number: tribe })
}

/// All that are kept, with their words.
pub fn all() -> Vec<MyStart> {
    let mut all = crate::remembered::starts();
    for s in &mut all {
        s.told = serde_json::from_value(s.habits.clone()).map(|k| told(&k)).unwrap_or_default();
    }
    all
}

/// A match begins: whoever plays a people with such a start gives its orders. (A campaign and a match
/// that goes on have their own.)
pub fn give(session: &mut Session) {
    let begins = session.running().tick() == 0 && !session.is_replay() && !session.is_again() && !options::campaign();
    let Some(player) = player_of(session).filter(|_| begins) else { return };
    let orders = orders(session.running(), player, &crate::remembered::starts());
    if !orders.is_empty() {
        log::info!("{} orders of a start of their own for player {player}", orders.len());
    }
    orders.into_iter().for_each(|o| session.command(player, o));
}

fn orders(m: &Match, player: u8, starts: &[MyStart]) -> Vec<Command> {
    let Some(g) = m.only_s4().filter(|g| !g.script.setup.campaign) else { return Vec::new() };
    let tag = tag_of(g.players[usize::from(player) - 1].tribe);
    let Some(s) = starts.iter().find(|s| s.peoples.contains(&tag)) else { return Vec::new() };
    let Ok(kept) = serde_json::from_value::<Kept>(s.habits.clone()) else { return Vec::new() };
    let parts: Vec<Part> = PARTS.into_iter().filter(|p| !s.without.contains(p.key())).collect();
    g.orders_for(player, &kept.habits, &parts)
}

// ---- in words ----

type Titles = HashMap<String, Vec<(String, String)>>;

/// What the game calls everything. Reading that takes some frames: it is done once for a language.
pub fn titles() -> Arc<Titles> {
    static READ: Mutex<Option<(String, Arc<Titles>)>> = Mutex::new(None);
    let mut read = READ.lock().unwrap_or_else(|e| e.into_inner());
    let language = crate::tr::language();
    if read.as_ref().is_none_or(|r| r.0 != language) {
        let all = files::folder(GameId::S4).map(|f| crate::ui::tables::all_titles(&f)).unwrap_or_default();
        *read = Some((language, all.into()));
    }
    read.as_ref().map(|r| r.1.clone()).unwrap_or_default()
}

/// The parts that are not as usual.
fn told(k: &Kept) -> Vec<(String, String)> {
    let titles = titles();
    let own_words: HashMap<String, String> = crate::ui::own_titles().collect();
    type Table = &'static [(i32, &'static str)];
    let name = |(theirs, ours): (Table, Table), n: i32| {
        let Some(word) = defines::name(theirs, n).or_else(|| defines::name(ours, n)) else { return format!("#{n}") };
        let has = |good: &str| k.goods.iter().any(|g| defines::name(defines::GOODS, (*g).into()) == Some(good));
        let known = titles.get(word).and_then(|words| crate::ui::tables::title_of(words, k.tribe, has));
        known.or_else(|| own_words.get(word).cloned()).unwrap_or_else(|| word.split_once('_').map_or(word, |w| w.1).to_lowercase())
    };
    let good = |n: u8| name((defines::GOODS, own::GOODS), n.into());
    let house = |n: u16| name((defines::BUILDING_TYPES, own::BUILDING_TYPES), n.into());
    let people = |n: u16| name((defines::SETTLER_TYPES, own::SETTLER_TYPES), n.into());
    let count = |(n, of): &(u8, u8)| if *of >= 100 { format!("{} ∞", good(*n)) } else { format!("{} {of}", good(*n)) };
    let list = |all: Vec<String>| all.join(", ");
    let parts = |all: Vec<String>| all.into_iter().filter(|p| !p.is_empty()).collect::<Vec<_>>().join(" · ");
    let h = &k.habits;
    let words = |part: Part| match part {
        Part::Transport => {
            let more = if h.transport.len() > NAMED { " …" } else { "" };
            list(h.transport.iter().take(NAMED).map(|g| good(*g)).collect()) + more
        }
        Part::Shares => {
            let mut houses: BTreeMap<u16, Vec<String>> = BTreeMap::new();
            h.shares.iter().for_each(|&(of, g, n)| houses.entry(of).or_default().push(format!("{} {n} %", good(g))));
            parts(houses.into_iter().map(|(of, goods)| format!("{}: {}", house(of), list(goods))).collect())
        }
        Part::Weapons => {
            let shares = list(h.weapons.shares.iter().map(|(g, n)| format!("{} {n} %", good(*g))).collect());
            let only = if h.weapons.by_shares == Some(false) { tr!("page-my-start-only-orders") } else { String::new() };
            parts(vec![shares, list(h.weapons.orders.iter().map(count).collect()), only])
        }
        Part::Trades => {
            let kept = h.carriers.map_or(String::new(), |n| format!("{} ≥ {n}", people(CARRIER)));
            parts(vec![list(h.trades.iter().map(|(t, n)| format!("{} {n}", people(*t))).collect()), kept])
        }
        Part::Tools => list(h.tools.iter().map(count).collect()),
    };
    PARTS.into_iter().filter(|p| !h.is_usual(*p)).map(|p| (p.key().to_string(), words(p))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use wusel_game::ids::good;

    /// What was set in one match comes back in the next one, for this people only, and says what it is.
    #[test]
    fn from_one_match_to_the_next() {
        let Some(folder) = files::folder(GameId::S4) else { return };
        let Ok(rules) = wusel_game::rules::Rules::load(&folder, false) else { return };
        let Ok(map) = wusel_formats::map::MapFile::open(&folder.join("Map/Multiplayer/Rush Me.map")) else { return };
        let game = wusel_game::game::Game::from_map(&map, Arc::new(rules)).unwrap();
        let fresh = || Session::local(Match::from(game.clone()), 1);
        let mut s = fresh();
        let set = [Command::SetToolOrder { player: 1, good: good::SAW, count: 100 }, Command::SetWeaponPercent { player: 1, good: good::BOW, percent: 85 }];
        s.running_mut().unwrap().step(&set.clone().map(|c| (1, c.into())));
        let now = of_match(&s).unwrap();
        let of = |part: &str| now.told.iter().find(|t| t.0 == part).map(|t| t.1.clone()).unwrap_or_default();
        assert!(of("tools").ends_with(" ∞") && of("weapons").contains("85 %"), "{:?}", now.told);
        assert!(of("transport").is_empty(), "as usual");

        // (as it comes out of its file)
        let kept: MyStart = serde_json::from_str(&serde_json::to_string(&now).unwrap()).unwrap();
        assert_eq!(kept.habits, now.habits);
        let given = |s: &MyStart| orders(fresh().running(), 1, std::slice::from_ref(s));
        assert!(given(&kept).contains(&set[0]) && given(&kept).contains(&set[1]));
        let without = MyStart { without: ["tools".to_string()].into(), ..kept.clone() };
        assert!(!given(&without).contains(&set[0]) && given(&without).contains(&set[1]));
        let others = MyStart { peoples: Default::default(), ..kept };
        assert!(given(&others).is_empty());
    }
}
