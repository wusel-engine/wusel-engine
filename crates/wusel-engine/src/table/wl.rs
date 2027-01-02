// SPDX-License-Identifier: GPL-3.0-or-later

//! Widelands at this screen: what `wusel-play-wl` shows and asks for, put
//! together with the client's match, settings and savegames.

use super::s2::shows_solid;
use super::{Land, Mode, Out, Seat, Table, player_at};
use crate::fingers::Button;
use crate::gpu::Gpu;
use crate::home::into_3d;
use crate::options::{
    has_touch_buttons, may_ask_for_help, may_compare, may_open_chains, may_open_settings, may_report, may_switch_pictures, on, value, wants_solid,
};
use crate::pulse::Pulse;
use crate::savegame;
use crate::session::Hearers;
use crate::signals::{may_sound, of_action};
use anyhow::{Context, Result, anyhow};
use std::collections::BTreeMap;
use std::sync::Arc;
use winit::event::{DeviceEvent, DeviceId, WindowEvent};
use wusel_input::action::Action;
use wusel_drawings::pointers::Sign;
use wusel_formats::gfx::player_color;
use wusel_gpu::WorldView;
use wusel_gpu3d::Drawn;
use wusel_looks::guise::Guise;
use wusel_match::{GameId, Match, Order, files};
use wusel_play_wl::options::{Drag, Folders, PadStyle, Places};
use wusel_play_wl::table as play;
use wusel_play_wl::{self as wl, Beside, MapLook, Solid, Who};
use wusel_players::marks::Mark;
use wusel_sound::speaker::Settings as Levels;
use wusel_sound::wl::{Speaker, Wanted, pieces};

pub struct Screen {
    table: play::Table,
    people: Vec<Seat>,
    /// The tick whose news were shown last.
    seen: u32,
    told: crate::worn::Told,
    /// Somebody looks at another player ([`Table::watch`]).
    open: bool,
    /// Only when there is a window.
    speaker: Option<Speaker>,
    /// Seconds until the volumes of the settings are looked at again.
    levels_in: f32,
    /// The same for the lines about the goal and for questions.
    goal_in: f32,
    /// Nobody else plays along ([`Mode::alone`]).
    alone: bool,
    /// The script has asked to leave.
    left: bool,
    /// On a map of Settlers II, which can be seen in 3D.
    may_solid: bool,
    /// It shall be, and the table knows who finds the models.
    solid: bool,
    /// The people here have read that this does not work.
    solid_failed: bool,
    /// Seconds since then in which it was not there yet; whoever waits for longer than one is told.
    solid_waits: f32,
}

/// The table alone. `windows`: somebody sits there, and not only the land is wanted.
pub(crate) fn open(
    gpu: &Gpu,
    format: wgpu::TextureFormat,
    m: &Match,
    seats: &[Seat],
    names: &BTreeMap<u8, String>,
    windows: bool,
) -> Result<play::Table> {
    let state = m.wl().context("no match of Widelands")?;
    let own = files::widelands_with(m.scenario()).map_err(|e| anyhow!(e))?;
    let who = (1..=m.players()).map(|p| who(m, p, names)).collect();
    let others = Folders { two: files::folder(GameId::S2), three: files::folder(GameId::S3), four: files::folder(GameId::S4) };
    let beside = Beside { files: own.files.clone(), texts: own.texts.clone(), folder: m.scenario().into(), who, others, map: map_look(m, state.ground.size.count()) };
    let people = seats.iter().map(|s| wl::Seat { player: s.player, name: s.name.clone() }).collect();
    let mut options = options(into_3d::is_second(m));
    options.second_windows.take_if(|_| !windows);
    let mut table = play::Table::new(gpu, format, state, beside, people, options)?;
    table.input.set_phone(crate::touch::is_phone());
    table.set_finer(super::finer(m, seats.len()));
    Ok(table)
}

