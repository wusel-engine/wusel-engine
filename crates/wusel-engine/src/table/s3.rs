// SPDX-License-Identifier: GPL-3.0-or-later

//! The Settlers III at this screen: what `wusel-play-s3` shows and asks for,
//! put together with the client's match, settings, savegames and sound.
//! Players count from 1 in a match, from 0 there.

use super::{Land, Mode, Out, Seat, Table, Volumes, player_at};
use crate::among;
use crate::fingers::{Area, Button};
use crate::gpu::Gpu;
use crate::home::{after::known_of, window};
use crate::options::{has_touch_buttons, look, may_ask_for_help, may_compare, may_open_chains, may_open_settings, may_report, may_switch_pictures, on, value, wants_solid};
use crate::session::Hearers as To;
use crate::signals::{may_sound, of_action};
use crate::pulse::Pulse;
use crate::savegame;
use anyhow::{Context, Result};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;
use winit::event::{DeviceEvent, DeviceId, WindowEvent};
use wusel_input::action::Action;
use wusel_drawings::pointers::Sign;
use wusel_formats::gfx::player_color;
use wusel_gpu::{Other, WorldView};
use wusel_gpu3d::Drawn;
use wusel_match::setup::Tribe;
use wusel_match::{GameId, Match, Order, Why, files, lends};
use wusel_play_s3::options::{Drag, Language, PadStyle, Style};
use wusel_play_s3::{self as s3, Guise, Solid, Who};
use wusel_players::marks::Mark;
use wusel_sound::Game;
use wusel_sound::music::People;
use wusel_sound::speaker::{Settings as Levels, Speaker, World};
use wusel_menu::world as menu;
use wusel_ui_s3::game::{Counted, CounterSet, Course, Hearers, Line, Save, Standing, Sums};

/// This match, for the speaker.
pub(crate) const HERE: u32 = 1;

pub(crate) fn world(paused: bool) -> World {
    World { sounds: Game::S3, size: [0.0; 2], volume: 1.0, paused }
}

pub struct Screen {
    table: s3::Table,
    /// Only with a window; pictures and tests are silent.
    speaker: Option<Speaker>,
    people: Vec<Seat>,
    /// Whose music is played: the people of the first one here.
    music: Option<People>,
    /// The tick whose news were shown last.
    seen: u32,
    /// Somebody looks at another player ([`Table::watch`]).
    open: bool,
    /// Nobody plays here: it is a replay, or another player is looked at.
    watches: bool,
    /// The savegames in the game's own window, and their files.
    files: Vec<PathBuf>,
    /// [`savegame::written`] when they were read.
    written: u32,
    told: crate::worn::Told,
    /// Seconds until the volumes are looked at again: other screens can
    /// change them.
    levels_in: f32,
    /// Seconds until the people of the other games are looked at again.
    strangers_in: f32,
    /// Seconds until the lines about the goal of the match are written again.
    goal_in: f32,
    /// Nobody else plays along ([`Mode::alone`]).
    alone: bool,
    /// Seconds until whoever reads how the match stands gets newer numbers.
    standing_in: f32,
    paused: bool,
    /// In a match with Settlers IV: the version of its land.
    land: Option<u64>,
    /// The table was told who finds the models for 3D.
    solid: bool,
    /// Whoever plays knows that it did not work.
    solid_failed: bool,
    /// Seconds that somebody has waited for it.
    solid_waits: f32,
}

/// The table alone.
pub(crate) fn open(
    gpu: &Gpu,
    format: wgpu::TextureFormat,
    m: &Match,
    seats: &[Seat],
    names: &BTreeMap<u8, String>,
) -> Result<s3::Table> {
    let _packs = crate::home::sources::use_packs();
    let state = m.s3().context("no match of Settlers III")?;
    let folder = files::folder(GameId::S3).context("the files of Settlers III are missing")?;
    let who = (1..=m.players()).map(|p| who(m, p, names)).collect();
    let people = |s: &Seat| s3::Seat { player: s.player.map(|p| p - 1), name: s.name.clone() };
    let files = s3::Files { s3: folder, s4: files::folder(GameId::S4) };
    let at_screen = seats.iter().map(people).collect();
    let mut table = s3::Table::new(gpu, format, &files, state, who, at_screen, options(m, state.options.treaties))?;
    if let Some(mixed) = m.mixed() {
        table.set_among(state, among::land_for_s3(mixed, None));
    }
    table.input.set_phone(crate::touch::is_phone());
    table.set_finer(super::finer(m, seats.len()));
    table.set_still(crate::simple::on());
    count(&mut table);
    Ok(table)
}

