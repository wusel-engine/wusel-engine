// SPDX-License-Identifier: GPL-3.0-or-later

//! "Report a bug", where wishes are welcome, too: a few words, and one tick for everything that goes along. What
//! that is stands behind a button, each part with a tick of its own and a look at it. The client
//! collects the parts, sends them, and keeps what cannot be sent yet.

use crate::{
    menu::{Menu, Over},
    out::{Out, Written},
    words::plain,
    world::*,
};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, rc::Rc, sync::Arc};
use wusel_ui::{
    node::{self, *},
    page::*,
    screen::Room,
    theme::Plate,
    ui::{Event, Place, Ui, What},
};

/// Letters of the text and of the way to answer.
const MOST: usize = 4000;
const MOST_ANSWER: usize = 80;
/// So much of a long part is shown, its end: a log has the newest there.
const SHOWN: usize = 6000;
/// What an idea does not need: nobody has to look at a match for it.
const NOT_FOR_IDEAS: [&str; 3] = ["match", "log", "measured"];

/// What is remembered of the page: what somebody sends along.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Along {
    /// Nothing but the words.
    pub nothing: bool,
    /// `problem:log`, `idea:picture`: those that somebody has switched.
    pub parts: BTreeMap<String, bool>,
}

#[derive(Default)]
pub struct Writing {
    pub idea: bool,
    pub text: String,
    pub answer: String,
    pub along: Along,
}

fn kind(idea: bool) -> &'static str {
    if idea { "idea" } else { "problem" }
}

impl Menu {
    /// This part goes along if anything does.
    fn takes(&self, part: &str) -> bool {
        let at = &self.at.report;
        let usual = !(at.idea && NOT_FOR_IDEAS.contains(&part));
        at.along.parts.get(&format!("{}:{part}", kind(at.idea))).copied().unwrap_or(usual)
    }

    /// What goes along with the report as it is now.
    fn goes_along(&self) -> Vec<&ReportPart> {
        let all = self.world.report.parts.iter();
        all.filter(|p| !self.at.report.along.nothing && self.takes(p.name)).collect()
    }

    fn part_name(&self, p: &ReportPart) -> String {
        self.t(&format!("report-part-{}", p.name))
    }

    fn with_size(&self, p: &ReportPart) -> String {
        Menu::line(&[&self.part_name(p), &self.megabytes(p.bytes)])
    }

    /// What was sent, or why not, and nothing else.
    fn reported(&self) -> Option<(String, String)> {
        let of = |key: &str, with: &[(&str, &str)]| Some((self.t(&format!("report-{key}")), self.tw(&format!("report-{key}-text"), with)));
        match &self.world.report.state {
            Reporting::Writing | Reporting::Sending => None,
            Reporting::Sent { number, later } => of(if *later { "sent-later" } else { "sent" }, &[("number", number)]),
            Reporting::Kept => of("kept", &[]),
            Reporting::Refused(why) => of("refused", &[("why", why)]),
            Reporting::Written(file) => of("written", &[("file", file)]),
        }
    }

    pub(crate) fn report(&self) -> Page {
        let (r, at) = (&self.world.report, &self.at.report);
        let page = Page::new("report", "report", &self.t("report"));
        if let Some((title, text)) = self.reported() {
            let again = matches!(r.state, Reporting::Refused(_));
            let done = match again {
                true => self.main("report-again", "report-again", Some(Sign::Left)),
                false => self.main("report-done", "report-done", Some(Sign::Check)),
            };
            let first = if again { "report-again" } else { "report-done" };
            let story = Body::Story { title: title.into(), text: plain(&text).into(), pic: None };
            return page.with("story", story).with("act", Body::Items(Items::new("report-act", vec![done]))).first(first);
        }

        let along = self.goes_along();
        let sending = r.state == Reporting::Sending;
        let has = !at.text.trim().is_empty();
        let words = Words {
            idea: at.idea,
            text: at.text.as_str().into(),
            hint: self.t(if at.idea { "report-hint-idea" } else { "report-hint" }).into(),
            names: [self.t("report-problem").into(), self.t("report-idea").into()],
            along: (!at.along.nothing, self.t("report-along").into(), self.t("report-along-help").into()),
            answer: (!r.account).then(|| (at.answer.as_str().into(), self.t("report-answer").into(), self.t("report-answer-hint").into(), self.t("report-answer-help").into())),
            ids: ["report-problem", "report-idea", "report-text", "report-along", "report-answer"].map(|n| self.id(n)),
        };
        let main = Body::Own(Rc::new(move |room: &Room| words.arrange(room)));

        // who reads it stands there before anything is sent, not only as a help
        let mut said = vec![self.t(if r.to_file { "report-who-file" } else { "report-who" })];
        if r.collecting {
            said.push(self.t("report-collecting"));
        } else if !along.is_empty() {
            said.push(along.iter().map(|p| self.with_size(p)).collect::<Vec<_>>().join("\n"));
        }
        let pic = along.iter().find(|p| p.name == "picture").and_then(|_| self.pic(Picture::Report));
        let story = Body::Story { title: self.t("report-what").into(), text: plain(&said.join("\n\n")).into(), pic };

        let send = Item { locked: !has || sending || r.collecting, ..self.main("report-send", if sending { "report-sending" } else if r.to_file { "report-write" } else { "report-send" }, Some(Sign::Check)) };
        let mut page = page.with("main", main).with("story", story).with("act", Body::Items(Items::new("report-act", vec![send])));
        // (what could not be sent yet is in the options)
        if !r.parts.is_empty() {
            page = page.with("more", self.small_items("report-more", vec![self.small("report-parts", "report-parts", Some(Sign::Search))]));
        }
        page.first("report-text")
    }

