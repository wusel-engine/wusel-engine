// SPDX-License-Identifier: GPL-3.0-or-later

//! The graphics a match can be shown with, and what they are called: for the choice of them ([`crate::look_choice`])
//! and the parts of which a player can mix their own. (What is shown, and until when, is kept in [`crate::options`].)

use crate::fade::Who;
use crate::home::into_3d;
use crate::options::{self, Game, Pictures, Shown, Stage};
use crate::remembered;
use wusel_match::{GameId, Match, files};

/// The game with this value of the options for pictures.
fn name(value: i32) -> String {
    LENDERS.get(value as usize - 1).map_or_else(String::new, |g| own_name(&[*g]))
}

/// Who can lend a whole land, in the order of the values from 1 on.
const LENDERS: [GameId; 3] = [GameId::S4, GameId::S3, GameId::S2];

/// Whose options count in a match with these games, how many of the [`LENDERS`] it takes pictures
/// from, and what is said if none of them is here.
fn borrower(games: &[GameId]) -> (Game, i32, &'static str) {
    let (game, needs) = match () {
        _ if games.contains(&GameId::S1) => (Game::S1, "look-needs-any"),
        _ if games.contains(&GameId::S2) => (Game::S2, "look-needs-other"),
        _ if games.contains(&GameId::Wl) => (Game::Widelands, "look-needs-any"),
        _ => (Game::S3, "look-needs-four"),
    };
    (game, lenders(&[game]) as i32, needs)
}

/// From how many of the [`LENDERS`] these games take pictures.
pub fn lenders(games: &[Game]) -> usize {
    match games {
        [Game::S3] => 1,
        [Game::S2] => 2,
        _ => LENDERS.len(),
    }
}

/// What a match with these games is shown with if the player is at home in `own` and has the
/// others as guests: as much as possible is from `own`.
fn as_guests(own: GameId, games: &[GameId]) -> Option<(Pictures, Shown)> {
    if games.contains(&own) {
        return None;
    }
    if games == [GameId::S4] {
        return (own == GameId::S3).then_some((Pictures::Tribes, Shown::Others));
    }
    let value = LENDERS.iter().position(|g| *g == own)? as i32 + 1;
    (value <= borrower(games).1).then_some((Pictures::Lands, Shown::Game(value)))
}

/// A match with these games begins. `own`: the game the player is at home in, if others are its
/// guests. Graphics they have chosen for always come before those of their own game.
pub fn begin(own: Option<GameId>, games: &[GameId]) {
    let kept = || remembered::get(&kept(options::lands(borrower(games).0)[0])) == true;
    options::lend(own.and_then(|own| as_guests(own, games)).filter(|l| l.0 != Pictures::Lands || !kept()));
}

/// Where it is remembered that graphics were chosen for always in the game of this option.
fn kept(key: &str) -> String {
    format!("{key}_kept")
}

/// Graphics that a match can be shown with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Look {
    /// The land and its people: the game's own, or those of another one.
    Land(Shown),
    /// Settlers I to IV in 3D.
    Solid,
    /// Settlers IV, with the HD graphics or without them.
    Fine(bool),
    /// Flat, and each part as the player wants it.
    Mixed(Mixture),
}

