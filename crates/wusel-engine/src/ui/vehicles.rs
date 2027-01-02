//! Building panels for vehicles and trade: workshops (vehicle hall,
//! shipyard: context 24 with the vehicle bar 51), market places and
//! ports (context 17 with the goods-out bar 53 and the destination list
//! in bar 54), and the Dark Tribe temple's unit orders (owner-drawn in
//! context 15: the original has no Dark Tribe GUI).

use super::plate::Look;
use super::{Extra, Local, Ui, UiEvent, labels_below};
use wusel_formats::guidat::Control;
use wusel_game::entity::Id;
use wusel_game::game::{Command, Game};
use wusel_game::ids::good as gd;
use wusel_game::trade::NoTrade;
use wusel_game::vehicle::vt;

/// Why goods cannot go to a building the player chose.
pub(super) fn no_way(why: NoTrade) -> Option<String> {
    match why {
        NoTrade::Water => Some(tr!("ui-trade-no-ship")),
        NoTrade::Land => Some(tr!("ui-trade-no-way")),
        NoTrade::Building => None,
    }
}

/// How far down the page of a market place or port there is room for lines and buttons of ours: its
/// slots for goods that are brought stay empty. Below them its piles take up to two rows.
const FREE: f32 = 178.0;

/// The goods of the bar beside a trading house, tab by tab (basics, food, tools, weapons), each
/// at its place in three rows of three as in the original; 0: nothing there. What only one tribe
/// has comes on top ([`own_goods`]).
const TRADE_GOODS: [[u8; 9]; 4] = {
    use gd::*;
    [
        [LOG, BOARD, STONE, GOLDBAR, IRONBAR, IRONORE, GOLDORE, COAL, 0],
        [BREAD, FISH, MEAT, FLOUR, GRAIN, WATER, 0, 0, 0],
        [HAMMER, SHOVEL, AXE, SAW, SCYTHE, PICKAXE, ROD, 0, 0],
        [SWORD, BOW, 0, ARMOR, 0, 0, SULFUR, 0, 0],
    ]
};

/// What a tribe has of its own in this bar: tab, place, good.
fn own_goods(tribe: u8) -> &'static [(usize, usize, u8)] {
    use gd::*;
    match tribe {
        1 => &[(1, 6, MEAD), (1, 7, HONEY), (3, 2, BATTLEAXE)],
        2 => &[(1, 6, TEQUILA), (1, 7, AGAVE), (3, 2, BLOWGUN), (3, 7, GUNPOWDER)],
        4 => &[(1, 6, SUNFLOWEROIL), (1, 7, SUNFLOWER), (3, 2, BACKPACKCATAPULT), (3, 7, EXPLOSIVEARROW)],
        _ => &[(1, 6, WINE), (3, 7, AMMO)],
    }
}

/// Shipyard bar rows in the file's picture order (warship, trade ship,
/// ferry — identified from the button images).
pub(super) const SHIPYARD_ROWS: [u8; 3] = [vt::WARSHIP, vt::TRANSPORT, vt::FERRY];

/// The game's own pictures of the vehicles, by people and [`wusel_game::vehicle::vt`]: large, as a
/// button, and as the chosen one.
#[rustfmt::skip]
const PICTURES: [(u8, [(u8, [u16; 3]); 5]); 4] = [
    (0, [(vt::WARMACHINE, [606, 612, 608]), (vt::WARSHIP, [611, 614, 613]), (vt::FERRY, [603, 607, 604]), (vt::TRANSPORT, [602, 610, 605]), (vt::CART, [616, 609, 615])]),
    (1, [(vt::WARMACHINE, [969, 970, 963]), (vt::WARSHIP, [966, 968, 967]), (vt::FERRY, [960, 962, 961]), (vt::TRANSPORT, [959, 965, 964]), (vt::CART, [972, 971, 973])]),
    (2, [(vt::WARMACHINE, [983, 984, 977]), (vt::WARSHIP, [980, 982, 981]), (vt::FERRY, [974, 976, 975]), (vt::TRANSPORT, [973, 979, 978]), (vt::CART, [985, 987, 986])]),
    (4, [(vt::WARMACHINE, [1012, 1015, 1014]), (vt::WARSHIP, [1016, 1019, 1018]), (vt::FERRY, [1000, 1003, 1002]), (vt::TRANSPORT, [1004, 1007, 1006]), (vt::CART, [1008, 1011, 1010])]),
];

