// SPDX-License-Identifier: GPL-3.0-or-later

//! From a replay into a match that goes on from there, and back again, alone or with all who watch
//! together (`wusel_net::again`): the settlements to choose from, and what takes over the screen.

use crate::online::HostVis;
use crate::replay::{Control, Parent, Viewer, Way, rulebook, set_parent};
use crate::rooms::{Room, begin};
use crate::session::Session;
use crate::table::Seat;
use anyhow::{Context, Result};
use std::sync::Arc;
use wusel_match::Match;
use wusel_match::ai::{self, Computer};
use wusel_match::chronicle::{Number, Sample};
use wusel_match::setup::{Keeper, Map, Problem, Setup, Show, Wish};
use wusel_net::lobby::HostLobby;
use wusel_net::show::{Ask, Film, Shelf};
use wusel_net::transport::DynLink;

/// What a [`Viewer`] knows of the choice.
#[derive(Default)]
pub struct Choice {
    /// Whoever watches alone chooses here; those in a room do it in the room's set-up.
    alone: Option<Box<Setup>>,
    /// What was chosen when they last played on from here.
    last: Option<Box<Setup>>,
    /// Somebody wants to; it begins as soon as the picture is where the clock is.
    wanted: bool,
    /// The settlement whose possibilities are shown.
    open: Option<u8>,
    /// Those who watch alone want to begin; a host does without those who are not ready.
    begins: bool,
    /// How the settlements are doing, at which tick.
    numbers: Option<(u32, Vec<Sample>)>,
    /// The match went on from here.
    pub from: u32,
}

/// A match that goes on from a replay and waits for people who join over the network.
pub struct Resumed {
    pub game: Match,
    pub texture_set: u32,
    /// Who has which settlement.
    pub setup: Setup,
    film: Arc<Film>,
    shelf: Shelf,
}

impl Resumed {
    /// It begins in this room (of `Online::host_show`), and waits there for the others.
    pub fn host(self, mut lobby: HostLobby<DynLink>) -> (Session, u32) {
        lobby.show(self.film, self.shelf, self.game.tick_ms(), self.game.games());
        lobby.change(|s| {
            for (p, own) in s.people.iter_mut().zip(&self.setup.people) {
                p.place = own.place;
            }
            s.places.clone_from(&self.setup.places);
            s.shared = true;
            if let (Some(show), Some(own)) = (&mut s.show, &self.setup.show) {
                (show.from, show.lost) = (own.from, own.lost.clone());
            }
        });
        (begin(lobby, None, self.game, self.texture_set as u8), self.texture_set)
    }
}

/// What comes after a session that is over.
pub enum Next {
    /// With this texture set of Settlers IV.
    Match(Session, u32),
    /// Others have to come first: the menu opens a room for them.
    Open(Box<Resumed>),
    /// The replay is still on its way: the menu shows how far it is.
    Wait(Room),
}

/// By number, as far as it has a name.
fn name_of(computer: &Computer) -> String {
    let known = ai::find(computer);
    let about = known.as_ref().map(|a| a.about());
    let name = match about {
        Some(a) if a.original => crate::tr::text("page-ai-original"),
        Some(a) => a.name.clone(),
        None => computer.name.clone(),
    };
    let level = about.filter(|a| a.levels.len() > 1).and_then(|a| a.levels.get(usize::from(computer.level).saturating_sub(1)));
    let Some(level) = level else { return name };
    let key = format!("page-ai-level-{}", level.replace(' ', "-"));
    let level = if crate::tr::has(&key) { crate::tr::text(&key) } else { level.clone() };
    format!("{name} ({level})")
}

impl Viewer {
    /// The settlements and who takes them, while that is being chosen.
    pub fn choice(&self) -> Option<&Setup> {
        match &self.room {
            Some(room) => room.setup().filter(|s| s.show.as_ref().is_some_and(|s| s.from.is_some())),
            None => self.choice.alone.as_deref(),
        }
    }

    /// This machine says what becomes of the settlements that nobody takes.
    fn arranges(&self) -> bool {
        self.room.as_ref().is_none_or(Room::is_host)
    }

    fn wish(&mut self, wish: Wish) {
        match (&mut self.room, &mut self.choice.alone) {
            (Some(room), _) => room.wish(wish),
            (None, Some(setup)) => _ = setup.apply(0, wish),
            (None, None) => {}
        }
    }

