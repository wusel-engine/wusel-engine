// SPDX-License-Identifier: GPL-3.0-or-later

//! Matches of others: in the local network and wherever the client looks;
//! friends; rated matches.

use super::{List, named, ranked as rank};
use crate::{
    menu::{Menu, Over, Question, Then},
    out::{Errand, Out},
    words::plain,
    world::*,
};
use wusel_input::action::Action;
use wusel_ui::{
    node::Sign,
    page::*,
    ui::{Event, Place, Ui, What},
};

#[derive(Default)]
pub struct Online {
    /// 0: matches, 1: friends.
    pub tab: usize,
    pub rooms: List,
    pub friends: List,
    /// A code or an address; on the other tab a friend.
    pub code: String,
    pub friend: String,
    pub ladder: usize,
    /// They have been asked whether they want to play over the internet.
    pub asked: bool,
    /// Those of the local network, not those from afar, once somebody has chosen (Settlers IV).
    pub lan: Option<bool>,
    /// Only matches somebody they know takes part in (Settlers IV: the friends are no tab there, but a filter).
    pub known: bool,
    /// Which tab of the profile is open in our own menus: 0 the profile, 1 the friends, 2 the account.
    pub face: usize,
}

impl Menu {
    fn room_note(&self, r: &Room) -> String {
        let players = format!("{}/{}", r.players, r.most);
        // (which release it needs matters more than whose it is, and the line has no room for both)
        let place = match r.needs {
            Some(_) => String::new(),
            None if r.lan => self.t("room-lan"),
            None if r.friends => self.t("room-friends"),
            None if self.world.can.lan && self.world.online.service == Service::On => self.t("room-online"),
            None => String::new(),
        };
        let running = match r.replay {
            true => self.t("room-replay"),
            false if r.running => self.t("room-running"),
            false => String::new(),
        };
        let cheats = if r.cheats { self.t("with-cheats") } else { String::new() };
        Menu::line(&[&self.needs_note(r.needs.as_ref()), &r.map, &players, &place, &running, &cheats])
    }

    /// "Kim (since December 2026)": with whom one plays.
    pub(super) fn known_since(&self, name: &str, since: &str) -> String {
        if since.is_empty() { name.into() } else { self.tw("name-since", &[("name", name), ("month", since)]) }
    }

    /// (Not in the line itself: a narrow list leaves out what stands beside a name if it is too long.)
    pub(super) fn account_since(&self, since: &str) -> String {
        if since.is_empty() { String::new() } else { self.tw("account-since", &[("month", since)]) }
    }

    /// Why nobody here can join it.
    fn room_problem(&self, r: &Room) -> Option<String> {
        let missing: Vec<_> = r.games.iter().copied().filter(|g| !self.world.installed(tag(*g))).collect();
        if !missing.is_empty() {
            return Some(self.tw("lacks", &[("games", &Menu::badges(&missing))]));
        }
        (r.players >= r.most && !r.watchable).then(|| self.t("room-full"))
    }

    fn room_items(&self) -> Items {
        let l = &self.at.online.rooms;
        let known = self.at.online.known && self.one_page();
        let lan = self.one_page().then(|| self.shows_lan());
        let shown = |r: &&Room| self.lists_any(l, &r.games) && lan.is_none_or(|on| r.lan == on) && (!known || lan == Some(true) || self.with_friends(r));
        self.kept("room-list", l, || {
            let make = |r: &Room| {
                let item = Item {
                    badge: r.games.first().map_or("", |g| self.badge_of(tag(*g))).into(),
                    note: self.room_note(r).into(),
                    cells: self.room_cells(r).into(),
                    ..Item::new(self.id(&format!("room:{}", r.id)), &r.name)
                };
                match self.room_problem(r) {
                    Some(why) => Menu::lock(Item { help: why.into(), ..item }),
                    None => self.needy(item, r.needs.as_ref(), false),
                }
            };
            let mut all: Vec<&Room> = self.world.online.rooms.iter().filter(shown).collect();
            if self.is_page_of_four() {
                // (those with friends first)
                all.sort_by_key(|r| !self.with_friends(r));
            }
            all.into_iter().map(make).collect()
        })
    }