/// The options may have changed.
pub(crate) fn refresh(table: &mut s3::Table, m: &Match, state: &wusel_s3::state::State) {
    table.set_options(state, options(m, state.options.treaties));
    count(table);
}

/// What the bar over the land counts, if there is to be one, and what is ready for it.
fn count(table: &mut s3::Table) {
    use crate::glance;
    let known = |ids: Vec<String>| ids.iter().filter_map(|id| Counted::from_id(id)).collect::<Vec<_>>();
    let on = glance::on();
    let ready = glance::SETS.into_iter().map(|name| (glance::set_name(name), glance::set("s3", name)));
    let sets = ready.chain(glance::own_sets("s3")).map(|(name, all)| CounterSet { name, all: known(all) });
    let client = table.client();
    client.counters = on.then(|| known(glance::chosen("s3")));
    client.counter_sets = if on { sets.collect() } else { Vec::new() };
    client.counter_keeper = glance::keeper().filter(|_| on).map(|name| tr!("counters-keep", name = name.as_str()));
}

impl Land for s3::Table {
    fn sights(&self, m: &Match) -> Vec<[f32; 2]> {
        m.s3().map(|state| self.sights(state)).unwrap_or_default()
    }

    fn look(&mut self, m: &Match, eyes: &[([f32; 2], f32)], dt: f32, part: f32, size: (u32, u32)) {
        if let Some(state) = m.s3() {
            self.show_lands(eyes);
            self.frame(state, [], dt, part, size);
        }
    }

    fn render(&mut self, gpu: &Gpu, target: &wgpu::TextureView, size: (u32, u32), m: &Match) {
        if let Some(state) = m.s3() {
            self.render(gpu, target, size, state);
        }
    }
}

impl Screen {
    pub fn new(
        gpu: &Gpu,
        format: wgpu::TextureFormat,
        m: &Match,
        seats: &[Seat],
        names: &BTreeMap<u8, String>,
    ) -> Result<Self> {
        let table = open(gpu, format, m, seats, names)?;
        let first = seats.iter().find_map(|s| s.player).unwrap_or(1);
        let state = m.s3().context("no match of Settlers III")?;
        let music = state.players.get(usize::from(first) - 1).map(|p| s3::names::people(p.people));
        let mut screen = Self {
            table,
            speaker: None,
            people: seats.to_vec(),
            music,
            seen: m.tick(),
            open: false,
            watches: false,
            files: Vec::new(),
            written: savegame::written(),
            told: Default::default(),
            levels_in: 0.0,
            strangers_in: 0.0,
            goal_in: 0.0,
            alone: false,
            standing_in: 0.0,
            paused: false,
            land: m.mixed().map(|mixed| mixed.s4.world.ground_version),
            solid: false,
            solid_failed: false,
            solid_waits: 0.0,
        };
        screen.list_saves();
        screen.tell_solid(m);
        Ok(screen)
    }

    /// The matches of this game that can be loaded, the newest first.
    fn list_saves(&mut self) {
        let ours = savegame::list_matches().into_iter().filter(|(_, h, _)| h.has(GameId::S3));
        let shown = |(path, head, date): (PathBuf, savegame::Head, String)| {
            let save = Save { name: savegame::display_name(&path), map: head.map, date };
            (path, save)
        };
        (self.files, self.table.client().saves) = ours.map(shown).unzip();
    }

    /// Tells the table who finds the models for 3D, each time somebody switches it on: so what did not work is
    /// tried again.
    fn tell_solid(&mut self, m: &Match) {
        let solid = shows_solid(m);
        if std::mem::replace(&mut self.solid, solid) != solid {
            (self.solid_failed, self.solid_waits) = (false, 0.0);
            self.table.set_solid(solid.then(|| Arc::new(crate::solid::sources) as s3::Find));
        }
        if solid {
            self.table.set_solid_detail(crate::solid::detail());
            self.table.solid_level().into_iter().for_each(crate::solid::found);
        }
    }

    /// The volumes of the settings, for the speaker and the game's own window.
    fn levels(&mut self) {
        self.levels_in = 1.0;
        let now = crate::settings::now().audio(Default::default());
        let client = self.table.client();
        (client.effects, client.music) = (now.fx, now.music);
        let Some(speaker) = &mut self.speaker else { return };
        let levels = Levels { master: now.master, effects: now.fx, music: now.music, work: now.work, ..Default::default() };
        if speaker.settings() != levels {
            speaker.set_settings(levels);
        }
    }

