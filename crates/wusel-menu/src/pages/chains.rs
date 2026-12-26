// SPDX-License-Identifier: GPL-3.0-or-later

//! What every house of a tribe makes of what: its chains of goods, and all about one house or
//! good. The numbers are those of the rules in force (`wusel_chains`).

use super::List;
use crate::{
    chain::{self, Bit, Card, Cell, Hand, Line, Mini, Section, TALE, Tale},
    menu::{BESIDE, Menu, Over},
    out::Out,
    world::{Known, Picture, badge, tag},
};
use std::{cell::RefCell, rc::Rc};
use wusel_chains::{Chain, Economy, Fact, Ground, House, How, Item as Thing, Nature, Need, Size, Step, Topic};
use wusel_match::{
    GameId,
    setup::{DARK_TRIBE, Tribe},
};
use wusel_stats::Subject;
use wusel_ui::{
    geom::Rect,
    node::{Id, Len, Sign, id, sign},
    page::*,
    screen::Room,
    ui::{Event, Place, Ui, What},
};

#[derive(Default)]
pub struct Shown {
    /// `house:MILL` or `thing:good:FLOUR`, with `~n` behind it where it stands once more.
    pub list: List,
    /// `None`: the first of those there are.
    pub tribe: Option<Tribe>,
}

/// Without the number that tells several of the same apart.
pub(crate) fn plain(name: &str) -> &str {
    name.split_once('~').map_or(name, |n| n.0)
}

fn name_of(thing: &Thing) -> String {
    match thing {
        Thing::Good(n) => format!("thing:good:{n}"),
        Thing::Unit(n) => format!("thing:unit:{n}"),
        Thing::Nature(n) => format!("thing:nature:{}", n.word()),
        Thing::Mana => "thing:mana:".into(),
    }
}

fn thing_of(name: &str) -> Option<Thing> {
    let (kind, name) = name.strip_prefix("thing:")?.split_once(':')?;
    Some(match kind {
        "good" => Thing::good(name),
        "unit" => Thing::unit(name),
        "nature" => Thing::Nature(Nature::ALL.into_iter().find(|n| n.word() == name)?),
        _ => Thing::Mana,
    })
}

fn seconds(ms: u32) -> String {
    if ms < 20_000 { format!("{:.1}", ms as f32 / 1000.0) } else { (ms / 1000).to_string() }
}

/// So many of it at once, in the first of its recipes that makes it.
fn made(h: &House, t: &Thing) -> u32 {
    let mut all = h.recipes.iter().filter(|r| !r.side).flat_map(|r| &r.makes);
    all.find(|y| y.item == *t).map_or(1, |y| y.count)
}

/// What a tribe is shown with.
struct Shop<'a> {
    menu: &'a Menu,
    tribe: Tribe,
    known: &'a Known,
    economy: &'a Economy,
    /// Where the lines of the tale lead.
    led: RefCell<Vec<String>>,
    /// For the small window in a match: each good says who brings it and who gets it.
    brief: bool,
}

