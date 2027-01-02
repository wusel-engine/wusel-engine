//! What the page of a building says about its work, above the line to its goods: how much it makes, in pieces a minute
//! and in percent of the best (`wusel_chains::s4::at_best`, or `wusel_game::expected` where it depends on the place), and
//! below why it stands still (`wusel_game::idle`) and how much is left. The bar is the one the original has for mines.

use super::plate::Look;
use std::collections::HashMap;
use super::{Extra, Ui, panels};
use crate::text::{COMES, GOES};
use wusel_formats::guidat::{Container, Control};
use wusel_game::entity::{Id, Kind, Pile, PileRole, RoleState};
use wusel_game::expected::Expected;
use wusel_game::game::Game;
use wusel_game::idle::Idle;
use wusel_game::ids::{building, good, house, settler};
use wusel_game::production::has_worker_role;

/// The bar of those who gather something. (The mines' is `panels::MINES_BAR`.)
const GATHERERS_BAR: u16 = 1096;
/// From the top of the page: below the house, above the line. Both lines are so high.
const TOP: f32 = 124.0;
const LINE: f32 = 16.0;
/// It is worked out anew after so many ticks: about two seconds.
const AGAIN: u32 = 28;

/// What was worked out last: of which house with the middle of its work where, and when.
pub(super) type Known = (Id, (i32, i32), u32, Option<Expected>);

/// Every five seconds somebody looks whether there is work in a house, and the last so many looks count: five minutes.
const LOOK: u32 = 70;
const LOOKS: u32 = 60;

/// In which of the player's houses there was work lately. Only for who looks at the panel: the match knows nothing of it, and it
/// begins anew with every match and every savegame.
#[derive(Default)]
pub(super) struct Worked {
    player: u8,
    at: u32,
    of: HashMap<Id, (u64, u32)>,
}

impl Worked {
    pub(super) fn look(&mut self, g: &Game, player: u8) {
        let at = g.tick / LOOK;
        if (self.player, self.at) == (player, at) && !self.of.is_empty() || !names_the_way() {
            return;
        }
        // (another match, or a jump to another time of a recording)
        if self.player != player || !(self.at..=self.at + LOOKS).contains(&at) {
            self.of.clear();
        }
        (self.player, self.at) = (player, at);
        let mut now = HashMap::new();
        for e in g.entities.of(player).filter(|e| e.alive) {
            let Some(b) = g.entities.building(e.id).filter(|b| b.site.is_none() && b.btype != building::HEALERHUT) else { continue };
            let kind = g.building_info(e.tribe, b.btype).map_or(-1, |i| i.house_kind);
            // (what mines and gatherers bring depends on their place: `wusel_game::expected`, but for the hunter)
            if !has_worker_role(kind) || kind == house::MINE || kind == house::GATHER && b.btype != building::HUNTERHUT {
                continue;
            }
            let (before, looks) = self.of.get(&e.id).copied().unwrap_or_default();
            now.insert(e.id, (before << 1 | u64::from(g.why_idle(e.id).is_none()), (looks + 1).min(LOOKS)));
        }
        self.of = now;
    }

    /// So much of the time, in percent.
    fn percent(&self, id: Id) -> Option<u32> {
        let (all, looks) = *self.of.get(&id)?;
        Some((all & ((1 << looks) - 1)).count_ones() * 100 / looks)
    }
}

/// How often somebody looks who is on his way into the barracks, and for how long it is remembered: a second, five minutes.
const LOOK_AT_RECRUITS: u32 = 14;
const REMEMBERED: u32 = 60 * LOOK;

/// Who became a soldier lately in which of the player's barracks. Like [`Worked`] only for who looks at the panel.
#[derive(Default)]
pub(super) struct Recruits {
    player: u8,
    at: u32,
    since: u32,
    /// Who, where, and when he was seen first.
    seen: Vec<(u32, Id, u32)>,
}

