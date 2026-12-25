// SPDX-License-Identifier: GPL-3.0-or-later

//! All campaigns of all games, and one of them with its missions.

use super::{List, TAGS};
use crate::{
    menu::{Menu, Over, Then},
    out::Out,
    words::plain,
    world::*,
};
use wusel_catalog::{Campaign, campaigns::Difficulty};
use wusel_input::action::Action;
use wusel_ui::{
    node::{Id, Sign},
    page::*,
    ui::{Event, Place, Ui, What},
};

/// The campaign that is open.
#[derive(Default)]
pub struct Open {
    pub id: String,
    pub list: List,
    pub difficulty: Option<Difficulty>,
}

impl Menu {
    fn campaign_title(&self, c: &Campaign) -> String {
        let pack = c.pack.as_ref().map_or(String::new(), |p| self.cat(p));
        let title = self.cat(&c.title);
        // some titles name their pack already, or the page does
        if title.contains(&pack) || self.at.pack.as_ref() == Some(&pack) { title } else { format!("{pack}: {title}") }
    }

    fn campaign_missing(&self, c: &Campaign) -> String {
        if !c.installed {
            return self.tw("campaign-no-game", &[("game", &self.t(&format!("game-{}", c.source)))]);
        }
        let mut names: Vec<&str> = c.missing.iter().take(4).map(String::as_str).collect();
        if c.missing.len() > 4 {
            names.push("…");
        }
        self.tw("campaign-no-files", &[("files", &names.join(", "))])
    }

    /// The three levels, for all campaigns at once.
    fn campaign_preset(&self) -> Pick {
        let names = ["preset-vanilla", "preset-vanilla-plus", "preset-recommended"];
        let at = self.world.campaign_preset.min(2);
        let help = format!("{} {}", self.t(&format!("{}-desc", names[at])), self.t("campaign-preset-help"));
        Pick { help: help.into(), ..self.pick("preset", "rules-word", names.iter().map(|n| self.t(n)).collect(), at) }
    }

    fn campaign_items(&self) -> Items {
        let l = &self.at.campaigns;
        self.kept("campaign-list", l, || {
            let game = self.game_of(l);
            // (in the menu of one game its lessons have their own button, or are the first of all)
            let own = |c: &Campaign| self.world.only.is_some_and(|g| tag(g) == c.source);
            let lesson = |c: &Campaign| own(c) && c.kind == wusel_catalog::campaigns::Kind::Tutorial;
            let apart = |c: &Campaign| lesson(c) && !self.tidy();
            let shown = |c: &&Campaign| (game.is_empty() || c.source == game) && !apart(c);
            let mut all: Vec<&Campaign> = match (self.world.only, &self.at.pack) {
                (Some(g), Some(pack)) => self.in_pack(g, pack).collect(),
                _ => self.world.campaigns.iter().filter(shown).collect(),
            };
            // guests come after the game's own, and last those of games that are not here
            all.sort_by_key(|c| (!c.ready(), !own(c), !lesson(c)));
            all.into_iter().map(|c| self.campaign_item(c)).collect()
        })
    }

    fn campaign_item(&self, c: &Campaign) -> Item {
        let all = c.missions.len();
        let done = c.missions.iter().filter(|m| self.world.progress.win(&c.id, &m.id).is_some()).count();
        let item = Item {
            badge: badge(&c.source).into(),
            pic: self.pic(Picture::Campaign(c.id.clone())),
            ..Item::new(self.id(&format!("campaign:{}", c.id)), &self.campaign_title(c))
        };
        if !c.ready() {
            let note = self.t("files-missing");
            return Menu::lock(Item { note: note.into(), help: self.campaign_missing(c).into(), ..item });
        }
        let note = self.tw("missions-done", &[("done", &done.to_string()), ("all", &all.to_string())]);
        Item {
            note: note.into(),
            progress: Some(done as f32 / all.max(1) as f32),
            sign: (done == all && all > 0).then_some(Sign::Check),
            ..item
        }
    }

    pub(crate) fn campaigns(&self) -> Page {
        let l = &self.at.campaigns;
        let items = self.campaign_items();
        let (game, _) = self.game_tabs(&l.game, |t| self.world.campaigns.iter().any(|c| c.source == t));
        let pack = self.at.pack.as_ref().filter(|_| self.world.only.is_some());
        let mut p = Page::new("campaigns", "campaigns", pack.filter(|p| !p.is_empty()).unwrap_or(&self.t("campaigns")));
        if self.world.campaigns.is_empty() {
            return p.with("story", self.empty("campaigns-none", "campaigns-none-text"));
        }
        let seen = self.seen_row(&items, l).and_then(|n| self.campaign_named(&n));
        if pack.is_none() {
            p = p.with("game", Body::Pick(game));
        }
        p = p.with("main", Body::Items(items));
        if let Some(c) = seen {
            let mut text = c.story.as_ref().map_or(String::new(), |s| plain(&self.cat(s)));
            if !c.ready() {
                let missing = plain(&self.campaign_missing(c));
                text = format!("*{missing}*\n\n{}\n\n{text}", plain(&self.t("files-how")));
            }
            let pic = self.pic(Picture::Campaign(c.id.clone()));
            p = p.with("story", Body::Story { title: self.campaign_title(c).into(), text: text.trim().into(), pic });
        }
        // where somebody goes on: the one chosen before, else the campaign played last
        let last = self.world.progress.last.as_ref().map(|c| format!("campaign:{c}"));
        let last = Some(l.chosen.clone()).filter(|c| self.campaign_named(c).is_some()).or(last);
        p.with("preset", Body::Pick(Pick { key: Some(Action::Extra), ..self.campaign_preset() }))
            .with("help", Body::Explain(2))
            .first(last.map_or(Id::NONE, |l| self.id(&l)))
            .hint(Action::Confirm, &self.t("hint-choose"))
    }

