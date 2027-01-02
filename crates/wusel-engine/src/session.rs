//! Who drives the simulation: a local game, a multiplayer host or a guest
//! (lockstep over a network link, crates/wusel-net).

use wusel_game::game::Game;
use crate::pulse::{Net, Slow};
use crate::rewind::Turn;
use crate::savegame::{Desk, Loaded};
use wusel_match::ai::Crew;
use wusel_match::cheats::{Said, Trick};
use wusel_match::live::Live;
use wusel_match::typed::{self, NoHearer};
use wusel_match::{GameId, Match, Order};
use wusel_net::keys::Secret;
use wusel_net::loading::Loading;
use wusel_net::lockstep::{GuestSession, Host, Line};
use wusel_net::secret::{self, Want};
use wusel_net::show::Present;
use wusel_net::slow::{self, Why};
use wusel_net::transport::{DynLink, LinkEvent};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};

/// See [`set_watched`].
static WATCHED: AtomicBool = AtomicBool::new(false);

/// Somebody looks at the matches of this program, in a window. Then a match rather runs late than
/// hold up the picture: while another thread is still at the next tick, pictures go on, and what a
/// machine is too slow for is played slower. Else (tests, scripts) every tick runs when it is asked
/// for.
pub fn set_watched(on: bool) {
    WATCHED.store(on, Ordering::Relaxed);
}

pub(crate) fn is_watched() -> bool {
    WATCHED.load(Ordering::Relaxed)
}

/// So long may ticks take before the next picture, if there are several.
const LIMIT: Duration = Duration::from_millis(40);

/// How many ticks fit between two pictures.
pub(crate) struct Pace {
    begun: Instant,
    watched: bool,
    /// A picture for every tick at least. (Whoever is in a hurry would rather have the ticks.)
    calm: bool,
}

impl Pace {
    /// `ms`: so much of the match's time goes by until the picture.
    pub(crate) fn new(ms: f32, tick_ms: f32) -> Pace {
        Pace { begun: Instant::now(), watched: is_watched(), calm: ms < tick_ms }
    }

    /// Whether another tick is run, after `ran` of them.
    pub(crate) fn allows(&self, game: &Live, ran: u32) -> bool {
        match ran {
            _ if !self.watched => true,
            0 => !(self.calm && game.is_busy()),
            _ => self.begun.elapsed() < LIMIT,
        }
    }

    /// A tick that is to run now and has not been worked out yet rather waits for the next picture.
    fn spares(&self) -> bool {
        self.watched && self.calm
    }
}

/// A match as it was at one moment, see [`Session::kept`].
pub struct Kept {
    pub game: Arc<Match>,
    /// Nothing if no computer players run here.
    crew: Option<Receiver<Vec<u8>>>,
    /// The keys of a secret match: what is written of it is closed with them.
    pub secret: Option<Secret>,
}

impl Kept {
    /// Of a match without computer players here.
    pub fn alone(game: Arc<Match>) -> Kept {
        Kept { game, crew: None, secret: None }
    }

    /// What the computer players remembered ([`Crew::to_bytes`]); waits until they have written it
    /// down.
    pub fn crew(&self) -> anyhow::Result<Vec<u8>> {
        match &self.crew {
            Some(memory) => Ok(memory.recv()?),
            None => Ok(Crew::default().to_bytes()),
        }
    }
}

/// A match that one person plays alone.
fn alone(mut game: Match, crew: Crew) -> Live {
    game.play_alone(true);
    Live::new(game, crew)
}

/// Whom a chat line is for.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Hearers {
    #[default]
    All,
    Allies,
    /// Players, counted from 1.
    One(u8),
    These(Vec<u8>),
}

pub enum Session {
    Local {
        /// With its computer players.
        game: Box<Live>,
        /// The orders for the next tick.
        pending: Vec<(u8, Order)>,
        /// So many of them are in the tick that has been begun already.
        begun: Option<usize>,
        /// The player who sits here (1 unless played on from a replay).
        me: u8,
        /// What the savegame had for the screen, until that takes it.
        desk: Desk,
        /// What they have written to themselves.
        chat: Vec<Line>,
        /// What was played of it, to go back in ([`crate::rewind`]).
        past: Option<Box<Turn>>,
    },
    Host(Box<Host<DynLink>>),
    Guest(Box<GuestSession<DynLink>>),
    /// Watching a replay or, as a spectator, a live game (replay.rs):
    /// commands go nowhere.
    Replay(Box<crate::replay::Viewer>),
}

impl Session {
    /// The match is over for whoever sits here. (The memory of a large one takes a while to be given
    /// back: a thread does it. Others hear of it at once.)
    pub(crate) fn take_down(self) {
        match self {
            Session::Local { game, past, .. } => crate::home::leave::in_background((game, past)),
            Session::Host(h) => {
                let h = *h;
                drop(h.transport);
                crate::home::leave::in_background(h.game);
            }
            other => drop(other),
        }
    }

    /// A match on this machine alone.
    pub fn local(game: Match, me: u8) -> Session {
        crate::replay::matches::goes_on(None, 0);
        Session::alone(game, Crew::default(), me, Desk::default())
    }

    /// Go on from a replay, alone.
    pub fn again(game: Match, me: u8) -> Session {
        crate::replay::matches::goes_on(None, 0);
        Session::alone(game, Crew::default(), me, Desk { again: true, ..Desk::default() })
    }

    /// The match goes on from a replay: it counts for nothing, whoever wins.
    pub fn is_again(&self) -> bool {
        match self {
            Session::Local { desk, .. } => desk.again,
            Session::Host(h) => crate::options::is_again(h.options.as_deref()),
            Session::Guest(g) => crate::options::is_again(g.options.as_deref()),
            Session::Replay(_) => false,
        }
    }

    /// Go on with a savegame, alone.
    pub fn loaded(saved: Loaded, me: u8) -> Session {
        saved.begins();
        let desk = Desk { people: saved.people(), ..saved.desk };
        Session::alone(saved.game, saved.crew, me, desk)
    }

    fn alone(game: Match, crew: Crew, me: u8, desk: Desk) -> Session {
        let game = Box::new(alone(game, crew));
        Session::Local { game, pending: Vec::new(), begun: None, me, desk, chat: Vec::new(), past: None }
    }

    /// Another match in place of the running one. False in a network game.
    pub fn replace(&mut self, saved: Loaded) -> bool {
        let Session::Local { game, pending, begun, desk, past, .. } = self else { return false };
        saved.begins();
        **game = alone(saved.game, saved.crew);
        (*desk, *past) = (saved.desk, None);
        pending.clear();
        *begun = None;
        true
    }

    /// The name of the map, if the match comes from a savegame that knows it.
    pub fn map_of_savegame(&self) -> Option<&str> {
        match self {
            Session::Local { desk, .. } => Some(desk.map.as_str()).filter(|m| !m.is_empty()),
            _ => None,
        }
    }

    /// What that map says of itself.
    pub fn words_of_savegame(&self) -> &str {
        match self {
            Session::Local { desk, .. } => &desk.words,
            _ => "",
        }
    }

    /// What the savegame remembered for the screen of the match, once.
    pub fn take_desk(&mut self) -> Desk {
        match self {
            Session::Local { desk, .. } => {
                let again = desk.again;
                std::mem::replace(desk, Desk { again, ..Desk::default() })
            }
            _ => Desk::default(),
        }
    }

