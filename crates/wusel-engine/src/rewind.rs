// SPDX-License-Identifier: GPL-3.0-or-later

//! Back and forth in time: a match that is played alone at this machine, and what was played of
//! it ([`wusel_net::show::Past`]). Here is what the bar at the upper edge
//! ([`crate::home::playback`]) says about it and does with it, in all games.

use wusel_game::beat::Beat;
use crate::home::playback::Timeline;
use crate::lab::{About, Lab, Sheet, Wish};
use crate::moments::Moments;
use crate::replay::{Control, STEERING, Step, clock};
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
    /// Somebody has cheated in it, now or before it was saved: the bar is there all the time without being asked for.
    cheated: bool,
    /// Somebody wants to see how everybody does.
    compares: bool,
    /// Whom they look at, if they may look at others; and whom they want to see now.
    looks: Option<Option<u8>>,
    look: Option<Option<u8>>,
    /// They see all of the land. While they look back that is how they see it, whatever they saw then.
    sight: bool,
    /// They have seen all of the land there without a cheat before: the match as it is played learns that with its
    /// next tick, and a savegame says it at once.
    seen: bool,
    /// The match is to go on from what they look at, as soon as that is there.
    plays_on: bool,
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
    /// The strip of the debug view is there ([`Session::has_strip`]).
    strip: bool,
}