impl Shop<'_> {
    fn t(&self, key: &str) -> String {
        self.menu.t(key)
    }

    fn n(&self, key: &str, n: impl ToString) -> String {
        self.menu.tw(key, &[("n", &n.to_string())])
    }

    fn named(&self, kind: &str, name: &str) -> String {
        let title = self.known.names.get(&format!("{kind}:{name}")).cloned();
        title.unwrap_or_else(|| super::numbers::readable(name))
    }

    fn house_name(&self, h: &House) -> String {
        self.named("building", &h.name)
    }

    fn name(&self, t: &Thing) -> String {
        match t {
            Thing::Good(n) => self.named("good", n),
            Thing::Unit(n) => self.named("unit", n),
            Thing::Nature(n) => self.t(&format!("nature-{}", n.word())),
            Thing::Mana => self.t("mana"),
        }
    }

    fn picture(&self, kind: Subject, name: &str) -> Option<wusel_ui::draw::Pic> {
        let Tribe { game, number } = self.tribe;
        let dressed = self.menu.world.chains.dressed.iter().find(|d| d.0 == game && d.1 == kind);
        self.menu.pic(match dressed {
            Some((_, _, look)) => Picture::Dressed(tag(game).into(), number, kind, name.into(), *look),
            None => Picture::Subject(tag(game).into(), Some(number), kind, name.into()),
        })
    }

    fn house_picture(&self, h: &House) -> Option<wusel_ui::draw::Pic> {
        self.picture(Subject::Building, &h.name)
    }

    fn mini(&self, t: &Thing, count: u32) -> Mini {
        let (pic, sign) = match t {
            Thing::Good(n) => (self.picture(Subject::Good, n), None),
            Thing::Unit(n) => (self.picture(Subject::Unit, n), None),
            Thing::Mana => (None, Some(Sign::Star)),
            Thing::Nature(Nature::Tree) => (None, Some(Sign::Tree)),
            Thing::Nature(_) => (self.of_nature(t), Some(Sign::Mountain)),
        };
        Mini { pic, sign, name: self.name(t).into(), count, tall: matches!(t, Thing::Unit(_)) }
    }

    /// What lies on the map looks like what somebody makes of it.
    fn of_nature(&self, t: &Thing) -> Option<wusel_ui::draw::Pic> {
        let recipes = self.economy.houses.iter().flat_map(|h| &h.recipes);
        let good = recipes.filter(|r| r.needs_item(t)).flat_map(|r| &r.makes).find_map(|y| y.item.as_good())?;
        self.picture(Subject::Good, good)
    }

    // ---- the chains ----

    /// What it needs that somebody has to bring, each once; the number only if it is always the
    /// same.
    fn needs(&self, h: &House) -> Vec<Vec<Mini>> {
        let mut all: Vec<(Vec<&Thing>, u32)> = Vec::new();
        for n in h.recipes.iter().filter(|r| !r.side).flat_map(|r| &r.needs) {
            let any: Vec<&Thing> = n.items().filter(|i| !matches!(i, Thing::Nature(_))).collect();
            match all.iter_mut().find(|a| a.0 == any) {
                Some(a) if a.1 != n.count => a.1 = 1,
                Some(_) => {}
                None if !any.is_empty() => all.push((any, n.count)),
                None => {}
            }
        }
        all.into_iter().map(|(any, n)| any.into_iter().map(|t| self.mini(t, n)).collect()).collect()
    }

    fn makes(&self, h: &House) -> Vec<Mini> {
        h.makes().into_iter().map(|t| self.mini(t, made(h, t))).collect()
    }

    /// Its recipe in words.
    fn words(&self, h: &House) -> String {
        let needs = h.needs().into_iter().map(|t| self.name(t)).collect::<Vec<_>>().join(", ");
        let makes = h.makes().into_iter().map(|t| self.name(t)).collect::<Vec<_>>().join(", ");
        if makes.is_empty() { needs } else { format!("{needs} → {makes}").trim_start().into() }
    }

    fn card(&self, h: &House, id: Id, short: bool) -> Card {
        let words = self.words(h);
        let name = self.house_name(h);
        Card {
            id,
            of: format!("house:{}", h.name).into(),
            pic: self.house_picture(h),
            help: if words.is_empty() { name.clone() } else { format!("{name}: {words}") }.into(),
            name: name.into(),
            needs: if short { Vec::new() } else { self.needs(h) },
            makes: if short { Vec::new() } else { self.makes(h) },
            short,
            icon: h.facts.contains(&Fact::Ornament),
            chosen: self.is_chosen(&format!("house:{}", h.name)),
        }
    }

    fn is_chosen(&self, name: &str) -> bool {
        self.subject() == name
    }

    /// What the tale is about.
    fn subject(&self) -> &str {
        let l = &self.menu.at.chains.list;
        plain(if l.seen.is_empty() { &l.chosen } else { &l.seen })
    }

    fn hand(&self, t: &Thing, ids: &mut Ids) -> Hand {
        let name = name_of(t);
        Hand { id: self.menu.id(&ids.next(&name)), what: self.mini(t, 1), chosen: self.is_chosen(&name) }
    }

    fn step(&self, step: &Step, ids: &mut Ids) -> Card {
        let h = &self.economy.houses[step.house];
        let name = format!("house:{}", h.name);
        // where somebody who looks for it is led to
        let id = if step.short { ids.next(&name) } else { name };
        self.card(h, self.menu.id(&id), step.short)
    }

    fn cell(&self, step: &Step, ids: &mut Ids) -> Cell {
        Cell { card: self.step(step, ids), hand: step.hands.as_ref().map(|t| self.hand(t, ids)) }
    }

    fn sections(&self) -> Vec<Section> {
        let mut ids = Ids::default();
        let mut out = Vec::new();
        for c in &self.economy.chains {
            let (mut strands, mut alone) = (Vec::new(), Vec::new());
            for s in &c.strands {
                match &s[..] {
                    [one] => alone.push(self.step(one, &mut ids)),
                    _ => strands.push(s.iter().map(|step| self.cell(step, &mut ids)).collect()),
                }
            }
            out.push(Section { title: self.topic(c).into(), strands, alone });
        }
        let goods = self.goods(self.economy.goods().into_iter(), &mut ids);
        out.push(Section { title: self.t("chain-goods").into(), alone: goods, ..Section::default() });
        out
    }

    fn topic(&self, c: &Chain) -> String {
        // (where nothing but these is left, they are called what they are)
        let gives_strength = |s: &Step| self.economy.houses[s.house].facts.iter().any(|f| matches!(f, Fact::Strength(_)));
        let ornaments = c.topic == Topic::Rest && c.strands.iter().flatten().all(gives_strength);
        self.t(&format!("chain-{}", if ornaments { "ornaments" } else { c.topic.word() }))
    }

    fn goods<'a>(&self, goods: impl Iterator<Item = &'a str>, ids: &mut Ids) -> Vec<Card> {
        let one = |g: &str| {
            let thing = Thing::good(g);
            let name = name_of(&thing);
            let title: Rc<str> = self.name(&thing).into();
            Card {
                id: self.menu.id(&ids.next(&name)),
                of: name.as_str().into(),
                pic: self.picture(Subject::Good, g),
                name: title.clone(),
                help: title,
                short: true,
                icon: true,
                chosen: self.is_chosen(&name),
                ..Card::default()
            }
        };
        goods.map(one).collect()
    }

    /// Only what these words are about: houses with their name or that of something they make,
    /// and goods.
    fn found(&self, text: &str) -> Vec<Section> {
        let mut ids = Ids::default();
        let fits = |h: &&House| {
            let made: Vec<String> = h.makes().into_iter().map(|t| self.name(t)).collect();
            let name = self.house_name(h);
            let names: Vec<&str> = std::iter::once(name.as_str()).chain(made.iter().map(String::as_str)).collect();
            Menu::fits(text, &names)
        };
        let card = |h: &House| self.card(h, self.menu.id(&format!("house:{}", h.name)), false);
        let houses: Vec<Card> = self.economy.houses.iter().filter(fits).map(card).collect();
        let goods = self.economy.goods().into_iter().filter(|g| Menu::fits(text, &[&self.named("good", g)]));
        let goods = self.goods(goods, &mut ids);
        let all = [("chain-houses", houses), ("chain-goods", goods)];
        all.into_iter().filter(|a| !a.1.is_empty()).map(|(t, alone)| Section { title: self.t(t).into(), alone, ..Section::default() }).collect()
    }

    // ---- the tales ----

    /// Leads there. A sawmill makes boards and is made of them: each line has a name of its own.
    fn go(&self, name: &str) -> Id {
        let mut led = self.led.borrow_mut();
        led.push(name.into());
        let n = led.iter().filter(|l| *l == name).count();
        self.menu.id(&if n > 1 { format!("go:{name}~{n}") } else { format!("go:{name}") })
    }

    fn line_of(&self, t: &Thing, text: String, note: String) -> Line {
        Line { id: self.go(&name_of(t)), what: self.mini(t, 1), text: text.into(), note: note.into(), ..Line::default() }
    }

    fn house_line(&self, h: &House) -> Line {
        let what = Mini { pic: self.house_picture(h), sign: None, name: self.house_name(h).into(), count: 1, tall: true };
        Line { id: self.go(&format!("house:{}", h.name)), what, ..Line::default() }
    }

    fn need_lines(&self, n: &Need) -> Vec<Line> {
        let one = |(i, (t, lasts)): (usize, &(Thing, u32))| {
            let line = self.line_of(t, self.several(t, n.count, i > 0), self.whose(self.economy.makers(t)));
            if *lasts < 2 {
                return line;
            }
            let help = format!("{}: {}", self.name(t), self.n("chain-lasts", lasts));
            Line { count: format!("×{lasts}").into(), help: help.into(), ..line }
        };
        n.any.iter().enumerate().map(one).collect()
    }

    /// "3 × boards", "or fish".
    fn several(&self, t: &Thing, count: u32, or: bool) -> String {
        let name = self.name(t);
        let text = if count > 1 { format!("{count} × {name}") } else { name };
        if or { format!("{} {text}", self.t("chain-or")) } else { text }
    }

    fn work(&self, r: &wusel_chains::Recipe) -> Bit {
        let made = |(i, y): (usize, &wusel_chains::Yield)| {
            let line = self.line_of(&y.item, self.several(&y.item, y.count, i > 0 && r.choice), self.whose(self.economy.users(&y.item)));
            let chance = if y.chance < 100 { self.n("chain-chance", y.chance) } else { String::new() };
            Line { count: chance.into(), ..line }
        };
        let how = match r.how {
            How::Inside => String::new(),
            How::Outside => self.t("chain-outside"),
            How::Fields => self.t("chain-fields"),
            How::Below => self.t("chain-below"),
            How::Supplies => self.t("chain-supplies"),
        };
        let time = if r.time > 0 { self.n("chain-time", self.menu.decimal(&seconds(r.time))) } else { String::new() };
        Bit::Work {
            from: r.needs.iter().flat_map(|n| self.need_lines(n)).collect(),
            to: r.makes.iter().enumerate().map(made).collect(),
            note: Menu::line(&[&time, &how]).into(),
        }
    }

    fn house_tale(&self, h: &House) -> Tale {
        let about = self.known.names.get(&format!("about:building:{}", h.name));
        let mut bits: Vec<Bit> = about.map(|t| Bit::Text(t.as_str().into())).into_iter().collect();
        bits.extend(h.recipes.iter().map(|r| self.work(r)));
        if !h.crew.is_empty() {
            bits.push(Bit::Head(self.t("chain-crew").into()));
            let mut lines = Vec::new();
            for w in &h.crew {
                let name = self.named("unit", &w.name);
                let text = if w.count > 1 { format!("{} × {name}", w.count) } else { name };
                let what = Mini { count: 1, ..self.mini(&Thing::unit(&w.name), 1) };
                lines.push(Line { what, text: text.into(), ..Line::default() });
                lines.extend(w.tools.iter().map(|t| self.line_of(&Thing::good(t), String::new(), self.t("chain-tool"))));
            }
            bits.push(Bit::Lines(lines));
        }
        if !h.cost.is_empty() {
            bits.push(Bit::Head(self.t("chain-cost").into()));
            let cost = |(good, n): &(String, u32)| self.line_of(&Thing::good(good), format!("{n} × {}", self.named("good", good)), String::new());
            bits.push(Bit::Lines(h.cost.iter().map(cost).collect()));
        }
        let facts = self.facts(h);
        if !facts.is_empty() {
            bits.push(Bit::Head(self.t("chain-facts").into()));
            bits.extend(facts.into_iter().map(|f| Bit::Text(f.into())));
        }
        let of = |c: &&Chain| c.strands.iter().flatten().any(|s| self.economy.houses[s.house].name == h.name);
        let topics: Vec<String> = self.economy.chains.iter().filter(of).map(|c| self.topic(c)).collect();
        Tale { pic: self.house_picture(h), sign: None, name: self.house_name(h).into(), note: topics.join(" · ").into(), bits }
    }

    /// For the small window in a match ([`Menu::house_sheet`]).
    fn brief_tale(&self, h: &House) -> Tale {
        let mut bits: Vec<Bit> = h.recipes.iter().map(|r| self.work(r)).collect();
        if bits.is_empty() {
            let about = self.known.names.get(&format!("about:building:{}", h.name));
            bits.extend(about.map(|t| Bit::Text(t.as_str().into())));
            bits.extend(self.facts(h).into_iter().map(|f| Bit::Text(f.into())));
        }
        Tale { pic: self.house_picture(h), name: self.house_name(h).into(), bits, ..Tale::default() }
    }

    /// The names of these houses, at most three of them; none if it is not a small window.
    fn whose<'h>(&self, houses: impl Iterator<Item = &'h House>) -> String {
        let mut names: Vec<String> = Vec::new();
        for h in houses.filter(|_| self.brief) {
            let name = self.house_name(h);
            if !names.contains(&name) {
                names.push(name);
            }
        }
        if names.len() > 3 {
            names.truncate(2);
            names.push("…".into());
        }
        names.join(", ")
    }

    fn facts(&self, h: &House) -> Vec<String> {
        let mut out = Vec::new();
        match h.ground {
            Ground::Land => {}
            Ground::Mountain => out.push(self.t("chain-mountain")),
            Ground::Coast => out.push(self.t("chain-coast")),
        }
        out.extend(h.size.map(|s| self.t(match s {
            Size::Small => "chain-small",
            Size::Medium => "chain-medium",
            Size::Big => "chain-big",
        })));
        if h.fields > 1 && !self.brief {
            out.push(self.n("chain-size", h.fields));
        }
        let house = |name: &str| self.named("building", name);
        for f in &h.facts {
            out.push(match f {
                Fact::Beds(n) => self.n("chain-beds", n),
                Fact::Garrison { all, bowmen: 0 } => self.n("chain-garrison", all),
                Fact::Garrison { all, bowmen } => self.menu.tw("chain-garrison-bows", &[("n", &all.to_string()), ("bows", &bowmen.to_string())]),
                Fact::Territory(n) => self.n("chain-territory", n),
                Fact::Radius(n) => self.n("chain-radius", n),
                Fact::Sight(n) => self.n("chain-sight", n),
                Fact::Heals => self.t("chain-heals"),
                Fact::Trains => self.t("chain-trains"),
                Fact::Stores => self.t("chain-stores"),
                Fact::Trades => self.t("chain-trades"),
                Fact::Harbour => self.t("chain-harbour"),
                Fact::Shoots => self.t("chain-shoots"),
                Fact::PriceInMana(n) => self.n("chain-price-mana", n),
                Fact::Ornament => continue,
                Fact::Strength(n) => self.n("chain-ornament", self.menu.decimal(&format!("{}.{}", n / 10, n % 10))),
                Fact::From(x) => self.menu.tw("chain-from", &[("name", &house(x))]),
                Fact::Into(x) => self.menu.tw("chain-into", &[("name", &house(x))]),
                Fact::NotBuilt => self.t("chain-not-built"),
            });
        }
        out
    }

    fn thing_tale(&self, t: &Thing) -> Tale {
        let e = self.economy;
        let mut bits = Vec::new();
        let mut part = |key: &str, houses: Vec<&House>| {
            if !houses.is_empty() {
                bits.push(Bit::Head(self.t(key).into()));
                bits.push(Bit::Lines(houses.into_iter().map(|h| self.house_line(h)).collect()));
            }
        };
        part("chain-made-by", e.makers(t).collect());
        part("chain-used-by", e.users(t).collect());
        if let Some(g) = t.as_good() {
            part("chain-tool-of", e.tool_of(g).collect());
            if e.builds_with(g) {
                bits.push(Bit::Text(self.t("chain-builds").into()));
            }
        }
        let look = self.mini(t, 1);
        Tale { pic: look.pic, sign: look.sign, name: look.name, note: "".into(), bits }
    }

    /// `first`: where nothing is chosen.
    fn tale(&self, first: &str) -> Tale {
        let subject = Some(self.subject()).filter(|s| !s.is_empty()).unwrap_or(first);
        let house = |name: &str| self.economy.house(name);
        match (subject.strip_prefix("house:").and_then(house), thing_of(subject)) {
            (Some(h), _) => self.house_tale(h),
            (_, Some(t)) => self.thing_tale(&t),
            // the first of all
            _ => self.first().map_or_else(Tale::default, |h| self.house_tale(h)),
        }
    }

    fn first(&self) -> Option<&House> {
        let mut steps = self.economy.chains.iter().flat_map(|c| c.strands.iter().flatten()).filter(|s| !s.short);
        steps.next().map(|s| &self.economy.houses[s.house])
    }
}

