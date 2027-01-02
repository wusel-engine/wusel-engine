//! Military panels: selected units (45), military buildings (16) and the
//! barracks' recruitment bar (48).

use super::finder::is_of;
use super::reasons::OnTheWay;
use super::sidebars::{Columns, GROUPS, SPELLS, columns};
use super::{Context, Ui, UiEvent, guise::Shown, label_right, labels_below};
use wusel_formats::guidat::Control;
use wusel_game::entity::{Id, Kind};
use wusel_game::game::{Command, Game};
use wusel_game::ids::good;
use wusel_game::military::{TowerOp, warrior_type, wt};

/// Settler type and recruitment slot of a soldier tooltip name such as
/// `GUI_CTB_WAL2_TT`.
pub(super) fn soldier_of(tribe: u8, name: &str) -> Option<(u16, u8)> {
    let a = name.strip_prefix("GUI_CTB_")?.strip_suffix("_TT")?;
    if a == "SQUAL" {
        return Some((44, 9));
    }
    let (kind, lvl) = a.split_at(a.len().checked_sub(2)?);
    let lvl: u8 = lvl.strip_prefix('L')?.parse().ok()?;
    if !(1..=3).contains(&lvl) {
        return None;
    }
    let (base, slot0) = match kind {
        "WA" => (29, 0),
        "BOW" => (32, 3),
        "MED" | "AXW" | "BLO" | "BPCAT" => {
            let base = match tribe {
                0 => 35,
                1 => 38,
                2 => 41,
                4 => 61,
                _ => wusel_game::folk::get(tribe)?.fighter,
            };
            (base, 6)
        }
        _ => return None,
    };
    Some((base + lvl as u16 - 1, slot0 + lvl - 1))
}

impl Ui {
    /// Show the selected-units panel (container 45).
    pub fn show_units(&mut self) {
        if self.units.is_empty() {
            return;
        }
        self.context = Context::Units;
        self.leave_modes();
        self.general_page = false;
        self.close_slot(3);
        self.close_slot(6);
        self.bars.forget(45);
        self.open_container(45);
        self.units_opened = true;
    }

