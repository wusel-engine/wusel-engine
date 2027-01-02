// SPDX-License-Identifier: GPL-3.0-or-later

//! Everybody at this screen: join with a button, then tribe, colour and team,
//! each with their own controller. Below them those at other machines.

use super::start::device;
use crate::{
    menu::{Menu, Over, color},
    out::Out,
};
use wusel_input::action::Action;
use std::rc::Rc;
use wusel_match::setup::{self, Wish};
use wusel_ui::{
    draw::Color,
    node::{Column, Len, Sign},
    page::*,
    ui::{Event, Place, Ui, What},
};

impl Menu {
    /// What somebody at this screen has chosen for the match.
    fn chosen_color(&self, seat: usize) -> Option<(u8, Color)> {
        let place = self.world.setup.as_ref()?.place(self.local(seat).0?)?;
        Some((place.color, color(place.color)))
    }

    /// The colours of those at this screen, by seat.
    pub(crate) fn colors(&self) -> [Option<Color>; 12] {
        std::array::from_fn(|n| self.world.people.iter().find(|p| p.seat == n).and_then(|p| self.chosen_color(p.seat)).map(|c| c.1))
    }

    /// Everybody who plays together, for the start page.
    pub(crate) fn party(&self) -> Party {
        let w = &self.world;
        let guest = |p: &crate::world::Local| {
            Guest {
                id: self.id(&format!("person:{}", p.seat)),
                seat: p.seat,
                name: p.name.as_str().into(),
                sign: device(p.device),
                chosen: self.chosen_color(p.seat),
            }
        };
        let afar = self.houses();
        // the number comes when it is known how many have no room
        let more = self.tw("party-more", &[("n", "\u{1}")]);
        Party {
            id: self.id("people"),
            here: w.people.iter().map(guest).collect(),
            places: if self.invites() { w.can.people.max(1) } else { w.people.len().max(1) },
            join: self.t("people-add").into(),
            press: self.t("press-to-join").into(),
            count: self.afar_count(&afar).into(),
            more: Rc::new(move |n| more.replace('\u{1}', &n.to_string()).into()),
            says: self.host_chooses().unwrap_or_default().into(),
            help: match () {
                _ if w.host() && self.others() => self.t("party-open"),
                _ if w.can.people > 1 => self.t("people-add-help"),
                _ => self.t("person-help"),
            }
            .into(),
            afar,
        }
    }

    /// Is there a free place on the start page for somebody else at this screen? Without it they press a
    /// button all the same, or are asked before a match.
    fn invites(&self) -> bool {
        self.world.options.iter().find(|o| o.key == "split_screen").is_none_or(|o| self.option_value(o) != 0)
    }

    /// Has somebody asked for a free place on the start page?
    pub(super) fn keeps_places(&self) -> bool {
        self.world.can.people > 1 && self.world.options.iter().any(|o| o.key == "split_screen" && self.option_value(o) != 0)
    }

    /// The other machines of the room, and who is at them.
    fn houses(&self) -> Vec<House> {
        let w = &self.world;
        let Some(s) = &w.setup else { return Vec::new() };
        let house = |m: &setup::Machine| {
            let all: Vec<&setup::Person> = s.people.iter().filter(|p| p.machine == m.number).collect();
            let known = w.lobby.stands.iter().find(|x| x.0 == m.number).map_or(Stand::There, |x| x.1);
            let ready = !all.is_empty() && all.iter().all(|p| p.ready);
            House {
                id: self.id(&format!("house:{}", m.number)),
                name: all.first().map_or(&m.name, |p| &p.name).as_str().into(),
                people: all.iter().map(|p| p.name.as_str().into()).collect(),
                stand: if ready && known == Stand::There { Stand::Ready } else { known },
            }
        };
        s.machines.iter().filter(|m| m.number != w.machine).map(house).collect()
    }

    /// "5 from afar", or nothing.
    fn afar_count(&self, houses: &[House]) -> String {
        let n: usize = houses.iter().map(|h| h.people.len().max(1)).sum();
        if n == 0 { String::new() } else { self.tw("party-afar", &[("n", &n.to_string())]) }
    }

    /// For guests, as long as the host looks for something else to play.
    pub(crate) fn host_chooses(&self) -> Option<String> {
        let w = &self.world;
        let s = w.setup.as_ref().filter(|_| w.machine != 0 && w.lobby.chooses)?;
        let name = s.person(0, 0).map(|p| p.name.as_str()).or(s.machines.first().map(|m| m.name.as_str()))?;
        Some(self.tw("party-chooses", &[("name", name)]))
    }

    /// The people here look for something else to play, which others in the room may know.
    pub fn is_choosing(&self) -> bool {
        !["free", "starts", "people", "loading"].contains(&self.page())
    }

