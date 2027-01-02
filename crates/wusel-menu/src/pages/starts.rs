// SPDX-License-Identifier: GPL-3.0-or-later

//! Where people begin, set before the match on the picture of the map: a place for everybody, and
//! the areas of the teams. The rules of it are in `wusel_match::starts`.

use crate::{
    menu::{Menu, color},
    out::Out,
    words::plain,
    world::*,
};
use std::rc::Rc;
use wusel_catalog::Layout;
use wusel_match::{
    setup::Setup,
    starts::{Area, Kind as How, No, Node as Spot, Rect},
};
use wusel_ui::{
    draw::{Color, faded},
    node::{Field, Mark, Plot, Sign, plot},
    page::*,
    ui::{Event, Grip, Ui, What},
};

/// What the pointer sets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Hand {
    Place(u8),
    Area(u8),
}

/// What is held. Points are columns and rows.
#[derive(Clone, Copy, Debug)]
enum Doing {
    Place { player: u8, before: Option<Spot> },
    /// From this corner to the pointer; `None`: it is new.
    Size { area: usize, corner: (f32, f32), before: Option<Area> },
    Move { area: usize, from: (f32, f32), before: Area },
}

#[derive(Default)]
pub struct Starts {
    hand: Option<Hand>,
    doing: Option<Doing>,
    over: Option<Spot>,
    /// Somebody has drawn: no area comes or goes by itself.
    own: bool,
    /// The land has been asked for.
    asked: bool,
    /// Why there is none.
    failed: Option<String>,
}

/// How near to a disc or a corner counts, in heights of the picture.
const NEAR: f32 = 0.035;
/// Areas have at least so many nodes on each side.
const LEAST: u16 = 4;

/// Teams with somebody in them who can begin elsewhere. Whoever has no team is one alone, with a
/// number of its own (`Setup::teams`).
fn teams(s: &Setup) -> Vec<u8> {
    let of = s.teams();
    let mut all: Vec<u8> = s.players().into_iter().filter(|n| s.chooses_start(*n)).map(|n| of[usize::from(n) - 1]).collect();
    all.sort_unstable();
    all.dedup();
    all
}

/// The first player of a team.
fn first_of(s: &Setup, team: u8) -> Option<u8> {
    let of = s.teams();
    s.players().into_iter().find(|n| of[usize::from(*n) - 1] == team)
}

fn team_color(s: &Setup, team: u8) -> Color {
    color(first_of(s, team).and_then(|n| s.place(n)).map_or(team, |p| p.color))
}

fn layout(s: &Setup, land: &Land) -> Layout {
    Layout::new(s.map.game, land.spots.width, land.spots.height)
}

/// A rectangle with these two corners, in nodes.
fn between(l: &Layout, land: &Land, a: (f32, f32), b: (f32, f32)) -> Rect {
    let side = |a: f32, b: f32, most: u16| {
        let (from, to) = (a.min(b).round() as i32, a.max(b).round() as i32);
        if l.wraps() {
            let size = (to - from + 1).clamp(1, most.into());
            (from.rem_euclid(most.into()) as u16, size as u16)
        } else {
            let from = from.clamp(0, i32::from(most) - 1);
            (from as u16, (to.clamp(from, i32::from(most) - 1) - from + 1) as u16)
        }
    };
    let ((left, width), (top, height)) = (side(a.0, b.0, land.spots.width), side(a.1, b.1, land.spots.height));
    Rect { left, top, width, height }
}

impl Menu {
    /// Whether it matters for this match where people begin.
    pub(crate) fn starts_open(&self) -> bool {
        self.world.setup.as_ref().is_some_and(|s| !s.campaign && s.starts.kind != How::Map)
    }

    /// After every change of the match: the land is asked for when it is needed, and areas follow
    /// the teams until somebody draws their own.
    pub(crate) fn mend_starts(&mut self, before: &Setup) {
        let Some(s) = self.world.setup.as_mut() else { return };
        if s.campaign || s.starts.kind == How::Map {
            return;
        }
        let Some(land) = &self.world.land else {
            if !std::mem::replace(&mut self.at.starts.asked, true) {
                self.out(Out::Land);
            }
            return;
        };
        if s.starts.kind == How::Areas && !self.at.starts.own && (s.starts.areas.is_empty() || teams(s) != teams(before)) {
            s.suggest_areas(&land.spots);
        }
    }

