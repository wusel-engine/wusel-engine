//! The columns beside the panel. Those of the selected units: control groups (container 55)
//! and the priests' spells (container 56, `Command::CastSpell`). As in the original a click opens
//! them, or they come by themselves with the page they belong to (option `side_columns`); then
//! only the groups that exist are listed, and the spells can be read without a priest.

use super::guise::Shown;
use super::military::soldier_image;
use super::{Extra, Ui, UiEvent};
use crate::mil_view::{SelKind, sel_kind};
use std::collections::{BTreeMap, HashMap};
use wusel_drawings::small::Spell as Drawn;
use wusel_formats::guidat::{Control, GuiDat};
use wusel_game::entity::Kind;
use wusel_game::folk::{self, Effect, Folk};
use wusel_game::game::Game;
use wusel_game::ids::good;
use wusel_game::magic::spell;
use wusel_game::military::warrior_type;

/// The container with the spells.
pub(super) const SPELLS: usize = 56;

/// The container with the control groups.
pub(super) const GROUPS: usize = 55;

/// The groups that have a button there.
const NUMBERS: std::ops::RangeInclusive<u8> = 1..=9;

/// Pictures of a group: by the first of its members.
const SWORDS: u16 = 355;
const TOOLS: u16 = 354;
const MACHINES: u16 = 356;

/// In each row, as we lay it: who is in the group, its number, how many they are (from the left,
/// and how wide).
const WHO: (u16, u16) = (3, 30);
const NUMBER: (u16, u16) = (27, 30);
const COUNT: (f32, f32) = (54.0, 30.0);
/// From one row to the next.
const ROW: u16 = 37;

/// Somebody in a group.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(super) enum Member {
    Settler(u16),
    Vehicle(u8),
}

/// A group with somebody in it.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct Band {
    pub n: u8,
    pub who: Option<Member>,
    pub count: usize,
    pub percent: u32,
}

/// What most of them are: of the arm most of them belong to the most frequent rank, of two the
/// higher one.
fn most(all: &[Member]) -> Option<Member> {
    let arm = |m: Member| match m {
        Member::Settler(t) => (0, warrior_type(t)),
        Member::Vehicle(v) => (1, v),
    };
    let mut arms = BTreeMap::new();
    let mut kinds = BTreeMap::new();
    for &m in all {
        *arms.entry(arm(m)).or_insert(0) += 1;
        *kinds.entry(m).or_insert(0) += 1;
    }
    kinds.into_iter().max_by_key(|&(m, n)| (arms[&arm(m)], arm(m), n, m)).map(|(m, _)| m)
}

/// The columns beside the panel.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Columns {
    /// All as in the original.
    Original,
    /// Helpful, but only a click opens them.
    Click,
    /// They come with their page and stay.
    Themselves,
}

pub(super) fn columns() -> Columns {
    match crate::options::value("side_columns") {
        0 => Columns::Original,
        1 => Columns::Click,
        _ => Columns::Themselves,
    }
}

/// What a group is drawn as.
fn portrait(first: SelKind) -> u16 {
    match first {
        SelKind::Units => SWORDS,
        SelKind::Specialists => TOOLS,
        SelKind::Vehicles | SelKind::Kopter => MACHINES,
    }
}

/// Which groups have a button: all of them in the original, else those with somebody in them and
/// the next that is free. `sizes`: how many there are in the groups from 1.
fn listed(sizes: &[usize], original: bool) -> Vec<bool> {
    let free = sizes.iter().position(|&n| n == 0);
    sizes.iter().enumerate().map(|(i, &n)| original || n > 0 || free == Some(i)).collect()
}

/// What the button of a spell shows for a tribe of our own, if it is not what its kin has there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Button {
    /// Our drawing: no tribe of the game has such a spell.
    Drawn(Drawn),
    /// That of another tribe: set of pictures, picture and pressed picture.
    Of(u32, u16, u16),
}