/// Names for things that stand on the page several times.
#[derive(Default)]
struct Ids(usize);

impl Ids {
    fn next(&mut self, name: &str) -> String {
        self.0 += 1;
        format!("{name}~{}", self.0)
    }
}

impl Menu {
    /// Those the page can show.
    fn chain_tribes(&self) -> Vec<Tribe> {
        let c = &self.world.chains;
        if !c.tribes.is_empty() {
            return c.tribes.clone();
        }
        let of = |game: GameId| {
            let dark = (game == GameId::S4).then_some(DARK_TRIBE);
            game.all_tribes().map(move |number| Tribe { game, number }).chain(dark)
        };
        // (the menu of one original game has only its own)
        GameId::ALL.into_iter().filter(|g| self.world.installed(tag(*g)) && self.shows(*g)).flat_map(of).collect()
    }

    fn chain_tribe(&self) -> Option<Tribe> {
        let all = self.chain_tribes();
        let chosen = self.at.chains.tribe.filter(|t| all.contains(t));
        // in a match the player's own, else one of the newest Settlers
        let newest = || {
            let of = |g: GameId| all.iter().copied().find(|t| t.game == g);
            if self.world.chains.tribes.is_empty() { [GameId::S4, GameId::S3, GameId::S2, GameId::S1].into_iter().find_map(of) } else { None }
        };
        chosen.or_else(newest).or(all.first().copied())
    }

