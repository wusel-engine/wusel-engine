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
}

impl Menu {
    fn room_note(&self, r: &Room) -> String {
        let players = format!("{}/{}", r.players, r.most);
        // (which release it needs matters more than whose it is, and the line has no room for both)
        let place = match r.needs {
            Some(_) => String::new(),
            None if r.lan => self.t("room-lan"),
            None if r.friends => self.t("room-friends"),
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
        let game = self.game_of(l);
        let shown = |r: &&Room| game.is_empty() || r.games.iter().any(|g| tag(*g) == game);
        self.kept("room-list", l, || {
            let make = |r: &Room| {
                let item = Item {
                    badge: r.games.first().map_or("", |g| self.badge_of(tag(*g))).into(),
                    note: self.room_note(r).into(),
                    ..Item::new(self.id(&format!("room:{}", r.id)), &r.name)
                };
                match self.room_problem(r) {
                    Some(why) => Menu::lock(Item { help: why.into(), ..item }),
                    None => self.needy(item, r.needs.as_ref(), false),
                }
            };
            self.world.online.rooms.iter().filter(shown).map(make).collect()
        })
    }

    fn friend_items(&self) -> Items {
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

    pub(crate) fn online(&self) -> Page {
        let (o, can, net) = (&self.at.online, &self.world.can, &self.world.online);
        let friends = o.tab == 1 && can.friends;
        let mut p = Page::new("online", "online", &self.t(if self.world.only.is_some() { "original-multi" } else { "online" }));
        if can.friends {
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
                p = p.with("game", Body::Pick(Pick { tabs: !can.friends, ..game }));
            }
            match self.seen_row(&items, &o.rooms).and_then(|n| of(&n)) {
                Some(r) => p = p.with("list", Body::Items(items.clone())).with("story", self.room_story(r)),
                None => p = p.with("story", self.empty("rooms-none", "rooms-none-text")),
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
            let note = if a.sync { String::new() } else { self.t("sync-off") };
            p = p.with("account", self.small_items("online-account", vec![Item { note: note.into(), ..item }]));
        }
        let mut more = vec![self.small("host", "host", Some(Sign::Plus))];
        if can.ranked {
            more.push(self.small("ranked", "ranked", Some(Sign::Star)));
        }
        more.extend(self.offer());
        if let (Some(c), true) = (&net.friend_code, friends) {
            more.push(named(self.small("copy-friend", "copy-friend", None), &self.tw("friend-code", &[("code", c)])));
        }
        // (while nobody has a match open there is somebody to ask, and room to say so)
        if !friends && net.rooms.is_empty() {
            more.push(self.discord());
        }
        p.with("more", self.small_items("online-more", more)).with("help", Body::Explain(2)).hint(Action::Confirm, &self.t("hint-choose"))
    }

    /// Which ladder is shown.
    fn ladder_at(&self) -> usize {
        let all = &self.world.online.ladders;
        let own = self.world.alone().and_then(|g| all.iter().position(|l| l.game == g));
        own.unwrap_or(self.at.online.ladder).min(all.len().saturating_sub(1))
    }

    pub(crate) fn ranked(&self) -> Page {
        let net = &self.world.online;
        let mut p = Page::new("ranked", "ranked", &self.t("ranked"));
        let at = self.ladder_at();
        if net.ladders.len() > 1 {
            let names = net.ladders.iter().map(|l| badge(tag(l.game)).into()).collect();
            p = p.with("game", Body::Pick(Pick { tabs: true, ..self.pick("ladder", "", names, at) }));
        }
        let Some(ladder) = net.ladders.get(at) else {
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
        let friends = self.at.online.tab == 1 && self.world.can.friends;
        match (&e.what, name) {
            (What::Choose(n), "tab") => self.at.online.tab = *n,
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
                let game = self.world.online.ladders.get(self.ladder_at()).map(|l| l.game);
                self.out(Out::Seek(game.filter(|_| !seeking)));
            }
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
                let door = if can.public { Door::Public } else if can.lan { Door::Lan } else { Door::Code };
                let before = std::mem::replace(&mut self.world.lobby.door, door);
                self.out(Out::Door(door));
                self.door_moved(before);
                self.open(ui, "free");
            }
            (What::Press, "copy-friend") => {
                if let Some(c) = self.world.online.friend_code.clone() {
                    self.copy(ui, c);
                }
            }
            (What::Press, "account") => {
                let Some(a) = self.world.online.account.clone() else { return };
                // the next one; a new one with a name or the code of another machine
                let input = (String::new(), self.t("account-hint"), 40);
                let text = self.tw("account-text", &[("names", &a.names.join(", "))]);
                let q = Question { text, input: Some(input), code: true, ..self.question("account", "", &["cancel", "account-new", "account-link"]) };
                if a.names.len() > 1 {
                    let next = (a.at + 1) % a.names.len();
                    self.out(Out::Account(next));
                    return ui.notify(&a.names[next], 2.5);
                }
                self.over(ui, None, Place::Center, Over::Ask(q, Then::Account));
            }
            (What::More, "account") => {
                let input = (String::new(), self.t("account-hint"), 40);
                let q = Question { input: Some(input), code: true, ..self.question("account", "account-help", &["cancel", "account-new", "account-link"]) };
                self.over(ui, None, Place::Center, Over::Ask(q, Then::Account));
            }
            (What::Press, "join" | "watch" | "accept" | "decline" | "remove") => self.with_chosen(ui, name),
            (What::Press, _) if name.starts_with("room:") || name.starts_with("friend:") || name.starts_with("request:") => {
                let items = if friends { self.friend_items() } else { self.room_items() };
                if self.choose_row("online", &items, name) {
                    self.with_chosen(ui, if name.starts_with("request:") { "accept" } else { "join" });
                }
            }
            _ => _ = self.follow(ui, e, name),
        }
    }

    /// Do something with the room or friend that is chosen.
    fn with_chosen(&mut self, ui: &mut Ui, what: &str) {
        let friends = self.at.online.tab == 1 && self.world.can.friends;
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