    /// The same in columns: its map, how many are there, and what else matters.
    fn room_cells(&self, r: &Room) -> Vec<std::rc::Rc<str>> {
        let state = match () {
            _ if r.needs.is_some() => self.needs_note(r.needs.as_ref()),
            _ if r.replay => self.t("room-replay"),
            _ if r.running => self.t("room-running"),
            _ if r.friends => self.t("room-friends"),
            _ if r.cheats => self.t("with-cheats"),
            _ => String::new(),
        };
        [r.map.clone(), format!("{}/{}", r.players, r.most), state].map(Into::into).to_vec()
    }

    /// Whether the page of Settlers IV shows the local network: as chosen, else where the internet is not used.
    fn shows_lan(&self) -> bool {
        let can = &self.world.can;
        can.lan && self.at.online.lan.unwrap_or(self.world.online.service != Service::On)
    }

    /// The map of a match, if it is here: those with others tell only its name.
    fn map_of_room(&self, r: &Room) -> Option<wusel_ui::draw::Pic> {
        let m = self.world.maps.iter().find(|m| self.cat(&m.name) == r.map)?;
        self.pic(Picture::Map(m.path()?.to_path_buf()))
    }

    /// The matches of others in the menu of Settlers IV: over them whoever plays, and the way in by a code.
    fn online_of_four(&self) -> Page {
        let (o, can, net) = (&self.at.online, &self.world.can, &self.world.online);
        let new = matches!(net.service, Service::New { .. });
        let lan = self.shows_lan();
        let mut p = Page::new("online", "online", &self.t("original-multi"));
        if let Some(s) = self.state(&net.state, "looking") {
            p = p.note(&s);
        }
        let last = usize::from(can.ranked && !new) + usize::from(can.lan);
        p = p.with("tabs", Body::Pick(self.net_tabs(if lan { last } else { 0 })));
        if !lan && can.friends && !new && self.is_drawn() {
            let names = vec![self.t("rooms-all"), self.t("rooms-friends")];
            p = p.with("kind", Body::Pick(self.pick("room-known", "", names, o.known as usize)));
        } else if !lan && can.friends && !new {
            let known = Entry::new(self.id("room-known"), &self.t("rooms-friends"), &self.t("rooms-friends-help"), Value::Switch(o.known));
            p = p.with("known", Body::Options(vec![known].into()));
        }
        let name = net.account.as_ref().and_then(|a| a.names.get(a.at)).cloned().or_else(|| self.world.people.first().map(|p| p.name.clone())).unwrap_or_default();
        let me = named(self.small("profile", "profile", None), if name.is_empty() { "…" } else { &name });
        p = p.with("account", self.small_items("online-account", vec![me]));
        if can.code || can.lan {
            let hint = if can.code && !lan { "code-hint" } else { "address-hint" };
            p = p.with("code", self.search("code", &o.code, hint)).code(self.id("code"));
            p = p.with("join", self.small_items("online-join", vec![self.small_if(!o.code.trim().is_empty(), "join-code", "join-short", None)]));
        }
        p = p.with("host", self.small_items("online-host", vec![self.small("host", "create-game", None)]));
        let items = self.room_items();
        let of = |name: &str| net.rooms.iter().find(|r| name.strip_prefix("room:") == Some(r.id.as_str()));
        // (the matches of the local network are there all the same)
        let away = self.is_ours() && !lan && net.service == Service::On && net.rooms.is_empty() && matches!(net.state, Net::Failed(_));
        match self.seen_row(&items, &o.rooms).and_then(|n| of(&n)) {
            None if away => {
                let text = if can.lan { "online-away-text" } else { "online-away-check" };
                p = p.with("story", self.empty("online-away", text)).with("act", Body::Items(Items::new("online-act", vec![self.main("look-again", "online-again", None)])));
            }
            Some(r) => {
                let mut story = self.room_story(r);
                if let Body::Story { pic, .. } = &mut story {
                    *pic = self.map_of_room(r);
                }
                p = p.with("list", Body::Items(items.clone())).with("story", story);
            }
            None => {
                let text = match net.service {
                    _ if o.known && !lan && !net.rooms.is_empty() => "rooms-none-friends",
                    _ if lan => "rooms-none-lan",
                    Service::On => "rooms-none-text",
                    _ => "rooms-none-off",
                };
                p = p.with("story", self.empty("rooms-none", text));
            }
        }
        if let Some(r) = self.chosen_row(&items, &o.rooms).and_then(|n| of(&n)) {
            let join = match &r.needs {
                Some(n) => self.release_button("join", n, "join"),
                None => Item { note: r.name.as_str().into(), ..self.main("join", if r.replay { "watch-match" } else { "join" }, Some(Sign::Flag)) },
            };
            let mut act = vec![join];
            if r.watchable && can.watch && r.needs.is_none() {
                act.push(self.small("watch", "watch-match", None));
            }
            p = p.with("act", Body::Items(Items::new("online-act", act)));
        }
        let mut more = Vec::new();
        more.extend(self.online_button());
        if net.rooms.is_empty() {
            more.push(self.discord());
        }
        more.extend(self.offer());
        if !more.is_empty() {
            p = p.with("more", self.small_items("online-more", more));
        }
        p.hint(Action::Confirm, &self.t("hint-choose"))
    }

