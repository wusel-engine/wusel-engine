//! Selection panels besides the soldiers' (45): specialists (44), vehicles
//! (40), ferry cargo (42), cart / trade-ship load (41), the Dark Tribe's
//! manakopter (40) and the shamans' casts (side bar 56). The containers'
//! controls are found by tooltip and geometry; values the original draws
//! in code but the DAT has no control for (ammunition, states) are
//! owner-drawn lines (`Extra`).

use super::plate::Look;
use super::sidebars::GROUPS;
use super::{Extra, Local, Ui, UiEvent, labels_below};
use wusel_formats::guidat::{Container, Control};
use wusel_game::entity::{Id, Kind};
use wusel_game::game::{Command, Game};
use wusel_game::vehicle::{is_armed, is_wheeler, vt};

/// Specialist settler types per picture tooltip of panels 42/44.
fn spec_of(name: &str) -> Option<&'static [u16]> {
    Some(match name {
        "GUI_JOB_GARD_TT" => &[50, 52],
        "GUI_JOB_GEOL_TT" => &[49],
        "GUI_JOB_SABO_TT" => &[46],
        "GUI_JOB_PION_TT" => &[47],
        "GUI_JOB_THIEF_TT" => &[48],
        _ => return None,
    })
}

/// The lines about what specialists do: so high, so wide, and so many have room.
const LINE: f32 = 15.0;
const WIDE: f32 = 176.0;
const LINES: usize = 9;

/// Those with the same words are one line, sorted by trade, then by words: the lines keep their
/// places whatever order the people were chosen in.
fn alike(all: Vec<(u16, String, Id)>) -> Vec<(String, Vec<Id>)> {
    let mut lines: std::collections::BTreeMap<(u16, String), Vec<Id>> = Default::default();
    for (stype, text, id) in all {
        lines.entry((stype, text)).or_default().push(id);
    }
    lines.into_iter().map(|((_, text), ids)| (text, ids)).collect()
}

/// Passenger category of a settler type in the ferry panel (42).
fn cargo_of(stype: u16) -> &'static str {
    match stype {
        50 | 52 => "GUI_JOB_GARD_TT",
        49 => "GUI_JOB_GEOL_TT",
        46 => "GUI_JOB_SABO_TT",
        47 => "GUI_JOB_PION_TT",
        48 => "GUI_JOB_THIEF_TT",
        29..=31 => "GUI_JOB_SWORD_TT",
        32..=34 => "GUI_JOB_BOW_TT",
        35..=43 | 61..=63 => "GUI_JOB_HEALR_TT",
        44 => "GUI_JOB_SQLEAD_TT",
        45 => "GUI_JOB_PRIEST_TT",
        _ => "",
    }
}

/// Shaman casts offered in the magic side bar: (Dark spell, caption).
const SHAMAN_CASTS: [(u8, &str); 3] = [(0, "ui-cast-enslave"), (2, "ui-cast-rot"), (7, "ui-cast-teleport")];

/// Which selection panel the selected entities need.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Sel {
    Soldiers,
    Specialists,
    Vehicles,
    Kopter,
}

impl Ui {
    fn sel_of(&self, g: &Game) -> Sel {
        let mut sel = Sel::Soldiers;
        for &id in &self.units {
            match g.entities.get(id).map(|e| &e.kind) {
                Some(Kind::Vehicle(_)) => return Sel::Vehicles,
                Some(Kind::Settler(s)) if s.stype == wusel_game::dark::MANAKOPTER => {
                    return Sel::Kopter;
                }
                Some(Kind::Settler(s))
                    if wusel_game::specialists::is_specialist(s.stype)
                        || s.stype == wusel_game::dark::DARK_GARDENER =>
                {
                    sel = Sel::Specialists;
                }
                _ => return Sel::Soldiers,
            }
        }
        sel
    }

    /// Container for the current selection (45 = soldiers, handled by
    /// military.rs).
    pub(super) fn selection_panel(&self, g: &Game) -> usize {
        match self.sel_of(g) {
            Sel::Soldiers => 45,
            Sel::Specialists => 44,
            Sel::Kopter => 40,
            Sel::Vehicles => {
                if self.veh_view == 1 && self.units.len() == 1 {
                    match g.entities.vehicle(self.units[0]).map(|v| v.vtype) {
                        Some(vt::FERRY) => 42,
                        Some(vt::TRANSPORT | vt::CART) => 41,
                        _ => 40,
                    }
                } else {
                    40
                }
            }
        }
    }