    /// Another map is open, or the same as often as it was not before.
    pub fn forget_land(&mut self) {
        self.world.land = None;
        self.at.starts = Starts::default();
    }

    pub(crate) fn areas_drawn(&self) -> bool {
        self.at.starts.own
    }

    pub(crate) fn areas_are_drawn(&mut self, own: bool) {
        self.at.starts.own = own;
    }

    /// The land that `Out::Land` asked for.
    pub fn land(&mut self, ui: &mut Ui, land: Result<Land, String>) {
        match land {
            Ok(l) => {
                self.world.land = Some(l);
                self.change(|_| {});
            }
            Err(why) => self.at.starts.failed = Some(why),
        }
        self.refresh(ui);
    }

    /// Why a place is not allowed, in words.
    pub(crate) fn no_start(&self, s: &Setup, why: No) -> String {
        match why {
            No::Room => self.t("starts-no-room"),
            No::Area => self.t("starts-no-area"),
            No::Near(0) => self.t("starts-near-secret"),
            No::Near(n) => self.tw("starts-near", &[("name", &self.who_at(s, n))]),
        }
    }

    /// The people at a place, or the computer player.
    pub(crate) fn who_at(&self, s: &Setup, n: u8) -> String {
        let names: Vec<&str> = s.at(n).map(|p| p.name.as_str()).collect();
        match s.place(n).and_then(|p| p.computer.as_ref()) {
            _ if !names.is_empty() => names.join(" + "),
            Some(c) => self.computer_name(c),
            None => self.tw("player-number", &[("n", &n.to_string())]),
        }
    }

    /// What is in the way of a match with places set beforehand.
    pub(crate) fn wrong_start(&self, s: &Setup) -> Option<String> {
        // the land need not be known to begin anywhere on it: people see it then
        let set = s.places.iter().any(|p| p.at.is_some()) || s.starts.kind == How::Areas && !self.at.starts.own;
        if !self.starts_open() || !set {
            return None;
        }
        if let Some(why) = &self.at.starts.failed {
            return Some(why.clone());
        }
        let Some(land) = &self.world.land else { return Some(self.t("map-reading")) };
        s.players().into_iter().find_map(|n| {
            let why = s.may_start(&land.spots, n, s.place(n)?.at?).err()?;
            Some(self.tw("starts-wrong", &[("name", &self.who_at(s, n)), ("why", &self.no_start(s, why))]))
        })
    }

    /// The name of a team, or of the player who is one alone.
    fn area_name(&self, s: &Setup, team: u8) -> String {
        match first_of(s, team).filter(|n| s.place(*n).is_some_and(|p| p.team == 0)) {
            Some(n) => self.who_at(s, n),
            None => self.team_name(team),
        }
    }

    // ---- the page ----

    fn hands(&self, s: &Setup) -> Vec<Hand> {
        let areas = teams(s).into_iter().filter(|_| s.starts.kind == How::Areas).map(Hand::Area);
        areas.chain(s.players().into_iter().filter(|n| s.chooses_start(*n)).map(Hand::Place)).collect()
    }

    fn hand(&self, s: &Setup) -> Option<Hand> {
        let all = self.hands(s);
        self.at.starts.hand.filter(|h| all.contains(h)).or_else(|| all.first().copied())
    }