    /// What the savegame had for the curves of the statistics, once.
    pub fn take_curves(&mut self) -> Vec<u8> {
        match self {
            Session::Local { desk, .. } => std::mem::take(&mut desk.curves),
            _ => Vec::new(),
        }
    }

    /// What the computer players running here remember, for a savegame.
    pub fn crew_memory(&self) -> Vec<u8> {
        match self {
            Session::Local { game, past, .. } => {
                past.as_ref().and_then(|t| t.past.memory()).unwrap_or_else(|| game.crew_memory())
            }
            Session::Host(h) => h.game.crew_memory(),
            Session::Guest(_) | Session::Replay(_) => Crew::default().to_bytes(),
        }
    }

    /// The match as it is now, for another thread.
    pub fn shared(&self) -> Arc<Match> {
        match self {
            Session::Local { game, .. } => game.shared(),
            Session::Replay(v) => v.game().shared(),
            Session::Host(h) => h.game.shared(),
            Session::Guest(g) => g.game.as_ref().expect("guest has a game").shared(),
        }
    }

    /// The match and what [`Session::crew_memory`] gives, as they are now, for a savegame that
    /// another thread writes.
    pub fn kept(&self) -> Kept {
        let (game, crew) = match self {
            Session::Local { game, .. } => {
                let mut shared = game.shared();
                if self.is_marked() && !shared.cheats().used() {
                    std::sync::Arc::make_mut(&mut shared).mark_cheated();
                }
                (shared, Some(game.crew_memory_later()))
            }
            Session::Host(h) => (h.game.shared(), Some(h.game.crew_memory_later())),
            Session::Guest(g) => (g.game.as_ref().expect("guest has a game").shared(), None),
            Session::Replay(v) => (v.game().shared(), None),
        };
        Kept { game, crew, secret: self.secret().cloned() }
    }

    /// What the computer players have on their minds. Only where nobody else could be given away.
    pub fn thoughts(&self) -> Vec<(u8, Vec<wusel_match::ai::Thought>)> {
        match self {
            // (they think in the match as it is played)
            _ if self.is_back() => Vec::new(),
            Session::Local { game, .. } => game.thoughts(),
            _ => Vec::new(),
        }
    }

    /// What a computer player tells about its plans; `None`: it does not think at this machine.
    pub fn plans(&self, player: u8) -> Option<Vec<String>> {
        match self {
            _ if self.is_back() => None,
            Session::Local { game, .. } => game.plans(player),
            // (whoever is the host of a secret match is not to know them)
            Session::Host(h) if !h.secrecy.is_closed() => h.game.plans(player),
            Session::Host(_) | Session::Guest(_) | Session::Replay(_) => None,
        }
    }

    /// Mistakes in the programs of the computer players that think at this machine, since the last
    /// call, with the player.
    pub fn take_faults(&mut self) -> Vec<(u8, String)> {
        match self {
            _ if self.is_back() => Vec::new(),
            Session::Local { game, .. } => game.take_faults(),
            Session::Host(h) => h.game.take_faults(),
            Session::Guest(_) | Session::Replay(_) => Vec::new(),
        }
    }

    pub fn link_mut(&mut self) -> Option<&mut DynLink> {
        match self {
            Session::Local { .. } => None,
            Session::Replay(v) => v.room.as_mut().map(|r| r.link()),
            Session::Host(h) => Some(&mut h.transport),
            Session::Guest(g) => Some(&mut g.transport),
        }
    }

    /// A ranked match not reported yet.
    pub fn is_ranked(&self) -> bool {
        match self {
            Session::Local { .. } | Session::Replay(_) => false,
            Session::Host(h) => h.transport.rated(),
            Session::Guest(g) => g.transport.rated(),
        }
    }

    /// Report a ranked match's result (once).
    pub fn report_ranked(&mut self, won: bool) {
        if let Some(t) = self.link_mut() {
            t.report_result(won);
        }
    }

    /// Leaving a ranked match before its end: a loss, unless the opponent
    /// has already left for good.
    pub fn leave_ranked(&mut self) {
        if let Some(t) = self.link_mut()
            && t.rated()
        {
            let alone = t.peer_count() == 0;
            t.report_result(alone);
            // give the report a moment to leave before the client closes
            std::thread::sleep(std::time::Duration::from_millis(500));
        }
    }

    /// The match being played or watched, as it is on the screen.
    pub fn running(&self) -> &Match {
        self.seen()
    }

    /// See [`Live::moment`].
    pub fn moment(&self) -> u64 {
        self.seen().moment()
    }

    fn seen(&self) -> &Live {
        match self {
            Session::Local { game, past, .. } => past.as_ref().and_then(|t| t.past.shown()).unwrap_or(game),
            Session::Replay(v) => v.game(),
            Session::Host(h) => &h.game,
            Session::Guest(g) => g.game.as_ref().expect("guest has a game"),
        }
    }

    /// To change the match outside of its rules, for tests.
    pub fn running_mut(&mut self) -> Option<&mut Match> {
        self.live_mut().map(Live::get_mut)
    }

    fn live_mut(&mut self) -> Option<&mut Live> {
        match self {
            Session::Local { game, past, .. } => Some(past.as_mut().and_then(|t| t.past.shown_mut()).unwrap_or(game)),
            Session::Replay(v) => Some(v.game_mut()),
            Session::Host(h) => Some(&mut h.game),
            Session::Guest(g) => g.game.as_mut(),
        }
    }

    /// The match's Settlers IV part, for that game's own view and interface.
    pub fn game(&self) -> &Game {
        self.running().s4().expect("Settlers IV takes part")
    }

    /// Only for local games (debug placements, offscreen tests).
    pub fn game_mut(&mut self) -> Option<&mut Game> {
        match self {
            _ if self.is_back() => None,
            Session::Local { game, .. } => game.get_mut().s4_mut(),
            _ => None,
        }
    }

    pub fn player(&self) -> u8 {
        match self {
            Session::Local { me, .. } => *me,
            Session::Replay(v) => v.view().max(1),
            Session::Host(h) => h.player,
            Session::Guest(g) => g.player,
        }
    }

    /// The first of this machine's people who plays Settlers IV, else as
    /// [`Self::player`].
    pub fn player_of_s4(&self) -> u8 {
        let m = self.running();
        let own = |p: &u8| *p > 0 && m.game_of(*p) == wusel_match::GameId::S4;
        self.local_players().into_iter().find(own).unwrap_or_else(|| self.player())
    }

    /// Whoever plays alone goes on as another player, as a cheat of the original has it.
    pub fn play_as(&mut self, player: u8) {
        if let Session::Local { me, .. } = self {
            *me = player;
        }
    }

    /// The players of this machine's people, 0 for who watches.
    pub fn local_players(&self) -> Vec<u8> {
        match self {
            Session::Local { me, .. } => vec![*me],
            Session::Replay(v) => v.views.clone(),
            Session::Host(h) => h.players.clone(),
            Session::Guest(g) => g.players.clone(),
        }
    }

