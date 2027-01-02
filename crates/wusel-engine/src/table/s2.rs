// SPDX-License-Identifier: GPL-3.0-or-later

//! The Settlers II at this screen, and The Settlers I, which has the same rules underneath: what `wusel-play-s2` shows and asks for, put
//! together with the client's match, settings, savegames and sound. Players
//! count from 1 in a match, from 0 there.

mod lesson;

use super::{Land, Mode, Out, Seat, Table, Volumes, player_at};
use crate::among;
use crate::fingers::{Area, Button};
use crate::gpu::Gpu;
use crate::options::{
    self as choices, has_touch_buttons, look, may_ask_for_help, may_compare, may_open_chains, may_open_settings, may_report, may_switch_pictures, on, value, wants_solid,
};
use crate::pulse::Pulse;
use crate::records;
use crate::session::Hearers;
use crate::signals::{may_sound, of_action};
use crate::savegame::{self, Head};
use anyhow::{Context, Result};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;
use winit::event::{DeviceEvent, DeviceId, WindowEvent};
use wusel_input::action::Action;
use wusel_catalog::MissionTexts;
use wusel_drawings::pointers::Sign;
use wusel_formats::gfx::player_color;
use wusel_match::cheats::Trick;
use wusel_match::{GameId, Match, Order, Why, files, lends};
use wusel_play_s2::eyes::Among;
use wusel_gpu::{Other, WorldView};
use wusel_gpu3d::Drawn;
use wusel_looks::guise::{self as looks, Guise};
use wusel_play_s2::options::{Drag, Language, Military, PadStyle, Places, Style};
use wusel_play_s2::table::{self as play, Beside, Files};
use wusel_play_s2::terrain::Terrain;
use wusel_play_s2::{self as s2, Cheat, Cheats, Solid, Who, letters::Letters};
use wusel_players::marks::Mark;
use wusel_sound::speaker::{Settings as Levels, Speaker};
use wusel_sound::Game;
use wusel_match::ai::Thought;
use wusel_play_s2::names;
use wusel_ui_s2::game::{Save, Sound as Sliders, Thoughts};

pub struct Screen {
    table: play::Table,
    /// Settlers I or II.
    game: GameId,
    /// Only with a window; pictures and tests are silent.
    speaker: Option<Speaker>,
    people: Vec<Seat>,
    /// The tick whose news were shown last.
    seen: u32,
    /// The savegames in the game's own window, and their files.
    files: Vec<PathBuf>,
    /// [`savegame::written`] when they were read.
    written: u32,
    told: crate::worn::Told,
    /// Seconds until the volumes are looked at again: other screens can
    /// change them.
    levels_in: f32,
    /// The same for the lines about the goal and for questions.
    goal_in: f32,
    /// Nobody else plays along ([`Mode::alone`]).
    alone: bool,
    /// In a match with Settlers IV: the version of its land.
    land: Option<u64>,
    /// Nobody plays here.
    watched: bool,
    /// The land is shown without fog, whoever's windows these are.
    open: bool,
    /// It shall be seen in 3D, and the table knows who finds the models.
    solid: bool,
    /// The people here have read that this does not work.
    solid_failed: bool,
    /// Seconds since then in which it was not there yet; whoever waits for longer than one is told.
    solid_waits: f32,
    /// What is learnt here, and whether it goes on now.
    lesson: Option<lesson::Lesson>,
    learns: bool,
}

/// Settlers I or II.
fn game(m: &Match) -> GameId {
    m.games().iter().copied().find(|g| *g == GameId::S1).unwrap_or(GameId::S2)
}

/// Whose sounds and music it is.
fn heard(game: GameId) -> Game {
    if game == GameId::S1 { Game::S1 } else { Game::S2 }
}

