// SPDX-License-Identifier: GPL-3.0-or-later

//! What the windows show that only Widelands has: pages of lines, each with a picture, a number with buttons for more and
//! less, and other buttons ([`wusel_ui_s2::game::Page`]).

use super::answers::Answers;
use super::names::{self, Word};
use super::{kept, orders, point, pt, questions, topic};
use wusel_formats_s2::content::io;
use wusel_formats_wl::model::{BuildingId, BuildingKind, HelpTexts, Item, WareId, Wares, WorkerId};
use wusel_formats_wl::program::SiteAction;
use wusel_s2::geometry::{Dir, Pt};
use wusel_ui_s2::game::{Action, Building, Extra, Good, Job, Kept, Line, Page, Point, Press, Tone};
use wusel_ui_s2::item::Act;
use wusel_ui_s2::look::Pic;
use wusel_ui_s2::window::Window;
use wusel_wl::building::Use;
use wusel_wl::economy::{NEVER_ENOUGH, Priority};
use wusel_wl::ship::{Goal, Phase};
use wusel_wl::soldier::Preference;
use wusel_wl::state::{Class, number};
use wusel_wl::Id;

// Which page, in `Extra::kind`.
pub const STOCKS: u16 = 1;
pub const SOLDIERS: u16 = 2;
pub const SEA: u16 = 3;
pub const HELP: u16 = 4;
/// Help about one thing: `number` is its own in the data.
pub const HELP_HOUSE: u16 = 5;
pub const HELP_GOOD: u16 = 6;
pub const HELP_JOB: u16 = 7;
/// `at`: the building under attack.
pub const ATTACK: u16 = 8;
/// `at`: the port of an expedition.
pub const LUGGAGE: u16 = 9;
/// Everything between this player and the others.
pub const TRADES: u16 = 10;
/// `number`: one of them.
pub const TRADE: u16 = 11;
/// `at`: the market from which something is offered.
pub const OFFER: u16 = 12;

pub(super) fn headline(name: impl Into<String>) -> Line {
    Line { name: name.into(), ..Line::default() }
}

pub(super) fn line(pic: Pic, name: impl Into<String>, words: impl Into<String>) -> Line {
    Line { pic: Some(pic), name: name.into(), words: words.into(), ..Line::default() }
}

pub(super) fn press(pic: usize, name: impl Into<String>, on: bool, act: Act) -> Press {
    Press { pic: Pic::io(pic), name: name.into(), on, act }
}

/// `act`, or a grey button.
pub(super) fn if_so(so: bool, act: impl FnOnce() -> Act) -> Act {
    if so { act() } else { Act::Nothing }
}

pub(super) fn open(kind: u16, number: u32, at: Point) -> Act {
    Act::Open(Window::Extra(Extra { kind, number, at }))
}

fn tone_of(p: Priority) -> Tone {
    match p {
        Priority::VeryLow | Priority::Low => Tone::Bad,
        Priority::Normal => Tone::Usual,
        Priority::High | Priority::VeryHigh => Tone::Good,
    }
}

/// Lines of text as a page has them.
pub(super) fn paragraphs(text: &str) -> Vec<Line> {
    crate::pages::plain(text).lines().filter(|l| !l.trim().is_empty()).map(|l| Line { words: l.trim().into(), ..Line::default() }).collect()
}