    /// `None`: done here.
    fn translate(&mut self, out: s3::Out) -> Option<Out> {
        Some(match out {
            s3::Out::Order { player, command } => Out::Order(player + 1, Order::S3(command)),
            s3::Out::Signal { seat, what: Action::Draw, at } => Out::Draw(seat, Some(at.into())),
            s3::Out::Signal { seat, what, at } => Out::Point(seat, of_action(what)?, at.into()),
            s3::Out::Drawn { seat } => Out::Draw(seat, None),
            s3::Out::Before { seat, act } => Out::Bar(seat, act),
            s3::Out::Say { seat, text, to } => {
                // several people at one screen have one line to the others
                let text = match self.people.get(seat).filter(|_| self.people.len() > 1) {
                    Some(who) => format!("{}: {text}", who.name),
                    None => text,
                };
                let to = match to {
                    Hearers::All => return Some(Out::Say(text)),
                    Hearers::Allies => To::Allies,
                    Hearers::Marked => To::These(self.table.place(seat).marked().iter().map(|p| p as u8 + 1).collect()),
                };
                Out::Tell(player_at(&self.people, seat), to, text)
            }
            s3::Out::Answer { player, question, choice } => Out::Order(player + 1, crate::told::answer(question, choice)),
            s3::Out::Pause(on) => Out::Pause(on),
            s3::Out::Speed(speed) => Out::Speed(speed),
            s3::Out::SkipMinute => Out::Skip(60_000.0),
            s3::Out::Save(name) => Out::Save(name.unwrap_or_default()),
            s3::Out::Load(name) => {
                let list = &self.table.client().saves;
                Out::Load(self.files.get(list.iter().position(|s| s.name == name)?)?.clone())
            }
            s3::Out::Counters(all) => {
                let ids: Vec<String> = all.into_iter().map(Counted::id).collect();
                crate::glance::choose("s3", &ids);
                return None;
            }
            s3::Out::KeepCounters(all) => {
                crate::glance::keep("s3", &all.into_iter().map(Counted::id).collect::<Vec<_>>());
                count(&mut self.table);
                return None;
            }
            s3::Out::Settings => Out::Settings,
            s3::Out::Standing => Out::Standing,
            s3::Out::Chains { seat, player, house, area, beside } => Out::Chains { seat, player: player + 1, house, area, beside },
            s3::Out::TryThings => Out::TryThings,
            s3::Out::Covered { seat, done } => Out::Covered(seat, done),
            s3::Out::Help(asked) => Out::Help(asked),
            s3::Out::SwitchLook => Out::SwitchLook,
            s3::Out::Display(action) => Out::Display(action),
            s3::Out::RelationColours => Out::RelationColours,
            s3::Out::Fullscreen => Out::Fullscreen,
            s3::Out::Screenshot => Out::Screenshot,
            s3::Out::Report { player, area } => Out::Report { player: player.map(|p| p + 1), area },
            s3::Out::Leave => Out::Leave,
            s3::Out::Saves { load } => Out::Saves { load },
            s3::Out::AskToLeave => Out::AskToLeave,
            s3::Out::Pointer { x, y } => Out::Pointer { x, y },
            s3::Out::Volumes { effects, music } => {
                self.levels_in = 0.0;
                Out::Volumes(Volumes { effects, music })
            }
            s3::Out::Sound { seat, notice } => {
                // from the side where this person's view is
                let n = self.people.len().max(1);
                let pan = if n == 1 { 0.5 } else { (seat as f32 + 0.5) / n as f32 };
                if let Some(speaker) = &mut self.speaker {
                    speaker.notice(Game::S3, notice, pan);
                }
                return None;
            }
            s3::Out::KeepWatching => return None,
            s3::Out::Seat { seat, event } => {
                log::info!("seat {}: {event:?}", seat + 1);
                return None;
            }
        })
    }