impl Recruits {
    pub(super) fn look(&mut self, g: &Game, player: u8) {
        let at = g.tick;
        if self.player == player && (self.at..self.at + LOOK_AT_RECRUITS).contains(&at) && self.since != 0 || !names_the_way() {
            return;
        }
        // (another match, or a jump to another time of a recording)
        if self.player != player || self.since == 0 || !(self.at..=self.at + REMEMBERED).contains(&at) {
            (self.seen, self.since) = (Vec::new(), at.max(1));
        }
        (self.player, self.at) = (player, at);
        self.seen.retain(|s| s.2 + REMEMBERED > at);
        for (&id, u) in &g.mil.units {
            let Some(job) = &u.recruit else { continue };
            if g.entities.get(id).is_some_and(|e| e.owner == player) && !self.seen.iter().any(|s| s.0 == u.uid) {
                self.seen.push((u.uid, job.barracks, at));
            }
        }
    }

    /// So many in ten minutes.
    fn in_ten_minutes(&self, barracks: Id) -> u32 {
        let ten = wusel_game::game::BEAT.minutes(10);
        let watched = self.at.saturating_sub(self.since).clamp(ten / 10, REMEMBERED);
        let all = self.seen.iter().filter(|s| s.1 == barracks).count() as u32;
        (all * ten + watched / 2) / watched
    }
}

/// Goods of a pile that carriers have in hand or go for.
#[derive(Clone, Copy, Default)]
pub(super) struct OnTheWay {
    comes: u8,
    goes: u8,
}

impl OnTheWay {
    /// What the people of the house itself bring and take does not count.
    pub(super) fn of(p: &Pile) -> Self {
        let (comes, goes) = (p.coming, p.leaving.min(p.amount));
        match p.role {
            PileRole::Production => OnTheWay { comes: 0, goes },
            PileRole::Trade => OnTheWay { comes, goes },
            _ => OnTheWay { comes, goes: 0 },
        }
    }
}

/// Whether the numbers of goods say how many more are on their way.
pub(super) fn names_the_way() -> bool {
    crate::options::on("workshop_reasons")
}

impl Ui {
    /// Beside the number `shown` of a pile on the page: how many more are coming, and how many are being fetched.
    /// Both at once (in a storage) stand on both sides of it.
    pub(super) fn show_on_the_way(&mut self, page: &Container, label: &Control, shown: &str, way: OnTheWay) {
        if way.comes == 0 && way.goes == 0 || !names_the_way() {
            return;
        }
        let half = self.text.line_width(shown, label.font) / 2.0;
        let middle = f32::from(page.x + label.x) + f32::from(label.width) / 2.0;
        let (y, h) = (f32::from(page.y + label.y), f32::from(label.height));
        let mut put = |text: String, font: u8, tip: String, left: bool| {
            let wide = self.text.line_width(&text, font) + 6.0;
            let x = if left { middle - half - wide + 1.0 } else { middle + half - 1.0 };
            self.extras.push(Extra { font, tip: Some(tip), ..Extra::label([x.round(), y, wide, h], text) });
        };
        if way.comes > 0 {
            put(format!("+{}", way.comes), COMES, tr!("ui-goods-come", n = u32::from(way.comes)), false);
        }
        if way.goes > 0 {
            put(format!("\u{2212}{}", way.goes), GOES, tr!("ui-goods-go", n = u32::from(way.goes)), way.comes > 0);
        }
    }

    /// What the house brings where it is. Its worker's ways are walked for it, so not in every picture.
    fn expected(&mut self, g: &Game, id: Id) -> Option<Expected> {
        let center = g.entities.building(id)?.work_center;
        match self.expected {
            Some((of, at, when, known)) if (of, at) == (id, center) && (when..when + AGAIN).contains(&g.tick) => known,
            _ => {
                let new = g.expected_of(id);
                self.expected = Some((id, center, g.tick, new));
                new
            }
        }
    }

    /// Where both lines have room on the page `c`, beside the buttons there.
    fn above_the_line(&self, c: usize) -> Option<[f32; 4]> {
        let page = self.container(c)?;
        let (top, end) = (TOP as u16, (TOP + 2.0 * LINE) as u16);
        let (mut left, mut right) = (14, 192);
        for k in page.controls.iter().filter(|k| matches!(k.kind, 0..=3) && k.y + k.height > top && k.y < end) {
            if self.ctl_ref(c, k.id).is_some_and(|s| s.hidden) {
                continue;
            }
            if k.x < 100 { left = left.max(k.x + k.width + 3) } else { right = right.min(k.x - 3) }
        }
        Some([f32::from(page.x + left), f32::from(page.y) + TOP, f32::from(right - left), 2.0 * LINE])
    }