    /// Another machine and its people. One alone is a single row.
    fn house_rows(&self, h: &House, number: u32) -> Vec<Person> {
        let Some(s) = &self.world.setup else { return Vec::new() };
        let all: Vec<&setup::Person> = s.people.iter().filter(|p| p.machine == number).collect();
        let stand = match h.stand {
            Stand::There => String::new(),
            Stand::Ready => self.t("is-ready"),
            Stand::Loading => self.t("stand-loading"),
            Stand::Away => self.t("stand-away"),
            Stand::Lost => self.t("stand-lost"),
        };
        let since = self.world.lobby.since.iter().find(|s| s.0 == number).map_or("", |s| s.1.as_str());
        let (mut name, mut known) = (self.known_since(&h.label(), since), String::new());
        // (a long name needs both lines of the column for itself)
        if name.chars().count() > 34 {
            (name, known) = (h.label(), self.account_since(since));
        }
        let told: Vec<&str> = h.people.iter().map(|p| &**p).chain([&*stand, known.as_str()]).filter(|t| !t.is_empty()).collect();
        let name = Cell::Press { id: h.id, name: name.into(), help: told.join(", ").into() };
        let stands = if stand.is_empty() { Cell::Empty } else { Cell::Note(stand.into()) };
        let note = |t: String| if t.is_empty() { Cell::Empty } else { Cell::Note(t.into()) };
        // tribe, colour and team of somebody
        let plays = |p: &setup::Person| -> [Cell; 3] {
            let Some((n, a)) = p.place.and_then(|n| Some((n, s.place(n)?))) else { return [note(self.t("watches")), Cell::Empty, Cell::Empty] };
            let team = if a.team == 0 { self.t("team-none") } else { self.tw("team", &[("n", &a.team.to_string())]) };
            [note(self.tribe_at(s, n)), note(self.t(&format!("color-{}", a.color))), note(team)]
        };
        let under = |p: &setup::Person| p.place.and_then(|n| self.tribe_under(s, n)).map(|u| Under { cell: 3, ..u });
        let sign = |p: &setup::Person| match p.place.and_then(|n| s.place(n)) {
            Some(a) => Cell::Place { number: p.place.unwrap_or(0) as usize, color: color(a.color) },
            None => Cell::Sign(Sign::Person),
        };
        let mut rows = Vec::new();
        let home = self.id(&format!("home:{number}"));
        if let [p] = all[..] {
            let [tribe, colour, team] = plays(p);
            rows.push(Person { id: home, seat: None, who: Who::House(h.stand), cells: vec![sign(p), name, Cell::Sign(Sign::Globe), tribe, colour, team, stands], under: under(p) });
            return rows;
        }
        rows.push(Person { id: home, seat: None, who: Who::House(h.stand), cells: vec![Cell::Sign(Sign::Globe), name, Cell::Empty, Cell::Empty, Cell::Empty, Cell::Empty, stands], under: None });
        if self.at.folded.contains(&number) {
            return rows;
        }
        for p in all {
            let [tribe, colour, team] = plays(p);
            let ready = Cell::Sign(if p.ready || p.machine == 0 { Sign::Ready } else { Sign::Unready });
            let id = self.id(&format!("afar:{number}.{}", p.local));
            rows.push(Person { id, seat: None, who: Who::Afar, cells: vec![sign(p), Cell::Name(p.name.as_str().into()), Cell::Sign(device(p.device)), tribe, colour, team, ready], under: under(p) });
        }
        rows
    }

    /// Place and readiness of somebody here.
    fn local(&self, seat: usize) -> (Option<u8>, bool) {
        let p = self.world.setup.as_ref().and_then(|s| s.person(self.world.machine, seat as u8));
        p.map_or((None, false), |p| (p.place, p.ready))
    }

    fn person_row(&self, n: usize) -> Person {
        let id = self.id(&format!("seat:{n}"));
        let Some(p) = self.world.people.iter().find(|p| p.seat == n) else {
            let text = Cell::Note(self.t("press-to-join").into());
            return Person { id, seat: None, who: Who::Free, cells: vec![Cell::Number((n + 1).to_string().into()), text, Cell::Empty, Cell::Empty, Cell::Empty, Cell::Empty, Cell::Empty], under: None };
        };
        let cell = |name: String, text: String, help: &str| Cell::Press { id: self.id(&name), name: text.into(), help: self.t(help).into() };
        let (place, ready) = self.local(n);
        let at = place.and_then(|x| Some((x, self.world.setup.as_ref()?.place(x)?)));
        let mission = self.world.setup.as_ref().is_some_and(|s| s.campaign);
        let (mut tribe, mut colour, mut team, mut disc) = (Cell::Empty, Cell::Empty, Cell::Empty, n as u8);
        if let Some((x, a)) = at {
            disc = a.color;
            let name = self.world.setup.as_ref().map_or_else(String::new, |s| self.tribe_at(s, x));
            let choice = self.world.setup.as_ref().is_some_and(|s| self.can_choose_tribe(s, x));
            tribe = if !choice { Cell::Note(name.into()) } else { cell(format!("tribe:{x}"), name, "tribe-help") };
            colour = cell(format!("color:{x}"), self.color_name(a.color), "color-help");
            let name = if a.team == 0 { self.t("team-none") } else { self.tw("team", &[("n", &a.team.to_string())]) };
            team = if mission { Cell::Note(name.into()) } else { cell(format!("team:{x}"), name, "team-help") };
        } else if self.world.setup.is_some() {
            tribe = Cell::Note(self.t("watches").into());
        }
        let ready = cell(format!("ready:{n}"), self.t(if ready { "is-ready" } else { "ready-ask" }), "ready-help");
        let ready = if self.world.setup.is_some() { ready } else { Cell::Empty };
        let cells = vec![Cell::Place { number: n + 1, color: color(disc) }, Cell::Name(p.name.as_str().into()), Cell::Sign(device(p.device)), tribe, colour, team, ready];
        let under = at.and_then(|(x, _)| self.tribe_under(self.world.setup.as_ref()?, x)).map(|u| Under { cell: 3, ..u });
        Person { id, seat: Some(n), who: Who::Here, cells, under }
    }