    /// How the match stands for those who sit here: their own numbers and those the
    /// rules of the match let them see, and everybody's for those who only watch.
    fn standing(&mut self, m: &Match) -> Standing {
        let own: Vec<u8> = self.people.iter().filter_map(|s| s.player).collect();
        let all = self.watches || self.open || own.is_empty();
        let names = (1..).zip(self.table.who().iter().map(|w| w.name.clone())).collect();
        let known = |p: u8| all || own.iter().any(|o| m.may_compare(*o, p, self.alone));
        let o = known_of(window::standing(m, &names, &own, true), known);
        let course = |c: &menu::Course| {
            let line = |l: &menu::Line| Line { color: color(m, l.who.0), name: l.who.1.clone(), points: l.points.clone() };
            // (its curves have no unit)
            let name = if c.unit.is_empty() || c.shares { c.name.clone() } else { format!("{} ({})", c.name, c.unit) };
            Course { name, shares: c.shares, lines: c.lines.iter().map(line).collect() }
        };
        // whoever has a number in one of the columns has a row
        let table = |name: String, columns: Vec<String>, value: &dyn Fn(usize, u8) -> Option<String>| {
            let row = |p: &menu::Contender| {
                let values: Vec<Option<String>> = (0..columns.len()).map(|n| value(n, p.number)).collect();
                let some = values.iter().any(Option::is_some);
                some.then(|| (color(m, p.number), p.name.clone(), values.into_iter().map(Option::unwrap_or_default).collect()))
            };
            let rows = o.players.iter().filter_map(row).collect();
            Sums { name, columns, rows }
        };
        let now = |n: usize, p: u8| {
            let c = &o.courses[n];
            let last = c.lines.iter().find(|l| l.who.0 == p)?.points.last()?;
            Some(format!("{}{}", last.1, c.unit))
        };
        let short = |c: &menu::Course| if c.short.is_empty() { c.name.clone() } else { c.short.clone() };
        let mut tables = Vec::new();
        if let (Some((counted, values)), Some(race)) = (&o.goal, m.race()) {
            let of = |_: usize, p: u8| values.iter().find(|v| v.0 == p).map(|v| v.1.clone());
            tables.push(table(crate::goal::title(race.goal), vec![counted.clone()], &of));
        }
        tables.push(table(tr!("flow-stat-all"), o.courses.iter().map(short).collect(), &now));
        let mut courses = Vec::new();
        for c in &o.courses {
            courses.push(course(c));
            match &c.more {
                menu::More::Course(x) => courses.push(course(x)),
                menu::More::Table(t) => {
                    let of = |n: usize, p: u8| t.rows.iter().find(|r| r.0 == p).map(|r| r.3[n].to_string());
                    tables.push(table(t.name.clone(), t.columns.clone(), &of));
                }
                menu::More::Nothing => {}
            }
        }
        tables.retain(|t| !t.rows.is_empty());
        Standing { tables, courses }
    }

    fn listen(&mut self) {
        if let Some(speaker) = &mut self.speaker {
            let now = self.table.heard(HERE);
            speaker.update(&now.views, &now.heard);
        }
    }

    fn tell_world(&mut self) {
        if let Some(speaker) = &mut self.speaker {
            speaker.world(HERE, world(self.paused));
        }
    }
}

impl Table for Screen {
    fn devices(&mut self) -> Option<&mut wusel_input::devices::Devices> {
        Some(&mut self.table.input.devices)
    }

    fn spot(&self, seat: usize, at: (u16, u16)) -> Option<[f32; 2]> {
        self.table.spot(seat, at)
    }

    fn node_at(&self, m: &Match, seat: usize, x: f32, y: f32) -> Option<(u16, u16)> {
        self.table.node_at(m.s3()?, seat, x, y)
    }

    fn covered(&self, seat: usize) -> u32 {
        self.table.covered(seat)
    }

    fn pointer(&self, seat: usize) -> Option<(f32, f32)> {
        self.table.pointer(seat)
    }

    fn touched(&self, seat: usize) -> bool {
        self.table.touched(seat)
    }

    fn is_covered(&self, m: &Match, seat: usize, x: f32, y: f32) -> bool {
        m.s3().is_some_and(|s| self.table.is_covered(s, seat, x, y))
    }

    fn least_finger(&self, seat: usize) -> f32 {
        self.table.least_finger(seat)
    }

    fn set_fingers(&mut self, seat: usize, all: Vec<Button>) {
        self.table.set_fingers(seat, all);
    }

    fn set_question(&mut self, seat: usize, at: Option<Area>) {
        self.table.set_question(seat, at);
    }

    fn mark(&mut self, seat: usize, marks: Vec<Mark>) {
        self.table.mark(seat, marks);
    }

    fn signal(&mut self, seat: usize, text: &str, at: (u16, u16)) {
        self.table.signal(seat, text, at);
    }