    fn arrange(&mut self, f: impl FnOnce(&mut Setup)) {
        match (&mut self.room, &mut self.choice.alone) {
            (Some(Room::Host { lobby, .. }), _) => lobby.change(f),
            (None, Some(setup)) => f(setup),
            _ => {}
        }
    }

    /// The settlement of one of the people here.
    fn place(&self, local: usize) -> Option<u8> {
        let own = self.room.as_ref().map_or(0, Room::machine);
        self.choice()?.person(own, local as u8)?.place
    }

    /// Play on from here, or only watch again.
    fn choose(&mut self, on: bool) {
        if self.room.is_some() {
            self.ask(Ask::Take(on));
        } else if on {
            self.set_paused(true);
            self.choice.wanted = true;
        } else {
            (self.choice.alone, self.choice.wanted) = (None, false);
        }
    }

    /// Every frame.
    pub(crate) fn tend_choice(&mut self) {
        if let Some(Room::Host { lobby, .. }) = &mut self.room
            && let Some(on) = lobby.show.as_mut().and_then(|s| s.takes.take())
        {
            self.choice.wanted = on;
            if !on {
                lobby.take_nothing();
            }
        }
        if self.choice.wanted && self.is_there() {
            self.choice.wanted = false;
            self.begin_choice();
        }
        let Some(from) = self.choice().and_then(|s| s.show.as_ref()).and_then(|s| s.from) else {
            (self.choice.open, self.choice.begins) = (None, false);
            return;
        };
        if self.tick() == from && self.choice.numbers.as_ref().is_none_or(|n| n.0 != from) {
            self.choice.numbers = Some((from, self.game().samples()));
        }
    }

    fn begin_choice(&mut self) {
        let Way::Film { screen, .. } = &self.way else { return };
        let m = &screen.game;
        match &mut self.room {
            Some(Room::Host { lobby, .. }) => lobby.take_over(m),
            Some(Room::Guest(_)) => return,
            None => {
                let map = Map { game: m.games().first().copied().unwrap_or_default(), name: self.map.clone(), checksum: 0 };
                let tribes = (1..=m.players()).map(|p| Some(m.tribe(p))).collect();
                let mut setup = Setup::new(map, tribes, &crate::platform::get().player_name(), wusel_match::files::installed());
                setup.show = Some(Show { games: m.games(), ..Show::default() });
                setup.take_over(m, self.choice.last.as_deref());
                self.choice.alone = Some(Box::new(setup));
            }
        }
        // (whoever played it then has the same settlement at first)
        let then: Vec<(u8, String)> = self.header.seats.iter().filter(|s| !s.2 && s.0 > 0).filter_map(|s| Some((s.0, s.1.clone()?))).collect();
        let first = self.header.humans().first().copied().filter(|_| self.room.is_none());
        self.arrange(|s| {
            for i in 0..s.people.len() {
                if s.people[i].place.is_some() {
                    continue;
                }
                let own = then.iter().find(|(p, name)| *name == s.people[i].name && s.at(*p).next().is_none()).map(|t| t.0);
                s.people[i].place = own.or(first).filter(|p| s.keeper(*p) != Keeper::Lost);
            }
        });
    }

    /// Why it cannot begin as it is chosen now.
    fn trouble(&self) -> Option<String> {
        let setup = self.choice()?;
        let screens = |p: Problem| if let Problem::Screens { machine } = p { Some(machine) } else { None };
        let machine = setup.problems().into_iter().find_map(screens)?;
        let name = setup.machines.iter().find(|m| m.number == machine).map_or("", |m| &m.name);
        Some(tr!("page-problem-screens", name = name))
    }

    /// The people who have not said that they are ready.
    fn unready(&self) -> Vec<&str> {
        let Some(setup) = self.choice() else { return Vec::new() };
        setup.people.iter().filter(|p| !p.ready || p.place.is_none()).map(|p| p.name.as_str()).collect()
    }

    /// While everybody chooses, side by side.
    pub(crate) fn choice_buttons(&self) -> Vec<Control> {
        let seated = (0..self.views.len()).any(|i| self.place(i).is_some());
        // (a guest can end it only if everybody may steer)
        let all = self.room.as_ref().is_none_or(Room::may_steer_all);
        [seated.then_some(Control::Start), (self.arranges() || all).then_some(Control::Cancel)].into_iter().flatten().collect()
    }