    /// The matches from afar, those for a place in the ranking, and those of the local network.
    fn net_tabs(&self, at: usize) -> Pick {
        let can = &self.world.can;
        let mut tabs = vec![self.t("net-online")];
        tabs.extend((can.ranked && !matches!(self.world.online.service, Service::New { .. })).then(|| self.t("league")));
        tabs.extend(can.lan.then(|| self.t("net-lan")));
        Pick { tabs: true, ..self.pick("net", "", tabs, at) }
    }

    /// A friend takes part, or it is open for friends.
    fn with_friends(&self, r: &Room) -> bool {
        let there = |f: &Friend| matches!(&f.state, Presence::In(x) if x.id == r.id) || r.people.iter().any(|p| p.0 == f.name);
        r.friends || self.world.online.friends.iter().any(there)
    }

    pub(crate) fn friend_items(&self) -> Items {
        self.kept("friend-list", &self.at.online.friends, || {
            let o = &self.world.online;
            let since = |name: &String| o.since.get(name).map_or_else(String::new, |s| self.account_since(s));
            let mut all = Vec::new();
            for (id, name) in &o.incoming {
                let item = Item { sign: Some(Sign::Star), note: self.t("friend-asks").into(), help: since(name).into(), ..Item::new(self.id(&format!("request:{id}")), name) };
                all.push(item);
            }
            for f in &o.friends {
                let (note, sign) = match &f.state {
                    Presence::Offline => (self.t("friend-offline"), None),
                    Presence::Online => (self.t("friend-online"), Some(Sign::Person)),
                    Presence::Elsewhere(what) => (self.tw("friend-plays", &[("game", what)]), Some(Sign::Person)),
                    Presence::Here => (self.t("friend-here"), Some(Sign::Person)),
                    Presence::In(r) => (self.tw("friend-in", &[("map", &r.map)]), Some(Sign::Flag)),
                };
                let (note, sign) = match (f.away, &f.state) {
                    (false, _) | (_, Presence::Offline) => (note, sign),
                    (true, Presence::Online) => (self.t("friend-away"), Some(Sign::Moon)),
                    // (one can still join them)
                    (true, Presence::In(_)) => (self.tw("friend-also-away", &[("what", &note)]), sign),
                    (true, _) => (self.tw("friend-also-away", &[("what", &note)]), Some(Sign::Moon)),
                };
                all.push(Item { sign, note: note.into(), help: self.account_since(&f.since).into(), ..Item::new(self.id(&format!("friend:{}", f.id)), &f.name) });
            }
            for (id, name) in &o.outgoing {
                all.push(Item { note: self.t("friend-asked").into(), ..Item::new(self.id(&format!("request:{id}")), name) });
            }
            all
        })
    }