    fn signal_sound(&mut self, kind: wusel_sound::signal::Kind) {
        if let Some(speaker) = self.speaker.as_mut().filter(|_| may_sound()) {
            speaker.signal(kind);
        }
    }

    fn show_place(&mut self, x: u16, y: u16) {
        self.table.show_place(x, y);
    }

    fn hand_out(&mut self, seat: usize, device: &str) {
        self.table.hand_out(seat, device);
    }

    fn keep_to(&mut self, area: [u32; 4]) {
        self.table.keep_to(area);
    }

    fn read_keys(&mut self) {
        self.table.set_controls(crate::home::controls::read());
    }

    fn attach(&mut self, music: bool, others: bool) {
        let mut speaker = Speaker::new(Levels::default());
        if let Some(folder) = files::folder(GameId::S3) {
            speaker.open(Game::S3, &folder);
            speaker.load(Game::S3);
            lends::music(GameId::S3).iter().for_each(|from| speaker.music_from(Game::S3, from));
        }
        // Read when somebody looks like a tribe of Settlers IV and works.
        if let Some(folder) = files::folder(GameId::S4) {
            speaker.open(Game::S4, &folder);
        }
        self.speaker = Some(speaker);
        self.levels();
        self.tell_world();
        if let Some(speaker) = self.speaker.as_mut().filter(|_| music) {
            speaker.music(Game::S3, self.music);
        }
        self.table.set_controls(crate::home::controls::read());
        let pads = crate::settings::now().controller;
        self.table.set_devices(wusel_input::devices::Devices::open(wusel_input::devices::Options {
            pads,
            // a pointer for everybody who has a mouse (Settlers IV cannot)
            several_mice: self.people.len() > 1 && !others,
        }));
        let devices: Vec<String> = self.people.iter().map(|s| s.device.clone()).collect();
        self.table.expect(&devices, others);
    }

    fn watch(&mut self, _gpu: &Gpu, m: &Match, players: &[Option<u8>], open: bool) {
        self.open = open;
        self.strangers_in = 0.0;
        self.table.open_land(open);
        let Some(state) = m.s3() else { return };
        for (one, player) in self.people.iter_mut().zip(players) {
            one.player = *player;
        }
        let seat = |s: &Seat| s3::Seat { player: s.player.map(|p| p - 1), name: s.name.clone() };
        if let Err(e) = self.table.set_seats(state, self.people.iter().map(seat).collect()) {
            log::warn!("another view: {e:#}");
        }
    }

    fn before(&mut self, all: Vec<&'static [wusel_input::action::Context]>) {
        self.table.set_before(all);
    }

    fn menu_signs(&self, seat: usize) -> Option<wusel_input::input::MenuSigns> {
        self.table.menu_signs(seat)
    }

    fn look_at(&mut self, seat: usize, camera: wusel_gpu::Camera) {
        self.table.look_at(seat, camera);
    }

    fn window_event(&mut self, event: &WindowEvent) {
        self.table.window_event(event);
    }

    fn device_event(&mut self, id: DeviceId, event: &DeviceEvent) {
        self.table.device_event(id, event);
    }