    /// The picture of the worker stands a little higher, away from the first line, if there are lines, and so does
    /// how many of these buildings are not finished, above it.
    fn lift_worker(&mut self, c: usize, up: bool) {
        // (each with its kind and size; in the files they are below the end of these heights, and go up into them)
        const PARTS: [(u8, [u16; 2], std::ops::RangeInclusive<u16>, u16); 2] = [(6, [20, 45], 77..=82, 6), (4, [30, 20], 60..=64, 5)];
        let page = self.dat.containers.get_mut(c).and_then(Option::as_mut);
        for k in page.into_iter().flat_map(|p| &mut p.controls).filter(|k| k.x == 20) {
            let part = PARTS.iter().find(|p| (p.0, p.1) == (k.kind, [k.width, k.height]) && (*p.2.start()..=p.2.end() + p.3).contains(&k.y));
            let Some((.., high, by)) = part else { continue };
            match (up, high.contains(&k.y)) {
                (true, false) => k.y -= by,
                (false, true) => k.y += by,
                _ => {}
            }
        }
    }

    /// The panel `c` of the building `id`.
    pub(super) fn update_reason(&mut self, g: &Game, id: Id, c: usize) {
        let says = crate::options::on("workshop_reasons");
        if !matches!(c, 15 | 18..=22 | 24) {
            return;
        }
        self.lift_worker(c, says);
        if !says {
            return;
        }
        let Some(rect) = self.above_the_line(c) else { return };
        let Some(b) = g.entities.building(id) else { return };
        let (owner, tribe) = g.entities.get(id).map_or((0, 0), |e| (e.owner, e.tribe));
        let btype = b.btype;
        if c == 22 {
            return self.about_recruits(g, id, (owner, tribe), rect);
        }
        let kind = g.building_info(tribe, btype).map_or(-1, |i| i.house_kind);
        if kind == house::BIGTEMPLE {
            return self.about_priests(g, id, rect);
        }
        let made = match kind {
            house::PRODUCTION => Some(if b.product != 0 { b.product } else { b.last_product }).filter(|&good| good != 0),
            _ => b.piles.iter().filter_map(|&p| g.entities.pile(p)).find(|p| p.role == PileRole::Production).map(|p| p.good),
        };
        let expected = self.expected(g, id);
        let runs = g.last_runs(id);
        let brought = runs.iter().filter(|&&made| made).count() as u32;
        let last = (!runs.is_empty()).then(|| tr!("ui-last-runs", n = runs.len() as u32, made = brought, nothing = runs.len() as u32 - brought));
        // (what depends on the place is known from there; for all others counts how much was worked)
        let percent = expected.map(|e| e.percent()).or_else(|| self.worked.percent(id));
        let best = match expected {
            Some(e) => Expected { ticks: e.best, ..e }.in_ten_minutes() * u32::from(g.numbers().output(btype)),
            None if kind == house::WORKSHOP => {
                let begun = Self::workshop_current(g, id).map(|(_, vehicle, _)| vehicle);
                let vehicle = begun.or_else(|| wusel_game::workshop::products(btype).first().copied());
                vehicle.and_then(|v| wusel_chains::s4::vehicle_at_best(&g.rules(), tribe, btype, v)).unwrap_or(0)
            }
            None => wusel_chains::s4::at_best(&g.rules(), tribe, btype).unwrap_or(0),
        };
        if let Some(percent) = percent.filter(|_| matches!(c, 18 | 19 | 21 | 24)) {
            let bar = if c == 18 { GATHERERS_BAR } else { panels::MINES_BAR };
            self.set_hidden(c, bar, false);
            self.set_value(c, bar, percent as i32);
            if let Some(s) = self.ctl(c, bar) {
                s.tip = Some(if expected.is_some() { tr!("ui-expected-bar", percent = percent) } else { tr!("ui-worked-hint") });
            }
        }
        let [x, y, w, h] = rect;
        if let Some(percent) = percent {
            let ten = match expected {
                Some(e) => e.in_ten_minutes() * u32::from(g.numbers().output(btype)),
                None => (best * percent + 50) / 100,
            };
            let what = match (expected, made) {
                (Some(_), Some(good)) => tr!("ui-expected-rate", good = &self.good_name(good)),
                (Some(_), None) => tr!("ui-expected-bar", percent = percent),
                (None, _) => tr!("ui-worked-hint"),
            };
            let tips = [best_is(best), Some(what), last.clone()];
            let tip = tips.into_iter().flatten().collect::<Vec<_>>().join(" ");
            let text = if best == 0 { tr!("ui-worked", percent = percent) } else { format!("{}  ·  {percent} %", a_minute(ten)) };
            let look = made.filter(|_| best > 0).map_or(Look::Plate, Look::Good);
            self.extras.push(Extra { look, tip: Some(tip), ..Extra::label([x, y, w, LINE], text) });
        }
        let above = percent.is_some();
        let left = left_for(g, tribe, btype).zip(expected).filter(|(_, e)| e.left > 0).map(|(left, e)| {
            let text = match left {
                Left::Trees => tr!("ui-left-trees", n = e.left),
                Left::Stones => tr!("ui-left-stones", n = e.left),
                Left::Fish => tr!("ui-left-fish", n = e.left),
                Left::Ground => tr!("ui-left-ground", n = e.left),
            };
            (text, e.left)
        });
        // (why it stands still comes below what it could bring, and has both lines if there is none)
        if let Some(why) = g.why_idle(id) {
            let full = why == Idle::NoRoom && full_for(btype).is_some();
            let text = self.reason(&why);
            let room = w - 6.0;
            let fits = self.text.line_width(&text, 9) <= room;
            // (how much is left stays beside it, if need be only the number)
            let beside = left.as_ref().filter(|_| above).map(|(words, n)| {
                let whole = format!("{text}  ·  {words}");
                if self.text.line_width(&whole, 9) <= room {
                    return whole;
                }
                let number = format!("  ·  {n}");
                let wide = self.text.line_width(&number, 9);
                self.shortened(&text, 9, room - wide) + &number
            });
            let short = match beside {
                Some(both) => both,
                None if above && !fits => self.shortened(&text, 9, room),
                None => text.clone(),
            };
            let tip = match (full, &left) {
                (true, _) => Some(tr!("ui-why-full-hint")),
                (false, Some((words, _))) => Some(format!("{text}. {words}. {}", tr!("ui-left-hint"))),
                (false, None) if short != text => Some(text),
                (false, None) => last,
            };
            let rect = match (above, fits) {
                (true, _) => [x, y + LINE, w, LINE],
                (false, true) => [x, y + LINE / 2.0, w, LINE],
                (false, false) => [x, y, w, h],
            };
            self.extras.push(Extra { wrap: !above, tip, ..Extra::label(rect, short) });
            return;
        }
        if let Some((text, _)) = left {
            self.extras.push(Extra { tip: Some(tr!("ui-left-hint")), ..Extra::label([x, y + LINE, w, LINE], text) });
        } else if btype == building::HEALERHUT {
            let text = tr!("ui-wounded", n = wounded_around(g, id, owner, tribe));
            self.extras.push(Extra::label([x, y, w, LINE], text));
        }
    }

