// SPDX-License-Identifier: GPL-3.0-or-later

//! Back and forth in time: a match that is played alone at this machine, and what was played of
//! it ([`wusel_net::show::Past`]). Here is what the bar at the upper edge
//! ([`crate::home::playback`]) says about it and does with it, in all games.

use crate::home::playback::Timeline;
use crate::lab::{About, Lab, Sheet, Wish};
use crate::moments::Moments;
use crate::replay::{Control, Step, clock};
use crate::session::Session;
use wusel_input::action::{Action, Context};
use wusel_match::cheats::Trick;
use wusel_match::live::Live;
use wusel_match::{GameId, Match, Order};
use wusel_net::show::{Past, Present, Way};
use wusel_ui::node::Id;
use wusel_ui::ui::What;

/// Megabytes for what was: of a machine that does not tell how many it has, and at most.
const LEAST: usize = 64;
const MOST: usize = 512;

/// A match that can be turned back.
pub struct Turn {
    pub past: Past,
    /// The bar is there.
    pub open: bool,
    /// And below it the list of the ways the match has gone.
    ways: bool,
    /// So many ticks that nobody has played yet are to pass at once.
    pub ahead: u32,
    /// Where the player has fought and lost: somebody may want to go there.
    moments: Moments,
    /// Whoever tries things in the match has a panel for it.
    pub lab: Lab,
    /// The match is to stand still now.
    stop: bool,
    /// Somebody has asked for the panel in this match, whatever the options say.
    wanted: bool,
    /// The speed that was chosen there and that the match does not have yet.
    speed: Option<f32>,
}

impl Turn {
    pub fn new(game: &Live) -> Turn {
        // (half of what the machine has is what a match may take)
        let room = (wusel_map::memory::here() as usize / 16).clamp(LEAST, MOST);
        let mut past = Past::new(game, room << 20);
        past.is_watched = crate::session::is_watched();
        let (moments, lab) = (Moments::default(), Lab::default());
        Turn { past, open: false, ways: false, ahead: 0, moments, lab, stop: false, wanted: false, speed: None }
    }

    /// After a tick that was played. True: somebody has waited for this, the match stands still now.
    pub fn look(&mut self, game: &Match) -> bool {
        self.stop |= self.lab.look(game, &mut self.ahead);
        self.stop
    }
}

/// The bar of such a match.
pub struct Hand<'a> {
    turn: &'a mut Turn,
    live: Present<'a>,
    /// Who sits here.
    me: u8,
    paused: &'a mut bool,
}

impl Hand<'_> {
    fn both(&mut self) -> (&mut Past, Present<'_>) {
        (&mut self.turn.past, Present { game: self.live.game, pending: self.live.pending, begun: self.live.begun })
    }

    /// Milliseconds of a tick.
    fn tick_ms(&self) -> u32 {
        self.live.game.tick_ms().max(1)
    }

    fn seconds(&self, ticks: u32) -> u64 {
        u64::from(ticks) * u64::from(self.tick_ms()) / 1000
    }

    /// The tick somebody looks at, or that is played.
    fn at(&self) -> u32 {
        if self.turn.past.is_back() { self.turn.past.goal() } else { self.live.game.tick() }
    }

    fn by(&mut self, step: Step, forth: bool) {
        let ticks = i64::from(step.ticks(self.tick_ms()));
        self.turn.open = true;
        // (a single one would not be seen in a match that goes on)
        *self.paused |= step == Step::Tick;
        if !forth {
            self.turn.ahead = 0;
        }
        let (past, live) = self.both();
        let beyond = past.go_by(live, if forth { ticks } else { -ticks });
        self.turn.ahead += beyond;
    }

    fn about(&self) -> About<'_> {
        About { game: self.live.game, past: &self.turn.past, me: self.me }
    }

    /// The panel and what it is about, at the same time.
    fn lab<T>(&mut self, f: impl FnOnce(&mut Lab, &About) -> T) -> T {
        let mut lab = std::mem::take(&mut self.turn.lab);
        let answer = f(&mut lab, &self.about());
        self.turn.lab = lab;
        answer
    }

    /// What somebody wants with the panel.
    fn grant(&mut self, wish: Wish) {
        if wish.part {
            let (past, live) = self.both();
            past.part(live);
        }
        if let Some(n) = wish.way {
            self.press(Control::Way(n));
        }
        if let Some(to) = wish.together {
            let behind = self.turn.past.lines().into_iter().filter(|w| !w.now && w.end < to).min_by_key(|w| w.end);
            if let Some(w) = behind {
                self.turn.past.grow(w.number, to);
            }
        }
        self.live.pending.extend(wish.orders);
        if let Some(ticks) = wish.ahead {
            // (a match that goes on by itself needs no push for an order)
            self.turn.ahead = if ticks == 1 && !*self.paused { self.turn.ahead } else { ticks };
        }
        self.turn.speed = wish.speed.or(self.turn.speed);
        if let Some(on) = wish.paused {
            *self.paused = on;
        }
    }

    fn way(&self, number: usize) -> Option<Way> {
        self.turn.past.lines().into_iter().find(|w| w.number == number)
    }
}