    /// Before the page is made: the rules may be others than the last time.
    pub(crate) fn ask_economy(&mut self) {
        if let Some(t) = self.chain_tribe() {
            self.out(Out::Economy(t));
        }
    }

    fn economy_of(&self, tribe: Tribe) -> Option<&Known> {
        self.world.chains.known.iter().find(|k| k.tribe == tribe)
    }

    /// Everything about `house:MILL` or `thing:good:FLOUR` in the player's own tribe.
    pub(crate) fn chain_tale(&self, subject: &str) -> Option<Tale> {
        let shop = self.own_shop()?;
        match (subject.strip_prefix("house:"), thing_of(subject)) {
            (Some(h), _) => shop.economy.house(h).map(|h| shop.house_tale(h)),
            (_, Some(t)) => Some(shop.thing_tale(&t)),
            _ => None,
        }
    }

    /// Beside `at`, a building's window in the match (in pixels): what this house needs and makes, and
    /// one button to all chains. Those at once where there is nothing to say about it.
    pub fn open_house(&mut self, ui: &mut Ui, house: &str, at: Rect) {
        let of = format!("house:{house}");
        if self.house_sheet(&of).is_none() {
            let tribe = self.world.chains.tribes.first().copied();
            return self.open_chains(ui, tribe, Some(house));
        }
        self.open(ui, BESIDE);
        self.over(ui, None, Place::Beside(at), Over::House(of));
    }

