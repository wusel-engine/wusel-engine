//! Panel contents from the game state, and what their controls do.
//! Controls are found by their tooltip names, by icon
//! images and by geometry (label below an icon), so the same code serves
//! all four tribe layouts.

use super::history::WHOLE;
use super::plate::Look;
use super::reasons::OnTheWay;
use super::sites::Way;
use super::{people, tables, wares};
use super::{Extra, Local, Ui, UiEvent, guise::Shown, label_beside, label_right, labels_below};
use wusel_formats::guidat::Control;
use wusel_game::entity::{Activity, Id, Kind, PileRole};
use wusel_game::game::{Command, Game, PriorityMove};
use wusel_game::ids::{building, house, settler};
use wusel_game::screen::News;
use std::collections::HashMap;

/// Our own buttons on the pages of the menu begin and end where the game's golden lines do.
const LEFT: f32 = 16.0;
const WIDE: f32 = 176.0;
/// The button for a market place's destination: a lesson waits for it.
const MARKET_TARGET: u16 = 1061;
/// Whoever lives there has an area to work in.
fn works_around(g: &Game, tribe: u8, btype: u16) -> bool {
    g.building_info(tribe, btype).is_some_and(|i| i.working_area_radius > 0)
}

/// What a count label shows.
#[derive(Clone)]
pub(super) enum Bind {
    Good(u8),
    Jobs(Vec<u16>),
    /// "Working carriers": all carriers not on strike (as the original).
    Working,
    /// Idle carriers.
    Free,
    Strike,
    Beds,
}

/// How many carriers may still learn a trade: in each economy sector those above the least
/// number, whether they stand about, carry something or are on their way to a tool. Those
/// outside all sectors don't count.
fn spare(carriers: &HashMap<u32, [u32; 2]>, least: u16) -> u32 {
    carriers.iter().filter(|(sector, _)| **sector != 0).map(|(_, [n, _])| n.saturating_sub(least.into())).sum()
}

/// How many of them can do so at once: either those at work or the least number has to be taken off,
/// whichever is more. (Whoever works is one of those who stay.)
fn free_now(carriers: &HashMap<u32, [u32; 2]>, least: u16) -> u32 {
    carriers.iter().filter(|(sector, _)| **sector != 0).map(|(_, [n, idle])| n.saturating_sub(least.into()).min(*idle)).sum()
}

/// A strength in percent, to a decimal.
fn percent(of_256: i32) -> String {
    format!("{:.1}", f64::from(of_256) * 100.0 / 256.0)
}

/// Per-frame numbers about all players.
#[derive(Default)]
pub(super) struct Stats {
    /// (player, settler type) → count.
    pub(super) settlers: HashMap<(u8, u16), u32>,
    /// Settler type → count in the economy sector at the screen centre
    /// (local player; Local/Global switch on Local).
    pub(super) local: HashMap<u16, u32>,
    /// Per player index: idle carriers, striking carriers.
    idle: Vec<u32>,
    /// The local player's carriers in each of their economy sectors, and those of them without work.
    carriers_here: HashMap<u32, [u32; 2]>,
    strike: Vec<u32>,
    /// The local player's settlers without work, see [`super::glance::idle`].
    pub(super) waiting: [u32; 4],
    /// Who will still come out of the local player's new houses.
    pub(super) to_come: u32,
    /// Per player index: goods in piles by good id.
    pub(super) goods: Vec<Vec<u32>>,
    /// Per player index: building material in finished buildings and sites.
    pub(super) material: Vec<u32>,
}

impl Stats {
    /// Of the local player's carriers those that may learn a trade, those of them that can do so at
    /// once, and those that stay what they are.
    pub(super) fn carriers(&self, least: u16) -> [u32; 3] {
        let all: u32 = self.carriers_here.iter().filter(|(sector, _)| **sector != 0).map(|(_, [n, _])| n).sum();
        let spare = spare(&self.carriers_here, least);
        [spare, free_now(&self.carriers_here, least), all - spare]
    }
}

/// What the open context panel is about (kept for the click handlers).
#[derive(Default, Clone)]
pub(super) struct CtxInfo {
    pub id: Id,
    pub btype: u16,
    pub container: usize,
    pub working: bool,
    pub next: Option<Id>,
    pub sidebar: Option<usize>,
    pub accept: u64,
    /// A tower with enemies about: it cannot be pulled down.
    pub besieged: bool,
    /// With it, and with those chosen together with it, go the last towers.
    pub last_tower: bool,
}

/// Values from the last update that the click handlers need.
#[derive(Default)]
pub(super) struct Snap {
    pub ctx: CtxInfo,
    pub want: HashMap<u16, i16>,
    /// Carriers on their way to become one (fetching the tool), per type:
    /// shown with the wanted ones as "+n" until they are done.
    pub converting: HashMap<u16, i16>,
    /// The state of the match in which these were counted, and for whom.
    of: Option<(u64, u8)>,
    pub min_carriers: u16,
    pub most_carriers: u16,
    pub tool_orders: Vec<u8>,
    /// The ordered tools, the next one first; nothing: they are made in turns.
    pub tool_line: Option<Vec<u8>>,
    pub weapon_orders: Vec<u8>,
    /// Target stocks per good.
    pub targets: Vec<u8>,
    /// Transport priority: good per slot (rank order).
    pub trp_goods: Vec<u8>,
    /// Transport priority: default good per slot (rank order).
    pub trp_default: Vec<u8>,
    /// Distribution rows: (track id, consumer building type, weight).
    pub dist_rows: Vec<(u16, u16, u8)>,
    /// Weapon sliders: (track id, good, percent).
    pub weapon_rows: Vec<(u16, u8, u8)>,
    /// Values set by commands not yet executed: (what, value, game tick).
    pub pending: Vec<(Pend, i32, u32)>,
    pub tick: u32,
    /// Selected units: positions, and the wounded ones.
    pub units_pos: Vec<(Id, wusel_game::grid::Pos)>,
    pub wounded: Vec<Id>,
    /// Everybody of them who is hurt at all.
    pub hurt: Vec<Id>,
    /// Selected specialists, those of each line about what they do.
    pub alike: Vec<Vec<Id>>,
    /// Tower menu: (control, kind 0 sword / 1 bow, index), wishes.
    pub tower_slots: Vec<(u16, u8, u8)>,
    pub tower_wish: [u8; 2],
    /// Selected wheeled vehicles (crush button).
    pub wheelers: Vec<Id>,
    /// The ferry they would go aboard.
    pub ferry: Option<Id>,
    /// A selected ferry has somebody aboard and can be told where to let them out (the rule
    /// `unload_there`).
    pub unload_there: bool,
    /// Where the arrow on the page of a single vehicle leads.
    pub next_vehicle: Option<(Id, wusel_game::grid::Pos)>,
    /// The selection is a manakopter.
    pub kopter: bool,
    /// A priest (or shaman) is selected.
    pub priest: bool,
    /// Workshop: vehicle under construction, order counts.
    pub workshop_current: Option<Id>,
    pub workshop_orders: [u8; wusel_game::vehicle::vt::COUNT],
    /// Vehicle bar rows (radio id, vehicle type); trade bar goods (radio id, good).
    pub bar_rows: Vec<(u16, u8)>,
    pub bar_goods: Vec<(u16, u8)>,
    /// Export orders of the trade building in the panel.
    pub trade_orders: Vec<u8>,
    /// Recruitment orders.
    pub recruit: [u8; 10],
    /// How many carriers may still learn a trade in the part of the realm at the screen's centre.
    pub free: u32,
}

/// A player setting changed by a command in flight.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Pend {
    Tool(u8),
    Weapon(u8),
    MinCarriers,
    Want(u16),
    Target(u8),
}

impl Snap {
    fn get(&self, p: Pend) -> i32 {
        match p {
            Pend::Tool(g) => self.tool_orders.get(g as usize).copied().unwrap_or(0) as i32,
            Pend::Weapon(g) => self.weapon_orders.get(g as usize).copied().unwrap_or(0) as i32,
            Pend::MinCarriers => self.min_carriers as i32,
            Pend::Want(t) => self.want.get(&t).copied().unwrap_or(0) as i32,
            Pend::Target(g) => self.targets.get(g as usize).copied().unwrap_or(0) as i32,
        }
    }

    fn put(&mut self, p: Pend, v: i32) {
        match p {
            Pend::Tool(g) => {
                if let Some(o) = self.tool_orders.get_mut(g as usize) {
                    *o = v as u8;
                }
            }
            Pend::Weapon(g) => {
                if let Some(o) = self.weapon_orders.get_mut(g as usize) {
                    *o = v as u8;
                }
            }
            Pend::MinCarriers => self.min_carriers = v as u16,
            Pend::Want(t) => {
                self.want.insert(t, v as i16);
            }
            Pend::Target(g) => {
                if let Some(o) = self.targets.get_mut(g as usize) {
                    *o = v as u8;
                }
            }
        }
    }

    /// Remember a value the UI just commanded (shown until the game has it).
    pub fn set(&mut self, p: Pend, v: i32) {
        self.put(p, v);
        self.pending.retain(|q| q.0 != p);
        self.pending.push((p, v, self.tick));
    }

    /// Overlay commanded values that the game state does not show yet.
    fn overlay(&mut self) {
        let tick = self.tick;
        let pending = std::mem::take(&mut self.pending);
        for (p, v, t) in pending {
            if self.get(p) != v && tick < t + 30 {
                self.put(p, v);
                self.pending.push((p, v, t));
            }
        }
    }
}

/// A big temple, and the player may say where its new priests go.
pub(super) fn sends_priests(g: &Game, tribe: u8, btype: u16) -> bool {
    g.tweaks.priests_place && g.building_info(tribe, btype).is_some_and(|i| i.house_kind == house::BIGTEMPLE)
}

/// How much of the work in a mine brings something, on its page. (Those of the gatherers have one, too.)
pub(super) const MINES_BAR: u16 = 1137;

fn icon32(k: &Control) -> bool {
    k.kind == 6 && k.width == 32 && k.height == 32
}

/// Spread `v` for row `i` and rescale the others so all sum to 100.
fn spread(vals: &[u8], i: usize, v: u8) -> Vec<u8> {
    let mut out = vals.to_vec();
    out[i] = v.min(100);
    let others: Vec<usize> = (0..vals.len()).filter(|&j| j != i).collect();
    if others.is_empty() {
        return out;
    }
    let rest = 100 - out[i] as i32;
    let sum: i32 = others.iter().map(|&j| vals[j] as i32).sum();
    let mut given = 0;
    for &j in &others {
        let w = if sum > 0 {
            vals[j] as i32 * rest / sum
        } else {
            rest / others.len() as i32
        };
        out[j] = w as u8;
        given += w;
    }
    // rounding remainder to the largest other
    if let Some(&j) = others.iter().max_by_key(|&&j| out[j]) {
        out[j] = (out[j] as i32 + rest - given).clamp(0, 100) as u8;
    }
    out
}

/// A line of the statistics: a player, or a team whose players keep their numbers to themselves.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Compared {
    /// The player, or the first one of the team, from 0.
    at: usize,
    /// Its number, as in the large window.
    team: Option<u8>,
    players: Vec<usize>,
}

/// Everybody has a line of their own. Only of a team of which nobody's numbers may be seen (`seen`) there is one for
/// all of them together, and only as long as two of them still play: the numbers of one alone would be theirs.
/// `is_out`: who does not count for that. `team`: `None` where there is nothing of that.
fn compared(all: &[usize], team: impl Fn(usize) -> Option<u8>, seen: impl Fn(usize) -> bool, is_out: impl Fn(usize) -> bool) -> Vec<Compared> {
    let mut teams: Vec<(u8, Vec<usize>)> = Vec::new();
    for at in all {
        let Some(t) = team(*at) else { continue };
        match teams.iter_mut().find(|x| x.0 == t) {
            Some(x) => x.1.push(*at),
            None => teams.push((t, vec![*at])),
        }
    }
    teams.retain(|t| t.1.len() > 1);
    let mut lines = Vec::new();
    for at in all {
        let of = team(*at).and_then(|t| teams.iter().position(|x| x.0 == t));
        let whole = of.filter(|n| {
            let players = &teams[*n].1;
            !players.iter().any(|p| seen(*p)) && players.iter().filter(|p| !is_out(**p)).count() > 1
        });
        match whole {
            Some(n) if teams[n].1[0] == *at => lines.push(Compared { at: *at, team: Some(n as u8 + 1), players: teams[n].1.clone() }),
            Some(_) => {}
            None => lines.push(Compared { at: *at, team: None, players: vec![*at] }),
        }
    }
    lines
}

/// Control ids of a statistics page (see `Ui::stat_ids`).
struct StatIds {
    range: [u16; 3],
    max: u16,
    zero: u16,
    times: [u16; 3],
    unit: u16,
    fwd: u16,
    back: u16,
    zoom_in: u16,
    zoom_out: u16,
    value: u16,
    modes: &'static [u16],
}

impl Ui {
    /// Icon → count-label bindings of the statistics-style pages.
    pub(super) fn compute_bindings(&self) -> Vec<(usize, u16, Bind)> {
        let mut out = Vec::new();
        for c in self.dat.containers.iter().flatten() {
            if !matches!(c.index, 27 | 30 | 31 | 32 | 48) {
                continue;
            }
            for k in c.controls.iter().filter(|k| k.kind == 6) {
                let name = self.tname(k.tooltip);
                // (the second: coal and sulfur of the Trojans)
                let bind = if name.contains("_GOODS_") || name.starts_with("GUI_NEW_") {
                    match self.tip_good.get(&k.tooltip) {
                        Some(&g) => Bind::Good(g),
                        None => continue,
                    }
                } else if name == "GUI_JOB_CAR_TT" {
                    Bind::Working
                } else if name == "GUI_JOB_FREE_TT" {
                    Bind::Free
                } else if name == "GUI_STRIKE_NUMBER_TT" {
                    Bind::Strike
                } else if name == "GUI_BEDS_START_TT" || name == "GUI_JOB_FREEBEDS_TT" {
                    Bind::Beds
                } else if let Some(j) = self.tip_jobs.get(&k.tooltip) {
                    Bind::Jobs(j.clone())
                } else if let (true, Some(&g)) = (
                    matches!(c.index, 30 | 32) && k.tooltip == 0xFFFF,
                    self.static_good.get(&k.image),
                ) {
                    Bind::Good(g)
                } else {
                    continue;
                };
                let below = labels_below(c, k).into_iter().next();
                let label = if matches!(bind, Bind::Free) {
                    label_right(c, k).or(below)
                } else {
                    below
                };
                if let Some(l) = label {
                    out.push((c.index, l.id, bind));
                }
            }
        }
        out
    }