impl Session {
    /// Before every frame in a window: what is played is kept, so that somebody can go back in
    /// it, if the player wants it so.
    pub fn keep_past(&mut self) {
        let Session::Local { game, past, .. } = self else { return };
        let taught = game.s4().is_some_and(|g| g.script.setup.tutorial);
        let wanted = past.as_ref().is_some_and(|t| t.wanted);
        if (crate::options::on("turn_back") || wanted) && !taught {
            past.get_or_insert_with(|| Box::new(Turn::new(game))).moments.tend(game);
        } else if past.as_ref().is_some_and(|t| !t.past.is_back()) {
            *past = None;
        }
    }

    /// The panel for whoever tries things, in a match that is played alone. `from_now`: it counts
    /// for nothing from now on, whatever is done.
    pub fn try_things(&mut self, from_now: bool) {
        let Session::Local { game, past, pending, .. } = self else { return };
        let turn = past.get_or_insert_with(|| Box::new(Turn::new(game)));
        (turn.wanted, turn.open, turn.lab.open, turn.ways) = (true, true, true, false);
        if from_now {
            pending.push((0, Order::Cheat(Trick::Turned)));
        }
    }

    /// In a match to look for mistakes whoever sits here sees all of the land.
    pub fn see_all(&mut self) {
        let Session::Local { pending, me, .. } = self else { return };
        pending.extend([Trick::Switch(true), Trick::Sight(true)].map(|t| (*me, Order::Cheat(t))));
    }

    /// Somebody could try things in this match: they play it alone, and nobody teaches them.
    pub fn can_try_things(&self) -> bool {
        matches!(self, Session::Local { game, .. } if !game.s4().is_some_and(|g| g.script.setup.tutorial))
    }

    /// The game's own menu has a way to that panel.
    pub fn offers_things(&self) -> bool {
        crate::options::on("turn_back") && self.can_try_things()
    }

    /// The bar for what is on the screen: of a replay, or of a match that can be turned back.
    /// `paused`: whether that one stands still.
    pub fn timeline<'a>(&'a mut self, paused: &'a mut bool) -> Option<Box<dyn Timeline + 'a>> {
        match self {
            Session::Replay(v) => Some(Box::new(crate::home::playback::Watched(v))),
            Session::Local { game, pending, begun, me, past: Some(turn), .. } => {
                *paused |= std::mem::take(&mut turn.stop);
                Some(Box::new(Hand { turn, live: Present { game, pending, begun }, me: *me, paused }))
            }
            _ => None,
        }
    }

    fn turn(&self) -> Option<&Turn> {
        if let Session::Local { past, .. } = self { past.as_deref() } else { None }
    }

    /// Somebody looks at what is over already, in a match of their own.
    pub fn is_back(&self) -> bool {
        self.turn().is_some_and(|t| t.past.is_back())
    }