    /// The barracks: soldiers a minute, and what they wait for.
    fn about_recruits(&mut self, g: &Game, id: Id, (owner, tribe): (u8, u8), [x, y, w, _]: [f32; 4]) {
        let best = wusel_chains::s4::at_best(&g.rules(), tribe, wusel_game::military::bt::BARRACKS).unwrap_or(0);
        let ten = self.recruits.in_ten_minutes(id);
        let percent = (ten * 100 + best / 2).checked_div(best).unwrap_or(0).min(100);
        let tip = [best_is(best), Some(tr!("ui-recruits-hint"))].into_iter().flatten().collect::<Vec<_>>().join(" ");
        let text = format!("{}  ·  {percent} %", a_minute(ten));
        self.extras.push(Extra { tip: Some(tip), ..Extra::label([x, y, w, LINE], text) });
        let orders = g.mil.players.get(usize::from(owner).wrapping_sub(1)).map_or([0; 10], |p| p.recruit);
        let lying = |good: u8| {
            let piles = g.entities.building(id).into_iter().flat_map(|b| &b.piles).filter_map(|&p| g.entities.pile(p));
            piles.filter(|p| p.role == PileRole::Deliver && p.good == good).map(|p| i32::from(p.available())).max().unwrap_or(0)
        };
        // (the same that `Game::update_barracks` looks at)
        let (mut missing, mut ready) = (Vec::new(), false);
        for (slot, _) in orders.iter().enumerate().filter(|(_, n)| **n > 0) {
            let Some(need) = wusel_game::barracks::recruit_need(tribe, slot).filter(|n| !g.is_forbidden_unit(owner, n.stype)) else { continue };
            let cost = g.numbers().recruit(need.stype);
            let wanted = [(need.weapon, cost.weapon), (need.extra, cost.armor), (good::GOLDBAR, cost.gold)];
            let lacks: Vec<u8> = wanted.into_iter().filter(|&(good, n)| good != 0 && lying(good) < n).map(|(good, _)| good).collect();
            ready |= lacks.is_empty();
            missing.extend(lacks.into_iter().filter(|good| !missing.contains(good)).collect::<Vec<_>>());
        }
        let ordered = match orders.iter().any(|&n| n >= 100) {
            true => Self::order_text(100),
            false => orders.iter().map(|&n| u32::from(n)).sum::<u32>().to_string(),
        };
        let ordered = tr!("ui-recruits-ordered", n = &ordered);
        let why = match () {
            _ if !g.entities.building(id).is_some_and(|b| b.working) => Some(Idle::Stopped),
            _ if orders == [0; 10] => Some(Idle::NoOrders),
            _ if !ready && !missing.is_empty() => Some(Idle::NoGoods(missing)),
            _ => None,
        };
        let (text, tip) = match why {
            Some(why) => {
                let text = self.reason(&why);
                let tip = if why == Idle::NoOrders { text.clone() } else { format!("{text}. {ordered}.") };
                (self.shortened(&text, 9, w - 6.0), tip)
            }
            None => (ordered.clone(), ordered),
        };
        self.extras.push(Extra { tip: Some(tip), ..Extra::label([x, y + LINE, w, LINE], text) });
    }