    /// The window of [`Self::open_house`] goes beside `at` and tells of this house from now on;
    /// `None`: still of the same. False: nobody has it open, or there is nothing to say about the house.
    pub fn follow_house(&mut self, ui: &mut Ui, house: Option<&str>, at: Rect) -> bool {
        let Some(n) = self.sheets.iter().position(|s| matches!(s.over, Over::House(_))) else { return false };
        if let Some(house) = house {
            let of = format!("house:{house}");
            if self.house_sheet(&of).is_none() {
                return false;
            }
            self.sheets[n].over = Over::House(of);
            self.refresh(ui);
        }
        ui.place_sheet(self.sheets[n].id, Place::Beside(at), house.is_some());
        true
    }

    /// Where that window is.
    pub fn house_window(&self, ui: &Ui) -> Option<Rect> {
        ui.sheet_rect(self.sheets.iter().find(|s| matches!(s.over, Over::House(_)))?.id)
    }

    /// Only what somebody in the middle of a match asks: who brings what, what is made of it, how
    /// long that takes and who gets it.
    pub(crate) fn house_sheet(&self, subject: &str) -> Option<Page> {
        let shop = Shop { brief: true, ..self.own_shop()? };
        let mut t = match (subject.strip_prefix("house:"), thing_of(subject)) {
            (Some(h), _) => shop.brief_tale(shop.economy.house(h)?),
            (_, Some(t)) => shop.thing_tale(&t),
            _ => return None,
        };
        let name = std::mem::take(&mut t.name);
        let mut p = Page::new("house", "house", &name);
        let look = (t.pic.take(), t.sign.take());
        if look != (None, None) {
            let node = move |_: &Room| match look {
                (Some(p), _) => chain::whole(p, 100.0).width(Len::Units(100.0)).height(Len::Units(72.0)),
                (None, s) => sign(s.unwrap_or(Sign::House), 56.0),
            };
            p = p.with("head", Body::Own(Rc::new(node)));
        }
        let all = Items::new("house-act", vec![self.small("all-chains", "all-chains", None)]);
        let first = t.first().unwrap_or_else(|| id("all-chains"));
        Some(p.with("story", Body::Own(Rc::new(move |room: &Room| chain::tale(&t, room)))).with("act", Body::Items(all)).first(first))
    }