/// The table alone.
pub(crate) fn open(
    gpu: &Gpu,
    format: wgpu::TextureFormat,
    m: &Match,
    seats: &[Seat],
    names: &BTreeMap<u8, String>,
) -> Result<play::Table> {
    let _packs = crate::home::sources::use_packs();
    let state = m.s2().context("no match of Settlers II")?;
    // (Settlers I needs nothing of the second game)
    let own = match (files::folder(GameId::S2), game(m)) {
        (None, GameId::S1) => PathBuf::new(),
        (own, _) => own.context("the files of Settlers II are missing")?,
    };
    let options = options(state, game(m));
    // (an incomplete copy has no texts, or not in this language)
    let others = lends::copies_of(GameId::S2).into_iter().filter(|c| *c != own).collect();
    let files = Files { s2: own, more: others, s3: files::folder(GameId::S3), s4: files::folder(GameId::S4), s1: files::folder(GameId::S1) };
    let who = (1..=m.players()).map(|p| who(m, p, names)).collect();
    let landscape = m.scenery().landscape();
    let terrain = match m.scenery().triangles(state.world.size().count()) {
        Some(triangles) => Terrain { landscape, triangles: triangles.to_vec() },
        None => Terrain::guess(state, landscape),
    };
    let among = m.mixed().map(|mixed| Among { lift: among::lift(mixed), seen: None });
    let people = |s: &Seat| s2::Seat { player: s.player.map(|p| p - 1), name: s.name.clone() };
    let at_screen = seats.iter().map(people).collect();
    let mut table = play::Table::new(gpu, format, &files, state, Beside { terrain, who, among }, at_screen, options)?;
    table.input.set_phone(crate::touch::is_phone());
    table.set_finer(super::finer(m, seats.len()));
    Ok(table)
}

/// The options may have changed.
pub(crate) fn refresh(table: &mut play::Table, gpu: &Gpu, state: &wusel_s2::State, game: GameId) {
    table.set_options(gpu, options(state, game));
}

impl Land for play::Table {
    fn sights(&self, m: &Match) -> Vec<[f32; 2]> {
        m.s2().map(|state| self.sights(state)).unwrap_or_default()
    }

    fn look(&mut self, m: &Match, eyes: &[([f32; 2], f32)], dt: f32, part: f32, size: (u32, u32)) {
        if let Some(state) = m.s2() {
            self.show_lands(eyes);
            self.frame(state, [], dt, part, size);
        }
    }