    fn campaign_named(&self, name: &str) -> Option<&Campaign> {
        let id = name.strip_prefix("campaign:")?;
        self.world.campaigns.iter().find(|c| c.id == id)
    }

    /// The one that is open.
    fn campaign_open(&self) -> Option<&Campaign> {
        self.world.campaigns.iter().find(|c| c.id == self.at.campaign.id)
    }

    /// Go to a campaign, for example the one of the match that was played.
    pub fn open_campaign(&mut self, ui: &mut Ui, id: &str) {
        let Some(c) = self.world.campaigns.iter().find(|c| c.id == id) else { return };
        let next = self.world.progress.next_mission(c).map(|n| format!("mission:{}", c.missions[n].id));
        let last = self.world.progress.campaigns.get(id).and_then(|p| p.difficulty);
        let normal = c.difficulties.contains(&Difficulty::Normal).then_some(Difficulty::Normal);
        let difficulty = last.filter(|d| c.difficulties.contains(d)).or(normal).or(c.difficulties.first().copied());
        self.at.campaign = Open { id: id.into(), list: List { chosen: next.unwrap_or_default(), ..List::default() }, difficulty };
        self.open(ui, "campaign");
    }

    fn mission_items(&self, c: &Campaign) -> Items {
        let open = self.world.progress.open_missions(c);
        let make = |(n, m): (usize, &wusel_catalog::Mission)| {
            let win = self.world.progress.win(&c.id, &m.id);
            let mut note = m.tribe.as_ref().map_or(String::new(), |t| self.t(&format!("people-{t}")));
            if let Some(w) = win {
                let hard = w.difficulty.map_or(String::new(), |d| self.cat(&d.text()));
                let time = w.seconds.map_or(String::new(), |s| clock(s.into()));
                // the sign says that it is won
                note = Menu::line(&[&hard, &time]);
            }
            let missing = m.path().is_none();
            let item = Item {
                badge: (n + 1).to_string().into(),
                note: note.into(),
                pic: self.pic(Picture::Mission(c.id.clone(), m.id.clone())),
                sign: win.is_some().then_some(Sign::Check),
                place: m.place.map(|(x, y)| (x as f32 / 640.0, y as f32 / 480.0)),
                ..Item::new(self.id(&format!("mission:{}", m.id)), &self.cat(&m.title))
            };
            match (open[n], missing) {
                (false, _) => Item { locked: true, help: self.t("mission-closed").into(), ..Menu::lock(item) },
                (_, true) => Menu::lock(Item { help: self.t("mission-no-file").into(), ..item }),
                _ => item,
            }
        };
        self.kept("mission-list", &self.at.campaign.list, || c.missions.iter().enumerate().map(make).collect())
    }