    /// Lines that lead to these houses of a tribe; those it does not have are left out.
    pub(crate) fn lines_of_houses(&self, tribe: Tribe, houses: &[&str]) -> Vec<Line> {
        let known = self.economy_of(tribe).and_then(|k| Some((k, k.economy.as_deref()?)));
        let Some((known, economy)) = known else { return Vec::new() };
        let shop = Shop { menu: self, tribe, known, economy, led: RefCell::default(), brief: true };
        let of = |h: &&str| economy.houses.iter().find(|x| crate::book::is_house(h, &x.name));
        houses.iter().filter_map(of).map(|h| shop.house_line(h)).collect()
    }

    /// The house of the player's own tribe that is called this: what it is here.
    pub(crate) fn house_called(&self, name: &str) -> Option<String> {
        let shop = self.own_shop()?;
        let name = name.trim().to_lowercase();
        let house = shop.economy.houses.iter().find(|h| shop.house_name(h).trim().to_lowercase() == name)?;
        Some(format!("house:{}", house.name))
    }

    /// What the player's own tribe is shown with.
    fn own_shop(&self) -> Option<Shop<'_>> {
        let tribe = self.world.chains.tribes.first().copied()?;
        let known = self.economy_of(tribe)?;
        Some(Shop { menu: self, tribe, known, economy: known.economy.as_deref()?, led: RefCell::default(), brief: false })
    }

    /// The houses and goods of the player's own tribe that these words are about: what they are here,
    /// their names and pictures.
    pub(crate) fn chain_hits(&self, text: &str) -> Vec<(Rc<str>, Rc<str>, Option<wusel_ui::draw::Pic>)> {
        let Some(shop) = self.own_shop() else { return Vec::new() };
        shop.found(text).into_iter().flat_map(|s| s.alone).map(|c| (c.of, c.name, c.pic)).collect()
    }

    /// Go to the page, to `house:MILL` or `thing:good:FLOUR`.
    pub(crate) fn to_chains(&mut self, ui: &mut Ui, subject: &str) {
        let tribe = self.world.chains.tribes.first().copied();
        self.at.chains = Shown { tribe, list: List { chosen: plain(subject).into(), ..List::default() } };
        self.open(ui, "chains");
    }

    /// Go to the page, to this house if one is named: "where does this belong?"
    pub fn open_chains(&mut self, ui: &mut Ui, tribe: Option<Tribe>, house: Option<&str>) {
        self.at.chains = Shown { tribe, list: List { chosen: house.map_or(String::new(), |h| format!("house:{h}")), ..List::default() } };
        self.open(ui, "chains");
    }

    pub(crate) fn chains(&self) -> Page {
        let shown = &self.at.chains;
        let mut p = Page::new("chains", "chains", &self.t("chains"));
        let Some(tribe) = self.chain_tribe() else { return p.with("story", self.empty("chains-none", "chains-none-text")) };
        let tribes = self.chain_tribes();
        let name = |t: Tribe| {
            let name = self.tribe_name(t);
            // (there are Romans in several games)
            if t.is_adopted() { format!("{name} ({})", badge(tag(t.home().game))) } else { name }
        };
        p = p.note(&name(tribe));
        match self.economy_of(tribe).map(|k| (k, k.economy.as_deref())) {
            None => p = p.with("story", self.empty("chains-coming", "chains-coming-text")),
            Some((_, None)) => p = p.with("story", self.empty("chains-none", "chains-none-text")),
            Some((known, Some(economy))) => {
                let shop = Shop { menu: self, tribe, known, economy, led: RefCell::default(), brief: false };
                let text = shown.list.text.trim();
                let all = if text.is_empty() { shop.sections() } else { shop.found(text) };
                if all.is_empty() {
                    p = p.with("story", self.empty("no-hits", "no-hits-text"));
                } else {
                    let first = all.iter().flat_map(|s| s.strands.iter().flatten().map(|c| &c.card).chain(&s.alone)).find(|c| !c.short || !text.is_empty());
                    let tale = shop.tale(first.map_or("", |c| &c.of));
                    let first = match shown.list.chosen.strip_prefix("house:") {
                        Some(h) if economy.house(plain(h)).is_some() => id(&format!("house:{}", plain(h))),
                        _ => first.map_or(Id::NONE, |c| c.id),
                    };
                    let main = Body::Own(Rc::new(move |room: &Room| chain::sections(id("chains-all"), &all, room)));
                    p = p.with("main", main).with("story", Body::Own(Rc::new(move |room: &Room| chain::tale(&tale, room)))).first(first);
                    // (what is pointed at says its name there and not over its neighbours)
                    p = p.with("help", Body::Explain(2));
                }
            }
        }
        let games = Menu::games_of(&tribes);
        if games.len() > 1 {
            let names = games.iter().map(|g| badge(tag(*g)).to_string()).collect();
            let at = games.iter().position(|g| *g == tribe.game).unwrap_or(0);
            p = p.with("game", Body::Pick(Pick { tabs: true, ..self.pick("game", "", names, at) }));
        }
        let of_game: Vec<Tribe> = tribes.iter().copied().filter(|t| t.game == tribe.game).collect();
        if of_game.len() > 1 {
            let names = of_game.iter().map(|t| name(*t).into()).collect();
            let value = Value::Choice { names, at: of_game.iter().position(|t| *t == tribe).unwrap_or(0) };
            let entry = Entry::new(self.id("tribe"), &self.t("col-tribe"), &self.t("chains-tribe-help"), value);
            p = p.with("tribe", Body::Options(vec![entry].into()));
        }
        p.with("search", self.search("search", &shown.list.text, "search"))
    }

    /// Where the tale of what is chosen begins.
    fn first_line(&self) -> Option<Id> {
        let tribe = self.chain_tribe()?;
        let known = self.economy_of(tribe)?;
        let shop = Shop { menu: self, tribe, known, economy: known.economy.as_deref()?, led: RefCell::default(), brief: false };
        shop.tale("").first()
    }

    fn games_of(all: &[Tribe]) -> Vec<GameId> {
        GameId::ALL.into_iter().filter(|g| all.iter().any(|t| t.game == *g)).collect()
    }

    fn show_tribe(&mut self, tribe: Option<Tribe>) {
        let text = std::mem::take(&mut self.at.chains.list.text);
        self.at.chains = Shown { tribe, list: List { text, ..List::default() } };
        self.ask_economy();
    }

    pub(crate) fn on_chains(&mut self, ui: &mut Ui, e: &Event, name: &str) {
        let all = self.chain_tribes();
        match (&e.what, name) {
            (What::Choose(n), "game") => {
                let game = Menu::games_of(&all).get(*n).copied();
                self.show_tribe(all.into_iter().find(|t| Some(t.game) == game));
            }
            (What::Choose(n), "tribe") => {
                let game = self.chain_tribe().map(|t| t.game);
                self.show_tribe(all.into_iter().filter(|t| Some(t.game) == game).nth(*n));
            }
            (What::Text(t), "search") => {
                // the first hit is what it is about now
                let l = &mut self.at.chains.list;
                (l.text, l.chosen, l.seen) = (t.clone(), String::new(), String::new());
            }
            (What::Press, _) if self.at.is_row(name) => {
                let there = ui.rect(TALE).is_some();
                let l = &mut self.at.chains.list;
                (l.chosen, l.seen) = (name.into(), String::new());
                if !there {
                    self.over(ui, None, Place::Center, Over::Behind("story".into()));
                }
            }
            (What::Press, _) if name.starts_with("go:") => {
                let l = &mut self.at.chains.list;
                (l.chosen, l.seen) = (plain(&name[3..]).into(), String::new());
                self.refresh(ui);
                if e.page == id("chains") {
                    // and to its place in the chains
                    ui.focus(e.seat, plain(&name[3..]), 0);
                } else if let Some(first) = self.first_line() {
                    // a sheet lies over them, which begins at its top again
                    ui.focus(e.seat, first, 0);
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_of_things() {
        for t in [Thing::good("GOOD_LOG"), Thing::unit("BEARER"), Thing::Nature(Nature::Tree), Thing::Mana] {
            assert_eq!(thing_of(&name_of(&t)), Some(t.clone()));
            assert_eq!(thing_of(plain(&Ids(3).next(&name_of(&t)))), Some(t));
        }
        assert_eq!(thing_of("house:MILL"), None);
    }

    #[test]
    fn times() {
        assert_eq!([500, 12_340, 20_000, 65_400].map(seconds), ["0.5", "12.3", "20", "65"]);
    }
}
