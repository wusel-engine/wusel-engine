// SPDX-License-Identifier: GPL-3.0-or-later

//! Whoever plays here, and in Settlers IV their friends beside it, on one page: what they played last, what they have
//! achieved, and the ways to everything else about them.

use super::named;
use crate::{menu::Menu, out::Out, words::plain, world::*};
use wusel_ui::{
    node,
    page::*,
    ui::{Event, Ui, What},
};

/// So many of the last matches, and of the newest achievements.
const LAST: usize = 6;
const NEWEST: usize = 3;

impl Menu {
    /// In our own menus the friends and the account are tabs of this page: which there are.
    fn profile_tabs(&self) -> Vec<usize> {
        if !self.is_ours() || !self.has_profile() {
            return Vec::new();
        }
        let friends = self.world.can.friends && !matches!(self.world.online.service, Service::New { .. });
        [Some(0), friends.then_some(1), Some(2)].into_iter().flatten().collect()
    }

    pub(crate) fn profile(&self) -> Page {
        let faces = self.profile_tabs();
        if faces.is_empty() {
            return self.profile_alone();
        }
        let face = if faces.contains(&self.at.online.face) { self.at.online.face } else { 0 };
        let mut p = match face {
            1 => self.online(),
            2 => self.account(),
            _ => self.profile_alone(),
        };
        // (what has a tab of its own needs no button, and what is about matches is not here)
        let gone = match face {
            1 => ["host", "ranked", "offer", "discord"],
            _ => ["account", "friends", "add-friend", "copy-friend"],
        };
        p.parts.retain(|x| match face {
            0 => !["friends", "code"].contains(&x.slot),
            _ => !["tabs", "account"].contains(&x.slot),
        });
        for x in p.parts.iter_mut().filter(|x| x.slot == "more") {
            if let Body::Items(l) = &mut x.body {
                l.items = l.items.iter().filter(|i| !gone.iter().any(|g| i.id == node::id(g))).cloned().collect();
            }
        }
        p.parts.retain(|x| !matches!(&x.body, Body::Items(l) if x.slot == "more" && l.items.is_empty()));
        let name = |f: &usize| self.t(["profile", "friends", "account"][*f]);
        let at = faces.iter().position(|f| *f == face).unwrap_or(0);
        let tabs = Pick { tabs: true, ..self.pick("profile-tab", "", faces.iter().map(name).collect(), at) };
        (p.id, p.kind, p.title) = (self.id("profile"), "profile".into(), self.t("profile").into());
        p.with("tabs", Body::Pick(tabs))
    }