    fn room_story(&self, r: &Room) -> Body {
        let games: Vec<String> = r.games.iter().map(|g| self.t(&format!("game-{}", tag(*g)))).collect();
        let mut lines = vec![
            r.map.clone(),
            self.tw(if r.replay { "room-watchers" } else { "room-players" }, &[("n", &r.players.to_string()), ("most", &r.most.to_string())]),
            games.join(", "),
            self.tw("version", &[("version", &r.version)]),
        ];
        if !r.people.is_empty() {
            let all: Vec<String> = r.people.iter().map(|(name, since)| self.known_since(name, since)).collect();
            lines.insert(2, all.join(", "));
        }
        if r.replay {
            lines.push(self.t("room-replay-text"));
        }
        if r.modded {
            lines.push(self.t("room-modded"));
        }
        if r.cheats {
            lines.push(self.t("with-cheats"));
        }
        let other = r.needs.as_ref().map(|n| self.needs_words(n, false));
        let problem = self.room_problem(r).or(other).map_or(String::new(), |p| format!("*{}*\n\n", plain(&p)));
        Body::Story { title: r.name.as_str().into(), text: format!("{problem}{}", plain(&lines.join("\n"))).into(), pic: None }
    }

    /// The friends are shown, not the matches: here, or as a tab of the profile.
    pub(crate) fn at_friends(&self) -> bool {
        let o = &self.at.online;
        self.world.can.friends && if self.page() == "profile" { o.face == 1 } else { o.tab == 1 }
    }