    fn hand_item(&self, s: &Setup, h: Hand) -> Item {
        let set = |on: bool| self.t(if on { "starts-set" } else { "starts-open" });
        match h {
            Hand::Area(t) => {
                let there = s.starts.areas.iter().filter(|a| a.team == t).count();
                let name = self.tw("starts-area", &[("team", &self.area_name(s, t))]);
                let note = if there > 1 { format!("{} ({there})", set(true)) } else { set(there > 0) };
                let pic = first_of(s, t).and_then(|n| s.place(n)).map_or(t, |p| p.color);
                Item { note: note.into(), pic: Some(plate(pic)), help: self.t("starts-area-help").into(), ..Item::new(self.id(&format!("area:{t}")), &name) }
            }
            Hand::Place(n) => {
                let p = s.place(n);
                let note = set(p.is_some_and(|p| p.at.is_some())).into();
                let pic = Some(plate(p.map_or(0, |p| p.color)));
                Item { note, pic, help: self.t("starts-place-help").into(), ..Item::new(self.id(&format!("at:{n}")), &format!("{n}  {}", self.who_at(s, n))) }
            }
        }
    }

    /// The picture with everything on it.
    fn starts_plot(&self, s: &Setup) -> Plot {
        let Some(land) = &self.world.land else { return Plot::default() };
        let (l, st, hand) = (layout(s, land), &self.at.starts, self.hand(s));
        let mut out = Plot { pic: self.pic(Picture::Land(land.picture)), ratio: l.aspect(), ..Plot::default() };
        if s.starts.kind == How::Map {
            return out;
        }
        if s.starts.kind == How::Areas {
            for a in &s.starts.areas {
                let r = a.rect;
                let (color, chosen) = (team_color(s, a.team), hand == Some(Hand::Area(a.team)));
                for (n, corners) in l.corners(r.left, r.top, r.width, r.height).into_iter().enumerate() {
                    let text = if n == 0 { self.area_name(s, a.team) } else { String::new() };
                    out.fields.push(Field { corners, color, text: text.into(), chosen, handles: chosen && self.world.host(), hollow: false });
                }
            }
        }
        let mark = |n: u8, at: Spot, chosen: bool| {
            let c = color(s.place(n).map_or(0, |p| p.color));
            let wrong = s.may_start(&land.spots, n, at).is_err();
            Mark { at: l.seen(at), color: c, text: n.to_string().into(), chosen, wrong }
        };
        for n in s.players() {
            if let Some(at) = s.place(n).and_then(|p| p.at) {
                out.discs.push(mark(n, at, hand == Some(Hand::Place(n))));
            }
        }
        // where it would come to stand (the note says who; a number would lie over the others)
        if let (Some(Hand::Place(n)), Some(at), None, true) = (hand, st.over, st.doing, self.world.host()) {
            let m = mark(n, at, false);
            out.discs.push(Mark { color: faded(m.color, 0.6), text: "".into(), ..m });
        }
        out
    }

    /// What the page says about what somebody points at.
    fn starts_note(&self, s: &Setup) -> String {
        let st = &self.at.starts;
        if let Some(why) = &st.failed {
            return why.clone();
        }
        let Some(land) = &self.world.land else { return self.t("map-reading") };
        if s.starts.kind == How::Map {
            return self.t("starts-map");
        }
        if let Some(Doing::Size { area, .. } | Doing::Move { area, .. }) = st.doing
            && let Some(a) = s.starts.areas.get(area)
        {
            return format!("{}: {} × {}", self.area_name(s, a.team), a.rect.width, a.rect.height);
        }
        if let (Some(Hand::Place(n)), Some(at)) = (self.hand(s), st.over) {
            let what = match s.may_start(&land.spots, n, at) {
                Ok(()) => self.t("starts-room"),
                Err(why) => self.no_start(s, why),
            };
            return format!("{}: {what}", self.who_at(s, n));
        }
        self.t(if s.starts.choose { "starts-later" } else { "starts-now" })
    }