    pub(super) fn update_units(&mut self, g: &Game) {
        if self.units.is_empty() {
            self.close_context();
            return;
        }
        let panel = self.selection_panel(g);
        if !self.is_open(panel) {
            self.close_slot(6);
            self.open_container(panel);
        }
        let opened = std::mem::take(&mut self.units_opened);
        if panel != 45 {
            self.snap.priest = false;
            if opened {
                self.offer_unit_column(g, false);
            }
            self.update_selection(g, panel);
            return;
        }
        let Some(cont) = self.container(45).cloned() else {
            return;
        };
        // per settler type: count, health sum, max sum
        let mut per: std::collections::HashMap<u16, (u32, i64, i64)> = Default::default();
        self.snap.units_pos.clear();
        self.snap.wounded.clear();
        self.snap.hurt.clear();
        for &id in &self.units {
            let Some(e) = g.entities.get(id) else {
                continue;
            };
            let Kind::Settler(s) = &e.kind else { continue };
            let (hp, max) = g.settler_hp(id).map_or((1, 1), |(hp, max)| (i64::from(hp), i64::from(max)));
            let x = per.entry(s.stype).or_default();
            x.0 += 1;
            x.1 += hp;
            x.2 += max;
            self.snap.units_pos.push((id, e.pos));
            if hp < max / 2 {
                self.snap.wounded.push(id);
            }
            if hp < max {
                self.snap.hurt.push(id);
            }
        }
        // spells need a priest in the selection
        let priest = [wusel_game::military::PRIEST, wusel_game::dark::SHAMAN].iter().any(|t| per.contains_key(t));
        self.snap.priest = priest;
        if opened {
            self.offer_unit_column(g, priest);
        }
        // just the caption, like the original (GuiDlgSoldierContextProc)
        let title = self.text_by_name("GUI_ACP_CTX_MILITARY");
        let mut numbers: Vec<(u16, String)> = Vec::new();
        let mp = g.mil.players.get(self.player as usize - 1);
        for k in &cont.controls {
            let n = self.tname(k.tooltip).to_string();
            if k.kind == 4 && k.font == 4 && k.width >= 150 && k.y < 20 {
                self.set_text(45, k.id, title.clone());
            } else if k.kind == 6 && k.width == 30 && k.height == 47 {
                // a soldier kind (or the priest picture without tooltip)
                let stype = soldier_of(self.tribe, &n).map(|s| s.0).unwrap_or(45);
                let (count, hp, max) = per.get(&stype).copied().unwrap_or_default();
                // count and bar are hidden when none (SetSoldierProperties)
                if let Some(l) = labels_below(&cont, k).first() {
                    self.set_text(45, l.id, count.to_string());
                    self.set_hidden(45, l.id, count == 0);
                }
                // the health bar right of the picture
                let bar = cont
                    .controls
                    .iter()
                    .find(|b| {
                        b.kind == 10
                            && b.x > k.x
                            && b.x <= k.x + 45
                            && (b.y as i32 - k.y as i32).abs() <= 2
                    })
                    .map(|b| b.id);
                if let Some(b) = bar {
                    self.set_hidden(45, b, count == 0);
                    self.set_value(45, b, if max > 0 { (hp * 100 / max) as i32 } else { 0 });
                }
                self.units_with_picture(g, 45, [k.x, k.y, k.width, k.height], |e| is_of(e, &[stype]));
            } else if n == "GUI_CT_OFFENSIVE_TT" || n == "GUI_CT_DEFENSIVE_TT" {
                let v = mp.map_or(0, |m| {
                    if n.contains("OFF") {
                        m.offence
                    } else {
                        m.defence
                    }
                });
                let label = label_right(&cont, k).map(|l| l.id);
                if let Some(l) = label {
                    numbers.push((l, format!("{}%", v * 100 / 256)));
                }
                let ids: Vec<u16> = label.into_iter().chain([k.id]).collect();
                self.explain_strength(g, self.player, 45, &ids, n.contains("OFF"));
            } else if n == "GUI_CAPTION_GAME_MANA" || n == "GUI_MANNA_AMOUNT_TT" {
                if let Some(l) = label_right(&cont, k) {
                    // shamans (Dark Tribe) show their own mana pools
                    let (shamans, shaman_mana) = self.shamans(g);
                    let mana = if shamans.is_empty() {
                        g.players
                            .get(self.player as usize - 1)
                            .map_or(0, |p| p.mana) as i32
                    } else {
                        shaman_mana
                    };
                    numbers.push((l.id, mana.to_string()));
                }
            } else if n == "GUI_CT_PATROL_TT" {
                self.set_pressed(45, k.id, self.patrol);
            } else if n == "GUI_CT_SELBAD_TT" {
                self.refuse(45, k.id, self.nobody_to_heal().then(|| tr!("ui-nobody-wounded")));
            } else if n == "GUI_CT_SBGROUP_TT" {
                self.set_pressed(45, k.id, self.is_open(GROUPS));
            } else if n == "GUI_CT_SBMAGIC_TT" {
                // (they can be read without him, if not all is to be as in the original)
                let original = columns() == Columns::Original || self.dark;
                self.set_disabled(45, k.id, !priest && original);
                if !priest && self.is_open(SPELLS) {
                    self.spell = None;
                    if original {
                        self.close_slot(3);
                    }
                }
                self.set_pressed(45, k.id, self.is_open(SPELLS));
            }
        }
        self.write_strength(numbers);
    }

    /// The numbers at the lower right of the page, strength and mana: all in the largest letters that
    /// have room for each of them.
    pub(super) fn write_strength(&mut self, numbers: Vec<(u16, String)>) {
        /// Those of the game's file, then smaller ones.
        const LETTERS: [u8; 3] = [3, 7, crate::text::COUNT];
        let Some(page) = self.container(45) else { return };
        let room = |id: u16| page.controls.iter().find(|k| k.id == id).map_or(0.0, |k| f32::from(k.width) - 4.0);
        let numbers: Vec<(u16, String, f32)> = numbers.into_iter().map(|(id, words)| (id, words, room(id))).collect();
        let fits = |ui: &mut Self, font: u8| numbers.iter().all(|(_, words, room)| ui.text.line_width(words, font) <= *room);
        let font = LETTERS.into_iter().find(|font| fits(self, *font)).unwrap_or(crate::text::COUNT);
        for (id, words, _) in numbers {
            self.set_text(45, id, words);
            if let Some(k) = self.ctl(45, id) {
                k.font = Some(font);
            }
        }
    }