    pub(crate) fn online(&self) -> Page {
        let (o, can, net) = (&self.at.online, &self.world.can, &self.world.online);
        // (friends and rated matches are the service's, and nobody has asked it for anything yet)
        let new = matches!(net.service, Service::New { .. });
        let friends = self.at_friends() && !new;
        if self.one_page() && !friends {
            return self.online_of_four();
        }
        let mut p = Page::new("online", "online", &self.t(if self.world.only.is_some() { "original-multi" } else { "online" }));
        if self.one_page() {
            // (a page of its own, from the profile)
            p.title = self.t("friends").into();
        } else if can.friends && !new {
            let names = vec![self.t("tab-rooms"), self.t("friends")];
            p = p.with("tabs", Body::Pick(Pick { tabs: true, ..self.pick("tab", "", names, friends as usize) }));
        }
        if let Some(s) = self.state(&net.state, "looking") {
            p = p.note(&s);
        }
        let mut act = Vec::new();
        if friends {
            let items = self.friend_items();
            let of = |name: &str| net.friends.iter().find(|f| name.strip_prefix("friend:") == Some(f.id.as_str()));
            let chosen = self.chosen_row(&items, &o.friends);
            if items.items.is_empty() {
                p = p.with("story", self.empty("friends-none", "friends-none-text"));
            } else {
                p = p.with("list", Body::Items(items.clone()));
                if let Some(r) = self.seen_row(&items, &o.friends).and_then(|n| of(&n)).and_then(|f| if let Presence::In(r) = &f.state { Some(r) } else { None }) {
                    p = p.with("story", self.room_story(r));
                }
            }
            if let Some(name) = &chosen {
                if let Some(f) = of(name) {
                    if let Presence::In(r) = &f.state {
                        act.push(match &r.needs {
                            Some(n) => self.release_button("join", n, "join"),
                            None => Item { note: f.name.as_str().into(), ..self.main("join", "join", Some(Sign::Flag)) },
                        });
                    }
                    act.push(self.small("remove", "friend-remove", Some(Sign::Cross)));
                } else if net.incoming.iter().any(|r| name.strip_prefix("request:") == Some(r.0.as_str())) {
                    act.push(self.main("accept", "accept", Some(Sign::Check)));
                    act.push(self.small("decline", "decline", Some(Sign::Cross)));
                } else {
                    act.push(self.small("decline", "withdraw", Some(Sign::Cross)));
                }
            }
            p = p.with("code", self.search("code", &o.friend, "friend-hint")).code(self.id("code"));
            if !o.friend.trim().is_empty() {
                act.push(self.small("add-friend", "add-friend", Some(Sign::Plus)));
            }
        } else {
            let items = self.room_items();
            let of = |name: &str| net.rooms.iter().find(|r| name.strip_prefix("room:") == Some(r.id.as_str()));
            let (game, tags) = self.game_tabs(&o.rooms.game, |t| net.rooms.iter().any(|r| r.games.iter().any(|g| tag(*g) == t)));
            if tags.len() > 2 {
                p = p.with("game", Body::Pick(Pick { tabs: !can.friends || new, ..game }));
            }
            match self.seen_row(&items, &o.rooms).and_then(|n| of(&n)) {
                Some(r) => p = p.with("list", Body::Items(items.clone())).with("story", self.room_story(r)),
                None => {
                    let text = match net.service {
                        Service::Off => "rooms-none-off",
                        Service::New { .. } => "rooms-none-lan",
                        Service::On if can.lan => "rooms-none-online",
                        _ => "rooms-none-text",
                    };
                    p = p.with("story", self.empty("rooms-none", text));
                }
            }
            if !o.code.trim().is_empty() {
                act.push(named(self.main("join-code", "join-code", Some(Sign::Flag)), &self.tw("join-this", &[("code", o.code.trim())])));
            }
            if let Some(r) = self.chosen_row(&items, &o.rooms).and_then(|n| of(&n)) {
                let join = match &r.needs {
                    Some(n) => self.release_button("join", n, "join"),
                    None => Item { note: r.name.as_str().into(), ..self.main("join", if r.replay { "watch-match" } else { "join" }, Some(Sign::Flag)) },
                };
                act.push(if act.is_empty() { join } else { Item { key: None, ..rank(join, Rank::Small) } });
                if r.watchable && can.watch && r.needs.is_none() {
                    act.push(self.small("watch", "watch-match", None));
                }
            }
            if can.code || can.lan {
                p = p.with("code", self.search("code", &o.code, if can.code { "code-hint" } else { "address-hint" })).code(self.id("code"));
            }
        }
        if !act.is_empty() {
            p = p.with("act", Body::Items(Items::new("online-act", act)));
        }
        if let Some(a) = &net.account {
            let name = a.names.get(a.at).cloned().unwrap_or_default();
            let item = named(self.small("account", "account", Some(Sign::Person)), &name);
            p = p.with("account", self.small_items("online-account", vec![item]));
        }
        let mut more = vec![self.small("host", "host", Some(Sign::Plus))];
        more.extend(self.online_button());
        if can.ranked && !new {
            more.push(self.small("ranked", "ranked", Some(Sign::Star)));
        }
        more.extend(self.offer());
        if let (Some(c), true) = (&net.friend_code, friends) {
            more.push(named(self.small("copy-friend", "copy-friend", None), &self.tw("friend-code", &[("code", c)])));
        }
        if let (Some(seen), true) = (net.seen, friends) {
            more.push(self.seen_item("seen-as", seen));
        }
        // (while nobody has a match open there is somebody to ask, and room to say so)
        if !friends && net.rooms.is_empty() {
            more.push(self.discord());
        }
        p.with("more", self.small_items("online-more", more)).with("help", Body::Explain(2)).hint(Action::Confirm, &self.t("hint-choose"))
    }

    fn ladders(&self) -> Vec<&Ladder> {
        self.world.online.ladders.iter().filter(|l| self.world.offers(tag(l.game))).collect()
    }

    /// Which ladder is shown.
    fn ladder_at(&self) -> usize {
        let all = self.ladders();
        let own = self.world.alone().and_then(|g| all.iter().position(|l| l.game == g));
        own.unwrap_or(self.at.online.ladder).min(all.len().saturating_sub(1))
    }