    pub(crate) fn starts(&self) -> Page {
        let title = self.t("starts");
        let mut p = Page::new("starts", "starts", &title);
        let Some(s) = self.world.setup.as_ref().filter(|s| !s.campaign) else {
            return p.with("story", Body::Story { title: title.into(), text: plain(&self.t("map-reading")).into(), pic: None });
        };
        let host = self.world.host();
        p = p.note(&self.starts_note(s));
        let (id, help) = (self.id("land"), self.t(if host { "starts-land-help" } else { "host-decides" }));
        let picture = self.starts_plot(s);
        p = p.with("main", Body::Own(Rc::new(move |_| plot(id, picture.clone()).help(&help).fill())));
        let all = if s.starts.kind == How::Map { Vec::new() } else { self.hands(s) };
        if !all.is_empty() {
            let chosen = self.hand(s).and_then(|h| all.iter().position(|x| *x == h));
            let items = all.into_iter().map(|h| self.hand_item(s, h)).collect();
            p = p.with("hand", Body::Items(Items { chosen, ..Items::new("starts-hand", items) }));
        }
        let rules = self.world.options.iter().filter(|o| o.lobby && o.key.starts_with("start_") && self.fits_game(o, tag(s.rules())));
        let rules: Vec<Entry> = rules
            // the others say nothing about the places of the map
            .filter(|o| o.key == "start_kind" || s.starts.kind != How::Map)
            .map(|o| {
                let value = s.options.iter().find(|v| v.0 == o.key).map_or_else(|| self.option_value(o), |v| v.1);
                Entry { off: !host || o.off.is_some(), ..self.option_entry(o, value) }
            })
            .collect();
        if !rules.is_empty() {
            p = p.with("rules", Body::Options(rules.into()));
        }
        p = p.with("act", Body::Items(Items::new("starts-act", vec![self.main("done", "starts-done", Some(Sign::Check))])));
        if host && s.starts.kind != How::Map && self.world.land.is_some() {
            let mut more = Vec::new();
            if s.starts.kind == How::Areas {
                more.push(self.small("suggest", "starts-suggest", Some(Sign::Dice)));
            }
            more.push(self.small("settle", "starts-settle", Some(Sign::Flag)));
            if !s.starts.areas.is_empty() || s.places.iter().any(|p| p.at.is_some()) {
                more.push(self.small("clear", "starts-clear", Some(Sign::Cross)));
            }
            p = p.with("more", self.small_items("starts-more", more));
        }
        p.with("help", Body::Explain(2)).first("land")
    }

    pub(crate) fn on_starts(&mut self, ui: &mut Ui, e: &Event, name: &str) {
        let host = self.world.host();
        match (&e.what, name) {
            (What::Point { at, grip }, "land") if host => self.point_at_land(ui, *at, *grip),
            (What::More, "land") if host => self.take_away(),
            (What::Press, "done") => self.back(ui),
            (What::Press, "suggest") if host => {
                self.at.starts.own = false;
                self.with_land(|s, land| s.suggest_areas(&land.spots));
            }
            (What::Press, "settle") if host => {
                let seed = self.chance();
                let mut failed = None;
                self.with_land(|s, land| {
                    s.places.iter_mut().for_each(|p| p.at = None);
                    failed = s.settle(&land.spots, seed).err();
                });
                if let Some(why) = failed {
                    ui.notify(&why, 4.0);
                }
            }
            (What::Press, "clear") if host => {
                self.at.starts.own = true;
                self.change(|s| {
                    s.starts.areas.clear();
                    s.places.iter_mut().for_each(|p| p.at = None);
                });
            }
            (What::Press, _) if name.starts_with("at:") || name.starts_with("area:") => {
                let n = name.split_once(':').and_then(|n| n.1.parse().ok()).unwrap_or(0);
                self.at.starts.hand = Some(if name.starts_with("at:") { Hand::Place(n) } else { Hand::Area(n) });
            }
            _ if name.starts_with("opt:") => self.option_of_match(&name[4..], &e.what),
            _ => _ = self.follow(ui, e, name),
        }
    }

    /// A change that needs to know the land.
    fn with_land(&mut self, f: impl FnOnce(&mut Setup, &Land)) {
        let Some(land) = self.world.land.clone() else { return };
        self.change(|s| f(s, &land));
    }