    fn frame(&mut self, m: &Match, dt: f32, part: f32, size: (u32, u32)) -> Vec<Out> {
        let Some(state) = m.s3() else { return Vec::new() };
        if savegame::written() != self.written {
            self.written = savegame::written();
            self.list_saves();
        }
        if let Some(mixed) = m.mixed()
            && self.land != Some(mixed.s4.world.ground_version)
        {
            self.land = Some(mixed.s4.world.ground_version);
            self.table.set_among(state, among::land_for_s3(mixed, None));
        }
        self.strangers_in -= dt;
        if let Some(mixed) = m.mixed().filter(|_| self.strangers_in <= 0.0) {
            // (as often as a small map is drawn, about)
            self.strangers_in = 1.0;
            let viewer = self.people.iter().find_map(|s| s.player);
            self.table.set_strangers(among::strangers_for_s3(mixed, viewer));
        }
        // (whoever looks at another player gave none of these orders)
        for r in m.refused(self.seen).filter(|_| !self.open) {
            if let (Order::S3(command), Why::S3(why)) = (&r.order, r.why) {
                self.table.refused(r.player - 1, command, why);
            }
        }
        self.goal_in -= dt;
        if (m.race().is_some() || m.scripts().is_some()) && self.goal_in <= 0.0 {
            self.goal_in = 0.5;
            let who = self.table.who().iter().map(|w| w.name.clone());
            let names = (1..).zip(who).collect();
            let all = std::iter::once(None).chain((1..=m.players()).map(Some));
            let alone = self.alone;
            let client = self.table.client();
            client.goal = all.clone().map(|p| crate::goal::lines(m, p, &names, alone)).collect();
            // (only who plays can answer, not who watches or looks at somebody else)
            client.asked = if self.watches { Vec::new() } else { all.map(|p| crate::told::asked(m, p, &names)).map(|a| a.map(question)).collect() };
        }
        self.standing_in -= dt;
        if !self.table.reads_standing() {
            // (nobody finds old numbers the next time)
            self.standing_in = 0.0;
            self.table.client().standing = None;
        } else if self.standing_in <= 0.0 {
            self.standing_in = 1.0;
            let now = self.standing(m);
            self.table.client().standing = Some(now.into());
        }
        if matches!(self.table.solid(), Solid::Failed(_)) && !std::mem::replace(&mut self.solid_failed, true) {
            self.table.message(&tr!("look-3d-failed"));
        }
        if self.table.solid() == Solid::Coming {
            self.solid_waits += dt;
        }
        self.table.client().compares = m.tells_all_numbers(self.alone);
        let wanted = self.table.frame(state, m.s3_news(self.seen), dt, part, size);
        self.seen = m.tick();
        let out = wanted.into_iter().filter_map(|o| self.translate(o)).collect();
        self.levels_in -= dt;
        if self.levels_in <= 0.0 {
            self.levels();
        }
        out
    }

    fn render(&mut self, gpu: &Gpu, target: &wgpu::TextureView, size: (u32, u32), m: &Match) {
        let Some(state) = m.s3() else { return };
        if let Some(colors) = self.told.again(m, self.table.viewers(), rgb) {
            self.table.wear(|p| colors(p.map(|p| p + 1)));
        }
        self.table.render(gpu, target, size, state);
        self.listen();
    }

    fn refresh(&mut self, _gpu: &Gpu, m: &Match) {
        // (tests have the original keys)
        if self.speaker.is_some() {
            self.table.set_controls(crate::home::controls::read());
        }
        self.levels_in = 0.0;
        if let Some(state) = m.s3() {
            refresh(&mut self.table, m, state);
            self.table.set_finer(super::finer(m, self.people.len()));
            self.table.set_still(crate::simple::on());
        }
        self.tell_solid(m);
    }

    fn finish(&mut self, gpu: &Gpu, m: &Match) {
        self.table.finish_looks();
        if let Some(state) = m.s3() {
            self.table.finish_solid(gpu, state);
        }
    }

    fn is_loading(&self) -> bool {
        self.table.is_loading()
    }

    fn solid_drawn(&self) -> Option<Drawn> {
        self.table.solid_drawn()
    }

    fn waits_for(&self) -> Option<String> {
        (self.table.solid() == Solid::Coming && self.solid_waits > 1.0).then(|| tr!("look-3d-coming"))
    }

    fn size_at(&self, percent: u32) -> u32 {
        self.table.size_at(percent)
    }

    fn looks(&self) -> (u32, bool) {
        (self.table.looks_put_on(), self.table.is_changing_looks() || self.table.solid() == Solid::Coming)
    }

    fn views(&self) -> Vec<WorldView> {
        self.table.views()
    }

    fn set_sight(&mut self, m: &Match, player: u8, fog: Option<&wusel_game::fog::Fog>) {
        if let Some(state) = m.s3() {
            self.table.set_sight(state, player, fog.map(among::seen_by_s3));
        }
    }

    fn render_among(&mut self, gpu: &Gpu, target: &wgpu::TextureView, size: (u32, u32), m: &Match, others: &[&dyn Other]) {
        let Some(state) = m.s3() else { return };
        self.table.render_among(gpu, target, size, state, others);
        self.listen();
    }

    fn reset(&mut self, m: &Match) {
        self.seen = m.tick();
        if let Some(state) = m.s3() {
            self.table.reset(state);
        }
    }

    fn pulse(&mut self, pulse: Pulse) {
        let client = self.table.client();
        (client.always, client.numbers, client.live_map) = (pulse.stays(), pulse.lines(), on("live_map"));
    }

    fn mode(&mut self, Mode { paused, speed, reached, ahead, network, alone, chat, watches, tries }: Mode) {
        let told = (speed != 1.0 && ahead.is_none() && !watches).then_some((speed, reached));
        self.table.mode(s3::Mode { paused, speed, network, chat, told, tries });
        (self.paused, self.watches, self.alone) = (paused, watches, alone);
        self.tell_world();
    }