    /// Issue a command as player `issuer` (0 = debug/system, local only). Of somebody who looks
    /// at what was: the match goes on from there.
    pub fn command(&mut self, issuer: u8, cmd: impl Into<Order>) {
        let cmd = cmd.into();
        let m = self.running();
        if m.is_too_late(issuer, &cmd) || !self.is_replay() && crate::home::cheating::holds_back(m, issuer, &cmd) {
            return;
        }
        // (they would show what is to stay a secret)
        if self.is_closed() && matches!(&cmd, Order::Cheat(trick) if *trick != Trick::DebugView) {
            return;
        }
        match self {
            Session::Local { pending, past, .. } => match (cmd, past.as_mut().filter(|t| t.past.is_back())) {
                // (nothing happens in the match by these)
                (order, Some(_)) if wusel_match::signals::is_of_signal(&order) => {}
                (look @ Order::Cheat(Trick::Look | Trick::DebugView), Some(turn)) => _ = turn.past.hold(issuer, look),
                (order, Some(_)) if crate::home::cheating::asks_to_play_on(issuer, &order) => {}
                (order, _) => pending.push((issuer, order)),
            },
            Session::Replay(_) => {}
            // split screen: a player of this machine; else its first one
            Session::Host(h) if h.players.contains(&issuer) => h.command_as(issuer, cmd),
            Session::Guest(g) if g.players.contains(&issuer) => g.command_as(issuer, cmd),
            Session::Host(h) => h.command(cmd),
            Session::Guest(g) => g.command(cmd),
        }
    }

    /// What a player shows the allies ([`wusel_match::signals::Signal::orders`]): all of it has to be there in
    /// the same tick.
    pub fn signal(&mut self, player: u8, orders: Vec<Order>) {
        match self {
            Session::Guest(g) if g.players.contains(&player) => g.commands_as(player, orders),
            _ => orders.into_iter().for_each(|o| self.command(player, o)),
        }
    }

    /// A command of the game itself (issuer 0: computer control, alliances),
    /// which only a single-player game or the host may give.
    pub fn system_command(&mut self, cmd: impl Into<Order>) {
        let cmd = cmd.into();
        match self {
            Session::Local { pending, .. } => pending.push((0, cmd)),
            Session::Replay(_) => {}
            Session::Host(h) => h.system_command(cmd),
            Session::Guest(_) => log::warn!("a guest cannot give {cmd:?}"),
        }
    }

    /// Advance by `ms` milliseconds of wall-clock time; `acc` carries the
    /// remainder between frames (for interpolation).
    pub fn advance(&mut self, ms: f32, acc: &mut f32) {
        self.advance_with(ms, acc, |_, _| {});
    }

    /// Like `advance`, calling `on_tick` after every simulated tick with the
    /// commands it ran (client state that follows the game tick by tick:
    /// fog, cosmetic events, the replay recording).
    pub fn advance_with(&mut self, ms: f32, acc: &mut f32, mut on_tick: impl FnMut(&Match, &[(u8, Order)])) {
        let (began, before, mut ticks) = (Instant::now(), self.worked(), 0);
        self.go_on(ms, acc, |m, orders| {
            ticks += 1;
            crate::debug_view::ticked(m);
            on_tick(m, orders);
        });
        // (a tick that ran on another thread took longer than it kept this one busy)
        crate::debug_view::ran(began.elapsed().max(self.worked().saturating_sub(before)), ticks);
    }

    /// See [`Live::worked`].
    fn worked(&mut self) -> Duration {
        self.live_mut().map_or(Duration::ZERO, |m| m.worked())
    }

    fn go_on(&mut self, ms: f32, acc: &mut f32, mut on_tick: impl FnMut(&Match, &[(u8, Order)])) {
        crate::options::use_cores();
        self.share_options();
        // scripts ask who sits here; not part of the shared state (and lost
        // with every resync snapshot), so set it each time
        let me = self.player_of_s4();
        let Some(running) = self.live_mut() else { return };
        running.set_local_player(me);
        let tick_ms = running.beat().length();
        let (pace, mut ran) = (Pace::new(ms, tick_ms), 0);
        let late = *acc >= tick_ms;
        // (whoever watches has a speed of their own, and so has what was)
        if !matches!(self, Session::Replay(_)) && !self.is_back() {
            *acc += ms.min(1000.0);
        }
        match self {
            Session::Replay(v) => v.advance(ms, acc, on_tick),
            Session::Local { game, pending, begun, past, .. } => {
                if let Some(turn) = past.as_mut().filter(|t| t.past.is_back()) {
                    let live = Present { game, pending, begun };
                    *acc = turn.past.advance(live, ms.min(1000.0), LIMIT, |m| on_tick(m, &[]));
                    return;
                }
                // what people have ordered since the next tick was begun is in it, too (but one that is
                // late already does not wait for more and more orders)
                let again = !late && begun.is_some_and(|n| n < pending.len());
                if again {
                    game.begin_again(pending);
                    *begun = Some(pending.len());
                }
                let until = Instant::now() + LIMIT;
                loop {
                    let due = *acc >= tick_ms;
                    let waits = past.as_ref().is_some_and(|t| t.lab.waits());
                    // (ticks that somebody wants to have behind them, whatever the time)
                    let ahead = past.as_mut().map(|t| &mut t.ahead).filter(|n| **n > 0);
                    if !due && (ahead.is_none() || Instant::now() >= until) {
                        break;
                    }
                    if !pace.allows(game, ran) || again && ran == 0 && pace.spares() {
                        *acc = acc.min(tick_ms);
                        break;
                    }
                    ran += 1;
                    if due {
                        *acc -= tick_ms;
                    }
                    // (one whose time has come counts only for whoever waits for something)
                    if let Some(ahead) = ahead.filter(|_| waits || !due) {
                        *ahead -= 1;
                    }
                    let cmds = match begun.take() {
                        // (what people have ordered while it was late already comes a tick later)
                        Some(n) => pending.drain(..n.min(pending.len())).collect(),
                        None => with_thoughts(game, pending),
                    };
                    game.step(&cmds);
                    on_tick(game, &cmds);
                    game.think();
                    if let Some(turn) = past {
                        turn.past.played(game, &cmds);
                        if turn.look(game) {
                            *acc = 0.0;
                            break;
                        }
                    }
                }
                // Long ticks are begun before their time, so that the picture does not wait for
                // them, but as late as possible: an order that comes after that has it begun again.
                // (Faster than one tick for each picture, there is no time in between.)
                let left = tick_ms - *acc;
                if begun.is_none() && game.is_slow() && left > ms && left <= 2.0 * ms + game.lead().as_secs_f32() * 1000.0 && game.has_thought() {
                    *pending = with_thoughts(game, pending);
                    game.begin(pending);
                    *begun = Some(pending.len());
                }
            }
            Session::Host(h) => {
                h.percent = (crate::options::match_speed() * 100.0) as u32;
                h.set_least_delay(crate::options::least_delay());
                h.poll();
                // (the host of a secret match may sit at another machine)
                for want in std::mem::take(&mut h.secrecy.wants) {
                    let Want::Speed(percent) = want else { continue };
                    let old = h.options.as_ref().filter(|_| crate::options::on("host_speed"));
                    if let Some(new) = old.and_then(|old| with_speed(old, percent as f32 / 100.0)) {
                        h.set_options(new);
                    }
                }
                for e in h.transport.take_events() {
                    match e {
                        LinkEvent::Code(code) => {
                            if let Some(c) = &code {
                                log::info!("game code: {c}");
                            }
                            h.set_room_code(code);
                        }
                        // a continued game: only its players get in
                        LinkEvent::Knock { knock, identity, name } => {
                            let ok = h.has_seat(&identity);
                            log::info!("{name} knocks: {}", if ok { "admitted" } else { "not a player" });
                            h.transport.answer_knock(&knock, ok);
                        }
                    }
                }
                let (speed, passed) = (crate::options::match_speed().max(0.1), ms.min(1000.0));
                h.run(acc, passed, speed, |game, ran| pace.allows(game, ran), on_tick);
            }
            Session::Guest(g) => {
                // (the line has its own time, however fast the match runs)
                let (speed, passed) = (crate::options::match_speed().max(0.1), ms.min(1000.0));
                g.store.pass(passed / speed);
                g.poll();
                if let Some(c) = g.roster.as_ref().and_then(|r| r.room_code.clone()) {
                    g.transport.set_code(Some(c));
                }
                if !g.host_lost {
                    g.transport.host_back();
                } else if !g.transport.host_gone() {
                    g.transport.reconnect();
                } else if let Some(r) = g.roster.clone() {
                    // the host is gone for good: the first player in line hosts
                    let turn = g.migration_turn();
                    if g.transport.migrate(r.token, turn) {
                        g.transport
                            .host_continuation(r.token, (r.seats.len() + r.free.len() + 1) as u32);
                        self.become_host();
                        return;
                    }
                }
                g.run(acc, passed, speed, |game, ran| pace.allows(game, ran), on_tick);
            }
        }
    }