    /// The big temple: when the next priest comes out of it, and how many are still to come.
    fn about_priests(&mut self, g: &Game, id: Id, [x, y, w, _]: [f32; 4]) {
        let Some((e, b)) = g.entities.get(id).zip(g.entities.building(id)) else { return };
        if b.to_release == 0 {
            return;
        }
        let rounds = g.building_info(e.tribe, b.btype).map_or(0, |i| i.production_delay.max(0) as u32 + 1);
        let gone = if let RoleState::Rest { counter } = b.role { u32::from(counter) } else { 0 };
        let wait = wusel_game::game::BEAT.seconds(u64::from(rounds.saturating_sub(gone) * 14));
        let next = if b.working { tr!("ui-next-priest", n = wait as u32) } else { self.reason(&Idle::Stopped) };
        let next = self.shortened(&next, 9, w - 6.0);
        self.extras.push(Extra::label([x, y, w, LINE], next));
        self.extras.push(Extra::label([x, y + LINE, w, LINE], tr!("ui-priests-left", n = u32::from(b.to_release))));
    }

    /// A tower or castle: how many are in it, and how many it wants, left of its buttons.
    pub(super) fn about_garrison(&mut self, inside: usize, coming: usize, wanted: usize) {
        let Some(page) = self.container(16).filter(|_| names_the_way()) else { return };
        let rect = [f32::from(page.x) + 14.0, f32::from(page.y) + 134.0, 70.0, LINE];
        let tip = tr!("ui-garrison", inside = inside as u32, coming = coming as u32, wanted = wanted as u32);
        self.extras.push(Extra { tip: Some(tip), ..Extra::label(rect, format!("{inside} / {wanted}")) });
    }