    /// Everything that is counted, only once for every state of the match.
    fn counted(&mut self, g: &Game, full: bool) -> std::sync::Arc<Stats> {
        let sector = match self.view_center.zip(g.tiling.as_ref()).filter(|_| self.sel.local) {
            Some((at, tiling)) => tiling.eco(&g.world, at),
            None => 0,
        };
        let mut counted = std::mem::take(&mut self.counted);
        let key = self.moment.map(|moment| (moment, self.player, sector, full));
        let stats = counted.get(key, || std::sync::Arc::new(self.stats(g, sector, full))).clone();
        self.counted = counted;
        stats
    }

    /// `sector`: the part of the land that is also counted alone, 0 for none. `full`: the material in houses, too.
    pub(super) fn stats(&self, g: &Game, sector: u32, full: bool) -> Stats {
        let tiling = g.tiling.as_ref();
        let eco_at = |p| tiling.map_or(0, |t| t.eco(&g.world, p));
        let n = g.players.len();
        let mut s = Stats {
            idle: vec![0; n],
            strike: vec![0; n],
            goods: vec![vec![0; 64]; n],
            material: vec![0; n],
            ..Default::default()
        };
        for e in g.entities.iter() {
            if !e.alive || e.owner == 0 || e.owner as usize > n {
                continue;
            }
            let pi = e.owner as usize - 1;
            if let Kind::Building(b) = &e.kind
                && e.owner == self.player
                && b.to_release > 0
                && b.site.is_none()
                && g.building_info(e.tribe, b.btype).is_some_and(|i| i.house_kind == house::RESIDENCE)
            {
                s.to_come += u32::from(b.to_release);
            }
            match &e.kind {
                Kind::Settler(st) => {
                    *s.settlers.entry((e.owner, st.stype)).or_default() += 1;
                    if sector != 0 && e.owner == self.player && eco_at(e.pos) == sector {
                        *s.local.entry(st.stype).or_default() += 1;
                    }
                    if e.owner == self.player
                        && let Some(who) = super::glance::idle(st)
                    {
                        s.waiting[who] += 1;
                    }
                    if st.stype == settler::CARRIER {
                        if e.owner == self.player {
                            let here = s.carriers_here.entry(eco_at(e.pos)).or_default();
                            here[0] += 1;
                            here[1] += u32::from(super::glance::idle(st).is_some());
                        }
                        if st.strike {
                            s.strike[pi] += 1;
                        } else if matches!(st.activity, Activity::Idle) && st.carrying == 0 {
                            s.idle[pi] += 1;
                        }
                    }
                }
                Kind::Pile(p) => s.goods[pi][p.good as usize % 64] += p.amount as u32,
                Kind::Building(b) if full => {
                    let m = match &b.site {
                        Some(site) => site.consumed.iter().map(|&x| x as u32).sum(),
                        None => g
                            .building_info(e.tribe, b.btype)
                            .map_or(0, |i| (i.boards + i.stone + i.gold).max(0) as u32),
                    };
                    s.material[pi] += m;
                }
                _ => {}
            }
        }
        s
    }

    fn count(&self, s: &Stats, p: u8, types: &[u16]) -> u32 {
        types
            .iter()
            .map(|t| s.settlers.get(&(p, *t)).copied().unwrap_or(0))
            .sum()
    }

    /// Fill the open panels from the game state (call once per frame).
    pub fn update(&mut self, g: &Game, player: u8, audio: &crate::audio::Settings) {
        self.player = player;
        self.settle_modern();
        // (the view of a new match has the first tower in its middle, and that is on no part of the land)
        self.view_center = self.view_center.map(|p| g.ground_meant(player, p));
        self.seated = self.seated(g);
        self.compared = self.compared(g);
        self.mission_level = Some(&g.script.setup).filter(|s| s.campaign).map(|s| s.difficulty);
        self.messages_frame();
        self.news_frame(g);
        self.extras.clear();
        self.no_pictures();
        self.help_button();
        self.script.tick = g.clock();
        self.script.peace = wusel_match::agreed::Peace::of_s4(g);
        self.audio_cur = *audio;
        self.repeat();
        let pi = player.saturating_sub(1) as usize;
        let Some(ps) = g.players.get(pi) else { return };
        // snapshot for the click handlers
        self.snap.want.clear();
        // (the pages of the settlers are about the part of the land in the middle of the view)
        let here = self.view_center.map_or(0, |p| g.eco_of(p));
        for t in [settler::DIGGER, settler::BUILDER, 46, 47, 48, 49, 50] {
            self.snap.want.insert(t, g.wanted(player, t, here));
        }
        let now = self.moment.map(|moment| (moment, player));
        if now.is_none() || self.snap.of != now {
            self.snap.of = now;
            self.snap.converting.clear();
            for e in g.entities.iter() {
                if e.owner != player || !e.alive {
                    continue;
                }
                if let Kind::Settler(st) = &e.kind
                    && let Activity::Convert { profession, .. } = st.activity
                {
                    *self.snap.converting.entry(profession).or_insert(0) += 1;
                }
            }
        }
        self.worked.look(g, player);
        self.recruits.look(g, player);
        self.snap.min_carriers = ps.min_carriers;
        self.snap.most_carriers = g.most_kept_carriers();
        self.snap.tool_orders = ps.tool_orders.clone();
        self.snap.tool_line = g.tweaks.tool_line.then(|| ps.tool_line());
        self.snap.weapon_orders = ps.weapon_orders.clone();
        self.snap.targets = ps.targets.clone();
        self.snap.tick = g.tick;
        if g.script.setup.mode == 3 && !self.economy {
            // an economic contest opens on its own page
            self.economy = true;
            self.pages.insert(8, 77);
            if self.context == super::Context::None && g.tick < 100 {
                self.press_tooltip(0, super::match_page::MENU);
                self.open_bar(8, 77);
            }
        }
        self.settle_overview(g, player);
        self.settle_view();
        self.count_army(g, player);
        self.snap.overlay();
        self.record_history(g);
        // context panel
        self.update_context(g);
        self.fill_find(g);
        let open: Vec<usize> = self.open.iter().map(|d| d.container).collect();
        let full = open.iter().any(|c| matches!(c, 28 | 75 | 76));
        let stats = self.counted(g, full);
        self.count_free(g);
        self.fill_glance(g, &stats);
        // count labels
        let (one_number, free) = (crate::options::on("fine_bars"), free_now(&stats.carriers_here, ps.min_carriers));
        let binds: Vec<(usize, u16, String)> = self
            .bindings
            .iter()
            .filter(|b| open.contains(&b.0))
            .map(|(c, id, b)| {
                let n = match b {
                    Bind::Good(gd) => stats.goods[pi][*gd as usize % 64],
                    Bind::Jobs(t) if *c == 31 && self.sel.local => t
                        .iter()
                        .map(|ty| {
                            if wusel_game::military::warrior_type(*ty) != 0 {
                                stats.settlers.get(&(player, *ty)).copied().unwrap_or(0)
                            } else {
                                stats.local.get(ty).copied().unwrap_or(0)
                            }
                        })
                        .sum(),
                    Bind::Jobs(t) => self.count(&stats, player, t),
                    // "Working carriers": the original counts idle carriers
                    // too (22 at the start of AllGreen, all standing in the
                    // castle); striking ones have their own counter.
                    Bind::Working => self
                        .count(&stats, player, &[settler::CARRIER])
                        .saturating_sub(stats.strike[pi]),
                    // (with the option "free" means the same everywhere, as in the overview)
                    Bind::Free if one_number => free,
                    Bind::Free => stats.idle[pi],
                    Bind::Strike => stats.strike[pi],
                    Bind::Beds => ps.beds,
                };
                (*c, *id, n.to_string())
            })
            .collect();
        for (c, id, s) in binds {
            self.set_text(c, id, s);
        }
        let all = self.count(&stats, player, &[settler::CARRIER]);
        let about = one_number.then(|| tr!("ui-free-carriers", all = all, free = free, rest = all.saturating_sub(free)));
        for (c, tip) in open.iter().flat_map(|c| ["GUI_JOB_FREE_TT", "GUI_JOB_CAR_TT"].map(|t| (*c, t))) {
            if let Some(k) = self.by_tip(c, tip)
                && let Some(s) = self.ctl(c, k.id)
            {
                s.about.clone_from(&about);
            }
        }
        if open.contains(&31) {
            self.fill_beds(g, player, ps.beds);
        }
        if g.dark_playable(player) {
            self.fill_dark_houses(g, player, &open);
        } else {
            self.fill_build_counts(g, player, &open);
        }
        if super::sidebars::columns() == super::sidebars::Columns::Themselves
            && let Some(k) = self.by_tip(tables::TOWN, "GUI_BB_EYECATCHERGENERAL_TT")
        {
            self.set_pressed(tables::TOWN, k.id, self.is_open(tables::ORNAMENTS));
        }
        for id in [614, 616, 615, 617] {
            let on = minimap_bit(id).is_some_and(|b| self.minimap_mask & b != 0);
            self.set_pressed(0, id, on);
        }
        self.name_match_buttons();
        let numbers = open.contains(&tables::OVERVIEW);
        for c in open {
            match c {
                tables::OVERVIEW => self.fill_overview(g, &stats, player),
                30 => self.fill_specialists(g, &stats, player),
                32 => self.fill_basic(g, player),
                wares::PAGE => self.fill_wares(g),
                25 => self.fill_priority(g, &ps.transport),
                26 => self.fill_distribution(g, &ps.supply),
                47 => self.fill_tools(),
                46 => self.fill_weapons(&ps.weapon_pct, ps.auto_weapons),
                28 | 75 | 76 if self.awake(c) => self.fill_statistics(c, g, &stats),
                36..=39 => self.fill_options(c),
                super::settings_pages::OWN => self.fill_own_page(),
                7 => self.fill_settings_bar(),
                34 => {
                    let ours = self.asked.is_none() && super::match_page::on();
                    let t = match &self.asked {
                        Some(a) => a.words[0].clone(),
                        // (there the buttons say what the question is)
                        None if self.leaving.save && !ours => self.leaving.note.clone(),
                        None => {
                            // (the question fills its place: what is lost stands above it)
                            let note = self.leaving.note.clone();
                            if let Some((x, top)) = self.container(34).map(|k| (f32::from(k.x), f32::from(k.y))).filter(|_| !note.is_empty()) {
                                self.extras.push(Extra { wrap: true, ..Extra::label([x + 13.0, top + 36.0, 184.0, 40.0], note) });
                            }
                            // (in the same words as the button that led here)
                            if ours { tr!("ui-leave-question") } else { self.text_by_name("GUI_ACAP_EXTRAS_QUIT") }
                        }
                    };
                    let three = self.asked.is_none() && self.leaving.save;
                    for name in ["GUI_Q_YES_TT", "GUI_Q_NO_TT"] {
                        if let Some(k) = self.by_tip(34, name) {
                            self.set_hidden(34, k.id, three || ours);
                        }
                    }
                    if let Some(k) = self
                        .container(34)
                        .and_then(|k| k.controls.iter().find(|k| k.kind == 21))
                        .map(|k| k.id)
                    {
                        self.set_text(34, k, t);
                    }
                    match self.asked.as_ref().map(|a| a.words.clone()) {
                        Some([_, about, keys]) => {
                            for (y, h, text) in [(12.0, 76.0, about), (214.0, 60.0, keys)] {
                                if let Some((x, top)) = self.container(34).map(|k| (f32::from(k.x), f32::from(k.y))) {
                                    self.extras.push(Extra { wrap: true, ..Extra::label([x + 13.0, top + y, 184.0, h], text) });
                                }
                            }
                        }
                        None if ours => {
                            let gives_up = !self.watches && !self.cut_off && !crate::options::campaign() && !g.defeated(player) && g.mil.winner.is_none();
                            self.fill_answers(gives_up);
                        }
                        None => {
                            // (below its question whether to leave; each button has one place: those that
                            // have nothing to do with leaving are on the pages of the settings)
                            let gives_up = !self.watches && !self.cut_off && !crate::options::campaign() && !g.defeated(player) && g.mil.winner.is_none();
                            let all = [
                                (three, tr!("ui-play-on")),
                                (three, tr!("ui-leave")),
                                (three, tr!("ui-save-and-leave")),
                                (gives_up, tr!("ui-give-up")),
                                (self.tries, tr!("ui-simulation")),
                            ];
                            let font = self.letters_of(all.iter().filter(|a| a.0).map(|a| &a.1));
                            let mut free = 216.0;
                            if three {
                                for (text, what) in [
                                    (tr!("ui-play-on"), Local::Stay),
                                    (tr!("ui-leave"), Local::Leave),
                                    (tr!("ui-save-and-leave"), Local::SaveAndLeave),
                                ] {
                                    self.way_to_all(34, free - 44.0, text, what, font);
                                    free += 30.0;
                                }
                                free -= 32.0;
                            }
                            if gives_up {
                                self.way_to_all(34, free, tr!("ui-give-up"), Local::GiveUp, font);
                                free += 30.0;
                            }
                            if self.tries {
                                self.way_to_all(34, free, tr!("ui-simulation"), Local::TryThings, font);
                                if let Some(e) = self.extras.last_mut() {
                                    e.tip = Some(tr!("ui-simulation-tip"));
                                }
                            }
                        }
                    }
                }
                33 => self.fill_saves(),
                super::match_page::PAGE => self.fill_menu(),
                people::PAGE => self.fill_people(g),
                35 => self.fill_briefing(),
                77 => self.fill_economy(g),
                50 => self.fill_storage_bar(),
                51 => self.fill_vehicle_bar(g),
                53 => self.fill_trade_bar(g),
                54 => self.fill_destinations(g),
                48 => self.fill_recruit(g),
                55 => self.fill_groups(g),
                56 => {
                    if !self.fill_shaman_bar(g) {
                        self.fill_magic(g);
                    }
                }
                _ => {}
            }
        }
        self.arrange(g);
        self.cut_task();
        if !numbers && self.is_open(tables::OVERVIEW) {
            // (only now it is known that it has room: not a frame without its numbers)
            self.fill_overview(g, &stats, player);
        }
        // (the arrow of the overview lies on the frame of the next box)
        self.show_army();
        self.show_overview(g, &stats, player);
        self.tell_facts(g);
    }

    /// The ways to all settings and to the makers of the program, from `y` on.
    pub(super) fn ways(&mut self, c: usize, y: f32) {
        let (settings, report) = (tr!("ui-all-settings"), tr!("ui-report"));
        let font = self.letters_of([&settings, &report]);
        // (whoever plays with fingers has no key for it)
        if self.touch || crate::options::may_open_settings() {
            self.way_to_all(c, y, settings, Local::Settings, font);
        }
        if crate::options::may_report() {
            self.way_to_all(c, y + 30.0, report, Local::Report, font);
        }
    }

    /// A button for one of the pages that lie over the match.
    fn way_to_all(&mut self, c: usize, y: f32, text: String, what: Local, font: u8) {
        if let Some((x, top)) = self.container(c).map(|k| (f32::from(k.x) + LEFT, f32::from(k.y) + y)) {
            self.extras.push(Extra { font, ..Extra::local([x, top, WIDE, 26.0], text, what) });
        }
    }