    /// The options every player must share: a host tells its own (once,
    /// when the game starts), a guest takes the host's; a game on one
    /// machine has the player's own.
    fn share_options(&mut self) {
        match self {
            // (they are those of the match that goes on behind it)
            Session::Replay(v) if v.taking_part().is_some() => {}
            Session::Local { .. } | Session::Replay(_) => crate::options::set_session_rules(None),
            Session::Host(h) => {
                if h.options.is_none() {
                    h.set_options(crate::options::session_rules(&h.game));
                }
                crate::options::set_session_rules(h.options.as_deref());
            }
            Session::Guest(g) => crate::options::set_session_rules(g.options.as_deref()),
        }
    }

    /// Guest → host of the same game (host migration).
    fn become_host(&mut self) {
        let Session::Guest(g) = self else { return };
        let Some(game) = g.game.as_ref().map(|g| Match::clone(g)) else { return };
        let old = std::mem::replace(
            self,
            Session::local(game, 1),
        );
        let Session::Guest(g) = old else { return };
        match Host::from_guest(*g) {
            Some(h) => *self = Session::Host(Box::new(h)),
            None => log::warn!("no roster: continuing alone"),
        }
    }

    /// In a network match how long the way to the others and back takes, in milliseconds.
    pub fn delay(&self) -> Option<u32> {
        match self {
            Session::Host(h) => h.round_trip(),
            Session::Guest(g) => g.round_trip(),
            Session::Local { .. } | Session::Replay(_) => None,
        }
    }

    /// An order of this machine has happened after fewer ticks than these, or it was refused. `None`: in the
    /// next one, nobody else is there.
    pub fn ticks_to_wait(&self) -> Option<u32> {
        // (twice as long as it should take)
        Some(match self {
            Session::Host(h) => 2 * (h.delay + 2),
            Session::Guest(g) => {
                let way = g.round_trip().unwrap_or(0) * g.game.as_ref()?.beat().per_second() / 1000;
                2 * (way + g.ready_ticks() + 2)
            }
            Session::Local { .. } | Session::Replay(_) => return None,
        })
    }

    /// How this machine gets on in a network match. Whoever hosts waits for a guest that lags behind;
    /// a guest waits for a tick that is due, while one that is too slow itself has more and more
    /// ticks before it.
    pub fn standing(&self) -> Option<Net> {
        let lags = |at: Instant| at.elapsed() < Duration::from_millis(500);
        Some(match self {
            Session::Local { .. } | Session::Replay(_) => return None,
            Session::Guest(g) if g.lagged.is_some_and(lags) => Net::Lags,
            Session::Host(h) if !h.waiting_for().is_empty() => Net::Waits,
            Session::Guest(g) if g.store.is_dry() => Net::Waits,
            Session::Host(_) | Session::Guest(_) => Net::Runs,
        })
    }

    /// Somebody's computer or line is too slow for the match again and again. Everybody reads whose it is, and whoever
    /// sits there what helps. (A connection that is lost has the [`Session::banner`].)
    pub fn slow(&self) -> Option<Slow> {
        let (slow, me) = match self {
            Session::Host(h) => (&h.slow, 0),
            Session::Guest(g) => (&g.slow, g.member),
            Session::Local { .. } | Session::Replay(_) => return None,
        };
        who_is_slow(slow, me, crate::options::match_speed())
    }

    /// One-line network status for the window title.
    pub fn status(&mut self) -> String {
        match self {
            Session::Replay(v) if v.is_live() => format!(" — spectating, desyncs {}{}", v.desyncs(), if v.ended() { ", ended" } else { "" }),
            Session::Local { .. } | Session::Replay(_) => String::new(),
            Session::Host(h) => {
                let lagging = h.lagging();
                format!(
                    " — host, code {} — {} guest(s), delay {} ticks, resyncs {}{}",
                    h.room_code.clone().unwrap_or_else(|| "…".into()),
                    h.guest_players().len(),
                    h.delay,
                    h.resyncs,
                    if lagging.is_empty() {
                        String::new()
                    } else {
                        format!(", lagging: {lagging:?}")
                    } + &h
                        .last_desync
                        .as_ref()
                        .map(|d| format!(", last desync: {d}"))
                        .unwrap_or_default()
                )
            }
            Session::Guest(g) => format!(" — player {}, resyncs {}", g.player, g.resyncs),
        }
    }

    /// Take what the map script posted for the client (`ScriptOutput`s). What it posted once does
    /// not come again for somebody who looks back.
    pub fn take_script_output(&mut self) -> Vec<wusel_game::script::ScriptOutput> {
        let back = self.is_back();
        self.live_mut().map(Live::take_script_output).filter(|_| !back).unwrap_or_default()
    }

    /// The other humans' display names by player number: the host asks its transport about each connected guest, a
    /// guest about the host, and that one and the lobby's slots about everybody else.
    pub fn player_names(&self) -> std::collections::HashMap<u8, String> {
        use wusel_net::transport::Transport;
        let mut out = std::collections::HashMap::new();
        match self {
            Session::Local { .. } | Session::Replay(_) => {}
            Session::Host(h) => {
                for (peer, p) in h.guest_players() {
                    if let Some(n) = h.name_of(peer, p) {
                        out.insert(p, n);
                    }
                }
            }
            Session::Guest(g) => {
                out.extend(g.names());
                if let (Some(r), Some(n)) = (g.roster.as_ref(), g.transport.peer_name(g.host)) {
                    out.insert(r.host, n);
                }
            }
        }
        out.retain(|_, n| !n.trim().is_empty());
        let m = self.running();
        out.iter_mut().for_each(|(p, n)| *n = m.known_as(*p, n));
        out
    }

    /// Seats of a network game (for network saves).
    pub fn roster(&self) -> Option<wusel_net::msg::Roster> {
        match self {
            Session::Local { .. } | Session::Replay(_) => None,
            Session::Host(h) => Some(h.roster()),
            Session::Guest(g) => g.roster.clone(),
        }
    }