    pub(crate) fn ranked(&self) -> Page {
        let net = &self.world.online;
        let mut p = Page::new("ranked", "ranked", &self.t("ranked"));
        let (at, ladders) = (self.ladder_at(), self.ladders());
        if self.is_ours() {
            // (the same tabs as over the matches)
            p.title = self.t("original-multi").into();
            p = p.with("tabs", Body::Pick(self.net_tabs(1)));
        }
        if ladders.len() > 1 {
            let names = ladders.iter().map(|l| badge(tag(l.game)).into()).collect();
            p = p.with("game", Body::Pick(Pick { tabs: true, ..self.pick("ladder", "", names, at) }));
        }
        let Some(ladder) = ladders.get(at) else {
            return p.with("story", self.empty("ranked-none", "ranked-none-text"));
        };
        let seek = match &net.seeking {
            Some((g, n)) if *g == ladder.game => {
                let note = self.tw("seeking", &[("n", &n.to_string())]);
                Item { note: note.into(), ..self.main("seek", "seek-stop", Some(Sign::Cross)) }
            }
            Some(_) => Item { locked: true, help: self.t("seek-other").into(), ..self.main("seek", "seek", Some(Sign::Star)) },
            None => self.main("seek", "seek", Some(Sign::Star)),
        };
        p = p.with("main", Body::Items(Items::new("ranked-main", vec![seek])));
        let own = match ladder.own {
            Some((place, rating)) => self.tw("own-rating", &[("place", &place.to_string()), ("rating", &rating.to_string())]),
            None => self.t("no-rating"),
        };
        let text = format!("*{}*\n\n{}", plain(&own), plain(&self.t("ranked-text")));
        p = p.with("story", Body::Story { title: self.t(&format!("game-{}", tag(ladder.game))).into(), text: text.into(), pic: None });
        let rows = ladder.rows.iter().enumerate().map(|(n, r)| {
            let note = self.tw("ladder-row", &[("rating", &r.rating.to_string()), ("won", &r.won.to_string()), ("played", &r.played.to_string())]);
            Item { badge: (n + 1).to_string().into(), note: note.into(), ..Item::new(self.id(&format!("rank:{n}")), &r.name) }
        });
        let rows: Vec<Item> = rows.collect();
        if !rows.is_empty() {
            p = p.with("list", Body::Items(Items::new("ladder-list", rows)));
        }
        p.with("help", Body::Explain(2)).first("seek")
    }

    pub(crate) fn on_online(&mut self, ui: &mut Ui, e: &Event, name: &str) {
        let friends = self.at_friends();
        match (&e.what, name) {
            (What::Choose(n), "tab") => self.at.online.tab = *n,
            (What::Switch(on), "room-known") => self.at.online.known = *on,
            (What::Press, "look-again") => self.out(Out::Look(true)),
            (What::Choose(n), "room-known") => self.at.online.known = *n == 1,
            (What::Choose(1), "net") if self.page() == "ranked" => {}
            (What::Choose(n), "net") if self.page() == "ranked" => {
                self.at.online.lan = Some(*n > 1);
                self.open(ui, "online");
            }
            // (the matches for a place in the ranking have a page of their own)
            (What::Choose(1), "net") if self.world.can.ranked && !matches!(self.world.online.service, Service::New { .. }) => self.open(ui, "ranked"),
            (What::Choose(n), "net") => self.at.online.lan = Some(*n > 0),
            (What::Choose(n), "ladder") => self.at.online.ladder = *n,
            (What::Choose(n), "game") => {
                let net = &self.world.online;
                let (_, tags) = self.game_tabs("", |t| net.rooms.iter().any(|r| r.games.iter().any(|g| tag(*g) == t)));
                self.at.online.rooms.game = tags.get(*n).copied().unwrap_or("").into();
            }
            (What::Text(t), "code") if friends => self.at.online.friend = t.clone(),
            (What::Text(t), "code") => self.at.online.code = t.clone(),
            (What::Press, "seek") => {
                let seeking = self.world.online.seeking.is_some();
                let game = self.ladders().get(self.ladder_at()).map(|l| l.game);
                self.out(Out::Seek(game.filter(|_| !seeking)));
            }
            (What::Press, "seen-as") => self.over(ui, Some(e.seat), Place::At(e.id), Over::Choose(name.into(), e.seat)),
            (What::Press, "add-friend") => {
                let who = std::mem::take(&mut self.at.online.friend);
                self.out(Out::AddFriend(who.trim().into()));
            }
            (What::Press, "join-code") => {
                let code = self.at.online.code.trim().to_string();
                ui.notify(&self.t("joining"), 4.0);
                self.out_alone(ui, Out::JoinCode(code));
            }
            (What::Press, "host") => {
                // the first kind of room that others can find
                let can = self.world.can;
                let public = can.public && !self.asks_first(Door::Public);
                let door = if public { Door::Public } else if can.lan { Door::Lan } else { Door::Code };
                let before = std::mem::replace(&mut self.world.lobby.door, door);
                self.out(Out::Door(door));
                self.door_moved(before);
                self.open(ui, "free");
            }
            (What::Press, "go-online" | "online-on") => _ = self.on_online_button(ui, name),
            (What::Press, "copy-friend") => {
                if let Some(c) = self.world.online.friend_code.clone() {
                    self.copy(ui, c);
                }
            }
            (What::More, "account") => self.open(ui, "account"),
            (What::Press, "join" | "watch" | "accept" | "decline" | "remove") => self.with_chosen(ui, name),
            (What::Press, _) if name.starts_with("room:") || name.starts_with("friend:") || name.starts_with("request:") => {
                let items = if friends { self.friend_items() } else { self.room_items() };
                if self.choose_row(if friends && self.page() == "profile" { "profile" } else { "online" }, &items, name) {
                    self.with_chosen(ui, if name.starts_with("request:") { "accept" } else { "join" });
                }
            }
            _ => _ = self.follow(ui, e, name),
        }
    }