    /// And below each other.
    pub(crate) fn choice_list(&self) -> Vec<Control> {
        use Control::*;
        let Some(open) = self.choice.open else { return (1..=self.players()).filter(|p| self.game().plays(*p)).map(Seat).collect() };
        let team = self.game().has_free_sides().then_some(Team(open));
        [Take(open), Keep(open, Keeper::Computer), Keep(open, Keeper::Open), Keep(open, Keeper::Nobody)].into_iter().chain(team).chain([Seats]).collect()
    }

    pub(crate) fn choice_title(&self) -> String {
        match self.choice.open {
            Some(p) => format!("{} · {}", self.settler(p), self.tribe_of(p)),
            None => tr!("resume-title"),
        }
    }

    pub(crate) fn is_taken(&self, control: Control) -> bool {
        let Some(setup) = self.choice() else { return false };
        match control {
            Control::Seat(p) | Control::Take(p) => self.place(self.along.at) == Some(p),
            Control::Keep(p, keeper) => setup.keeper(p) == keeper,
            _ => false,
        }
    }

    pub(crate) fn press_choice(&mut self, control: Control) {
        let at = self.along.at;
        match control {
            Control::PlayOn => self.choose(true),
            Control::Cancel => self.choose(false),
            Control::Seats => self.choice.open = None,
            Control::Seat(p) if self.choice().is_none_or(|s| s.keeper(p) == Keeper::Lost) => {}
            Control::Seat(p) if self.arranges() => self.choice.open = Some(p),
            Control::Seat(p) | Control::Take(p) => {
                let place = Some(p).filter(|p| self.place(at) != Some(*p));
                self.wish(Wish::Sit { local: at as u8, place });
                self.choice.open = None;
            }
            Control::Keep(p, keeper) => self.arrange(|s| {
                // (once more: the next computer player)
                if keeper == Keeper::Computer && s.keeper(p) == keeper {
                    let all = s.computers(p);
                    let now = s.place(p).and_then(|p| p.computer.as_ref()).and_then(|c| all.iter().position(|a| (&a.ai, a.level) == (&c.ai, c.level)));
                    let next = now.map_or(0, |n| (n + 1) % all.len().max(1));
                    s.set_computer(p, all.get(next).cloned());
                } else {
                    s.set_keeper(p, keeper);
                }
            }),
            Control::Team(p) => self.arrange(|s| {
                let most = s.places.len() as u8;
                if let Some(place) = s.place_mut(p) {
                    place.team = place.team % most.max(1) + 1;
                }
            }),
            Control::Start => self.ready(),
            _ => {}
        }
    }

    /// The people here are ready, or not any more.
    fn ready(&mut self) {
        let own = self.room.as_ref().map_or(0, Room::machine);
        let Some(setup) = self.choice() else { return };
        let here: Vec<(u8, bool)> = setup.people.iter().filter(|p| p.machine == own && p.place.is_some()).map(|p| (p.local, p.ready)).collect();
        let on = here.iter().any(|p| !p.1);
        // (the host does not have to wait for those who sleep)
        self.choice.begins = !on && self.arranges();
        if self.choice.begins {
            return;
        }
        for (local, _) in here {
            self.wish(Wish::Ready { local, on });
        }
    }

    /// The settlement of a player: who had it in the match that was recorded.
    fn settler(&self, p: u8) -> String {
        let name = self.header.seats.iter().find(|s| s.0 == p).and_then(|s| s.1.clone()).filter(|n| !n.is_empty());
        name.map_or_else(|| tr!("net-player", player = u32::from(p)), |name| format!("{p} · {name}"))
    }

    fn tribe_of(&self, p: u8) -> String {
        crate::tr::text(&format!("page-tribe-{}", wusel_menu::world::tribe_tag(self.game().tribe(p))))
    }

    /// Who has it from now on.
    fn keeper(&self, p: u8) -> String {
        let Some(setup) = self.choice() else { return String::new() };
        match setup.keeper(p) {
            Keeper::People => setup.at(p).map(|p| p.name.as_str()).collect::<Vec<_>>().join(" + "),
            Keeper::Computer => setup.place(p).and_then(|p| p.computer.as_ref()).map_or_else(String::new, name_of),
            Keeper::Open => tr!("resume-open"),
            Keeper::Nobody => tr!("resume-idle"),
            Keeper::Lost => tr!("again-lost"),
        }
    }