    /// The number of the network match.
    pub fn token(&self) -> Option<u64> {
        match self {
            Session::Local { .. } | Session::Replay(_) => None,
            Session::Host(h) => Some(h.token),
            Session::Guest(g) => g.roster.as_ref().map(|r| r.token),
        }
    }

    pub fn is_multiplayer(&self) -> bool {
        !matches!(self, Session::Local { .. } | Session::Replay(_))
    }

    /// Others are there, and it goes on while this machine does something else.
    pub fn is_shared(&self) -> bool {
        self.is_multiplayer() || matches!(self, Session::Replay(v) if v.room.is_some() || v.taking_part().is_some())
    }

    pub fn is_replay(&self) -> bool {
        matches!(self, Session::Replay(_))
    }

    /// The match in the network goes on without the people here, or its host is gone.
    pub fn is_cut_off(&self) -> bool {
        matches!(self, Session::Guest(g) if g.host_lost || g.kicked.is_some())
    }

    /// Why the host does not want the people here any more. Nobody tries to come back then.
    pub fn sent_away(&self) -> Option<&str> {
        if let Session::Guest(g) = self { g.kicked.as_deref() } else { None }
    }

    /// Others watch this replay with the people here, who are the ones that show it.
    pub fn shows_others(&self) -> bool {
        let Session::Replay(v) = self else { return false };
        let setup = v.room.as_ref().filter(|r| r.is_host()).and_then(crate::rooms::Room::setup);
        setup.is_some_and(|s| s.machines.iter().any(|m| m.number != wusel_net::lobby::HOST))
    }

    /// Host: give the game's spectators its stream, as `rec` records it
    /// (`Platform::serve_spectators`).
    pub fn serve_spectators(&mut self, rec: &mut crate::replay::Recorder) {
        if let Session::Host(h) = self {
            crate::platform::get().serve_spectators(&mut h.transport, rec);
        }
    }

    /// Hosting a network game (spectators get its stream).
    pub fn is_host(&self) -> bool {
        matches!(self, Session::Host(_))
    }

    /// Guest resyncs so far (the game state was replaced that often).
    pub fn resyncs(&self) -> u32 {
        match self {
            Session::Guest(g) => g.resyncs,
            _ => 0,
        }
    }

    /// Chat line from us to everybody, or a cheat of the original where the match allows them.
    pub fn say(&mut self, text: &str) {
        if let Some(rest) = typed::whispered(text) {
            return self.whisper(self.player(), rest).unwrap_or_else(crate::typing::say);
        }
        if let Session::Replay(v) = self {
            return v.room.iter_mut().for_each(|r| r.say(text));
        }
        match crate::typing::take(self, self.player(), text) {
            Some(Ok(())) => return,
            Some(Err(why)) => return crate::typing::say(why),
            None if self.is_multiplayer() && !self.chat_allowed() => return crate::typing::say(tr!("typed-no-chat")),
            None => {}
        }
        let (me, m) = (self.player(), self.running());
        match m.cheats().read(m.game_of(me), me, text) {
            Said::Cheat(trick) => return self.command(me, Order::Cheat(trick)),
            Said::Nothing => return,
            Said::Chat => {}
        }
        match self {
            Session::Local { chat, game, .. } => {
                chat.push(Line { from: game.known_as(me, &crate::platform::own_name()), text: text.to_owned(), ..Line::default() })
            }
            Session::Replay(_) => {}
            Session::Host(h) => h.say(text),
            Session::Guest(g) => g.say(text),
        }
    }

    /// `/w Name and the line`: only that one gets to see it. Whatever is wrong with it, it goes to nobody else.
    fn whisper(&mut self, me: u8, rest: &str) -> Result<(), String> {
        // (who watches a recording together has one line for all of them)
        if self.is_replay() {
            return Err(tr!("whisper-not-here"));
        }
        if self.is_multiplayer() && !self.chat_allowed() {
            return Err(tr!("typed-no-chat"));
        }
        let names = self.player_names();
        let people: Vec<(u8, String)> = self.others().into_iter().filter_map(|p| Some((p, names.get(&p)?.clone()))).collect();
        if people.is_empty() {
            return Err(tr!("chat-nobody"));
        }
        let (to, text) = typed::addressed(rest, &people).map_err(|no| {
            let all = people.iter().map(|p| p.1.as_str()).collect::<Vec<_>>().join(", ");
            match no {
                NoHearer::Unknown(name) => tr!("whisper-unknown", name = name.as_str(), all = all.as_str()),
                NoHearer::Several(name) => tr!("whisper-several", name = name.as_str()),
                NoHearer::Empty => tr!("whisper-empty", all = all.as_str()),
            }
        })?;
        self.tell(me, &[to], text)
    }

    /// A chat line of player `me` at this machine for some only. `Err`: nothing was sent, and why.
    pub fn say_to(&mut self, me: u8, to: Hearers, text: &str) -> Result<(), String> {
        if let Some(rest) = typed::whispered(text) {
            return self.whisper(me, rest);
        }
        // (whomever the lines are for, none of these is one)
        if let Some(taken) = crate::typing::take(self, me, text) {
            return taken;
        }
        if self.is_multiplayer() && !self.chat_allowed() {
            return Err(tr!("typed-no-chat"));
        }
        let allies = |s: &Session| -> Vec<u8> {
            let m = s.running();
            (1..=m.players()).filter(|&p| p != me && m.are_allies(me, p)).collect()
        };
        let to = match to {
            Hearers::All => {
                self.say(text);
                return Ok(());
            }
            Hearers::Allies => allies(self),
            // (who has left does not read it)
            Hearers::One(p) => self.player_names().contains_key(&p).then_some(p).into_iter().collect(),
            Hearers::These(all) => all.into_iter().filter(|p| *p != me).collect(),
        };
        self.tell(me, &to, text)
    }

    fn tell(&mut self, me: u8, to: &[u8], text: &str) -> Result<(), String> {
        if me == 0 || to.is_empty() {
            return Err(tr!("chat-nobody"));
        }
        match self {
            Session::Local { .. } | Session::Replay(_) => {}
            Session::Host(h) => h.say_to(me, to, text),
            Session::Guest(g) => {
                if !g.say_to(me, to, text) {
                    return Err(tr!("chat-no-team"));
                }
            }
        }
        Ok(())
    }

    /// Whom player `me` can write to: everybody, the allies, and each of the others alone.
    pub fn hearers(&self, me: u8) -> Vec<Hearers> {
        let mut all = vec![Hearers::All];
        if !self.is_multiplayer() || !self.chat_allowed() {
            return all;
        }
        let others = self.others();
        if others.iter().any(|&p| self.running().are_allies(me, p)) {
            all.push(Hearers::Allies);
        }
        // (with one other person it is the same as everybody)
        if others.len() > 1 {
            all.extend(others.into_iter().map(Hearers::One));
        }
        all
    }

    /// The players of the people at other machines.
    pub fn others(&self) -> Vec<u8> {
        let here = self.players_here();
        let mut others: Vec<u8> = self.player_names().into_keys().filter(|p| !here.contains(p)).collect();
        others.sort_unstable();
        others
    }