    /// The graphics page as the History Edition has it: no choice of a
    /// resolution, both engines fixed to the only (hardware) mode, texture
    /// quality and filtering.
    fn fill_original_graphics(&mut self) {
        for (id, text) in [
            (1161, 898),
            (1162, 1724),
            (1177, 903),
            (1157, 899),
            (1156, 897),
            (1158, 900),
            (1159, 1724),
            (1164, 896),
        ] {
            let t = self.text_id(text);
            self.set_text(36, id, t);
        }
        for id in [1152, 1153, 1154, 1155, 1165, 1166, 1167, 1163, 1172, 1160, 1170] {
            self.set_hidden(36, id, true);
        }
        self.set_pressed(36, 1173, true);
        self.set_pressed(36, 1171, true);
        if !self.pressed(36, 1168) && !self.pressed(36, 1169) {
            self.set_pressed(36, 1169, true);
        }
    }

    /// The original's overview below the side panel.
    fn fill_overview(&mut self, g: &Game, s: &Stats, player: u8) {
        use wusel_game::ids::good;
        let pi = usize::from(player).saturating_sub(1);
        let Some(ps) = g.players.get(pi) else { return };
        let goods = |of: &[u8]| of.iter().map(|&x| s.goods[pi][usize::from(x)]).sum::<u32>();
        let soldiers: Vec<u16> = (29..=44).chain(61..=63).collect();
        let percent = |strength: i32| format!("{}%", strength * 100 / 256);
        let lines = [
            (622, goods(&[good::BOARD]).to_string()),
            (623, goods(&[good::STONE]).to_string()),
            (625, goods(&[good::GOLDBAR]).to_string()),
            (624, goods(&[good::SWORD, good::BOW, good::BATTLEAXE, good::BLOWGUN, good::BACKPACKCATAPULT]).to_string()),
            (630, goods(&[good::BREAD, good::MEAT, good::FISH]).to_string()),
            (631, spare(&s.carriers_here, ps.min_carriers).to_string()),
            (632, ps.beds.to_string()),
            (633, self.count(s, player, &soldiers).to_string()),
            (637, percent(g.offence(player))),
            (638, percent(g.defence(player))),
            (639, ps.mana.to_string()),
        ];
        for (id, line) in lines {
            self.set_text(tables::OVERVIEW, id, line);
        }
        self.explain_strength(g, player, tables::OVERVIEW, &[634, 637], true);
        self.explain_strength(g, player, tables::OVERVIEW, &[635, 638], false);
    }

    /// What the strength of a player's soldiers comes from, abroad and at home (option `fine_bars`).
    pub(super) fn strength_made_of(&self, g: &Game, player: u8) -> [Option<String>; 2] {
        let parts = g.strength_parts(player).filter(|_| crate::options::on("fine_bars"));
        let abroad = parts.map(|parts| {
            let [start, buildings, ornaments, sets] = parts.map(percent);
            let mut why = tr!(
                "ui-strength-parts",
                start = start.as_str(),
                buildings = buildings.as_str(),
                ornaments = ornaments.as_str(),
                sets = sets.as_str()
            );
            let all: i32 = parts.iter().sum();
            if all > 128 {
                why += &tr!("ui-strength-less", less = percent((all - g.offence(player)).max(0)).as_str());
            }
            why
        });
        [abroad, parts.map(|_| tr!("ui-strength-home-parts"))]
    }

    /// Show with these controls how strong the soldiers are (abroad or at home), to a decimal,
    /// and what that comes from.
    pub(super) fn explain_strength(&mut self, g: &Game, player: u8, c: usize, ids: &[u16], abroad: bool) {
        let [far, home] = self.strength_made_of(g, player);
        let words = if abroad {
            far.map(|why| (tr!("ui-strength-abroad", all = percent(g.offence(player)).as_str()), why))
        } else {
            home.map(|why| (tr!("ui-strength-home", all = percent(g.defence(player)).as_str()), why))
        };
        let (tip, about) = words.unzip();
        for &id in ids {
            if let Some(k) = self.ctl(c, id) {
                k.tip.clone_from(&tip);
                k.about.clone_from(&about);
            }
        }
    }

    /// Settler statistics: total beds under the beds icon and, right of it,
    /// "(initial free beds/total − initial)", where the difference is what
    /// residences added.
    fn fill_beds(&mut self, g: &Game, player: u8, total: u32) {
        let Some(c) = self.container(31) else { return };
        let Some(icon) = c
            .controls
            .iter()
            .find(|k| k.kind == 6 && self.tname(k.tooltip) == "GUI_BEDS_START_TT")
        else {
            return;
        };
        let Some(total_label) = labels_below(c, icon).into_iter().next() else {
            return;
        };
        let Some(right) = label_right(c, &total_label) else { return };
        let mut extra = 0u32;
        for e in g.entities.iter() {
            if let (true, Kind::Building(b)) = (e.alive && e.owner == player, &e.kind) {
                if b.site.is_none() {
                    if let Some(i) = g.building_info(e.tribe, b.btype) {
                        if i.house_kind == wusel_game::ids::house::RESIDENCE {
                            extra += u32::from(g.residents(player, &i));
                        }
                    }
                }
            }
        }
        let extra = extra.min(total);
        self.set_text(31, right.id, format!("({}/{})", total - extra, extra));
    }

    /// Build pages: finished count and "+N" construction sites next to every
    /// building icon, and the boards/stone/gold cost of the hovered building
    /// (0 0 0 when none is hovered).
    fn fill_build_counts(&mut self, g: &Game, player: u8, open: &[usize]) {
        // Local/Global (shared by all pages that have it): pressed image
        // (green globe) = whole realm, released (red) = economy sector at
        // the screen centre (sector 0 counts nothing)
        let local = self.sel.local;
        for &c in open {
            let ids: Vec<u16> = self
                .container(c)
                .map(|cc| {
                    cc.controls
                        .iter()
                        .filter(|k| self.tname(k.tooltip).ends_with("LOCGLO_TT"))
                        .map(|k| k.id)
                        .collect()
                })
                .unwrap_or_default();
            for id in ids {
                self.set_pressed(c, id, !local);
            }
        }
        let pages: Vec<_> = super::tables::BUILD_COUNTERS
            .iter()
            .filter(|(c, _, _)| open.contains(c))
            .collect();
        if pages.is_empty() {
            return;
        }
        let tiling = g.tiling.as_ref();
        let eco_at = |p| tiling.map_or(0, |t| t.eco(&g.world, p));
        let sector = self.view_center.map_or(0, eco_at);
        let mut done: HashMap<u16, u32> = HashMap::new();
        let mut sites: HashMap<u16, u32> = HashMap::new();
        for e in g.entities.iter() {
            if !e.alive || e.owner != player {
                continue;
            }
            if let Kind::Building(b) = &e.kind {
                let btype = building::plain(b.btype);
                // (the bar with the ornamental buildings always counts the whole realm)
                let everywhere = !local || super::tables::is_ornament(btype);
                if !everywhere && (sector == 0 || eco_at(e.pos) != sector) {
                    continue;
                }
                let m = if b.site.is_some() { &mut sites } else { &mut done };
                *m.entry(btype).or_default() += 1;
            }
        }
        let hovered = self.hover.and_then(|(c, id)| Some((c, *self.build_buttons.get(&id)?)));
        let tribe = self.tribe;
        let cost = hovered
            .and_then(|(_, b)| {
                // shipyard and port show the cost of their first oriented variant
                let b = match b {
                    31 => 58,
                    32 => 52,
                    b => b,
                };
                g.building_info(tribe, b)
            })
            .map_or([0; 3], |i| [i.boards, i.stone, i.gold].map(|v| v.max(0) as u32));
        for (c, list, cost_ids) in pages {
            for id in self.gone_buttons.clone() {
                self.set_hidden(*c, id, true);
            }
            for &(b, count_id, plus_id) in list.iter() {
                let Some(b) = wusel_game::folk::own_building(tribe, b) else {
                    self.set_hidden(*c, count_id, true);
                    self.set_hidden(*c, plus_id, true);
                    continue;
                };
                self.set_text(*c, count_id, done.get(&b).copied().unwrap_or(0).to_string());
                let n = sites.get(&b).copied().unwrap_or(0);
                self.set_text(*c, plus_id, format!("+{n}"));
                self.set_hidden(*c, plus_id, n == 0);
            }
            let here = hovered.is_some_and(|h| h.0 == *c);
            // (what is chosen while the view is outside the own land will be built somewhere on it)
            let part = (local && sector != 0).then_some(sector);
            self.show_costs(g, player, *c, *cost_ids, if here { cost } else { [0; 3] }, part);
        }
    }

    /// Display name of a building type (build-button tooltip, else the
    /// symbolic name).
    pub(super) fn building_name(&self, b: u16) -> String {
        let b = building::plain(b);
        if let Some(n) = self.building_names.get(&b) {
            return n.clone();
        }
        if let Some(name) = super::own_names::building(b) {
            return name;
        }
        let sym = wusel_formats::defines::name(wusel_formats::defines::BUILDING_TYPES, b as i32)
            .unwrap_or("?")
            .trim_start_matches("BUILDING_");
        let mut out = String::new();
        for (i, ch) in sym.chars().enumerate() {
            out.push(if i == 0 { ch } else { ch.to_ascii_lowercase() });
        }
        out
    }

    // ---- context panels ----

    /// Container for a building.
    pub(super) fn context_container(&self, g: &Game, tribe: u8, btype: u16, site: bool) -> usize {
        if site {
            return 14;
        }
        if btype == 24 {
            return 22; // barracks
        }
        if wusel_game::workshop::products(btype).len() > 0 {
            return 24; // vehicle hall, shipyard
        }
        if wusel_game::trade::is_trade_building(btype) {
            return 17; // market place, port
        }
        if wusel_game::dark::is_dark_temple(tribe, btype) {
            return 15;
        }
        let kind = g.building_info(tribe, btype).map_or(-1, |i| i.house_kind);
        match kind {
            house::STORAGE => 23,
            house::MILITARY | house::CASTLE => 16,
            house::SMALLTEMPLE => 20,
            house::GATHER | house::FARM => 18,
            // (the forester; the healer has it only as long as it is a building site)
            _ if btype != wusel_game::ids::building::HEALERHUT && works_around(g, tribe, btype) => 18,
            // (mines, too: their food lies above what comes out)
            house::MINE | house::WORKUP | house::PRODUCTION | house::WORKSHOP | house::ANIMALRANCH => 19,
            _ => 15,
        }
    }