    pub(crate) fn choice_label(&self, control: Control) -> String {
        match control {
            Control::Seat(p) => format!("{}: {}", self.settler(p), self.keeper(p)),
            Control::Take(p) if self.place(self.along.at) == Some(p) => tr!("again-leave"),
            Control::Take(_) => tr!("again-take"),
            Control::Keep(p, Keeper::Computer) if self.is_taken(control) => format!("{}: {}", tr!("resume-ai"), self.keeper(p)),
            Control::Keep(_, Keeper::Computer) => tr!("resume-ai"),
            Control::Keep(_, Keeper::Open) => tr!("resume-open"),
            Control::Keep(..) => tr!("resume-idle"),
            Control::Team(p) => tr!("again-team", n = self.choice().and_then(|s| s.place(p)).map_or(0, |p| u32::from(p.team))),
            Control::Seats => tr!("again-all"),
            Control::Start if self.room.is_none() => {
                let open = self.choice().is_some_and(|s| (1..=s.places.len() as u8).any(|p| s.keeper(p) == Keeper::Open));
                if open { tr!("resume-host") } else { tr!("resume-start") }
            }
            Control::Start => {
                let own = self.room.as_ref().map_or(0, Room::machine);
                let ready = self.choice().is_some_and(|s| s.people.iter().filter(|p| p.machine == own && p.place.is_some()).all(|p| p.ready));
                match ready {
                    false => tr!("again-ready"),
                    true if self.arranges() => tr!("again-now"),
                    true => tr!("again-unready"),
                }
            }
            Control::Cancel => tr!("resume-cancel"),
            _ => String::new(),
        }
    }

    pub(crate) fn choice_note(&self, control: Control) -> String {
        let Control::Seat(p) = control else { return String::new() };
        let mut all = vec![self.tribe_of(p)];
        if let Some(s) = self.choice.numbers.as_ref().and_then(|n| n.1.get(usize::from(p) - 1)) {
            all.push(tr!("again-numbers", settlers = s[Number::Settlers as usize], soldiers = s[Number::Soldiers as usize]));
        }
        // (a team of one is none)
        let team = |s: &Setup| s.place(p).map(|p| p.team).filter(|t| s.places.iter().filter(|p| p.team == *t).count() > 1);
        all.extend(self.choice().and_then(team).map(|t| tr!("again-team", n = u32::from(t))));
        all.join(" · ")
    }

    /// For the banner: for whom everybody waits.
    pub(crate) fn choice_banner(&self) -> Option<String> {
        self.choice()?;
        let others = self.unready();
        let waits = self.room.is_some() && !others.is_empty();
        self.trouble().or_else(|| waits.then(|| tr!("again-waits", names = others.join(", "))))
    }

    /// Everybody who arranges it closes one page after the other. False: there is none.
    pub(crate) fn step_back(&mut self) -> bool {
        self.choice().is_some() && (self.choice.open.take().is_some() || self.room.is_none() && { self.choose(false); true })
    }

    // ---- into the match ----

    /// Now the match begins, or the host's has: [`go_on`].
    fn goes_on(&self) -> bool {
        match &self.room {
            Some(Room::Guest(g)) => g.game.is_some() && !g.over,
            Some(Room::Host { lobby, .. }) => (lobby.all_ready() || self.choice.begins && self.choice().is_some()) && self.trouble().is_none(),
            None => self.choice.begins && self.choice.alone.is_some() && self.trouble().is_none(),
        }
    }

    /// The match as it goes on from here.
    fn moment(&self) -> Result<Match> {
        let Way::Film { screen, .. } = &self.way else { anyhow::bail!("a live game cannot be played on") };
        let mut m = screen.game.clone();
        let setup = self.choice().context("nobody has chosen")?;
        setup.go_on(&mut m, &rulebook(&self.header)?).map_err(|e| anyhow::anyhow!("{e}"))?;
        Ok(m)
    }

    /// The match is over, or the people want to try it differently.
    fn come_back(&mut self, room: Option<Room>) {
        self.along.open = room.as_ref().is_some_and(Room::is_host);
        self.room = room;
        (self.choice.alone, self.choice.begins, self.choice.open) = (None, false, None);
        if let Way::Film { clock, .. } = &mut self.way {
            clock.go(self.choice.from);
            clock.paused = true;
        }
        self.jumped = true;
    }
}

