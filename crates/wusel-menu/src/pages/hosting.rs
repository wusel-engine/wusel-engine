// SPDX-License-Identifier: GPL-3.0-or-later

//! Over a secret match that runs: who is its host, whom they hand that over to, and how many teams want to end it without
//! a winner. Who is the host makes no difference for what somebody sees.

use crate::{
    menu::{Menu, Over, Question, Then},
    out::{Out, SecretAct},
    world::{Companion, SecretAsk},
};
use wusel_ui::{
    node::{Column, Len, Sign},
    page::*,
    ui::{Event, Place, Ui, What},
};

impl Menu {
    /// The way there, among what one does in a match.
    pub(crate) fn hosting_entry(&self) -> Option<Entry> {
        self.world.hosting.as_ref().filter(|_| self.world.over.is_some())?;
        Some(Entry::new(self.id("hosting"), &self.t("hosting"), &self.t("hosting-entry"), Value::Press(self.t("players-open").into())))
    }

    pub(crate) fn hosting(&self) -> Page {
        let page = Page::new("hosting", "hosting", &self.t("hosting"));
        let Some(h) = &self.world.hosting else { return page };
        let column = |w: Len, least: f32, drop: u8| Column { title: "".into(), w, least, align: if matches!(w, Len::Units(_)) { 0.5 } else { 0.0 }, drop, above: false };
        let columns = vec![column(Len::Units(56.0), 56.0, 0), column(Len::Fill(2.0), 190.0, 0), column(Len::Fill(1.0), 110.0, 1), column(Len::Fill(1.4), 170.0, 0)];
        let rows = h.people.iter().map(|p| self.companion(p, h.own)).collect();
        let text = [self.t("hosting-sees"), self.t("hosting-next")].join("\n\n");
        let page = page
            .with("story", Body::Story { title: "".into(), text: text.into(), pic: None })
            .with("people", Body::People(People { id: self.id("companions"), columns, rows }))
            .with("help", Body::Explain(2));
        // (whoever is beaten has no say in it)
        let Some((agreed, of, own)) = h.end else { return page };
        let end = if own { self.small("end-together", "hosting-play-on", None) } else { self.small("end-together", "hosting-end", Some(Sign::Flag)) };
        let page = page.with("act", self.small_items("hosting-act", vec![end]));
        if agreed == 0 { page } else { page.note(&self.tw("hosting-agreed", &[("n", &agreed.to_string()), ("all", &of.to_string())])) }
    }

    /// Somebody in the match, and whether they are the host or can be. `own`: whoever is here decides that.
    fn companion(&self, p: &Companion, own: bool) -> Person {
        let press = |name: &str, key: &str| Cell::Press { id: self.id(name), name: self.t(key).into(), help: self.tw(&format!("{key}-help"), &[("name", &p.name)]).into() };
        let note = |key: &str| Cell::Note(self.t(key).into());
        let cells = vec![
            Cell::Place { number: p.player.into(), color: p.color },
            Cell::Name(p.name.as_str().into()),
            if p.team == 0 { Cell::Empty } else { Cell::Note(self.tw("team", &[("n", &p.team.to_string())]).into()) },
            match () {
                _ if p.host => note("locked-host"),
                _ if !p.there => note("locked-away"),
                _ if p.asked && own => press("hand-over:0", "hosting-not-now"),
                _ if p.asked => note("hosting-asked"),
                _ if own => press(&format!("hand-over:{}", p.player), "hosting-hand-over"),
                _ => Cell::Empty,
            },
        ];
        Person { id: self.id(&format!("companion:{}", p.player)), seat: None, who: Who::Nobody, cells, under: None }
    }

    pub(crate) fn on_hosting(&mut self, ui: &mut Ui, e: &Event, name: &str) {
        if e.what != What::Press {
            return;
        }
        if let Some(player) = name.strip_prefix("hand-over:").and_then(|n| n.parse().ok()) {
            return self.out(Out::Secret(SecretAct::HandOver(Some(player).filter(|p| *p > 0))));
        }
        let end = self.world.hosting.as_ref().and_then(|h| h.end);
        match (name, end) {
            ("end-together", Some((_, _, true))) => self.out(Out::Secret(SecretAct::End(false))),
            ("end-together", Some(_)) => {
                let q = self.question("hosting-ask-end", "hosting-ask-end-text", &["no", "hosting-end"]);
                self.over(ui, None, Place::Center, Over::Ask(q, Then::Do(vec![Out::Secret(SecretAct::End(true))])));
            }
            _ => {}
        }
    }

    /// Somebody else in the secret match wants something of the people here.
    pub fn ask_secret(&mut self, ui: &mut Ui, ask: &SecretAsk) {
        let (q, then) = match ask {
            SecretAsk::Host(name) => {
                let title = self.tw("hosting-take", &[("name", name)]);
                let text = [self.t("hosting-sees"), self.t("hosting-take-text")].join("\n\n");
                (Question { title, text, ..self.question("", "", &["no", "hosting-take-yes"]) }, Then::Host)
            }
            SecretAsk::End(names) => {
                let text = [self.tw("hosting-agree", &[("names", names)]), self.t("hosting-ask-end-text")].join("\n\n");
                (Question { text, ..self.question("hosting-ask-end", "", &["no", "hosting-end"]) }, Then::End)
            }
        };
        self.over(ui, None, Place::Center, Over::Ask(q, then));
    }
}
