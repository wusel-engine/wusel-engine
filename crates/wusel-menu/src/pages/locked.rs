// SPDX-License-Identifier: GPL-3.0-or-later

//! The closed savegame of a secret match: which teams have brought their key, and whom the others wait for.
//! It opens by itself as soon as all keys are there.

use crate::{menu::Menu, world::{KeyTeam, Opening}};
use wusel_ui::{
    node::{Column, Len, Sign},
    page::*,
    ui::{Event, Ui, What},
};

impl Menu {
    pub(crate) fn locked(&self) -> Page {
        let page = Page::new("locked", "locked", &self.t("locked"));
        let Some(o) = &self.world.opening else { return page };
        let there = o.teams.iter().filter(|t| t.here).count();
        let keys = self.tw("locked-keys", &[("n", &there.to_string()), ("all", &o.teams.len().to_string())]);
        let time = format!("{}:{:02}", o.seconds / 3600, o.seconds / 60 % 60);
        let note = [o.map.clone(), self.tw("locked-saved", &[("time", &time)]), keys].join(" · ");
        let column = |w: Len, least: f32, drop: u8| Column { title: "".into(), w, least, align: if matches!(w, Len::Units(_)) { 0.5 } else { 0.0 }, drop, above: false };
        let columns = vec![
            column(Len::Units(56.0), 56.0, 0),
            column(Len::Fill(1.2), 130.0, 0),
            column(Len::Units(1.0), 1.0, 4),
            column(Len::Fill(2.4), 190.0, 0),
            column(Len::Fill(1.6), 150.0, 0),
            column(Len::Fill(2.0), 170.0, 1),
        ];
        let mut rows: Vec<Person> = o.teams.iter().enumerate().map(|(n, t)| self.key_row(n, t)).collect();
        if !o.others.is_empty() {
            let cells = vec![Cell::Sign(Sign::Person), Cell::Name(self.t("locked-others").into()), Cell::Empty, Cell::Note(o.others.join(", ").into()), Cell::Empty, Cell::Empty];
            rows.push(Person { id: self.id("keys-others"), seat: None, who: Who::Nobody, cells, under: None });
        }
        let act = if o.host { vec![self.invite(o), self.small("locked-leave", "room-close", Some(Sign::Cross))] } else { vec![self.small("locked-leave", "room-leave", Some(Sign::Cross))] };
        page.note(&note)
            .with("story", Body::Story { title: "".into(), text: self.t("locked-help").into(), pic: None })
            .with("people", Body::People(People { id: self.id("keys"), columns, rows }))
            .with("act", Body::Items(Items::new("locked-act", act)))
            .with("help", Body::Explain(2))
    }

    /// "Team 2", or the name of somebody who plays for themselves.
    fn key_team(&self, t: &KeyTeam) -> String {
        match &t.people[..] {
            [one] if t.number == 0 => one.name.clone(),
            _ => self.tw("team", &[("n", &t.number.to_string())]),
        }
    }

    /// A team, its people, and whether its key is there.
    fn key_row(&self, n: usize, t: &KeyTeam) -> Person {
        let how = |p: &crate::world::KeyHolder| match () {
            _ if p.host => format!("{} · {}", p.name, self.t("locked-host")),
            _ if !p.there => format!("{} · {}", p.name, self.t("locked-away")),
            _ => p.name.clone(),
        };
        let people: Vec<String> = t.people.iter().map(how).collect();
        let names: Vec<&str> = t.people.iter().map(|p| p.name.as_str()).collect();
        // (one of a team is enough; whoever is there without it has never had it)
        let waits = match &names[..] {
            _ if t.here => self.t("locked-enough"),
            [] => String::new(),
            [one] => self.tw("locked-waits", &[("name", one)]),
            [first @ .., last] => self.tw("locked-waits-any", &[("names", &first.join(", ")), ("last", last)]),
        };
        let cells = vec![
            Cell::Sign(if t.here { Sign::Ready } else { Sign::Unready }),
            Cell::Name(self.key_team(t).into()),
            Cell::Empty,
            Cell::Note(people.join(", ").into()),
            Cell::Note(self.t(if t.here { "locked-key" } else { "locked-no-key" }).into()),
            Cell::Note(waits.into()),
        ];
        Person { id: self.id(&format!("keys:{n}")), seat: None, who: Who::Nobody, cells, under: None }
    }

    /// Where the others find this room, to send it to them.
    fn door(&self) -> Option<&String> {
        let l = &self.world.lobby;
        l.code.as_ref().or(l.address.as_ref())
    }

    fn invite(&self, o: &Opening) -> Item {
        let missing: Vec<&KeyTeam> = o.teams.iter().filter(|t| !t.here).collect();
        let name = match missing[..] {
            [one] => self.tw("locked-invite", &[("team", &self.key_team(one))]),
            _ => self.t("locked-invite-all"),
        };
        let help = self.door().map(|d| self.tw("locked-invite-help", &[("code", d)])).unwrap_or_default();
        let button = self.main("locked-invite", "locked-invite-all", Some(Sign::Globe));
        Item { name: name.into(), help: help.into(), locked: self.door().is_none(), ..button }
    }

    pub(crate) fn on_locked(&mut self, ui: &mut Ui, e: &Event, name: &str) {
        if e.what != What::Press {
            return;
        }
        match name {
            "locked-invite" => {
                if let Some(text) = self.door().cloned() {
                    self.copy(ui, text);
                }
            }
            "locked-leave" => self.back(ui),
            _ => {}
        }
    }
}