/// Every frame: whether this session is over because everybody goes from the replay into a match,
/// or from the match back to the replay.
pub fn is_due(session: &Session) -> bool {
    match session {
        Session::Replay(v) => v.goes_on(),
        Session::Guest(g) => g.over,
        _ => false,
    }
}

/// Whether the people here can go back to the replay. (Guests go with their host.)
pub fn can_go_back(session: &Session, behind: Option<&Viewer>) -> bool {
    match session {
        Session::Host(h) => h.room.is_some(),
        Session::Local { .. } => behind.is_some(),
        _ => false,
    }
}

/// What comes after a session that [`is_due`]; also after a match from which the people here want
/// to go back ([`can_go_back`]). `behind`: the replay from which the match goes on, for later.
pub fn next(session: Session, behind: &mut Option<Box<Viewer>>) -> Result<Next> {
    match session {
        Session::Replay(v) => Ok(go_on(v, behind)),
        session => go_back(session, behind),
    }
}

fn go_on(mut v: Box<Viewer>, behind: &mut Option<Box<Viewer>>) -> Next {
    let texture_set = v.texture_set;
    v.arrange(Setup::seat_everybody);
    v.choice.from = v.tick();
    let parent = v.id.clone().map(|id| Parent { id, tick: u64::from(v.choice.from) });
    if let Some(Room::Guest(g)) = v.room.take_if(|r| !r.is_host()) {
        set_parent(parent);
        let texture_set = g.texture_set.into();
        *behind = Some(v);
        return Next::Match(Session::Guest(g), texture_set);
    }
    let game = match v.moment() {
        Ok(game) => game,
        Err(e) => {
            log::warn!("playing on: {e:#}");
            v.say_left(format!("{e:#}"));
            (v.choice.begins, v.choice.wanted) = (false, false);
            v.choose(false);
            return Next::Match(Session::Replay(v), texture_set);
        }
    };
    set_parent(parent);
    let next = match (v.room.take(), v.choice.alone.take()) {
        (Some(Room::Host { lobby, code, .. }), _) => Next::Match(begin(*lobby, code, game, texture_set as u8), texture_set),
        (_, Some(setup)) => {
            let me = setup.players_of(0).first().copied().unwrap_or(1);
            let open = (1..=setup.places.len() as u8).any(|p| setup.keeper(p) == Keeper::Open);
            v.choice.last = Some(setup.clone());
            match v.film().filter(|_| open) {
                Some((film, shelf)) => Next::Open(Box::new(Resumed { game, texture_set, setup: *setup, film, shelf })),
                None => Next::Match(Session::local(game, me), texture_set),
            }
        }
        _ => unreachable!("somebody has chosen"),
    };
    // (a room has the replay with it)
    if matches!(next, Next::Match(..)) {
        *behind = Some(v);
    }
    next
}

fn go_back(session: Session, behind: &mut Option<Box<Viewer>>) -> Result<Next> {
    let room = match session {
        Session::Host(h) => {
            let code = h.room_code.clone();
            let lobby = h.back_to_replay().context("this match has no replay behind it")?;
            Some(Room::Host { lobby: Box::new(lobby), map: None, code })
        }
        Session::Guest(mut g) => {
            g.back_to_replay();
            Some(Room::Guest(g))
        }
        _ => None,
    };
    let v = match (behind.take(), room) {
        (Some(mut v), room) => {
            v.come_back(room);
            v
        }
        (None, Some(room)) if room.film().is_some() => Box::new(Viewer::together(room)?),
        (None, Some(room)) => return Ok(Next::Wait(room)),
        (None, None) => anyhow::bail!("this match has no replay behind it"),
    };
    let texture_set = v.texture_set;
    Ok(Next::Match(Session::Replay(v), texture_set))
}

/// The people of this screen, with the settlements they have in this session.
pub fn seated(session: &Session, watchers: &[Seat]) -> Vec<Seat> {
    let players: Vec<Option<u8>> = match session {
        Session::Host(h) => h.players.iter().map(|p| Some(*p)).collect(),
        Session::Guest(g) => g.players.iter().map(|p| Some(*p)).collect(),
        Session::Local { me, .. } => vec![Some(*me)],
        Session::Replay(_) => vec![None; watchers.len()],
    };
    watchers.iter().zip(players).map(|(seat, player)| Seat { player: player.filter(|p| *p > 0), ..seat.clone() }).collect()
}

/// Where a match with open settlements is hosted: whoever wants to come needs its code.
pub const DOOR: HostVis = HostVis::Private;
