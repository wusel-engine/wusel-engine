// SPDX-License-Identifier: GPL-3.0-or-later

//! Everybody at this screen: join with a button, then tribe, colour and team,
//! each with their own controller.

use super::start::device;
use crate::{
    menu::{Menu, Over, color},
    out::Out,
};
use wusel_input::action::Action;
use wusel_match::setup::Wish;
use wusel_ui::{
    node::{Column, Len, Sign},
    page::*,
    ui::{Event, Place, Ui, What},
};

impl Menu {
    /// Place and readiness of somebody here.
    fn local(&self, seat: usize) -> (Option<u8>, bool) {
        let p = self.world.setup.as_ref().and_then(|s| s.person(self.world.machine, seat as u8));
        p.map_or((None, false), |p| (p.place, p.ready))
    }

    fn person_row(&self, n: usize) -> Person {
        let id = self.id(&format!("seat:{n}"));
        let Some(p) = self.world.people.iter().find(|p| p.seat == n) else {
            let text = Cell::Note(self.t("press-to-join").into());
            return Person { id, seat: None, cells: vec![Cell::Number((n + 1).to_string().into()), text, Cell::Empty, Cell::Empty, Cell::Empty, Cell::Empty, Cell::Empty] };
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
            colour = cell(format!("color:{x}"), self.t(&format!("color-{}", a.color)), "color-help");
            let name = if a.team == 0 { self.t("team-none") } else { self.tw("team", &[("n", &a.team.to_string())]) };
            team = if mission { Cell::Note(name.into()) } else { cell(format!("team:{x}"), name, "team-help") };
        } else if self.world.setup.is_some() {
            tribe = Cell::Note(self.t("watches").into());
        }
        let ready = cell(format!("ready:{n}"), self.t(if ready { "is-ready" } else { "ready-ask" }), "ready-help");
        let ready = if self.world.setup.is_some() { ready } else { Cell::Empty };
        let cells = vec![Cell::Place { number: n + 1, color: color(disc) }, Cell::Name(p.name.as_str().into()), Cell::Sign(device(p.device)), tribe, colour, team, ready];
        Person { id, seat: Some(n), cells }
    }

    pub(crate) fn people(&self) -> Page {
        let column = |t: &str, w: Len, least: f32, drop: u8| Column {
            title: if t.is_empty() { "".into() } else { self.t(t).into() },
            w,
            least,
            align: if matches!(w, Len::Units(_)) { 0.5 } else { 0.0 },
            drop,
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
        let rows = (0..self.world.can.people).map(|n| self.person_row(n)).collect();
        let here = self.world.people.len();
        let ready = self.world.people.iter().filter(|p| self.local(p.seat).1).count();
        let note = if self.world.setup.is_some() {
            self.tw("people-ready", &[("ready", &ready.to_string()), ("n", &here.to_string())])
        } else {
            self.tw("people-count", &[("n", &here.to_string())])
        };
        let mut act = vec![Item { hold: 0.6, ..self.main("begin", "people-done", Some(Sign::Right)) }];
        if here > 1 {
            act.push(self.small("leave", "people-leave", Some(Sign::Cross)));
        }
        Page::new("people", "people", &self.t("people"))
            .note(&note)
            .with("people", Body::People(People { id: self.id("seats"), columns, rows }))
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
            "leave" => {
                // whoever pressed it; the last one stays
                if self.world.people.len() > 1 && self.world.people.iter().any(|p| p.seat == seat) {
                    self.out(Out::LeaveSeat(seat));
                }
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