/// Dark temple order slots shown (dark::ORDER_SLOTS 0..4).
const DARK_SLOTS: [&str; 5] = [
    "ui-dark-swordsmen",
    "ui-dark-bowmen",
    "ui-dark-shamans",
    "ui-dark-gardeners",
    "ui-dark-farmers",
];

impl Ui {
    /// The pictures of a vehicle in the player's interface. `None`: another people's, or in a guise.
    pub(super) fn vehicle_pictures(&self, tribe: u8, vtype: u8) -> Option<[u16; 3]> {
        let kin = wusel_game::folk::kin(tribe);
        if self.guise.is_some() || kin != wusel_game::folk::kin(self.tribe) {
            return None;
        }
        let (_, all) = PICTURES.iter().find(|p| p.0 == kin)?;
        all.iter().find(|p| p.0 == vtype).map(|p| p.1)
    }

    /// Display name of a vehicle type.
    pub(super) fn vehicle_name(&self, tribe: u8, vtype: u8) -> String {
        if vtype == vt::WARMACHINE
            && let Some(name) = super::own_names::war_machine(tribe)
        {
            return name;
        }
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
    pub(super) fn workshop_current(g: &Game, id: Id) -> Option<(Id, u8, i32)> {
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
        let pictures = cur.and_then(|(_, t, _)| self.vehicle_pictures(e.tribe, t));
        for k in &cont.controls {
            let n = self.tname(k.tooltip).to_string();
            if k.kind == 6 && k.width == 120 && k.height == 82 {
                if let Some(s) = self.ctl(c, k.id) {
                    s.hidden = cur.is_none();
                    s.image = pictures.map(|[large, ..]| (large, large));
                    s.vehicle = cur.filter(|_| pictures.is_none()).map(|(_, t, _)| (e.tribe, t, owner));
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
        // (the original has the picture and the bar)
        if !crate::options::on("workshop_reasons") {
            return;
        }
        let text = match cur {
            Some((_, t, p)) => format!("{}: {p} %", self.vehicle_name(e.tribe, t)),
            None => tr!("ui-no-vehicle"),
        };
        // (between the ornament and the picture)
        let ornament = cont.controls.iter().filter(|k| k.kind == 6 && k.width > 150 && k.y > 200);
        let top = ornament.map(|k| k.y + k.height).max().unwrap_or(273);
        self.extras.push(Extra::label([f32::from(cont.x) + 16.0, f32::from(cont.y + top), 176.0, 15.0], text));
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
        let workshop = self.sets(super::sites::VEHICLES);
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
            let pictures = t.and_then(|t| self.vehicle_pictures(tribe, t));
            if let Some(s) = self.ctl(c, k.id) {
                s.hidden = t.is_none();
                // (the file has the ships here)
                s.vehicle = t.filter(|_| pictures.is_none() && !ship).map(|t| (tribe, t, owner.saturating_sub(1)));
                s.image = pictures.map(|[_, up, chosen]| (up, chosen)).or((!ship).then_some((0, 0)));
                s.pressed = t.is_some() && t == Some(sel);
                s.tip = name;
            }
            if let Some(l) = counts.get(i) {
                let v = t.map(|t| Self::order_text(orders[t as usize])).unwrap_or_default();
                self.set_text(c, l.id, v);
            }
            if let Some(t) = t {
                self.snap.bar_rows.push((k.id, t));
            }
        }
        // what the one under the pointer needs (a finger points at nothing: the chosen one)
        let under = self.hover.filter(|h| h.0 == c).and_then(|h| self.snap.bar_rows.iter().find(|r| r.0 == h.1)).map(|r| r.1);
        let info = under.or(self.touch.then_some(self.veh_type)).and_then(|t| g.vehicle_info(tribe, t));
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
        if !self.sets(super::sites::VEHICLES) {
            return None;
        }
        let (delta, abs) = Self::step_of(self.tname(k.tooltip))?;
        let vtype = self.veh_type;
        let delta = abs.map_or(delta, |a| if a == 0 { -100 } else { a }) as i16;
        let now = &mut self.snap.workshop_orders[vtype as usize % vt::COUNT];
        let then = wusel_game::workshop::ordered(*now, delta);
        if then != *now {
            *now = then;
            self.commands.push(Command::WorkshopOrder { id, vtype, delta });
        }
        Some(UiEvent::Clicked)
    }

    // ---- trade context (17) ----

    pub(super) fn update_trade(&mut self, g: &Game, id: Id) {
        let c = self.snap.ctx.container;
        let Some(cont) = self.container(c).cloned() else {
            return;
        };
        for k in &cont.controls {
            match self.tname(k.tooltip) {
                "GUI_CT_TARGET_TT" => self.set_pressed(c, k.id, self.trade_pick == Some(id)),
                "GUI_TRADESIDEBAR_TT" => self.set_pressed(c, k.id, self.is_open(53)),
                // (the original shows the two arrows to trade with other players only)
                "GUI_CT_TRADE_TT" if !crate::options::on("destination_list") => {
                    self.set_hidden(c, k.id, true);
                    if self.is_open(54) {
                        self.toggle_sidebar(54);
                    }
                }
                "GUI_CT_TRADE_TT" => {
                    self.set_hidden(c, k.id, false);
                    self.set_pressed(c, k.id, self.is_open(54));
                }
                _ => {}
            }
        }
        // the map shows the way to the destination (scene.rs)
        let picking = self.trade_pick == Some(id);
        let why = match g.trade_target(id) {
            _ if picking => self.trade_refused,
            0 => None,
            target => g.no_trade(id, target),
        };
        let text = match why.and_then(no_way) {
            Some(why) => why,
            None if picking => tr!("ui-trade-click-dest"),
            None => return self.offer_orders(g, id, &cont),
        };
        let top = if c == super::sites::PAGE { f32::from(super::sites::TOP) } else { FREE };
        let (x, y) = (cont.x as f32 + 16.0, cont.y as f32 + top);
        // (two lines: in some languages the panel is not wide enough for one)
        self.extras.push(Extra { wrap: true, ..Extra::label([x, y, 176.0, 30.0], text) });
    }

    /// Whoever is under way for this market place or port can be called back, and whoever waits
    /// there for more goods sent off. (Above the goods, which may take both rows.)
    fn offer_orders(&mut self, g: &Game, id: Id, cont: &wusel_formats::guidat::Container) {
        let place = |y: f32| [f32::from(cont.x) + 16.0, f32::from(cont.y) + y, 176.0, 24.0];
        let n = g.trade_under_way(id);
        if n > 0 {
            let tip = Some(tr!("ui-call-back-tip"));
            self.extras.push(Extra { tip, ..Extra::button(place(FREE), tr!("ui-call-back", count = n), vec![Command::CallBack { id }]) });
        }
        if let Some((has, room)) = g.trade_loaded_so_far(id) {
            let tip = Some(tr!("ui-send-off-tip", count = has, max = room));
            self.extras.push(Extra { tip, ..Extra::button(place(FREE + 27.0), tr!("ui-send-off", count = has), vec![Command::SendOff { id }]) });
        }
    }

    pub(super) fn trade_action(&mut self, id: Id, k: &Control) -> Option<UiEvent> {
        match self.tname(k.tooltip) {
            "GUI_CT_TARGET_TT" => {
                let on = self.trade_pick != Some(id);
                self.leave_modes();
                self.trade_pick = on.then_some(id);
            }
            "GUI_TRADESIDEBAR_TT" => self.toggle_sidebar(53),
            "GUI_CT_TRADE_TT" => self.toggle_sidebar(54),
            _ => return None,
        }
        Some(UiEvent::Clicked)
    }

    /// Goods of trade category `cat` this tribe shows, place by place (0: an empty one).
    fn trade_goods(&self, cat: u8) -> [u8; 9] {
        let cat = usize::from(cat % 4);
        let mut goods = TRADE_GOODS[cat];
        for &(_, place, good) in own_goods(wusel_game::folk::kin(self.tribe)).iter().filter(|own| own.0 == cat) {
            goods[place] = good;
        }
        goods.map(|g| if self.good_button.contains_key(&g) { g } else { 0 })
    }

    // ---- goods-out bar (53): export orders ----

    pub(super) fn fill_trade_bar(&mut self, g: &Game) {
        let c = 53;
        let Some(cont) = self.container(c).cloned() else {
            return;
        };
        let id = self.snap.ctx.id;
        let trade = self.sets(super::sites::TRADE);
        let orders = g
            .trade_state(id)
            .map(|t| t.leave.clone())
            .unwrap_or_default();
        self.snap.trade_orders = orders.clone();
        let goods = self.trade_goods(self.trade_cat);
        if self.trade_good == 0 || !goods.contains(&self.trade_good) {
            self.trade_good = goods.into_iter().find(|g| *g != 0).unwrap_or(0);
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
            let good = goods.get(i).copied().filter(|g| *g != 0);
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
        if !self.sets(super::sites::TRADE) || self.trade_good == 0 {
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
        if !self.sets(super::sites::TRADE) {
            return;
        }
        let Some(me) = g.entities.get(id) else { return };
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
                g.trade_possible(id, e.id)
                    .then_some((e.pos.dist(me.pos), e.id, b.btype, e.pos))
            })
            .collect();
        cands.sort();
        let none = Extra::button([x, y, w, 20.0], tr!("ui-trade-none"), vec![Command::SetTradeTarget { id, target: 0 }]);
        self.extras.push(Extra { look: Look::Choice, font: 9, on: target == 0, ..none });
        y += 22.0;
        for (d, t, bt, _) in cands.into_iter().take(9) {
            let mut b = Extra::button([x, y, w, 20.0], "", vec![Command::SetTradeTarget { id, target: t }]);
            (b.look, b.font, b.on) = (Look::Choice, 9, t == target);
            self.name_place(&mut b, bt, d);
            self.extras.push(b);
            y += 22.0;
        }
        // ports on another water, and why they are not among those above
        let mut far: Vec<(i32, Id, u16)> = (g.entities.of(me.owner))
            .filter(|e| e.alive && g.no_trade(id, e.id) == Some(NoTrade::Water))
            .filter_map(|e| Some((e.pos.dist(me.pos), e.id, g.entities.building(e.id)?.btype)))
            .collect();
        far.sort();
        if !far.is_empty() {
            y += 6.0;
            let text = tr!("ui-trade-no-ship");
            let high = if self.text.line_width(&text, 9) > w - 6.0 { 32.0 } else { 18.0 };
            self.extras.push(Extra { wrap: true, ..Extra::label([x, y, w, high], text) });
            y += high;
            // (as many as there is room for above the button)
            let end = cont.y as f32 + cont.height as f32 - 46.0;
            let room = ((end - y) / 18.0).max(1.0) as usize;
            for (d, _, bt) in far.into_iter().take(room) {
                let mut line = Extra::label([x + 8.0, y, w - 8.0, 18.0], "");
                self.name_place(&mut line, bt, d);
                self.extras.push(line);
                y += 18.0;
            }
        }
        y += 6.0;
        let mut pick = Extra::local([x, y, w, 20.0], tr!("ui-trade-pick"), Local::TradePick(id));
        pick.font = 9;
        pick.on = self.trade_pick == Some(id);
        self.extras.push(pick);
    }

    /// A building to trade with and how far away it is. Where a name of two parts has no room
    /// (German: "Hafen/Anlegestelle"), the first one says enough.
    fn name_place(&mut self, line: &mut Extra, btype: u16, far: i32) {
        let name = self.building_name(btype);
        line.text = format!("{name} ({far})");
        if self.text.line_width(&line.text, line.font) * super::plate::SMALLEST > super::plate::room(line)[2]
            && let Some((first, _)) = name.split_once('/')
        {
            line.text = format!("{} ({far})", first.trim_end());
        }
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