    /// One of the things friends can see of whoever plays here.
    pub(crate) fn seen_item(&self, name: &str, seen: Seen) -> Item {
        let sign = match seen {
            Seen::Online => Sign::Person,
            Seen::Away => Sign::Moon,
            Seen::Invisible => Sign::Eye,
        };
        self.small(name, &format!("seen-{}", seen.word()), Some(sign))
    }

    /// All of them, to choose from.
    pub(crate) fn seen_items(&self) -> Option<Items> {
        let now = self.world.online.seen?;
        let items = Seen::ALL.iter().enumerate().map(|(n, s)| self.seen_item(&format!("choice:{n}"), *s)).collect();
        Some(Items { chosen: Seen::ALL.iter().position(|s| *s == now), ..Items::new("choice", items) })
    }

    pub(crate) fn seen_chosen(&mut self, choice: usize) {
        let Some(&seen) = Seen::ALL.get(choice) else { return };
        if self.world.online.seen.is_some_and(|now| now != seen) {
            self.world.online.seen = Some(seen);
            self.out(Out::Seen(seen));
        }
    }

    /// Do something with the room or friend that is chosen.
    fn with_chosen(&mut self, ui: &mut Ui, what: &str) {
        let friends = self.at_friends();
        let (items, list) = if friends { (self.friend_items(), &self.at.online.friends) } else { (self.room_items(), &self.at.online.rooms) };
        let Some(name) = self.chosen_row(&items, list) else { return };
        let Some((_, id)) = name.split_once(':') else { return };
        let id = id.to_string();
        let net = &self.world.online;
        let friend = net.friends.iter().find(|f| friends && f.id == id);
        match what {
            "join" | "watch" => {
                let room = match friend.map(|f| &f.state) {
                    Some(Presence::In(r)) => Some(r),
                    Some(_) => None,
                    None => net.rooms.iter().find(|r| r.id == id),
                };
                let Some(r) = room.cloned() else { return };
                if let Some(why) = self.room_problem(&r) {
                    return self.error(ui, &why);
                }
                if let Some(n) = &r.needs {
                    return self.to_release(ui, n, Errand::Room(r.id));
                }
                ui.notify(&self.t("joining"), 4.0);
                self.out_alone(ui, if what == "join" { Out::Join(r.id) } else { Out::Watch(r.id) });
            }
            "accept" if net.incoming.iter().any(|r| r.0 == id) => self.out(Out::AnswerFriend { id, yes: true }),
            "accept" => {}
            "decline" => self.out(Out::AnswerFriend { id, yes: false }),
            _ => {
                let Some(f) = friend else { return };
                let q = Question { text: self.tw("ask-friend-text", &[("name", &f.name)]), ..self.question("friend-remove", "", &["no", "friend-remove"]) };
                self.over(ui, None, Place::Center, Over::Ask(q, Then::Do(vec![Out::RemoveFriend(id)])));
            }
        }
    }
}