    pub(super) fn units_action(&mut self, k: &Control) -> Option<UiEvent> {
        match self.tname(k.tooltip) {
            "GUI_CT_SELBAD_TT" => self.choose_wounded(),
            "GUI_CT_PATROL_TT" => {
                let on = !self.patrol;
                self.leave_modes();
                self.patrol = on;
            }
            "GUI_CT_SBGROUP_TT" => self.toggle_sidebar(GROUPS),
            "GUI_CT_SBMAGIC_TT" => self.toggle_sidebar(SPELLS),
            "GUI_CT_STAND_TT" => self.stand(),
            _ => return None,
        }
        Some(UiEvent::Clicked)
    }

    // ---- military building (16) ----

    /// Soldier slots of the military building page: the top two rows
    /// (1001–1010) are the top spots (bowmen), the bottom two (1011–1020)
    /// the ground spots (swordsmen); per kind the occupants, then soldiers
    /// on the way (image 159), then wanted ones (158), the rest hidden.
    /// Bars 979–998 show the occupants' health.
    pub(super) fn update_tower(&mut self, g: &Game, id: Id) {
        let tower = g.mil.towers.get(&id);
        let wish = tower.map_or([0u8; 2], |t| t.wish);
        // per kind (0 ground/swordsmen, 1 top/bowmen): occupants in spot order
        let mut inside: [Vec<(u16, i32)>; 2] = [Vec::new(), Vec::new()];
        let mut coming = [0usize; 2];
        if let Some(t) = tower {
            for (i, &sid) in t.slots.iter().enumerate() {
                if sid == 0 {
                    continue;
                }
                let kind = usize::from(t.top.get(i).copied().unwrap_or(false));
                if let Some(e) = g.entities.get(sid) {
                    if let Kind::Settler(s) = &e.kind {
                        let max = g.full_hp(e.owner, e.tribe, s.stype);
                        let hp = if max <= 0 || e.health >= max {
                            100
                        } else {
                            e.health.max(0) * 100 / max
                        };
                        inside[kind].push((s.stype, hp));
                    }
                }
            }
        }
        let kind_of = |stype: u16| usize::from(warrior_type(stype) == wt::BOW);
        for (&uid, u) in &g.mil.units {
            if u.building == id && !u.inside {
                if let Some(Kind::Settler(s)) = g.entities.get(uid).map(|e| &e.kind) {
                    coming[kind_of(s.stype)] += 1;
                }
            }
        }
        self.snap.tower_slots.clear();
        for (kind, slot0, bar0) in [(1usize, 1001u16, 979u16), (0, 1011, 989)] {
            let present = inside[kind].len();
            for i in 0..10usize {
                let (slot, bar) = (slot0 + i as u16, bar0 + i as u16);
                let who = inside[kind].get(i).map(|s| Shown::Settler(s.0));
                let img = if let Some(&(stype, hp)) = inside[kind].get(i) {
                    self.set_value(16, bar, hp);
                    Some(soldier_image(self.tribe, stype).unwrap_or(661))
                } else if i < present + coming[kind] {
                    Some(159)
                } else if i < wish[kind] as usize {
                    Some(158)
                } else {
                    None
                };
                self.set_hidden(16, slot, img.is_none());
                self.set_hidden(16, bar, i >= present);
                if let Some(img) = img {
                    self.snap.tower_slots.push((slot, kind as u8, i as u8));
                    if let Some(s) = self.ctl(16, slot) {
                        s.image = Some((img, img));
                        s.shown = who;
                        s.pressed = false;
                    }
                }
            }
        }
        self.snap.tower_wish = wish;
        self.about_garrison(inside.iter().map(Vec::len).sum(), coming.iter().sum(), wish.iter().map(|&n| usize::from(n)).sum());
        // (with several towers chosen an order may still mean one of the others)
        let one = self.houses <= 1;
        let room = tower.map_or([0; 2], |t| [false, true].map(|top| t.top.iter().filter(|x| **x == top).count()));
        let full = one && wish.map(usize::from) == room;
        let last = one && inside.iter().map(Vec::len).sum::<usize>() <= 1 && coming == [0; 2] && wish.iter().sum::<u8>() <= 1;
        // (`strongest_in`: a full one takes stronger ones for those it has)
        let post = crate::options::on("strongest_in").then(|| g.post(id, &[])).flatten();
        let stronger = post.map(|post| post.next(!g.besieged(id)).is_some());
        let tip = stronger.map(|s| match s {
            true if full => "ui-tower-exchange",
            true => "ui-tower-strongest",
            false => "ui-tower-none-stronger",
        });
        let full = (full && stronger != Some(true)).then(|| tip.unwrap_or("ui-tower-full"));
        for (name, why, tip) in [("GUI_CT_FULL_TT", full, tip), ("GUI_CT_EMPTY_TT", last.then_some("ui-tower-last"), None)] {
            if let Some(k) = self.by_tip(16, name) {
                self.refuse(16, k.id, why.map(|why| tr!(why)));
                if let Some(s) = self.ctl(16, k.id).filter(|s| s.tip.is_none()) {
                    s.tip = tip.map(|tip| tr!(tip));
                }
            }
        }
    }