fn drawn(effect: Effect) -> Option<Drawn> {
    Some(match effect {
        Effect::Of(..) => return None,
        Effect::Pioneers => Drawn::Pioneers,
        Effect::BurnWood => Drawn::BurnWood,
        Effect::Forest => Drawn::Forest,
        Effect::NoArrows => Drawn::NoArrows,
        Effect::CallHelp => Drawn::CallHelp,
    })
}

/// What a tribe makes of what, of its goods or of the ground.
fn makes(f: &Folk, spell: u8) -> Option<Drawn> {
    match spell {
        spell::CONVERT_GOODS => Some(match f.converts() {
            (good::FISH, good::MEAT) => Drawn::FishToMeat,
            (good::STONE, good::IRONBAR) => Drawn::StoneToIron,
            (good::GOLDBAR, good::STONE) => Drawn::GoldToStone,
            (good::IRONBAR, good::GOLDBAR) => Drawn::IronToGold,
            _ => return None,
        }),
        spell::TERRAIN => Some(match f.terrain() {
            (80, 16) => Drawn::Drain,
            (128, 32) => Drawn::Thaw,
            (16, 64) => Drawn::MakeDesert,
            (64, 16) => Drawn::MakeMeadow,
            _ => return None,
        }),
        _ => None,
    }
}

/// The buttons of the spells that a tribe of our own does not have from its kin, by control.
/// `pages`: the panels of one of the game's tribes, and their set of pictures.
pub(super) fn buttons<'a>(tribe: u8, dat: &GuiDat, tname: impl Fn(u16) -> &'a str, pages: impl Fn(u8) -> Option<(u32, GuiDat)>) -> HashMap<u16, Button> {
    let Some(f) = folk::get(tribe) else { return HashMap::new() };
    let find = |dat: &GuiDat| -> Vec<(u8, u16, u16, u16)> {
        let all = dat.containers.get(SPELLS).into_iter().flatten().flat_map(|c| &c.controls);
        all.filter_map(|k| Some((spell_of(tname(k.tooltip))?, k.id, k.image, k.pressed_image))).collect()
    };
    let mut others = HashMap::new();
    let mut all = HashMap::new();
    for (n, id, ..) in find(dat) {
        let effect = folk::effect(tribe, n);
        let button = match effect {
            Effect::Of(_, spell @ (spell::GIFT | spell::CONVERT_GOODS | spell::TERRAIN)) => makes(f, spell).map(Button::Drawn),
            Effect::Of(whose, there) if (whose, there) != (f.kin, n) => {
                let page = others.entry(whose).or_insert_with(|| pages(whose).map(|(set, dat)| (set, find(&dat))));
                let theirs = page.as_ref().and_then(|(set, list)| Some((*set, list.iter().find(|s| s.0 == there)?)));
                theirs.map(|(set, s)| Button::Of(set, s.2, s.3))
            }
            _ => drawn(effect).map(Button::Drawn),
        };
        all.extend(button.map(|b| (id, b)));
    }
    all
}

/// Spell index 0..7 of a spell button (`GUI_CT_SPELLS_<TRIBE>nn_TT`).
pub(super) fn spell_of(name: &str) -> Option<u8> {
    let rest = name.strip_prefix("GUI_CT_SPELLS_")?.strip_suffix("_TT")?;
    let digits: String = rest
        .chars()
        .rev()
        .take_while(|c| c.is_ascii_digit())
        .collect();
    let n: u8 = digits.chars().rev().collect::<String>().parse().ok()?;
    (1..=8).contains(&n).then(|| n - 1)
}

/// Group number 1..9 of a group button (`GUI_GROUP_n_TT`).
fn group_of(name: &str) -> Option<u8> {
    name.strip_prefix("GUI_GROUP_")?
        .strip_suffix("_TT")?
        .parse()
        .ok()
}

impl Ui {
    /// Open or close a side bar (slot 3).
    pub(super) fn toggle_sidebar(&mut self, c: usize) {
        self.shut.retain(|&s| s != c);
        if self.is_open(c) {
            self.close_slot(3);
            self.shut.push(c);
        } else {
            self.open_container(c);
        }
        if c != SPELLS {
            self.spell = None;
        }
    }