    /// Without what stands in tabs beside it.
    fn profile_alone(&self) -> Page {
        let (w, net) = (&self.world, &self.world.online);
        let account = net.account.as_ref();
        let name = account.and_then(|a| a.names.get(a.at)).cloned().or_else(|| w.people.first().map(|p| p.name.clone())).unwrap_or_default();
        let name = if name.trim().is_empty() { self.t("profile") } else { name };
        let mut p = Page::new("profile", "profile", &self.t("profile"));

        // who it is, and how far they have come
        let mut lines = Vec::new();
        for l in net.ladders.iter().filter(|l| w.offers(tag(l.game))) {
            lines.extend(l.own.map(|(place, rating)| self.tw("profile-rank", &[("place", &place.to_string()), ("rating", &rating.to_string())])));
        }
        let done = w.honours.iter().filter(|h| h.done).count();
        if !w.honours.is_empty() {
            lines.push(self.tw("honours-done", &[("done", &done.to_string()), ("all", &w.honours.len().to_string())]));
        }
        p = p.with("story", Body::Story { title: name.as_str().into(), text: plain(&lines.join("\n")).into(), pic: None });

        // the last matches: a press shows what there is of each
        let one = |r: &Replay| Item {
            note: Menu::line(&[&r.map, &r.when]).into(),
            pic: r.picture.clone().and_then(|p| self.pic(p)),
            map: true,
            ..Item::new(self.id(&format!("last:{}", r.id)), &r.name)
        };
        let last: Vec<Item> = w.replays.iter().filter(|r| w.offers_any(&r.games)).take(LAST).map(one).collect();
        if !last.is_empty() {
            p = p.with("list", Body::Items(Items::new("profile-last", last)));
        }
        let one = |h: &Honour| Item { note: h.text.as_str().into(), pic: self.pic(Picture::Honour(h.id.clone())), ..Item::new(self.id(&format!("shown:{}", h.id)), &h.name) };
        let newest: Vec<Item> = w.honours.iter().filter(|h| h.done).take(NEWEST).map(one).collect();
        if self.has_profile() && !newest.is_empty() {
            p = p.with("honours", Body::Items(Items::new("profile-honours", newest)));
        }

        // the friends, those who are there first
        let service = w.can.friends && !matches!(net.service, Service::New { .. });
        let beside = self.has_profile();
        if service && beside {
            let there = |i: &Item| i.sign.is_none();
            let mut all: Vec<Item> = self.friend_items().items.iter().map(|i| Item { note: i.note.clone(), ..i.clone() }).collect();
            all.sort_by_key(there);
            p = p.with("friends", Body::Items(Items::new("profile-friends", all)));
            p = p.with("code", self.search("code", &self.at.online.friend, "friend-hint")).code(self.id("code"));
        } else if beside {
            p = p.with("friends", Body::Items(Items::new("profile-friends", Vec::new())));
        }

        // (what stands over the two lists, and in them while there is nothing)
        let over = |name: &str, key: &str, none: &str| Item { help: self.t(none).into(), ..Item::new(self.id(name), &self.t(key)) };
        p.aside = vec![over("profile-last", "profile-last", "replays-none-text"), over("friends", "friends", if service { "friends-none-text" } else { "friends-offline" })];

        let mut more = Vec::new();
        if service && beside && !self.at.online.friend.trim().is_empty() {
            more.push(self.small("add-friend", "add-friend", None));
        }
        if service && !beside {
            // (the other menus have a page for them, and here no room on small screens)
            more.push(self.small("friends", "friends", None));
        }
        if let (Some(c), true) = (&net.friend_code, service) {
            more.push(named(self.small("copy-friend", "copy-friend", None), &self.tw("friend-code", &[("code", c)])));
        }
        more.extend(net.seen.filter(|_| service).map(|s| self.seen_item("seen-as", s)));
        if !service {
            more.extend(self.online_button());
        }
        more.push(self.small("account", "account", None));
        for (name, on) in [("replays", !w.replays.is_empty()), ("honours", !w.honours.is_empty()), ("people", w.can.people > 1)] {
            if on {
                more.push(self.small(name, name, None));
            }
        }
        p.with("more", self.small_items("profile-more", more)).with("help", Body::Explain(2)).hint(wusel_input::action::Action::Confirm, &self.t("hint-choose"))
    }

    pub(crate) fn on_profile(&mut self, ui: &mut Ui, e: &Event, name: &str) {
        let faces = self.profile_tabs();
        match (&e.what, name) {
            (What::Choose(n), "profile-tab") => {
                self.at.online.face = faces.get(*n).copied().unwrap_or(0);
                if self.at.online.face == 2 {
                    self.out(Out::LookAccount);
                }
            }
            _ if self.at.online.face == 1 && faces.contains(&1) => self.on_online(ui, e, name),
            _ if self.at.online.face == 2 && !faces.is_empty() => self.on_account(ui, e, name),
            (What::Press, _) if name.starts_with("last:") => {
                self.at.replays.chosen = format!("replay:{}", &name[5..]);
                self.open(ui, "replays");
            }
            (What::Press, _) if name.starts_with("shown:") => {
                self.at.honours.chosen = format!("honour:{}", &name[6..]);
                self.open(ui, "honours");
            }
            // (what can be done with a friend stands on the page of the friends)
            (What::Press, _) if name.starts_with("friend:") || name.starts_with("request:") => {
                self.at.online.friends.chosen = name.into();
                self.at.online.tab = 1;
                self.open(ui, "online");
            }
            (What::Press, "friends") => {
                self.at.online.tab = 1;
                self.open(ui, "online");
            }
            (What::Text(t), "code") => self.at.online.friend = t.clone(),
            (What::Press, "account") => self.open(ui, "account"),
            _ => self.on_online(ui, e, name),
        }
    }
}