impl Answers<'_> {
    pub(super) fn word(&self, w: Word) -> String {
        w.get(&self.book.language).into()
    }

    pub(super) fn pic(&self, item: Item) -> Pic {
        match item {
            Item::Ware(w) => Pic::good(Good::Other(w.0)),
            Item::Worker(w) => Pic::job(Job::Other(w.0)),
        }
    }

    pub(super) fn item_name(&self, item: Item) -> String {
        match kept(item) {
            Kept::Good(g) => self.book.look.texts.good(g).into(),
            Kept::Job(j) => self.book.look.texts.job(j).into(),
            Kept::Donkey => String::new(),
        }
    }

    pub(super) fn house_name(&self, b: BuildingId) -> String {
        self.book.look.texts.building(Building::Other(b.0)).into()
    }

    pub(super) fn icon(&self, b: BuildingId) -> Pic {
        Pic::Icon(self.nation_of(self.me), Building::Other(b.0))
    }

    pub(super) fn page(&self, of: Extra) -> Option<Page> {
        if of.is_question() {
            return self.question(of);
        }
        let player = self.me;
        let mut page = match of.kind {
            STOCKS => self.stocks(player),
            SOLDIERS => self.all_soldiers(player),
            SEA => self.sea(player),
            HELP => self.contents(player),
            HELP_HOUSE => self.about_house(player, BuildingId(of.number as u16))?,
            HELP_GOOD => self.about_good(player, WareId(of.number as u16))?,
            HELP_JOB => self.about_job(player, WorkerId(of.number as u16))?,
            ATTACK => self.chosen(player, of.at)?,
            // (the ship may have left)
            LUGGAGE => self.luggage(player, of.at).unwrap_or_else(|| Page { title: self.word(Word::Luggage), ..Page::default() }),
            TRADES => self.all_trades(player),
            // (either may be over)
            TRADE => self.trade(player, of.number).unwrap_or_else(|| Page { title: self.word(Word::Trade), ..Page::default() }),
            OFFER => self.offer(player, of.at).unwrap_or_else(|| Page { title: self.word(Word::Trade), ..Page::default() }),
            _ => return None,
        };
        if page.lines.is_empty() {
            page.lines = paragraphs(&self.word(Word::Nothing));
        }
        Some(page)
    }

    /// How much of everything each settlement shall have.
    fn stocks(&self, player: u8) -> Page {
        let (state, mut lines) = (self.a.state, Vec::from_iter(self.to_trades(player)));
        let tribe = state.tribe(player);
        let wares = tribe.wares.iter().flatten().filter(|w| w.target_quantity.is_some()).map(|w| Item::Ware(w.ware));
        let workers = tribe.workers.iter().flatten().filter(|w| w.target_quantity.is_some()).map(|w| Item::Worker(w.worker));
        let items: Vec<Item> = wares.chain(workers).collect();
        for class in [Class::Wares, Class::Workers] {
            let all: Vec<_> = state.economies(player).filter(|e| e.1.class == class && !e.1.warehouses.is_empty()).collect();
            for (n, (id, economy)) in all.iter().enumerate() {
                let what = if class == Class::Wares { Word::Stocks } else { Word::Workers };
                lines.push(headline(if all.len() > 1 { format!("{} ({} {})", self.word(what), self.word(Word::Economy), n + 1) } else { self.word(what) }));
                for &item in items.iter().filter(|i| wusel_wl::state::class(**i) == class) {
                    let (there, wanted) = (economy.stock.get(number(item)).copied().unwrap_or(0), economy.targets.get(number(item)).map_or(0, |t| t.amount));
                    let set = |amount: u32| orders::act(orders::TARGET, orders::spot(item), id.number, amount as i32);
                    let step = if wanted >= 20 { 5 } else { 1 };
                    let endless = wanted >= NEVER_ENOUGH;
                    let shown = if endless { "∞".to_string() } else { wanted.to_string() };
                    let less = if_so(self.rules && wanted > 0 && !endless, || set(wanted - if wanted > 20 { 5 } else { 1 }));
                    let more = if_so(self.rules && !endless, || set(wanted + step));
                    lines.push(Line {
                        tone: if there < wanted { Tone::Bad } else if there == wanted { Tone::Middle } else { Tone::Good },
                        count: Some((format!("{there}/{shown}"), less, more)),
                        presses: vec![press(io::NEXT, self.word(Word::Endless), endless, if_so(self.rules, || set(if endless { 10 } else { NEVER_ENOUGH })))],
                        ..line(self.pic(item), self.item_name(item), "")
                    });
                }
            }
        }
        Page { title: self.word(Word::Stocks), lines }
    }

    /// The four values of a soldier, each with its most.
    fn values(&self, soldier: Id) -> String {
        let Some((s, kind)) = self.a.state.as_soldier(soldier).zip(self.a.state.as_worker(soldier)) else { return String::new() };
        let most = self.most(kind.kind);
        let [health, attack, defense, evade] = [0, 1, 2, 3].map(|n| (s.levels[n].to_string(), most[n].to_string()));
        let text = self.a.texts.get("HP: %1$u/%2$u AT: %3$u/%4$u DE: %5$u/%6$u EV: %7$u/%8$u");
        crate::ask::fill(&text, &[&health.0, &health.1, &attack.0, &attack.1, &defense.0, &defense.1, &evade.0, &evade.1])
    }

    /// The most a soldier can learn of each.
    pub(super) fn most(&self, kind: WorkerId) -> [u32; 4] {
        self.a.state.data.workers[kind.index()].soldier.as_ref().map_or([0; 4], |s| [&s.health, &s.attack, &s.defense, &s.evade].map(|l| l.max_level))
    }

    fn soldier(&self, id: Id) -> Line {
        let health = self.a.state.as_soldier(id).map_or(0, |s| s.health / 100);
        let kind = self.a.state.as_worker(id).map_or(WorkerId(0), |w| w.kind);
        let most = self.a.state.max_health(id) / 100;
        Line { tone: if health < most { Tone::Middle } else { Tone::Usual }, ..line(self.pic(Item::Worker(kind)), self.values(id), format!("{health}/{most}")) }
    }

    /// Everybody in houses for soldiers, and where they can learn.
    fn all_soldiers(&self, player: u8) -> Page {
        let (state, mut lines) = (self.a.state, Vec::new());
        let ask = self.ask();
        let mut sum = 0;
        for training in [true, false] {
            for (id, b) in ask.houses(player) {
                let Some(there) = self.soldiers_in(id).filter(|_| matches!(b.part, Use::Training(..)) == training) else { continue };
                if there.0.is_empty() && matches!(b.part, Use::Warehouse(_)) {
                    continue;
                }
                sum += there.0.len();
                let goto = press(io::GO_TO_PLACE, self.house_name(b.kind), false, Act::Game(Action::GoTo(point(b.at))));
                let see = press(io::OBSERVE, self.word(Word::Soldiers), false, Act::Open(Window::House(point(b.at))));
                lines.push(Line {
                    tone: if there.0.len() < there.2 as usize { Tone::Middle } else { Tone::Usual },
                    presses: vec![goto, see],
                    ..line(self.icon(b.kind), self.house_name(b.kind), format!("{}/{}", there.0.len(), there.2))
                });
            }
        }
        let inside = ask.stock(player, Class::Workers).get(state.tribe(player).soldier.index()).copied().unwrap_or(0);
        let all = line(self.pic(Item::Worker(state.tribe(player).soldier)), self.word(Word::Soldiers), format!("{} + {inside}", sum));
        lines.insert(0, all);
        Page { title: self.word(Word::Soldiers), lines }
    }

    /// Those in a house, the least, how many are wanted and the most.
    pub(super) fn soldiers_in(&self, id: Id) -> Option<(Vec<Id>, u32, u32, u32)> {
        let b = self.a.state.as_building(id)?;
        match &b.part {
            Use::Military(m) => Some((self.a.state.stationed_soldiers(id), 1, m.capacity, m.most)),
            Use::Training(_, t) => Some((t.soldiers.clone(), 0, t.capacity, t.most)),
            Use::Warehouse(w) if w.most > 0 => Some((w.soldiers.clone(), 0, w.garrison, w.most)),
            _ => None,
        }
    }

    /// What the window of a building has on its next pages.
    pub(super) fn house_pages(&self, at: Point) -> Vec<Page> {
        let Some(id) = orders::house_at(self.a.state, pt(at)).filter(|id| self.a.state.owner(*id) == self.me || self.player.is_none()) else { return Vec::new() };
        let mut pages: Vec<Page> = self.at_market(id).into_iter().collect();
        pages.push(self.what_to_do(id));
        if let Some(page) = self.when_built(id) {
            pages.push(page);
        }
        if let Some(page) = self.workers(id) {
            pages.push(page);
        }
        if let Some(page) = self.garrison_page(id) {
            pages.push(page);
        }
        pages.retain(|p| !p.lines.is_empty());
        pages
    }

    /// Its stores, and what can become of it.
    fn what_to_do(&self, id: Id) -> Page {
        let (state, mut lines) = (self.a.state, Vec::new());
        let Some(b) = state.as_building(id) else { return Page::default() };
        let (at, rules) = (point(b.at), self.rules);
        let warehouse = b.warehouse().is_some();
        if warehouse || b.market().is_some() {
            let rename = press(io::NOTE, self.word(Word::Rename), false, if_so(rules, || open(questions::NAME_HOUSE, 0, at)));
            lines.push(Line { presses: vec![rename], ..line(self.icon(b.kind), state.warehouse_name(id), "") });
        }
        if let Some((w, worker)) = b.site().and_then(|s| s.builder).and_then(|w| Some((w, state.as_worker(w)?))) {
            let (what, value) = orders::who(w);
            let away = press(io::NO, self.word(Word::Builder), false, if_so(rules, || orders::act(orders::EVICT, Point::default(), what, value)));
            let builder = Item::Worker(worker.kind);
            lines.push(Line { presses: vec![away], ..line(self.pic(builder), self.item_name(builder), "") });
        }
        if let Some(p) = b.production() {
            lines.push(Line {
                presses: vec![
                    press(io::NO, self.word(Word::Stop), p.stopped, if_so(rules, || Act::Game(Action::Production { at, stopped: !p.stopped }))),
                    press(io::NEXT, self.word(Word::Endless), p.endless, if_so(rules, || orders::act(orders::ENDLESS, at, 0, i32::from(!p.endless)))),
                ],
                ..line(self.icon(b.meant()), self.house_name(b.meant()), if p.stopped { self.word(Word::Stop) } else { format!("{} %", p.percent()) })
            });
        }
        // (a market's stores belong to its trades, those of a site are as large as the bill)
        let fixed = b.site().is_some();
        let queues = if warehouse || b.market().is_some() { &[][..] } else { &b.queues[..] };
        if !queues.is_empty() {
            lines.push(headline(self.word(Word::Wanted)));
        }
        for q in queues {
            let code = orders::code(q.item);
            let set = |wanted: u32| orders::act(orders::QUEUE, at, code, wanted as i32);
            let less = if_so(rules && q.wanted > 0, || set(q.wanted - 1));
            let more = if_so(rules && q.wanted < q.size, || set(q.wanted + 1));
            let mut presses = Vec::new();
            if let Item::Ware(w) = q.item {
                presses = self.priority(at, w, b.priority(q.item), rules);
            }
            lines.push(Line {
                tone: tone_of(b.priority(q.item)),
                count: (!fixed).then(|| (format!("{}/{}", q.filled(), q.wanted), less, more)),
                presses,
                ..line(self.pic(q.item), self.item_name(q.item), if fixed { format!("{}/{}", q.filled(), q.size) } else { String::new() })
            });
        }
        if warehouse && let Some(port) = self.port_lines(id) {
            lines.extend(port);
        }
        let kind = b.meant();
        let enhancement = state.data.buildings[kind.index()].enhancement.as_ref().filter(|_| !matches!(b.part, Use::Dismantling(_)));
        if let Some(e) = enhancement.filter(|e| state.players[usize::from(state.owner(id))].buildings[e.building.index()]) {
            let name = self.word(Word::Enhance).replace("{}", &self.house_name(e.building));
            lines.push(headline(name.clone()));
            let act = if_so(rules, || open(questions::ENHANCE, e.building.0.into(), at));
            lines.push(Line { presses: vec![press(io::YES, name, false, act)], ..line(self.icon(e.building), self.house_name(e.building), "") });
            lines.extend(self.cost(&e.cost));
        }
        if state.may_dismantle(id) {
            let act = if_so(rules, || open(questions::DISMANTLE, 0, at));
            lines.push(headline(self.word(Word::TakeDown)));
            lines.push(Line { presses: vec![press(io::DEMOLISH, self.word(Word::TakeDown), false, act)], ..line(self.icon(kind), self.house_name(kind), "") });
        }
        lines.push(Line { presses: vec![press(io::HELP, self.word(Word::Help), false, open(HELP_HOUSE, kind.0.into(), Point::default()))], ..line(self.icon(kind), self.word(Word::Help), "") });
        Page { title: self.house_name(kind), lines }
    }

    /// Buttons for who gets a ware first.
    fn priority(&self, at: Point, ware: WareId, now: Priority, may: bool) -> Vec<Press> {
        let now = orders::PRIORITIES.iter().position(|p| *p == now).unwrap_or(2) as i32;
        let to = |value: i32| if_so(may && (0..5).contains(&value), || orders::act(orders::PRIORITY, at, ware.0.into(), value));
        vec![press(io::UP, self.word(Word::Priority), now > 2, to(now + 1)), press(io::DOWN, self.word(Word::Priority), now < 2, to(now - 1))]
    }

    /// Which soldiers a house likes best.
    fn likes(&self, at: Point, now: Option<Preference>) -> Vec<Press> {
        let prefer = |pic: usize, word: Word, p: Preference| {
            let value = orders::PREFERENCES.iter().position(|q| *q == p).unwrap_or(0) as i32;
            press(pic, self.word(word), now == Some(p), if_so(self.rules, || orders::act(orders::PREFER, at, 0, value)))
        };
        vec![
            prefer(io::SOLDIERS_WEAK, Word::Weak, Preference::Rookies),
            prefer(io::SOLDIERS_STRONG, Word::Strong, Preference::Heroes),
            prefer(io::YES, Word::AnySoldier, Preference::Any),
        ]
    }

    /// What a building shall do as soon as it is finished.
    fn when_built(&self, id: Id) -> Option<Page> {
        let state = self.a.state;
        let b = state.as_building(id)?;
        let s = b.construction()?;
        let (at, rules, set) = (point(b.at), self.rules, &s.settings);
        let kind = &state.data.buildings[s.becomes.index()];
        let mut lines = Vec::new();
        if kind.site().is_some() {
            let stop = press(io::NO, self.word(Word::StopBuilt), set.stopped, if_so(rules, || Act::Game(Action::Production { at, stopped: !set.stopped })));
            lines.push(Line { presses: vec![stop], ..line(self.icon(s.becomes), self.word(Word::StopBuilt), "") });
        }
        if state.seafaring && state.port(s.becomes) {
            let gather = press(io::SHIP, self.word(Word::GatherBuilt), set.expedition, if_so(rules, || orders::act(orders::EXPEDITION, at, 0, 0)));
            lines.push(Line { presses: vec![gather], ..line(self.icon(s.becomes), self.word(Word::GatherBuilt), "") });
        }
        if !set.queues.is_empty() {
            lines.push(headline(self.word(Word::Wanted)));
        }
        for &(item, size, wanted, priority) in &set.queues {
            let want = |n: u32| orders::act(orders::QUEUE, at, orders::code(item), n as i32);
            // (while the building needs a ware itself, this is about that)
            let presses = if let Item::Ware(w) = item { self.priority(at, w, priority, rules && b.queue(item).is_none()) } else { Vec::new() };
            lines.push(Line {
                tone: tone_of(priority),
                count: Some((format!("{wanted}/{size}"), if_so(rules && wanted > 0, || want(wanted - 1)), if_so(rules && wanted < size, || want(wanted + 1)))),
                presses,
                ..line(self.pic(item), self.item_name(item), "")
            });
        }
        if let Some((most, wanted)) = set.soldiers {
            let least = u32::from(kind.conquers() > 0);
            let want = |n: u32| orders::act(orders::SOLDIERS, at, 0, n as i32);
            let pic = self.pic(Item::Worker(state.tribe(state.owner(id)).soldier));
            lines.push(Line {
                count: Some((format!("{wanted}/{most}"), if_so(rules && wanted > least, || want(wanted - 1)), if_so(rules && wanted < most, || want(wanted + 1)))),
                presses: if set.preference.is_some() { self.likes(at, set.preference) } else { Vec::new() },
                ..line(pic, self.word(Word::Soldiers), "")
            });
        }
        Some(Page { title: self.word(Word::WhenBuilt), lines })
    }

    fn cost(&self, all: &Wares) -> Vec<Line> {
        all.iter().map(|(w, n)| line(self.pic(Item::Ware(*w)), self.item_name(Item::Ware(*w)), n.to_string())).collect()
    }

    /// Who works there, and what they have learned.
    fn workers(&self, id: Id) -> Option<Page> {
        let state = self.a.state;
        let b = state.as_building(id)?;
        let lines = b.production()?.positions.iter().map(|p| {
            let pic = |kind: WorkerId| self.pic(Item::Worker(kind));
            let Some((id, worker)) = p.worker.and_then(|id| Some((id, state.as_worker(id)?))) else {
                let coming = p.request.and_then(|r| state.request(r)).is_some_and(|r| !r.transfers.is_empty());
                let words = if coming { Word::Coming } else { Word::Missing };
                return Line { tone: if coming { Tone::Middle } else { Tone::Bad }, ..line(pic(p.kind), self.item_name(Item::Worker(p.kind)), self.word(words)) };
            };
            let learned = state.data.workers[worker.kind.index()].becomes.map_or(String::new(), |(_, needed)| format!("{}/{needed}", worker.experience));
            let (what, value) = orders::who(id);
            let away = press(io::NO, self.word(Word::SendAway), false, if_so(self.rules, || orders::act(orders::EVICT, Point::default(), what, value)));
            Line { presses: vec![away], ..line(pic(worker.kind), self.item_name(Item::Worker(worker.kind)), learned) }
        });
        Some(Page { title: self.word(Word::Workers), lines: lines.collect() })
    }

    fn garrison_page(&self, id: Id) -> Option<Page> {
        let b = self.a.state.as_building(id)?;
        let (there, least, wanted, most) = self.soldiers_in(id)?;
        let at = point(b.at);
        let set = |n: u32| orders::act(orders::SOLDIERS, at, 0, n as i32);
        let kind = self.pic(Item::Worker(self.a.state.tribe(self.a.state.owner(id)).soldier));
        let likes = match &b.part {
            Use::Military(m) => Some(m.preference),
            Use::Training(_, t) => Some(t.preference),
            Use::Warehouse(w) => Some(w.preference),
            _ => None,
        };
        let mut lines = vec![Line {
            count: Some((format!("{}/{wanted}", there.len()), if_so(self.rules && wanted > least, || set(wanted - 1)), if_so(self.rules && wanted < most, || set(wanted + 1)))),
            presses: self.likes(at, likes),
            ..line(kind, self.word(Word::Soldiers), "")
        }];
        let may_go = self.rules && there.len() > least as usize && b.warehouse().is_none();
        for s in there {
            let (what, value) = orders::who(s);
            let away = press(io::NO, self.word(Word::SendAway), false, if_so(may_go, || orders::act(orders::DROP_SOLDIER, at, what, value)));
            lines.push(Line { presses: vec![away], ..self.soldier(s) });
        }
        Some(Page { title: self.word(Word::Soldiers), lines })
    }

    /// What a port loads for an expedition, and what waits there for a ship.
    fn port_lines(&self, port: Id) -> Option<Vec<Line>> {
        let state = self.a.state;
        let dock = state.dock_of(port).filter(|_| state.seafaring)?;
        let d = state.as_dock(dock)?;
        let at = point(state.as_building(port)?.at);
        let mut lines = Vec::new();
        if d.collecting {
            lines.push(headline(self.a.texts.get("Expedition")));
            let b = state.as_building(port)?;
            let (own, more) = b.queues.split_at(state.expedition_basics(port).min(b.queues.len()));
            lines.extend(own.iter().map(|q| {
                // (the ship waits for as much as it can take, whatever is wanted now)
                let set = |wanted: u32| orders::act(orders::QUEUE, at, orders::code(q.item), wanted as i32);
                let less = if_so(self.rules && q.wanted > 0, || set(q.wanted - 1));
                let more = if_so(self.rules && q.wanted < q.size, || set(q.wanted + 1));
                let tone = if q.filled() < q.size { Tone::Middle } else { Tone::Good };
                Line { tone, count: Some((format!("{}/{}", q.filled(), q.wanted), less, more)), ..line(self.pic(q.item), self.item_name(q.item), q.size.to_string()) }
            }));
            let (used, most) = self.room(port)?;
            let choose = press(io::MORE, self.word(Word::Luggage), false, if_so(self.rules, || open(LUGGAGE, 0, at)));
            lines.push(Line { presses: vec![choose], ..line(Pic::io(io::SHIP), self.word(Word::Luggage), format!("{used}/{most}")) });
            // (each is a place of its own)
            let mut seen: Vec<Item> = Vec::new();
            for q in more {
                if !seen.contains(&q.item) {
                    seen.push(q.item);
                    lines.push(self.taken(port, at, q.item, used < most));
                }
            }
        }
        let waiting = state.waiting_kinds(dock);
        if !waiting.is_empty() {
            lines.push(headline(self.word(Word::Cargo)));
            lines.extend(waiting.into_iter().map(|(item, n)| line(self.pic(item), self.item_name(item), n.to_string())));
        }
        Some(lines)
    }

    /// How much an expedition takes along, and the most.
    fn room(&self, port: Id) -> Option<(u32, u32)> {
        let state = self.a.state;
        let ship = state.tribe(state.owner(port)).ship;
        Some((state.as_building(port)?.queues.iter().map(|q| q.size).sum(), state.data.ships[ship.index()].capacity))
    }

    /// Something that goes with an expedition besides what it always takes, or could.
    fn taken(&self, port: Id, at: Point, item: Item, room: bool) -> Line {
        let state = self.a.state;
        let Some(b) = state.as_building(port) else { return Line::default() };
        let all = b.queues.iter().skip(state.expedition_basics(port)).filter(|q| q.item == item);
        let (there, filled) = all.fold((0, 0), |sum, q| (sum.0 + q.size, sum.1 + q.filled()));
        let set = |add: bool| orders::act(orders::LUGGAGE, at, orders::code(item), i32::from(add));
        let stock = b.warehouse().map_or(0, |w| w.stock(item));
        Line {
            tone: if filled < there { Tone::Middle } else { Tone::Usual },
            count: Some((format!("{filled}/{there}"), if_so(self.rules && there > 0, || set(false)), if_so(self.rules && room, || set(true)))),
            ..line(self.pic(item), self.item_name(item), stock.to_string())
        }
    }

    /// Everything that can go with an expedition: soldiers and builders first, then the others, then the wares.
    fn luggage(&self, player: u8, at: Point) -> Option<Page> {
        let state = self.a.state;
        let port = orders::house_at(state, pt(at)).filter(|id| state.owner(*id) == player)?;
        state.dock_of(port).and_then(|d| state.as_dock(d)).filter(|d| d.collecting)?;
        let (used, most) = self.room(port)?;
        let tribe = state.tribe(player);
        let first = [Item::Worker(tribe.soldier), Item::Worker(tribe.builder)];
        let workers = tribe.workers.iter().flatten().map(|w| w.worker).filter(|w| *w != tribe.ferry).map(Item::Worker).filter(|i| !first.contains(i));
        let wares = tribe.wares.iter().flatten().map(|w| Item::Ware(w.ware));
        let mut lines = vec![line(Pic::io(io::SHIP), self.word(Word::Luggage), format!("{used}/{most}"))];
        lines.extend(first.into_iter().chain(workers).chain(wares).map(|item| self.taken(port, at, item, used < most)));
        Some(Page { title: state.warehouse_name(port).into(), lines })
    }

    /// How many there are, and how many there shall be.
    fn target(&self, text: Line, [have, target]: [u32; 2], set: impl Fn(u32) -> Act) -> Line {
        let endless = target >= NEVER_ENOUGH;
        let shown = if endless { "∞".to_string() } else { target.to_string() };
        let less = if_so(self.rules && target > 0, || set(if endless { have } else { target - 1 }));
        let more = if_so(self.rules && !endless, || set(target + 1));
        let turn = press(io::NEXT, self.word(Word::Endless), endless, if_so(self.rules, || set(if endless { have } else { NEVER_ENOUGH })));
        Line { count: Some((format!("{have}/{shown}"), less, more)), presses: vec![turn], ..text }
    }

    /// How many ships the yards build, and how many ferries.
    fn fleets(&self, player: u8) -> Vec<Line> {
        let state = self.a.state;
        let set = |kind: u16, of: Id| {
            let (what, value) = orders::who(of);
            move |n: u32| orders::act(kind, Point { x: n.min(NEVER_ENOUGH) as u16, y: 0 }, what, value)
        };
        let fleets = state.fleets().filter(|f| f.1.player == player && (!f.1.ports.is_empty() || !f.1.ships.is_empty()));
        let mut lines: Vec<Line> = fleets
            .map(|(id, f)| self.target(line(Pic::io(io::SHIP), self.word(Word::ShipsWanted), ""), [f.ships.len() as u32, f.target], set(orders::FLEET, id)))
            .collect();
        let ferry = Item::Worker(state.tribe(player).ferry);
        for (id, b) in state.boats().filter(|b| b.1.player == player) {
            let text = line(self.pic(ferry), self.item_name(ferry), self.word(Word::IdleBoats));
            lines.push(self.target(text, [state.idle_ferries(id).len() as u32, b.target], set(orders::FERRIES, id)));
        }
        lines
    }

    /// Every ship and harbor of a player.
    fn sea(&self, player: u8) -> Page {
        let (state, mut lines) = (self.a.state, Vec::new());
        let ports: Vec<(Id, Pt)> = (state.fleets().filter(|f| f.1.player == player))
            .flat_map(|f| f.1.ports.iter())
            .filter_map(|dock| state.as_dock(*dock))
            .filter_map(|d| Some((d.port, state.as_building(d.port)?.at)))
            .collect();
        if !ports.is_empty() {
            lines.push(headline(self.word(Word::Ports)));
        }
        for &(port, at) in &ports {
            let Some(d) = state.dock_of(port).and_then(|d| state.as_dock(d)) else { continue };
            let Some(b) = state.as_building(port) else { continue };
            lines.push(Line {
                presses: vec![
                    press(io::GO_TO_PLACE, self.house_name(b.kind), false, Act::Game(Action::GoTo(point(at)))),
                    press(io::OBSERVE, self.house_name(b.kind), false, Act::Open(Window::House(point(at)))),
                    press(io::SHIP, self.a.texts.get("Expedition"), d.collecting, if_so(self.rules && state.seafaring, || orders::act(orders::EXPEDITION, point(at), 0, 0))),
                    press(io::NOTE, self.word(Word::Rename), false, if_so(self.rules, || open(questions::NAME_HOUSE, 0, point(at)))),
                ],
                ..line(self.icon(b.kind), state.warehouse_name(port), if d.ready { "✓" } else { "" })
            });
        }
        lines.extend(self.fleets(player));
        let ships = orders::ships(state, player);
        if !ships.is_empty() {
            lines.push(headline(self.word(Word::Ships)));
        }
        for &id in &ships {
            let (Some(s), Some(bob)) = (state.as_ship(id), state.as_bob(id)) else { continue };
            let (what, value) = orders::who(id);
            let order = |kind: u16, at: Point| orders::act(kind, at, what, value);
            let (number, half) = orders::about(id);
            let ask = |kind: u16| open(kind, number, half);
            let waits = matches!(s.phase, Phase::Waiting | Phase::Scouting | Phase::SpaceFound);
            let mut presses = vec![press(io::GO_TO_PLACE, s.name.clone(), false, Act::Game(Action::GoTo(point(bob.at)))), press(io::NOTE, self.word(Word::Rename), false, if_so(self.rules, || ask(questions::NAME_SHIP)))];
            let (mut ways, mut around) = (Vec::new(), Vec::new());
            if waits {
                let (rules, open) = (self.rules, state.open_water(id));
                for (n, dir) in orders::WAYS.into_iter().enumerate() {
                    let by = Dir::ALL.iter().position(|d| *d == dir).unwrap_or(0);
                    let way = Point { x: by as u16, y: 0 };
                    let here = s.voyage.as_ref().is_some_and(|v| v.course == Some(dir));
                    // (the pictures begin at the lower right, the ways at the top)
                    ways.push(press(io::SHIP_DIRECTIONS + (n + 4) % 6, String::new(), here, if_so(rules && open[by], || order(orders::COURSE, way))));
                }
                let stay = self.a.texts.get("Anchor at the current location");
                around.push(press(io::NO, stay, s.phase == Phase::Waiting, if_so(rules, || order(orders::COURSE, Point { x: 6, y: 0 }))));
                around.push(press(io::PREVIOUS, self.word(Word::AroundLeft), false, if_so(rules, || order(orders::AROUND, Point { x: 0, y: 0 }))));
                around.push(press(io::NEXT, self.word(Word::AroundRight), false, if_so(rules, || order(orders::AROUND, Point { x: 1, y: 0 }))));
                around.push(press(io::YES, self.word(Word::Land), false, if_so(rules && s.phase == Phase::SpaceFound, || order(orders::LAND, Point::default()))));
                presses.push(press(io::HOME, self.word(Word::Home), false, if_so(rules, || ask(questions::HOME))));
            }
            let sinks = !matches!(s.phase, Phase::Doomed | Phase::Sinking | Phase::Landing);
            presses.push(press(io::DEMOLISH, self.word(Word::GiveUp), false, if_so(self.rules && sinks, || ask(questions::SINK))));
            lines.push(Line { presses, tone: if waits { Tone::Good } else { Tone::Usual }, ..line(Pic::io(io::SHIP), s.name.clone(), format!("{}/{}", s.loads.len(), s.capacity)) });
            // (two lines: a small view has no room for all of them beside each other)
            lines.extend([ways, around].into_iter().filter(|p| !p.is_empty()).map(|presses| Line { presses, ..Line::default() }));
            for (item, n) in state.count_loads(&s.loads) {
                lines.push(line(self.pic(item), self.item_name(item), n.to_string()));
            }
            // (only one on an expedition takes orders)
            if waits {
                let goals = ports.iter().filter_map(|(port, at)| Some((*at, state.warehouse_name(*port).to_string(), Goal::Dock(state.dock_of(*port)?), (orders::SAIL, point(*at)))));
                let spaces = &state.players[usize::from(player)].spaces;
                let spaces = spaces.iter().map(|p| (*p, self.a.texts.get("Port Space"), Goal::Space(*p), (orders::SAIL, point(*p))));
                let others = ships.iter().enumerate().filter(|o| *o.1 != id).filter_map(|(n, o)| {
                    let to = (orders::FOLLOW, Point { x: n as u16, y: 0 });
                    Some((state.as_bob(*o)?.at, state.as_ship(*o)?.name.clone(), Goal::Ship(*o), to))
                });
                for (at, name, goal, (kind, to)) in goals.chain(spaces).chain(others) {
                    // (once more: nowhere)
                    let on = s.goal == Some(goal);
                    let (word, act) = if on { (Word::NotThere, order(orders::NOT_THERE, Point::default())) } else { (Word::SendTo, order(kind, to)) };
                    let send = press(io::SHIP, self.word(word), on, if_so(self.rules, || act));
                    let goto = press(io::GO_TO_PLACE, name.clone(), false, Act::Game(Action::GoTo(point(at))));
                    lines.push(Line { presses: vec![goto, send], ..line(Pic::io(io::MAP), format!("{}: {name}", self.word(Word::SendTo)), "") });
                }
            }
        }
        Page { title: self.word(Word::SeaTravel), lines }
    }

    /// Who goes to attack a building.
    fn chosen(&self, player: u8, at: Point) -> Option<Page> {
        let target = orders::house_at(self.a.state, pt(at))?;
        let all = orders::attackers(self.a.state, player, target);
        let here = self.memo.target == Some(pt(at));
        let is_in = |id: &Id| here && self.memo.chosen.contains(&id.number);
        let chosen = all.iter().filter(|id| is_in(id)).count();
        let destroy = here && self.memo.destroy;
        let note = |kind: u16, what: u32, value: bool| if_so(self.rules, || orders::note(kind, at, what, i32::from(value)));
        let go = if_so(self.rules && chosen > 0, || Act::All(vec![orders::act(orders::ATTACK, at, 0, 0), Act::Close]));
        let mut lines = vec![
            Line {
                presses: vec![
                    press(io::MORE, self.word(Word::All), false, note(orders::CHOOSE_ALL, 0, true)),
                    press(io::LESS, self.word(Word::None), false, note(orders::CHOOSE_ALL, 0, false)),
                    press(io::ATTACK, self.word(Word::Attack), false, go),
                ],
                ..line(Pic::io(io::ATTACK), self.word(Word::Soldiers), format!("{chosen}/{}", all.len()))
            },
            Line {
                presses: vec![
                    press(io::CAMP, self.word(Word::Conquer), !destroy, note(orders::DESTROY, 0, false)),
                    press(io::DEMOLISH, self.word(Word::Destroy), destroy, note(orders::DESTROY, 0, true)),
                ],
                ..line(Pic::io(io::CAMP), self.word(if destroy { Word::Destroy } else { Word::Conquer }), "")
            },
        ];
        for id in all {
            let on = is_in(&id);
            let pic = if on { io::YES } else { io::NO };
            lines.push(Line { presses: vec![press(pic, self.word(Word::Attack), on, note(orders::CHOOSE, id.number, !on))], ..self.soldier(id) });
        }
        Some(Page { title: self.word(Word::Attack), lines })
    }

    /// Everything that can be looked up.
    fn contents(&self, player: u8) -> Page {
        let tribe = self.a.state.tribe(player);
        let mut lines = vec![headline(self.a.texts.get("Buildings"))];
        let see = |kind: u16, number: u16, name: &str| vec![press(io::HELP, name, false, open(kind, number.into(), Point::default()))];
        for (kind, _) in &tribe.buildings {
            let b = &self.a.state.data.buildings[kind.index()];
            if matches!(b.kind, BuildingKind::ConstructionSite | BuildingKind::DismantleSite) {
                continue;
            }
            let name = self.house_name(*kind);
            lines.push(Line { presses: see(HELP_HOUSE, kind.0, &name), ..line(self.icon(*kind), name.clone(), "") });
        }
        lines.push(headline(self.a.texts.get("Wares")));
        for w in tribe.wares.iter().flatten() {
            let name = self.item_name(Item::Ware(w.ware));
            lines.push(Line { presses: see(HELP_GOOD, w.ware.0, &name), ..line(self.pic(Item::Ware(w.ware)), name.clone(), "") });
        }
        lines.push(headline(self.word(Word::Workers)));
        for w in tribe.workers.iter().flatten() {
            let name = self.item_name(Item::Worker(w.worker));
            lines.push(Line { presses: see(HELP_JOB, w.worker.0, &name), ..line(self.pic(Item::Worker(w.worker)), name.clone(), "") });
        }
        Page { title: self.word(Word::Help), lines }
    }

    /// What the tribe's own book says about a thing. (Its stories are about the peoples of Widelands.)
    fn told(&self, texts: &HelpTexts) -> Vec<Line> {
        ["purpose", "note", "performance"].iter().flat_map(|key| paragraphs(topic(texts, key))).collect()
    }

    fn about_house(&self, player: u8, kind: BuildingId) -> Option<Page> {
        let b = self.a.state.data.buildings.get(kind.index())?;
        let tribe = self.a.state.tribe(player);
        let texts = tribe.buildings.iter().chain(self.a.state.data.tribes.iter().flat_map(|t| &t.buildings)).find(|t| t.0 == kind);
        let mut lines = vec![line(self.icon(kind), self.house_name(kind), "")];
        lines.extend(texts.map_or_else(Vec::new, |t| self.told(&t.1)));
        if let Some(cost) = b.buildcost.as_ref().filter(|c| !c.is_empty()) {
            lines.push(headline(self.word(Word::BuiltOf)));
            lines.extend(self.cost(cost));
        }
        if let BuildingKind::ProductionSite(site) | BuildingKind::TrainingSite(site, _) = &b.kind {
            if !site.inputs.is_empty() {
                lines.push(headline(self.word(Word::Needs)));
                lines.extend(site.inputs.iter().map(|(item, n)| line(self.pic(*item), self.item_name(*item), n.to_string())));
            }
            let makes = made_by(site);
            if !makes.is_empty() {
                lines.push(headline(self.word(Word::Makes)));
                lines.extend(makes.into_iter().map(|item| line(self.pic(item), self.item_name(item), "")));
            }
            lines.push(headline(self.word(Word::Workers)));
            lines.extend(site.working_positions.iter().map(|(w, n)| line(self.pic(Item::Worker(*w)), self.item_name(Item::Worker(*w)), n.to_string())));
        }
        if let Some(e) = &b.enhancement {
            lines.push(headline(self.word(Word::Enhance).replace("{}", &self.house_name(e.building))));
            lines.extend(self.cost(&e.cost));
        }
        Some(Page { title: self.house_name(kind), lines })
    }

    /// Where something is made and where it is needed.
    fn uses(&self, player: u8, item: Item) -> Vec<Line> {
        let houses = |word: Word, fits: &dyn Fn(&wusel_formats_wl::model::ProductionSite) -> bool| -> Vec<Line> {
            let mut all: Vec<Line> = Vec::new();
            for (kind, _) in &self.a.state.tribe(player).buildings {
                if let BuildingKind::ProductionSite(s) | BuildingKind::TrainingSite(s, _) = &self.a.state.data.buildings[kind.index()].kind
                    && fits(s)
                {
                    let see = press(io::HELP, self.house_name(*kind), false, open(HELP_HOUSE, kind.0.into(), Point::default()));
                    all.push(Line { presses: vec![see], ..line(self.icon(*kind), self.house_name(*kind), "") });
                }
            }
            if !all.is_empty() {
                all.insert(0, headline(self.word(word)));
            }
            all
        };
        let mut lines = houses(Word::Makes, &|s| made_by(s).contains(&item));
        lines.extend(houses(Word::Needs, &|s| s.inputs.iter().any(|i| i.0 == item) || matches!(item, Item::Worker(w) if s.working_positions.iter().any(|p| p.0 == w))));
        lines
    }

    fn about_good(&self, player: u8, ware: WareId) -> Option<Page> {
        self.a.state.data.wares.get(ware.index())?;
        let item = Item::Ware(ware);
        let mut lines = vec![line(self.pic(item), self.item_name(item), "")];
        let texts = self.a.state.tribe(player).wares.iter().flatten().find(|w| w.ware == ware);
        lines.extend(texts.map_or_else(Vec::new, |w| self.told(&w.help)));
        lines.extend(self.uses(player, item));
        Some(Page { title: self.item_name(item), lines })
    }

    fn about_job(&self, player: u8, worker: WorkerId) -> Option<Page> {
        let w = self.a.state.data.workers.get(worker.index())?;
        let item = Item::Worker(worker);
        let mut lines = vec![line(self.pic(item), self.item_name(item), "")];
        let texts = self.a.state.tribe(player).workers.iter().flatten().find(|w| w.worker == worker);
        lines.extend(texts.map_or_else(Vec::new, |w| self.told(&w.help)));
        if let Some(cost) = w.buildcost.as_ref().filter(|c| !c.is_empty()) {
            lines.push(headline(self.word(Word::Needs)));
            lines.extend(cost.iter().map(|(item, n)| line(self.pic(*item), self.item_name(*item), n.to_string())));
        }
        if let Some((next, needed)) = w.becomes {
            lines.push(line(self.pic(Item::Worker(next)), self.item_name(Item::Worker(next)), needed.to_string()));
        }
        lines.extend(self.uses(player, item));
        Some(Page { title: self.item_name(item), lines })
    }

    /// The button beside those of an attack.
    pub(super) fn choose(&self, at: Point) -> Option<wusel_ui_s2::game::Entry> {
        orders::house_at(self.a.state, pt(at))?;
        Some(wusel_ui_s2::game::Entry { pic: 77, name: names::Word::Soldiers.get(&self.book.language).into(), page: Extra { kind: ATTACK, number: 0, at } })
    }
}

/// What a place of work makes, each once.
pub(super) fn made_by(site: &wusel_formats_wl::model::ProductionSite) -> Vec<Item> {
    let mut all = Vec::new();
    for action in site.programs.iter().flat_map(|p| &p.program.actions) {
        let some: Vec<Item> = match action {
            SiteAction::Produce(w) => w.iter().map(|w| Item::Ware(w.0)).collect(),
            SiteAction::Recruit(w) => w.iter().map(|w| Item::Worker(w.0)).collect(),
            _ => Vec::new(),
        };
        for item in some {
            if !all.contains(&item) {
                all.push(item);
            }
        }
    }
    all
}