    pub(crate) fn campaign(&self) -> Page {
        let Some(c) = self.campaign_open() else {
            return Page::new("campaign", "campaign", &self.t("campaigns")).with("story", self.empty("campaigns-none", "campaigns-none-text"));
        };
        let l = &self.at.campaign.list;
        let items = self.mission_items(c);
        let mission = |name: &str| c.mission(name.strip_prefix("mission:")?);
        let seen = self.seen_row(&items, l).and_then(|n| mission(&n));
        let chosen = self.chosen_row(&items, l).and_then(|n| mission(&n));
        let first = chosen.map_or(String::new(), |m| format!("mission:{}", m.id));
        let done = c.missions.iter().filter(|m| self.world.progress.win(&c.id, &m.id).is_some()).count();
        let note = self.tw("missions-done", &[("done", &done.to_string()), ("all", &c.missions.len().to_string())]);
        let mut p = Page::new("campaign", "campaign", &self.campaign_title(c)).note(&note).with("main", Body::Items(items));
        if let Some(m) = seen {
            let mut text = Vec::new();
            for (head, t) in [("", &m.story), ("mission-task", &m.task), ("mission-tips", &m.tips)] {
                let Some(t) = t else { continue };
                if !head.is_empty() {
                    text.push(format!("*{}*", self.t(head)));
                }
                text.push(plain(&self.cat(t)));
            }
            if text.is_empty() {
                text.extend(c.story.as_ref().map(|s| plain(&self.cat(s))));
            }
            let world = c.missions.iter().any(|m| m.place.is_some());
            let pic = if world { Picture::Campaign(c.id.clone()) } else { Picture::Mission(c.id.clone(), m.id.clone()) };
            p = p.with("story", Body::Story { title: self.cat(&m.title).into(), text: text.join("\n\n").into(), pic: self.pic(pic) });
        }
        let play = Item { note: chosen.map_or(String::new(), |m| self.cat(&m.title)).into(), ..self.main("play", "play", Some(Sign::Flag)) };
        let mut act = vec![play];
        if self.world.can.people > 1 || self.world.can.lan {
            act.push(self.small("together", "campaign-together", Some(Sign::Person)));
        }
        p = p.with("act", Body::Items(Items::new("campaign-act", act)));
        if c.difficulties.len() > 1 {
            let at = c.difficulties.iter().position(|d| Some(*d) == self.at.campaign.difficulty).unwrap_or(0);
            let names = c.difficulties.iter().map(|d| self.cat(&d.text())).collect();
            p = p.with("difficulty", Body::Pick(self.pick("difficulty", "difficulty", names, at)));
        }
        p.with("preset", Body::Pick(self.campaign_preset()))
            .with("help", Body::Explain(2))
            .first(self.id(&first))
            .hint(Action::Confirm, &self.t("hint-choose"))
            .hint(Action::Extra, &self.t("play"))
    }

    pub(crate) fn on_campaigns(&mut self, ui: &mut Ui, e: &Event, name: &str) {
        match (&e.what, name) {
            (What::Choose(n), "game") => {
                let here = |t: &&str| self.world.campaigns.iter().any(|c| c.source == *t);
                let tags: Vec<&str> = std::iter::once("").chain(TAGS.into_iter().filter(here)).collect();
                self.at.campaigns.game = tags.get(*n).copied().unwrap_or("").into();
            }
            (What::Choose(n), "preset") => {
                self.world.campaign_preset = *n;
                self.out(Out::CampaignPreset(*n));
            }
            (What::Choose(n), "difficulty") => {
                self.at.campaign.difficulty = self.campaign_open().and_then(|c| c.difficulties.get(*n).copied());
            }
            (What::Press, "play" | "together") => self.play(ui, name == "together"),
            (What::Press, _) if name.starts_with("campaign:") => {
                let Some(c) = self.campaign_named(name) else { return };
                if c.ready() {
                    let id = c.id.clone();
                    self.at.campaigns.chosen = name.into();
                    return self.open_campaign(ui, &id);
                }
                let text = format!("{}\n\n{}", self.campaign_missing(c), self.t("files-how"));
                let from = self.campaign_source(c);
                self.no_files(ui, &self.campaign_title(c), text, &from);
            }
            (What::Press, _) if name.starts_with("mission:") => {
                let Some(items) = self.campaign_open().map(|c| self.mission_items(c)) else { return };
                if items.items.iter().any(|i| i.id == e.id && i.locked) {
                    return;
                }
                if self.choose_row("campaign", &items, name) {
                    self.play(ui, false);
                }
            }
            _ => {}
        }
    }

    /// Where its files are to be had: the page of a campaign made by players,
    /// else its game.
    fn campaign_source(&self, c: &Campaign) -> String {
        let from = c.id.strip_prefix("library:").filter(|id| self.world.sources.iter().any(|s| s.id == *id));
        from.unwrap_or(&c.source).into()
    }

    /// Something needs files that are not there. `from`: the game (`s2`) or
    /// source that has them.
    pub(crate) fn no_files(&mut self, ui: &mut Ui, title: &str, text: String, from: &str) {
        let q = crate::menu::Question { title: title.into(), text, ..self.question("", "", &["ok", "files-here"]) };
        self.over(ui, None, Place::Center, Over::Ask(q, Then::Source(from.into())));
    }

    fn play(&mut self, ui: &mut Ui, together: bool) {
        let Some(c) = self.campaign_open() else { return };
        let items = self.mission_items(c);
        let Some(m) = self.chosen_row(&items, &self.at.campaign.list).and_then(|n| c.mission(n.strip_prefix("mission:")?)) else {
            return;
        };
        let (campaign, mission, difficulty) = (c.id.clone(), m.id.clone(), self.at.campaign.difficulty);
        if m.path().is_none() {
            let (title, text) = (self.cat(&m.title), format!("{}\n\n{}", self.t("mission-no-file"), self.t("files-how")));
            let from = self.campaign_source(c);
            return self.no_files(ui, &title, text, &from);
        }
        // whoever waits in our room comes along
        if together || self.world.host() && self.others() {
            let name = self.cat(&m.title);
            self.wait_for_map(&name);
            self.out(Out::OpenMission { campaign, mission, difficulty });
            return self.open(ui, "free");
        }
        self.out_alone(ui, Out::Mission { campaign, mission, difficulty });
    }
}