    fn render(&mut self, gpu: &Gpu, target: &wgpu::TextureView, size: (u32, u32), m: &Match) {
        if let Some(state) = m.s2() {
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
        let mut table = open(gpu, format, m, seats, names)?;
        let state = m.s2().context("no match of Settlers II")?;
        let game = game(m);
        if game == GameId::S2 {
            // another edition may have the texts in the player's language
            let mut texts = MissionTexts::new(files::folders(GameId::S2), catalog_language());
            table.mission_texts(state, Box::new(move |id| texts.get(&id.file(), id.number)));
        }
        // (without them most buttons and windows are empty)
        if game == GameId::S2
            && !table.has_texts()
            && let Some(what) = crate::home::gather::incomplete(game)
        {
            table.message(&what);
        }
        let mut screen = Self {
            table,
            game,
            speaker: None,
            people: seats.to_vec(),
            seen: m.tick(),
            files: Vec::new(),
            written: savegame::written(),
            told: Default::default(),
            levels_in: 0.0,
            goal_in: 0.0,
            alone: false,
            land: m.mixed().map(|mixed| mixed.s4.world.ground_version),
            watched: false,
            open: false,
            solid: false,
            solid_failed: false,
            solid_waits: 0.0,
            lesson: None,
            learns: false,
        };
        screen.list_saves();
        screen.tell_solid();
        // (the original leaves it to its handbook)
        let new = seats.iter().any(|s| s.player.is_some_and(|p| state.wants_castle(p - 1)));
        if new && options(state, game).ui.direct_windows {
            screen.table.message(&tr!("first-castle"));
        }
        Ok(screen)
    }

    /// The matches of this game that can be loaded, the newest first.
    fn list_saves(&mut self) {
        let game = self.game;
        let ours = savegame::list_matches().into_iter().filter(|(_, h, _)| h.has(game));
        let shown = |(path, head, date): (PathBuf, Head, String)| {
            let save = Save { name: savegame::display_name(&path), map: head.map, date, time: head.seconds };
            (path, save)
        };
        (self.files, self.table.client().saves) = ours.map(shown).unzip();
    }

    /// Tells the table who finds the models for 3D, each time somebody switches it on: so what did not work is
    /// tried again.
    fn tell_solid(&mut self) {
        let solid = shows_solid(&[self.game]);
        if std::mem::replace(&mut self.solid, solid) != solid {
            (self.solid_failed, self.solid_waits) = (false, 0.0);
            self.table.set_solid(solid.then(|| Arc::new(crate::solid::sources) as s2::Find));
        }
        if solid {
            self.table.set_solid_detail(crate::solid::detail());
            self.table.solid_level().into_iter().for_each(crate::solid::found);
        }
    }

    /// The volumes of the settings, for the speaker and the game's own window.
    fn levels(&mut self) {
        self.levels_in = 1.0;
        let Some(speaker) = &mut self.speaker else { return };
        let now = crate::settings::now().audio(Default::default());
        let levels = Levels {
            master: now.master,
            effects: now.fx,
            music: now.music,
            work: now.work,
            stereo: on("stereo_effects"),
            ..Default::default()
        };
        if let Some(tracks) = records::adjust(speaker, self.game, heard(self.game), records::levels(levels)) {
            self.table.client().tracks = tracks;
        }
        let old = self.table.client().sound;
        let volume = |new: u8, old: u8| if new > 0 { new } else { old.max(10) };
        self.table.client().sound = Sliders {
            effects: now.fx > 0,
            effect_volume: volume(now.fx, old.effect_volume),
            music: now.music > 0,
            music_volume: volume(now.music, old.music_volume),
        };
        self.table.client().track = speaker.piece();
    }

    /// What of the original's cheats is on. (The first game has none.)
    fn tell_cheats(&mut self, gpu: &Gpu, m: &Match) {
        let Some(state) = m.s2() else { return };
        let (cheats, single, has) = (m.cheats(), m.mixed().is_none(), self.game == GameId::S2);
        let of = |p: u8| Cheats {
            allowed: has && cheats.allowed() && !self.watched,
            on: has && cheats.on(p),
            sight: self.open || has && cheats.sees_all(p),
            headquarters: has && cheats.on(p) && single,
        };
        if let Err(e) = self.table.set_cheats(gpu, state, (1..=m.players()).map(of).collect()) {
            log::warn!("the whole map: {e:#}");
        }
    }

    /// `None`: done here.
    fn translate(&mut self, out: s2::Out) -> Option<Out> {
        Some(match out {
            s2::Out::Order { player, command } => Out::Order(player + 1, Order::S2(command)),
            s2::Out::Signal { seat, what: Action::Draw, at } => Out::Draw(seat, Some(at.into())),
            s2::Out::Signal { seat, what, at } => Out::Point(seat, of_action(what)?, at.into()),
            s2::Out::Drawn { seat } => Out::Draw(seat, None),
            s2::Out::Before { seat, act } => Out::Bar(seat, act),
            s2::Out::Cheat { player, cheat } => Out::Order(player + 1, Order::Cheat(match cheat {
                Cheat::Switch(on) => Trick::Switch(on),
                Cheat::Sight(on) => Trick::Sight(on),
                Cheat::Headquarters(at) => Trick::Headquarters { at: [at.x, at.y] },
            })),
            s2::Out::Say { seat, text, team } => {
                // several people at one screen have one line to the others
                let text = match self.people.get(seat).filter(|_| self.people.len() > 1) {
                    Some(who) => format!("{}: {text}", who.name),
                    None => text,
                };
                if team {
                    Out::Tell(player_at(&self.people, seat), Hearers::Allies, text)
                } else {
                    Out::Say(text)
                }
            }
            s2::Out::Answer { player, question, choice } => Out::Order(player + 1, crate::told::answer(question, choice)),
            s2::Out::Lesson(way) => Out::Onward(self.lesson.as_ref()?.way(way)?),
            s2::Out::Pause(on) => Out::Pause(on),
            s2::Out::Speed(speed) => Out::Speed(speed),
            s2::Out::SkipMinute => Out::Skip(60_000.0),
            s2::Out::Save(name) => Out::Save(name),
            s2::Out::Load(name) => {
                let list = &self.table.client().saves;
                Out::Load(self.files.get(list.iter().position(|s| s.name == name)?)?.clone())
            }
            s2::Out::Settings => Out::Settings,
            s2::Out::Standing => Out::Standing,
            s2::Out::Chains { seat, player, house, area, beside } => Out::Chains { seat, player: player + 1, house, area, beside },
            s2::Out::TryThings => Out::TryThings,
            s2::Out::Covered { seat, done } => Out::Covered(seat, done),
            s2::Out::Help(asked) => Out::Help(asked),
            s2::Out::SwitchLook => Out::SwitchLook,
            s2::Out::Display(action) => Out::Display(action),
            s2::Out::RelationColours => Out::RelationColours,
            s2::Out::Fullscreen => Out::Fullscreen,
            s2::Out::Screenshot => Out::Screenshot,
            s2::Out::Report { player, area } => Out::Report { player: player.map(|p| p + 1), area },
            s2::Out::Leave => Out::Leave,
            s2::Out::Saves { load } => Out::Saves { load },
            s2::Out::AskToLeave => Out::AskToLeave,
            s2::Out::Pointer { x, y } => Out::Pointer { x, y },
            s2::Out::SoundSettings(s) => {
                self.levels_in = 0.0;
                Out::Volumes(Volumes {
                    effects: if s.effects { s.effect_volume.max(1) } else { 0 },
                    music: if s.music { s.music_volume.max(1) } else { 0 },
                })
            }
            s2::Out::Track(piece) => {
                if let Some(speaker) = &mut self.speaker {
                    match piece {
                        Some(n) => speaker.play_piece(heard(self.game), n),
                        None => speaker.stop_music(500),
                    }
                }
                return None;
            }
            s2::Out::Sound(h) => {
                if let Some(speaker) = &mut self.speaker {
                    let (number, pan) = (h.sound as u16, (h.pan + 1.0) / 2.0);
                    match self.game {
                        GameId::S1 => speaker.sound_of_first(number, h.volume, pan),
                        _ => speaker.sound(Game::S2, number, h.volume, pan),
                    }
                }
                return None;
            }
            s2::Out::Seat { seat, event } => {
                log::info!("seat {}: {event:?}", seat + 1);
                return None;
            }
        })
    }
}

impl Table for Screen {
    fn devices(&mut self) -> Option<&mut wusel_input::devices::Devices> {
        Some(&mut self.table.input.devices)
    }

