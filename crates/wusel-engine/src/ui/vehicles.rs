//! Building panels for vehicles and trade: workshops (vehicle hall,
//! shipyard: context 24 with the vehicle bar 51), market places and
//! ports (context 17 with the goods-out bar 53 and the destination list
//! in bar 54), and the Dark Tribe temple's unit orders (owner-drawn in
//! context 15: the original has no Dark Tribe GUI).

use super::{Extra, Local, Ui, UiEvent, labels_below};
use wusel_formats::guidat::Control;
use wusel_game::entity::Id;
use wusel_game::game::{Command, Game};
use wusel_game::ids::good as gd;
use wusel_game::vehicle::vt;

/// Goods of the trade bar's four categories (Basics, Food, Tools,
/// Weapons); a tribe sees those with an icon in its GUI, at most 9.
const TRADE_GOODS: [&[u8]; 4] = [
    // log, board, stone, coal, iron ore, gold ore, iron bar, gold bar, sulfur
    &[22, 7, 32, 10, 21, 15, 20, 14, 33],
    // fish, meat, bread, grain, flour, water, wine/mead/tequila/oil, honey,
    // pig, sheep, goat, goose, agave, sunflower
    &[
        11, 24, 9, 16, 12, 36, 37, 23, 35, 41, 19, 26, 30, 13, 39, 1, 42,
    ],
    // axe, pickaxe, saw, hammer, scythe, rod, shovel
    &[4, 25, 28, 18, 29, 27, 31],
    // sword, bow, armour, battle axe, blowgun, backpack catapult, ammo,
    // gunpowder, explosive arrow
    &[34, 8, 3, 5, 6, 38, 2, 17, 40],
];

/// Shipyard bar rows in the file's picture order (warship, trade ship,
/// ferry — identified from the button images).
const SHIPYARD_ROWS: [u8; 3] = [vt::WARSHIP, vt::TRANSPORT, vt::FERRY];

/// Dark temple order slots shown (dark::ORDER_SLOTS 0..4).
const DARK_SLOTS: [&str; 5] = [
    "ui-dark-swordsmen",
    "ui-dark-bowmen",
    "ui-dark-shamans",
    "ui-dark-gardeners",
    "ui-dark-farmers",
];

impl Ui {
    /// Display name of a vehicle type.
    pub(super) fn vehicle_name(&self, tribe: u8, vtype: u8) -> String {
        let (name, fallback) = match vtype {
            vt::WARSHIP => ("GUI_SV_WARSHIP_TT", "Warship"),
            vt::FERRY => ("GUI_SV_FERRY_TT", "Ferry"),
            vt::TRANSPORT => ("GUI_CAPTION_SHIP_TRADE", "Trade Ship"),
            vt::CART => ("GUI_SV_CART_TT", "Cart"),
            _ => match tribe {
                1 => ("GUI_SV_THORHAM_TT", "Thor's Hammer"),
                2 => ("GUI_SV_FIRESP_TT", "Firespitter"),
                4 => ("AO_GUI_SV_BALLIST_TT", "Ballista"),
                _ => ("GUI_SV_CATAPULT_TT", "Catapult"),
            },
        };
        let t = self.text_by_name(name);
        if t.is_empty() {
            fallback.to_string()
        } else {
            t
        }
    }

    /// Vehicle under construction of a workshop: (id, type, built %).
    fn workshop_current(g: &Game, id: Id) -> Option<(Id, u8, i32)> {
        let w = g.workshop(id)?;
        let e = g
            .entities
            .get(w.current)
            .filter(|e| e.alive && e.uid == w.current_uid)?;
        let v = g.entities.vehicle(w.current)?;
        let p = crate::scene::vehicle_progress(g, e, v);
        Some((w.current, v.vtype, (p * 100.0) as i32))
    }

    // ---- workshop context (24) ----