    pub(crate) fn people(&self) -> Page {
        let column = |t: &str, w: Len, least: f32, drop: u8| Column {
            title: if t.is_empty() { "".into() } else { self.t(t).into() },
            w,
            least,
            align: if matches!(w, Len::Units(_)) { 0.5 } else { 0.0 },
            drop,
            above: false,
        };
        let columns = vec![
            column("", Len::Units(56.0), 56.0, 0),
            column("col-who", Len::Fill(2.0), 170.0, 0),
            column("", Len::Units(60.0), 60.0, 3),
            column("col-tribe", Len::Fill(2.0), 160.0, 0),
            column("col-color", Len::Fill(1.4), 140.0, 2),
            column("col-team", Len::Fill(1.4), 130.0, 1),
            column("col-ready", Len::Fill(1.2), 130.0, 0),
        ];
        let mut rows: Vec<Person> = (0..self.world.can.people).map(|n| self.person_row(n)).collect();
        let houses = self.houses();
        let others = self.world.setup.iter().flat_map(|s| &s.machines).map(|m| m.number).filter(|n| *n != self.world.machine);
        rows.extend(houses.iter().zip(others).flat_map(|(h, n)| self.house_rows(h, n)));
        let here = self.world.people.len();
        let ready = self.world.people.iter().filter(|p| self.local(p.seat).1).count();
        let note = if self.world.setup.is_some() {
            self.tw("people-ready", &[("ready", &ready.to_string()), ("n", &here.to_string())])
        } else {
            self.tw("people-count", &[("n", &here.to_string())])
        };
        let more = [self.host_chooses().unwrap_or_else(|| self.afar_count(&houses))];
        let note = std::iter::once(note).chain(more).filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" · ");
        let mut act = vec![Item { hold: 0.6, ..self.main("begin", "people-done", Some(Sign::Right)) }];
        if here > 1 {
            act.push(self.small("leave", "people-leave", Some(Sign::Cross)));
        }
        if self.world.together() && self.others() {
            act.push(self.small("apart", if self.world.host() { "room-close" } else { "room-leave" }, Some(Sign::Globe)));
        }
        let p = Page::new("people", "people", &self.t("people")).note(&note);
        // (our own menus say in a sentence what the page is for)
        let about = || Body::Story { title: "".into(), text: self.t("people-add-help").into(), pic: None };
        let p = if self.is_drawn() && self.world.can.people > 1 { p.with("story", about()) } else { p };
        p            .with("people", Body::People(People { id: self.id("seats"), columns, rows }))
            .with("act", Body::Items(Items::new("people-act", act)))
            .with("help", Body::Explain(2))
            .hint(Action::Confirm, &self.t("hint-join"))
            .hint(Action::Extra, &self.t("people-done"))
    }

    pub(crate) fn on_people(&mut self, ui: &mut Ui, e: &Event, name: &str, seat: usize) {
        if e.what != What::Press {
            return;
        }
        match name {
            "begin" => self.open(ui, "free"),
            "apart" => self.ask_apart(ui, Vec::new()),
            "leave" => {
                // whoever pressed it; the last one stays
                if self.world.people.len() > 1 && self.world.people.iter().any(|p| p.seat == seat) {
                    self.out(Out::LeaveSeat(seat));
                }
            }
            _ if name.starts_with("house:") => {
                if let Ok(n) = name[6..].parse::<u32>()
                    && !self.at.folded.remove(&n)
                {
                    self.at.folded.insert(n);
                }
                self.refresh(ui);
            }
            _ if name.starts_with("ready:") => {
                if let Ok(n) = name[6..].parse::<usize>() {
                    let on = !self.local(n).1;
                    self.wish(Wish::Ready { local: n as u8, on });
                }
            }
            _ if ["tribe:", "color:", "team:"].iter().any(|c| name.starts_with(c)) => {
                self.over(ui, Some(seat), Place::At(e.id), Over::Choose(name.into(), seat));
            }
            _ => {}
        }
    }
}