impl Turn {
    pub fn new(game: &Live) -> Turn {
        // (half of what the machine has is what a match may take)
        let room = (wusel_map::memory::here() as usize / 16).clamp(LEAST, MOST);
        let mut past = Past::new(game, room << 20);
        past.is_watched = crate::session::is_watched();
        let (moments, lab) = (Moments::default(), Lab::default());
        let (looks, look) = (None, None);
        Turn { past, open: false, ways: false, cheated: false, compares: false, looks, look, sight: false, seen: false, plays_on: false, ahead: 0, moments, lab, stop: false, wanted: false, speed: None, strip: false }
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

    fn beat(&self) -> Beat {
        self.live.game.beat()
    }

    fn seconds(&self, ticks: u32) -> u64 {
        self.beat().seconds(ticks)
    }

    /// The tick somebody looks at, or that is played.
    fn at(&self) -> u32 {
        if self.turn.past.is_back() { self.turn.past.goal() } else { self.live.game.tick() }
    }

    fn by(&mut self, step: Step, forth: bool) {
        let ticks = i64::from(step.ticks(self.beat()));
        // (a single one would not be seen in a match that goes on)
        *self.paused |= step == Step::Tick;
        self.by_ticks(if forth { ticks } else { -ticks });
    }

    fn by_ticks(&mut self, ticks: i64) {
        self.turn.open = true;
        if ticks < 0 {
            self.turn.ahead = 0;
        }
        let (past, live) = self.both();
        let beyond = past.go_by(live, ticks);
        self.turn.ahead += beyond;
    }

    fn about(&self) -> About<'_> {
        About { game: self.live.game, past: &self.turn.past, me: self.me, sees: self.is_chosen(Control::Sight) }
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
        if let Some(control) = wish.way.map(Control::Way).or(wish.cheat) {
            self.press(control);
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

    /// Something that only whoever cheats can do: it may wait until they have said that they want to.
    fn cheat(&mut self, trick: &str) {
        for order in crate::home::cheating::orders(self.live.game, self.me, trick) {
            let waits = crate::home::cheating::holds_back(self.live.game, self.me, &order);
            if !waits && !(self.turn.past.is_back() && crate::home::cheating::asks_to_play_on(self.me, &order)) {
                self.live.pending.push((self.me, order));
            }
        }
    }

    /// All of the land at a moment that is over, or the fog again. What the others had then says much about what they
    /// have now: that is a cheat in the match as it is played, too, and counts from this moment on.
    fn see_past(&mut self) {
        let cheats = self.live.game.cheats();
        if !self.turn.sight && !cheats.used() && !self.turn.seen {
            if !cheats.allowed() || crate::home::cheating::waits_to_see(self.live.game) {
                return;
            }
            self.turn.seen = true;
            self.turn.past.hold(self.me, Order::Cheat(Trick::Look));
        }
        self.turn.sight ^= true;
    }

    fn way(&self, number: usize) -> Option<Way> {
        self.turn.past.lines().into_iter().find(|w| w.number == number)
    }
}

/// This player has just asked to see all, or not any more. (While the match stands still that waits, and they need not.)
fn asked_for(pending: &[(u8, Order)], player: u8) -> Option<bool> {
    pending.iter().rev().find_map(|(p, order)| match order {
        Order::Cheat(Trick::Sight(on)) if *p == player => Some(*on),
        _ => None,
    })
}

impl Session {
    /// Before every frame in a window: what is played is kept, so that somebody can go back in
    /// it, if the player wants it so.
    pub fn keep_past(&mut self) {
        let fixed = self.contest().is_some();
        let Session::Local { game, past, me, .. } = self else { return };
        let taught = game.s4().is_some_and(|g| g.script.setup.tutorial);
        let cheated = game.cheats().used();
        let wanted = past.as_ref().is_some_and(|t| t.wanted);
        if fixed {
            // (nobody goes back in a match for a best list, nor after its end: its recording stays as it is)
            *past = None;
        } else if (crate::options::on("turn_back") || wanted || cheated) && !taught {
            let turn = past.get_or_insert_with(|| Box::new(Turn::new(game)));
            turn.moments.tend(game);
            if !turn.past.is_back() {
                turn.sight = game.cheats().sees_all(*me);
            }
            turn.open |= cheated && !std::mem::replace(&mut turn.cheated, cheated);
        } else if past.as_ref().is_some_and(|t| !t.past.is_back()) {
            *past = None;
        }
    }

    /// The panel for whoever tries things, in a match that is played alone. `from_now`: it counts
    /// for nothing from now on, whatever is done.
    pub fn try_things(&mut self, from_now: bool) {
        if self.contest().is_some() {
            return;
        }
        let Session::Local { game, past, pending, .. } = self else { return };
        let turn = past.get_or_insert_with(|| Box::new(Turn::new(game)));
        (turn.wanted, turn.open, turn.ways) = (true, true, false);
        turn.lab.open_for_things();
        if from_now {
            pending.push((0, Order::Cheat(Trick::Turned)));
        }
    }

    /// The panel for trying things is there.
    pub fn is_trying(&self) -> bool {
        self.turn().is_some_and(|t| t.open && t.lab.open)
    }

    /// The bar of the time with all that belongs to it, in a match that is played alone.
    pub fn open_bar(&mut self) {
        if !self.can_try_things() {
            return;
        }
        self.have_past();
        if let Session::Local { past: Some(turn), .. } = self {
            turn.open = true;
        }
    }

    /// What is played is kept from now on, whatever the options say.
    pub fn have_past(&mut self) {
        if self.contest().is_some() {
            return;
        }
        if let Session::Local { game, past, .. } = self {
            past.get_or_insert_with(|| Box::new(Turn::new(game))).wanted = true;
        }
    }

    /// So fast somebody who plays alone wants it to go.
    pub fn want_speed(&mut self, speed: f32) {
        self.have_past();
        if let Session::Local { past: Some(turn), .. } = self {
            turn.speed = Some(speed.clamp(wusel_input::speed::RANGE.0, crate::pace::most()));
        }
    }

    /// Whom the people at this screen look at, if they may look at others; before every frame.
    pub fn tell_looks(&mut self, may: bool, at: Option<u8>) {
        if let Session::Local { past: Some(turn), .. } = self {
            turn.looks = may.then_some(at);
        }
    }

    /// Whom they want to see now, by the bar. Once.
    pub fn take_look(&mut self) -> Option<Option<u8>> {
        if let Session::Local { past: Some(turn), .. } = self { turn.look.take() } else { None }
    }

    /// Somebody wants to see how everybody does, by the bar. Once.
    pub fn take_compares(&mut self) -> bool {
        match self {
            Session::Replay(v) => std::mem::take(&mut v.compares),
            Session::Local { past: Some(turn), .. } => std::mem::take(&mut turn.compares),
            _ => false,
        }
    }

    /// The strip of the debug view opens the bar, so that it needs no handle of its own.
    pub fn has_strip(&mut self, on: bool) {
        if let Session::Local { past: Some(turn), .. } = self {
            turn.strip = on;
        }
    }

    /// In a match to look for mistakes whoever sits here sees all of the land. It begins calm: the bar
    /// and the panel wait until somebody opens them.
    pub fn see_all(&mut self) {
        if let Session::Local { past: Some(turn), .. } = self {
            // (that there are cheats is no news here)
            (turn.open, turn.lab.open, turn.cheated) = (false, false, true);
        }
        let Session::Local { pending, me, .. } = self else { return };
        pending.extend([Trick::Switch(true), Trick::Sight(true)].map(|t| (*me, Order::Cheat(t))));
    }

    /// Somebody could try things in this match: they play it alone, and nobody teaches them.
    pub fn can_try_things(&self) -> bool {
        matches!(self, Session::Local { game, .. } if !game.s4().is_some_and(|g| g.script.setup.tutorial)) && self.contest().is_none()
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

    /// They want to see all of the land at the moment they look at, and know what that means.
    pub fn see_past(&mut self) {
        let mut paused = false;
        if self.is_back() && !self.sees_all(self.player())
            && let Some(mut time) = self.timeline(&mut paused)
        {
            time.press(Control::Sight);
        }
    }

    /// What is on the screen, for a savegame. A moment that is over is no way to get rid of the cheats.
    pub fn to_save(&self) -> std::borrow::Cow<'_, Match> {
        let mut shown = std::borrow::Cow::Borrowed(self.running());
        if self.is_marked() && !shown.cheats().used() {
            shown.to_mut().mark_cheated();
        }
        shown
    }

    /// The match counts for nothing, whether it knows that already or not.
    pub fn is_marked(&self) -> bool {
        self.live().cheats().used() || self.turn().is_some_and(|t| t.seen)
    }

    /// The match goes on from the moment they look at, with these orders.
    pub fn play_on_with(&mut self, orders: Vec<(u8, Order)>) {
        if let Session::Local { pending, .. } = self {
            pending.extend(orders);
        }
    }

    /// The screens of this player show the whole land: by a cheat, and by the bar while they look back.
    pub fn sees_all(&self, player: u8) -> bool {
        match self.turn().filter(|t| t.past.is_back() && player == self.player()) {
            Some(turn) => turn.sight,
            None => asked_for(self.pending(), player).unwrap_or_else(|| self.running().cheats().sees_all(player)),
        }
    }

    fn pending(&self) -> &[(u8, Order)] {
        if let Session::Local { pending, .. } = self { pending } else { &[] }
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
        self.turn().is_some_and(|t| t.wanted || t.cheated || t.lab.open)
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
        *saved = (*saved).min(game.beat().seconds(tick));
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

    fn gone(&mut self) {
        self.leave();
    }

    fn always(&self) -> bool {
        self.turn.cheated
    }

    fn has_strip(&self) -> bool {
        self.turn.strip
    }

    /// While the match stands still there is a button for it.
    fn has_handle(&self) -> bool {
        *self.paused
    }

    /// (Whoever looks back has to see that they do.)
    fn stays(&self) -> bool {
        *self.paused || self.turn.past.is_back() || self.turn.lab.open || self.turn.looks.is_some_and(|l| l.is_some())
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
        if *self.paused { format!("{whole}.{}", self.beat().ms(tick) / 100 % 10) } else { whole }
    }

    /// (That it stands still is to be seen at the button for it.)
    fn state(&self) -> String {
        if self.turn.past.is_back() { tr!("past-shown") } else { tr!("past-runs") }
    }

    fn state_room(&self) -> String {
        let (back, now) = (tr!("past-shown"), tr!("past-runs"));
        if back.chars().count() > now.chars().count() { back } else { now }
    }

    fn on_its_way(&self) -> Option<u32> {
        self.turn.past.progress().map(u32::from).filter(|p| *p < 100 && self.turn.past.is_back())
    }

    fn state_help(&self) -> String {
        if self.turn.past.is_back() { tr!("past-from-here") } else { String::new() }
    }

    fn is_now(&self) -> bool {
        !self.turn.past.is_back()
    }

    fn help(&self, control: Control) -> Option<String> {
        match control {
            Control::Present => Some(tr!("bar-now-help")),
            Control::PlayOn => Some(tr!("bar-from-here-help")),
            _ => None,
        }
    }

    fn is_idle(&self, control: Control) -> bool {
        match control {
            Control::Present | Control::PlayOn => !self.turn.past.is_back(),
            // (whoever looks at others sees all of it anyway: it would only change what they see of their own)
            Control::Sight => self.turn.looks.flatten().is_some(),
            _ => false,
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
        // (whoever has not cheated has the speeds that the options allow)
        let pace = |c: &Control| !matches!(c, Slower | Pace | Faster) || self.turn.cheated || self.turn.wanted || crate::options::on("game_speed");
        let ways = (self.turn.past.lines().len() > 1).then_some(Ways);
        // (the whole land is for the cheats: here are the others, and the own settlement again)
        let m = &*self.live.game;
        let all: Vec<u8> = (1..=m.players()).filter(|p| m.plays(*p)).collect();
        let others = self.turn.cheated && self.turn.looks.is_some();
        let whose = all.into_iter().filter(|p| others || *p == self.me).map(Look);
        STEERING.into_iter().filter(pace).chain(whose).chain([Cheats, Statistics, Sight]).chain(ways).chain([PlayOn, Present]).collect()
    }

    fn plate(&self, control: Control) -> Option<(u8, [u8; 4])> {
        let Control::Look(p) = control else { return None };
        let [r, g, b] = wusel_formats::gfx::player_color(self.live.game.color(p).into());
        Some((p, [r, g, b, 255]))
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
        match control {
            Control::Lab | Control::Cheats => self.turn.lab.open,
            // (whoever looks at others sees all of it)
            Control::Sight if self.turn.looks.flatten().is_some() => true,
            Control::Sight if self.turn.past.is_back() => self.turn.sight,
            Control::Sight => asked_for(self.live.pending, self.me).unwrap_or_else(|| self.live.game.cheats().sees_all(self.me)),
            Control::Look(p) => self.turn.looks.flatten().unwrap_or(self.me) == p,
            Control::Way(n) => self.way(n).is_some_and(|w| w.now),
            _ => false,
        }
    }

    fn label(&self, control: Control) -> String {
        match control {
            Control::Pause if *self.paused => tr!("replay-play"),
            Control::Pause => tr!("replay-pause"),
            Control::Present => tr!("bar-now"),
            Control::PlayOn => tr!("bar-play-on"),
            Control::Ways if self.turn.ways => tr!("show-people-done"),
            Control::Ways => tr!("past-ways", n = self.turn.past.lines().len() as u32),
            Control::Pace => crate::pace::said(self.turn.lab.speed, None),
            Control::Cheats => tr!("cheats-sign"),
            Control::Sight => tr!("cheats-sight"),
            Control::Look(p) => match self.live.game.computer(p) {
                _ if p == self.me => crate::platform::own_name(),
                Some(_) => tr!("bar-computer", n = u32::from(p)),
                None => tr!("player-number", n = u32::from(p)),
            },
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
            Control::Look(p) if p != self.me => self.live.game.computer(p).map_or_else(String::new, |c| crate::computers::name(&c)),
            Control::Way(_) if self.is_chosen(control) => tr!("past-way-now"),
            _ => String::new(),
        }
    }

    fn news(&self) -> String {
        if !self.turn.lab.news().is_empty() {
            return self.turn.lab.news().to_owned();
        }
        String::new()
    }

    fn press(&mut self, control: Control) {
        match control {
            Control::Pause => {
                *self.paused ^= true;
                self.turn.ahead = 0;
                self.turn.lab.rest();
            }
            Control::By(step, forth) => self.by(step, forth),
            Control::Seconds(s) => self.by_ticks(i64::from(s) * i64::from(self.beat().per_second())),
            Control::ToSecond(s) => {
                let to = i64::from(s) * i64::from(self.beat().per_second());
                self.by_ticks(to - i64::from(self.at()));
            }
            Control::Slower | Control::Faster => {
                let now = self.turn.speed.unwrap_or(self.turn.lab.speed);
                let next = wusel_input::speed::next(now, control == Control::Faster);
                self.turn.speed = Some(crate::pace::step(now, next, crate::pace::beyond()));
            }
            Control::Pace => self.turn.speed = Some(1.0),
            Control::PlayOn => (self.turn.plays_on, *self.paused) = (self.turn.past.is_back(), false),
            Control::Statistics => self.turn.compares = true,
            Control::Look(p) => self.turn.look = Some((p != self.me).then_some(p)),
            Control::Cheats => {
                self.turn.lab.turn_cheats();
                (self.turn.open, self.turn.ways) = (true, false);
            }
            Control::Sight if self.is_idle(control) => {}
            // (what is over stays as it was: they only see more of it)
            Control::Sight if self.turn.past.is_back() => self.see_past(),
            Control::Sight if asked_for(self.live.pending, self.me).is_some() => self.live.pending.retain(|(p, o)| *p != self.me || !matches!(o, Order::Cheat(Trick::Sight(_)))),
            Control::Win => self.cheat("win"),
            Control::Lose => self.cheat("lose"),
            Control::Sight => self.cheat("sight"),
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
                if self.turn.lab.open { self.turn.lab.open = false } else { self.turn.lab.open_for_things() }
                (self.turn.open, self.turn.ways) = (true, false);
            }
            _ => {}
        }
    }

    fn of_action(&self, _seat: usize, action: Action) -> Option<Control> {
        if action == Action::TryThings { Some(Control::Lab) } else { Control::of_step(action) }
    }

    fn go_to(&mut self, second: u64) {
        let (start, _) = self.turn.past.span();
        let ticks = second.saturating_mul(self.beat().per_second().into());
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
        self.turn.open = self.turn.past.is_back() || self.turn.lab.open || self.turn.cheated;
    }

    fn holds(&self) -> bool {
        self.turn.ways || self.turn.open && self.turn.lab.open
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
        if self.turn.plays_on {
            let (past, live) = self.both();
            self.turn.plays_on = past.is_back() && !past.part(live);
        }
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
pub(crate) mod tests {
    use super::*;
    use crate::gpu::Gpu;
    use crate::home::playback::{Playback, Watched};
    use winit::event::WindowEvent;
    use crate::replay::{FileStore, Recorder, Store, Viewer};
    use std::sync::Arc;
    use std::time::{Duration, Instant};
    use wusel_game::game::{Command, Game};

    /// The smallest match there is, or nothing without the game.
    pub(crate) fn small() -> Option<Match> {
        let data = wusel_formats::install::find()?;
        let folder = wusel_formats::text::find_ci(&data.join("Map"), "Multiplayer")?;
        let maps = std::fs::read_dir(folder).ok()?.flatten().map(|e| e.path());
        let maps = maps.filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("map")));
        let map = maps.min_by_key(|p| (p.metadata().map_or(u64::MAX, |m| m.len()), p.clone()))?;
        let rules = Arc::new(wusel_game::rules::Rules::load(&data, false).ok()?);
        Some(Match::from(Game::from_map(&wusel_game::randmap::open_map(&map).ok()?, rules).ok()?))
    }

    /// The bar of time, after so many seconds in which nobody has touched anything.
    fn wait(bar: &mut Playback, time: &mut dyn Timeline, seconds: u32) -> bool {
        (0..seconds * 4).for_each(|_| bar.frame(time, 0.25, (1920, 1080)));
        bar.is_shown()
    }

    fn a_bar() -> Option<Playback> {
        let gpu = Gpu::new(None, Gpu::instance(None)).ok()?;
        Some(Playback::new(&gpu, wgpu::TextureFormat::Rgba8UnormSrgb))
    }

    fn mouse(bar: &mut Playback, time: &mut dyn Timeline, x: f64, y: f64) {
        let position = winit::dpi::PhysicalPosition::new(x, y);
        bar.window_event(time, &WindowEvent::CursorMoved { device_id: winit::event::DeviceId::dummy(), position }, false);
    }

    /// With cheats the bar is there all the time, in a match that was loaded with them, too, until somebody puts it away.
    #[test]
    fn with_cheats_the_bar_stays() {
        let (Some(mut game), Some(mut bar)) = (small(), a_bar()) else {
            eprintln!("no game data, or nothing to draw with: skipped");
            return;
        };
        game.play_alone(true);
        let mut cheated = game.clone();
        cheated.step(&[(1, Order::Cheat(Trick::Switch(true)))]);
        let loaded = |game: Match| Session::loaded(crate::savegame::Loaded { game, crew: Default::default(), texture_set: 0, desk: Default::default(), notice: None, file: None }, 1);
        let mut session = loaded(cheated);
        let mut paused = false;
        session.keep_past();
        let mut time = session.timeline(&mut paused).unwrap();
        assert!(wait(&mut bar, &mut *time, 1) && wait(&mut bar, &mut *time, 60));
        // somebody puts it away: it only comes for a while when they go to its edge, or for good when they ask for it
        assert!(bar.press(&mut *time, "bar-close", None));
        assert!(!wait(&mut bar, &mut *time, 60));
        mouse(&mut bar, &mut *time, 960.0, 600.0);
        assert!(!wait(&mut bar, &mut *time, 1));
        mouse(&mut bar, &mut *time, 960.0, 5.0);
        assert!(wait(&mut bar, &mut *time, 1));
        mouse(&mut bar, &mut *time, 960.0, 600.0);
        assert!(wait(&mut bar, &mut *time, 1) && !wait(&mut bar, &mut *time, 10));
        assert!(bar.press(&mut *time, "bar", None));
        assert!(wait(&mut bar, &mut *time, 60));
    }

    /// Without cheats the bar never comes by itself: while the match stands still its clock opens it, and it goes again.
    #[test]
    fn without_cheats_the_bar_waits() {
        let (Some(mut game), Some(mut bar)) = (small(), a_bar()) else {
            eprintln!("no game data, or nothing to draw with: skipped");
            return;
        };
        game.play_alone(true);
        let mut session = Session::local(game, 1);
        session.have_past();
        for stands in [false, true, false] {
            let mut paused = stands;
            let mut time = session.timeline(&mut paused).unwrap();
            mouse(&mut bar, &mut *time, 960.0, 5.0);
            assert!(!wait(&mut bar, &mut *time, 10), "{stands}");
        }
        let mut paused = true;
        let mut time = session.timeline(&mut paused).unwrap();
        mouse(&mut bar, &mut *time, 960.0, 600.0);
        assert!(bar.press(&mut *time, "bar", None));
        assert!(wait(&mut bar, &mut *time, 60), "as long as it stands still");
        time.press(Control::Pause);
        assert!(!wait(&mut bar, &mut *time, 10));
        time.press(Control::Pause);
        assert!(!wait(&mut bar, &mut *time, 10));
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

    /// A match to look for mistakes: nothing is open before somebody asks for it in the strip.
    #[test]
    fn a_test_match_begins_calm() {
        let Some(mut game) = small() else {
            eprintln!("no game data: skipped");
            return;
        };
        game.play_alone(true);
        let mut session = Session::local(game, 1);
        session.try_things(true);
        session.see_all();
        assert!(!session.is_turning() && !session.is_trying());
        let (mut paused, mut acc) = (false, 0.0);
        // (its cheats are no reason to open anything)
        for _ in 0..3 {
            session.keep_past();
            session.advance_with(200.0, &mut acc, |_, _| {});
        }
        assert!(session.running().cheats().used() && !session.is_turning() && !session.is_trying());
        session.has_strip(true);
        assert!(session.timeline(&mut paused).is_some_and(|t| !t.is_open() && t.has_strip() && t.sheet().is_none()));
        session.open_bar();
        assert!(session.is_turning() && !session.is_trying());
        // one button for the cheats and all else there is to try: it opens the panel, and closes it
        press(&mut session, &mut paused, Control::Cheats);
        assert!(session.is_trying() && session.timeline(&mut paused).is_some_and(|t| t.is_chosen(Control::Cheats)));
        press(&mut session, &mut paused, Control::Cheats);
        assert!(!session.is_trying());
        // what leads back closes the panel, and only then is for the match
        session.try_things(false);
        let mut time = session.timeline(&mut paused).unwrap();
        assert!(time.holds() && time.step_back());
        assert!(!time.holds() && !time.step_back());
        drop(time);
        assert!(session.is_turning() && !session.is_trying());
    }

    /// The panel has the cheats, too: from another page the button of the bar leads to theirs, and what is pressed
    /// there is the same as in the chat.
    #[test]
    fn cheats_are_in_the_panel() {
        let Some(mut game) = small() else {
            eprintln!("no game data: skipped");
            return;
        };
        game.play_alone(true);
        let mut session = Session::local(game, 1);
        session.try_things(false);
        let (mut paused, mut acc) = (false, 0.0);
        let rows = |session: &mut Session, paused: &mut bool| session.timeline(paused).unwrap().sheet().expect("the panel").rows.len();
        let usual = rows(&mut session, &mut paused);
        press(&mut session, &mut paused, Control::Cheats);
        // (the pages, to win and to lose, and to see all of the land)
        assert!(session.is_trying() && rows(&mut session, &mut paused) == 3 && usual > 3);
        let on = |session: &mut Session, paused: &mut bool, name: &str, what: What| session.timeline(paused).unwrap().on_sheet(wusel_ui::node::id(name), &what);
        on(&mut session, &mut paused, "lab-sight", What::Switch(true));
        assert!(session.sees_all(1));
        on(&mut session, &mut paused, "lab-win", What::Press);
        for _ in 0..3 {
            session.advance_with(200.0, &mut acc, |_, _| {});
        }
        // (Settlers IV has a word of its own for who has won)
        let won = |session: &Session| session.running().s4().is_some_and(|g| g.mil.winner == Some(g.alliance(1)));
        assert!(won(&session) && session.running().cheats().used());
        // whoever wants to try things next time does not find the cheats there
        press(&mut session, &mut paused, Control::Cheats);
        session.try_things(false);
        assert!(rows(&mut session, &mut paused) != 3);
    }

    /// Whoever lifts the fog at a moment that is over is asked as before any cheat. With yes the match counts for nothing
    /// from then on, however they go on; with no there is still fog.
    #[test]
    fn to_see_all_of_the_past_is_a_cheat() {
        use crate::home::cheating;
        let Some(mut game) = small() else {
            eprintln!("no game data: skipped");
            return;
        };
        game.play_alone(true);
        let tick_ms = game.beat().length();
        for way in [Control::Present, Control::PlayOn] {
            let (mut acc, mut paused) = (0.0, false);
            let mut session = Session::local(game.clone(), 1);
            let Session::Local { game, past, .. } = &mut session else { unreachable!() };
            *past = Some(Box::new(Turn::new(game)));
            for _ in 0..200 {
                session.advance_with(tick_ms, &mut acc, |_, _| {});
            }
            press(&mut session, &mut paused, Control::By(Step::Ten, false));
            arrive(&mut session, &mut acc);
            // nobody has answered yet, or it was a no
            cheating::pretend(true);
            press(&mut session, &mut paused, Control::Sight);
            assert!(!session.sees_all(1) && !session.is_marked() && !session.to_save().cheats().used());
            // a yes
            assert_eq!(cheating::agree(), Some(cheating::Later::SeeAll));
            session.see_past();
            assert!(session.is_back() && session.sees_all(1));
            assert!(session.is_marked() && session.to_save().cheats().used() && session.kept().game.cheats().used());
            cheating::pretend(false);
            press(&mut session, &mut paused, way);
            session.timeline(&mut paused).unwrap().tend();
            assert!(!session.is_back());
            for _ in 0..3 {
                session.advance_with(tick_ms, &mut acc, |_, _| {});
            }
            assert!(session.running().cheats().used(), "{way:?}");
        }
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
        let (tick_ms, mut acc, mut paused) = (game.beat().length(), 0.0, false);
        let mut session = Session::local(game, 1);
        let Session::Local { game, past, .. } = &mut session else { unreachable!() };
        *past = Some(Box::new(Turn::new(game)));
        // (only of the ticks that somebody comes back to: a hash takes longer than a tick)
        let there = 600 - Step::Ten.ticks(game.beat()) + 1;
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
                if [there - 1, there, 600].contains(&m.tick()) {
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
        // neither is it to lift the fog there
        for all in [true, false] {
            press(&mut session, &mut paused, Control::Sight);
            session.advance(0.0, &mut acc);
            assert!(session.is_back() && session.sees_all(1) == all);
            assert_eq!(session.running().state_hash(), hashes[&there]);
        }
        // whoever looks at somebody else has nothing to switch: the own view stays as it was
        press(&mut session, &mut paused, Control::Sight);
        session.tell_looks(true, Some(2));
        assert!(session.timeline(&mut paused).is_some_and(|t| t.is_idle(Control::Sight) && t.is_chosen(Control::Sight)));
        press(&mut session, &mut paused, Control::Sight);
        session.tell_looks(true, None);
        assert!(session.sees_all(1) && session.timeline(&mut paused).is_some_and(|t| !t.is_idle(Control::Sight)));
        press(&mut session, &mut paused, Control::Sight);
        assert!(!session.sees_all(1));
        assert!(session.is_marked() && session.to_save().cheats().used() && !session.running().cheats().used());

        // where somebody can answer they are asked before an order takes them on from there
        crate::home::cheating::pretend(true);
        session.command(1, wander(true));
        session.advance(0.0, &mut acc);
        assert!(session.is_back());
        assert_eq!(crate::home::cheating::pretend(false), 1);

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
        // its bar is there all the time, while it goes on, too
        if let Some(mut bar) = a_bar() {
            v.go_to(0);
            assert!(wait(&mut bar, &mut Watched(&mut v), 1) && wait(&mut bar, &mut Watched(&mut v), 30));
            assert!(!Watched(&mut v).stays() && bar.press(&mut Watched(&mut v), "bar-close", None));
            assert!(!wait(&mut bar, &mut Watched(&mut v), 30));
        }

        // and the first one is still there
        press(&mut session, &mut paused, Control::Ways);
        let line = session.timeline(&mut paused).unwrap();
        assert_eq!(line.list(), [Control::Way(0), Control::Way(1)]);
        assert!(line.is_chosen(Control::Way(1)) && !line.note(Control::Way(1)).is_empty());
        drop(line);
        press(&mut session, &mut paused, Control::Way(0));
        assert_eq!((session.running().tick(), session.running().state_hash()), (600, hashes[&600]));
        assert!(paused && session.take_jumped());

        // the button does the same as an order: it goes on from there
        press(&mut session, &mut paused, Control::By(Step::Ten, false));
        press(&mut session, &mut paused, Control::PlayOn);
        arrive(&mut session, &mut acc);
        session.timeline(&mut paused).unwrap().tend();
        assert!(!session.is_back() && !paused);
        assert_eq!((session.running().tick(), session.running().state_hash()), (there - 1, hashes[&(there - 1)]));
        press(&mut session, &mut paused, Control::Way(0));
        assert!(paused && session.running().tick() == 600);
        session.take_jumped();

        // a second further than anybody has played, while it stands still
        press(&mut session, &mut paused, Control::By(Step::Second, true));
        let begun = Instant::now();
        while session.is_on_its_way() && begun.elapsed() < Duration::from_secs(60) {
            session.advance(0.0, &mut acc);
        }
        assert_eq!(session.running().tick(), 600 + Step::Second.ticks(session.running().beat()));
        let _ = std::fs::remove_dir_all(&folder);
    }
}