/// On a map of Settlers II: what it looks like with that game's pictures.
fn map_look(m: &Match, nodes: usize) -> Option<MapLook> {
    let scenery = m.scenery();
    let triangles = scenery.triangles(nodes)?.to_vec();
    Some(MapLook { landscape: scenery.landscape(), triangles, objects: scenery.objects().collect() })
}

impl Land for play::Table {
    fn sights(&self, m: &Match) -> Vec<[f32; 2]> {
        m.wl().map(|state| self.sights(state)).unwrap_or_default()
    }

    fn look(&mut self, m: &Match, eyes: &[([f32; 2], f32)], dt: f32, part: f32, size: (u32, u32)) {
        if let Some(state) = m.wl() {
            self.show_lands(eyes);
            self.frame(state, [], dt, part, size);
        }
    }

    fn render(&mut self, gpu: &Gpu, target: &wgpu::TextureView, size: (u32, u32), m: &Match) {
        if let Some(state) = m.wl() {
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
        let table = open(gpu, format, m, seats, names, true)?;
        let mut screen = Self {
            table,
            people: seats.to_vec(),
            seen: m.tick(),
            told: Default::default(),
            open: false,
            speaker: None,
            levels_in: 0.0,
            goal_in: 0.0,
            alone: false,
            left: false,
            may_solid: into_3d::is_second(m),
            solid: false,
            solid_failed: false,
            solid_waits: 0.0,
        };
        screen.tell_solid();
        Ok(screen)
    }

    /// Who finds the models for the land in 3D, as long as the player wants it.
    fn tell_solid(&mut self) {
        let solid = self.may_solid && shows_solid(&[GameId::S2]);
        if std::mem::replace(&mut self.solid, solid) != solid {
            (self.solid_failed, self.solid_waits) = (false, 0.0);
            self.table.set_solid(solid.then(|| Arc::new(crate::solid::sources) as wl::Find));
        }
        if solid {
            self.table.set_solid_detail(crate::solid::detail());
            self.table.solid_level().into_iter().for_each(crate::solid::found);
        }
    }

    /// The volumes of the settings, for the speaker.
    fn levels(&mut self) {
        self.levels_in = 1.0;
        let Some(speaker) = &mut self.speaker else { return };
        let now = crate::settings::now().audio(Default::default());
        let levels = Levels { master: now.master, effects: now.fx, music: now.music, work: now.work, ..Default::default() };
        if speaker.settings() != levels {
            speaker.set_settings(levels);
        }
    }

    /// `None`: done here.
    fn translate(&mut self, out: wl::Out) -> Option<Out> {
        Some(match out {
            wl::Out::Order { player, order } => Out::Order(player, Order::Wl(order)),
            wl::Out::Signal { seat, what: Action::Draw, at } => Out::Draw(seat, Some(at.into())),
            wl::Out::Answer { player, question, choice } => Out::Order(player, crate::told::answer(question, choice)),
            wl::Out::Signal { seat, what, at } => Out::Point(seat, of_action(what)?, at.into()),
            wl::Out::Drawn { seat } => Out::Draw(seat, None),
            wl::Out::Before { seat, act } => Out::Bar(seat, act),
            wl::Out::Say { seat, text, team } => {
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
            wl::Out::Pause(on) => Out::Pause(on),
            wl::Out::Speed(speed) => Out::Speed(speed),
            wl::Out::SkipMinute => Out::Skip(60_000.0),
            wl::Out::Save => Out::Save(String::new()),
            wl::Out::Load | wl::Out::LoadNow => {
                let newest = savegame::list_matches().into_iter().find(|(_, head, _)| head.has(GameId::Wl));
                let Some((path, ..)) = newest else {
                    self.table.message(&tr!("no-saves"));
                    return None;
                };
                if out == wl::Out::LoadNow { Out::Load(path) } else { Out::QuickLoad(path) }
            }
            wl::Out::Settings => Out::Settings,
            wl::Out::Standing => Out::Standing,
            wl::Out::Chains { seat, player, house, area, beside } => Out::Chains { seat, player, house, area, beside },
            wl::Out::TryThings => Out::TryThings,
            wl::Out::Covered { seat, done } => Out::Covered(seat, done),
            wl::Out::Help(asked) => Out::Help(asked),
            wl::Out::SwitchLook => Out::SwitchLook,
            wl::Out::Display(action) => Out::Display(action),
            wl::Out::RelationColours => Out::RelationColours,
            wl::Out::Fullscreen => Out::Fullscreen,
            wl::Out::Screenshot => Out::Screenshot,
            wl::Out::Report { player, area } => Out::Report { player, area },
            wl::Out::Leave => Out::Leave,
            wl::Out::Saves { load } => Out::Saves { load },
            wl::Out::AskToLeave => Out::AskToLeave,
            wl::Out::Keep { name, text } => {
                if let Err(e) = keep(name, text) {
                    log::warn!("for later scenarios: {e:#}");
                }
                return None;
            }
            wl::Out::Pointer { x, y } => Out::Pointer { x, y },
            wl::Out::Sound(h) => {
                if let Some(speaker) = &mut self.speaker {
                    speaker.play(Wanted {
                        name: &h.sound,
                        priority: h.priority,
                        several: h.several,
                        interface: h.interface,
                        gain: h.volume,
                        pan: (h.pan + 1.0) / 2.0,
                    });
                }
                return None;
            }
            wl::Out::Seat { seat, event } => {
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

    fn patient(&mut self) {
        self.table.patient(true);
    }

    fn spot(&self, seat: usize, at: (u16, u16)) -> Option<[f32; 2]> {
        self.table.spot(seat, at)
    }

    fn views(&self) -> Vec<WorldView> {
        self.table.views()
    }

    fn node_at(&self, _m: &Match, seat: usize, x: f32, y: f32) -> Option<(u16, u16)> {
        self.table.node_at(seat, x, y)
    }

    fn pointer(&self, seat: usize) -> Option<(f32, f32)> {
        self.table.pointer(seat)
    }

    fn touched(&self, seat: usize) -> bool {
        self.table.touched(seat)
    }

    fn least_finger(&self, seat: usize) -> f32 {
        self.table.least_finger(seat)
    }

    fn set_finger(&mut self, seat: usize, side: f32) {
        self.table.set_finger(seat, side);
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
        if let Ok(own) = files::widelands() {
            let files = own.files.clone();
            let read = move |name: &str| {
                let all = ["", "_?", "_??"].map(|n| files.numbered(&format!("{name}{n}.ogg")));
                let some = all.into_iter().find(|f| !f.is_empty()).unwrap_or_default();
                some.iter().filter_map(|f| files.read(f).ok()).collect()
            };
            let mut speaker = Speaker::new(Levels::default(), Box::new(read));
            speaker.load("sound/click");
            if let Some(folder) = files::folder(GameId::Wl).filter(|_| music) {
                speaker.music(pieces(&folder));
            }
            self.speaker = Some(speaker);
            self.levels();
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
        self.table.open_land(open);
        let Some(state) = m.wl() else { return };
        for (one, player) in self.people.iter_mut().zip(players) {
            one.player = *player;
        }
        let seat = |s: &Seat| wl::Seat { player: s.player, name: s.name.clone() };
        self.table.set_seats(state, self.people.iter().map(seat).collect());
    }

    fn has_sign(&self) -> bool {
        false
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
        let Some(state) = m.wl() else { return Vec::new() };
        // (whoever looks at another player gave none of these orders)
        for r in m.refused(self.seen).filter(|_| !self.open) {
            self.table.refused(r.player, &tr!("order-refused"));
        }
        self.table.client().diary = m.diary().clone();
        self.goal_in -= dt;
        if (m.race().is_some() || m.scripts().is_some()) && self.goal_in <= 0.0 {
            self.goal_in = 0.5;
            let names = (1..).zip(self.table.who().iter().map(|w| w.name.clone())).collect();
            let all = std::iter::once(None).chain((1..=m.players()).map(Some));
            let alone = self.alone;
            let client = self.table.client();
            client.goal = all.clone().map(|p| crate::goal::lines(m, p, &names, alone)).collect();
            // (only who plays can answer, not who looks at somebody else)
            client.asked = if self.open { Vec::new() } else { all.map(|p| crate::told::asked(m, p, &names)).map(|a| a.map(question)).collect() };
        }
        if matches!(self.table.solid(), Solid::Failed(_)) && !std::mem::replace(&mut self.solid_failed, true) {
            self.table.message(&tr!("look-3d-failed"));
        }
        if self.table.solid() == Solid::Coming {
            self.solid_waits += dt;
        }
        self.levels_in -= dt;
        if self.levels_in <= 0.0 {
            self.levels();
        }
        if let Some(speaker) = &mut self.speaker {
            speaker.update();
        }
        let mut wanted = self.table.frame(state, m.wl_news(self.seen), dt, part, size);
        self.seen = m.tick();
        // the script of a scenario can end the match
        if state.script.as_ref().is_some_and(|s| s.left) && !std::mem::replace(&mut self.left, true) {
            wanted.push(wl::Out::Leave);
        }
        wanted.into_iter().filter_map(|o| self.translate(o)).collect()
    }

    fn render(&mut self, gpu: &Gpu, target: &wgpu::TextureView, size: (u32, u32), m: &Match) {
        if let Some(colors) = self.told.again(m, self.table.viewers(), |_, n| player_color(n.into())) {
            self.table.wear(colors);
        }
        if let Some(state) = m.wl() {
            self.table.render(gpu, target, size, state);
        }
    }

    fn refresh(&mut self, gpu: &Gpu, m: &Match) {
        if let Some(state) = m.wl() {
            self.table.set_options(gpu, state, options(self.may_solid));
            self.table.set_finer(super::finer(m, self.people.len()));
        }
        // (this binds the keys anew as well; tests have the original ones)
        let changes = if self.speaker.is_some() { crate::home::controls::read() } else { Default::default() };
        self.table.set_controls(changes);
        self.levels_in = 0.0;
        self.tell_solid();
    }

    fn finish(&mut self, gpu: &Gpu, m: &Match) {
        if let Some(state) = m.wl() {
            self.table.finish_looks(gpu, state);
            self.table.finish_solid(gpu, state);
        }
    }

    fn solid_drawn(&self) -> Option<Drawn> {
        self.table.solid_drawn()
    }

    fn waits_for(&self) -> Option<String> {
        (self.table.solid() == Solid::Coming && self.solid_waits > 1.0).then(|| tr!("look-3d-coming"))
    }

    fn is_loading(&self) -> bool {
        self.table.is_loading()
    }

    fn size_at(&self, percent: u32) -> u32 {
        self.table.size_at(percent)
    }

    fn looks(&self) -> (u32, bool) {
        (0, self.table.is_changing_looks() || self.table.solid() == Solid::Coming)
    }

    fn reset(&mut self, m: &Match) {
        self.seen = m.tick();
        if let Some(state) = m.wl() {
            self.table.reset(state);
        }
    }

    fn pulse(&mut self, pulse: Pulse) {
        // (time and speed are there anyway, as in the original)
        self.table.client().numbers = Pulse { time: None, speed: None, ..pulse }.lines();
    }

    fn mode(&mut self, Mode { paused, speed, reached, ahead, network, alone, chat, watches, tries }: Mode) {
        self.alone = alone;
        self.table.mode(wl::Mode { paused, speed, reached, ahead, network, chat, watches, tries });
    }

    fn keep_below(&mut self, y: f32) {
        self.table.keep_below(y);
    }

    fn message(&mut self, text: &str) {
        self.table.message(text);
    }

    fn ask_to_load(&mut self, words: [String; 3], kept: bool) -> bool {
        self.table.ask_to_load(words, kept)
    }

    fn take_back(&mut self, text: &str) {
        self.table.take_back(text);
    }

    fn banner(&mut self, text: Option<&str>) {
        self.table.banner(text);
    }

    fn blind(&mut self, on: bool) {
        self.table.blind(on);
    }

    fn mute(&mut self, on: bool) {
        if let Some(speaker) = &mut self.speaker {
            speaker.mute(on);
        }
        self.table.mute(on);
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
        self.table.house(m.wl()?, seat)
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

    /// Which messages the people at this screen have read, by player.
    fn memory(&mut self) -> Vec<(u8, String)> {
        let mut players: Vec<u8> = self.people.iter().filter_map(|s| s.player).collect();
        players.sort();
        players.dedup();
        players.into_iter().filter_map(|p| Some((p, self.table.memory(p)?))).collect()
    }

    fn remember(&mut self, m: &Match, memory: &[(u8, String)]) {
        self.reset(m);
        for (player, text) in memory {
            self.table.remember(*player, text);
        }
    }
}

/// As the interface of Widelands has it.
fn question(a: crate::told::Asked) -> wl::Asked {
    wl::Asked { id: a.id, who: a.who, text: a.text, answers: a.answers, left: a.left }
}

fn who(m: &Match, player: u8, names: &BTreeMap<u8, String>) -> Who {
    let computer = m.computer(player);
    let own = m.wl().and_then(|s| s.players.get(usize::from(player))).map_or("", |p| &p.name);
    let name = match (&computer, names.get(&player)) {
        // (in a story everybody has a name)
        (Some(_), _) | (_, None) if !own.is_empty() => own.into(),
        (Some(c), _) => crate::computers::name(c),
        (None, Some(name)) => name.clone(),
        (None, None) => tr!("player-number", n = player.to_string().as_str()),
    };
    let color = player_color(m.color(player).into());
    Who { name, color, computer: computer.is_some() }
}

/// What Widelands' scenarios leave for later ones.
pub(crate) const KEPT: &str = "widelands-scenarios.json";

/// To be told to the rules before a scenario begins, see [`files::keep`].
pub(crate) fn kept() -> BTreeMap<String, String> {
    let path = crate::platform::get().save_dir().join(KEPT);
    let Ok(text) = std::fs::read_to_string(&path) else { return BTreeMap::new() };
    serde_json::from_str(&text).inspect_err(|e| log::warn!("{}: {e}", path.display())).unwrap_or_default()
}

fn keep(name: String, text: String) -> Result<()> {
    let mut all = kept();
    all.insert(name, text);
    let path = crate::platform::get().save_dir().join(KEPT);
    Ok(wusel_files::replace(&path, serde_json::to_string_pretty(&all)?.as_bytes())?)
}

/// Whose pictures a tribe has, by its name in the data.
fn guises() -> Vec<(String, Guise)> {
    let tribes = ["barbarians", "empire", "atlanteans", "frisians", "amazons"];
    tribes.into_iter().filter_map(|t| Some((t.into(), super::s2::guise(&format!("look_{t}"))?))).collect()
}

/// The windows of Settlers II, for whoever has it. `solid`: the land can be seen in 3D.
fn second_windows(solid: bool) -> wl::second::Windows {
    let ui = if on("window_comfort") { wusel_ui_s2::Options::plus() } else { wusel_ui_s2::Options::vanilla() };
    wl::second::Windows {
        language: crate::tr::language(),
        ui: wusel_ui_s2::Options {
            tips_rest: on("tips_rest"),
            diplomacy: true,
            soldier_health: on("soldier_health"),
            ranges: on("building_ranges"),
            look_switch: may_switch_pictures() || solid,
            settings: may_open_settings(),
            touch_settings: has_touch_buttons(),
            chains: may_open_chains(),
            standing: may_compare(),
            help: may_ask_for_help(),
            report: may_report(),
            // (the lists in their own windows know only savegames of Settlers II)
            client_saves: true,
            client_asks: crate::home::saving::asks(),
            pointer_size: crate::cursor::percent_of(GameId::S2) as i32,
            ..ui
        },
        key_help: crate::home::controls::help_in_second(solid),
    }
}

/// What the active preset says about the picture and the interface. `second`: on a map of Settlers II, which can
/// be seen in 3D.
fn options(second: bool) -> wl::Options {
    let solid = second && wants_solid();
    wl::Options {
        panel_size: crate::panel_size::percent() as f32 / 100.0,
        // (the original zooms freely, but not as far out)
        zoom: if on("free_zoom") { (0.125, 4.0) } else { (0.25, 4.0) },
        free_zoom: on("free_zoom"),
        zoom_to_pointer: on("zoom_to_pointer"),
        drag: if on("drag_land") { Drag::Land } else { Drag::View },
        hide_dragging: crate::options::dragging() == crate::options::Dragging::Hidden,
        edge_scroll: on("edge_scroll"),
        scroll_speed: 300.0 + crate::settings::now().scroll_speed as f32 * 12.0,
        quick_orders: on("quick_orders"),
        places: match value("building_places") {
            0 => Places::Off,
            1 => Places::Touch,
            _ => Places::Always,
        },
        numbers: super::numbers(),
        button_hints: on("button_hints"),
        tips_rest: on("tips_rest"),
        explain_refusals: on("explain_refusals"),
        rumble: on("rumble"),
        pad: if on("pad_strategy") { PadStyle::Strategy } else { PadStyle::Mouse },
        chains: may_open_chains().then(|| tr!("ui-chains")),
        standing: may_compare().then(|| tr!("ui-standing")),
        try_things: Some([tr!("ui-simulation"), tr!("ui-simulation-tip")]),
        help: may_ask_for_help().then(|| [tr!("ui-help"), tr!("action-match-wl-help")]),
        report: may_report().then(|| tr!("page-report")),
        client_saves: crate::home::saving::has_page(),
        client_asks: crate::home::saving::asks(),
        keys: crate::options::keys(),
        styles: super::s2::styles(GameId::Wl),
        guises: guises(),
        look_switch: if may_switch_pictures() || solid { tr!("ui-other-pictures") } else { String::new() },
        smooth: on("smooth_pixels"),
        solid: second && shows_solid(&[GameId::S2]),
        days: on("view_3d_days"),
        pointer_size: crate::cursor::percent_of(GameId::Wl) as f32 / 100.0,
        second_windows: Some(second_windows(solid)),
        ..wl::Options::vanilla()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wusel_match::setup::{MapData, Setup, Wish};
    use wusel_match::Rulebook;
    use wusel_s2::geometry::Pt;
    use wusel_view_3d::free::Files;
    use wusel_view_3d::view::Sources;

    const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;
    const SIZE: (u32, u32) = (1000, 700);

    /// The painted ground in grey: nothing of it needs models, and a card without them shows it, too.
    fn bare(fourth: &std::path::Path) -> Arc<Sources> {
        let mut grey = Vec::new();
        let mut picture = png::Encoder::new(&mut grey, 64, 64);
        picture.set_color(png::ColorType::Rgba);
        picture.write_header().unwrap().write_image_data(&[128, 128, 128, 255].repeat(64 * 64)).unwrap();
        let files = Files::new(move |name: &str| name.starts_with("ground/").then(|| grey.clone()));
        Sources::new(Vec::new(), fourth, files).into()
    }

    /// A small map of Settlers II with the rules of Widelands. `None`: a game is missing.
    fn begun() -> Option<Match> {
        let (second, _) = (files::folder(GameId::S2)?, files::folder(GameId::Wl)?);
        let map = MapData::open(GameId::S2, &wusel_formats_s2::resolve(&second, "DATA/MAPS4/KARTE10.WLD")).unwrap();
        let mut setup = Setup::for_map(&map, "Test", "", files::installed()).unwrap();
        setup.apply(0, Wish::Join { local: 0, name: "Ann".into(), device: Default::default() });
        assert!(setup.set_rules(GameId::Wl));
        let mut m = setup.begin(&map, None, &Rulebook::default(), 5).unwrap();
        (0..40).for_each(|_| m.step(&[]));
        Some(m)
    }

    fn picture(gpu: &Gpu, table: &mut play::Table, m: &Match) -> Vec<u8> {
        let state = m.wl().unwrap();
        table.frame(state, [], 0.05, 0.5, SIZE);
        wusel_gpu::shot::pixels(gpu, FORMAT, SIZE, |view, w, h| table.render(gpu, view, (w, h), state)).unwrap()
    }

    fn differs(a: &[u8], b: &[u8]) -> f32 {
        let others = a.chunks_exact(4).zip(b.chunks_exact(4)).filter(|(a, b)| (0..3).any(|i| a[i].abs_diff(b[i]) > 24));
        others.count() as f32 / (a.len() / 4) as f32
    }

    /// Flat, in 3D and back. With the models of the 10th Anniversary if they are here, else only the land.
    #[test]
    fn a_map_of_the_second_game_in_3d() {
        let (Some(m), Some(fourth)) = (begun(), files::folder(GameId::S4)) else {
            eprintln!("skipped: Settlers II, Settlers IV or Widelands is not here");
            return;
        };
        assert!(into_3d::is_second(&m));
        assert_eq!(into_3d::kind(&m), [GameId::S2, GameId::Wl]);
        let Ok(gpu) = Gpu::new(None, Gpu::instance(None)) else { return };
        let state = m.wl().unwrap();
        let people = [Seat { player: Some(1), name: "Ann".into(), device: String::new() }];
        for windows in [false, true] {
            let mut table = open(&gpu, FORMAT, &m, &people, &BTreeMap::new(), true).unwrap();
            let flat = |second| {
                let windows = second_windows(false);
                wl::Options { edge_scroll: false, second_windows: Some(windows).filter(|_| second), ..wl::Options::recommended() }
            };
            let solid = wl::Options { solid: true, ..flat(windows) };
            table.patient(true);
            table.set_options(&gpu, state, flat(windows));
            table.finish_looks(&gpu, state);
            let before = picture(&gpu, &mut table, &m);
            assert_eq!(table.solid(), Solid::Off);
            // the wish alone does nothing
            table.set_options(&gpu, state, solid.clone());
            table.finish_solid(&gpu, state);
            assert_eq!(table.solid(), Solid::Off);
            let sources = crate::solid::sources().unwrap_or_else(|_| bare(&fourth));
            table.set_solid(Some(Arc::new(move || Ok(sources.clone()))));
            table.finish_solid(&gpu, state);
            assert_eq!(table.solid(), Solid::On);
            let there = picture(&gpu, &mut table, &m);
            assert!(differs(&before, &there) > 0.3, "{}", differs(&before, &there));
            points_right(&table, state.ground.size);
            // while somebody builds a road, and with the state of a savegame
            let flag = state.things().find_map(|(id, _)| state.as_flag(id)).unwrap().at;
            table.place_mut(0).begin_road(flag);
            picture(&gpu, &mut table, &m);
            table.place_mut(0).road = None;
            table.reset(state);
            picture(&gpu, &mut table, &m);
            table.set_options(&gpu, state, flat(windows));
            table.finish_looks(&gpu, state);
            let after = picture(&gpu, &mut table, &m);
            assert_eq!(table.solid(), Solid::Off);
            assert!(differs(&before, &after) < 0.1, "{}", differs(&before, &after));
        }
    }

    /// Whoever points at where a node is has that one or, behind a hill, one before it.
    fn points_right(table: &play::Table, size: wusel_s2::geometry::Size) {
        let inside = |v: f32, long: u32| (150.0..long as f32 - 150.0).contains(&v);
        let all = (0..size.h).flat_map(|y| (0..size.w).map(move |x| Pt::new(x, y)));
        let all: Vec<_> = all.map(|p| (p, table.screen(0, p))).filter(|(_, at)| inside(at[0], SIZE.0) && inside(at[1], SIZE.1)).collect();
        assert!(all.len() >= 8, "{} nodes", all.len());
        let wrong = all.iter().filter(|(p, at)| table.node_at(0, at[0], at[1]).is_some_and(|node| node != (p.x, p.y))).count();
        assert!(wrong * 4 <= all.len(), "{wrong} of {}", all.len());
    }
}