    fn keep_below(&mut self, y: f32) {
        self.table.keep_below(y);
    }

    fn message(&mut self, text: &str) {
        self.table.message(text);
    }

    fn take_back(&mut self, text: &str) {
        self.table.take_back(text);
    }

    fn banner(&mut self, text: Option<&str>) {
        self.table.banner(text);
    }

    fn sign(&mut self, text: Option<(String, bool)>) {
        self.table.sign(text);
    }

    fn tells_speed(&self) -> bool {
        self.table.tells_speed()
    }

    fn blind(&mut self, on: bool) {
        self.table.blind(on);
    }

    fn mute(&mut self, on: bool) {
        self.table.mute(on);
        if let Some(speaker) = &mut self.speaker {
            speaker.mute(on);
        }
    }

    fn hides_pointer(&self) -> bool {
        self.table.hides_pointer()
    }
    fn holds_pointer(&self) -> Option<(f32, f32)> {
        self.table.holds_pointer()
    }

    fn pointers(&self, m: &Match) -> Vec<(Sign, (f32, f32))> {
        m.s3().map_or_else(Vec::new, |state| self.table.pointers(state))
    }

    fn house(&self, m: &Match, seat: usize) -> Option<(String, [f32; 4])> {
        self.table.house(m.s3()?, seat)
    }

    fn panel_end(&self, seat: usize) -> u32 {
        self.table.panel_end(seat)
    }

    fn lay_over(&mut self, seat: usize, at: Option<[f32; 4]>) {
        self.table.lay_over(seat, at);
    }

    fn is_typing(&self) -> bool {
        self.table.is_typing()
    }

    fn entry(&self) -> Option<wusel_input::entry::Field> {
        self.table.entry()
    }

    /// The messages of the people at this screen, by player.
    fn memory(&mut self) -> Vec<(u8, String)> {
        self.table.memory().into_iter().map(|(p, text)| (p + 1, text)).collect()
    }

    fn remember(&mut self, m: &Match, memory: &[(u8, String)]) {
        let memory: Vec<_> = memory.iter().filter_map(|(p, text)| Some((p.checked_sub(1)?, text.clone()))).collect();
        self.seen = m.tick();
        if let Some(state) = m.s3() {
            self.table.remember(state, &memory);
        }
    }
}

/// The original's own colours for the first twenty of the engine, by their number there. Lilac (17) has no like here.
#[rustfmt::skip]
const OWN_COLORS: [Option<u8>; 20] = [
    Some(0), Some(1), Some(3), Some(2), Some(6), Some(4), Some(5), Some(8), Some(14), Some(10),
    Some(15), Some(11), Some(19), Some(16), Some(13), Some(9), Some(18), None, Some(12), Some(7),
];

fn who(m: &Match, player: u8, names: &BTreeMap<u8, String>) -> Who {
    let computer = m.computer(player);
    let name = match (&computer, names.get(&player)) {
        (Some(c), _) => crate::computers::name(c),
        (None, Some(name)) => name.clone(),
        (None, None) => tr!("player-number", n = player.to_string().as_str()),
    };
    Who { name, color: color(m, player), human: computer.is_none(), gone: false, guise: guise(m.guise(player)) }
}

pub(super) fn color(m: &Match, player: u8) -> [u8; 3] {
    rgb(m, m.color(player))
}

/// The colour with this number.
fn rgb(m: &Match, n: u8) -> [u8; 3] {
    let n = usize::from(n);
    let own = OWN_COLORS.get(n).copied().flatten().filter(|_| m.mixed().is_none());
    own.map_or_else(|| player_color(n), wusel_formats_s3::contents::ui::player_color)
}

/// The tribe of Settlers IV whose pictures a player has.
fn guise(chosen: Option<Tribe>) -> Option<Guise> {
    let tribe = chosen.filter(|t| t.game == GameId::S4)?;
    Guise::ALL.get(usize::from(tribe.number)).copied()
}

/// The language of the texts; what the game does not have is English.
fn language() -> Language {
    match crate::tr::language().as_str() {
        "de" => Language::German,
        "fr" => Language::French,
        "es" => Language::Spanish,
        _ => Language::English,
    }
}

