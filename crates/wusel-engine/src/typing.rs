// SPDX-License-Identifier: GPL-3.0-or-later

//! What somebody types into the line of the chat to have it done ([`Typed`]): taken out of the line
//! before anybody else could read it, and done here before the next picture. What changes the match is
//! an order of whoever typed it.

use crate::home::cheating::{self, orders};
use crate::home::over::{self, Goal};
use crate::replay::Control;
use crate::session::Session;
use crate::Running;
use std::cell::RefCell;
use wusel_match::cheats::Trick;
use wusel_match::signals::Signal;
use wusel_match::typed::{Typed, Whom};
use wusel_match::{GameId, Match, Order};
use wusel_menu::world::Command;

#[derive(Default)]
struct Desk {
    /// By whom, and what: not done yet.
    waits: Vec<(u8, Typed)>,
    /// They have been asked whether they really want this.
    asked: Option<(u8, Typed)>,
    /// To be said to them.
    says: Vec<String>,
}

thread_local! {
    static DESK: RefCell<Desk> = RefCell::default();
}

/// Another match.
pub(crate) fn forget() {
    DESK.take();
}

/// Whether the line is one of these; then it goes to nobody. `Err`: nothing comes of it, and why.
pub(crate) fn take(session: &Session, me: u8, line: &str) -> Option<Result<(), String>> {
    if session.is_replay() || me == 0 {
        return None;
    }
    let typed = Typed::read(line)?;
    let why_not = why_not(session, me, &typed);
    log::info!("typed: {typed:?}{}", if why_not.is_some() { ", not possible now" } else { "" });
    Some(match why_not {
        Some(why) => Err(why),
        None => {
            DESK.with_borrow_mut(|d| d.waits.push((me, typed)));
            Ok(())
        }
    })
}

/// To be said at the next opportunity.
pub(crate) fn say(text: String) {
    DESK.with_borrow_mut(|d| d.says.push(text));
}

fn why_not(session: &Session, me: u8, typed: &Typed) -> Option<String> {
    let m = session.running();
    let alone = matches!(session, Session::Local { .. });
    // (nobody can ask for cheats in either)
    let ranked = session.is_ranked() || session.is_closed();
    match typed {
        Typed::Unknown => Some(tr!("typed-unknown")),
        Typed::Whisper if session.is_multiplayer() && !session.chat_allowed() => Some(tr!("typed-no-chat")),
        Typed::Whisper if session.others().is_empty() => Some(tr!("chat-nobody")),
        Typed::Lose if m.falling(me).is_empty() => Some(tr!("typed-too-late")),
        Typed::Delete if m.vanishing(me).is_empty() => Some(tr!("typed-too-late")),
        Typed::Cheats if m.cheats().allowed() => Some(tr!("typed-cheats-on")),
        t if (*t == Typed::Cheats || t.needs_cheats()) && !ranked && m.cheats_pause(me).is_some() => {
            let left = m.cheats_pause(me).unwrap_or(0);
            Some(tr!("typed-ask-later", time = format!("{}:{:02}", left / 60, left % 60).as_str()))
        }
        Typed::Cheats if ranked || !m.may_ask_for_cheats(me) => Some(tr!("typed-no-cheats")),
        t if t.needs_cheats() && m.may_ask_for_cheats(me) && !ranked => Some(tr!("typed-ask-first")),
        t if t.needs_cheats() && !m.cheats().allowed() => Some(tr!("typed-no-cheats")),
        // (nobody can turn back or hurry on what others play)
        Typed::Skip(_) | Typed::SkipTo(_) if !alone => Some(tr!("typed-only-alone")),
        Typed::Speed(_) if !alone && !session.may_set_speed() => Some(tr!("typed-only-host")),
        Typed::Kill(w) | Typed::Computers(w, _) if whom(m, *w).is_empty() => Some(tr!("typed-no-computer")),
        Typed::AttackMe if whom(m, Whom::All).is_empty() => Some(tr!("typed-no-computer")),
        _ => None,
    }
}

/// These computer players, as far as they are there and can be told something.
fn whom(m: &Match, w: Whom) -> Vec<u8> {
    let is = |p: &u8| m.computer(*p).is_some() && m.plays(*p) && m.game_of(*p) == GameId::S4 && !m.defeated(*p);
    (1..=m.players()).filter(is).filter(|p| w == Whom::All || w == Whom::One(*p)).collect()
}

/// What can be typed now, for whoever sits here first.
pub(crate) fn all(session: &Session) -> Vec<Command> {
    let me = session.player();
    let known: [(&str, &str, &str, Typed); 15] = [
        ("help", "help", "", Typed::Help),
        ("ff", "ff", "/lose  /surrender", Typed::Lose),
        ("delete", "delete", "", Typed::Delete),
        ("p", "p", "/ping", Typed::Ping),
        ("w", "w Name …", "/whisper", Typed::Whisper),
        ("cheats", "cheats", "", Typed::Cheats),
        ("win", "win", "", Typed::Win),
        ("skip", "skip 5m", "", Typed::Skip(300)),
        ("skipto", "skipto 45m", "", Typed::SkipTo(2700)),
        ("gs", "gs 2", "", Typed::Speed(2.0)),
        ("sm", "sm 1", "", Typed::Sight(true)),
        ("kill", "kill 3", "", Typed::Kill(Whom::All)),
        ("aioff", "aioff 3", "", Typed::Computers(Whom::All, false)),
        ("aion", "aion 3", "", Typed::Computers(Whom::All, true)),
        ("attack", "attack me", "", Typed::AttackMe),
    ];
    let shown = known.into_iter().filter(|k| why_not(session, me, &k.3).is_none() && !(k.3 == Typed::Ping && !session.is_multiplayer()));
    // (the host of a match without cheats still decides how fast it goes)
    let alone = !session.is_multiplayer();
    shown.map(|(key, word, also, typed)| Command { key, word, also, cheat: typed.needs_cheats() || alone && typed.is_cheat() }).collect()
}