    fn cheat_key(&mut self, key: wusel_input::key::Key, ch: Option<char>) -> bool {
        self.table.cheat_key(key, ch)
    }

    fn spot(&self, seat: usize, at: (u16, u16)) -> Option<[f32; 2]> {
        self.table.spot(seat, at)
    }

    fn node_at(&self, m: &Match, seat: usize, x: f32, y: f32) -> Option<(u16, u16)> {
        self.table.node_at(m.s2()?, seat, x, y)
    }

    fn pointer(&self, seat: usize) -> Option<(f32, f32)> {
        self.table.pointer(seat)
    }

    fn touched(&self, seat: usize) -> bool {
        self.table.touched(seat)
    }

    fn margin(&self, seat: usize) -> [u32; 2] {
        self.table.margin(seat)
    }

    fn least_finger(&self, seat: usize) -> f32 {
        self.table.least_finger(seat)
    }

    fn set_fingers(&mut self, seat: usize, all: Vec<Button>) {
        self.table.set_fingers(seat, all);
    }

    fn writes(&self, seat: usize) -> Option<bool> {
        Some(self.table.writes(seat))
    }

    fn write(&mut self, seat: usize) {
        self.table.write(seat);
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
        let game = heard(self.game);
        if let Some(folder) = files::folder(self.game) {
            speaker.open(game, &folder);
            speaker.load(game);
            // (another copy may have the CD)
            self.table.client().tracks = records::give(&mut speaker, self.game, game, &folder);
        }
        self.speaker = Some(speaker);
        self.levels();
        if let Some(speaker) = self.speaker.as_mut().filter(|_| music) {
            speaker.music(game, None);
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

    fn watch(&mut self, gpu: &Gpu, m: &Match, players: &[Option<u8>], open: bool) {
        self.open = open;
        self.tell_cheats(gpu, m);
        let Some(state) = m.s2() else { return };
        for (one, player) in self.people.iter_mut().zip(players) {
            one.player = *player;
        }
        let seat = |s: &Seat| s2::Seat { player: s.player.map(|p| p - 1), name: s.name.clone() };
        if let Err(e) = self.table.set_seats(gpu, state, self.people.iter().map(seat).collect()) {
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
        let Some(state) = m.s2() else { return Vec::new() };
        if savegame::written() != self.written {
            self.written = savegame::written();
            self.list_saves();
        }
        if let Some(mixed) = m.mixed()
            && self.land != Some(mixed.s4.world.ground_version)
        {
            self.land = Some(mixed.s4.world.ground_version);
            self.table.set_among(state, Among { lift: among::lift(mixed), seen: None });
        }
        // (whoever looks at another player gave none of these orders)
        for r in m.refused(self.seen).filter(|_| !self.open) {
            if let (Order::S2(command), Why::S2(why)) = (&r.order, r.why) {
                self.table.refused(r.player - 1, command, why);
            }
        }
        self.goal_in -= dt;
        if (m.race().is_some() || m.scripts().is_some()) && self.goal_in <= 0.0 {
            self.goal_in = 0.5;
            let names = (1..).zip(self.table.shared().who.iter().map(|w| w.name.clone())).collect();
            let all = std::iter::once(None).chain((1..=m.players()).map(Some));
            let alone = self.alone;
            let client = self.table.client();
            client.goal = all.clone().map(|p| crate::goal::lines(m, p, &names, alone)).collect();
            // (only who plays can answer, not who watches or looks at somebody else)
            client.asked = if self.watched { Vec::new() } else { all.map(|p| crate::told::asked(m, p, &names)).map(|a| a.map(question)).collect() };
        }
        if matches!(self.table.solid(), Solid::Failed(_)) && !std::mem::replace(&mut self.solid_failed, true) {
            self.table.message(&tr!("look-3d-failed"));
        }
        if self.table.solid() == Solid::Coming {
            self.solid_waits += dt;
        }
        let learnt = self.learns && self.lesson.as_mut().is_some_and(|l| l.follow(&mut self.table, state, dt));
        self.table.client().compares = m.tells_all_numbers(self.alone);
        let wanted = self.table.frame(state, m.s2_news(self.seen), dt, part, size);
        self.seen = m.tick();
        let mut out: Vec<Out> = wanted.into_iter().filter_map(|o| self.translate(o)).collect();
        if learnt {
            out.insert(0, Out::Learnt);
        }
        self.levels_in -= dt;
        if self.levels_in <= 0.0 {
            self.levels();
        }
        if let Some(speaker) = &mut self.speaker {
            speaker.update(&[], &[]);
        }
        out
    }

    fn render(&mut self, gpu: &Gpu, target: &wgpu::TextureView, size: (u32, u32), m: &Match) {
        self.tell_cheats(gpu, m);
        if let Some(colors) = self.told.again(m, self.table.viewers(), rgb) {
            self.table.wear(|p| colors(p.map(|p| p + 1)));
        }
        if let Some(state) = m.s2() {
            self.table.render(gpu, target, size, state);
        }
    }

    fn refresh(&mut self, gpu: &Gpu, m: &Match) {
        // (tests have the original keys)
        if self.speaker.is_some() {
            self.table.set_controls(crate::home::controls::read());
        }
        self.levels_in = 0.0;
        if let Some(state) = m.s2() {
            refresh(&mut self.table, gpu, state, game(m));
            self.table.set_finer(super::finer(m, self.people.len()));
        }
        self.tell_solid();
    }

    fn finish(&mut self, gpu: &Gpu, m: &Match) {
        self.table.finish_looks(gpu);
        if let Some(state) = m.s2() {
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
        if let (Some(mixed), Some(state)) = (m.mixed(), m.s2()) {
            self.table.set_sight(state, player, fog.map(|f| among::seen_by_s2(mixed, f)));
        }
    }

    fn render_among(&mut self, gpu: &Gpu, target: &wgpu::TextureView, size: (u32, u32), m: &Match, others: &[&dyn Other]) {
        self.tell_cheats(gpu, m);
        if let Some(state) = m.s2() {
            self.table.render_among(gpu, target, size, state, others);
        }
    }

    fn lesson(&mut self, mission: Option<&(String, String)>) {
        self.learns = mission.is_some();
        let Some((campaign, mission)) = mission else {
            self.table.client().lesson = None;
            return;
        };
        if self.lesson.is_none() {
            self.lesson = lesson::Lesson::new(campaign, mission);
        }
    }

    fn reset(&mut self, m: &Match) {
        self.seen = m.tick();
        // (it finds out by itself how far this one is)
        self.lesson = None;
        if let Some(state) = m.s2() {
            self.table.reset(state);
        }
    }

    fn tells_speed(&self) -> bool {
        self.table.tells_speed()
    }

    fn pulse(&mut self, pulse: Pulse) {
        let client = self.table.client();
        (client.always, client.numbers, client.live_map) = (pulse.stays(), pulse.lines(), on("live_map"));
    }

    fn mode(&mut self, Mode { paused, speed, network, alone, chat, watches, tries, .. }: Mode) {
        (self.watched, self.alone) = (watches, alone);
        self.table.mode(s2::Mode { paused, speed, network, chat, tries });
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

    fn pointers(&self, _m: &Match) -> Vec<(Sign, (f32, f32))> {
        self.table.pointers()
    }

    fn house(&self, m: &Match, seat: usize) -> Option<(String, [f32; 4])> {
        self.table.house(m.s2()?, seat)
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

    fn save_name(&mut self, name: String) {
        self.table.client().save_name = name;
    }

    /// The letters of the people at this screen, by player.
    fn memory(&mut self) -> Vec<(u8, String)> {
        let mut players: Vec<u8> = self.people.iter().filter_map(|s| s.player).collect();
        players.sort();
        players.dedup();
        players.into_iter().filter_map(|p| Some((p, self.table.letters(p - 1)?.to_text()))).collect()
    }

    fn thoughts(&mut self, all: &[(u8, Vec<Thought>)]) {
        let shared = self.table.shared();
        let name = |b| names::building(b).map_or("", |b| shared.look.texts.building(b)).to_owned();
        let number = |n: u32| n.to_string();
        let line = |thought: &Thought| match *thought {
            Thought::Jobs(n) => tr!("thought-jobs", n = number(n).as_str()),
            Thought::Next(b, at) => {
                let (x, y) = (number(at.x.into()), number(at.y.into()));
                tr!("thought-next", building = name(b).as_str(), x = x.as_str(), y = y.as_str())
            }
            Thought::Wants(b, has, wants) => {
                let (has, wants) = (number(has), number(wants));
                tr!("thought-wants", building = name(b).as_str(), has = has.as_str(), wants = wants.as_str())
            }
            Thought::NoPlace(b) => tr!("thought-no-place", building = name(b).as_str()),
            Thought::NeedsLand => tr!("thought-land"),
        };
        let of = |(player, lines): &(u8, Vec<Thought>)| Thoughts {
            name: shared.who.get(usize::from(*player) - 1).map(|w| w.name.clone()).unwrap_or_default(),
            lines: lines.iter().map(line).collect(),
        };
        let all = all.iter().map(of).collect();
        self.table.client().thoughts = all;
    }

    fn remember(&mut self, m: &Match, memory: &[(u8, String)]) {
        for (player, text) in memory {
            if let Some(letters) = player.checked_sub(1).and_then(|p| self.table.letters(p)) {
                letters.restore(Letters::from_text(text));
            }
        }
        self.reset(m);
    }
}

/// The original's own colours for some of the engine's: those have shades of their own.
const OWN_COLORS: [(usize, [u8; 3]); 8] = [
    (0, [215, 0, 0]),
    (1, [0, 123, 219]),
    (2, [67, 195, 115]),
    (3, [203, 203, 0]),
    (4, [155, 119, 191]),
    (5, [223, 147, 39]),
    (7, [183, 175, 163]),
    (11, [79, 79, 79]),
];

/// As the interface of Settlers II has it.
fn question(a: crate::told::Asked) -> wusel_ui_s2::game::Asked {
    wusel_ui_s2::game::Asked { id: a.id, who: a.who, text: a.text, answers: a.answers, left: a.left }
}

fn who(m: &Match, player: u8, names: &BTreeMap<u8, String>) -> Who {
    let computer = m.computer(player);
    let name = match (&computer, names.get(&player)) {
        (Some(c), _) => crate::computers::name(c),
        (None, Some(name)) => name.clone(),
        (None, None) => tr!("player-number", n = player.to_string().as_str()),
    };
    Who { name, color: color(m, player), ping: None }
}

pub(super) fn color(m: &Match, player: u8) -> [u8; 3] {
    rgb(m, m.color(player))
}

/// The colour with this number.
fn rgb(m: &Match, n: u8) -> [u8; 3] {
    let n = usize::from(n);
    let own = OWN_COLORS.iter().find(|c| c.0 == n && m.mixed().is_none() && game(m) == GameId::S2);
    own.map_or_else(|| player_color(n), |c| c.1)
}

/// Settlers II knows three languages.
fn language() -> Language {
    match crate::tr::language().as_str() {
        "de" => Language::German,
        "fr" => Language::French,
        _ => Language::English,
    }
}

fn catalog_language() -> wusel_catalog::Language {
    use wusel_catalog::Language as L;
    match crate::tr::language().as_str() {
        "de" => L::German,
        "fr" => L::French,
        "es" => L::Spanish,
        "ru" => L::Russian,
        "zh-Hans" => L::Chinese,
        "pl" => L::Polish,
        _ => L::English,
    }
}

/// Who shows a people, by the value of its option.
pub(crate) fn guise(key: &str) -> Option<Guise> {
    let (game, number) = choices::find(key)?.people(value(key))?;
    let game = match game {
        choices::Game::S4 => looks::Game::Four,
        choices::Game::S3 => looks::Game::Three,
        _ => looks::Game::Two,
    };
    Guise::all().filter(|g| g.game() == game).nth(number.into())
}

/// Whose pictures each group of things has in this game, in the order of `wusel_view_s2::look::Group::ALL`;
/// marks belong to the interface.
pub(crate) fn styles(game: GameId) -> [Style; 6] {
    let style = |name| match look(name, game) {
        1 => Style::SettlersFour,
        2 => Style::SettlersThree,
        3 => Style::SettlersTwo,
        _ => Style::Original,
    };
    [
        style("look_buildings"),
        style("look_settlers"),
        style("look_goods"),
        style("look_nature"),
        style("look_ground"),
        Style::Original,
    ]
}

/// The land is seen in 3D in a match with these games, not only now and then.
pub(super) fn shows_solid(games: &[GameId]) -> bool {
    wants_solid() && on("view_3d") && crate::solid::suits(games)
}

/// What the active preset says about the picture and the interface.
fn options(state: &wusel_s2::State, game: GameId) -> s2::Options {
    let comfort = on("window_comfort");
    let rules = &state.settings.options;
    let ui = if comfort { wusel_ui_s2::Options::plus() } else { wusel_ui_s2::Options::vanilla() };
    s2::Options {
        // what the rules allow has its buttons
        ui: wusel_ui_s2::Options {
            tips_rest: on("tips_rest"),
            order_tools: rules.tool_ordering,
            harbor_soldiers: rules.sea_attack != wusel_s2::settings::SeaAttack::Off,
            diplomacy: !state.settings.locked_teams,
            soldier_health: on("soldier_health"),
            ranges: on("building_ranges"),
            thoughts: on("computer_thoughts"),
            look_switch: may_switch_pictures() || wants_solid(),
            settings: may_open_settings(),
            touch_settings: has_touch_buttons(),
            chains: may_open_chains(),
            standing: may_compare(),
            help: may_ask_for_help(),
            report: may_report(),
            client_saves: crate::home::saving::has_page(),
            client_asks: crate::home::saving::asks(),
            pointer_size: crate::cursor::percent_of(GameId::S2) as i32,
            ..ui
        },
        language: language(),
        styles: styles(game),
        // in the order of the nations' numbers
        guises: ["look_romans", "look_vikings", "look_japanese", "look_nubians"].map(guise),
        first: guise("look_first"),
        national_catapults: on("national_catapults"),
        smooth: on("smooth_pixels"),
        solid: shows_solid(&[game]),
        days: on("view_3d_days"),
        soft_fog: on("soft_fog"),
        panel_size: crate::panel_size::percent(),
        zoom: if on("free_zoom") { (0.25, 4.0) } else { (1.0, 2.0) },
        free_zoom: on("free_zoom"),
        zoom_to_pointer: on("zoom_to_pointer"),
        drag: if on("drag_land") { Drag::Land } else { Drag::View },
        hide_dragging: crate::options::dragging() == crate::options::Dragging::Hidden,
        edge_scroll: on("edge_scroll"),
        scroll_speed: 300.0 + crate::settings::now().scroll_speed as f32 * 12.0,
        quick_orders: on("quick_orders"),
        road_preview: on("road_preview"),
        places: match value("building_places") {
            0 => Places::Off,
            1 => Places::Touch,
            _ => Places::Always,
        },
        military_aid: match value("military_aid") {
            0 => Military::Off,
            1 => Military::Building,
            _ => Military::Attack,
        },
        numbers: super::numbers(),
        button_hints: on("button_hints"),
        explain_refusals: on("explain_refusals"),
        rumble: on("rumble"),
        pad: if on("pad_strategy") { PadStyle::Strategy } else { PadStyle::Mouse },
        keys: crate::options::keys(),
        key_help: crate::home::controls::help_of_s2(),
        ..s2::Options::vanilla()
    }
}