    /// Everything that can go along, each with its size and a tick of its own.
    pub(crate) fn report_parts_sheet(&self) -> Page {
        let along = !self.at.report.along.nothing;
        let row = |p: &ReportPart| {
            let help = self.t(&format!("report-part-{}-help", p.name));
            Entry { off: !along, ..Entry::new(self.id(&format!("part-of:{}", p.name)), &self.with_size(p), &help, Value::Switch(along && self.takes(p.name))) }
        };
        let look = |p: &ReportPart| Item { sign: Some(Sign::Eye), rank: Rank::Small, ..Item::new(self.id(&format!("look-at:{}", p.name)), &self.part_name(p)) };
        let parts = &self.world.report.parts;
        // (there is nothing to read in the file of a match)
        let looks = parts.iter().filter(|p| p.name == "picture" || !p.text.is_empty()).map(look).collect();
        Page::new("behind", "behind", &self.t("report-parts"))
            .with("rules", Body::Options(parts.iter().map(row).collect::<Vec<_>>().into()))
            .with("more", self.small_items("report-looks", looks))
    }

    pub(crate) fn report_look_sheet(&self, name: &str) -> Option<Page> {
        let p = self.world.report.parts.iter().find(|p| p.name == name)?;
        let from = p.text.char_indices().rev().nth(SHOWN).map_or(0, |c| c.0);
        let text = if from > 0 { format!("…{}", &p.text[from..]) } else { p.text.to_string() };
        let pic = (name == "picture").then(|| self.pic(Picture::Report)).flatten();
        let story = match pic {
            // (as large as there is room for)
            Some(pic) => Body::Own(Rc::new(move |room: &Room| {
                let (w, h) = ((room.w * 0.8).max(300.0), (room.h * 0.7).max(200.0));
                let mut n = picture(pic, w, h);
                if let Kind::Picture { fit, .. } = &mut n.kind {
                    *fit = Fit::Whole;
                }
                n
            })),
            None => Body::Story { title: self.part_name(p).into(), text: plain(&text).into(), pic: None },
        };
        Some(Page::new("behind", "behind", &self.part_name(p)).with(if name == "picture" { "main" } else { "story" }, story))
    }

    /// What could not be sent yet; somebody may think better of it.
    pub(crate) fn report_waiting_sheet(&self) -> Option<Page> {
        let waiting = &self.world.report.waiting;
        if waiting.is_empty() {
            return None;
        }
        let row = |w: &WaitingReport| Entry::new(self.id(&format!("drop:{}", w.id)), &Menu::line(&[&w.title, &self.megabytes(w.bytes)]), &self.t("report-waiting-help"), Value::Press(self.t("delete").into()));
        Some(Page::new("behind", "behind", &self.t("report-waiting")).with("rules", Body::Options(waiting.iter().map(row).collect::<Vec<_>>().into())))
    }

    pub(crate) fn on_report(&mut self, ui: &mut Ui, e: &Event, name: &str) {
        match (&e.what, name) {
            (What::Text(t), "report-text") => self.at.report.text = t.clone(),
            (What::Text(t), "report-answer") => self.at.report.answer = t.clone(),
            (What::Switch(on), "report-along") => self.at.report.along.nothing = !on,
            (What::Press, "report-problem") => self.at.report.idea = false,
            (What::Press, "report-idea") => self.at.report.idea = true,
            (What::Press, "report-parts") => self.over(ui, None, Place::Center, Over::ReportParts),
            (What::Press, "report-send") => self.send_report(),
            (What::Press, "report-again") => self.world.report.state = Reporting::Writing,
            (What::Press, "report-done") => self.back(ui),
            _ => {}
        }
    }