    /// A column comes with its page, unless the player has shut it. (Lessons ask for a click on
    /// the button.)
    pub(super) fn offer_column(&mut self, c: usize) {
        if columns() == Columns::Themselves && !self.shut.contains(&c) && !self.script.tutorial_game {
            self.open_container(c);
        }
    }

    /// The column with the ornaments stays while something is chosen or let go.
    pub(super) fn keeps_ornaments(&self) -> bool {
        columns() == Columns::Themselves && self.is_open(super::tables::TOWN)
    }

    /// The column that comes with the page of the selected units. No spell is chosen by that.
    pub(super) fn offer_unit_column(&mut self, g: &Game, priest: bool) {
        // (whoever goes from group to group does not lose their list)
        let by_group = std::mem::take(&mut self.by_group);
        match columns() {
            Columns::Original if priest => self.open_container(SPELLS),
            Columns::Click if by_group => self.open_container(GROUPS),
            Columns::Original | Columns::Click => {}
            Columns::Themselves if priest && !by_group && !self.shut.contains(&SPELLS) => self.offer_column(SPELLS),
            // (the panel has them below: `glance`)
            Columns::Themselves if self.glance.has_groups() => {}
            Columns::Themselves if by_group || self.groups(g).iter().any(|&(n, _)| n > 0) => self.offer_column(GROUPS),
            Columns::Themselves => {}
        }
    }

    /// The groups from 1: how many are in each, and what the first of them is.
    fn groups(&self, g: &Game) -> Vec<(usize, Option<SelKind>)> {
        let mine = g.mil.players.get(usize::from(self.player.saturating_sub(1)));
        let kinds = |n: u8| {
            let ids = mine.and_then(|m| m.groups.get(usize::from(n)));
            ids.into_iter().flatten().filter_map(|&id| sel_kind(g, self.player, id)).collect::<Vec<_>>()
        };
        NUMBERS.map(kinds).map(|k| (k.len(), k.first().copied())).collect()
    }

    /// Who most of the members of a group are.
    fn most_of(&self, g: &Game, group: usize) -> Option<Member> {
        let mine = g.mil.players.get(usize::from(self.player.checked_sub(1)?))?;
        let all: Vec<Member> = mine
            .groups
            .get(group)?
            .iter()
            .filter(|&&id| sel_kind(g, self.player, id).is_some())
            .filter_map(|&id| match &g.entities.get(id)?.kind {
                Kind::Settler(s) => Some(Member::Settler(s.stype)),
                Kind::Vehicle(v) => Some(Member::Vehicle(v.vtype)),
                _ => None,
            })
            .collect();
        most(&all)
    }

    /// The groups there are, for the block at the panel's lower end: the number, who most of them are,
    /// how many, and their health in percent.
    pub(super) fn banded(&self, g: &Game) -> Vec<Band> {
        let mine = g.mil.players.get(usize::from(self.player.saturating_sub(1)));
        let health = |id| match (g.entities.get(id), g.entities.vehicle(id)) {
            (Some(e), Some(v)) => {
                let full = g.vehicle_max_hp(e.tribe, v.vtype).max(1);
                (e.health.clamp(0, full), full)
            }
            _ => g.settler_hp(id).unwrap_or((0, 0)),
        };
        let band = |n: u8| {
            let ids = mine?.groups.get(usize::from(n))?.iter().copied();
            let all: Vec<_> = ids.filter(|&id| sel_kind(g, self.player, id).is_some()).map(health).collect();
            let sum = |of: fn(&(i32, i32)) -> i32| all.iter().map(|h| i64::from(of(h))).sum::<i64>();
            let percent = (sum(|h| h.0) * 100 / sum(|h| h.1).max(1)) as u32;
            (!all.is_empty()).then(|| Band { n, who: self.most_of(g, n.into()), count: all.len(), percent })
        };
        NUMBERS.filter_map(band).collect()
    }