    /// Back to the match as it is played.
    pub fn leave_past(&mut self) {
        if let Session::Local { game, pending, begun, past: Some(turn), .. } = self {
            turn.past.leave(Present { game, pending, begun });
        }
    }

    /// The match is to go on by itself, even while it is paused: to get to another time.
    pub fn is_on_its_way(&self) -> bool {
        self.turn().is_some_and(|t| t.ahead > 0 || t.past.is_back())
    }

    /// Before every frame: `now` is how many times as fast as usual the match goes, unless somebody
    /// has chosen another speed in the panel.
    pub fn share_speed(&mut self, now: &mut f32) {
        if let Session::Local { past: Some(turn), .. } = self {
            *now = turn.speed.take().unwrap_or(*now);
            turn.lab.speed = *now;
        }
    }

    /// Somebody has opened the panel: they may choose the speed, whatever the options say.
    pub fn is_tried(&self) -> bool {
        self.turn().is_some_and(|t| t.wanted || t.lab.open)
    }

    /// Somebody has something in hand that a click on the land puts there.
    pub fn is_armed(&self) -> bool {
        self.turn().is_some_and(|t| t.open && t.lab.is_armed())
    }

    /// The bar of the time is open.
    pub fn is_turning(&self) -> bool {
        self.turn().is_some_and(|t| t.open || t.past.is_back())
    }

    /// The match as it is played, whatever is on the screen.
    pub fn live(&self) -> &Match {
        if let Session::Local { game, .. } = self { game } else { self.running() }
    }

    /// What is on the screen was at another time before: what follows it tick by tick begins
    /// anew. Once.
    pub fn take_jumped(&mut self) -> bool {
        match self {
            Session::Replay(v) => v.take_jumped(),
            Session::Local { past: Some(turn), .. } => turn.past.take_jumped(),
            _ => false,
        }
    }

    /// The match has taken another way since this was asked last: up to which tick it is what it
    /// was, and what it is now. `saved`: up to which second it is saved, and what came later than
    /// that tick is not what is played now.
    pub fn take_turned(&mut self, saved: &mut u64) -> Option<(u32, std::sync::Arc<wusel_net::show::Film>)> {
        let Session::Local { game, past: Some(turn), .. } = self else { return None };
        let tick = turn.past.take_turned()?;
        *saved = (*saved).min(u64::from(tick) * u64::from(game.tick_ms()) / 1000);
        turn.moments = Moments::default();
        Some((tick, turn.past.film().clone()))
    }
}