    /// The players of the people at this machine.
    pub(crate) fn players_here(&self) -> Vec<u8> {
        match self {
            Session::Local { me, .. } => vec![*me],
            Session::Replay(_) => Vec::new(),
            Session::Host(h) => h.players.clone(),
            Session::Guest(g) => g.players.clone(),
        }
    }

    /// How [`Self::hearers`] are called.
    pub fn hearers_name(&self, to: &Hearers) -> String {
        match to {
            Hearers::All => tr!("chat-to-all"),
            Hearers::Allies => tr!("chat-to-allies"),
            // (whoever has left has no name any more)
            Hearers::One(p) => tr!("chat-to-one", name = self.player_names().remove(p).unwrap_or_else(|| p.to_string()).as_str()),
            Hearers::These(all) => tr!("chat-to-one", name = tr!("chat-some", n = all.len()).as_str()),
        }
    }

    /// The same within a line.
    pub fn hearers_in_line(&self, to: &Hearers) -> String {
        match to {
            Hearers::All => tr!("chat-for-all"),
            Hearers::Allies => tr!("chat-for-allies"),
            Hearers::One(p) => tr!("chat-for-one", name = self.player_names().remove(p).unwrap_or_else(|| p.to_string()).as_str()),
            Hearers::These(all) => tr!("chat-for-some", n = all.len()),
        }
    }

    /// Whom a line was for, in the same words, if not for everybody.
    pub fn whom(&self, line: &Line) -> Option<String> {
        use crate::ui::news::Audience;
        let to = match (self.audience(line), &line.to[..]) {
            (Audience::All, _) => return None,
            // (also where there is a single one: both sides read the same)
            (Audience::Allies, _) => Hearers::Allies,
            (_, [one]) if self.players_here().contains(one) => return Some(tr!("chat-for-you")),
            (_, [one]) => Hearers::One(*one),
            (_, some) => Hearers::These(some.to_vec()),
        };
        Some(self.hearers_in_line(&to))
    }

    /// Somebody at this machine has said it.
    pub fn is_ours(&self, line: &Line) -> bool {
        let own = match self {
            Session::Host(h) => h.name.clone(),
            _ => crate::platform::own_name(),
        };
        said_here(line, &self.players_here(), &self.running().known_as(self.player(), &own), &self.player_names())
    }

    /// Whom a line was for.
    pub fn audience(&self, line: &Line) -> crate::ui::news::Audience {
        use crate::ui::news::Audience;
        let m = self.running();
        let ally = |p: u8| p != line.by && m.are_allies(line.by, p);
        // (all the people among them, if only one)
        let people = self.player_names();
        let allies = || people.keys().all(|&p| !ally(p) || line.to.contains(&p));
        match line.to[..] {
            [] => Audience::All,
            _ if line.to.iter().all(|&p| ally(p)) && allies() => Audience::Allies,
            [_] => Audience::One,
            _ => Audience::Some,
        }
    }

    /// Who said a line, and to whom if not to everybody.
    pub fn sender(&self, line: &Line) -> String {
        if line.to.is_empty() {
            return line.from.clone();
        }
        let m = self.running();
        let known = self.player_names();
        let to = match line.to[..] {
            [one] if self.players_here().contains(&one) => tr!("chat-you"),
            [one] if known.contains_key(&one) => known[&one].clone(),
            _ if line.to.iter().all(|&p| m.are_allies(line.by, p)) => tr!("chat-allies"),
            _ => tr!("chat-some", n = line.to.len()),
        };
        tr!("chat-from-to", from = line.from.as_str(), to = to.as_str())
    }

    /// Somebody can write here: to the others, or at least what is only for the program ([`crate::typing`]).
    pub fn may_type(&self) -> bool {
        self.chat_allowed() || self.is_multiplayer() && !self.is_replay()
    }

    /// Free-text chat runs only in private rooms. Settlers IV has the line for whoever plays
    /// alone, too: its cheats are typed there.
    pub fn chat_allowed(&self) -> bool {
        use wusel_net::transport::Transport;
        match self {
            Session::Local { game, me, .. } => {
                game.game_of(*me) == GameId::S4 && game.s4().is_some_and(|g| !g.script.setup.tutorial)
            }
            Session::Replay(v) => v.room.as_ref().is_some_and(|r| r.may_chat()),
            Session::Host(h) => h.transport.chat_allowed(),
            Session::Guest(g) => g.transport.chat_allowed(),
        }
    }

    /// Chat so far.
    pub fn chat(&self) -> &[Line] {
        match self {
            Session::Local { chat, .. } => chat,
            Session::Replay(v) => v.room.as_ref().map_or(&[], |r| r.chat()),
            Session::Host(h) => &h.chat,
            Session::Guest(g) => &g.chat,
        }
    }

    /// Player who paused the network game (0 = running).
    pub fn paused_by(&self) -> u8 {
        match self {
            Session::Local { .. } | Session::Replay(_) => 0,
            Session::Host(h) => h.paused,
            Session::Guest(g) => g.paused,
        }
    }

    /// The host makes a network match faster or slower for everybody (option `host_speed`), as far as
    /// `match_speed` goes. False: this is not the host, or it runs as fast already.
    pub fn set_speed(&mut self, speed: f32) -> bool {
        if !self.may_set_speed() {
            return false;
        }
        let new = |options: &Option<Vec<(String, i32)>>| options.as_ref().and_then(|old| with_speed(old, speed));
        match self {
            Session::Local { .. } | Session::Replay(_) => return false,
            Session::Host(h) => {
                let Some(new) = new(&h.options) else { return false };
                h.set_options(new);
            }
            // (the machine with the connections does it)
            Session::Guest(g) => {
                if new(&g.options).is_none() {
                    return false;
                }
                let by = g.secrecy.common.host;
                g.want(by, Want::Speed((speed * 100.0).round() as i32));
            }
        }
        self.share_options();
        true
    }

    /// Whether [`Self::set_speed`] can do anything here.
    pub fn may_set_speed(&self) -> bool {
        self.is_hosted_here() && crate::options::on("host_speed")
    }

    /// This machine is about to open the match, and has time for nothing else until
    /// [`Session::has_loaded`]: the others are told, and wait.
    pub(crate) fn load(&mut self) -> Option<Loading> {
        match self {
            Session::Local { .. } => None,
            Session::Host(h) => Some(h.load()),
            Session::Guest(g) => Some(g.load()),
            Session::Replay(v) => v.room.as_mut().map(|r| r.load()),
        }
    }

    pub(crate) fn has_loaded(&mut self, loading: Option<Loading>) {
        let Some(loading) = loading else { return };
        match self {
            Session::Local { .. } => {}
            Session::Host(h) => h.loaded(loading),
            Session::Guest(g) => g.loaded(loading),
            Session::Replay(v) => {
                if let Some(room) = &mut v.room {
                    room.loaded(loading);
                }
            }
        }
    }

    /// The host does not wait any longer for those who are still loading. False: there is nobody.
    pub(crate) fn go_on_without(&mut self) -> bool {
        let hosted = self.is_hosted_here();
        match self {
            Session::Host(h) if hosted => h.go_on_without(),
            Session::Guest(g) if hosted && g.waits_for().is_some() => {
                let by = g.secrecy.common.host;
                g.want(by, Want::GoOn);
                true
            }
            _ => false,
        }
    }