/// What the game calls its buildings, for the page with the keys.
pub fn titles(folder: &std::path::Path) -> std::collections::HashMap<String, String> {
    let names = wusel_ui_s3::art::Art::names_of_houses(folder, language());
    let names = names.inspect_err(|e| log::warn!("the names of the buildings of Settlers III: {e}")).unwrap_or_default();
    names.into_iter().map(|(house, name)| (format!("S3_{}", s3::keys::name_of(house)), name)).collect()
}

/// The land is seen in 3D in this match, not only now and then. (Where games are mixed it stays flat.)
fn shows_solid(m: &Match) -> bool {
    wants_solid() && on("view_3d") && m.games() == [GameId::S3] && crate::solid::suits(&[GameId::S3])
}

/// What the active preset says about the picture and the interface. `treaties`:
/// the match lets people make alliances.
fn options(m: &Match, treaties: bool) -> s3::Options {
    let free = on("free_zoom");
    let style = |name| if look(name, GameId::S3) == 1 { Style::SettlersFour } else { Style::SettlersThree };
    let ui = if on("window_comfort") { wusel_ui_s3::Options::plus() } else { wusel_ui_s3::Options::vanilla() };
    s3::Options {
        ui: wusel_ui_s3::Options {
            tips_rest: on("tips_rest"),
            diplomacy: treaties,
            look_switch: may_switch_pictures() || wants_solid(),
            all_settings: may_open_settings(),
            touch_settings: has_touch_buttons(),
            chains: may_open_chains(),
            standing: may_compare(),
            help: may_ask_for_help(),
            report: may_report(),
            client_saves: crate::home::saving::has_page(),
            client_asks: crate::home::saving::asks(),
            escape_opens_menu: crate::options::keys().same,
            reasons: on("workshop_reasons"),
            statistics: may_compare(),
            ranks: on("army_ranks"),
            menu_names: on("menu_names"),
            large_map: on("large_map"),
            pointer_size: crate::cursor::percent_of(GameId::S3) as i32,
            ..ui
        },
        language: language(),
        // in the order of `wusel_view_s3::look::Group::ALL`; marks belong to the interface
        styles: [
            style("look_buildings"),
            style("look_settlers"),
            style("look_goods"),
            style("look_nature"),
            style("look_ground"),
            Style::SettlersThree,
        ],
        panel_size: crate::panel_size::percent(),
        zoom: if free { (0.125, 4.0) } else { (1.0, 1.0) },
        free_zoom: free,
        zoom_to_pointer: on("zoom_to_pointer"),
        smooth: on("smooth_pixels"),
        solid: shows_solid(m),
        days: on("view_3d_days"),
        drag: if on("drag_land") { Drag::Land } else { Drag::View },
        hide_dragging: crate::options::dragging() == crate::options::Dragging::Hidden,
        // (the original does, too, and has a switch for it in its own window)
        edge_scroll: true,
        scroll_speed: crate::settings::now().scroll_speed.clamp(0, 100) as u8,
        more_keys: on("more_keys"),
        order_ring: on("order_ring"),
        order_routes: on("order_routes"),
        sites: match value("site_houses") {
            0 => s3::options::Sites::Dots,
            1 => s3::options::Sites::Both,
            _ => s3::options::Sites::Houses,
        },
        placement_preview: on("placement_preview"),
        numbers: super::numbers(),
        house_signs: super::house_signs(),
        ranges: super::ranges(),
        attack_marks: on("attack_marks"),
        site_colors: super::site_colors(),
        button_hints: on("button_hints"),
        explain_refusals: on("explain_refusals"),
        rumble: on("rumble"),
        pad: if on("pad_strategy") { PadStyle::Strategy } else { PadStyle::Mouse },
        keys: crate::options::keys(),
        ..s3::Options::vanilla()
    }
}

/// As the interface of Settlers III has it.
fn question(a: crate::told::Asked) -> wusel_ui_s3::game::Asked {
    wusel_ui_s3::game::Asked { id: a.id, who: a.who, text: a.text, answers: a.answers, left: a.left }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guises_are_tribes_of_settlers_four() {
        let tribe = |game, number| Some(Tribe { game, number });
        let all = [Guise::Roman, Guise::Viking, Guise::Mayan, Guise::Dark, Guise::Trojan];
        for (number, look) in (0..).zip(all) {
            assert_eq!(guise(tribe(GameId::S4, number)), Some(look));
        }
        assert_eq!(guise(tribe(GameId::S4, 5)), None);
        assert_eq!(guise(tribe(GameId::S3, 0)), None, "that is no guise here");
        assert_eq!(guise(None), None);
    }
}