    /// The disc or area under a point of the picture.
    fn at_point(&self, at: (f32, f32)) -> Option<Hand> {
        let (s, land) = (self.world.setup.as_ref()?, self.world.land.as_ref()?);
        let l = layout(s, land);
        let far = |p: (f32, f32)| ((p.0 - at.0) * l.aspect()).hypot(p.1 - at.1);
        let discs = s.players().into_iter().filter_map(|n| Some((far(l.seen(s.place(n)?.at?)), n)));
        discs.filter(|d| d.0 < NEAR).min_by(|a, b| a.0.total_cmp(&b.0)).map(|d| Hand::Place(d.1))
    }

    fn point_at_land(&mut self, ui: &mut Ui, at: (f32, f32), grip: Grip) {
        let (Some(s), Some(land)) = (self.world.setup.clone(), self.world.land.clone()) else { return };
        if s.starts.kind == How::Map {
            return;
        }
        let l = layout(&s, &land);
        let (here, node) = (l.point(at), l.node(at));
        self.at.starts.over = node;
        match grip {
            Grip::Over => {}
            Grip::Down => {
                if let Some(h) = self.at_point(at) {
                    self.at.starts.hand = Some(h);
                }
                match self.hand(&s) {
                    Some(Hand::Place(player)) => {
                        self.at.starts.doing = Some(Doing::Place { player, before: s.place(player).and_then(|p| p.at) });
                        self.hold_place(player, node);
                    }
                    Some(Hand::Area(team)) => {
                        let doing = self.take_area(&s, &l, team, at, here);
                        self.at.starts.doing = Some(doing);
                        self.hold_area(&l, &land, doing, here);
                    }
                    None => {}
                }
            }
            Grip::Move => match self.at.starts.doing {
                Some(Doing::Place { player, .. }) => self.hold_place(player, node),
                Some(d) => self.hold_area(&l, &land, d, here),
                None => {}
            },
            Grip::Up => match self.at.starts.doing.take() {
                Some(Doing::Place { player, before }) => self.drop_place(ui, &land, player, before),
                Some(Doing::Size { area, before, .. }) => {
                    self.at.starts.own = true;
                    // a tap is no area
                    self.change(|s| {
                        let small = s.starts.areas.get(area).is_some_and(|a| a.rect.width < LEAST || a.rect.height < LEAST);
                        match before {
                            Some(b) if small => s.starts.areas[area] = b,
                            None if small => _ = s.starts.areas.remove(area),
                            _ => {}
                        }
                    });
                }
                Some(Doing::Move { .. }) => self.at.starts.own = true,
                None => {}
            },
            Grip::Cancel => {
                let doing = self.at.starts.doing.take();
                self.change(|s| match doing {
                    Some(Doing::Place { player, before }) => _ = s.place_mut(player).map(|p| p.at = before),
                    Some(Doing::Size { area, before: Some(b), .. } | Doing::Move { area, before: b, .. }) => _ = s.starts.areas.get_mut(area).map(|a| *a = b),
                    Some(Doing::Size { area, before: None, .. }) if area < s.starts.areas.len() => _ = s.starts.areas.remove(area),
                    _ => {}
                });
            }
        }
    }

    fn hold_place(&mut self, player: u8, at: Option<Spot>) {
        let Some(at) = at else { return };
        self.change(|s| _ = s.place_mut(player).map(|p| p.at = Some(at)));
    }

    /// Where there is no room the nearest place counts, if it is near enough to be what was meant.
    fn drop_place(&mut self, ui: &mut Ui, land: &Land, player: u8, before: Option<Spot>) {
        let Some(s) = self.world.setup.as_ref() else { return };
        let Some(at) = s.place(player).and_then(|p| p.at) else { return };
        let Err(why) = s.may_start(&land.spots, player, at) else {
            // the next one who has none
            let all = s.players();
            let from = all.iter().position(|n| *n == player).map_or(0, |i| i + 1);
            let open = |n: &&u8| s.place(**n).is_some_and(|p| p.at.is_none());
            if let Some(n) = all[from..].iter().chain(&all[..from]).find(open).copied().filter(|_| before.is_none()) {
                self.at.starts.hand = Some(Hand::Place(n));
            }
            return;
        };
        let l = layout(s, land);
        let (a, near) = (l.seen(at), s.nearest_start(&land.spots, player, at));
        let near = near.filter(|n| {
            let b = l.seen(*n);
            ((a.0 - b.0) * l.aspect()).hypot(a.1 - b.1) < 2.0 * NEAR
        });
        if near.is_none() {
            ui.notify(&self.no_start(s, why), 3.0);
        }
        self.change(|s| _ = s.place_mut(player).map(|p| p.at = near.or(before)));
    }