    /// Pause or resume a network game for everybody. (While it waits for somebody who is still
    /// loading, the host does not want to do that any longer.)
    pub fn toggle_pause(&mut self) {
        if self.go_on_without() {
            return;
        }
        match self {
            Session::Local { .. } | Session::Replay(_) => {}
            Session::Host(h) => {
                let p = h.player;
                h.set_paused(h.paused == 0, p)
            }
            Session::Guest(g) => g.request_pause(g.paused == 0),
        }
    }

    /// It stands for a reason that is told elsewhere, so it is not slow: people are still loading it, it
    /// begins in a moment, or the connection to the host is gone.
    pub fn stands(&self) -> bool {
        self.is_cut_off() || self.begins().is_some() || self.loads().is_some()
    }

    /// The match stands still for people who are still loading it.
    fn loads(&self) -> Option<String> {
        let names = |players: &mut dyn Iterator<Item = u8>| players.map(|p| self.person(p)).collect::<Vec<_>>().join(", ");
        let seconds = |left: Duration| left.as_millis().div_ceil(1000) as u32;
        match self {
            Session::Host(h) => {
                let (players, left) = h.loads()?;
                let (players, seconds) = (names(&mut players.into_iter()), seconds(left));
                Some(match crate::touch::is_phone() {
                    _ if !self.is_hosted_here() => tr!("net-loading", players = players.as_str(), seconds = seconds),
                    true => tr!("net-loading-tap", players = players.as_str(), seconds = seconds),
                    false => tr!("net-loading-key", players = players.as_str(), seconds = seconds),
                })
            }
            Session::Guest(g) => {
                let (players, left) = g.waits_for()?;
                let Some(left) = left else { return Some(tr!("net-loading-host")) };
                // (the host may not know yet that this machine is done; somebody else may share its
                // settlement, though)
                let members = || g.roster.iter().flat_map(|r| &r.members);
                let other = |p: &u8| !g.players.contains(p) || members().any(|m| m.1 == *p && m.0 != g.member);
                let players = names(&mut players.iter().copied().filter(other));
                (!players.is_empty()).then(|| tr!("net-loading", players = players.as_str(), seconds = seconds(left)))
            }
            Session::Local { .. } | Session::Replay(_) => None,
        }
    }

    /// It goes on from a replay, and that takes a moment.
    fn begins(&self) -> Option<String> {
        let (left, from) = match self {
            Session::Host(h) if !h.waiting_for_seats => (h.begins_in(), h.room.as_ref().map(|r| r.from())),
            Session::Guest(g) => (g.begins_in(), g.lobby.as_ref().and_then(|s| s.show.as_ref()?.from)),
            _ => return None,
        };
        match left {
            Some(left) => Some(tr!("again-begins", seconds = left.as_millis().div_ceil(1000) as u32)),
            None => (self.paused_by() != 0 && from == Some(self.running().tick())).then(|| tr!("again-begins-soon")),
        }
    }

    /// What somebody is called who plays along, here or somewhere else.
    pub(crate) fn person(&self, player: u8) -> String {
        let known = self.player_names().remove(&player).filter(|n| !n.trim().is_empty());
        match known {
            Some(name) => name,
            None if self.players_here().contains(&player) => crate::platform::own_name(),
            None => tr!("net-player", player = u32::from(player)),
        }
    }

    /// Network trouble worth showing on screen.
    pub fn banner(&self) -> Option<String> {
        if let Some(loads) = self.loads() {
            return Some(loads);
        }
        if let Some(begins) = self.begins() {
            return Some(begins);
        }
        if let Session::Host(h) = self {
            if h.waiting_for_seats {
                let (back, all) = h.seats_back();
                let code = h.room_code.clone().unwrap_or_else(|| "…".into());
                return Some(tr!("net-waiting-seats", back = back, all = all, code = code.as_str()));
            }
        }
        if self.paused_by() != 0 {
            return Some(tr!("net-paused-by", player = self.person(self.paused_by()).as_str()));
        }
        match self {
            Session::Local { .. } => crate::savegame::trouble(),
            Session::Replay(v) => v.banner(),
            Session::Host(h) => {
                let w = h.waiting_for();
                // short hiccups are normal; only say something after a second (and later where [`Session::slow`]
                // has said already why the match stands still now and then)
                let after = if h.slow.is_empty() { 1 } else { 5 };
                let w: Vec<_> = w.into_iter().filter(|(_, d)| d.as_secs() >= after).collect();
                if w.is_empty() {
                    return crate::savegame::trouble();
                }
                let names: Vec<String> = w.iter().map(|(p, _)| self.person(*p)).collect();
                let left = wusel_net::lockstep::STALL_DETACH
                    .saturating_sub(w.iter().map(|w| w.1).max().unwrap_or_default());
                Some(tr!("net-waiting-for", players = names.join(", ").as_str(), seconds = left.as_secs()))
            }
            Session::Guest(g) if g.host_lost => {
                Some(tr!("net-host-lost"))
            }
            Session::Guest(g) if g.kicked.as_deref() == Some(secret::NO_SEAT) => Some(tr!("secret-no-seat")),
            Session::Guest(g) if g.kicked.is_some() => {
                Some(tr!("net-disconnected", reason = g.kicked.as_deref().unwrap_or("")))
            }
            Session::Guest(_) => None,
        }
    }
}

/// What the machine `me` tells of those who are too slow for a match of this speed.
fn who_is_slow(slow: &slow::Slow, me: u32, speed: f32) -> Option<Slow> {
    let own = slow.why(me).map(|why| match (why, crate::touch::is_phone()) {
        (Why::Line, _) => tr!("net-slow-own-line"),
        (Why::Computer, false) if speed > 1.0 => tr!("net-slow-pc-speed"),
        (Why::Computer, true) if speed > 1.0 => tr!("net-slow-device-speed"),
        (Why::Computer, false) => tr!("net-slow-pc"),
        (Why::Computer, true) => tr!("net-slow-device"),
    });
    if let Some(text) = own {
        return Some(Slow { own: true, text });
    }
    let names = |all: &[(u32, String)]| all.iter().map(|m| m.1.as_str()).collect::<Vec<_>>().join(", ");
    let (computers, lines) = (names(&slow.computers), names(&slow.lines));
    let computers = (!computers.is_empty()).then(|| tr!("net-slow-computer", players = computers.as_str(), count = slow.computers.len()));
    let lines = (!lines.is_empty()).then(|| tr!("net-slow-line", players = lines.as_str(), count = slow.lines.len()));
    let text = computers.into_iter().chain(lines).collect::<Vec<_>>().join(" · ");
    (!text.is_empty()).then_some(Slow { own: false, text })
}

/// What everybody shares, with another speed. `None`: nothing changes.
fn with_speed(shared: &[(String, i32)], speed: f32) -> Option<Vec<(String, i32)>> {
    const KEY: &str = "match_speed";
    let option = wusel_options::find(KEY)?;
    let value = option.clean((speed * 100.0).round() as i32);
    let old = shared.iter().find(|(k, _)| k == KEY).map_or(0, |o| option.clean(o.1));
    let others = shared.iter().filter(|(k, _)| k != KEY).cloned();
    (value != old).then(|| others.chain([(KEY.to_string(), value)]).collect())
}