    /// Fill a selection panel other than 45; `c` is open.
    pub(super) fn update_selection(&mut self, g: &Game, c: usize) {
        let Some(cont) = self.container(c).cloned() else {
            return;
        };
        self.snap.kopter = self.sel_of(g) == Sel::Kopter;
        match c {
            44 => self.fill_specialist_panel(g, &cont),
            42 => self.fill_ferry(g, &cont),
            41 => self.fill_load(g, &cont),
            _ if self.sel_of(g) == Sel::Kopter => self.fill_kopter(g, &cont),
            _ => self.fill_vehicles(g, &cont),
        }
    }

    fn title(&mut self, c: usize, cont: &Container, s: String) {
        if let Some(k) = cont
            .controls
            .iter()
            .find(|k| k.kind == 4 && k.font == 4 && k.width >= 150 && k.y < 20)
        {
            self.set_text(c, k.id, s);
        }
    }

    fn text_or(&self, name: &str, fallback: &str) -> String {
        let t = self.text_by_name(name);
        if t.is_empty() {
            fallback.to_string()
        } else {
            t
        }
    }

    /// Health bar (type 10) right of a picture.
    fn bar_right(cont: &Container, k: &Control) -> Option<u16> {
        cont.controls
            .iter()
            .find(|b| {
                b.kind == 10 && b.x > k.x && b.x <= k.x + 45 && (b.y as i32 - k.y as i32).abs() <= 2
            })
            .map(|b| b.id)
    }

    // ---- specialists (44) ----