    pub(super) fn update_workshop(&mut self, g: &Game, id: Id) {
        let c = 24;
        let Some(cont) = self.container(c).cloned() else {
            return;
        };
        let Some(e) = g.entities.get(id) else { return };
        let cur = Self::workshop_current(g, id);
        let owner = e.owner.saturating_sub(1);
        for k in &cont.controls {
            let n = self.tname(k.tooltip).to_string();
            if k.kind == 6 && k.width == 120 && k.height == 82 {
                if let Some(s) = self.ctl(c, k.id) {
                    s.hidden = cur.is_none();
                    s.vehicle = cur.map(|(_, t, _)| (e.tribe, t, owner));
                }
            } else if k.kind == 10 {
                self.set_hidden(c, k.id, cur.is_none());
                self.set_value(c, k.id, cur.map_or(0, |x| x.2));
            } else if n == "GUI_SV_CRUSHVEHICLE_TT" {
                self.set_hidden(c, k.id, cur.is_none());
            } else if n == "GUI_SV_SIDEBAR_TT" {
                self.set_pressed(c, k.id, self.is_open(51));
            }
        }
        let text = match cur {
            Some((_, t, p)) => format!("{}: {p} %", self.vehicle_name(e.tribe, t)),
            None => tr!("ui-no-vehicle"),
        };
        self.extras.push(Extra::label(
            [cont.x as f32 + 16.0, cont.y as f32 + 268.0, 176.0, 16.0],
            text,
        ));
    }

    pub(super) fn workshop_action(&mut self, id: Id, k: &Control) -> Option<UiEvent> {
        match self.tname(k.tooltip) {
            "GUI_SV_CRUSHVEHICLE_TT" => {
                let w = self.snap.workshop_current?;
                self.commands.push(Command::DestroyVehicle { id: w });
                let _ = id;
                Some(UiEvent::Clicked)
            }
            "GUI_SV_SIDEBAR_TT" => {
                self.toggle_sidebar(51);
                Some(UiEvent::Clicked)
            }
            _ => None,
        }
    }

    // ---- vehicle bar (51) ----

    pub(super) fn fill_vehicle_bar(&mut self, g: &Game) {
        let c = 51;
        let Some(cont) = self.container(c).cloned() else {
            return;
        };
        let id = self.snap.ctx.id;
        let workshop = self.snap.ctx.container == 24;
        let (btype, tribe, owner) = g
            .entities
            .get(id)
            .and_then(|e| Some((g.entities.building(id)?.btype, e.tribe, e.owner)))
            .unwrap_or((0, 0, 1));
        let products = wusel_game::workshop::products(btype);
        let ship = wusel_game::workshop::is_shipyard(btype);
        let rows: Vec<u8> = if ship {
            SHIPYARD_ROWS.to_vec()
        } else {
            products.to_vec()
        };
        if !rows.contains(&self.veh_type) {
            self.veh_type = rows.first().copied().unwrap_or(0);
        }
        let orders = g.workshop(id).map(|w| w.orders).unwrap_or_default();
        self.snap.workshop_orders = orders;
        let mut radios: Vec<Control> = cont
            .controls
            .iter()
            .filter(|k| k.kind == 2)
            .cloned()
            .collect();
        radios.sort_by_key(|k| k.y);
        let mut counts: Vec<Control> = cont
            .controls
            .iter()
            .filter(|k| k.kind == 4 && k.y < 240)
            .cloned()
            .collect();
        counts.sort_by_key(|k| k.y);
        self.snap.bar_rows.clear();
        for (i, k) in radios.iter().enumerate() {
            let t = rows.get(i).copied().filter(|_| workshop);
            let name = t.map(|t| self.vehicle_name(tribe, t));
            let sel = self.veh_type;
            if let Some(s) = self.ctl(c, k.id) {
                s.hidden = t.is_none();
                // the vehicle hall has no pictures of its own: game sprites
                s.vehicle = t
                    .filter(|_| !ship)
                    .map(|t| (tribe, t, owner.saturating_sub(1)));
                s.image = if ship { None } else { Some((0, 0)) };
                s.pressed = t.is_some() && t == Some(sel);
                s.tip = name;
            }
            if let Some(l) = counts.get(i) {
                let v = t.map_or(String::new(), |t| orders[t as usize].to_string());
                self.set_text(c, l.id, v);
            }
            if let Some(t) = t {
                self.snap.bar_rows.push((k.id, t));
            }
        }
        // material of the chosen type
        let info = g.vehicle_info(tribe, self.veh_type);
        let mut icons: Vec<Control> = cont
            .controls
            .iter()
            .filter(|k| k.kind == 6 && k.width == 32)
            .cloned()
            .collect();
        icons.sort_by_key(|k| k.x);
        for (i, k) in icons.iter().enumerate() {
            let good = self
                .static_good
                .get(&k.image)
                .copied()
                .unwrap_or(if i == 0 { gd::BOARD } else { gd::IRONBAR });
            let n = info.as_ref().map_or(0, |v| {
                if good == gd::IRONBAR {
                    v.iron
                } else {
                    v.boards
                }
            });
            let label = cont
                .controls
                .iter()
                .find(|l| {
                    l.kind == 4
                        && l.y >= k.y
                        && l.y < k.y + 32
                        && l.x >= k.x + 30
                        && l.x <= k.x + 40
                })
                .map(|l| l.id);
            if let Some(l) = label {
                self.set_text(
                    c,
                    l,
                    if workshop {
                        n.to_string()
                    } else {
                        String::new()
                    },
                );
            }
        }
        for k in cont.controls.iter().filter(|k| k.kind == 0) {
            self.set_disabled(c, k.id, !workshop);
        }
    }