    fn update_context(&mut self, g: &Game) {
        if self.context == super::Context::Units {
            self.update_units(g);
            return;
        }
        let super::Context::Building { id } = self.context else {
            return;
        };
        let Some(e) = g
            .entities
            .get(id)
            .filter(|e| e.alive && e.owner == self.player)
        else {
            self.close_context();
            return;
        };
        let Kind::Building(b) = &e.kind else {
            self.close_context();
            return;
        };
        let way = self.way_for_site(g, id);
        let site = b.site.as_ref();
        let c = match self.context_container(g, e.tribe, b.btype, site.is_some()) {
            c if c != 14 && self.dark && crate::ui::dark::makes(g, id) => 15,
            c => c,
        };
        let (tribe, btype) = (e.tribe, b.btype);
        let Some(cont) = self.container(c).cloned() else {
            return;
        };
        let info = g.building_info(e.tribe, b.btype);
        // next building of the same type
        let mut same: Vec<Id> = g
            .entities
            .iter()
            .filter(|x| x.alive && x.owner == self.player)
            .filter(|x| matches!(&x.kind, Kind::Building(o) if building::plain(o.btype) == building::plain(b.btype)))
            .map(|x| x.id)
            .collect();
        same.sort();
        let next = same
            .iter()
            .find(|&&x| x > id)
            .or(same.first())
            .copied()
            .filter(|&x| x != id);
        let sidebar = match way {
            Some(Way::Column(column)) => Some(column),
            _ => super::sites::column_of(c, b.btype),
        };
        self.snap.ctx = CtxInfo {
            id,
            btype: b.btype,
            container: c,
            working: b.working,
            next,
            sidebar,
            accept: b.accept,
            besieged: g.besieged(id),
            last_tower: g.last_towers(&[&[id][..], &self.others[..]].concat()),
        };
        if self.asks_about(id) {
            self.snap.ctx.container = super::crush::PAGE;
            return;
        }
        if !self.is_open(c) {
            self.close_slot(6);
            // (whoever sets a house up goes on with it when it is finished)
            let stays = |column| self.is_open(column) || column == super::sites::TRADE && self.is_open(super::sites::PARTNERS);
            if !sidebar.is_some_and(stays) {
                self.close_slot(3);
            }
            self.open_container(c);
            if let Some(column) = sidebar {
                self.offer_column(column);
                // (as in the original: what an empty storage takes is the first question)
                let empty = || b.piles.iter().all(|&p| g.entities.pile(p).is_none_or(|p| p.amount == 0));
                if c == 23 && empty() {
                    self.open_container(column);
                }
            }
        }
        let name = self.building_name(b.btype);
        let wa = works_around(g, e.tribe, b.btype) && super::hospital::has_button(c) || c == 22;
        // file y of the input/output separator (178×16 image)
        let sep = cont
            .controls
            .iter()
            .find(|k| k.kind == 6 && k.width == 178 && k.height == 16 && k.y > 200)
            .map(|k| k.y);
        let mut inputs: Vec<Control> = Vec::new();
        let mut outputs: Vec<Control> = Vec::new();
        for k in cont.controls.iter() {
            let n = self.tname(k.tooltip);
            if n == "GUI_CT_DSTROY_TT" {
                let why = self.snap.ctx.besieged.then(|| self.text_by_name("GUI_WARN_TOWER_NO_CRUSH"));
                let temple = btype == wusel_game::dark::bt::DARK_TEMPLE && g.dark_full(self.player);
                self.refuse(c, k.id, why.or_else(|| temple.then(|| tr!("ui-dark-temple-stays"))));
            } else if n == "GUI_CT_STPWRK_TT" {
                self.set_pressed(c, k.id, !b.working);
            } else if n == "GUI_CT_HIGHPRIORITY_TT" {
                self.set_pressed(c, k.id, b.priority);
            } else if n == "GUI_CT_WRKAR_TT" || n == "GUI_CTB_WORKAREA_TT" {
                let priests = way == Some(Way::Priests) || site.is_none() && sends_priests(g, tribe, btype);
                self.set_hidden(c, k.id, !wa && !priests);
                self.set_pressed(c, k.id, self.work_area == Some(id));
                if let Some(s) = self.ctl(c, k.id).filter(|_| [super::sites::PAGE, super::hospital::PAGE].contains(&c)) {
                    s.tip = priests.then(|| tr!("ui-priests-place"));
                }
            } else if n.contains("SDBAR")
                || n.contains("SBAR")
                || n == "GUI_CTB_SIDEBAR_TT"
                || n == "GUI_SV_SIDEBAR_TT"
            {
                self.set_hidden(c, k.id, sidebar.is_none());
                let open = sidebar.is_some_and(|s| self.is_open(s));
                self.set_pressed(c, k.id, open);
            } else if n == "GUI_CT_MINEPRODUCTIV_TT" || k.kind == 10 && k.id == MINES_BAR {
                let mine = info.as_ref().is_some_and(|i| i.house_kind == house::MINE);
                self.set_hidden(c, k.id, !mine);
                let len = b.history_len.min(15) as u32;
                let mask = if len == 0 { 0 } else { (1u32 << len) - 1 };
                let ok = (b.history as u32 & mask).count_ones();
                self.set_value(c, k.id, (ok * 100 / 15) as i32);
            } else if n == "GUI_CTB_SETTLERS_LEFT" {
                // (people come out of residences only)
                let home = info.as_ref().is_some_and(|i| i.house_kind == house::RESIDENCE);
                self.set_hidden(c, k.id, !home);
                if let Some(l) = labels_below(&cont, k).into_iter().next() {
                    self.set_hidden(c, l.id, !home);
                    self.set_text(c, l.id, b.to_release.to_string());
                }
            } else if (n == "GUI_CT_FULL_TT" || n == "GUI_CT_EMPTY_TT") && c != 16 {
                self.set_disabled(c, k.id, true);
            } else if k.kind == 4 && k.font == 4 && k.width >= 150 && k.y < 20 {
                // (so many of them are chosen together)
                let title = if self.houses > 1 { format!("{name} ×{}", self.houses) } else { name.clone() };
                self.set_text(c, k.id, title);
            } else if k.kind == 6 && k.width == 83 && k.height == 74 {
                // GUI house picture: military buildings by the local
                // player's tribe, others by the building's
                let t = if c == 16 { self.tribe } else { tribe };
                let col = match wusel_game::folk::kin(t) {
                    1 => 1,
                    2 => 2,
                    4 => 3,
                    3 if b.btype == 18 => 2,
                    _ => 0,
                };
                let img = tables::HOUSE_IMAGES
                    .iter()
                    .find(|(ty, _)| *ty == b.btype)
                    .or_else(|| tables::HOUSE_IMAGES.iter().find(|(ty, _)| *ty == 5))
                    .map(|(_, v)| if b.site.is_some() { v[col].1 } else { v[col].0 });
                let hurt = g.house_health(id).filter(|(now, all)| now < all && b.site.is_none() && crate::table::house_damage());
                if let Some((now, all)) = hurt {
                    let percent = now * 100 / all;
                    let (x, y) = (f32::from(cont.x) + f32::from(k.x), f32::from(cont.y) + f32::from(k.y));
                    // (within the picture: beside it there are numbers and buttons)
                    let place = [x + 1.0, y + 4.0, 6.0, f32::from(k.height) - 8.0];
                    self.extras.push(Extra { bar: Some(percent), tip: Some(tr!("ui-health", percent = percent)), ..Extra::label(place, "") });
                }
                if let Some(s) = self.ctl(c, k.id) {
                    s.shown = Some(Shown::House(b.btype));
                    match img {
                        Some(i) => {
                            s.image = Some((i, 0));
                            s.pic = None;
                        }
                        None => s.pic = Some(b.btype),
                    }
                }
            } else if k.kind == 6 && k.width == 20 && k.height == 45 {
                // the worker, once he has checked in
                let present = b.worker != 0
                    && !matches!(
                        b.role,
                        wusel_game::entity::RoleState::NeedWorker
                            | wusel_game::entity::RoleState::WorkerComing
                    );
                self.set_hidden(c, k.id, !present);
                let who = present.then(|| g.entities.settler(b.worker)).flatten().map(|s| Shown::Settler(s.stype));
                if let Some(s) = self.ctl(c, k.id) {
                    s.shown = who;
                }
            } else if k.kind == 10 && c == 14 {
                let v = b
                    .site
                    .as_ref()
                    .map_or(100, |s| (s.work_done * 100 / s.work_total.max(1)) as i32);
                self.set_value(c, k.id, v);
            } else if c == 16 && (k.kind == 10 || (k.kind == 0 && k.width == 30 && k.height == 47))
            {
                // soldier slots: filled by update_tower
            } else if k.kind == 10 {
                self.set_hidden(c, k.id, true);
            } else if icon32(k) && !n.starts_with("GUI_MANNA") {
                if sep.is_some_and(|y| k.y > y) || (sep.is_none() && k.y >= 240) {
                    outputs.push(k.clone());
                } else {
                    inputs.push(k.clone());
                }
            } else if n == "GUI_MANNA_AMOUNT_TT" {
                if let Some(l) = labels_below(&cont, k).into_iter().next() {
                    let mana = g
                        .players
                        .get(self.player as usize - 1)
                        .map_or(0, |p| p.mana);
                    self.set_text(c, l.id, mana.to_string());
                }
            }
        }
        if site.is_some() {
            self.show_site_buttons(way, self.context_container(g, tribe, btype, false));
            self.offer_level_only(g, id);
        }
        // small labels left of the picture: site progress
        let small: Vec<Control> = cont
            .controls
            .iter()
            .filter(|k| k.kind == 4 && k.x <= 24 && k.y > 40 && k.y < 75)
            .cloned()
            .collect();
        // finished buildings of this type ("%u") and construction sites
        // ("+N", hidden when 0) — the build menu's counters
        let (mut done, mut sites) = (0u32, 0u32);
        for x in g.entities.iter().filter(|x| x.alive && x.owner == self.player) {
            if let Kind::Building(o) = &x.kind {
                if building::plain(o.btype) == building::plain(btype) {
                    if o.site.is_some() {
                        sites += 1;
                    } else {
                        done += 1;
                    }
                }
            }
        }
        for k in &small {
            if k.font == 1 {
                self.set_text(c, k.id, done.to_string());
            } else {
                self.set_text(c, k.id, format!("+{sites}"));
                self.set_hidden(c, k.id, sites == 0);
            }
        }
        if c == 16 {
            // military buildings cannot be stopped
            self.set_hidden(16, 972, true);
            self.update_tower(g, id);
        }
        if c == 22 {
            // (the slot below is the gold's: nothing here comes out)
            inputs.append(&mut outputs);
        }
        inputs.sort_by_key(|k| (k.y, k.x));
        outputs.sort_by_key(|k| (k.y, k.x));
        // goods shown in the slots
        let mut ins: Vec<super::military::Good> = Vec::new();
        let mut outs: Vec<super::military::Good> = Vec::new();
        if let Some(site) = site {
            // top row: delivered (arrow into the house); bottom row: missing ("!"), as long as
            // something is, and red if there is not enough of it
            for (m, (missing, short)) in super::short::waits_for(g, id, site).into_iter().enumerate() {
                // (each good has its own place in both rows, also if there is nothing of another one)
                let good = if site.cost[m] > 0 { super::short::MATERIAL[m] } else { 0 };
                let pile = g.entities.pile(site.piles[m]);
                let here = pile.map_or(0, |p| p.amount);
                ins.push((good, here.to_string(), None, pile.map(OnTheWay::of).unwrap_or_default()));
                let (number, font) = super::short::on_site(missing, short);
                outs.push((if missing > 0 { good } else { 0 }, number, font, OnTheWay::default()));
            }
            // the bottom row is in reading order right to left in the file
            outputs.sort_by_key(|k| k.x);
            // (nothing is missing that nobody brings: the line with the "!" has nothing to say)
            let line = cont.controls.iter().find(|k| sep == Some(k.y) && k.kind == 6 && k.width == 178);
            if let Some(line) = line {
                self.set_hidden(c, line.id, super::reasons::names_the_way() && outs.iter().all(|o| o.0 == 0));
            }
        } else {
            // (the original also shows a smith's tools and weapons of which none is there)
            let made = b.piles.iter().filter(|&&p| g.entities.pile(p).is_some_and(|p| p.role == PileRole::Production));
            let only_there = made.count() > 1 && crate::options::on("workshop_reasons");
            for &pid in &b.piles {
                let Some(p) = g.entities.pile(pid) else {
                    continue;
                };
                if only_there && p.role == PileRole::Production && p.amount == 0 {
                    continue;
                }
                if p.good == 0 || (p.role == PileRole::Trade && p.amount == 0 && p.coming == 0) {
                    continue;
                }
                let entry = (p.good, p.amount.to_string(), None, OnTheWay::of(p));
                match p.role {
                    PileRole::Deliver => ins.push(entry),
                    PileRole::Production | PileRole::Trade => outs.push(entry),
                    _ => {}
                }
            }
            if c == 23 {
                // storage: all slots are trade piles
                ins.clear();
                outputs = {
                    let mut all = inputs.clone();
                    all.extend(outputs);
                    all.sort_by_key(|k| (k.y, k.x));
                    all
                };
                inputs.clear();
            }
        }
        if c == 22 {
            let slots: Vec<u16> = inputs.iter().map(|k| k.id).collect();
            ins = super::military::barracks_places(&slots, ins);
        }
        for (slots, goods) in [(inputs, ins), (outputs, outs)] {
            for (i, k) in slots.iter().enumerate() {
                let labels = labels_below(&cont, k);
                match goods.get(i).filter(|g| g.0 != 0) {
                    Some((good, txt, font, way)) => {
                        let img = self
                            .good_icon
                            .get(good)
                            .copied()
                            .or_else(|| self.good_button.get(good).map(|p| p.0))
                            .unwrap_or(k.image);
                        let tip = self.good_name(*good);
                        if let Some(s) = self.ctl(c, k.id) {
                            s.hidden = false;
                            s.image = Some((img, 0));
                            s.tip = Some(tip);
                        }
                        for l in &labels {
                            self.set_hidden(c, l.id, false);
                        }
                        if let Some(l) = labels.first() {
                            self.set_text(c, l.id, txt.clone());
                            if let Some(s) = self.ctl(c, l.id) {
                                s.font = *font;
                            }
                            self.show_on_the_way(&cont, l, txt, *way);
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
        }
        // panels with own parts (after the generic slots)
        if c == 24 {
            self.snap.workshop_current = g
                .workshop(id)
                .filter(|w| {
                    g.entities
                        .get(w.current)
                        .is_some_and(|x| x.alive && x.uid == w.current_uid)
                })
                .map(|w| w.current);
            self.update_workshop(g, id);
        }
        if c == 17 || way == Some(Way::Column(super::sites::TRADE)) {
            self.update_trade(g, id);
        }
        // (the temple of the campaigns; whoever plays the tribe has a page of his own)
        if c == 15 && wusel_game::dark::is_dark_temple(tribe, btype) && !g.dark_full(self.player) {
            self.update_dark_temple(g);
        }
        if g.dark_playable(self.player) {
            self.update_dark_house(g, id, c);
        } else {
            self.update_reason(g, id, c);
        }
    }

    pub(super) fn context_action(&mut self, c: usize, k: &Control) -> Option<UiEvent> {
        let ctx = self.snap.ctx.clone();
        if ctx.container != c || ctx.id == 0 {
            return None;
        }
        if c == 24 {
            if let Some(ev) = self.workshop_action(ctx.id, k) {
                return Some(ev);
            }
        }
        if ctx.sidebar == Some(super::sites::TRADE) {
            if let Some(ev) = self.trade_action(ctx.id, k) {
                return Some(ev);
            }
        }
        let n = self.tname(k.tooltip).to_string();
        if c == super::crush::PAGE {
            return self.answer_crush(n == "GUI_Q_YES_TT");
        } else if n == "GUI_CT_DSTROY_TT" {
            return Some(self.crush());
        } else if n == "GUI_CT_HIGHPRIORITY_TT" {
            self.commands.push(Command::SitePriority { id: ctx.id });
        } else if n == "GUI_CT_STPWRK_TT" {
            let on = !ctx.working;
            self.commands.push(Command::SetWorking { id: ctx.id, on });
            self.snap.ctx.working = on;
            self.set_pressed(c, k.id, !on);
        } else if c == 16
            && (n == "GUI_CT_FULL_TT"
                || n == "GUI_CT_EMPTY_TT"
                || self.snap.tower_slots.iter().any(|s| s.0 == k.id))
        {
            return self.tower_action(ctx.id, k);
        } else if n == "GUI_CT_NEXT_TT" {
            if let Some(next) = ctx.next {
                self.show_building(next);
            }
        } else if n == "GUI_CT_WRKAR_TT" || n == "GUI_CTB_WORKAREA_TT" {
            let on = self.work_area != Some(ctx.id);
            self.leave_modes();
            self.work_area = on.then_some(ctx.id);
        } else if let Some(side) = ctx.sidebar.filter(|_| k.kind == 3) {
            self.toggle_sidebar(side);
        } else {
            return None;
        }
        Some(UiEvent::Clicked)
    }

    // ---- storage bar (50): accepted goods ----

    fn fill_storage_bar(&mut self) {
        let Some(cont) = self.container(50).cloned() else {
            return;
        };
        let accept = self.snap.ctx.accept;
        let storage = self.sets(super::sites::GOODS);
        for k in cont.controls.iter().filter(|k| k.kind == 3) {
            if let Some(&g) = self.button_good.get(&k.image) {
                self.set_pressed(50, k.id, storage && accept & (1 << g) != 0);
                self.set_disabled(50, k.id, !storage);
            }
        }
    }

    // ---- settlers: specialists (30), basic occupations (32) ----

    /// The player's economy sector at the screen centre (0 = none) and its
    /// settlers by type and goods by id (`GetUserESInMiddleOfTheScreen`).
    fn centre_sector(&self, g: &Game, player: u8) -> (u32, HashMap<u16, u32>, [u32; 64]) {
        let tiling = g.tiling.as_ref();
        let eco_at = |p| tiling.map_or(0, |t| t.eco(&g.world, p));
        let sector = self
            .view_center
            .filter(|&p| g.world.inside(p) && g.world.owner[g.world.idx(p)] == player)
            .map_or(0, eco_at);
        let mut settlers: HashMap<u16, u32> = HashMap::new();
        let mut goods = [0u32; 64];
        if sector != 0 {
            for e in g.entities.iter() {
                if !e.alive || e.owner != player || eco_at(e.pos) != sector {
                    continue;
                }
                match &e.kind {
                    Kind::Settler(st) => *settlers.entry(st.stype).or_default() += 1,
                    Kind::Pile(p) => goods[p.good as usize % 64] += p.amount as u32,
                    _ => {}
                }
            }
        }
        (sector, settlers, goods)
    }

    /// The arrow for more of a trade says why nobody comes: some always stay carriers, and here
    /// there are no others.
    fn say_who_stays(&mut self, c: usize, button: u16, step: (i32, Option<i32>), nobody: bool) {
        let says = nobody && step.0 > 0 && step.1.is_none() && crate::options::on("explain_refusals");
        let why = says.then(|| tr!("ui-carriers-stay", n = u32::from(self.snap.min_carriers)));
        if let Some(s) = self.ctl(c, button) {
            s.tip = why;
        }
    }

    /// Specialists page (container 30), like the original's
    /// `UpdateGuiDlgSettlerProductionMenu`: counts realm-wide, wishes
    /// ("+N") and tool stock of the economy sector at the screen centre,
    /// free carriers = carriers above the minimum there.
    fn fill_specialists(&mut self, g: &Game, s: &Stats, player: u8) {
        let Some(cont) = self.container(30).cloned() else {
            return;
        };
        let (sector, settlers, goods) = self.centre_sector(g, player);
        let looks = sector != 0;
        let carriers = settlers.get(&settler::CARRIER).copied().unwrap_or(0);
        let free = if looks {
            carriers.saturating_sub(self.snap.min_carriers as u32)
        } else {
            0
        };
        self.snap.free = free;
        // the original always hides the extra tool icon and its count
        // under the bottom row (controls 1267/1281, the same in every DAT)
        self.set_hidden(30, 1267, true);
        self.set_hidden(30, 1281, true);
        let tribe = g.players.get(player.saturating_sub(1) as usize).map_or(0, |p| p.tribe);
        for k in cont.controls.iter() {
            let n = self.tname(k.tooltip);
            if n == "GUI_JOB_FREE_TT" {
                if let Some(l) = label_right(&cont, k) {
                    self.set_text(30, l.id, free.to_string());
                }
                continue;
            }
            if let Some(step) = Self::step_of(n) {
                self.set_disabled(30, k.id, !looks);
                self.say_who_stays(30, k.id, step, looks && free == 0);
                continue;
            }
            if !(k.kind == 3 || k.kind == 2) {
                continue;
            }
            let Some(&t) = self.tip_spec.get(&k.tooltip) else {
                continue;
            };
            let sel = if self.sel.spec == 0 {
                k.id == 1251
            } else {
                t == self.sel.spec
            };
            self.set_pressed(30, k.id, sel);
            let labels = labels_below(&cont, k);
            let want = if looks {
                self.snap.want.get(&t).copied().unwrap_or(0)
            } else {
                0
            };
            if let Some(l) = labels.first() {
                self.set_text(30, l.id, self.count(s, player, &[t]).to_string());
            }
            if let Some(l) = labels.get(1) {
                // ordered and not done yet: still wanted + on their way
                let on_way = if looks {
                    self.snap.converting.get(&t).copied().unwrap_or(0)
                } else {
                    0
                };
                self.set_text(30, l.id, format!("{:+}", want + on_way));
            }
            // the specialist's tool: the icon beside him, its stock below
            let tool = g.tool_of(tribe, t);
            if tool > 0 {
                let have = goods[tool as usize % 64];
                if let Some(icon) = cont.controls.iter().find(|i| {
                    i.kind == 6
                        && matches!(i.image, 437 | 441 | 443)
                        && (i.y as i32 - k.y as i32).abs() <= 4
                        && ((i.x as i32 + 16) - (k.x as i32 + 15)).abs() <= 40
                        && i.id != 1267
                }) {
                    let none = match icon.image {
                        443 => 502,
                        441 => 501,
                        _ => 500,
                    };
                    if let Some(c) = self.ctl(30, icon.id) {
                        c.image = (have == 0).then_some((none, 0));
                    }
                    if let Some(l) = labels_below(&cont, icon).into_iter().next() {
                        self.set_text(30, l.id, have.to_string());
                    }
                }
            }
        }
    }

    /// Carriers/diggers/builders page (container 32). Like the original
    /// (`FillFreeCarrier`) everything is about the player's economy sector
    /// at the screen centre: outside one the numbers are 0 (or hidden) and
    /// the +/− buttons are disabled.
    fn fill_basic(&mut self, g: &Game, player: u8) {
        let Some(cont) = self.container(32).cloned() else {
            return;
        };
        let tiling = g.tiling.as_ref();
        let eco_at = |p| tiling.map_or(0, |t| t.eco(&g.world, p));
        let sector = self
            .view_center
            .filter(|&p| g.world.inside(p) && g.world.owner[g.world.idx(p)] == player)
            .map_or(0, eco_at);
        let looks = sector != 0;
        let mut settlers: HashMap<u16, u32> = HashMap::new();
        let mut goods = [0u32; 64];
        if looks {
            for e in g.entities.iter() {
                if !e.alive || e.owner != player || eco_at(e.pos) != sector {
                    continue;
                }
                match &e.kind {
                    Kind::Settler(st) => *settlers.entry(st.stype).or_default() += 1,
                    Kind::Pile(p) => goods[p.good as usize % 64] += p.amount as u32,
                    _ => {}
                }
            }
        }
        let n_of = |t: u16| settlers.get(&t).copied().unwrap_or(0);
        let carriers = n_of(settler::CARRIER);
        let min = if looks { self.snap.min_carriers as u32 } else { 0 };
        self.snap.free = carriers.saturating_sub(min);
        for k in cont.controls.iter() {
            let n = self.tname(k.tooltip);
            // the original hides "Zero" when the page opens and never
            // shows it again
            if n == "GUI_JB_ZERO_TT" {
                self.set_hidden(32, k.id, true);
                continue;
            }
            if let Some(step) = Self::step_of(n) {
                self.set_disabled(32, k.id, !looks);
                self.say_who_stays(32, k.id, step, looks && self.snap.free == 0 && self.sel.basic != 0);
                continue;
            }
            // hammer/shovel: stock below, crossed-out icon when there is
            // none (gfx 502 / 500)
            if k.kind == 6 && matches!(k.image, 443 | 437) {
                let have = self
                    .static_good
                    .get(&k.image)
                    .map_or(0, |&gd| goods[gd as usize % 64]);
                let img = match (k.image, have > 0) {
                    (443, false) => 502,
                    (437, false) => 500,
                    (i, _) => i,
                };
                if let Some(c) = self.ctl(32, k.id) {
                    c.image = (img != k.image).then_some((img, 0));
                }
                if let Some(l) = labels_below(&cont, k).into_iter().next() {
                    self.set_text(32, l.id, have.to_string());
                }
                continue;
            }
            if n == "GUI_JOB_FREE_TT" {
                // carriers above the minimum
                if let Some(l) = label_right(&cont, k) {
                    let free = carriers.saturating_sub(min);
                    self.set_text(32, l.id, free.to_string());
                    self.set_hidden(32, l.id, free == 0);
                }
                continue;
            }
            let which = match n {
                "GUI_JB_CARR_TT" => 0,
                "GUI_JB_DIGGR_TT" => 1,
                "GUI_JB_BUILD_TT" => 2,
                _ => {
                    // the plain carrier picture: carriers on its right
                    if k.kind == 6 && k.tooltip == 0xFFFF && k.width == 30 && k.height == 47 {
                        if let Some(l) = label_right(&cont, k) {
                            self.set_text(32, l.id, carriers.to_string());
                            self.set_hidden(32, l.id, carriers == 0);
                        }
                    }
                    continue;
                }
            };
            self.set_pressed(32, k.id, which == self.sel.basic);
            if which == 0 {
                if let Some(l) = label_right(&cont, k) {
                    self.set_text(32, l.id, min.to_string());
                    self.set_hidden(32, l.id, min == 0);
                }
                continue;
            }
            let t = if which == 1 {
                settler::DIGGER
            } else {
                settler::BUILDER
            };
            let labels = labels_below(&cont, k);
            let want = if looks {
                self.snap.want.get(&t).copied().unwrap_or(0)
            } else {
                0
            };
            if let Some(l) = labels.first() {
                self.set_text(32, l.id, n_of(t).to_string());
            }
            if let Some(l) = labels.get(1) {
                // ordered and not done yet: still wanted + on their way
                let on_way = if looks {
                    self.snap.converting.get(&t).copied().unwrap_or(0)
                } else {
                    0
                };
                self.set_text(32, l.id, format!("{:+}", want + on_way));
            }
        }
    }

    /// +/- buttons of pages 30, 32 and the tool/weapon bars: (delta, absolute).
    pub(super) fn step_of(name: &str) -> Option<(i32, Option<i32>)> {
        let a = name.strip_suffix("_TT")?;
        let a = a.rsplit('_').next()?;
        Some(match a {
            "ZERO" => (0, Some(0)),
            "INFIN" => (0, Some(100)),
            "1MOR" | "1MORE" => (1, None),
            "5MOR" | "5MORE" => (5, None),
            "1LESS" => (-1, None),
            "5LESS" => (-5, None),
            _ => return None,
        })
    }

    pub(super) fn settlers_action(&mut self, c: usize, k: &Control) -> Option<UiEvent> {
        let n = self.tname(k.tooltip).to_string();
        if c == 30 {
            if let Some(&t) = self.tip_spec.get(&k.tooltip) {
                self.sel.spec = t;
                self.press_radio(30, k.id);
                return Some(UiEvent::Clicked);
            }
        }
        if c == 29 {
            // find settler: type buttons store a type, the three mode
            // buttons search
            if let Some(t) = self.sought(k.id) {
                self.sel.find = t;
                self.press_radio(29, k.id);
                return Some(UiEvent::Clicked);
            }
            let mode = match k.id {
                1245 => 0,
                1246 => 1,
                1247 => 2,
                _ => return Some(UiEvent::Clicked),
            };
            return Some(UiEvent::FindSettler(self.sel.find, mode));
        }
        if c == 32 {
            let which = match n.as_str() {
                "GUI_JB_CARR_TT" => Some(0),
                "GUI_JB_DIGGR_TT" => Some(1),
                "GUI_JB_BUILD_TT" => Some(2),
                _ => None,
            };
            if let Some(w) = which {
                self.sel.basic = w;
                self.press_radio(32, k.id);
                return Some(UiEvent::Clicked);
            }
        }
        let (delta, abs) = Self::step_of(&n)?;
        self.settlers_step(c, delta, abs)
    }

    /// More or fewer of the trade chosen on one of these pages.
    pub(super) fn settlers_step(&mut self, c: usize, delta: i32, abs: Option<i32>) -> Option<UiEvent> {
        let player = self.player;
        let stype = if c == 30 {
            if self.sel.spec == 0 {
                return Some(UiEvent::Clicked);
            }
            self.sel.spec
        } else {
            match self.sel.basic {
                0 => {
                    let cur = self.snap.min_carriers as i32;
                    let most = i32::from(self.snap.most_carriers);
                    let count = abs.map_or(cur + delta, |a| if a == 100 { most } else { a });
                    let count = count.clamp(5, most);
                    self.commands.push(Command::SetMinCarriers {
                        player,
                        count: count as u16,
                    });
                    self.snap.set(Pend::MinCarriers, count);
                    return Some(UiEvent::Clicked);
                }
                1 => settler::DIGGER,
                _ => settler::BUILDER,
            }
        };
        let want = self.snap.want.get(&stype).copied().unwrap_or(0) as i32;
        let delta = match abs {
            Some(0) => -want,
            Some(_) => 0,
            None => delta,
        };
        if delta != 0 {
            let step = delta as i16;
            self.commands.push(match self.view_center {
                Some(at) => Command::WantHere { player, stype, delta: step, at },
                None => Command::WantSpecialists { player, stype, delta: step },
            });
            self.snap.set(Pend::Want(stype), want + delta);
        }
        Some(UiEvent::Clicked)
    }

    // ---- production: transport priority (25) ----

    /// Slots in rank order: the file's images show the default order, so a
    /// slot's rank is the position of its (button-image) good in the
    /// tribe's default transport order (the tooltips of this page are wrong).
    fn priority_slots(&mut self, g: &Game) -> Vec<(u16, u8)> {
        if let Some(v) = &self.trp_slots {
            return v
                .iter()
                .zip(self.snap.trp_default.iter())
                .map(|(&a, &b)| (a, b))
                .collect();
        }
        let Some(cont) = self.container(25).cloned() else {
            return Vec::new();
        };
        let order = g
            .rules()
            .transport_order
            .get(self.tribe as usize)
            .cloned()
            .unwrap_or_default();
        let slots: Vec<&Control> = cont
            .controls
            .iter()
            .filter(|k| k.kind == 2 && k.width == 32 && k.height == 32)
            .collect();
        let mut ranked: Vec<(usize, u16, u8)> = Vec::new();
        let mut unknown: Vec<&Control> = Vec::new();
        for k in &slots {
            match self
                .button_good
                .get(&k.image)
                .and_then(|g| order.iter().position(|o| o == g).map(|r| (r, *g)))
            {
                Some((r, gd)) => ranked.push((r, k.id, gd)),
                None => unknown.push(k),
            }
        }
        // goods of the order without a known icon take the unknown slots
        let missing: Vec<(usize, u8)> = order
            .iter()
            .enumerate()
            .filter(|(_, gd)| !ranked.iter().any(|r| r.2 == **gd))
            .map(|(r, &gd)| (r, gd))
            .collect();
        for (k, (r, gd)) in unknown.iter().zip(missing) {
            self.good_button
                .entry(gd)
                .or_insert((k.image, k.pressed_image));
            self.button_good.entry(k.image).or_insert(gd);
            ranked.push((r, k.id, gd));
        }
        ranked.sort();
        self.trp_slots = Some(ranked.iter().map(|r| r.1).collect());
        self.snap.trp_default = ranked.iter().map(|r| r.2).collect();
        ranked.iter().map(|r| (r.1, r.2)).collect()
    }

    fn fill_priority(&mut self, g: &Game, transport: &[u8]) {
        let slots = self.priority_slots(g);
        // (its kin has more goods)
        let icons = self.container(25).into_iter().flat_map(|c| &c.controls).filter(|k| k.kind == 2 && k.width == 32 && k.height == 32);
        let left: Vec<u16> = icons.map(|k| k.id).filter(|id| slots.iter().all(|s| s.0 != *id)).collect();
        left.into_iter().for_each(|id| self.set_hidden(25, id, true));
        self.snap.trp_goods.clear();
        for (i, (id, _)) in slots.iter().enumerate() {
            match transport.get(i) {
                Some(&gd) => {
                    let pair = self.good_button.get(&gd).copied();
                    let tip = format!("{}. {}", i + 1, self.good_name(gd));
                    let sel = gd == self.sel.trp_good;
                    if let Some(s) = self.ctl(25, *id) {
                        s.hidden = false;
                        s.image = pair;
                        s.tip = Some(tip);
                        s.pressed = sel;
                    }
                    self.snap.trp_goods.push(gd);
                }
                None => {
                    self.set_hidden(25, *id, true);
                    self.snap.trp_goods.push(0);
                }
            }
        }
    }

    pub(super) fn priority_action(&mut self, k: &Control) -> Option<UiEvent> {
        let n = self.tname(k.tooltip);
        let to = match n {
            "GUI_TRP_HIPRI_TT" => Some(PriorityMove::Top),
            "GUI_TRP_INPRI_TT" => Some(PriorityMove::Up),
            "GUI_TRP_DEPRI_TT" => Some(PriorityMove::Down),
            "GUI_TRP_LOPRI_TT" => Some(PriorityMove::Bottom),
            _ => None,
        };
        if let Some(to) = to {
            if self.sel.trp_good != 0 {
                self.commands.push(Command::MoveTransportPriority {
                    player: self.player,
                    good: self.sel.trp_good,
                    to,
                });
            }
            return Some(UiEvent::Clicked);
        }
        let slots = self.trp_slots.clone()?;
        let i = slots.iter().position(|&s| s == k.id)?;
        self.sel.trp_good = self.snap.trp_goods.get(i).copied().unwrap_or(0);
        self.press_radio(25, k.id);
        Some(UiEvent::Clicked)
    }

    // ---- production: distribution (26) ----

    fn fill_distribution(&mut self, g: &Game, supply: &std::collections::BTreeMap<(u16, u8), u8>) {
        // only consumers this tribe can build and that take the good: the
        // Romans' ammunition needs no coal
        let takes = |b: u16, good: u8| {
            let info = g.building_info(self.tribe, b);
            info.is_some_and(|i| i.piles.iter().any(|p| p.kind == 1 && p.good == good as i32))
        };
        let supply: std::collections::BTreeMap<(u16, u8), u8> = supply
            .iter()
            .filter(|((b, good), _)| takes(*b, *good))
            .map(|(k, v)| (*k, *v))
            .collect();
        let supply = &supply;
        let Some(cont) = self.container(26).cloned() else {
            return;
        };
        let radios: Vec<(u16, u8)> = cont
            .controls
            .iter()
            .filter(|k| k.kind == 2 && k.width == 32)
            .filter_map(|k| self.button_good.get(&k.image).map(|&g| (k.id, g)))
            .filter(|(_, g)| supply.keys().any(|(_, sg)| sg == g))
            .collect();
        // goods without distribution for this tribe are disabled
        for k in cont
            .controls
            .iter()
            .filter(|k| k.kind == 2 && k.width == 32)
        {
            let has = radios.iter().any(|r| r.0 == k.id);
            self.set_disabled(26, k.id, !has);
        }
        if !radios.iter().any(|r| r.1 == self.sel.dist_good) {
            self.sel.dist_good = radios.first().map_or(0, |r| r.1);
        }
        for (id, g) in &radios {
            self.set_pressed(26, *id, *g == self.sel.dist_good);
        }
        let consumers: Vec<(u16, u8)> = supply
            .iter()
            .filter(|((_, g), _)| *g == self.sel.dist_good)
            .map(|(&(b, _), &w)| (b, w))
            .collect();
        let by_y = |kind: u8, w: u16| {
            let mut v: Vec<Control> = cont
                .controls
                .iter()
                .filter(|k| k.kind == kind && (w == 0 || k.width == w))
                .cloned()
                .collect();
            v.sort_by_key(|k| k.y);
            v
        };
        let pics = by_y(6, 64);
        let tracks = by_y(16, 0);
        let labels = by_y(4, 0);
        let knobs = by_y(8, 0);
        self.snap.dist_rows.clear();
        let dragging = matches!(self.held, Some(super::Held::Slider(26, _)));
        let rows: Vec<(u16, u8)> = tracks.iter().zip(&consumers).map(|(t, c)| (t.id, c.1)).collect();
        let coming = self.while_dragged(26, &rows);
        for i in 0..tracks.len().max(pics.len()) {
            let row = consumers.get(i).copied();
            let ids: Vec<u16> = [pics.get(i), tracks.get(i), labels.get(i), knobs.get(i)]
                .iter()
                .flatten()
                .map(|k| k.id)
                .collect();
            for id in ids {
                self.set_hidden(26, id, row.is_none());
            }
            let Some((b, w)) = row else { continue };
            // the building's house-button image, else its sprite
            let button = super::tables::HOUSE_BUTTONS
                .iter()
                .find(|(t, _)| *t == b)
                .map(|(_, v)| v[(wusel_game::folk::kin(self.tribe) as usize).min(4)])
                .filter(|&i| i > 0);
            if let Some(p) = pics.get(i) {
                if let Some(s) = self.ctl(26, p.id) {
                    s.shown = Some(Shown::House(b));
                    match button {
                        Some(img) => s.image = Some((img, 0)),
                        None => s.pic = Some(b),
                    }
                }
            }
            let name = self.building_name(b);
            if let Some(t) = tracks.get(i) {
                self.set_value(26, t.id, coming.as_ref().map_or(w, |new| new[i]).into());
                let shown = self.value(26, t.id);
                // the building's name; while a slider of the page is being
                // dragged every row shows its percentage instead (the
                // original's GetGoodSliderVals; release restores the names)
                if let Some(l) = labels.get(i) {
                    let text = if dragging { format!("{shown}%") } else { name };
                    self.set_text(26, l.id, text);
                }
                self.snap.dist_rows.push((t.id, b, w));
            }
        }
    }

    /// While one of these sliders (its id and what counts now) is dragged: what all of them will be when it is let go. The orders
    /// go out only then.
    fn while_dragged(&self, c: usize, rows: &[(u16, u8)]) -> Option<Vec<u8>> {
        let Some(super::Held::Slider(of, id)) = self.held else { return None };
        let i = rows.iter().position(|r| of == c && r.0 == id)?;
        let now: Vec<u8> = rows.iter().map(|r| r.1).collect();
        Some(spread(&now, i, self.value(c, id).clamp(0, 100) as u8))
    }

    // ---- production: tool bar (47) and weapon bar (46) ----

    /// How many are ordered: nothing if none are, as in the original; without end it is its
    /// letter, or the sign for it.
    pub(super) fn order_text(v: u8) -> String {
        match v {
            0 => String::new(),
            1..100 => v.to_string(),
            _ => if crate::options::on("workshop_reasons") { "\u{221e}" } else { "E" }.into(),
        }
    }

    fn fill_tools(&mut self) {
        let Some(cont) = self.container(47).cloned() else {
            return;
        };
        if self.sel.tool == 0 {
            // (the first one on the page is chosen: the hammer)
            let tools = cont.controls.iter().filter(|k| k.kind == 2 && self.tip_good.contains_key(&k.tooltip));
            self.sel.tool = tools.min_by_key(|k| (k.y, k.x)).map_or(0, |k| self.tip_good[&k.tooltip]);
        }
        for k in cont.controls.iter().filter(|k| k.kind == 2) {
            let Some(&g) = self.tip_good.get(&k.tooltip) else {
                continue;
            };
            self.set_pressed(47, k.id, g == self.sel.tool);
            if let Some(l) = label_beside(&cont, k) {
                let v = self.snap.tool_orders.get(g as usize).copied().unwrap_or(0);
                self.set_text(47, l.id, Self::order_text(v));
            }
        }
        let Some(line) = self.snap.tool_line.clone() else { return };
        // which one is next, in the corner of its picture
        let (x, y) = (f32::from(cont.x), f32::from(cont.y));
        for k in cont.controls.iter().filter(|k| k.kind == 2) {
            let place = self.tip_good.get(&k.tooltip).and_then(|g| line.iter().position(|l| l == g));
            if let Some(n) = place {
                let rect = [x + f32::from(k.x) + 1.0, y + f32::from(k.y) + 18.0, 14.0, 14.0];
                self.extras.push(Extra { font: 12, center: true, ..Extra::label(rect, format!("{}.", n + 1)) });
            }
        }
        let place = line.iter().position(|&g| g == self.sel.tool);
        if let Some(n) = place.filter(|_| line.len() > 1) {
            if n > 0 {
                self.extras.push(Extra::local([x + 8.0, y + 236.0, 58.0, 26.0], tr!("ui-tool-sooner"), Local::ToolSooner(true)));
            }
            if n + 1 < line.len() {
                self.extras.push(Extra::local([x + 68.0, y + 236.0, 58.0, 26.0], tr!("ui-tool-later"), Local::ToolSooner(false)));
            }
        }
    }

    pub(super) fn move_tool(&mut self, sooner: bool) {
        use wusel_game::game::{PriorityMove, move_priority};
        let (good, to) = (self.sel.tool, if sooner { PriorityMove::Up } else { PriorityMove::Down });
        self.commands.push(Command::MoveToolOrder { player: self.player, good, to });
        // (seen at once)
        if let Some(line) = &mut self.snap.tool_line {
            move_priority(line, good, to);
        }
    }

    fn fill_weapons(&mut self, pct: &[u8], auto: bool) {
        let Some(cont) = self.container(46).cloned() else {
            return;
        };
        let mut weapons: Vec<(Control, u8)> = cont
            .controls
            .iter()
            .filter(|k| k.kind == 2)
            .filter_map(|k| self.tip_good.get(&k.tooltip).map(|&g| (k.clone(), g)))
            .collect();
        weapons.sort_by_key(|w| w.0.y);
        if self.sel.weapon == 0 {
            self.sel.weapon = weapons.first().map_or(0, |w| w.1);
        }
        for (k, g) in &weapons {
            self.set_pressed(46, k.id, *g == self.sel.weapon);
            if let Some(l) = labels_below(&cont, k).first() {
                let v = self
                    .snap
                    .weapon_orders
                    .get(*g as usize)
                    .copied()
                    .unwrap_or(0);
                self.set_text(46, l.id, Self::order_text(v));
            }
        }
        if let Some(k) = self.by_tip(46, "GUI_CTW_AUTO_TT") {
            // normal image = tick (on), pressed image = cross (off)
            self.set_pressed(46, k.id, !auto);
        }
        let mut tracks: Vec<Control> = cont
            .controls
            .iter()
            .filter(|k| k.kind == 16)
            .cloned()
            .collect();
        tracks.sort_by_key(|k| k.y);
        let pct_labels: Vec<Control> = cont
            .controls
            .iter()
            .filter(|k| k.kind == 4 && k.font == 12)
            .cloned()
            .collect();
        self.snap.weapon_rows.clear();
        let mut percents = Vec::new();
        for t in &tracks {
            // the weapon whose icon row contains the track
            let w = weapons
                .iter()
                .find(|(k, _)| t.y >= k.y && t.y < k.y + 40)
                .map(|w| w.1);
            let label = pct_labels
                .iter()
                .find(|l| l.y < t.y && t.y - l.y <= 25)
                .map(|l| l.id);
            let knob = cont
                .controls
                .iter()
                .position(|k| k.id == t.id)
                .and_then(|i| cont.controls.get(i + 1))
                .map(|k| k.id);
            let hide = w.is_none();
            for id in [Some(t.id), label, knob].into_iter().flatten() {
                self.set_hidden(46, id, hide);
            }
            let Some(g) = w else { continue };
            let p = pct.get(g as usize).copied().unwrap_or(0);
            percents.push(label);
            self.snap.weapon_rows.push((t.id, g, p));
        }
        let rows: Vec<(u16, u8)> = self.snap.weapon_rows.iter().map(|r| (r.0, r.2)).collect();
        let now = self.while_dragged(46, &rows).unwrap_or_else(|| rows.iter().map(|r| r.1).collect());
        for (((id, _), percent), label) in rows.into_iter().zip(now).zip(percents) {
            self.set_value(46, id, percent.into());
            if let Some(l) = label {
                self.set_text(46, l, format!("{}%", self.value(46, id)));
            }
        }
    }

    pub(super) fn bar_action(&mut self, c: usize, k: &Control) -> Option<UiEvent> {
        let n = self.tname(k.tooltip).to_string();
        let player = self.player;
        if n == "GUI_CTW_AUTO_TT" {
            let on = self.pressed(46, k.id);
            self.commands.push(Command::SetAutoWeapons { player, on });
            self.set_pressed(46, k.id, !on);
            return Some(UiEvent::Clicked);
        }
        if k.kind == 2 {
            if let Some(&g) = self.tip_good.get(&k.tooltip) {
                if c == 47 {
                    self.sel.tool = g;
                } else {
                    self.sel.weapon = g;
                }
                self.press_radio(c, k.id);
                return Some(UiEvent::Clicked);
            }
        }
        let (delta, abs) = Self::step_of(&n)?;
        let (good, orders) = if c == 47 {
            (self.sel.tool, &self.snap.tool_orders)
        } else {
            (self.sel.weapon, &self.snap.weapon_orders)
        };
        if good == 0 {
            return None;
        }
        let cur = orders.get(good as usize).copied().unwrap_or(0) as i32;
        let count = match abs {
            Some(a) => a,
            None if cur >= 100 && delta > 0 => 100,
            None if cur >= 100 => (99 + delta).max(0),
            None => (cur + delta).clamp(0, 99),
        } as u8;
        let cmd = if c == 47 {
            Command::SetToolOrder {
                player,
                good,
                count,
            }
        } else {
            Command::SetWeaponOrder {
                player,
                good,
                count,
            }
        };
        self.commands.push(cmd);
        self.snap.set(
            if c == 47 {
                Pend::Tool(good)
            } else {
                Pend::Weapon(good)
            },
            count as i32,
        );
        Some(UiEvent::Clicked)
    }

    // ---- statistics (28, 75, 76) ----

    /// Control ids of a statistics page: chart, range radios, max / "0"
    /// labels, time labels right / middle / left, unit label, cursor
    /// forward / back, zoom in / out; and the player rows (name, toggle,
    /// value) of pages 28 and 75.
    fn stat_ids(c: usize) -> Option<(StatIds, Option<[u16; 3]>)> {
        Some(match c {
            28 => (
                StatIds {
                    range: [1564, 1565, 1566],
                    max: 1591,
                    zero: 1592,
                    times: [1593, 1594, 1595],
                    unit: 1596,
                    fwd: 1601,
                    back: 1602,
                    zoom_in: 1603,
                    zoom_out: 1604,
                    value: 0,
                    modes: &[1597, 1598, 1599, 1600],
                },
                Some([1575, 1567, 1583]),
            ),
            75 => (
                StatIds {
                    range: [1520, 1521, 1522],
                    max: 1547,
                    zero: 1548,
                    times: [1549, 1550, 1551],
                    unit: 1552,
                    fwd: 1553,
                    back: 1554,
                    zoom_in: 1559,
                    zoom_out: 1558,
                    value: 0,
                    modes: &[1555, 1556, 1557],
                },
                Some([1531, 1523, 1539]),
            ),
            76 => (
                StatIds {
                    range: [1472, 1473, 1474],
                    max: 1476,
                    zero: 1477,
                    times: [1478, 1479, 1480],
                    unit: 1481,
                    fwd: 1482,
                    back: 1483,
                    zoom_in: 1494,
                    zoom_out: 1495,
                    value: 1475,
                    modes: &[],
                },
                None,
            ),
            _ => return None,
        })
    }

    /// Display name of player `p` (1-based) for the statistics rows.
    pub(crate) fn player_name(&self, g: &Game, p: u8) -> String {
        let ai = g.ai.players.get(p as usize - 1).is_some_and(|a| a.level > 0);
        if ai {
            // as the map calls it, else from the game's list
            let i = usize::from(p) - 1;
            match g.script.setup.names.get(i).filter(|n| !n.is_empty()) {
                Some(n) => n.clone(),
                None => self.ai_name(i).unwrap_or_default(),
            }
        } else if p == self.player {
            tr!("sp-player")
        } else {
            format!("{} {p}", self.text_by_name("GUI_CAPTION_PLAYER_MAIN"))
        }
    }

    /// What the game's list calls the computer player in seat `i`.
    pub fn ai_name(&self, i: usize) -> Option<String> {
        self.ai_names.get(i).filter(|n| !n.is_empty()).map(|n| tr!("sp-ai-slot", name = n))
    }

    /// The goods of an economic contest: ours and the others' stock.
    fn fill_economy(&mut self, g: &Game) {
        let title = self.text_id(2042);
        self.set_text(77, 646, title);
        self.set_text(77, 670, "I".into());
        self.set_text(77, 671, "II".into());
        for (i, (good, a, b)) in (0u16..).zip(g.economy_race()) {
            // who has more is white, the other red
            for (id, n, more) in [(649 + i, a, a > b), (656 + i, b, b > a)] {
                if let Some(s) = self.ctl(77, id) {
                    s.text = Some(n.to_string());
                    s.font = Some(if more { 1 } else { 2 });
                }
            }
            let icon = self.good_icon.get(&good).copied().or_else(|| self.good_button.get(&good).map(|p| p.0));
            let name = self.good_name(good);
            if let Some(s) = self.ctl(77, 663 + i) {
                s.image = icon.map(|n| (n, 0));
                s.tip = Some(name);
            }
        }
    }

    /// Whether the statistics tell him about player `at` (from 0): people may have agreed that
    /// those of others stay hidden until the end.
    fn may_see(&self, g: &Game, at: usize) -> bool {
        self.watches || self.numbers_open || g.shows_statistics(self.player, at as u8 + 1)
    }

    /// The lines of the statistics. In our own interface the opponents can always be seen as a team.
    fn compared(&self, g: &Game) -> Vec<Compared> {
        // (a guest from another game has next to nothing in these numbers, so the sum would be the others')
        let is_out = |at: usize| g.defeated(at as u8 + 1) || g.is_guest(at as u8 + 1);
        let team = |at: usize| crate::flat::is_ours().then(|| g.alliance(at as u8 + 1));
        let known = |at: usize| self.may_see(g, at) || self.at_screen.contains(&(at as u8 + 1));
        compared(&self.seated, team, known, is_out)
    }

    /// Statistics pages 28/75/76: the history chart.
    fn fill_statistics(&mut self, c: usize, g: &Game, s: &Stats) {
        let Some((ids, rows)) = Self::stat_ids(c) else {
            return;
        };
        let mode = match c {
            28 => self.sel.war_mode,
            75 => self.sel.land_mode,
            _ => 0,
        };
        for (i, &m) in ids.modes.iter().enumerate() {
            self.set_pressed(c, m, i as u8 == mode);
        }
        let ours = crate::flat::is_ours();
        if !ours && self.sel.stat_range == WHOLE {
            // (the interface was changed in the match)
            self.sel.stat_range = 0;
        }
        for (i, &r) in ids.range.iter().enumerate() {
            let on = i as u8 == self.sel.stat_range;
            self.set_pressed(c, r, on);
            if let Some(k) = self.ctl(c, r) {
                k.tip = (ours && on).then(|| tr!("ui-statistics-whole"));
            }
        }
        if c == 76 {
            if self.sel.stat_good == 0 {
                self.sel.stat_good = wusel_game::ids::good::LOG;
            }
            let cont = self.container(76).cloned();
            for k in cont.iter().flat_map(|c| c.controls.iter()).filter(|k| k.kind == 2 && k.width == 32) {
                let g2 = self.tip_good.get(&k.tooltip).copied();
                self.set_pressed(76, k.id, g2 == Some(self.sel.stat_good));
            }
        }
        // listed players: 1..N, row = id − 1 (goods page: the local player)
        let first = rows.map_or(0, |rows| self.leaf(c, self.compared.len(), &rows));
        let players: Vec<Compared> = self.compared.iter().skip(first).take(8).cloned().collect();
        let listed = self.worn.listed(players.iter().map(|p| p.at as u8));
        let sees = |p: &Compared| p.team.is_some() || self.may_see(g, p.at);
        // (the row, and whose numbers are in it)
        let (in_rows, shown): (Vec<u16>, Vec<(Vec<usize>, [u8; 3])>) = if rows.is_some() {
            (0u16..)
                .zip(players.iter().zip(&listed))
                .filter(|(_, (p, _))| !self.sel.stat_hidden.contains(p.at) && sees(p))
                .map(|(row, (p, color))| (row, (p.players.clone(), tables::PLAYER_COLORS[*color])))
                .unzip()
        } else {
            let p = self.player.saturating_sub(1) as usize;
            (vec![0], vec![(vec![p], tables::PLAYER_COLORS[self.worn.drawn(p as u8)])])
        };
        if let Some([name0, toggle0, value0]) = rows {
            for i in 0..8u16 {
                let one = players.get(usize::from(i));
                for id in [name0 + i, toggle0 + i, value0 + i] {
                    self.set_hidden(c, id, one.is_none());
                }
                let Some(one) = one else { continue };
                let at = one.at;
                let name = match one.team {
                    Some(n) => tr!("lobby-team", team = u32::from(n)),
                    None => self.player_name(g, at as u8 + 1),
                };
                // (its number stands beside it)
                let (font, room) = self.container(c).and_then(|k| k.controls.iter().find(|k| k.id == name0 + i)).map_or((7, 120.0), |k| (k.font, f32::from(k.width)));
                let name = self.shortened(&name, font as u8, room);
                self.set_text(c, name0 + i, name);
                // toggle images by the player's colour
                let imgs = [(153, 154), (151, 152), (149, 150), (147, 148), (145, 146), (143, 144), (141, 142), (136, 140)];
                if let Some(k) = self.ctl(c, toggle0 + i) {
                    k.image = Some(imgs[listed.get(usize::from(i)).copied().unwrap_or(0)]);
                }
                // (who is in that team; also taken away again when the interface changes in the match)
                let names = || one.players.iter().map(|p| self.player_name(g, *p as u8 + 1)).collect::<Vec<_>>().join(", ");
                let tip = one.team.map(|_| names());
                if let Some(k) = self.ctl(c, toggle0 + i) {
                    k.tip = tip;
                }
                let seen = one.team.is_some() || self.may_see(g, at);
                self.set_pressed(c, toggle0 + i, seen && !self.sel.stat_hidden.contains(at));
                if !seen {
                    self.set_text(c, value0 + i, "?".into());
                }
            }
        }
        // labels
        let unit = match (c, mode) {
            (28, _) | (75, 0) => "%",
            _ => " ",
        };
        self.set_text(c, ids.unit, unit.into());
        let (left, mid) = match self.sel.stat_range {
            0 => (self.text_id(925), " ".to_string()),
            1 => (self.text_id(927), self.text_id(928)),
            WHOLE => self.whole_span(),
            _ => (self.text_id(926), self.text_id(929)),
        };
        self.set_text(c, ids.times[2], left);
        self.set_text(c, ids.times[1], mid);
        self.set_text(c, ids.times[0], "0".into());
        // chart
        let cursor = usize::from(self.sel.stat_back);
        let mine = s.goods.get(usize::from(self.player.saturating_sub(1))).map_or(&[][..], |all| all);
        let own = c == wares::HISTORY && self.fill_ware(g, mine);
        if own {
            // (it says all numbers itself)
            self.set_text(c, ids.value, String::new());
        } else if let Some((graph, at, biggest)) = self.graph(c, mode, &shown, self.sel.stat_max, cursor) {
            if self.sel.stat_rescale {
                self.sel.stat_rescale = false;
                self.sel.stat_max = (biggest as f32).max(10.0);
            }
            match rows {
                Some([_, _, value0]) => {
                    for (row, v) in in_rows.iter().zip(&at) {
                        self.set_text(c, value0 + row, v.to_string());
                    }
                }
                None => {
                    if let Some(v) = at.first() {
                        self.set_text(c, ids.value, v.to_string());
                    }
                }
            }
            let chart = self
                .container(c)
                .and_then(|k| k.controls.iter().find(|k| k.kind == 9).map(|k| k.id));
            if let Some(st) = chart.and_then(|id| self.ctl(c, id)) {
                st.graph = Some(graph);
                st.chart = None;
            }
        }
        self.set_text(c, ids.max, (self.sel.stat_max as i32).to_string());
        self.set_text(c, ids.zero, "0".into());
        if crate::options::may_compare() && let Some(page) = self.container(c) {
            // (the page is full: above it, beside the panel)
            let rect = [f32::from(page.x) + f32::from(page.width) - WIDE - 6.0, f32::from(page.y) - 30.0, WIDE, 26.0];
            self.extras.push(Extra::local(rect, tr!("ui-standing"), Local::Standing));
        }
    }

    /// Reset a statistics page when it opens.
    pub(super) fn open_statistics(&mut self, c: usize) {
        self.sel.stat_max = 100.0;
        self.sel.stat_range = if crate::flat::is_ours() { WHOLE } else { 0 };
        self.sel.stat_back = 0;
        self.sel.stat_hidden = Default::default();
        self.first_leaf();
        let own = usize::from(self.player.saturating_sub(1));
        if let Some(row) = self.compared.iter().position(|l| l.players.contains(&own)) {
            self.sel.leaf = row / 8;
        }
        match c {
            28 => self.sel.war_mode = 0,
            75 => self.sel.land_mode = 0,
            _ => self.sel.stat_good = wusel_game::ids::good::LOG,
        }
        self.sel.stat_rescale = c != 76 || crate::flat::is_ours();
    }

    /// What stands below the chart of the whole match: how long it is, and below the line in the middle half of that.
    fn whole_span(&self) -> (String, String) {
        let n = self.history.minutes();
        // ("15 min." as the game has it in its language)
        let left = self.text_id(925).replace("15", &n.to_string());
        let half = if n > 0 && (n % 2 == 0 || n > 20) { (n / 2).to_string() } else { " ".into() };
        (left, half)
    }

    /// The first controls of the columns with players on a statistics page: names, switches, numbers.
    pub(super) fn stat_rows(c: usize) -> Option<[u16; 3]> {
        Self::stat_ids(c)?.1
    }

    /// The curves of the chart a little higher or lower.
    pub(super) fn zoom_statistics(&mut self, higher: bool) {
        let m = &mut self.sel.stat_max;
        *m = if higher { (*m - *m / 10.0).max(10.0) } else { (*m + *m / 10.0).min(9999.0) };
    }

    pub(super) fn statistics_action(&mut self, c: usize, k: &Control) -> Option<UiEvent> {
        let (ids, rows) = Self::stat_ids(c)?;
        if let Some(i) = ids.range.iter().position(|&r| r == k.id) {
            let (ours, i) = (crate::flat::is_ours(), i as u8);
            // (the one that is chosen once more: the whole match again)
            self.sel.stat_range = if ours && self.sel.stat_range == i { WHOLE } else { i };
            self.sel.stat_back = 0;
            self.sel.stat_rescale |= ours;
            return Some(UiEvent::Clicked);
        }
        if let Some(i) = ids.modes.iter().position(|&m| m == k.id) {
            if c == 28 {
                self.sel.war_mode = i as u8;
            } else {
                self.sel.land_mode = i as u8;
            }
            self.sel.stat_rescale = true;
            return Some(UiEvent::Clicked);
        }
        match k.id {
            id if id == ids.zoom_in => self.zoom_statistics(true),
            id if id == ids.zoom_out => self.zoom_statistics(false),
            id if id == ids.fwd => self.sel.stat_back = self.sel.stat_back.saturating_sub(1),
            id if id == ids.back => {
                let most = self.history.points(self.sel.stat_range).len().saturating_sub(1);
                self.sel.stat_back = (self.sel.stat_back + 1).min(most as u8);
            }
            _ => {
                if c == 76 && k.kind == 2 {
                    if let Some(&g) = self.tip_good.get(&k.tooltip) {
                        self.sel.stat_good = g;
                        self.sel.stat_rescale = g != wusel_game::ids::good::LOG || crate::options::on("ware_pages");
                    }
                } else if let Some([_, toggle0, _]) = rows {
                    if (toggle0..toggle0 + 8).contains(&k.id) {
                        let row = self.sel.leaf * 8 + usize::from(k.id - toggle0);
                        if let Some(one) = self.compared.get(row) {
                            self.sel.stat_hidden.toggle(one.at);
                        }
                        self.sel.stat_rescale = true;
                    }
                }
            }
        }
        Some(UiEvent::Clicked)
    }

    // ---- options (36–39) ----

    fn fill_options(&mut self, c: usize) {
        let Some(cont) = self.container(c).cloned() else {
            return;
        };
        // captions right of toggles / radios
        for k in cont
            .controls
            .iter()
            .filter(|k| matches!(k.kind, 1..=3) && k.tooltip != 0xFFFF)
        {
            let n = self.tname(k.tooltip).to_string();
            let caption = tables::OPTION_CAPTIONS
                .iter()
                .find(|(t, _)| *t == n)
                .map(|(_, cap)| self.text_by_name(cap))
                .unwrap_or_else(|| self.text_id(k.tooltip));
            if let Some(l) = label_right(&cont, k) {
                if self
                    .ctl_ref(c, l.id)
                    .and_then(|s| s.text.as_ref())
                    .is_none()
                {
                    self.set_text(c, l.id, caption);
                }
            }
        }
        match c {
            36 => {
                let (x, y) = (f32::from(cont.x) + LEFT, f32::from(cont.y));
                if crate::options::may_change_pictures() {
                    // What the page was made for (size of the screen, two
                    // engines, filtering) there is nothing to choose of: what
                    // there is instead.
                    for k in &cont.controls {
                        self.set_hidden(36, k.id, true);
                    }
                    let mut top = y + 32.0;
                    // (3D has no switch of its own here, and on a phone no key)
                    if crate::options::may_switch_four() && crate::home::into_3d::is_possible(&[wusel_match::GameId::S4]) {
                        self.way_to_all(36, 32.0, tr!("ui-other-pictures"), Local::SwitchLook, 11);
                        self.extras.push(Extra { look: Look::Line, ..Extra::label([x, top + 32.0, WIDE, 4.0], "") });
                        top += 44.0;
                    }
                    for (key, act) in [("hd_graphics", Local::Fine), ("sharpen", Local::Sharper)] {
                        let Some(o) = crate::options::find(key).filter(|o| crate::options::offered(o)) else { continue };
                        // (there are two steps of it, and only in HD)
                        let step = crate::options::graphics().filter(|_| crate::hd::on());
                        let v = match (act, step) {
                            (Local::Sharper, None) => continue,
                            (Local::Sharper, Some(step)) => step.sharpen(),
                            _ => crate::options::value(key),
                        };
                        let name = tr!(&o.name_key());
                        let rect = [x, top, WIDE, 26.0];
                        self.extras.push(match act {
                            Local::Fine => Extra { look: Look::Switch, font: 7, on: v != 0, ..Extra::local(rect, name, act) },
                            _ => Extra::local(rect, format!("{name}: {}", crate::options::label(o, v)), act),
                        });
                        top += 30.0;
                    }
                } else {
                    self.fill_original_graphics();
                }
            }
            37 => {
                let a = self.audio_cur;
                let mut tracks: Vec<Control> = cont
                    .controls
                    .iter()
                    .filter(|k| k.kind == 16)
                    .cloned()
                    .collect();
                tracks.sort_by_key(|k| k.y);
                for (i, t) in tracks.iter().enumerate() {
                    match i {
                        0 => self.set_value(37, t.id, a.fx as i32),
                        1 => self.set_value(37, t.id, a.music as i32),
                        _ => self.set_disabled(37, t.id, true),
                    }
                }
                // captions: Sound FX, Music
                for (id, text) in [(1220, 921), (1221, 920)] {
                    let t = self.text_id(text);
                    self.set_text(37, id, t);
                }
                for (name, on) in [
                    ("GUI_SND_SNDONF_TT", a.fx > 0),
                    ("GUI_SND_MUSONF_TT", a.music > 0),
                ] {
                    if let Some(k) = self.by_tip(37, name) {
                        self.set_pressed(37, k.id, on);
                    }
                }
                self.tidy_sound_page();
            }
            38 => {
                // (with fewer pages these are elsewhere: `modern.rs`)
                if !self.is_modern() {
                    self.tidy_game_page();
                    self.ways(38, 92.0);
                }
                let level = self.level_words();
                for (id, text) in [(1141, self.text_id(888)), (1142, level.clone().unwrap_or_default()), (1147, self.text_id(894))] {
                    self.set_text(38, id, text);
                }
                for id in [1141, 1142] {
                    self.set_hidden(38, id, level.is_none() || !self.is_modern());
                }
                // border scrolling: checkbox + speed slider (track, knob)
                let st = crate::settings::get();
                let check = self.by_tip(38, "GUI_SCROLLING_TT").filter(|k| k.kind == 1);
                if let Some(k) = check {
                    self.set_pressed(38, k.id, st.border_scroll);
                }
                let track = self.container(38).and_then(|c| c.controls.iter().find(|k| k.kind == 16).map(|k| k.id));
                if let Some(t) = track {
                    self.set_value(38, t, st.scroll_speed as i32);
                    self.set_disabled(38, t, !st.border_scroll);
                    let knob = self.container(38).and_then(|c| c.controls.iter().find(|k| k.kind == 7).map(|k| k.id));
                    if let Some(knob) = knob {
                        self.set_disabled(38, knob, !st.border_scroll);
                    }
                }
            }
            39 => self.fill_message_page(),
            _ => {}
        }
    }

    pub(super) fn options_action(&mut self, c: usize, k: &Control) -> Option<UiEvent> {
        let n = self.tname(k.tooltip).to_string();
        let mut a = self.audio_cur;
        match n.as_str() {
            "GUI_SND_SNDONF_TT" => {
                if a.fx > 0 {
                    self.audio_saved.0 = a.fx;
                    a.fx = 0;
                } else {
                    a.fx = self.audio_saved.0.max(10);
                }
            }
            "GUI_SND_MUSONF_TT" => {
                if a.music > 0 {
                    self.audio_saved.1 = a.music;
                    a.music = 0;
                } else {
                    a.music = self.audio_saved.1.max(10);
                }
            }
            _ if c == 39 => return self.message_page_action(k.id),
            "GUI_SCROLLING_TT" if k.kind == 1 => {
                crate::settings::update(|s| s.border_scroll = !s.border_scroll);
                return Some(UiEvent::Clicked);
            }
            _ => {
                if k.kind == 2 {
                    self.press_radio(c, k.id);
                } else if k.kind == 1 || k.kind == 3 {
                    let p = self.pressed(c, k.id);
                    self.set_pressed(c, k.id, !p);
                }
                return Some(UiEvent::Clicked);
            }
        }
        self.audio_cur = a;
        self.audio = Some(a);
        Some(UiEvent::Clicked)
    }

    // ---- sliders ----

    pub(super) fn slider_released(&mut self, c: usize, id: u16, v: i32) {
        let player = self.player;
        match c {
            26 => {
                let rows = self.snap.dist_rows.clone();
                let Some(i) = rows.iter().position(|r| r.0 == id) else {
                    return;
                };
                let vals: Vec<u8> = rows.iter().map(|r| r.2).collect();
                let new = spread(&vals, i, v as u8);
                for (r, w) in rows.iter().zip(new) {
                    if w != r.2 {
                        self.commands.push(Command::SetSupplyWeight {
                            player,
                            btype: r.1,
                            good: self.sel.dist_good,
                            weight: w,
                        });
                    }
                }
            }
            46 => {
                let rows = self.snap.weapon_rows.clone();
                let Some(i) = rows.iter().position(|r| r.0 == id) else {
                    return;
                };
                let vals: Vec<u8> = rows.iter().map(|r| r.2).collect();
                let new = spread(&vals, i, v as u8);
                for (r, p) in rows.iter().zip(new) {
                    if p != r.2 {
                        self.commands.push(Command::SetWeaponPercent {
                            player,
                            good: r.1,
                            percent: p,
                        });
                    }
                }
            }
            37 => {
                let Some(cont) = self.container(37) else {
                    return;
                };
                let mut tracks: Vec<&Control> =
                    cont.controls.iter().filter(|k| k.kind == 16).collect();
                tracks.sort_by_key(|k| k.y);
                let i = tracks.iter().position(|k| k.id == id);
                let mut a = self.audio_cur;
                match i {
                    Some(0) => a.fx = v as u8,
                    Some(1) => a.music = v as u8,
                    _ => return,
                }
                self.audio_cur = a;
                self.audio = Some(a);
            }
            0 if id == super::ZOOM_TRACK => self.zoom_wish = Some(v),
            38 => crate::settings::update(|s| s.scroll_speed = v.clamp(0, 100) as u8),
            _ => {}
        }
    }

    // ---- dispatch ----

    /// What a control does when activated.
    pub(super) fn action(&mut self, c: usize, k: &Control) -> Option<UiEvent> {
        if self.leaf_action(k.id) || self.task_action(k.id) {
            return Some(UiEvent::Clicked);
        }
        self.wake(c, k);
        let name = self.tname(k.tooltip).to_string();
        if k.id == MARKET_TARGET {
            self.script.news.push(News::Button(k.id));
        }
        if c == 0 {
            if let Some(bit) = minimap_bit(k.id) {
                self.minimap_mask ^= bit;
                if crate::options::on("map_marks") {
                    let marks = self.minimap_mask;
                    crate::settings::update(|s| s.map_marks = Some(marks));
                }
                return Some(UiEvent::Clicked);
            }
            if let Some(event) = self.match_button(&name) {
                return Some(event);
            }
            if let Some(&tab) = tables::MAIN_TABS.iter().find(|t| t.0 == name) {
                if tab.1 == tables::STATISTICS && self.has_only_large_statistics() {
                    self.standing = true;
                    return Some(UiEvent::Clicked);
                }
                self.hand_turns();
                self.context = super::Context::None;
                self.work_area = None;
                self.unchoose();
                self.show_main_tab(tab);
                return Some(UiEvent::PlaceBuilding(None));
            }
            return None;
        }
        if c == tables::WINDOW {
            if let Some(&(_, zoom)) = tables::WINDOW_ZOOMS.iter().find(|z| z.0 == k.id) {
                self.window.zoom = zoom;
            } else if k.id == tables::CROSSHAIR {
                self.cancel_selection();
                self.leave_modes();
                self.window.choosing = true;
                return Some(UiEvent::PlaceBuilding(None));
            }
            return Some(UiEvent::Clicked);
        }
        if self.settings_tab(k.id) {
            return Some(UiEvent::Clicked);
        }
        if let Some(&(_, page)) = tables::SUB_TABS.iter().find(|t| t.0 == name) {
            // an economic contest shows its goods there
            let page = if page == 35 && self.economy { 77 } else { page };
            let page = if matches!(page, 33 | 34) && super::match_page::on() { super::match_page::PAGE } else { page };
            self.press_radio(c, k.id);
            self.hand_turns();
            self.open_page(page);
            if (9..=13).contains(&page) {
                self.unchoose();
                return Some(UiEvent::PlaceBuilding(None));
            }
            return Some(UiEvent::Clicked);
        }
        if name == "GUI_BB_EYECATCHERGENERAL_TT" {
            // opens and closes the bar with the ornamental buildings
            let open = self.is_open(tables::ORNAMENTS);
            self.cancel_selection();
            self.shut.retain(|&s| s != tables::ORNAMENTS);
            if open {
                self.close_slot(3);
                self.shut.push(tables::ORNAMENTS);
            } else {
                self.press_radio(c, k.id);
                self.open_container(tables::ORNAMENTS);
            }
            return Some(UiEvent::PlaceBuilding(None));
        }
        if let Some(&b) = self.build_buttons.get(&k.id) {
            if c != tables::ORNAMENTS && self.is_open(tables::ORNAMENTS) && !self.keeps_ornaments() {
                self.close_slot(3);
            }
            // (only one of the two shows something chosen)
            self.release_buttons(if c == tables::ORNAMENTS { tables::TOWN } else { tables::ORNAMENTS });
            if self.pressed(c, k.id) {
                self.set_pressed(c, k.id, false);
                self.selected_building = None;
            } else {
                self.leave_modes();
                self.press_radio(c, k.id);
                self.selected_building = Some(b);
            }
            return Some(UiEvent::PlaceBuilding(self.selected_building));
        }
        let ev = match c {
            14..=24 | super::crush::PAGE => self.context_action(c, k),
            25 => self.priority_action(k),
            45 => self.units_action(k),
            40..=42 => self.vehicles_action(k),
            44 => self.specialists_action(k),
            51 => self.vehicle_bar_action(k),
            53 => self.trade_bar_action(k),
            55 => self.group_action(k),
            56 => self.magic_action(k),
            48 => self.recruit_action(k),
            29 | 30 | 32 => self.settlers_action(c, k),
            46 | 47 => self.bar_action(c, k),
            50 => {
                let g = *self.button_good.get(&k.image)?;
                let id = self.snap.ctx.id;
                let on = self.snap.ctx.accept & (1 << g) == 0;
                self.commands
                    .push(Command::SetStorageAccept { id, good: g, on });
                if on {
                    self.snap.ctx.accept |= 1 << g;
                } else {
                    self.snap.ctx.accept &= !(1 << g);
                }
                Some(UiEvent::Clicked)
            }
            26 if k.kind == 2 => {
                let g = *self.button_good.get(&k.image)?;
                self.sel.dist_good = g;
                Some(UiEvent::Clicked)
            }
            28 | 75 | 76 => self.statistics_action(c, k),
            36..=39 => self.options_action(c, k),
            super::settings_pages::OWN => self.own_page_action(k.id),
            34 if self.asked.is_some() => self.answer(name == "GUI_Q_YES_TT"),
            34 => match name.as_str() {
                "GUI_Q_YES_TT" => Some(UiEvent::QuitToMenu),
                "GUI_Q_NO_TT" => self.stay(),
                _ => None,
            },
            33 => self.saves_action(k),
            _ => None,
        };
        if ev.is_some() {
            return ev;
        }
        if self.tname(k.tooltip).ends_with("LOCGLO_TT") {
            self.sel.local = !self.sel.local;
            return Some(UiEvent::Clicked);
        }
        // generic toggles / radios
        match k.kind {
            1 | 3 => {
                let p = self.pressed(c, k.id);
                self.set_pressed(c, k.id, !p);
                Some(UiEvent::Clicked)
            }
            2 => {
                self.press_radio(c, k.id);
                Some(UiEvent::Clicked)
            }
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Compared, compared, free_now, spare, spread};

    /// Six players, three against three, in our own interface: what can be seen of the others, and that it never
    /// tells of one alone.
    #[test]
    fn opponents_as_a_team() {
        let all: Vec<usize> = (0..6).collect();
        let team = |at: usize| Some((at % 2) as u8 + 1);
        let one = |at: usize| Compared { at, team: None, players: vec![at] };
        let whole = Compared { at: 1, team: Some(2), players: vec![1, 3, 5] };
        let ours = |at: usize| at % 2 == 0;
        assert_eq!(compared(&all, team, ours, |_| false), [one(0), whole.clone(), one(2), one(4)]);
        // without our interface, and where the numbers may be seen, everybody has a line
        let each: Vec<Compared> = all.iter().map(|at| one(*at)).collect();
        assert_eq!(compared(&all, |_| None, ours, |_| false), each);
        assert_eq!(compared(&all, team, |_| true, |_| false), each);
        // whoever knows one of them could take it from the sum
        assert_eq!(compared(&all, team, |at| at == 0, |_| false), [one(0), whole.clone(), one(2), one(4)]);
        assert_eq!(compared(&all, team, |at| at < 2, |_| false), each);
        // one is out of it, then two
        assert_eq!(compared(&all, team, ours, |at| at == 1).len(), 4);
        assert_eq!(compared(&all, team, ours, |at| at == 1 || at == 5), each);
        // a team of one is that player, and so is everybody who plays alone
        assert_eq!(compared(&[0, 1, 2], team, ours, |_| false), [one(0), one(1), one(2)]);
        assert_eq!(compared(&all, |at| Some(at as u8), |at| at == 0, |_| false), each);
    }

    /// Carriers, and what the original showed for them in the first minutes of a match; while
    /// it showed them, some carried building material and up to ten went for their tools.
    #[test]
    fn carriers_that_may_learn_a_trade() {
        for (carriers, shown) in [(100, 95), (99, 94), (90, 85), (88, 83), (87, 82), (86, 81)] {
            assert_eq!(spare(&[(1, [carriers, 20])].into(), 5), shown);
        }
        // each sector keeps its own, and nobody is taken from outside
        let sectors = [(1, [20, 12]), (2, [3, 3]), (0, [9, 9])].into();
        assert_eq!((spare(&sectors, 5), spare(&sectors, 25)), (15, 0));
        // at once only those without work, and never the reserve: 8 are at work, or 10 or 25 have to stay
        assert_eq!([5, 8, 10, 25].map(|least| free_now(&sectors, least)), [12, 12, 10, 0]);
    }

    #[test]
    fn spread_keeps_sum() {
        let v = spread(&[40, 30, 15, 15], 0, 70);
        assert_eq!(v.iter().map(|&x| x as u32).sum::<u32>(), 100);
        assert_eq!(v[0], 70);
        let v = spread(&[100, 0], 0, 50);
        assert_eq!(v, vec![50, 50]);
    }
}

/// What the small map shows when a match begins: buildings, soldiers and settlers as in the
/// original, or what the player had last, at first the soldiers.
pub(super) fn first_marks() -> u8 {
    match crate::options::on("map_marks") {
        true => crate::settings::now().map_marks.unwrap_or(2),
        false => 7,
    }
}

/// Minimap filter button (container 0) → mask bit.
fn minimap_bit(id: u16) -> Option<u8> {
    match id {
        614 => Some(1),
        616 => Some(2),
        615 => Some(4),
        617 => Some(8),
        _ => None,
    }
}