    fn fill_specialist_panel(&mut self, g: &Game, cont: &Container) {
        let c = 44;
        let mut per: std::collections::HashMap<u16, (u32, i64, i64)> = Default::default();
        self.snap.wounded.clear();
        let mut lines = Vec::new();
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
            if hp < max / 2 {
                self.snap.wounded.push(id);
            }
            lines.push((s.stype, self.specialist_state(g, id, s.stype, s.carrying), id));
        }
        let title = format!(
            "{} ({})",
            self.text_or("GUI_ACP_CTX_SPECIALISTS", "Specialists"),
            self.units.len()
        );
        self.title(c, cont, title);
        for k in &cont.controls {
            let n = self.tname(k.tooltip).to_string();
            if let Some(types) = spec_of(&n).filter(|_| k.kind == 6) {
                let (count, hp, max) = types
                    .iter()
                    .filter_map(|t| per.get(t))
                    .fold((0, 0, 0), |a, b| (a.0 + b.0, a.1 + b.1, a.2 + b.2));
                if let Some(l) = labels_below(cont, k).first() {
                    self.set_text(c, l.id, count.to_string());
                }
                if let Some(b) = Self::bar_right(cont, k) {
                    self.set_hidden(c, b, count == 0);
                    self.set_value(c, b, if max > 0 { (hp * 100 / max) as i32 } else { 0 });
                }
            } else if n == "GUI_CT_SBGROUP_TT" {
                self.set_pressed(c, k.id, self.is_open(GROUPS));
            } else if n == "GUI_CT_SELBAD_TT" {
                self.set_disabled(c, k.id, self.snap.wounded.is_empty());
            }
        }
        // what the selected ones do, between the separators: a line for all who do the same, and a
        // click takes only them
        let mut alike = alike(lines);
        let (x0, y0) = (cont.x as f32 + 16.0, cont.y as f32 + 192.0);
        let line = |i: usize| [x0 - 3.0, y0 + i as f32 * LINE, WIDE + 6.0, LINE];
        let all = alike.len();
        if all > LINES {
            let more = format!("… +{}", all - LINES + 1);
            self.extras.push(Extra::label(line(LINES - 1), more));
            alike.truncate(LINES - 1);
        }
        for (i, (text, ids)) in alike.iter().enumerate() {
            let number = if ids.len() > 1 { format!(" ×{}", ids.len()) } else { String::new() };
            let room = WIDE - self.text.line_width(&number, 9);
            let text = self.shortened(text, 9, room) + &number;
            self.extras.push(match all {
                1 => Extra::label(line(i), text),
                _ => Extra { clear: true, font: 9, ..Extra::local(line(i), text, Local::Take(i as u8)) },
            });
        }
        self.snap.alike = alike.into_iter().map(|a| a.1).collect();
    }

    /// Only those of this line stay chosen.
    pub(super) fn take_line(&mut self, line: u8) {
        if let Some(ids) = self.snap.alike.get(usize::from(line)) {
            self.units = ids.clone();
        }
    }

    /// One line: "Geologist: working" (+ disguise, carried good).
    fn specialist_state(&self, g: &Game, id: Id, stype: u16, carrying: u8) -> String {
        use wusel_game::specialists::Phase;
        let name = tr!(match stype {
            46 => "ui-spec-saboteur",
            47 => "ui-spec-pioneer",
            48 => "ui-spec-thief",
            49 => "ui-spec-geologist",
            50 => "ui-spec-gardener",
            52 => "ui-spec-dark-gardener",
            _ => "ui-spec-specialist",
        });
        let state = match g.specialist(id).map(|s| s.phase) {
            Some(Phase::GoOrder) => tr!("ui-spec-on-the-way"),
            Some(Phase::Decide | Phase::GoWork | Phase::Work { .. }) => tr!("ui-spec-working"),
            Some(Phase::GoHome) => tr!("ui-spec-carrying", good = &self.good_name(carrying)),
            Some(Phase::Drop) => tr!("ui-spec-unloading"),
            None if g.dark.workers.contains_key(&id) => tr!("ui-spec-working"),
            None => tr!("ui-spec-idle"),
        };
        let key = if g.is_disguised(id) {
            "ui-spec-line-disguised"
        } else {
            "ui-spec-line"
        };
        tr!(key, name = &name, state = &state)
    }

    pub(super) fn specialists_action(&mut self, k: &Control) -> Option<UiEvent> {
        let player = self.player;
        match self.tname(k.tooltip) {
            "GUI_CT_SELBAD_TT" => {
                if !self.snap.wounded.is_empty() {
                    self.units = self.snap.wounded.clone();
                }
            }
            "GUI_CT_SBGROUP_TT" => self.toggle_sidebar(GROUPS),
            "GUI_CT_MORPH_TT" => {
                // back into carriers
                let ids = self.units.clone();
                self.commands
                    .push(Command::DismissSpecialists { player, ids });
            }
            _ => return None,
        }
        Some(UiEvent::Clicked)
    }

    // ---- vehicles (40) ----

    fn fill_vehicles(&mut self, g: &Game, cont: &Container) {
        let c = 40;
        let mut counts = [0u32; vt::COUNT];
        let (mut hp, mut max) = (0i64, 0i64);
        let mut armed: Vec<Id> = Vec::new();
        let mut shots = 0u32;
        let mut auto_on = 0usize;
        let mut tribe = 0u8;
        for &id in &self.units {
            let Some(e) = g.entities.get(id) else {
                continue;
            };
            let Kind::Vehicle(v) = &e.kind else { continue };
            tribe = e.tribe;
            counts[v.vtype as usize % vt::COUNT] += 1;
            hp += e.health.max(0) as i64;
            max += g.vehicle_max_hp(e.tribe, v.vtype).max(1) as i64;
            if is_armed(v.vtype) {
                armed.push(id);
                shots += g.shots_left(id);
                if v.auto_ammo {
                    auto_on += 1;
                }
            }
        }
        let only_machines = counts[vt::WARMACHINE as usize] as usize == self.units.len();
        let title = if only_machines {
            self.text_or("GUI_ACP_CTX_INSTRUMENTS", "Instruments of War")
        } else {
            self.text_or("GUI_ACP_CTX_VEHICLES", "Vehicles")
        };
        self.title(c, cont, format!("{title} ({})", self.units.len()));
        // three picture rows (war machine, warship, ferry in the file);
        // other types take a free row with their game sprite
        let mut pics: Vec<Control> = cont
            .controls
            .iter()
            .filter(|k| k.kind == 6 && k.width == 120 && k.height == 82)
            .cloned()
            .collect();
        pics.sort_by_key(|k| k.y);
        let mut counts_l: Vec<Control> = cont
            .controls
            .iter()
            .filter(|k| k.kind == 4 && k.x > 150 && k.y > 40)
            .cloned()
            .collect();
        counts_l.sort_by_key(|k| k.y);
        let native = [vt::WARMACHINE, vt::WARSHIP, vt::FERRY];
        let mut rows: [Option<u8>; 3] = [None; 3];
        for t in [
            vt::WARMACHINE,
            vt::WARSHIP,
            vt::FERRY,
            vt::CART,
            vt::TRANSPORT,
        ] {
            if counts[t as usize] == 0 {
                continue;
            }
            let pref = native.iter().position(|&n| n == t).unwrap_or(match t {
                vt::CART => 0,
                _ => 2,
            });
            let slot = if rows[pref].is_none() {
                Some(pref)
            } else {
                rows.iter().position(|r| r.is_none())
            };
            if let Some(s) = slot {
                rows[s] = Some(t);
            }
        }
        let owner = self.player.saturating_sub(1);
        for (i, k) in pics.iter().enumerate().take(3) {
            let row = rows[i];
            let pictures = row.and_then(|t| self.vehicle_pictures(tribe, t));
            if let Some(s) = self.ctl(c, k.id) {
                s.hidden = row.is_none();
                s.image = pictures.map(|[large, ..]| (large, large));
                s.vehicle = row.filter(|&t| pictures.is_none() && t != native[i]).map(|t| (tribe, t, owner));
            }
            if let Some(l) = counts_l.get(i) {
                let n = row.map_or(0, |t| counts[t as usize]);
                self.set_text(c, l.id, if n > 0 { n.to_string() } else { String::new() });
            }
        }
        // info lines in the first free row (from the bottom)
        let free = (0..3).rev().find(|&i| rows[i].is_none());
        if let (Some(i), Some(k)) = (free, free.and_then(|i| pics.get(i))) {
            let _ = i;
            let (x, mut y) = (cont.x as f32 + 16.0, cont.y as f32 + k.y as f32);
            let w = 176.0;
            let health = if max > 0 { hp * 100 / max } else { 0 };
            self.extras
                .push(Extra::label([x, y, w, 16.0], tr!("ui-health", percent = health)));
            y += 17.0;
            if !armed.is_empty() {
                let viking = wusel_game::vehicle::shoots_with_mana(tribe);
                let ammo = if viking {
                    tr!("ui-shots-mana", count = shots)
                } else {
                    tr!("ui-ammo", count = shots)
                };
                self.extras.push(Extra::label([x, y, w, 16.0], ammo));
                y += 18.0;
                if !viking {
                    let on = auto_on * 2 >= armed.len();
                    let caption = self.text_or("GUI_CAPTION_AMMO_PICKUP", "Collect Ammunition");
                    let act = armed
                        .iter()
                        .map(|&id| Command::SetVehicleAutoAmmo { id, on: !on })
                        .collect();
                    let b = Extra::button([x, y, w, 20.0], caption, act);
                    self.extras.push(Extra { look: Look::Switch, on, ..b });
                    y += 22.0;
                    let act = armed
                        .iter()
                        .map(|&id| Command::RequestAmmo { id })
                        .collect();
                    self.extras
                        .push(Extra::button([x, y, w, 20.0], tr!("ui-request-ammo"), act));
                }
            }
        }
        self.snap.wheelers = self
            .units
            .iter()
            .copied()
            .filter(|&id| g.entities.vehicle(id).is_some_and(|v| is_wheeler(v.vtype)))
            .collect();
        let wheelers = !self.snap.wheelers.is_empty();
        let boats = self.units.iter().any(|&id| {
            g.entities
                .vehicle(id)
                .is_some_and(|v| matches!(v.vtype, vt::FERRY | vt::TRANSPORT))
        });
        let single_load = self.units.len() == 1
            && g.entities
                .vehicle(self.units[0])
                .is_some_and(|v| matches!(v.vtype, vt::FERRY | vt::TRANSPORT | vt::CART));
        for k in &cont.controls {
            match self.tname(k.tooltip) {
                "GUI_CT_DISLNK_TT" => self.set_disabled(c, k.id, !wheelers),
                "GUI_CT_UNLOAD_TT" => self.set_disabled(c, k.id, !boats),
                "GUI_CT_LOAD_TT" => self.set_disabled(c, k.id, !single_load),
                // escorting is not simulated
                "GUI_CT_ESCORT_TT" => self.set_disabled(c, k.id, true),
                "GUI_CT_SBGROUP_TT" => self.set_pressed(c, k.id, self.is_open(GROUPS)),
                _ => {}
            }
        }
    }

    pub(super) fn vehicles_action(&mut self, k: &Control) -> Option<UiEvent> {
        let g_kopter = self.snap.kopter;
        let ids = self.units.clone();
        match self.tname(k.tooltip) {
            "GUI_CT_UNLOAD_TT" if g_kopter => {
                for kopter in ids {
                    self.commands.push(Command::DarkUnload { kopter });
                }
            }
            "GUI_CT_UNLOAD_TT" => {
                for id in ids {
                    self.commands.push(Command::UnloadFerry { id });
                }
            }
            "GUI_CT_LOAD_TT" => self.veh_view = 1,
            "GUI_CT_DISLNK_TT" | "GUI_CT_DSTROY_TT" => {
                for id in self.snap.wheelers.clone() {
                    self.commands.push(Command::DestroyVehicle { id });
                }
            }
            "GUI_CT_GOTOVECT_TT" => self.veh_view = 0,
            "GUI_VEHICLE_FOUNDATION_TT" => {
                for id in ids {
                    self.commands.push(Command::MorphFoundationCart { id });
                }
            }
            "GUI_VEHICLE_NEWSETTLEMENT_TT" => {
                for id in ids {
                    self.commands.push(Command::FoundSettlement { id });
                }
            }
            "GUI_CT_SBGROUP_TT" => self.toggle_sidebar(GROUPS),
            _ => return None,
        }
        Some(UiEvent::Clicked)
    }

    // ---- ferry cargo (42) ----

    fn fill_ferry(&mut self, g: &Game, cont: &Container) {
        let c = 42;
        let Some(&id) = self.units.first() else {
            return;
        };
        let Some(v) = g.entities.vehicle(id) else {
            return;
        };
        let mut per: std::collections::HashMap<&str, u32> = Default::default();
        let (mut carts, mut machines) = (0, 0);
        for &(p, uid) in &v.passengers {
            let Some(e) = g.entities.get(p).filter(|e| e.alive && e.uid == uid) else {
                continue;
            };
            match &e.kind {
                Kind::Vehicle(w) if w.vtype == vt::CART => carts += 1,
                Kind::Vehicle(_) => machines += 1,
                Kind::Settler(s) => *per.entry(cargo_of(s.stype)).or_default() += 1,
                _ => {}
            }
        }
        let load = g.ferry_load(id);
        let title = format!(
            "{} ({load}/{})",
            self.text_or("GUI_CAPTION_SHIP_FERRY", "Ferry"),
            g.numbers().ferry_load
        );
        self.title(c, cont, title);
        let mut vlabels: Vec<Control> = cont
            .controls
            .iter()
            .filter(|l| l.kind == 4 && l.y > 300 && l.y < 340)
            .cloned()
            .collect();
        vlabels.sort_by_key(|l| l.x);
        for k in &cont.controls {
            let n = self.tname(k.tooltip).to_string();
            if k.kind == 6 && k.width == 30 && k.height == 47 {
                let v = per.get(n.as_str()).copied().unwrap_or(0);
                if let Some(l) = labels_below(cont, k).first() {
                    self.set_text(c, l.id, v.to_string());
                }
            } else if n == "GUI_CT_NEXT_TT" {
                self.set_hidden(c, k.id, true);
            } else if n == "GUI_CT_UNLOAD_TT" {
                self.set_disabled(c, k.id, load == 0);
            }
        }
        // vehicle counts: left label = catapult (left picture), right = cart
        if let Some(l) = vlabels.first() {
            self.set_text(c, l.id, machines.to_string());
        }
        if let Some(l) = vlabels.get(1) {
            self.set_text(c, l.id, carts.to_string());
        }
    }

    // ---- cart / trade ship load (41) ----

    fn fill_load(&mut self, g: &Game, cont: &Container) {
        let c = 41;
        let Some(&id) = self.units.first() else {
            return;
        };
        let Some(e) = g.entities.get(id) else { return };
        let Some(v) = g.entities.vehicle(id) else {
            return;
        };
        let title = if v.foundation {
            tr!("ui-foundation-cart")
        } else if v.vtype == vt::CART {
            self.text_or("GUI_SV_CART_TT", "Cart")
        } else {
            self.text_or("GUI_CAPTION_SHIP_TRADE", "Trade Ship")
        };
        self.title(c, cont, title);
        let mut slots: Vec<Control> = cont
            .controls
            .iter()
            .filter(|k| k.kind == 6 && k.width == 32 && k.height == 32)
            .cloned()
            .collect();
        slots.sort_by_key(|k| (k.y, k.x));
        // a foundation cart shows its cargo
        let load = if v.foundation { &v.cargo } else { &v.goods };
        let goods: Vec<(u8, u8)> = load.iter().copied().filter(|g| g.1 > 0).collect();
        for (i, k) in slots.iter().enumerate() {
            let labels = labels_below(cont, k);
            match goods.get(i) {
                Some(&(good, n)) => {
                    let img = self
                        .good_icon
                        .get(&good)
                        .copied()
                        .or_else(|| self.good_button.get(&good).map(|p| p.0))
                        .unwrap_or(k.image);
                    let tip = self.good_name(good);
                    if let Some(s) = self.ctl(c, k.id) {
                        s.hidden = false;
                        s.image = Some((img, 0));
                        s.tip = Some(tip);
                    }
                    for l in &labels {
                        self.set_hidden(c, l.id, false);
                        self.set_text(c, l.id, n.to_string());
                    }
                }
                None => {
                    self.set_hidden(c, k.id, true);
                    for l in &labels {
                        self.set_hidden(c, l.id, true);
                    }
                }
            }
        }
        for k in &cont.controls {
            let n = self.tname(k.tooltip).to_string();
            if k.kind == 6 && k.width == 120 && k.height == 82 && v.vtype == vt::CART {
                let owner = e.owner.saturating_sub(1);
                let pictures = self.vehicle_pictures(e.tribe, v.vtype);
                if let Some(s) = self.ctl(c, k.id) {
                    s.image = pictures.map(|[large, ..]| (large, large));
                    s.vehicle = pictures.is_none().then_some((e.tribe, v.vtype, owner));
                }
            } else if n == "GUI_VEHICLE_FOUNDATION_TT" {
                // morph into a foundation cart: disabled look unless
                // possible; a click with goods missing gets the warning
                let possible = !matches!(g.foundation_morph_check(id), Err(None));
                self.set_hidden(c, k.id, v.vtype != vt::CART);
                self.set_disabled(c, k.id, !possible);
            } else if n == "GUI_VEHICLE_NEWSETTLEMENT_TT" {
                // shown while the land test succeeds
                let ok = v.foundation && g.can_found(id);
                self.set_hidden(c, k.id, !v.foundation);
                self.set_disabled(c, k.id, !ok);
            } else if n == "GUI_JOB_PION_TT" {
                let aboard = v
                    .passengers
                    .iter()
                    .filter(|&&(p, uid)| g.entities.get(p).is_some_and(|e| e.alive && e.uid == uid))
                    .count();
                self.set_hidden(c, k.id, !v.foundation);
                for l in labels_below(cont, k) {
                    self.set_hidden(c, l.id, !v.foundation);
                    let total = g.founding_people();
                    self.set_text(c, l.id, format!("{aboard}/{total}"));
                }
            } else if n == "GUI_CT_NEXT_TT" || (n == "GUI_CT_UNLOAD_TT" && v.vtype == vt::CART) {
                self.set_hidden(c, k.id, true);
            } else if n == "GUI_CT_DSTROY_TT" {
                self.set_hidden(c, k.id, v.vtype != vt::CART);
            }
        }
        if let Some(l) = cont
            .controls
            .iter()
            .find(|l| l.kind == 4 && l.y > 350)
            .filter(|_| !v.foundation)
        {
            let n: u32 = goods.iter().map(|g| g.1 as u32).sum();
            self.set_text(c, l.id, n.to_string());
        }
        self.snap.wheelers = if v.vtype == vt::CART {
            vec![id]
        } else {
            Vec::new()
        };
        // a foundation cart's settler count sits where Back usually is
        let back = if v.foundation {
            [cont.x as f32 + 125.0, cont.y as f32 + 100.0, 60.0, 24.0]
        } else {
            [cont.x as f32 + 60.0, cont.y as f32 + 346.0, 60.0, 24.0]
        };
        self.extras
            .push(Extra::local(back, tr!("ui-back"), super::Local::VehView(0)));
    }

    // ---- manakopter (40) ----

    fn fill_kopter(&mut self, g: &Game, cont: &Container) {
        let c = 40;
        let Some(&id) = self.units.first() else {
            return;
        };
        let Some(e) = g.entities.get(id) else { return };
        self.title(c, cont, tr!("ui-manakopter"));
        for k in &cont.controls {
            let n = self.tname(k.tooltip).to_string();
            if k.kind == 6 && k.width == 120 && k.height == 82 {
                self.set_hidden(c, k.id, true);
            } else if k.kind == 4 && k.x > 150 {
                self.set_text(c, k.id, String::new());
            } else if n == "GUI_CT_UNLOAD_TT" {
                let landed = g.dark.kopters.get(&id).is_some_and(|k| k.landed);
                self.set_disabled(c, k.id, !landed);
            } else if matches!(
                n.as_str(),
                "GUI_CT_LOAD_TT" | "GUI_CT_ESCORT_TT" | "GUI_CT_DISLNK_TT"
            ) {
                self.set_disabled(c, k.id, true);
            }
        }
        let max = g.kopter_max_hp().max(1);
        let pass = g.kopter_passengers(id).len();
        let k = g.dark.kopters.get(&id);
        let state = tr!(match k {
            Some(k) if k.dest.is_some() && !k.landed => "ui-kopter-flying",
            Some(k) if k.landed => "ui-kopter-landed",
            _ => "ui-kopter-hovering",
        });
        let (x, y) = (cont.x as f32 + 16.0, cont.y as f32 + 50.0);
        for (i, t) in [
            tr!("ui-health", percent = e.health.max(0) * 100 / max),
            tr!(
                "ui-kopter-passengers",
                count = pass,
                max = g.numbers().kopter_load
            ),
            tr!("ui-kopter-state", state = &state),
            tr!("ui-kopter-fly"),
        ]
        .into_iter()
        .enumerate()
        {
            self.extras
                .push(Extra::label([x, y + i as f32 * 17.0, 176.0, 16.0], t));
        }
    }

    // ---- shamans (side bar 56) ----

    /// Selected shamans: (ids, summed mana).
    pub(super) fn shamans(&self, g: &Game) -> (Vec<Id>, i32) {
        let ids: Vec<Id> = self
            .units
            .iter()
            .copied()
            .filter(|&id| {
                g.entities
                    .settler(id)
                    .is_some_and(|s| s.stype == wusel_game::dark::SHAMAN)
            })
            .collect();
        let mana = ids.iter().filter_map(|&id| g.shaman_mana(id)).sum();
        (ids, mana)
    }

    /// The magic side bar for shamans: own mana and the three casts; a
    /// chosen cast is sent with the next map click.
    pub(super) fn fill_shaman_bar(&mut self, g: &Game) -> bool {
        let (ids, mana) = self.shamans(g);
        if ids.is_empty() {
            return false;
        }
        let Some(cont) = self.container(56).cloned() else {
            return true;
        };
        for k in &cont.controls {
            self.set_hidden(56, k.id, true);
        }
        let (x, y) = (cont.x as f32 + 10.0, cont.y as f32 + 12.0);
        let w = cont.width as f32 - 20.0;
        let pool = g.ai_cfg("DTShamanManaPool", 10).max(1);
        self.extras.push(Extra::label(
            [x, y, w, 16.0],
            tr!("ui-shaman-mana", mana = mana, count = ids.len(), pool = pool),
        ));
        for (i, &(spell, key)) in SHAMAN_CASTS.iter().enumerate() {
            let name = tr!(key);
            let cost = g.ai_cfg(
                match spell {
                    0 => "DTManaCostEnslave",
                    2 => "DTManaCostRot",
                    _ => "DTManaCostTeleport",
                },
                5,
            );
            let mut b = Extra::local(
                [x, y + 24.0 + i as f32 * 26.0, w, 22.0],
                format!("{name} ({cost})"),
                super::Local::ShamanCast(spell),
            );
            b.on = self.shaman_cast == Some(spell);
            self.extras.push(b);
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::alike;

    #[test]
    fn who_does_the_same_is_one_line() {
        let who = |stype, text: &str, id| (stype, text.to_string(), id);
        let mut all: Vec<_> = (0..11).map(|i| who(49, "Geologist: idle", i)).collect();
        all.insert(4, who(47, "Pioneer: idle", 20));
        all.insert(8, who(49, "Geologist: on the way", 21));
        let lines = alike(all.clone());
        let seen: Vec<_> = lines.iter().map(|(t, ids)| (t.as_str(), ids.len())).collect();
        assert_eq!(seen, [("Pioneer: idle", 1), ("Geologist: idle", 11), ("Geologist: on the way", 1)]);
        all.reverse();
        assert_eq!(alike(all).iter().map(|l| &l.0).collect::<Vec<_>>(), lines.iter().map(|l| &l.0).collect::<Vec<_>>());
    }
}