/// Before each frame of a match.
pub(crate) fn look(r: &mut Running) {
    let (says, waits) = DESK.with_borrow_mut(|d| (std::mem::take(&mut d.says), if r.over.is_none() { std::mem::take(&mut d.waits) } else { Vec::new() }));
    for text in says {
        tell(r, &text);
    }
    let mut left = waits.into_iter();
    while let Some((me, typed)) = left.next() {
        // (one question after the other)
        if r.over.is_some() {
            DESK.with_borrow_mut(|d| d.waits.extend(std::iter::once((me, typed)).chain(left)));
            return;
        }
        begin(r, me, typed);
    }
}

fn tell(r: &mut Running, text: &str) {
    if let Some(t) = r.table.as_mut() {
        t.message(text);
    } else if let Some(sc) = r.scene.as_mut() {
        sc.ui.push_state(text.to_owned());
    }
}

/// They are asked before what cannot be taken back.
fn begin(r: &mut Running, me: u8, typed: Typed) {
    let Some(session) = over::session(r) else { return };
    // (meanwhile it may be over)
    if let Some(why) = why_not(session, me, &typed) {
        return tell(r, &why);
    }
    let goal = match typed {
        Typed::Help => {
            let all = all(session);
            return over::open(r, Goal::Commands(all));
        }
        Typed::Lose => Goal::Falls { all: false },
        Typed::Delete => Goal::Falls { all: true },
        _ if typed.needs_cheats() && cheating::asks(session.running()) => Goal::Cheats,
        _ => return act(r, me, typed),
    };
    DESK.with_borrow_mut(|d| d.asked = Some((me, typed)));
    over::ask(r, goal);
}

/// They have answered; false: that was not about something typed.
pub(crate) fn answered(r: &mut Running, yes: bool) -> bool {
    let Some((me, typed)) = DESK.with_borrow_mut(|d| d.asked.take()) else { return false };
    if typed.needs_cheats() {
        cheating::set_agreed(yes);
    }
    if yes {
        act(r, me, typed);
    }
    true
}

fn act(r: &mut Running, me: u8, typed: Typed) {
    if typed == Typed::Ping {
        return ping(r, me);
    }
    let Some(session) = over::session(r) else { return };
    let m = session.running();
    let all = match &typed {
        Typed::Lose => m.falling(me),
        Typed::Delete => m.vanishing(me),
        Typed::Cheats => vec![Order::Cheat(Trick::Ask)],
        Typed::Win => orders(m, me, "win"),
        Typed::Sight(on) if m.cheats().sees_all(me) != *on => orders(m, me, "sight"),
        Typed::Kill(w) => whom(m, *w).into_iter().map(|player| Order::Cheat(Trick::Remove { player })).collect(),
        Typed::Computers(w, on) => whom(m, *w).into_iter().map(|player| Order::Cheat(Trick::Idle { player, on: !on })).collect(),
        Typed::AttackMe => vec![Order::Cheat(Trick::AttackMe)],
        _ => Vec::new(),
    };
    // (the first one switches them on)
    let first = (typed.needs_cheats() && !m.cheats().on(me)).then_some(Order::Cheat(Trick::Switch(true)));
    let all: Vec<Order> = first.into_iter().filter(|f| !all.contains(f)).collect::<Vec<_>>().into_iter().chain(all).collect();
    for order in all {
        session.command(me, order);
    }
    match typed {
        Typed::Speed(speed) if session.is_multiplayer() => _ = session.set_speed(speed),
        Typed::Speed(speed) => session.want_speed(speed),
        Typed::Skip(_) | Typed::SkipTo(_) => skip(r, &typed),
        _ => {}
    }
}

/// By the bar of the time, whatever the options say about it.
fn skip(r: &mut Running, typed: &Typed) {
    let paused = match (r.table.as_mut(), r.scene.as_mut()) {
        (Some(t), _) => {
            let (session, _, paused) = t.bar();
            Some((session, paused))
        }
        (None, Some(sc)) => Some((&mut sc.session, &mut sc.net.local_paused)),
        _ => None,
    };
    let Some((session, paused)) = paused else { return };
    session.have_past();
    let to = match typed {
        Typed::Skip(s) => Control::Seconds(*s),
        Typed::SkipTo(s) => Control::ToSecond(*s),
        _ => return,
    };
    if let Some(mut time) = session.timeline(paused) {
        time.press(to);
    }
}

/// As the key for it does, where the pointer is.
fn ping(r: &mut Running, me: u8) {
    if let Some(t) = r.table.as_mut() {
        return t.ping(me);
    }
    let (x, y) = r.cursor;
    if let Some(sc) = r.scene.as_mut() {
        sc.give_signal(Signal::Look, (x as f32, y as f32));
    }
}

/// The line is in the chat now, for them to send.
pub(crate) fn write(r: &mut Running, line: &str) {
    if let Some(sc) = r.scene.as_mut().filter(|_| r.table.is_none()) {
        sc.net.open_chat(&sc.session);
        if let Some(input) = &mut sc.net.input {
            *input = line.to_owned();
        }
    }
}