    pub(super) fn tower_action(&mut self, id: Id, k: &Control) -> Option<UiEvent> {
        let op = match self.tname(k.tooltip) {
            "GUI_CT_FULL_TT" => TowerOp::Fill,
            "GUI_CT_EMPTY_TT" => TowerOp::ReleaseAllButOne,
            _ => {
                // a slot click lowers that kind's wish by one
                let &(_, kind, _) = self.snap.tower_slots.iter().find(|s| s.0 == k.id)?;
                TowerOp::Less { kind }
            }
        };
        self.commands.push(Command::TowerCommand { id, op });
        Some(UiEvent::Clicked)
    }

    // ---- barracks recruitment bar (48) ----

    pub(super) fn fill_recruit(&mut self, g: &Game) {
        let Some(cont) = self.container(48).cloned() else {
            return;
        };
        let orders = g
            .mil
            .players
            .get(self.player as usize - 1)
            .map_or([0; 10], |m| m.recruit);
        self.snap.recruit = orders;
        let barracks = self.sets(super::sites::SOLDIERS);
        for k in cont.controls.iter().filter(|k| k.kind == 2) {
            let Some((_, slot)) = soldier_of(self.tribe, self.tname(k.tooltip)) else {
                continue;
            };
            self.set_pressed(48, k.id, slot == self.sel.recruit);
            self.set_disabled(48, k.id, !barracks);
            if let Some(l) = labels_below(&cont, k).first() {
                let v = orders[slot as usize];
                self.set_text(48, l.id, Self::order_text(v));
            }
        }
    }

    pub(super) fn recruit_action(&mut self, k: &Control) -> Option<UiEvent> {
        let n = self.tname(k.tooltip).to_string();
        if let Some((_, slot)) = soldier_of(self.tribe, &n) {
            self.sel.recruit = slot;
            self.press_radio(48, k.id);
            return Some(UiEvent::Clicked);
        }
        let (delta, abs) = Self::step_of(&n)?;
        self.recruit_step(delta, abs)
    }

    /// More or fewer of the soldiers chosen in the bar.
    pub(super) fn recruit_step(&mut self, delta: i32, abs: Option<i32>) -> Option<UiEvent> {
        let id = self.snap.ctx.id;
        if !self.sets(super::sites::SOLDIERS) {
            return None;
        }
        let slot = self.sel.recruit;
        let cur = self.snap.recruit[slot as usize] as i32;
        let target = match abs {
            Some(a) => a,
            None if cur >= 100 && delta > 0 => 100,
            None if cur >= 100 => 99 + delta,
            None => (cur + delta).clamp(0, 99),
        };
        if target != cur {
            self.commands.push(Command::RecruitOrder {
                id,
                slot,
                delta: (target - cur) as i16,
            });
            self.snap.recruit[slot as usize] = target as u8;
        }
        Some(UiEvent::Clicked)
    }
}

/// A good, its number and the letters it is written in; good 0: nothing.
pub(super) type Good = (u8, String, Option<u8>, OnTheWay);