    /// The game's picture of a settler one can give orders to.
    pub(super) fn member_image(&self, stype: u16) -> Option<u16> {
        let seeks = || {
            let all = self.container(29)?;
            all.controls.iter().find(|k| self.sought(k.id) == Some(stype)).map(|k| k.image)
        };
        soldier_image(self.tribe, stype).or_else(seeks)
    }

    pub(super) fn fill_magic(&mut self, g: &Game) {
        let Some(cont) = self.container(SPELLS).cloned() else {
            return;
        };
        let p = self.player;
        let mana = g
            .players
            .get(p.saturating_sub(1) as usize)
            .map_or(0, |s| s.mana) as i32;
        let (helpful, priest) = (columns() != Columns::Original, self.snap.priest);
        for k in &cont.controls {
            let Some(spell) = spell_of(self.tname(k.tooltip)) else {
                continue;
            };
            let cost = g.spell_cost(p, spell).max(1);
            let row = |l: &&Control| l.kind == 4 && (l.y as i32 - (k.y as i32 + 10)).abs() <= 8;
            let left = cont
                .controls
                .iter()
                .filter(row)
                .find(|l| l.x < k.x)
                .map(|l| l.id);
            let right = cont
                .controls
                .iter()
                .filter(row)
                .find(|l| l.x > k.x)
                .map(|l| l.id);
            if let Some(l) = left {
                self.set_text(SPELLS, l, (mana / cost).to_string());
            }
            if let Some(l) = right {
                self.set_text(SPELLS, l, cost.to_string());
            }
            self.set_disabled(SPELLS, k.id, mana < cost || !priest);
            self.set_pressed(SPELLS, k.id, self.spell == Some(spell));
            let missing = match (priest, mana < cost) {
                _ if !helpful => None,
                (false, _) => Some(tr!("ui-spell-no-priest")),
                (_, true) => Some(tr!("ui-spell-no-mana", missing = cost - mana)),
                _ => None,
            };
            let name = self.own_tip(SPELLS, k).unwrap_or_else(|| self.text_id(k.tooltip));
            let about = self.text_id(k.tooltip_extra);
            if let Some(s) = self.ctl(SPELLS, k.id) {
                (s.tip, s.about) = match missing {
                    Some(why) => (Some(format!("{name}: {why}")), Some(about)),
                    None => (None, None),
                };
            }
        }
    }

    pub(super) fn magic_action(&mut self, k: &Control) -> Option<UiEvent> {
        let spell = spell_of(self.tname(k.tooltip))?;
        // choose the spell; clicks on the map with the right button cast it
        let on = self.spell != Some(spell);
        self.leave_modes();
        self.spell = on.then_some(spell);
        Some(UiEvent::Clicked)
    }