/// The orders for the next tick: what the computer players have thought of since the last one, then
/// what people have ordered.
fn with_thoughts(game: &mut Live, pending: &mut Vec<(u8, Order)>) -> Vec<(u8, Order)> {
    let mut orders = game.orders();
    orders.append(pending);
    orders
}

/// Whether one of the players `here` has said it. A line for everybody only tells a name, `own` or the
/// one others know (`names`): if somebody else is called the same, it may be theirs.
fn said_here(line: &Line, here: &[u8], own: &str, names: &std::collections::HashMap<u8, String>) -> bool {
    if line.by > 0 {
        return here.contains(&line.by);
    }
    let theirs = |ours: bool| names.iter().any(|(p, n)| *n == line.from && here.contains(p) == ours);
    !theirs(false) && (line.from == own || theirs(true))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;
    use wusel_match::setup::{MapData, Setup};
    use wusel_match::{GameId, Rulebook, files};

    #[test]
    fn who_is_too_slow_is_told_by_name() {
        let slow = slow::Slow { computers: vec![(0, "Alma".into()), (2, "Bernd".into())], lines: vec![(1, "Clara".into())] };
        let told = |me, speed| who_is_slow(&slow, me, speed).unwrap();
        // whoever it is reads what helps, …
        assert!([0, 1, 2].iter().all(|me| told(*me, 1.0).own));
        assert_ne!(told(0, 1.0), told(0, 2.0), "a slower speed helps only in a fast match");
        assert_eq!(told(1, 1.0), told(1, 2.0));
        // … the others who it is
        let others = told(3, 1.0);
        assert!(!others.own && ["Alma", "Bernd", "Clara"].iter().all(|name| others.text.contains(name)), "{}", others.text);
        assert_eq!(who_is_slow(&slow::Slow::default(), 3, 1.0), None);
    }

    #[test]
    fn the_host_changes_the_speed_in_steps() {
        use wusel_input::speed::next;
        let of = |all: &[(String, i32)]| all.iter().find(|o| o.0 == "match_speed").map(|o| o.1);
        // as it was agreed on: 150 percent
        let mut all = vec![("cheats".to_string(), 1), ("match_speed".to_string(), 150)];
        let mut now = 1.5;
        let mut way = Vec::new();
        for faster in [true, true, true, true, false, false, false, false, false] {
            if let Some(new) = with_speed(&all, next(now, faster)) {
                all = new;
                let v = of(&all).unwrap();
                now = if v == 0 { 1.0 } else { v as f32 / 100.0 };
                way.push(v);
            }
        }
        // (it ends at 400 and at 50; 0 is the usual speed)
        assert_eq!(way, [200, 300, 400, 300, 200, 0, 50]);
        assert_eq!((all.len(), &all[0]), (2, &("cheats".to_string(), 1)), "all else stays");
        // a match that says nothing about it has the usual speed
        assert_eq!(with_speed(&[], 1.0), None);
        assert_eq!(of(&with_speed(&[], 2.0).unwrap()), Some(200));
    }

    #[test]
    fn whose_line_it_is() {
        let names = |all: &[(u8, &str)]| all.iter().map(|(p, n)| (*p, n.to_string())).collect();
        let line = |by: u8, from: &str| Line { by, from: from.into(), ..Line::default() };
        // (a host does not find itself among the names, a guest does)
        for known in [names(&[(2, "Bernd")]), names(&[(1, "Anna"), (2, "Bernd")])] {
            assert!(said_here(&line(0, "Anna"), &[1], "Anna", &known));
            assert!(!said_here(&line(0, "Bernd"), &[1], "Anna", &known));
        }
        assert!(said_here(&line(0, "Known"), &[1], "Anna", &names(&[(1, "Known")])), "others know them by another name");
        assert!(!said_here(&line(0, "Anna"), &[1], "Anna", &names(&[(2, "Anna")])), "there are two of them");
        // lines for some tell the player
        assert!(said_here(&line(3, "Anna"), &[1, 3], "Anna", &names(&[(2, "Anna")])));
        assert!(!said_here(&line(2, "Anna"), &[1, 3], "Anna", &names(&[])));
    }

    #[test]
    fn pictures_go_on_while_a_tick_takes_long() {
        // (Settlers I makes its land without any files)
        let land = MapData::open(GameId::S1, Path::new("8667715887436237-4.s1world")).unwrap();
        let setup = Setup::for_map(&land, "Small", "Host", files::installed()).unwrap();
        let mut game = Live::from(setup.begin(&land, None, &Rulebook::default(), 1).unwrap());
        let pace = |watched, calm, since| Pace { begun: Instant::now() - Duration::from_millis(since), watched, calm };
        // nobody is at anything: one tick at least, however long the picture has taken
        assert!(pace(true, true, 500).allows(&game, 0));
        assert!(pace(true, true, 0).allows(&game, 1));
        assert!(!pace(true, true, 500).allows(&game, 1));
        // without a window every tick runs
        assert!(pace(false, true, 500).allows(&game, 1));
        wusel_threads::pool::with(2, || game.begin(&[]));
        while !game.is_ready() {
            if game.is_busy() && !pace(true, true, 0).allows(&game, 0) {
                // whoever is in a hurry waits for it
                assert!(pace(true, false, 0).allows(&game, 0) && pace(false, true, 0).allows(&game, 0));
            }
            std::thread::yield_now();
        }
        assert!(pace(true, true, 0).allows(&game, 0));
    }
    /// Long ticks are begun in the background, before their time. An order that came after that waited for
    /// a whole tick more, for no reason, and a recording may not have it in another one than the match.
    #[test]
    fn alone_an_order_is_in_the_very_next_tick() {
        let land = MapData::open(GameId::S1, Path::new("8667715887436237-4.s1world")).unwrap();
        let setup = Setup::for_map(&land, "Small", "Host", files::installed()).unwrap();
        let start = setup.begin(&land, None, &Rulebook::default(), 1).unwrap();
        for long in [false, true] {
            let mut session = Session::local(start.clone(), 1);
            let mut again = alone(start.clone(), Crew::default());
            let tick_ms = session.running().beat().length();
            let (mut acc, mut given, mut early) = (0.0, Vec::new(), 0);
            wusel_threads::pool::with(2, || {
                for picture in 0..400u16 {
                    if long && let Some(m) = session.live_mut() {
                        m.suppose_long(Duration::from_millis(20));
                    }
                    // (every seventh picture: sometimes before the next tick was begun, sometimes after that)
                    if picture % 7 < 2 {
                        let order = Order::Draw { points: vec![[picture % 50, 9]], goes_on: false };
                        given.push((1, order.clone()));
                        session.command(1, order);
                        early += u32::from(session.live_mut().is_some_and(|m| m.has_begun()));
                    }
                    session.advance_with(tick_ms * 0.3, &mut acc, |m, orders| {
                        // (others may be from computer players)
                        let drawn: Vec<_> = orders.iter().filter(|o| matches!(o.1, Order::Draw { .. })).cloned().collect();
                        assert_eq!(drawn, std::mem::take(&mut given), "tick {}", m.tick());
                        again.step(orders);
                        assert_eq!(again.tick(), m.tick());
                    });
                }
            });
            assert!(early > 20 || !long, "{early}");
            assert!(session.running().tick() > 100);
            assert_eq!(again.state_hash(), session.running().state_hash());
        }
    }
}