    /// What a press does to the areas of a team: take a corner, take all of one, begin a new one.
    fn take_area(&mut self, s: &Setup, l: &Layout, team: u8, at: (f32, f32), here: (f32, f32)) -> Doing {
        let own = |a: &&(usize, Area)| a.1.team == team;
        let all: Vec<(usize, Area)> = s.starts.areas.iter().copied().enumerate().collect();
        let far = |p: (f32, f32)| ((p.0 - at.0) * l.aspect()).hypot(p.1 - at.1);
        for (n, a) in all.iter().filter(own) {
            let r = a.rect;
            for c in l.corners(r.left, r.top, r.width, r.height) {
                if let Some(i) = (0..4).filter(|i| far(c[*i]) < NEAR).min_by(|a, b| far(c[*a]).total_cmp(&far(c[*b]))) {
                    // the other end stays; it lies half a node inside
                    let (x, y) = l.point(c[(i + 2) % 4]);
                    let corner = (if i == 0 || i == 3 { x - 0.5 } else { x + 0.5 }, if i < 2 { y - 0.5 } else { y + 0.5 });
                    return Doing::Size { area: *n, corner, before: Some(*a) };
                }
            }
        }
        // the own ones first
        for (n, a) in all.iter().filter(own).chain(all.iter().filter(|a| !own(a))) {
            if let (Some(land), Some(node)) = (&self.world.land, l.node(at))
                && land.spots.inside(&a.rect, node)
            {
                self.at.starts.hand = Some(Hand::Area(a.team));
                return Doing::Move { area: *n, from: here, before: *a };
            }
        }
        self.change(|s| s.starts.areas.push(Area { team, rect: Rect { width: 1, height: 1, ..Rect::default() } }));
        Doing::Size { area: s.starts.areas.len(), corner: here, before: None }
    }

    fn hold_area(&mut self, l: &Layout, land: &Land, doing: Doing, here: (f32, f32)) {
        let (area, rect) = match doing {
            Doing::Size { area, corner, .. } => (area, between(l, land, corner, here)),
            Doing::Move { area, from, before } => {
                let r = before.rect;
                let step = |from: f32, to: f32, at: u16, size: u16, all: u16| {
                    let to = i32::from(at) + (to - from).round() as i32;
                    if l.wraps() { to.rem_euclid(all.into()) as u16 } else { to.clamp(0, i32::from(all.saturating_sub(size))) as u16 }
                };
                let left = step(from.0, here.0, r.left, r.width, land.spots.width);
                (area, Rect { left, top: step(from.1, here.1, r.top, r.height, land.spots.height), ..r })
            }
            Doing::Place { .. } => return,
        };
        self.change(|s| _ = s.starts.areas.get_mut(area).map(|a| a.rect = rect));
    }

    /// "Details" at a place: it is empty again.
    fn take_away(&mut self) {
        let (Some(s), Some(land), Some(at)) = (&self.world.setup, &self.world.land, self.at.starts.over) else { return };
        let l = layout(s, land);
        if let Some(Hand::Place(n)) = self.at_point(l.seen(at)) {
            return self.change(|s| _ = s.place_mut(n).map(|p| p.at = None));
        }
        if let Some(n) = s.starts.areas.iter().rposition(|a| land.spots.inside(&a.rect, at)) {
            self.at.starts.own = true;
            self.change(|s| _ = s.starts.areas.remove(n));
        }
    }
}

/// The plain picture of a player's colour (`Menu::take_pictures`).
fn plate(n: u8) -> wusel_ui::draw::Pic {
    wusel_ui::node::id(&format!("color:{}", n % wusel_match::setup::COLORS))
}