    pub(super) fn fill_groups(&mut self, g: &Game) {
        let Some(cont) = self.container(GROUPS).cloned() else {
            return;
        };
        if self.group_places.is_empty() {
            self.group_places = cont.controls.iter().map(|k| (k.id, [k.x, k.y, k.width, k.height])).collect();
        }
        let original = columns() == Columns::Original;
        let groups = self.groups(g);
        let shown = listed(&groups.iter().map(|g| g.0).collect::<Vec<_>>(), original);
        for k in &cont.controls {
            let Some(n) = group_of(self.tname(k.tooltip)).filter(|n| NUMBERS.contains(n)) else { continue };
            let (count, first) = groups[usize::from(n) - 1];
            let row = usize::from(n);
            self.set_hidden(GROUPS, k.id, !shown[usize::from(n) - 1]);
            let tip = match count {
                _ if original => None,
                0 => Some(tr!("ui-group-make", number = n)),
                _ => Some(tr!("ui-group-of", number = n, count = count)),
            };
            if let Some(s) = self.ctl(GROUPS, k.id) {
                s.about = tip.is_some().then(|| tr!("ui-group-about"));
                s.tip = tip;
            }
            // what is in it, left of the button
            let picture = cont
                .controls
                .iter()
                .find(|l| l.kind == 6 && l.x < k.x && (l.y as i32 - k.y as i32).abs() <= 8)
                .map(|l| l.id);
            let Some(picture) = picture else { continue };
            let who = self.most_of(g, row).filter(|_| !original);
            let image = match who {
                Some(Member::Settler(t)) => self.member_image(t),
                _ => None,
            };
            let (tribe, player) = (self.tribe, self.player.saturating_sub(1));
            if let Some(s) = self.ctl(GROUPS, picture) {
                s.hidden = first.is_none();
                s.cut = image.is_some();
                s.image = image.or(first.map(portrait)).map(|i| (i, 0));
                (s.shown, s.vehicle) = match who {
                    Some(Member::Settler(t)) => (Some(Shown::Settler(t)), None),
                    Some(Member::Vehicle(v)) => (None, Some((tribe, v, player))),
                    None => (None, None),
                };
            }
            // who, the group's number, how many: each has a column of its own
            let file = |id: u16| self.group_places.iter().find(|p| p.0 == id).map(|p| p.1);
            let (Some(button), Some(sign)) = (file(k.id), file(picture)) else { continue };
            let [_, y, _, high] = button;
            if original {
                self.place(GROUPS, k.id, button);
                self.place(GROUPS, picture, sign);
                continue;
            }
            self.place(GROUPS, k.id, [NUMBER.0, y, NUMBER.1, high]);
            self.place(GROUPS, picture, [WHO.0, (y + high / 2).saturating_sub(ROW / 2), WHO.1, ROW - 1]);
            if count > 0 {
                let at = [f32::from(cont.x) + COUNT.0, f32::from(cont.y + y), COUNT.1, f32::from(high)];
                self.extras.push(Extra { font: 3, right: true, ..Extra::label(at, count.to_string()) });
            }
        }
    }

    pub(super) fn group_action(&mut self, k: &Control) -> Option<UiEvent> {
        group_of(self.tname(k.tooltip)).map(UiEvent::SelectGroup)
    }

    /// The selected units have become a group: its column comes, unless spells are read there.
    pub fn made_group(&mut self) {
        if self.is_open(45) && !self.is_open(SPELLS) && !self.glance.has_groups() {
            self.offer_column(GROUPS);
        }
    }

    /// The units were selected with a button of the groups' column.
    pub fn came_by_group(&mut self) {
        self.by_group = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names() {
        assert_eq!(spell_of("GUI_CT_SPELLS_ROM01_TT"), Some(0));
        assert_eq!(spell_of("GUI_CT_SPELLS_VIK08_TT"), Some(7));
        assert_eq!(spell_of("GUI_CT_SPELLS_ROM09_TT"), None);
        assert_eq!(group_of("GUI_GROUP_7_TT"), Some(7));
    }

    #[test]
    fn what_most_of_a_group_are() {
        use Member::{Settler, Vehicle};
        assert_eq!(most(&[]), None);
        // three swordsmen of different ranks are more than two bowmen
        assert_eq!(most(&[Settler(32), Settler(32), Settler(29), Settler(30), Settler(31)]), Some(Settler(31)));
        assert_eq!(most(&[Settler(29), Settler(29), Settler(31), Settler(44)]), Some(Settler(29)));
        assert_eq!(most(&[Vehicle(1), Vehicle(1), Vehicle(2)]), Some(Vehicle(1)));
    }

    #[test]
    fn groups_that_exist_and_the_next_one() {
        let on = |sizes: &[usize]| listed(sizes, false).iter().map(|&b| u8::from(b)).collect::<Vec<_>>();
        assert_eq!(on(&[0, 0, 0]), [1, 0, 0]);
        assert_eq!(on(&[4, 0, 2, 0]), [1, 1, 1, 0]);
        assert_eq!(on(&[1, 1, 1]), [1, 1, 1]);
        assert_eq!(listed(&[0, 0, 0], true), [true; 3]);
    }
}