    pub(super) fn vehicle_bar_action(&mut self, k: &Control) -> Option<UiEvent> {
        if let Some(&(_, t)) = self.snap.bar_rows.iter().find(|r| r.0 == k.id) {
            self.veh_type = t;
            return Some(UiEvent::Clicked);
        }
        let id = self.snap.ctx.id;
        if self.snap.ctx.container != 24 || id == 0 {
            return None;
        }
        let (delta, abs) = Self::step_of(self.tname(k.tooltip))?;
        let vtype = self.veh_type;
        let cur = self.snap.workshop_orders[vtype as usize % vt::COUNT] as i32;
        // orders are 0..99 (no "continuously" in the workshop model)
        let target = abs.map_or(cur + delta, |a| a.min(99)).clamp(0, 99);
        if target != cur {
            self.commands.push(Command::WorkshopOrder {
                id,
                vtype,
                delta: (target - cur) as i16,
            });
            self.snap.workshop_orders[vtype as usize % vt::COUNT] = target as u8;
        }
        Some(UiEvent::Clicked)
    }

    // ---- trade context (17) ----

    pub(super) fn update_trade(&mut self, g: &Game, id: Id) {
        let c = 17;
        let Some(cont) = self.container(c).cloned() else {
            return;
        };
        let state = g.trade_state(id);
        let target = g.trade_target(id);
        let orders: Vec<(u8, u8)> = state
            .map(|t| {
                t.orders
                    .iter()
                    .enumerate()
                    .filter(|(_, o)| **o > 0)
                    .map(|(g, &o)| (g as u8, o))
                    .collect()
            })
            .unwrap_or_default();
        // top row: the export orders
        let mut top: Vec<Control> = cont
            .controls
            .iter()
            .filter(|k| k.kind == 6 && k.width == 32 && k.height == 32 && k.y < 240)
            .cloned()
            .collect();
        top.sort_by_key(|k| k.x);
        for (i, k) in top.iter().enumerate() {
            let labels = labels_below(&cont, k);
            match orders.get(i) {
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
                        s.tip = Some(tr!("ui-export", good = &tip));
                    }
                    for l in &labels {
                        self.set_hidden(c, l.id, false);
                        self.set_text(c, l.id, Self::order_text(n));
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
            match self.tname(k.tooltip) {
                "GUI_CT_TARGET_TT" => self.set_pressed(c, k.id, self.trade_pick == Some(id)),
                "GUI_CT_TRADE_TT" => self.set_pressed(c, k.id, self.is_open(53)),
                "GUI_TRADESIDEBAR_TT" => self.set_pressed(c, k.id, self.is_open(54)),
                _ => {}
            }
        }
        // destination line under the separator (click: show it)
        let (x, y) = (cont.x as f32 + 16.0, cont.y as f32 + 170.0);
        let mut line = if target != 0 {
            let name = g
                .entities
                .building(target)
                .map_or(String::new(), |b| self.building_name(b.btype));
            let p = g.entities.get(target).map(|e| e.pos);
            let mut l = Extra::label([x, y, 176.0, 17.0], format!("\u{2192} {name}"));
            l.goto = p;
            l.font = 9;
            l
        } else if self.trade_pick == Some(id) {
            Extra::label([x, y, 176.0, 17.0], tr!("ui-trade-click-dest"))
        } else {
            Extra::label([x, y, 176.0, 17.0], tr!("ui-trade-no-dest"))
        };
        line.font = 9;
        self.extras.push(line);
    }

    pub(super) fn trade_action(&mut self, id: Id, k: &Control) -> Option<UiEvent> {
        match self.tname(k.tooltip) {
            "GUI_CT_TARGET_TT" => {
                self.trade_pick = if self.trade_pick == Some(id) {
                    None
                } else {
                    Some(id)
                };
            }
            "GUI_CT_TRADE_TT" => self.toggle_sidebar(53),
            "GUI_TRADESIDEBAR_TT" => self.toggle_sidebar(54),
            _ => return None,
        }
        Some(UiEvent::Clicked)
    }

    /// Goods of trade category `cat` this tribe shows.
    fn trade_goods(&self, cat: u8) -> Vec<u8> {
        TRADE_GOODS[cat as usize % 4]
            .iter()
            .copied()
            .filter(|g| self.good_button.contains_key(g))
            .take(9)
            .collect()
    }

    // ---- goods-out bar (53): export orders ----

    pub(super) fn fill_trade_bar(&mut self, g: &Game) {
        let c = 53;
        let Some(cont) = self.container(c).cloned() else {
            return;
        };
        let id = self.snap.ctx.id;
        let trade = self.snap.ctx.container == 17;
        let orders = g
            .trade_state(id)
            .map(|t| t.orders.clone())
            .unwrap_or_default();
        self.snap.trade_orders = orders.clone();
        let goods = self.trade_goods(self.trade_cat);
        if !goods.contains(&self.trade_good) {
            self.trade_good = goods.first().copied().unwrap_or(0);
        }
        let tabs: Vec<(u16, u8)> = cont
            .controls
            .iter()
            .filter_map(|k| {
                let cat = match self.tname(k.tooltip) {
                    "GUI_CT_BASICS_TT" => 0,
                    "GUI_CT_FOOD_TT" => 1,
                    "GUI_CT_TOOLS_TT" => 2,
                    "GUI_CT_WEAPONS_TT" => 3,
                    _ => return None,
                };
                Some((k.id, cat))
            })
            .collect();
        for &(k, cat) in &tabs {
            self.set_pressed(c, k, cat == self.trade_cat);
        }
        // the small lamps above the tabs: categories with orders
        let mut lamps: Vec<Control> = cont
            .controls
            .iter()
            .filter(|k| k.kind == 6 && k.height == 6)
            .cloned()
            .collect();
        lamps.sort_by_key(|k| k.x);
        for (i, k) in lamps.iter().enumerate() {
            let any = self
                .trade_goods(i as u8)
                .iter()
                .any(|&g| orders.get(g as usize).is_some_and(|&o| o > 0));
            self.set_hidden(c, k.id, !any);
        }
        let mut slots: Vec<Control> = cont
            .controls
            .iter()
            .filter(|k| k.kind == 2 && k.width == 32)
            .cloned()
            .collect();
        slots.sort_by_key(|k| (k.y, k.x));
        self.snap.bar_goods.clear();
        for (i, k) in slots.iter().enumerate() {
            let good = goods.get(i).copied();
            let labels = labels_below(&cont, k);
            match good {
                Some(gd) => {
                    let pair = self.good_button.get(&gd).copied();
                    let chosen = self.trade_good;
                    let tip = self.good_name(gd);
                    if let Some(s) = self.ctl(c, k.id) {
                        s.hidden = false;
                        s.image = pair;
                        s.tip = Some(tip);
                        s.pressed = gd == chosen;
                        s.disabled = !trade;
                    }
                    let o = orders.get(gd as usize).copied().unwrap_or(0);
                    for l in &labels {
                        self.set_hidden(c, l.id, false);
                        self.set_text(c, l.id, Self::order_text(o));
                    }
                    self.snap.bar_goods.push((k.id, gd));
                }
                None => {
                    self.set_hidden(c, k.id, true);
                    for l in &labels {
                        self.set_hidden(c, l.id, true);
                    }
                }
            }
        }
        for k in cont.controls.iter().filter(|k| k.kind == 0) {
            self.set_disabled(c, k.id, !trade);
        }
    }

    pub(super) fn trade_bar_action(&mut self, k: &Control) -> Option<UiEvent> {
        let n = self.tname(k.tooltip).to_string();
        let cat = match n.as_str() {
            "GUI_CT_BASICS_TT" => Some(0),
            "GUI_CT_FOOD_TT" => Some(1),
            "GUI_CT_TOOLS_TT" => Some(2),
            "GUI_CT_WEAPONS_TT" => Some(3),
            _ => None,
        };
        if let Some(cat) = cat {
            self.trade_cat = cat;
            self.press_radio(53, k.id);
            return Some(UiEvent::Clicked);
        }
        if let Some(&(_, good)) = self.snap.bar_goods.iter().find(|x| x.0 == k.id) {
            self.trade_good = good;
            return Some(UiEvent::Clicked);
        }
        let id = self.snap.ctx.id;
        if self.snap.ctx.container != 17 || id == 0 || self.trade_good == 0 {
            return None;
        }
        let (delta, abs) = Self::step_of(&n)?;
        let good = self.trade_good;
        let cur = self
            .snap
            .trade_orders
            .get(good as usize)
            .copied()
            .unwrap_or(0) as i32;
        let count = match abs {
            Some(a) => a,
            None if cur >= 100 && delta > 0 => 100,
            None if cur >= 100 => (99 + delta).max(0),
            None => (cur + delta).clamp(0, 99),
        } as u8;
        self.commands
            .push(Command::SetTradeOrder { id, good, count });
        if let Some(o) = self.snap.trade_orders.get_mut(good as usize) {
            *o = count;
        }
        Some(UiEvent::Clicked)
    }

    // ---- destination list (bar 54) ----

    /// Bar 54 lists the possible destinations (own market places for a
    /// market place, own ports for a port); trading partners between
    /// players are not simulated.
    pub(super) fn fill_destinations(&mut self, g: &Game) {
        let c = 54;
        let Some(cont) = self.container(c).cloned() else {
            return;
        };
        for k in &cont.controls {
            self.set_hidden(c, k.id, true);
        }
        let id = self.snap.ctx.id;
        let (x, mut y) = (cont.x as f32 + 6.0, cont.y as f32 + 8.0);
        let w = cont.width as f32 - 12.0;
        if self.snap.ctx.container != 17 || id == 0 {
            return;
        }
        let Some(me) = g.entities.get(id) else { return };
        let port = g
            .entities
            .building(id)
            .is_some_and(|b| wusel_game::trade::is_port(b.btype));
        let target = g.trade_target(id);
        self.extras.push(Extra::label(
            [x, y, w, 18.0],
            self.text_or_vehicle("GUI_CT_TARGET_TT", "Destination"),
        ));
        y += 22.0;
        let mut cands: Vec<(i32, Id, u16, wusel_game::grid::Pos)> = g
            .entities
            .iter()
            .filter(|e| e.alive && e.owner == me.owner && e.id != id)
            .filter_map(|e| {
                let b = g.entities.building(e.id)?;
                (b.site.is_none()
                    && wusel_game::trade::is_trade_building(b.btype)
                    && wusel_game::trade::is_port(b.btype) == port)
                    .then_some((e.pos.dist(me.pos), e.id, b.btype, e.pos))
            })
            .collect();
        cands.sort();
        let mut none = Extra::button(
            [x, y, w, 20.0],
            tr!("ui-trade-none"),
            vec![Command::SetTradeTarget { id, target: 0 }],
        );
        none.on = target == 0;
        self.extras.push(none);
        y += 22.0;
        for (d, t, bt, _) in cands.into_iter().take(9) {
            let mut b = Extra::button(
                [x, y, w, 20.0],
                format!("{} ({d})", self.building_name(bt)),
                vec![Command::SetTradeTarget { id, target: t }],
            );
            b.font = 9;
            b.on = t == target;
            self.extras.push(b);
            y += 22.0;
        }
        y += 6.0;
        let mut pick = Extra::local([x, y, w, 20.0], tr!("ui-trade-pick"), Local::TradePick(id));
        pick.font = 9;
        pick.on = self.trade_pick == Some(id);
        self.extras.push(pick);
    }

    fn text_or_vehicle(&self, name: &str, fallback: &str) -> String {
        let t = self.text_by_name(name);
        if t.is_empty() {
            fallback.to_string()
        } else {
            t
        }
    }

    // ---- Dark Tribe temple / fortress (context 15) ----

    pub(super) fn update_dark_temple(&mut self, g: &Game) {
        let Some(cont) = self.container(15).cloned() else {
            return;
        };
        let p = self.player;
        let orders = g.dark_player_ref(p).map(|d| d.orders).unwrap_or_default();
        let mana = g.players.get(p as usize - 1).map_or(0, |x| x.mana);
        let (x0, mut y) = (cont.x as f32 + 14.0, cont.y as f32 + 136.0);
        self.extras.push(Extra::label(
            [x0, y, 180.0, 18.0],
            format!(
                "{}: {mana}",
                self.text_or_vehicle("GUI_CAPTION_GAME_MANA", "Mana")
            ),
        ));
        y += 22.0;
        for (slot, key) in DARK_SLOTS.iter().enumerate() {
            let name = tr!(key);
            let cur = orders[slot];
            let shown = if cur >= wusel_game::dark::ENDLESS {
                "\u{221e}".to_string()
            } else {
                cur.to_string()
            };
            self.extras.push(Extra::label(
                [x0, y, 104.0, 20.0],
                format!("{name}: {shown}"),
            ));
            let set = |count: u8| {
                vec![Command::DarkTempleOrder {
                    player: p,
                    slot: slot as u8,
                    count,
                }]
            };
            let minus = if cur >= 100 {
                99
            } else {
                cur.saturating_sub(1)
            };
            let plus = if cur >= 100 { 100 } else { (cur + 1).min(99) };
            for (i, (t, v)) in [("-", minus), ("+", plus), ("\u{221e}", 100), ("0", 0)]
                .into_iter()
                .enumerate()
            {
                let mut b = Extra::button([x0 + 106.0 + i as f32 * 19.0, y, 17.0, 20.0], t, set(v));
                b.font = 11;
                self.extras.push(b);
            }
            y += 23.0;
        }
    }
}