/// The goods of the barracks at the places `slots` of its page (container 22): each has a place
/// of its own there, the gold the one below. What has none takes a place that is left.
pub(super) fn barracks_places(slots: &[u16], goods: Vec<Good>) -> Vec<Good> {
    const SWORD: u16 = 338;
    const BOW: u16 = 339;
    const OF_THE_TRIBE: u16 = 334;
    const ARMOR: u16 = 340;
    const GOLD: u16 = 345;
    let mut at = vec![(0, String::new(), None, OnTheWay::default()); slots.len()];
    let mut others = Vec::new();
    for shown in goods {
        let own = match shown.0 {
            good::SWORD => SWORD,
            good::BOW => BOW,
            good::BATTLEAXE | good::BLOWGUN | good::BACKPACKCATAPULT => OF_THE_TRIBE,
            good::ARMOR => ARMOR,
            good::GOLDBAR => GOLD,
            _ => 0,
        };
        match slots.iter().position(|&k| k == own).filter(|&i| at[i].0 == 0) {
            Some(i) => at[i] = shown,
            None => others.push(shown),
        }
    }
    for shown in others {
        if let Some(free) = at.iter_mut().find(|x| x.0 == 0) {
            *free = shown;
        }
    }
    at
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_good_of_the_barracks_has_its_place() {
        let places = |goods: &[u8]| -> Vec<u8> {
            let goods = goods.iter().map(|&good| (good, "8".to_string(), None, OnTheWay::default())).collect();
            barracks_places(&[338, 339, 334, 340, 345], goods).iter().map(|x| x.0).collect()
        };
        use wusel_game::ids::good::*;
        assert_eq!(places(&[GOLDBAR, SWORD, BOW, ARMOR]), [SWORD, BOW, 0, ARMOR, GOLDBAR]);
        assert_eq!(places(&[BLOWGUN, GOLDBAR, ARMOR]), [0, 0, BLOWGUN, ARMOR, GOLDBAR]);
        assert_eq!(places(&[BOARD, SWORD]), [SWORD, BOARD, 0, 0, 0]);
    }

    #[test]
    fn a_tower_says_what_it_cannot_do() {
        let Some((mut ui, mut g, _)) = crate::ui::finder::tests::some() else { return };
        ui.player = 1;
        ui.open_container(16);
        let own = |g: &Game, id: Id| g.entities.get(id).is_some_and(|e| e.alive && e.owner == 1);
        let Some(id) = g.mil.towers.iter().find(|(id, t)| t.occupied && t.slots.len() > 1 && own(&g, **id)).map(|t| *t.0) else { return };
        let grey = |ui: &mut Ui, g: &Game, options: i32| {
            crate::options::EVERY.set(Some(options));
            ui.update_tower(g, id);
            crate::options::EVERY.set(None);
            ["GUI_CT_FULL_TT", "GUI_CT_EMPTY_TT"].map(|name| {
                let button = ui.by_tip(16, name).expect("the button");
                ui.ctl_ref(16, button.id).is_some_and(|s| s.disabled && s.tip.is_some())
            })
        };
        g.step(&[(1, Command::TowerCommand { id, op: TowerOp::ReleaseAllButOne })]);
        (0..400).for_each(|_| g.step(&[]));
        assert_eq!([3, 0].map(|options| grey(&mut ui, &g, options)), [[false, true], [false, false]]);
        g.step(&[(1, Command::TowerCommand { id, op: TowerOp::Fill })]);
        // (a full one still takes stronger ones, if there are any)
        let stronger = g.post(id, &[]).is_some_and(|post| post.next(!g.besieged(id)).is_some());
        assert_eq!([3, 0].map(|options| grey(&mut ui, &g, options)), [[!stronger, false], [false, false]]);
    }

    #[test]
    fn soldier_tooltips() {
        assert_eq!(soldier_of(0, "GUI_CTB_WAL1_TT"), Some((29, 0)));
        assert_eq!(soldier_of(0, "GUI_CTB_BOWL3_TT"), Some((34, 5)));
        assert_eq!(soldier_of(1, "GUI_CTB_AXWL2_TT"), Some((39, 7)));
        assert_eq!(soldier_of(4, "GUI_CTB_BPCATL1_TT"), Some((61, 6)));
        assert_eq!(soldier_of(0, "GUI_CTB_SQUAL_TT"), Some((44, 9)));
        assert_eq!(soldier_of(0, "GUI_CTB_SIDEBAR_TT"), None);
    }
}

/// Occupant image of a soldier type on the military building page, by the
/// local player's tribe.
pub(super) fn soldier_image(tribe: u8, stype: u16) -> Option<u16> {
    let stype = wusel_game::folk::moves_like(stype);
    let col = match wusel_game::folk::kin(tribe) {
        0 => 0,
        1 => 1,
        2 => 2,
        4 => 3,
        _ => return None,
    };
    let row: [u16; 4] = match stype {
        29 => [640, 653, 653, 739],
        30 => [637, 651, 651, 742],
        31 => [635, 668, 668, 745],
        32 => [644, 667, 667, 645],
        33 => [643, 665, 665, 648],
        34 => [647, 663, 663, 651],
        35..=43 | 61..=63 => match crate::ui::military::level_of(stype) {
            1 => [634, 659, 659, 726],
            2 => [653, 657, 657, 729],
            _ => [651, 655, 655, 732],
        },
        44 => [649, 661, 661, 690],
        _ => return None,
    };
    Some(row[col])
}

fn level_of(stype: u16) -> u8 {
    wusel_game::military::level(stype)
}
