// SPDX-License-Identifier: GPL-3.0-or-later

//! "My reports": what somebody has told the makers of the program from here, and what became of it, as far as
//! this machine knows it. What is not sent yet can be taken back.

use crate::{
    menu::{Menu, Over, Then},
    out::Out,
    words::plain,
    world::*,
};
use wusel_input::action::Action;
use wusel_ui::{
    node::Sign,
    page::*,
    ui::{Event, Place, Ui, What},
};

const LIST: &str = "my-reports-list";

impl Menu {
    fn my_report_items(&self) -> Items {
        let mut items = self.kept(LIST, &self.at.my_reports, || {
            let row = |r: &MyReport| {
                let sign = match r.state {
                    ReportState::Waiting => Some(Sign::Wait),
                    ReportState::Released(_) => Some(Sign::Check),
                    _ => None,
                };
                Item { cells: vec![r.day.as_str().into(), self.t(state_key(r)).into()].into(), sign, ..Item::new(self.id(&format!("mine:{}", key(r))), &r.title) }
            };
            self.world.report.mine.iter().map(row).collect()
        });
        let names = [("my-reports-name", 0.0), ("my-reports-day", 150.0), ("my-reports-state", 180.0)];
        let head = |(name, wide): (&str, f32)| Head { id: self.id(&format!("head:{name}")), name: self.t(name).into(), wide, sorts: false, falls: false };
        items.titles = names.into_iter().map(head).collect();
        items
    }

    fn my_report_named(&self, name: &str) -> Option<&MyReport> {
        let of = name.strip_prefix("mine:")?;
        self.world.report.mine.iter().find(|r| key(r) == of)
    }

    pub(crate) fn my_reports(&self) -> Page {
        let l = &self.at.my_reports;
        let items = self.my_report_items();
        let page = Page::new("my-reports", "my-reports", &self.t("my-reports"));
        let mut act = vec![self.main("report", "report", Some(Sign::Talk))];
        let Some(r) = self.seen_row(&items, l).and_then(|n| self.my_report_named(&n)) else {
            return page.with("story", self.empty("my-reports-none", "my-reports-none-text")).with("act", Body::Items(Items::new("my-reports-act", act))).first("report");
        };
        let first = items.chosen.map(|n| items.items[n].id).unwrap_or_default();
        let story = Body::Story { title: r.title.as_str().into(), text: self.my_report_told(r).into(), pic: None };
        if self.chosen_row(&items, l).and_then(|n| self.my_report_named(&n)).is_some_and(|c| c.waits.is_some()) {
            act.push(self.small("report-drop", "my-reports-drop", Some(Sign::Cross)));
        }
        page.with("list", Body::Items(items))
            .with("story", story)
            .with("act", Body::Items(Items::new("my-reports-act", act)))
            .first(first)
            .hint(Action::Confirm, &self.t("hint-choose"))
    }

    fn my_report_told(&self, r: &MyReport) -> String {
        let state = match &r.state {
            ReportState::Waiting => self.t("report-waiting-help"),
            ReportState::Arrived => self.t("my-reports-arrived-text"),
            ReportState::InWork => self.t("my-reports-work-text"),
            ReportState::Released(v) => self.tw("my-reports-done-text", &[("version", v)]),
        };
        let mut all = vec![self.t(state_key(r)), state];
        match &r.waits {
            Some((_, bytes)) if r.state != ReportState::Waiting => all.push(self.tw("my-reports-rest", &[("size", &self.megabytes(*bytes))])),
            _ => {}
        }
        let mut of = vec![self.t(if r.idea { "report-idea" } else { "report-problem" })];
        if !r.number.is_empty() {
            of.push(self.tw("my-reports-number", &[("number", &r.number)]));
        }
        of.push(self.tw("my-reports-version", &[("version", &r.version)]));
        all.push(of.join("\n"));
        plain(&all.join("\n\n"))
    }

    pub(crate) fn on_my_reports(&mut self, ui: &mut Ui, e: &Event, name: &str) {
        if e.what != What::Press {
            return;
        }
        if self.at.is_row(name) {
            let items = self.my_report_items();
            self.choose_row("my-reports", &items, name);
            return;
        }
        match name {
            // (what they have begun to write there stays)
            "report" if self.is_on_way("report") => self.open(ui, "report"),
            "report" => self.out(Out::AskReport),
            "report-drop" => {
                let items = self.my_report_items();
                let chosen = self.chosen_row(&items, &self.at.my_reports).and_then(|n| self.my_report_named(&n));
                let Some((id, title)) = chosen.and_then(|r| Some((r.waits.clone()?.0, r.title.clone()))) else { return };
                let mut q = self.question("my-reports-drop-ask", "", &["no", "my-reports-drop"]);
                q.text = title;
                self.over(ui, None, Place::Center, Over::Ask(q, Then::Do(vec![Out::DropReport(id)])));
            }
            _ => _ = self.follow(ui, e, name),
        }
    }
}

/// What a row is called: two may have the same title.
fn key(r: &MyReport) -> &str {
    match &r.waits {
        Some((id, _)) if r.number.is_empty() => id,
        _ => &r.number,
    }
}

fn state_key(r: &MyReport) -> &'static str {
    match r.state {
        ReportState::Waiting => "report-waiting",
        ReportState::Arrived => "my-reports-arrived",
        ReportState::InWork => "my-reports-work",
        ReportState::Released(_) => "my-reports-done",
    }
}