impl Timeline for Hand<'_> {
    fn contexts(&self) -> &'static [Context] {
        &[Context::Past]
    }

    fn game(&self, _: Option<GameId>) -> GameId {
        self.live.game.game_of(self.me)
    }

    fn is_open(&self) -> bool {
        self.turn.open
    }

    fn open(&mut self) {
        self.turn.open = true;
    }

    /// While the match stands still there is a button for it.
    fn has_handle(&self) -> bool {
        *self.paused
    }

    /// (Whoever looks back has to see that they do.)
    fn stays(&self) -> bool {
        *self.paused || self.turn.past.is_back() || self.turn.lab.open
    }

    fn stands(&self) -> bool {
        *self.paused
    }

    fn time(&self) -> (u64, u64) {
        let (start, end) = self.turn.past.span();
        (self.seconds(self.at().saturating_sub(start)), self.seconds(end.max(self.at()) - start))
    }

    /// The time of the match, exactly where it stands still.
    fn passed(&self, at: u64) -> String {
        let (start, tick) = (self.turn.past.span().0, self.at());
        if at != self.time().0 {
            return clock(self.seconds(start) + at);
        }
        let whole = clock(self.seconds(tick));
        if *self.paused { format!("{whole}.{}", u64::from(tick) * u64::from(self.tick_ms()) / 100 % 10) } else { whole }
    }

    fn rest(&self) -> String {
        let (_, end) = self.turn.past.span();
        match self.turn.past.progress().filter(|p| *p < 100) {
            _ if !self.turn.past.is_back() => tr!("past-now"),
            // (it is on its way there)
            Some(percent) => format!("{} · {percent} %", clock(self.seconds(end))),
            None => clock(self.seconds(end)),
        }
    }

    fn about(&self) -> String {
        tr!("opt-turn-back")
    }

    /// (What others did to each other nobody has told them.)
    fn marks(&self) -> Vec<(f32, [u8; 4])> {
        let from = self.seconds(self.turn.past.span().0);
        let [r, g, b] = wusel_formats::gfx::player_color(self.live.game.color(self.me).into());
        let own = self.turn.moments.list().iter().filter(|m| m.player == self.me);
        own.filter_map(|m| Some((u64::from(m.second).checked_sub(from)? as f32, [r, g, b, 255]))).collect()
    }

    fn buttons(&self) -> Vec<Control> {
        use Control::*;
        use Step::*;
        let ways = (self.turn.past.lines().len() > 1).then_some(Ways);
        let last = if self.turn.past.is_back() { Present } else { Close };
        [(Minute, false), (Ten, false), (Second, false), (Tick, false)]
            .map(|(s, forth)| By(s, forth))
            .into_iter()
            .chain([Pause])
            .chain([(Tick, true), (Second, true), (Ten, true), (Minute, true)].map(|(s, forth)| By(s, forth)))
            .chain(ways)
            .chain([Lab, last])
            .collect()
    }

    fn list(&self) -> Vec<Control> {
        if !self.turn.ways {
            return Vec::new();
        }
        self.turn.past.lines().into_iter().map(|w| Control::Way(w.number)).collect()
    }

    fn title(&self) -> String {
        tr!("past-ways-title")
    }

    fn is_chosen(&self, control: Control) -> bool {
        control == Control::Lab && self.turn.lab.open || matches!(control, Control::Way(n) if self.way(n).is_some_and(|w| w.now))
    }

    fn label(&self, control: Control) -> String {
        match control {
            Control::Pause if *self.paused => tr!("replay-play"),
            Control::Pause => tr!("replay-pause"),
            Control::Present => tr!("past-present"),
            Control::Ways if self.turn.ways => tr!("show-people-done"),
            Control::Ways => tr!("past-ways", n = self.turn.past.lines().len() as u32),
            Control::Close => tr!("past-close"),
            Control::Lab => tr!("lab-title"),
            Control::Way(n) => {
                let Some(way) = self.way(n) else { return String::new() };
                let (parted, end) = (clock(self.seconds(way.parted)), clock(self.seconds(way.end)));
                if n == 0 { tr!("past-way-first", end = end.as_str()) } else { tr!("past-way", from = parted.as_str(), end = end.as_str()) }
            }
            other => other.step_name(),
        }
    }

    fn note(&self, control: Control) -> String {
        match control {
            Control::Ways => self.turn.past.lines().len().to_string(),
            Control::Way(_) if self.is_chosen(control) => tr!("past-way-now"),
            _ => String::new(),
        }
    }

    fn news(&self) -> String {
        if !self.turn.lab.news().is_empty() {
            return self.turn.lab.news().to_owned();
        }
        if self.turn.past.is_back() && self.turn.open { tr!("past-from-here") } else { String::new() }
    }

    fn press(&mut self, control: Control) {
        match control {
            Control::Pause => {
                *self.paused ^= true;
                self.turn.ahead = 0;
                self.turn.lab.rest();
            }
            Control::By(step, forth) => self.by(step, forth),
            Control::Present => {
                let (past, live) = self.both();
                past.leave(live);
            }
            Control::Ways => self.turn.ways ^= true,
            Control::Way(n) => {
                let (past, live) = self.both();
                if past.choose(live, n) {
                    // (somebody may want to look around first)
                    (*self.paused, self.turn.ahead) = (true, 0);
                }
            }
            Control::Lab => {
                self.turn.lab.open ^= true;
                (self.turn.open, self.turn.ways) = (true, false);
            }
            Control::Close => (self.turn.open, self.turn.ways, self.turn.lab.open) = (false, false, false),
            _ => {}
        }
    }

    fn of_action(&self, _seat: usize, action: Action) -> Option<Control> {
        if action == Action::TryThings { Some(Control::Lab) } else { Control::of_step(action) }
    }

    fn go_to(&mut self, second: u64) {
        let (start, _) = self.turn.past.span();
        let ticks = (second * 1000).div_ceil(self.tick_ms().into());
        self.turn.ahead = 0;
        let (past, live) = self.both();
        past.go(live, start.saturating_add(u32::try_from(ticks).unwrap_or(u32::MAX)));
    }

    fn enter(&mut self) {
        self.turn.open = true;
    }

    /// (What somebody has in hand first, then the list, then the panel.)
    fn step_back(&mut self) -> bool {
        self.turn.lab.put_away() || std::mem::take(&mut self.turn.ways) || std::mem::take(&mut self.turn.lab.open)
    }

    fn leave(&mut self) {
        self.turn.open = self.turn.past.is_back() || self.turn.lab.open;
    }

    fn holds(&self) -> bool {
        self.turn.ways || self.turn.lab.is_armed()
    }

    fn sheet(&self) -> Option<Sheet> {
        self.turn.lab.sheet(&self.about()).filter(|_| self.turn.open)
    }

    fn on_sheet(&mut self, id: Id, what: &What) {
        let wish = self.lab(|lab, about| lab.press(about, id, what));
        self.grant(wish);
    }

    fn tend(&mut self) {
        self.turn.past.tend();
        self.lab(|lab, about| lab.tend(about));
    }

    fn is_armed(&self) -> bool {
        self.turn.open && self.turn.lab.is_armed()
    }

    fn put(&mut self, at: [u16; 2]) {
        let wish = self.lab(|lab, about| lab.put(about, at));
        self.grant(wish);
    }

    fn put_away(&mut self) {
        self.turn.lab.put_away();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::replay::{FileStore, Recorder, Store, Viewer};
    use std::sync::Arc;
    use std::time::{Duration, Instant};
    use wusel_game::game::{Command, Game};

    /// The smallest match there is, or nothing without the game.
    fn small() -> Option<Match> {
        let data = wusel_formats::install::find()?;
        let folder = wusel_formats::text::find_ci(&data.join("Map"), "Multiplayer")?;
        let maps = std::fs::read_dir(folder).ok()?.flatten().map(|e| e.path());
        let maps = maps.filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("map")));
        let map = maps.min_by_key(|p| (p.metadata().map_or(u64::MAX, |m| m.len()), p.clone()))?;
        let rules = Arc::new(wusel_game::rules::Rules::load(&data, false).ok()?);
        Some(Match::from(Game::from_map(&wusel_game::randmap::open_map(&map).ok()?, rules).ok()?))
    }

    /// Until the picture is where the bar says, as frames of a window do it.
    fn arrive(session: &mut Session, acc: &mut f32) {
        let begun = Instant::now();
        while session.turn().is_some_and(|t| !t.past.is_there()) {
            assert!(begun.elapsed() < Duration::from_secs(60), "a jump never ends");
            std::thread::sleep(Duration::from_millis(3));
            session.advance(0.0, acc);
        }
    }

    fn press(session: &mut Session, paused: &mut bool, control: Control) {
        session.timeline(paused).expect("the match can be turned back").press(control);
    }

    /// Back by a step of the bar, another order there, and the way it went at first again.
    #[test]
    fn back_and_another_way() {
        let Some(mut game) = small() else {
            eprintln!("no game data: skipped");
            return;
        };
        let folder = std::env::temp_dir().join(format!("wusel-rewind-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        let store = FileStore { dir: folder.clone() };
        // (as a session does it, and the recording of a match that is played alone begins after that)
        game.play_alone(true);
        let mut rec = Recorder::start_with(&store, &game, false, 2, "back", &[(1, Some("Tester".into()), false)], false).unwrap();
        let (tick_ms, mut acc, mut paused) = (game.tick_ms() as f32, 0.0, false);
        let mut session = Session::local(game, 1);
        let Session::Local { game, past, .. } = &mut session else { unreachable!() };
        *past = Some(Box::new(Turn::new(game)));
        // (only of the ticks that somebody comes back to: a hash takes longer than a tick)
        let there = 600 - Step::Ten.ticks(game.tick_ms()) + 1;
        let mut hashes = std::collections::BTreeMap::new();
        let mut played = 0;
        let wander = |on| Order::from(Command::Wander { player: 1, on });
        for t in 0..600 {
            if t % 100 == 50 {
                session.command(1, wander(t % 200 == 50));
            }
            session.advance_with(tick_ms, &mut acc, |m, orders| {
                rec.tick(orders, m);
                played += 1;
                if [there, 600].contains(&m.tick()) {
                    hashes.insert(m.tick(), m.state_hash());
                }
            });
        }
        assert_eq!((session.running().tick(), played), (600, 600));

        // ten seconds back, and a single step on: that stands still
        press(&mut session, &mut paused, Control::By(Step::Ten, false));
        assert!(session.is_back() && !paused);
        press(&mut session, &mut paused, Control::By(Step::Tick, true));
        assert!(paused);
        arrive(&mut session, &mut acc);
        assert_eq!((session.running().tick(), session.live().tick()), (there, 600));
        assert_eq!(session.running().state_hash(), hashes[&there]);
        assert!(session.take_jumped() && !session.take_jumped());
        // to look at a player, or to show a place, is not to play
        session.command(1, Order::Cheat(wusel_match::cheats::Trick::Look));
        session.advance(0.0, &mut acc);
        assert!(session.is_back());

        // another order
        session.command(1, wander(there % 200 < 100));
        session.advance(0.0, &mut acc);
        assert!(!session.is_back());
        assert_eq!(session.running().tick(), there);
        // (it was saved after that, and what is played now was not)
        let mut saved = session.running().seconds() + 5;
        let (tick, film) = session.take_turned(&mut saved).expect("another way");
        assert_eq!(saved, session.running().seconds());
        assert_eq!((tick, film.end), (there, there));
        assert!(rec.turn(tick, &film));
        for _ in 0..200 {
            session.advance_with(tick_ms, &mut acc, |m, orders| rec.tick(orders, m));
        }
        assert!(session.running().cheats().used(), "it counts for something");
        let (end, hash) = (session.running().tick(), session.running().state_hash());

        // the replay has the way that was played
        let path = rec.path.clone();
        drop(rec);
        let mut v = Viewer::of(store.open(&path).unwrap()).unwrap();
        v.set_speed(8.0);
        let mut part = 0.0;
        while !v.ended() {
            v.advance(250.0, &mut part, |_, _| {});
        }
        assert_eq!((v.tick(), v.game().state_hash(), v.desyncs()), (end, hash, 0));

        // and the first one is still there
        press(&mut session, &mut paused, Control::Ways);
        let line = session.timeline(&mut paused).unwrap();
        assert_eq!(line.list(), [Control::Way(0), Control::Way(1)]);
        assert!(line.is_chosen(Control::Way(1)) && !line.note(Control::Way(1)).is_empty());
        drop(line);
        press(&mut session, &mut paused, Control::Way(0));
        assert_eq!((session.running().tick(), session.running().state_hash()), (600, hashes[&600]));
        assert!(paused && session.take_jumped());

        // a second further than anybody has played, while it stands still
        press(&mut session, &mut paused, Control::By(Step::Second, true));
        let begun = Instant::now();
        while session.is_on_its_way() && begun.elapsed() < Duration::from_secs(60) {
            session.advance(0.0, &mut acc);
        }
        assert_eq!(session.running().tick(), 600 + Step::Second.ticks(session.running().tick_ms()));
        let _ = std::fs::remove_dir_all(&folder);
    }
}