    pub(super) fn reason(&self, why: &Idle) -> String {
        let key = match why {
            Idle::NoTool(tool) => {
                let name = self.good_name(*tool);
                return tr!("ui-why-no-tool", good = &name);
            }
            Idle::NoGoods(goods) => {
                let names: Vec<String> = goods.iter().map(|&g| self.good_name(g)).collect();
                return tr!("ui-why-missing", goods = &names.join(", "));
            }
            Idle::Stopped => "ui-why-stopped",
            Idle::NoWorker => "ui-why-no-worker",
            Idle::NoCarrier => "ui-why-no-carrier",
            Idle::Hungry => "ui-why-no-food",
            Idle::NoRoom => full_for(self.snap.ctx.btype).unwrap_or("ui-why-full"),
            Idle::Enough => "ui-why-target",
            Idle::NothingFound => nothing_for(self.snap.ctx.btype),
            Idle::Empty => "ui-why-empty",
            Idle::NoOrders => "ui-why-no-orders",
            Idle::NoPatients => "ui-why-no-patients",
        };
        tr!(key)
    }
}

/// Pieces a minute, from those in ten.
pub(super) fn a_minute(ten: u32) -> String {
    tr!("ui-per-minute", whole = ten / 10, tenth = ten % 10)
}

/// What 100 % means for such a building, if that is known.
fn best_is(ten: u32) -> Option<String> {
    (ten > 0).then(|| tr!("ui-best-rate", rate = &a_minute(ten)))
}

/// Wounded soldiers of the player and his allies where a healer looks for them.
fn wounded_around(g: &Game, id: Id, owner: u8, tribe: u8) -> u32 {
    let Some((e, b)) = g.entities.get(id).zip(g.entities.building(id)) else { return 0 };
    let middle = e.pos.offset(b.work_center.0, b.work_center.1);
    let radius = g.building_info(tribe, b.btype).map_or(1, |i| i.working_area_radius.clamp(1, 30));
    let hurt = g.mil.units.keys().filter_map(|&u| g.entities.get(u)).filter(|e| {
        let Kind::Settler(s) = &e.kind else { return false };
        e.alive && g.alliance(e.owner) == g.alliance(owner) && s.stype != settler::CARRIER && e.health < g.full_hp(e.owner, e.tribe, s.stype) && e.pos.dist(middle) <= radius
    });
    hurt.count() as u32
}

/// Why a smith has no room for more: what he makes stays with him until somebody fetches it.
fn full_for(btype: u16) -> Option<&'static str> {
    use wusel_game::ids::building;
    match btype {
        building::TOOLSMITH => Some("ui-why-full-tools"),
        building::WEAPONSMITH => Some("ui-why-full-weapons"),
        _ => None,
    }
}

/// What is not there for whoever works in such a building.
fn nothing_for(btype: u16) -> &'static str {
    use wusel_game::ids::building;
    match btype {
        building::WOODCUTTERHUT => "ui-why-no-trees",
        building::STONECUTTERHUT => "ui-why-no-stones",
        building::WATERWORKHUT => "ui-why-no-water",
        building::FISHERHUT => "ui-why-no-fish",
        building::HUNTERHUT => "ui-why-no-game",
        _ => "ui-why-nothing",
    }
}

/// What a house uses up around it.
enum Left {
    Trees,
    Stones,
    Fish,
    Ground,
}

fn left_for(g: &Game, tribe: u8, btype: u16) -> Option<Left> {
    use wusel_game::ids::{building, house};
    match btype {
        building::WOODCUTTERHUT => Some(Left::Trees),
        building::STONECUTTERHUT => Some(Left::Stones),
        building::FISHERHUT if !g.tweaks.agreed.endless_fish => Some(Left::Fish),
        _ => g.building_info(tribe, btype).filter(|i| i.house_kind == house::MINE).map(|_| Left::Ground),
    }
}