/// The options for the parts and their values. (Empty names at the end.)
pub type Mixture = [(&'static str, i32); PARTS];
const PARTS: usize = 5;

/// Something that can be shown in several ways, whatever the rest is shown with.
#[derive(Clone, Debug, PartialEq)]
pub struct Part {
    /// Its option.
    key: &'static str,
    pub title: String,
    /// What it can be, with the names of that.
    pub values: Vec<(i32, String)>,
    /// What it is in the player's own choice: its place among them.
    own: usize,
}

impl Part {
    fn new(kind: Pictures, key: &'static str, title: String, values: Vec<(i32, String)>) -> Part {
        let chosen = options::others(kind, key);
        let own = values.iter().position(|v| v.0 == chosen).unwrap_or(0);
        Part { key, title, values, own }
    }

    #[cfg(test)]
    pub fn sample(key: &'static str, values: &[i32]) -> Part {
        Part { key, title: String::new(), values: values.iter().map(|v| (*v, String::new())).collect(), own: 0 }
    }

    /// What it is when everything is shown like this: its place among them.
    pub fn within(&self, look: Look) -> usize {
        let at = |value: i32| self.values.iter().position(|v| v.0 == value);
        match look {
            Look::Land(Shown::Originals) | Look::Fine(false) => at(0).unwrap_or(self.own),
            Look::Land(Shown::Game(value)) => at(value).unwrap_or(0),
            Look::Land(Shown::Others) | Look::Fine(true) | Look::Solid => self.own,
            Look::Mixed(all) => all.iter().find(|p| p.0 == self.key).and_then(|p| at(p.1)).unwrap_or(self.own),
        }
    }
}

/// These parts, each with the value at its place.
pub fn mix(parts: &[Part], at: &[usize]) -> Look {
    let mut all: Mixture = [("", 0); PARTS];
    for (to, (part, at)) in all.iter_mut().zip(parts.iter().zip(at)) {
        *to = (part.key, part.values.get(*at).map_or(0, |v| v.0));
    }
    Look::Mixed(all)
}

/// Everything a match can be shown with here, and what it is shown with now.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Looks {
    /// With their names.
    pub all: Vec<(Look, String)>,
    pub now: usize,
    /// If there is only one: what others would need.
    pub alone: Option<String>,
    /// What can be mixed.
    pub parts: Vec<Part>,
}

impl Looks {
    /// What comes after what it is shown with now, and after the last the first: where there is no window to
    /// choose in. `ready`: nothing is missing for 3D.
    pub fn after(&self, ready: bool) -> Option<Look> {
        let n = self.all.len();
        (1..n).map(|by| self.all[(self.now + by) % n].0).find(|l| *l != Look::Solid || ready)
    }

    /// What the options are with these graphics, as far as they belong to them.
    fn values(&self, look: Look) -> Vec<(&'static str, i32)> {
        let value = |p: &Part| Some((p.key, p.values.get(p.within(look))?.0));
        match look {
            Look::Solid => vec![("view_3d", 1)],
            Look::Mixed(all) => all.into_iter().filter(|p| !p.0.is_empty()).collect(),
            _ => {
                // (the peoples of a game are its own only with its own graphics)
                let peoples = self.parts.first().filter(|_| look == Look::Land(Shown::Originals)).map(|p| options::peoples_beside(p.key));
                self.parts.iter().filter(|p| p.key != "sharpen").filter_map(value).chain(peoples.into_iter().flatten().map(|key| (key, 0))).collect()
            }
        }
    }

    pub fn name(&self, look: Look) -> String {
        match look {
            Look::Mixed(_) => tr!("look-mixed"),
            _ => self.all.iter().find(|l| l.0 == look).map_or_else(String::new, |l| l.1.clone()),
        }
    }
}

/// What the graphics of the match are called for whoever asks here; `None`: the option for it is off.
pub(crate) fn of(r: &crate::Running, who: Who) -> Option<Looks> {
    match who {
        Who::Table => of_match(r.table.as_ref()?.session.running()),
        Who::Beside => of_match(r.scene.as_ref()?.session.running()),
        Who::Scene => of_four(&r.scene.as_ref()?.session.running().games()),
    }
}

/// In a match: Settlers I, II and III and Widelands can have the pictures of others, as far as those games are here,
/// and Settlers I to IV can be seen in 3D, also with the rules of Widelands on a map of Settlers II. That stands there
/// also while something for it is missing: whoever takes it is asked then.
pub fn of_match(m: &Match) -> Option<Looks> {
    let (games, kind) = (m.games(), into_3d::kind(m));
    let (solid, ready) = (into_3d::is_possible(&kind), into_3d::is_ready(&kind));
    if !options::may_switch_pictures() && !(solid && options::wants_solid()) {
        return None;
    }
    let (game, most, needs) = borrower(&games);
    // (Settlers II after its own pictures, then III, then IV)
    let there: Vec<i32> = (1..=most).rev().filter(|v| options::may_switch_pictures() && files::folder(LENDERS[*v as usize - 1]).is_some()).collect();
    let stage = Stage { kind: Pictures::Lands, game, there: &there };
    let (round, mut now) = stage.all();
    let called = |shown: Shown| match shown {
        Shown::Originals => own_name(&games),
        Shown::Game(value) => name(value),
        Shown::Others => stage.chosen_game().map_or_else(|| tr!("look-mixed"), name),
    };
    let mut all: Vec<(Look, String)> = round.into_iter().map(|s| (Look::Land(s), called(s))).collect();
    if solid {
        all.insert(1, (Look::Solid, tr!("look-3d")));
        now = match now {
            _ if ready && options::shows_solid() => 1,
            0 => 0,
            later => later + 1,
        };
    }
    let alone = (all.len() < 2).then(|| tr!(needs));
    let titles = [tr!("look-part-buildings"), tr!("look-part-settlers"), tr!("look-part-goods"), tr!("look-part-nature"), tr!("look-part-ground")];
    let values = || -> Vec<(i32, String)> { [(0, own_name(&games))].into_iter().chain(there.iter().map(|v| (*v, name(*v)))).collect() };
    let mut parts: Vec<Part> = options::lands(game).into_iter().zip(titles).map(|(key, title)| Part::new(Pictures::Lands, key, title, values())).collect();
    if there.is_empty() {
        parts.clear();
    }
    Some(Looks { all, now, alone, parts })
}

/// There is something else to show in a match of Settlers IV, and nothing is missing for it.
pub fn four_has_others() -> bool {
    crate::hd::folder().is_some() || crate::solid::offered()
}

/// In a match with Settlers IV: with the HD graphics and without. If no other game is part of it, it can be seen in 3D.
pub fn of_four(games: &[GameId]) -> Option<Looks> {
    let (solid, ready) = (into_3d::is_possible(games), into_3d::is_ready(games));
    let may = options::may_switch_pictures();
    if !may && !(solid && options::wants_solid()) {
        return None;
    }
    let fine = crate::hd::folder().is_some();
    let on = fine && Stage { kind: Pictures::Fine, game: Game::S4, there: &[] }.all().1 == 1;
    // (whoever may only leave 3D comes back to what they have chosen)
    let flat = [false, true].into_iter().filter(|f| if may { !f || fine } else { *f == on });
    let mut all: Vec<_> = flat.map(|f| (Look::Fine(f), if f { tr!("look-s4-hd") } else { tr!("look-s4") })).collect();
    let mut now = all.iter().position(|l| l.0 == Look::Fine(on)).unwrap_or(0);
    if solid {
        if ready && options::shows_solid() {
            now = all.len();
        }
        all.push((Look::Solid, tr!("look-3d")));
    }
    let alone = (all.len() < 2).then(|| tr!("look-needs-files"));
    Some(Looks { all, now, alone, parts: if may && fine { parts_of_four() } else { Vec::new() } })
}

/// What can be mixed in Settlers IV with the HD graphics.
fn parts_of_four() -> Vec<Part> {
    let part = |key, title| {
        // (pictures of half the size stay what whoever has chosen them gets)
        let fine = Some(options::others(Pictures::Fine, key)).filter(|v| *v != 0).unwrap_or_else(|| options::best(key));
        Part::new(Pictures::Fine, key, title, vec![(0, tr!("opt-original")), (fine, "HD".into())])
    };
    let sharp = vec![(3, tr!("look-sharp-normal")), (4, tr!("look-sharp-strong"))];
    let strong = matches!(options::value("sharpen"), 2 | 4);
    vec![
        part("hd_graphics", tr!("look-part-pictures")),
        part("hd_ground", tr!("look-part-ground")),
        Part { key: "sharpen", title: tr!("opt-sharpen"), values: sharp, own: usize::from(strong) },
    ]
}

/// The match is shown with these of `all` from now on, and every other one of its game, too, if that is what the player
/// has said ([`options::keeps_look`]).
pub fn show(all: &Looks, look: Look) {
    if options::keeps_look() == Some(true) {
        return keep(all, look);
    }
    match look {
        Look::Land(shown) => options::show_pictures([(Pictures::Solid, Shown::Originals), (Pictures::Lands, shown)]),
        // (it is made of its own things: whatever was shown flat before comes back after it)
        Look::Solid => options::show_pictures([(Pictures::Solid, Shown::Others)]),
        Look::Fine(on) => {
            let shown = if on { Shown::Others } else { Shown::Originals };
            options::show_pictures([(Pictures::Solid, Shown::Originals), (Pictures::Fine, shown)]);
        }
        Look::Mixed(_) => {
            options::show_pictures([(Pictures::Solid, Shown::Originals)]);
            options::mix_pictures(&all.values(look));
        }
    }
}

/// From now on that is what the player has chosen.
fn keep(all: &Looks, look: Look) {
    let mut values = all.values(look);
    // (one option for all games that can be seen in 3D)
    if look != Look::Solid && options::wants_solid() && all.all.iter().any(|l| l.0 == Look::Solid) {
        values.push(("view_3d", 0));
    }
    options::choose_all(&values);
    if let Some(part) = all.parts.first().filter(|p| look != Look::Solid && options::is_land(p.key)) {
        remembered::set(&kept(part.key), true.into());
    }
}

/// What the game itself looks like.
fn own_name(games: &[GameId]) -> String {
    match games {
        [GameId::S1] => tr!("look-s1"),
        [GameId::S2] => tr!("look-s2"),
        [GameId::S3] => tr!("look-s3"),
        [GameId::S4] => tr!("look-s4"),
        [GameId::Wl] => "Widelands".into(),
        _ => tr!("look-own"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use GameId::*;

    #[test]
    fn guests_look_like_the_game_they_are_in() {
        let land = |value| Some((Pictures::Lands, Shown::Game(value)));
        assert_eq!(as_guests(S4, &[S3]), land(1));
        assert_eq!(as_guests(S3, &[S2]), land(2));
        assert_eq!(as_guests(S2, &[S1]), land(3));
        assert_eq!(as_guests(S2, &[Wl]), land(3));
        assert_eq!(as_guests(S3, &[S4]), Some((Pictures::Tribes, Shown::Others)));
        // these cannot lend what would be needed, and at home nothing changes
        assert_eq!([as_guests(S2, &[S3]), as_guests(S1, &[S2]), as_guests(Wl, &[S1]), as_guests(S2, &[S4])], [None; 4]);
        assert_eq!([as_guests(S4, &[S4]), as_guests(S3, &[S3, S4])], [None; 2]);
    }

    /// Whoever marks a whole game sees its parts change along, and can go on from there with one of them.
    #[test]
    fn parts_follow_the_whole_and_can_differ() {
        let part = |key, own| Part { key, title: String::new(), values: vec![(0, String::new()), (2, String::new()), (1, String::new())], own };
        let parts = [part("look_goods", 0), part("look_ground", 1)];
        let within = |look| parts.clone().map(|p| p.within(look));
        assert_eq!(within(Look::Land(Shown::Originals)), [0, 0]);
        assert_eq!(within(Look::Land(Shown::Game(1))), [2, 2]);
        assert_eq!([within(Look::Land(Shown::Others)), within(Look::Solid)], [[0, 1]; 2]);
        let mixed = mix(&parts, &[2, 1]);
        assert_eq!(mixed, Look::Mixed([("look_goods", 1), ("look_ground", 2), ("", 0), ("", 0), ("", 0)]));
        assert_eq!(within(mixed), [2, 1]);
        // there is no sharpness of the original: what the player has chosen stays
        let sharp = Part { key: "sharpen", title: String::new(), values: vec![(3, String::new()), (4, String::new())], own: 1 };
        assert_eq!([sharp.within(Look::Fine(false)), sharp.within(Look::Fine(true))], [1, 1]);
    }

    /// What is chosen for always is a value for each part, also where somebody took a whole game.
    #[test]
    fn whole_sets_can_be_kept() {
        let part = |key, values: &[i32]| Part::sample(key, values);
        let two = Looks { parts: vec![part("look_goods", &[0, 2, 1]), part("look_ground", &[0, 2, 1])], ..Looks::default() };
        assert_eq!(two.values(Look::Land(Shown::Game(1))), [("look_goods", 1), ("look_ground", 1)]);
        let peoples = [("look_romans", 0), ("look_vikings", 0), ("look_japanese", 0), ("look_nubians", 0)];
        assert_eq!(two.values(Look::Land(Shown::Originals)), [&[("look_goods", 0), ("look_ground", 0)][..], &peoples].concat());
        assert_eq!(two.values(mix(&two.parts, &[2, 0])), [("look_goods", 1), ("look_ground", 0)]);
        let fine = Part { own: 1, ..part("hd_graphics", &[0, 2]) };
        let four = Looks { parts: vec![fine, part("sharpen", &[3, 4])], ..Looks::default() };
        assert_eq!([true, false].map(|on| four.values(Look::Fine(on))), [[("hd_graphics", 2)], [("hd_graphics", 0)]]);
        assert_eq!([&two, &four].map(|all| all.values(Look::Solid)), [[("view_3d", 1)]; 2]);
    }
}