    pub(crate) fn on_report_sheet(&mut self, ui: &mut Ui, e: &Event, name: &str) {
        match (&e.what, name.split_once(':')) {
            (What::Switch(on), Some(("part-of", part))) => {
                self.at.report.along.parts.insert(format!("{}:{part}", kind(self.at.report.idea)), *on);
            }
            (What::Press, Some(("look-at", part))) => {
                if let Some(p) = self.world.report.parts.iter().find(|p| p.name == part) {
                    self.over(ui, None, Place::Center, Over::ReportLook(p.name));
                }
            }
            (What::Press, Some(("drop", id))) => {
                self.world.report.waiting.retain(|w| w.id != id);
                self.out(Out::DropReport(id.into()));
            }
            _ => {}
        }
    }

    fn send_report(&mut self) {
        let r = &self.world.report;
        let text = self.at.report.text.trim().to_owned();
        if text.is_empty() || r.collecting || r.state != Reporting::Writing {
            return;
        }
        let answer = if r.account { String::new() } else { self.at.report.answer.trim().to_owned() };
        let parts = self.goes_along().iter().map(|p| p.name).collect();
        self.world.report.state = Reporting::Sending;
        self.out(Out::SendReport(Box::new(Written { idea: self.at.report.idea, text, answer, parts })));
    }

    /// Whoever has sent it begins the next one with an empty page.
    pub(crate) fn report_gone(&mut self) {
        if self.reported().is_some() && !matches!(self.world.report.state, Reporting::Refused(_)) {
            self.at.report.text.clear();
        }
        if self.world.report.state != Reporting::Sending {
            self.world.report.state = Reporting::Writing;
        }
    }
}

/// All that the main part of the page says.
struct Words {
    idea: bool,
    text: Rc<str>,
    hint: Rc<str>,
    names: [Rc<str>; 2],
    along: (bool, Rc<str>, Rc<str>),
    /// What is typed, name, hint and help.
    answer: Option<(Rc<str>, Rc<str>, Rc<str>, Rc<str>)>,
    ids: [Id; 5],
}

impl Words {
    fn arrange(&self, room: &Room) -> Node {
        let [problem, idea, text, along, answer] = self.ids;
        let way = |id: Id, s: Sign, name: &str, on: bool| {
            let n = row(vec![sign(s, 36.0), label(name).lines(2).centered().wide()]).align(Align::Center, Align::Center);
            press(id, n).plate(Plate::Button).chosen(on).wide()
        };
        let ways = row(vec![way(problem, Sign::Flag, &self.names[0], !self.idea), way(idea, Sign::Star, &self.names[1], self.idea)]).gap(16.0);
        // (as high as the rest leaves it: two rows, or three)
        let rest = if self.answer.is_some() { 330.0 } else { 240.0 };
        let high = (room.h * 0.8 - rest).clamp(node::MANY_LINES + 20.0, 360.0);
        let written = field(&self.text, &self.hint, MOST).id(text).least(200.0, high).wide().first();
        let (on, name, help) = &self.along;
        let mut kids = vec![ways, written, setting(along, name, switch(*on)).help(help)];
        if let Some((said, name, hint, help)) = &self.answer {
            kids.push(Node { holds: true, ..turning(vec![label(name).lines(2).wide(), field(said, hint, MOST_ANSWER).id(answer)]) }.plate(Plate::Row).gap(20.0).help(help));
        }
        scroll(node::id("report-all"), column(kids).gap(14.0)).fill()
    }
}

/// The parts of a made-up report, for tests and pictures.
pub(crate) fn sample() -> Report {
    let part = |name, bytes, text: &str| ReportPart { name, bytes, text: Arc::from(text) };
    let log = (0..40).map(|n| format!("{:>8}.{:03} INFO  wusel_engine: line {n}", n / 3, n * 25 % 1000)).collect::<Vec<_>>().join("\n");
    Report {
        parts: vec![
            part("picture", 1_400_000, ""),
            part("match", 820_000, ""),
            part("log", log.len() as u64, &log),
            part("system", 310, "version: 0.5.2140\nos: linux-x86_64\ngraphics: A card (Vulkan)\nscreen: 1920x1080"),
            part("setup", 220, "preset=vanilla+\ngames: s2 s3 s4"),
            part("measured", 140, "60.0 frames a second, worst 21 ms"),
        ],
        waiting: vec![WaitingReport { id: "1766650000".into(), title: "A carrier stands still".into(), bytes: 2_200_000 }],
        ..Report::default()
    }
}
