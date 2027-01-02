// SPDX-License-Identifier: GPL-3.0-or-later

//! The pages without a window, for tests and pictures:
//! `WUSEL_PAGES="open campaigns; shot a.png; press campaign:s2:roman; …"`.
//!
//! | Step | |
//! |---|---|
//! | `open <page>` | go there |
//! | `press <id>`, `close`, `more <id>`, `choose <id> <n>`, `slide <id> <n>`, `type <id> <text>` | the ids are those in the table of `wusel-menu`; it reaches what lies on top, `close` closes that |
//! | `phone <n>` | from the beginning, on a phone with `n` pixels per millimetre |
//! | `scale <n>` | the system of the computer shows everything `n` times as large; 0: it is a television |
//! | `newer <version> <n>` | as if this version were being loaded and `n` percent of it were here; what it brings stands in `whats-new.json` in the player's folder |
//! | `begin` | from the beginning, as when the program starts: after `newer` with the page about that version |
//! | `draw <id> <x> <y> [<x> <y> …]` | a line on a picture that is drawn on, in parts of it from 0 to 1; one place: a tap |
//! | `wait <seconds>` | |
//! | `until <page>` | at most three minutes |
//! | `door` | wait until others can come in, and print the code |
//! | `guests <n>` | wait until so many machines are there |
//! | `join <n>` | person `n` (from 1) sits down at this screen with a controller |
//! | `as <n>` | what follows is done by this person |
//! | `mouse <id>`, `finger <id>` | the pointer goes there; a finger presses it |
//! | `pad <up, down, left, right, a, b, x, y, lb or rb>` | a button of a controller |
//! | `shot <file>` | |
//! | `edit <file>` | a map in the map editor |
//! | `hand <path>` | hand over this file or folder, as if somebody had dropped it, and wait until it is taken in; after a button that asks for a folder: this one; `WUSEL_DOWNLOADS` is the folder for `press downloads` |
//! | `check [pages]` | every page (or these): text that is cut or covered, letters no font has, texts that are missing |
//! | `key <name>`, `click <id>`, `point <x> <y>` | in the map editor and on the land, a key on the pages, too; places in parts of the window (on the land: of the person's view), from 0 to 1 |
//! | `until land` | everybody can choose where to begin |
//! | `complete` | our copies of the games are put right and get what they lack, as when a window opens |
//! | `copy s4` | our copy of this game is made, as if the player had just said that they have bought it |
//! | `until replay` | the list of replays has been read |
//! | `look <x> <y> <zoom>` | on the land: at which part of it, from 0 to 1; the zoom 1 shows all of it |
//! | `memory` | how much there is of it, and what for |
//! | `behind <s2, s3 or s4>` | wait for a match of this game behind the pages or in a frame on this one |
//! | `times <seconds>` | draw as in a window, and print how long the frames take |
//! | `play <seconds> <file>` | wait for the match (a new one or a savegame), let it run, take a picture; with `WUSEL_HASH_EVERY=<ticks>` its state is printed |
//! | `chains <file> [house] [beside] [n/of]` | the same with the chains of goods, at this house (or only this house in the small window beside a panel); in the nth part of a split screen for so many |
//! | `commands <file>`, `vote <file>` | what can be typed into the chat of the match, and the question whether everybody wants cheats; the first person asks it if nobody has |
//! | `beside <file>` | the small window about the building whose panel the first person has open; the match goes on below it, so that `hit`, `tap`, `go` and `run` show both. `beside closed`: it goes |
//! | `speed <seconds>` | how long the frames of `play` take, with what lies over it and without |
//! | `help <file> [n/of]` | the same with the page of all help, about what is on the screen now |
//! | `save <name>` | what `play` has shown |
//! | `saves <file> [load] [<n>]` | the savegames over it, for whoever wants to load one, and as if it had last been saved `n` minutes ago; like `settings` |
//! | `leave <file> [<n>]` | the question for whoever leaves it |
//! | `switch <file>` | the key for the next graphics in what `play` has shown, and how long that takes |
//! | `looks <file> [ask]`, `sizes <file>` | the choice of graphics over it (`ask`: another one is marked, and the question for how long it counts stands there), or that of the size of the interface |
//! | `settings <file>` | the settings over it: the steps for pages work on them, and another `settings` shows what came of that |
//! | `report [file]` | the page `report` with a picture of what is there now, over the match of `play` or in the menu; its parts are there then. `settings <file>` shows what the steps for pages did to it |
//! | `after <file> <won or lost> [mission [text]]` | the window that comes when the match has ended, with what the mission says about that; `hit`, `go` and `run` show both, like `beside` |
//! | `statistics <file>` | the same with how it stands, as while it goes on; once more: it goes |
//! | `hover <x> <y> <file>` | the mouse is there over one of these windows, and nothing is pressed; `drag <x> <y> <x> <y> <file>`: from there to there |
//! | `hit <key> <x> <y>`, `tap <x> <y>`, `hold <x> <y>` | on what `play` has shown: a key (`Shift+KeyN`, `MouseLeft`) with the pointer at a point (parts of the window, of the first view in Settlers IV), a finger, one that stays; there `ControlLeft`, `ShiftLeft` and `AltLeft` are held until the next step |
//! | `over <x> <y>`, `box <x> <y> <x2> <y2>`, `turn <right> <up> <times>`, `feet` | in what `play` has shown of Settlers IV: the pointer goes there; a box around units (`pull`: it takes what is there of the interface along); in 3D the camera turns by so many radians and shows everything so many times as large; it stands up, or rises again |
//! | `at <x> <y>` | what `play` has shown of Settlers IV: this node is in the middle |
//! | `signal <player> <look, attack or help> <x> <y>` | somebody shows the allies a place, so many nodes from the middle of the first view |
//! | `bar <id> [<n>]`, `bar go <seconds>` | when `play` has shown a replay: a button of its bar (the settlement `n`; it waits until there is one; `whom`: the list of all of them, `bar-close`: it goes), or a jump; `bar over <id> [<part>]`: the mouse is there, from 0 at its left end to 1 |
//! | `until plays`, `until watches` | the replay has become a match that goes on, or that a replay again |
//! | `back` | a match that goes on from a replay: back to that |
//! | `with <n>` | on a replay: wait until so many others watch, too |
//! | `stage <messages>` | in what `play` has shown, separated by `|`: `2>Bert>words` says player 2 (`2a` to the allies, `2o` only to you), `!words` is an attack, all else a message |
//! | `write <text>`, `say <text>` | the first person types a line in what `play` has shown: it is still open, or sent to whom the lines are for |
//! | `go <seconds> <file>`, `run <seconds> <file>` | `play` goes on, with another picture; as fast as it can |
//! | `monkey <seed> <steps> <file>` | somebody clicks and types without any sense in what `play` has shown (before that: on the pages or in the map editor), with four pictures |
//! | `result <file>` | the page after the match of a savegame, as if it had been won now; `saved`: the one `save` wrote |

use super::{Act, Begin, Home, aside, hit, monkey, over::Goal, reporting};
use crate::gpu::Gpu;
use crate::session::Session;
use crate::screens::{self, On};
use crate::split::Screen;
use crate::replay::Viewer;
use crate::{again, online, savegame, shot, table};
use anyhow::{Context, Result, bail, ensure};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use wusel_match::GameId;
use wusel_menu::world::{Ended, Net, Outcome};
use wusel_input::device::{DeviceId, EventKind, MOUSE, PadButton, TOUCH, TouchPhase};
use wusel_input::devices::{Found, Handle, Raw, Source, Unit};
use wusel_input::seat::SeatEvent;
use wusel_ui::node::{Id, id};
use wusel_ui::ui::{Event, What};

const FRAME: f32 = 1.0 / 60.0;
const PATIENCE: Duration = Duration::from_secs(180);

/// The match that `play` has shown.
impl On {
    fn open(gpu: &Gpu, format: wgpu::TextureFormat, mut b: Begin) -> Result<On> {
        crate::owned::check_session(&b.session)?;
        let loading = b.session.load();
        if table::wanted(&b.session, &b.seats) {
            let mut t = table::Play::new(gpu, format, b.session, b.texture_set, &b.title, b.seats)?;
            t.mission = b.mission.map(|m| (m.campaign, m.id));
            t.read_keys();
            t.session.has_loaded(loading);
            return Ok(On::Table(Box::new(t)));
        }
        let mut screen = Screen::open(gpu, format, b.session, b.texture_set, b.map.as_deref(), 1.0, &b.seats, false)?.named(&b.title);
        screen.scene.session.has_loaded(loading);
        Ok(On::Scene(Box::new(screen)))
    }

    /// What comes back is what somebody at a table wants of the client.
    fn frame(&mut self, size: (u32, u32)) -> Vec<table::Out> {
        match self {
            On::Table(t) => t.frame(FRAME, size),
            On::Scene(s) => {
                s.advance(FRAME * 1000.0);
                s.frame(FRAME, size);
                s.scene.ui_frame();
                Vec::new()
            }
        }
    }

    fn place(&mut self, size: (u32, u32)) -> aside::Place<'_> {
        match self {
            On::Table(t) => {
                let (session, bar, _) = t.bar();
                let bar = aside::bar_of(session, bar.as_deref());
                aside::Place { table: Some(t), scene: None, views: &mut [], beside: None, size, bar }
            }
            On::Scene(s) => {
                let bar = aside::bar_of(&s.scene.session, s.bar.as_ref());
                aside::Place { table: None, scene: Some(&mut s.scene), views: &mut s.views, beside: s.beside.as_mut(), size, bar }
            }
        }
    }
}

struct Played {
    on: On,
    /// What a window keeps beside it, see `Running`.
    people: Vec<table::Seat>,
    behind: Option<Box<Viewer>>,
    waiting: screens::Waiting,
    /// The small windows over it.
    asides: aside::Asides,
    /// The longest that a frame has waited for them, in milliseconds.
    waited: f32,
    /// How long those waited that did for more than two, and how long of that this thread was at work.
    waits: Vec<(f32, f32)>,
    hashes: Hashes,
    gpu: Gpu,
    format: wgpu::TextureFormat,
}

impl Played {
    fn new(gpu: &Gpu, format: wgpu::TextureFormat, b: Begin) -> Result<Played> {
        let people = b.seats.clone();
        Ok(Played { on: On::open(gpu, format, b)?, people, behind: None, waiting: Default::default(), asides: Default::default(), waited: 0.0, waits: Vec::new(), hashes: Hashes::default(), gpu: gpu.clone(), format })
    }

    /// What F1 asks for, by whoever is the first at this screen.
    fn help(&mut self, gpu: &Gpu, format: wgpu::TextureFormat, size: (u32, u32)) -> Result<Goal> {
        let sheet = shot::Sheet::new(gpu, format, size);
        let mut goal = match &mut self.on {
            On::Table(t) => {
                hit::at_table(t, "F1", (size.0 as f32 / 2.0, size.1 as f32 / 2.0))?;
                let wish = |o| if let table::Out::Help(asked) = o { Some(asked) } else { None };
                let asked = (0..10).find_map(|_| t.frame(FRAME, size).into_iter().find_map(wish)).context("F1 opens no help")?;
                t.finish(gpu);
                t.render(gpu, &sheet.view(), size);
                super::over::help(&t.session, *asked.clone(), &t.title, &t.words, super::over::share(asked.area, size))
            }
            On::Scene(s) => {
                let [x, y, w, h] = crate::split::layout(s.views.len() + 1, s.beside.as_ref(), size.0, size.1).views[0];
                s.render(gpu, &sheet.view(), size.0, size.1);
                let asked = s.scene.ui.asked(s.scene.game(), [0, 0, w, h], crate::panel_size::scale_of((w, h)));
                super::over::help(&s.scene.session, asked, &s.scene.flow.info.title, "", super::over::share([x, y, w, h], size))
            }
        };
        if let Goal::Help(help) = &mut goal {
            help.look_at(sheet.read(gpu)?, size);
        }
        Ok(goal)
    }

    /// Pages lie over it, as in a window, or not any more.
    fn cover(&mut self, on: bool, size: (u32, u32)) -> Result<()> {
        match &mut self.on {
            On::Scene(s) => s.bar.iter_mut().for_each(|b| b.covered = on),
            On::Table(t) => t.covered = on,
        }
        self.run(FRAME, size)
    }

    /// As in a window, at its speed.
    fn go(&mut self, seconds: f32, size: (u32, u32)) -> Result<()> {
        let (from, mut played) = (Instant::now(), 0.0);
        while played < seconds {
            // (as fast as time, also where a frame takes long)
            for _ in 0..8 {
                if played < from.elapsed().as_secs_f32() {
                    self.run(FRAME, size)?;
                    played += FRAME;
                }
            }
            std::thread::sleep(Duration::from_secs_f32(FRAME));
        }
        Ok(())
    }

    fn run(&mut self, seconds: f32, size: (u32, u32)) -> Result<()> {
        for _ in 0..(seconds / FRAME).ceil() as u32 {
            if let Some(player) = screens::due(self.on.session(), self.on.game()) {
                let new = self.waiting.turn(&self.gpu, self.format, &mut self.on, player, &self.people)?;
                if let (On::Table(t), true) = (&mut self.on, new) {
                    t.read_keys();
                }
                println!("the screen of {:?} for player {player}, new: {new}", self.on.game());
            }
            if self.asides.has_standing() {
                let fills = self.asides.fills(self.on.session());
                match &mut self.on {
                    On::Scene(s) => s.bar.iter_mut().for_each(|b| b.covered = fills),
                    On::Table(t) => t.covered = fills,
                }
            }
            let wishes = self.on.frame(size);
            if let Some(player) = self.on.session_mut().take_look() {
                match &mut self.on {
                    On::Scene(s) => s.scene.look_at(player),
                    On::Table(t) => t.look_at(player),
                }
            }
            for wish in wishes {
                match wish {
                    table::Out::Chains { seat, player, house: Some(house), beside, .. } if beside[2] > 0.0 => self.asides.ask(aside::Who::Table(seat), player, house),
                    table::Out::Covered(seat, done) => self.asides.done(aside::Who::Table(seat), done),
                    _ => {}
                }
            }
            let (at, work) = (Instant::now(), at_work());
            let _ = self.asides.frame(&self.gpu, self.format, FRAME, &mut self.on.place(size));
            let waited = at.elapsed().as_secs_f32() * 1000.0;
            self.waited = self.waited.max(waited);
            if waited > 2.0 {
                self.waits.push((waited, at_work() - work));
            }
            self.hashes.print(self.on.session());
            if again::is_due(self.on.session()) {
                self.change()?;
            }
        }
        Ok(())
    }

    /// From a replay into the match, or back.
    fn change(&mut self) -> Result<()> {
        self.waiting.clear();
        let session = std::mem::replace(self.on.session_mut(), crate::among::placeholder()?);
        let again::Next::Go(go) = again::next(session, &mut self.behind)? else { bail!("the replay is not here") };
        let seats = go.seats(&self.people);
        let m = go.session.running();
        println!("{} at tick {}: {:016x}, seats {seats:?}", if go.session.is_replay() { "watches" } else { "plays on" }, m.tick(), m.state_hash());
        let begin = Begin { session: go.session, texture_set: go.texture_set, title: go.title, map: None, seats, mission: None, trial: false };
        self.on = On::open(&self.gpu, self.format, begin)?;
        Ok(())
    }

    fn shot(&mut self, size: (u32, u32), file: &str) -> Result<()> {
        shot::render_to_png(&self.gpu, self.format, size, Path::new(file), |view, w, x| {
            match &mut self.on {
                On::Table(t) => t.render(&self.gpu, view, (w, x)),
                On::Scene(s) => s.render(&self.gpu, view, w, x),
            }
            self.asides.draw(&self.gpu, self.format, view, (w, x));
        })
    }

    /// The small window about the building that the first person has open, or (`true`) no longer.
    fn aside(&mut self, size: (u32, u32), closed: bool) -> Result<()> {
        let who = if let On::Table(_) = self.on { aside::Who::Table(0) } else { aside::Who::View(0) };
        if closed {
            ensure!(self.asides.back(who, None), "there is no window");
            return self.go(0.1, size);
        }
        let house = self.on.place(size).house(who).context("no building is open")?;
        println!("the window about {house}");
        self.asides.ask(who, self.on.session().player(), house);
        let (begin, sheet, mut drawing) = (Instant::now(), shot::Sheet::new(&self.gpu, self.format, size), Vec::new());
        self.waits.clear();
        while !self.asides.is_still() {
            ensure!(begin.elapsed() < PATIENCE, "no window comes");
            self.go(FRAME, size)?;
            let (at, work) = (Instant::now(), at_work());
            self.asides.draw(&self.gpu, self.format, &sheet.view(), size);
            let waited = at.elapsed().as_secs_f32() * 1000.0;
            if waited > 2.0 {
                drawing.push((waited, at_work() - work));
            }
        }
        let said = |all: &[(f32, f32)]| all.iter().map(|(all, work)| format!("{all:.0} ({work:.0})")).collect::<Vec<_>>().join(", ");
        println!("it is there after {:.1?}; frames of the match waited so many ms for it (at work): {}; and for its picture: {}", begin.elapsed(), said(&self.waits), said(&drawing));
        Ok(())
    }

    /// The windows over it are there, and nothing on them moves.
    fn settle(&mut self, size: (u32, u32)) -> Result<()> {
        let (begin, sheet) = (Instant::now(), shot::Sheet::new(&self.gpu, self.format, size));
        while self.asides.has_standing() && !self.asides.is_still() {
            ensure!(begin.elapsed() < PATIENCE, "no window comes");
            self.go(FRAME, size)?;
            self.asides.draw(&self.gpu, self.format, &sheet.view(), size);
        }
        Ok(())
    }

    fn point(&mut self, (x, y): (f64, f64)) {
        use winit::event::{DeviceId, WindowEvent};
        self.asides.event(&WindowEvent::CursorMoved { device_id: DeviceId::dummy(), position: winit::dpi::PhysicalPosition::new(x, y) }, None);
    }

    fn press(&mut self, down: bool) {
        use winit::event::{DeviceId, ElementState, MouseButton, WindowEvent};
        let state = if down { ElementState::Pressed } else { ElementState::Released };
        self.asides.event(&WindowEvent::MouseInput { device_id: DeviceId::dummy(), state, button: MouseButton::Left }, None);
    }

    /// A click, or a finger, if it is for one of the small windows. (A table says itself what is.)
    fn on_aside(&mut self, (x, y): (f32, f32), finger: bool) -> bool {
        use winit::event::{DeviceId, ElementState, MouseButton, Touch, TouchPhase, WindowEvent};
        let (device_id, position) = (DeviceId::dummy(), winit::dpi::PhysicalPosition::new(x.into(), y.into()));
        let touch = |phase| WindowEvent::Touch(Touch { device_id, phase, location: position, force: None, id: 1 });
        let click = |state| WindowEvent::MouseInput { device_id, state, button: MouseButton::Left };
        let [first, last] = match finger {
            true => [touch(TouchPhase::Started), touch(TouchPhase::Ended)],
            false => [click(ElementState::Pressed), click(ElementState::Released)],
        };
        if !finger {
            self.asides.event(&WindowEvent::CursorMoved { device_id, position }, None);
        }
        self.asides.event(&first, None) && self.asides.event(&last, None)
    }

    /// How long a frame takes, with the small windows and, every second time, without them: whatever else
    /// the machine does counts for both.
    fn speed(&mut self, seconds: f32, size: (u32, u32)) -> Result<()> {
        let sheet = shot::Sheet::new(&self.gpu, self.format, size);
        let (from, drawn) = (Instant::now(), self.asides.drawn);
        let (mut with, mut without, mut steps) = (Vec::new(), Vec::new(), Vec::new());
        let (mut processor, mut solid) = (Vec::new(), <[Vec<f32>; 6]>::default());
        while from.elapsed().as_secs_f32() < seconds {
            self.waited = 0.0;
            self.run(FRAME, size)?;
            steps.push(self.waited);
            let view = sheet.view();
            let at = Instant::now();
            match &mut self.on {
                On::Table(t) => t.render(&self.gpu, &view, size),
                On::Scene(s) => s.render(&self.gpu, &view, size.0, size.1),
            }
            let over = with.len() <= without.len();
            if over {
                self.asides.draw(&self.gpu, self.format, &view, size);
            }
            processor.push(at.elapsed().as_secs_f32() * 1000.0);
            if let On::Scene(s) = &self.on
                && let Some(spent) = s.scene.solid_spent()
            {
                solid.iter_mut().zip(spent).for_each(|(all, ms)| all.push(ms));
            }
            self.gpu.device.poll(wgpu::PollType::wait_indefinitely())?;
            let all = if over { &mut with } else { &mut without };
            all.push(at.elapsed().as_secs_f32() * 1000.0);
            std::thread::sleep(Duration::from_secs_f32(FRAME).saturating_sub(at.elapsed()));
        }
        let part = |all: &mut Vec<f32>, n: usize| {
            all.sort_by(f32::total_cmp);
            all.get((all.len() * n / 100).min(all.len().saturating_sub(1))).copied().unwrap_or_default()
        };
        println!("{} frames, middle and 95 %: {:.2} and {:.2} ms with the small windows, {:.2} and {:.2} ms without", steps.len(), part(&mut with, 50), part(&mut with, 95), part(&mut without, 50), part(&mut without, 95));
        println!("until the card has it: {:.2} and {:.2} ms", part(&mut processor, 50), part(&mut processor, 95));
        if !solid[0].is_empty() {
            let [told, all, land, stands, hands, gives] = solid.each_mut().map(|all| format!("{:.2}/{:.2}", part(all, 50), part(all, 95)));
            println!("in 3D: looking at the match {told}, all else {all} (land {land}, what stands and moves {stands}, preparing {hands}, giving {gives})");
        }
        println!("their own step takes {:.3} and {:.3} ms; they were drawn {} times", part(&mut steps, 50), part(&mut steps, 95), self.asides.drawn - drawn);
        Ok(())
    }
}

/// Milliseconds that this thread was at work so far, whatever else the machine does (Linux; elsewhere 0).
fn at_work() -> f32 {
    let said = std::fs::read_to_string("/proc/thread-self/schedstat").unwrap_or_default();
    said.split(' ').next().and_then(|n| n.parse::<u64>().ok()).map_or(0.0, |n| (n / 1000) as f32 / 1000.0)
}

fn pad_button(name: &str) -> Option<PadButton> {
    use PadButton::*;
    let all = [("up", Up), ("down", Down), ("left", Left), ("right", Right), ("a", South), ("b", East), ("x", West), ("y", North), ("lb", LeftBumper), ("rb", RightBumper)];
    all.into_iter().find(|b| b.0 == name).map(|b| b.1)
}

pub fn run(script: &str, size: (u32, u32)) -> Result<()> {
    let mut plugged = false;
    let gpu = Gpu::new(None, Gpu::instance(None))?;
    let format = wgpu::TextureFormat::Rgba8UnormSrgb;
    let steps = || script.split(';').map(str::trim).filter(|s| !s.is_empty());
    // (not two of them after each other)
    let phone = steps().next().and_then(|s| s.strip_prefix("phone "));
    if let Some(n) = phone {
        super::folders::set_density(n.trim().parse()?);
    }
    let mut h = Home::new(&gpu, format, size, false)?;
    let mut begun = Vec::new();
    let mut played = None;
    let mut kept: Option<PathBuf> = None;
    let mut seat = 0;
    for step in steps().skip(usize::from(phone.is_some())) {
        let (what, rest) = step.split_once(' ').unwrap_or((step, ""));
        let rest = rest.trim();
        let (first, second) = rest.split_once(' ').unwrap_or((rest, ""));
        let mut event = |name: &str, what: What| {
            let e = Event { seat, page: h.menu.top(), id: id(name), index: 0, what };
            h.menu.event(&mut h.ui, &e);
        };
        match what {
            "open" => h.open(rest),
            "phone" => {
                super::folders::set_density(rest.parse()?);
                h = Home::new(&gpu, format, size, false)?;
            }
            // what the system says about the screen: `scale 1.5`, `scale 0` for a television
            "scale" => super::folders::set_scale(rest.parse()?),
            "newer" => crate::updater::pretend(first, second.parse()?),
            "begin" => h = Home::with(&gpu, format, size, false, Home::prepare_first(&gpu, size).with_newest())?,
            "press" => event(rest, What::Press),
            "close" => event("", What::Back),
            "hand" => {
                frames(&mut h, size, &mut begun, |_| true)?;
                // (to whoever asks for a folder, else as a file that is drawn here)
                if !h.answer_with(Path::new(rest)) {
                    h.add_file(rest.into());
                    let end = Instant::now() + PATIENCE;
                    frames(&mut h, size, &mut begun, |h| h.menu.asking().is_some() || Instant::now() >= end)?;
                }
            }
            "more" => event(rest, What::More),
            "as" => seat = rest.parse::<usize>()?.saturating_sub(1),
            "join" => {
                let who = rest.parse::<usize>()?.saturating_sub(1);
                let what = What::Seat(SeatEvent::Joined(DeviceId(100 + who as u32)));
                h.menu.event(&mut h.ui, &Event { seat: who, page: Id::NONE, id: Id::NONE, index: 0, what });
            }
            "pad" => {
                let button = pad_button(rest).with_context(|| format!("no button {rest}"))?;
                let pad = Handle(Source::Fed, 1);
                if !std::mem::replace(&mut plugged, true) {
                    let found = Found { name: "pad".into(), vendor: 0x045e, product: 0x0b13, unit: Unit::Port("pad".into()), ..Found::default() };
                    h.input.devices.feed(pad, Raw::Plugged(found));
                }
                // (let go at once: where a picture takes long it would count as held)
                for down in [true, false] {
                    h.input.devices.feed(pad, Raw::Event(EventKind::Pad { button, down }));
                }
                let end = Instant::now() + Duration::from_millis(100);
                frames(&mut h, size, &mut begun, |_| Instant::now() >= end)?;
            }
            "mouse" | "finger" => {
                let r = h.ui.rect(id(rest)).with_context(|| format!("{rest} is not there"))?;
                let (x, y) = (r.x + r.w * 0.2, r.center().1);
                if what == "mouse" {
                    h.input.devices.window(MOUSE, EventKind::Cursor { x, y, dx: 0.0, dy: 0.0 });
                } else {
                    for phase in [TouchPhase::Down, TouchPhase::Up] {
                        h.input.devices.window(TOUCH, EventKind::Touch { finger: 1, phase, x, y });
                        frames(&mut h, size, &mut begun, |_| true)?;
                    }
                }
                let end = Instant::now() + Duration::from_millis(300);
                frames(&mut h, size, &mut begun, |_| Instant::now() >= end)?;
            }
            "choose" => event(first, What::Choose(second.parse()?)),
            "slide" => event(first, What::Slide(second.parse()?)),
            "draw" => {
                use wusel_ui::ui::Grip;
                let n = second.split(' ').map(|n| Ok(n.parse::<f32>()?)).collect::<Result<Vec<f32>>>()?;
                let places: Vec<(f32, f32)> = n.chunks_exact(2).map(|p| (p[0], p[1])).collect();
                let (from, to) = (*places.first().context("draw where?")?, places[places.len() - 1]);
                event(first, What::Point { at: from, grip: Grip::Down });
                places.iter().for_each(|at| event(first, What::Point { at: *at, grip: Grip::Move }));
                event(first, What::Point { at: to, grip: Grip::Up });
            }
            "type" => {
                event(first, What::Text(second.into()));
                event(first, What::Done);
                // (people are in the field they type in)
                h.ui.focus(seat, first, 0);
                h.ui.to_top();
            }
            "wait" => {
                let end = Instant::now() + Duration::from_secs_f32(rest.parse()?);
                frames(&mut h, size, &mut begun, |_| Instant::now() >= end)?;
            }
            // (as whoever sets the game up has said that they have bought it)
            "copy" => {
                let game = super::gather::game_of(rest).with_context(|| format!("no game {rest}"))?;
                println!("copy: to confirm {:?}, needs {:?}", super::own::to_confirm(), super::own::need(game));
                super::own::confirm(&[game]);
                let begun_now = h.copy_one(game);
                frames(&mut h, size, &mut begun, |h| h.owning.is_none())?;
                println!("copy: begun {begun_now}, used {}, failed {:?}", h.takes_copy(game), h.menu.world.own_copies.as_ref().and_then(|c| c.failed.clone()));
            }
            "complete" => {
                h.complete_copies();
                h.resume_settling();
                frames(&mut h, size, &mut begun, |h| h.owning.is_none())?;
            }
            // (the lists of files are read beside the menu)
            "until" if rest == "replay" => frames(&mut h, size, &mut begun, |h| !h.menu.world.replays.is_empty())?,
            "until" if rest == "land" => frames(&mut h, size, &mut begun, Home::is_choosing)?,
            "until" if !["plays", "watches"].contains(&rest) => frames(&mut h, size, &mut begun, |h| h.menu.page() == rest)?,
            "door" => {
                frames(&mut h, size, &mut begun, |h| h.menu.world.lobby.state != Net::Busy && h.shown.is_some())?;
                println!("open: {:?}", h.menu.world.lobby.address.as_ref().or(h.menu.world.lobby.code.as_ref()));
            }
            "guests" => {
                let n: usize = rest.parse()?;
                frames(&mut h, size, &mut begun, |h| h.menu.world.setup.as_ref().is_some_and(|s| s.machines.len() > n))?;
            }
            "shot" => {
                if h.is_drawing() {
                    frames(&mut h, size, &mut begun, |h| !h.is_drawing())?;
                }
                h.take_fresh(&gpu, PATIENCE);
                // (the desk's small pictures come when they are asked for, and fade in)
                for _ in 0..if h.at_bench() || h.is_choosing() { 4 } else { 0 } {
                    shot::render_to_png(&gpu, format, size, Path::new(rest), |view, w, x| h.render(&gpu, view, (w, x)))?;
                    for _ in 0..8 {
                        h.frame(FRAME, size);
                    }
                }
                shot::render_to_png(&gpu, format, size, Path::new(rest), |view, w, x| h.render(&gpu, view, (w, x)))?;
            }
            "edit" => {
                h.edit_map(rest.into());
                frames(&mut h, size, &mut begun, Home::at_bench)?;
            }
            "key" if h.is_choosing() => {
                let key = wusel_input::key::Key::from_name(rest).with_context(|| format!("no key {rest}"))?;
                for down in [true, false] {
                    let kind = wusel_input::device::EventKind::Key { key, ch: key.us_char(), down, repeat: false };
                    h.input.devices.window(wusel_input::device::KEYBOARD, kind);
                    begun.extend(h.frame(FRAME, size).into_iter().filter(|a| matches!(a, Act::Begin(_))));
                }
            }
            "click" | "point" | "look" if h.is_choosing() => {
                let numbers: Vec<f32> = rest.split(' ').filter_map(|n| n.parse().ok()).collect();
                h.on_land(seat as u8, what, id(rest), &numbers).with_context(|| format!("{rest} is not there"))?;
                for _ in 0..3 {
                    begun.extend(h.frame(FRAME, size).into_iter().filter(|a| matches!(a, Act::Begin(_))));
                }
            }
            "key" if !h.at_bench() => {
                use wusel_input::device::{EventKind, KEYBOARD};
                let key = wusel_input::key::Key::from_name(rest).with_context(|| format!("no key {rest}"))?;
                for down in [true, false] {
                    h.input.devices.window(KEYBOARD, EventKind::Key { key, ch: key.us_char(), down, repeat: false });
                    frames(&mut h, size, &mut begun, |_| true)?;
                }
            }
            "key" | "click" | "point" => {
                at_desk(&mut h, size, &mut begun, what, rest)?;
            }
            "behind" => {
                let game = GameId::ALL.into_iter().zip(["s1", "s2", "s3", "s4", "wl"]).find(|g| g.1 == rest).map(|g| g.0);
                h.shell.only(game.with_context(|| format!("no game {rest}"))?);
                let mut left = PATIENCE.as_secs_f32() / FRAME * 4.0;
                h.frame(FRAME, size);
                // (a page of a look with a picture behind it may have no place for one)
                ensure!(h.shows_match().is_some(), "this page shows no match");
                while !h.shell.is_seen() {
                    h.frame(FRAME, size);
                    std::thread::sleep(Duration::from_secs_f32(FRAME));
                    left -= 1.0;
                    ensure!(left > 0.0, "no match behind the pages");
                }
            }
            "check" => check(&mut h, size, &mut begun, rest)?,
            "memory" => {
                let (m, (letters, large)) = (h.ui.memory(), h.paint.pages());
                let mb = |b: usize| b >> 20;
                println!("{}", crate::memory::report(&gpu));
                println!("the pages: {} MB drawn, {} packed, {} large ones, {} maps, {} letters and small ones; {large} pictures; {} letters read", mb(m.drawn), mb(m.packed), mb(m.large), mb(m.lent), mb(letters), m.letters);
            }
            "times" => times(&mut h, &gpu, format, size, rest.parse()?)?,
            "play" => {
                // (nobody waits for it here)
                if let Some(film) = h.film.take() {
                    println!("a film comes first: {film:?}");
                }
                if begun.is_empty() {
                    let started = Instant::now();
                    while begun.is_empty() {
                        ensure!(started.elapsed() < PATIENCE, "no match on page {}: {:?}", h.menu.page(), h.menu.world.lobby);
                        begun = h.frame(FRAME, size);
                        std::thread::sleep(Duration::from_millis(5));
                    }
                }
                let b = match begun.pop() {
                    Some(Act::Begin(b)) => *b,
                    Some(Act::Load(path)) => super::window::saved(savegame::load(&path, online::rulebook(false)?)?, &path),
                    Some(Act::Watch(path) | Act::WatchFrom(path, _) | Act::Earlier(path)) => super::window::watched(&path, h.watchers())?,
                    _ => bail!("something else than a match"),
                };
                crate::replay::set_trial(b.trial);
                crate::pictures::begin(super::look::host(), &b.session.running().games());
                println!("begins: {:?}, seats {:?}, mission {:?}", b.title, b.seats, b.mission);
                let seconds: f32 = first.parse()?;
                let mut p = Played::new(&gpu, format, b)?;
                // (a scene alone does not have to wait for the clock)
                match p.on {
                    On::Scene(_) if !p.on.session().is_shared() => p.run(seconds, size)?,
                    _ => p.go(seconds, size)?,
                }
                // (pictures of a table are read when they are needed)
                for _ in 0..if matches!(p.on, On::Table(_)) { 4 } else { 1 } {
                    p.shot(size, second)?;
                    std::thread::sleep(Duration::from_millis(200));
                }
                let on = &p.on;
                let m = on.session().running();
                let computers = (1..=m.players()).filter(|p| m.computer(*p).is_some()).count();
                println!("tick {}, players {}, computers {computers}, player {}", m.tick(), m.players(), on.session().player());
                played = Some(p);
            }
            "hit" | "tap" | "hold" | "signal" => {
                let parts: Vec<&str> = rest.split(' ').collect();
                let p = played.as_mut().context("no match was played")?;
                let part = |n: usize| parts.get(n).and_then(|p| p.parse::<f32>().ok()).context("what and where?");
                let at = |n: usize, (w, h): (u32, u32)| anyhow::Ok((part(n)? * w as f32, part(n + 1)? * h as f32));
                let by = || anyhow::Ok((part(2)? as i32, part(3)? as i32));
                let on_aside = match what {
                    "hit" if first == "MouseLeft" && matches!(p.on, On::Scene(_)) => p.on_aside(at(1, size)?, false),
                    "tap" => p.on_aside(at(0, size)?, true),
                    _ => false,
                };
                match &mut p.on {
                    _ if on_aside => {}
                    On::Table(t) => match what {
                        "hit" => hit::at_table(t, first, at(1, size)?)?,
                        "tap" | "hold" => hit::finger_at_table(t, at(0, size)?, what == "hold"),
                        _ => hit::signal_at_table(t, first.parse()?, parts.get(1).copied().unwrap_or_default(), by()?)?,
                    },
                    On::Scene(s) => {
                        let size = monkey::view_of(s, size);
                        match what {
                            "hit" => hit::at_scene(&mut s.scene, first, at(1, size)?, size)?,
                            "tap" | "hold" => hit::finger_at_scene(&mut s.scene, at(0, size)?, size, what == "hold"),
                            _ => hit::signal_at_scene(&mut s.scene, first.parse()?, parts.get(1).copied().unwrap_or_default(), by()?, size)?,
                        }
                    }
                }
                p.go(0.1, size)?;
            }
            "over" | "box" | "pull" | "feet" | "turn" | "at" if matches!(played.as_ref().map(|p| &p.on), Some(On::Scene(_))) => {
                let p = played.as_mut().context("no match was played")?;
                let n = rest.split_whitespace().map(str::parse).collect::<Result<Vec<f32>, _>>()?;
                if let On::Scene(s) = &mut p.on {
                    hit::steer(&mut s.scene, what, &n, size)?;
                }
                p.go(0.1, size)?;
            }
            "bar" => {
                let p = played.as_mut().context("no match was played")?;
                let end = Instant::now() + PATIENCE;
                loop {
                    let (session, bar, paused) = match &mut p.on {
                        On::Table(t) => t.bar(),
                        On::Scene(s) => (&mut s.scene.session, s.bar.as_mut(), &mut s.scene.net.local_paused),
                    };
                    let (Some(mut time), Some(bar)) = (session.timeline(paused), bar) else { bail!("this match has no bar") };
                    if first == "go" {
                        time.go_to(second.parse()?);
                        break;
                    }
                    if first == "over" {
                        let (name, part) = second.split_once(' ').unwrap_or((second, "0.5"));
                        ensure!(bar.point_at(name, part.parse()?), "{name} is not on the bar");
                        break;
                    }
                    if bar.press(&mut *time, first, second.parse().ok()) {
                        break;
                    }
                    drop(time);
                    ensure!(Instant::now() < end, "nothing on the bar is called {rest}");
                    p.go(0.2, size)?;
                }
            }
            // (from a replay into the match, or back)
            "until" if ["plays", "watches"].contains(&rest) => {
                let p = played.as_mut().context("no match was played")?;
                let end = Instant::now() + PATIENCE;
                while p.on.session().is_replay() != (rest == "watches") {
                    ensure!(Instant::now() < end, "nobody {rest}");
                    p.go(0.2, size)?;
                }
            }
            "with" => {
                let (p, n) = (played.as_mut().context("no match was played")?, first.parse()?);
                let end = Instant::now() + PATIENCE;
                loop {
                    let Session::Replay(v) = p.on.session() else { bail!("this is no replay") };
                    if v.company().len() >= n {
                        break;
                    }
                    ensure!(Instant::now() < end, "nobody else came");
                    p.go(0.2, size)?;
                }
            }
            "stage" => {
                let p = played.as_mut().context("no match was played")?;
                let On::Scene(s) = &mut p.on else { bail!("only in Settlers IV") };
                crate::stage(&mut s.scene, rest);
                p.go(0.1, size)?;
            }
            "write" | "say" => {
                let p = played.as_mut().context("no match was played")?;
                match &mut p.on {
                    On::Scene(s) if what == "write" => {
                        s.scene.net.open_chat(&s.scene.session);
                        s.scene.net.input = s.scene.net.input.take().map(|_| rest.into());
                    }
                    On::Scene(s) => {
                        s.scene.net.input = None;
                        let (me, to) = (s.scene.session.player(), s.scene.net.to.clone());
                        s.scene.net.refused = s.scene.session.say_to(me, to, rest).err();
                    }
                    On::Table(_) => bail!("only in Settlers IV"),
                }
                p.go(0.1, size)?;
            }
            "go" | "run" => {
                let p = played.as_mut().context("no match was played")?;
                let seconds = first.parse()?;
                if what == "go" { p.go(seconds, size)? } else { p.run(seconds, size)? }
                p.shot(size, second)?;
            }
            "beside" => {
                let p = played.as_mut().context("no match was played")?;
                p.aside(size, rest == "closed")?;
                if rest != "closed" {
                    p.shot(size, rest)?;
                }
            }
            "speed" => played.as_mut().context("no match was played")?.speed(first.parse()?, size)?,
            "back" => {
                let p = played.as_mut().context("no match was played")?;
                ensure!(again::can_go_back(p.on.session(), p.behind.as_deref()), "there is no way back");
                p.change()?;
            }
            "monkey" => {
                let (steps, file) = second.split_once(' ').context("monkey <seed> <steps> <file>")?;
                let (seed, steps) = (first.parse()?, steps.parse()?);
                match played.as_mut().map(|p| &mut p.on) {
                    Some(On::Table(t)) => monkey::table(t, &gpu, format, size, seed, steps, file)?,
                    Some(On::Scene(s)) => monkey::scene(s, &gpu, format, size, seed, steps, file)?,
                    None => monkey::home(&mut h, &gpu, format, size, seed, steps, file)?,
                }
            }
            "switch" => {
                let started = Instant::now();
                let p = played.as_mut().context("no match was played")?;
                let (all, kind) = match &p.on {
                    On::Table(t) => (crate::pictures::of_match(t.session.running()), super::into_3d::kind(t.session.running())),
                    On::Scene(s) => {
                        let games = s.scene.session.running().games();
                        (crate::pictures::of_four(&games), games)
                    }
                };
                let all = all.context("the key for it is off")?;
                let look = all.after(super::into_3d::is_ready(&kind)).with_context(|| all.alone.clone().unwrap_or_default())?;
                crate::pictures::show(&all, look);
                let text = tr!("look-now-other", game = &all.name(look));
                match &mut p.on {
                    On::Table(t) => {
                        t.finish(&gpu);
                        t.message(&text);
                        t.frame(FRAME, size);
                    }
                    On::Scene(s) => {
                        s.scene.ui.push_state(text.clone());
                        s.frame(FRAME, size);
                    }
                }
                p.shot(size, rest)?;
                println!("{text:?} after {:.0?}", started.elapsed());
            }
            "after" | "statistics" => {
                let p = played.as_mut().context("no match was played")?;
                let mut words = rest.split(' ');
                let file = words.next().unwrap_or_default();
                if what == "after" {
                    match &mut p.on {
                        On::Table(t) => t.show_all(&gpu, None, true),
                        On::Scene(s) => super::after::reveal(&mut s.scene),
                    }
                    // (Settlers IV lifts the fog slowly)
                    p.run(3.5, size)?;
                }
                let session = p.on.session();
                let (m, seats, me) = (session.running(), table::people(session), session.player());
                let here: Vec<u8> = seats.iter().filter_map(|s| s.player).filter(|_| !session.is_replay()).collect();
                let names = table::names(session, &seats);
                let now = |here: &[u8], running| super::window::with_figures(m, super::window::standing(m, &names, here, running));
                let stand = if what == "after" {
                    let known = decided_now(now(&[me], false), me, words.next() == Some("won"));
                    let ended = Ended { mission: words.next().is_some() };
                    let text = words.collect::<Vec<_>>().join(" ");
                    let title = match &p.on {
                        On::Table(t) => t.title().to_string(),
                        On::Scene(s) => s.scene.flow.info.title.clone(),
                    };
                    (Some(ended), Outcome { rewatch: true, title, text, ..known })
                } else {
                    (None, Outcome { rewatch: session.is_replay(), ..now(&here, true) })
                };
                let who = if let On::Table(_) = p.on { aside::Who::Table(0) } else { aside::Who::View(0) };
                let (stand, figure) = match &mut p.on {
                    On::Table(_) => (stand, None),
                    // (whoever has asked for a good sees that)
                    On::Scene(s) => {
                        let figure = s.scene.ui.take_standing().then(|| s.scene.ui.take_asked_good()).flatten().map(crate::ui::goods::key);
                        ((stand.0, super::after::with_goods(stand.1, std::iter::once(&s.scene))), figure)
                    }
                };
                p.asides.ask_standing(who, stand, figure);
                p.go(FRAME, size)?;
                p.settle(size)?;
                p.shot(size, file)?;
            }
            "hover" | "drag" => {
                let p = played.as_mut().context("no match was played")?;
                let words: Vec<&str> = rest.split(' ').collect();
                let at = |n: usize| anyhow::Ok((words[n].parse::<f64>()? * f64::from(size.0), words[n + 1].parse::<f64>()? * f64::from(size.1)));
                ensure!(words.len() == if what == "drag" { 5 } else { 3 }, "where, and which file?");
                p.point(at(0)?);
                if what == "drag" {
                    p.press(true);
                    let (from, to) = (at(0)?, at(2)?);
                    for n in 1..=4 {
                        let part = f64::from(n) / 4.0;
                        p.point((from.0 + (to.0 - from.0) * part, from.1 + (to.1 - from.1) * part));
                        p.go(FRAME, size)?;
                    }
                    p.press(false);
                }
                p.go(0.2, size)?;
                p.settle(size)?;
                p.shot(size, words[words.len() - 1])?;
            }
            "looks" | "sizes" => {
                use crate::look_choice::{self, List};
                let p = played.as_mut().context("no match was played")?;
                let (rest, asks) = rest.strip_suffix(" ask").map_or((rest, false), |file| (file, true));
                let list = match (&p.on, what) {
                    (On::Table(t), "looks") => crate::pictures::of_match(t.session.running()).map(List::of_looks),
                    (On::Scene(s), "looks") => crate::pictures::of_four(&s.scene.session.running().games()).map(List::of_looks),
                    (On::Table(t), _) => Some(List::of_sizes(|x| t.size_at(x))),
                    (On::Scene(_), _) => Some(List::of_sizes(|x| crate::panel_size::of_four(size, x))),
                };
                let list = list.context("the key for it is off")?;
                println!("{list:?}");
                let game = matches!(&p.on, On::Scene(_)).then_some(GameId::S4);
                shot::render_to_png(&gpu, format, size, Path::new(rest), |view, w, x| {
                    match &mut p.on {
                        On::Table(t) => t.render(&gpu, view, (w, x)),
                        On::Scene(s) => s.render(&gpu, view, w, x),
                    }
                    look_choice::picture(&gpu, format, view, (w, x), list.clone(), asks, game);
                })?;
            }
            "settings" | "chains" | "help" | "commands" | "vote" => {
                let p = played.as_mut().context("no match was played")?;
                let mut words = rest.split(' ');
                let file = words.next().unwrap_or_default();
                let (parts, house): (Vec<&str>, Vec<&str>) = words.partition(|w| w.contains('/'));
                let part = parts.first().and_then(|p| p.split_once('/')).and_then(|(n, of)| Some((n.parse::<usize>().ok()?, of.parse().ok()?)));
                let part = part.and_then(|(n, of)| crate::split::rects(of, size.0, size.1).get(n.wrapping_sub(1)).copied());
                let part = part.unwrap_or_else(|| match &p.on {
                    On::Scene(s) if what == "help" && s.views.is_empty() && s.beside.is_none() => super::over::area(super::over::beside_panel(&s.scene.ui, size), size),
                    _ => [0, 0, size.0, size.1],
                });
                let asked = h.is_done() || h.below.is_none();
                if asked {
                    // (over a match the pages begin with this one, too)
                    h.open("start");
                }
                // (as if they asked at a panel on the left)
                let high = size.1 as f32;
                let beside = if house.contains(&"beside") { [0.0, high * 0.25, high * 0.195, high * 0.5] } else { [0.0; 4] };
                if what == "chains" && asked {
                    let all = super::chains::of_match(p.on.session().running(), 1);
                    h.over_match(Goal::Chains { all: all.into(), house: house.first().map(|&h| h.into()), part: super::over::WHOLE, beside }, super::over::first_game(p.on.session()));
                } else if what == "commands" && asked {
                    h.over_match(Goal::Commands(crate::typing::all(p.on.session())), super::over::first_game(p.on.session()));
                } else if what == "vote" && asked {
                    let me = p.on.session().player();
                    if p.on.session().running().may_ask_for_cheats(me) {
                        p.on.session_mut().command(me, wusel_match::Order::Cheat(wusel_match::cheats::Trick::Ask));
                        p.go(1.0, size)?;
                    }
                    let vote = crate::voting::now(p.on.session()).context("nobody has to be asked")?;
                    h.over_match(Goal::Vote(vote), super::over::first_game(p.on.session()));
                } else if what == "help" && asked {
                    let help = p.help(&gpu, format, size)?;
                    h.menu.world.options = super::gather::options();
                    let Goal::Help(mut help) = help else { bail!("no help") };
                    h.menu.world.lookup = help.question.take().map(|q| Box::new(q.read()));
                    h.over_match(Goal::Help(help), super::over::first_game(p.on.session()));
                } else if asked {
                    h.menu.world.may_give_up = super::over::givers(p.on.session(), &[]);
                    h.menu.world.players = super::cheating::players(p.on.session(), &table::people(p.on.session()), true);
                    crate::signals::set_people(match &p.on {
                        On::Table(t) => t.mates(),
                        On::Scene(s) => s.scene.mates(),
                    });
                    h.menu.world.options = super::gather::options();
                    h.menu.world.to_replay = again::can_go_back(p.on.session(), p.behind.as_deref());
                    h.over_match(Goal::Settings, super::over::first_game(p.on.session()));
                }
                // (in a match it is prepared in this look; here it changes to it)
                frames(&mut h, (part[2], part[3]), &mut begun, |_| true)?;
                frames(&mut h, (part[2], part[3]), &mut begun, |h| !h.is_drawing())?;
                h.take_fresh(&gpu, PATIENCE);
                p.cover(true, size)?;
                if let On::Table(t) = &mut p.on {
                    t.finish(&gpu);
                }
                shot::render_to_png(&gpu, format, size, Path::new(file), |view, w, x| {
                    match &mut p.on {
                        On::Table(t) => t.render(&gpu, view, (w, x)),
                        On::Scene(s) => s.render(&gpu, view, w, x),
                    }
                    h.render_in(&gpu, view, part);
                })?;
                p.cover(false, size)?;
            }
            "saves" | "leave" => {
                let p = played.as_mut().context("no match was played")?;
                let part = match &p.on {
                    On::Scene(s) if what == "saves" && s.views.is_empty() && s.beside.is_none() => super::over::beside_panel(&s.scene.ui, size),
                    _ => super::over::WHOLE,
                };
                let part = super::over::area(part, size);
                let theirs = (part[2], part[3]);
                if h.is_done() || h.below.is_none() {
                    let (session, title, saved) = match &p.on {
                        On::Table(t) => (&t.session, t.title.clone(), t.saved()),
                        On::Scene(s) => (&s.scene.session, s.scene.flow.info.title.clone(), s.scene.saved()),
                    };
                    let ago = second.split(' ').find_map(|n| n.parse::<i64>().ok()).map(|n| tr!("save-last", minutes = n));
                    let mut now = super::saving::of(session, title, saved);
                    let game = super::over::first_game(session);
                    let goal = if what == "saves" {
                        now.lost = ago.map_or(now.lost, |words| super::saving::with_loss(words, false));
                        Goal::Saves { load: second.contains("load") }
                    } else {
                        let q = super::saving::question(session, saved);
                        Goal::Leave { closing: false, save: q.save || ago.is_some(), note: ago.unwrap_or(q.note) }
                    };
                    let under = goal.under(game);
                    let ready = if what == "saves" { Home::prepare_saves(size, under) } else { Home::prepare_settings(size, under) };
                    h = Home::with(&gpu, format, theirs, false, ready)?;
                    h.open("start");
                    h.menu.world.saving = Some(now);
                    h.over_match(goal, game);
                }
                frames(&mut h, theirs, &mut begun, |_| true)?;
                frames(&mut h, theirs, &mut begun, |h| !h.is_drawing())?;
                h.take_fresh(&gpu, PATIENCE);
                if let On::Table(t) = &mut p.on {
                    t.finish(&gpu);
                }
                shot::render_to_png(&gpu, format, size, Path::new(first), |view, w, x| {
                    match &mut p.on {
                        On::Table(t) => t.render(&gpu, view, (w, x)),
                        On::Scene(s) => s.render(&gpu, view, w, x),
                    }
                    h.render_in(&gpu, view, part);
                })?;
            }
            "report" => {
                let picture = shot::pixels(&gpu, format, size, |view, w, x| match played.as_mut().map(|p| &mut p.on) {
                    Some(On::Table(t)) => t.render(&gpu, view, (w, x)),
                    Some(On::Scene(s)) => s.render(&gpu, view, w, x),
                    None => h.render(&gpu, view, (w, x)),
                })?;
                let playing = played.as_ref().map(|p| match &p.on {
                    On::Table(t) => reporting::of_table(t, None),
                    On::Scene(s) => reporting::of_scene(&s.scene, None),
                });
                let picture = Some(wusel_input::draw::Image { w: size.0, h: size.1, rgba: picture });
                let coming = crate::report::Raw { picture, playing, screen: (size, 1.0), ..Default::default() }.begin();
                match &played {
                    Some(p) => h.over_match(Goal::Report { coming, part: super::over::WHOLE }, super::over::first_game(p.on.session())),
                    None => h.open_report(coming),
                }
                frames(&mut h, size, &mut begun, |h| !h.menu.world.report.collecting)?;
                h.take_fresh(&gpu, PATIENCE);
                if !rest.is_empty() {
                    shot::render_to_png(&gpu, format, size, Path::new(rest), |view, w, x| {
                        match played.as_mut().map(|p| &mut p.on) {
                            Some(On::Table(t)) => t.render(&gpu, view, (w, x)),
                            Some(On::Scene(s)) => s.render(&gpu, view, w, x),
                            None => {}
                        }
                        match &played {
                            Some(_) => h.render_in(&gpu, view, [0, 0, w, x]),
                            None => h.render(&gpu, view, (w, x)),
                        }
                    })?;
                }
            }
            "save" => {
                let path = match &mut played.as_mut().context("no match was played")?.on {
                    On::Table(t) => t.save(rest)?,
                    On::Scene(s) => {
                        let path = savegame::path_of(rest, s.scene.session.running());
                        s.save(&path)?;
                        path
                    }
                };
                println!("saved: {}", path.display());
                kept = Some(path);
                // (in a window the pages are made anew after a match)
                h.menu.world.saves = super::gather::saves(&[]);
                super::gather::previews(&mut h.menu.world);
            }
            "result" => {
                let saved = savegame::load(kept.as_deref().filter(|_| rest == "saved").unwrap_or(Path::new(rest)), online::rulebook(false)?)?;
                let names = saved.people().into_iter().collect();
                let here: Vec<u8> = saved.people().into_iter().map(|p| p.0).collect();
                let known = super::window::with_figures(&saved.game, super::window::standing(&saved.game, &names, &here, false));
                let known = decided_now(known, here.first().copied().unwrap_or(1), true);
                h.result(Outcome { title: saved.desk.map.clone(), ..known }, None);
            }
            _ => bail!("no such step: {step}"),
        }
        // what a step has begun can be seen
        frames(&mut h, size, &mut begun, |_| true)?;
    }
    Ok(())
}

/// As if the match had just ended like this for player `own` and whoever is on their side.
fn decided_now(mut known: Outcome, own: u8, won: bool) -> Outcome {
    let now = known.seconds as u32;
    let team = known.players.iter().find(|c| c.number == own).map_or(0, |c| c.team);
    for c in &mut known.players {
        c.won = (c.number == own || team > 0 && c.team == team) == won;
        c.out = if c.won { None } else { c.out.or(Some(now)) };
    }
    known.players.sort_by_key(|c| !c.won);
    Outcome { won: Some(won), decided: Some(now), ..known }
}

/// `WUSEL_HASH_EVERY=<ticks>`: the state at those ticks, to compare the machines of a match.
#[derive(Default)]
struct Hashes {
    last: u32,
}

impl Hashes {
    fn print(&mut self, session: &Session) {
        let every: u32 = std::env::var("WUSEL_HASH_EVERY").ok().and_then(|v| v.parse().ok()).unwrap_or(0);
        let m = session.running();
        if every > 0 && m.tick() != self.last && m.tick() % every == 0 {
            println!("at tick {}: {:016x}", m.tick(), m.state_hash());
        }
        self.last = m.tick();
    }
}

/// Prints what is wrong with the pages; those a page opens in front of itself count as well.
fn check(h: &mut Home, size: (u32, u32), begun: &mut Vec<Act>, pages: &str) -> Result<()> {
    let some: Vec<&str> = pages.split_whitespace().collect();
    let all = wusel_menu::KINDS.into_iter().filter(|k| if some.is_empty() { *k != "mind" } else { some.contains(k) });
    for kind in all {
        h.open(kind);
        frames(h, size, begun, |_| true)?;
        println!("page {kind}: {}", h.menu.page());
        let mut wrong = h.ui.problems();
        for t in h.ui.texts() {
            if let Some(c) = t.text.chars().find(|c| h.ui.fonts().lacks(*c)) {
                wrong.push(format!("no font has {c:?}: {:?}", t.text));
            }
            // a text nobody has written shows as its name
            let name = |w: &str| w.len() > 5 && w.contains('-') && w.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-');
            if name(&t.text) && crate::tr::text(&t.text) == *t.text {
                wrong.push(format!("a missing text? {:?}", t.text));
            }
        }
        wrong.sort();
        wrong.dedup();
        for w in wrong {
            println!("wrong: {kind}: {w}");
        }
    }
    Ok(())
}

/// Somebody with a keyboard and a mouse in front of the map editor.
fn at_desk(h: &mut Home, size: (u32, u32), begun: &mut Vec<Act>, what: &str, rest: &str) -> Result<()> {
    use wusel_input::device::{EventKind, KEYBOARD, MOUSE, MouseButton};
    let clock = h.clock;
    let desk = h.desk().context("no map is open")?;
    let mut events = Vec::new();
    if what == "key" {
        let key = wusel_input::key::Key::from_name(rest).with_context(|| format!("no key {rest}"))?;
        events.extend([true, false].map(|down| (KEYBOARD, EventKind::Key { key, ch: key.us_char(), down, repeat: false })));
    } else {
        desk.interface().paint(clock);
        let (x, y) = match rest.split_once(' ') {
            Some((x, y)) => (x.parse::<f32>()? * size.0 as f32, y.parse::<f32>()? * size.1 as f32),
            None => desk.interface().rect(id(rest)).with_context(|| format!("{rest} is not there"))?.center(),
        };
        events.push((MOUSE, EventKind::Cursor { x, y, dx: 0.0, dy: 0.0 }));
        if what == "click" {
            events.extend([true, false].map(|down| (MOUSE, EventKind::Button { button: MouseButton::Left, down })));
        }
    }
    for (device, kind) in events {
        if let Some(desk) = h.desk() {
            desk.input.devices.window(device, kind);
        }
        begun.extend(h.frame(FRAME, size).into_iter().filter(|a| matches!(a, Act::Begin(_))));
    }
    Ok(())
}

/// What a window would have to wait for, without the card's own work.
fn times(h: &mut Home, gpu: &Gpu, format: wgpu::TextureFormat, size: (u32, u32), seconds: f32) -> Result<()> {
    let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("times"),
        size: wgpu::Extent3d { width: size.0, height: size.1, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    let view = texture.create_view(&Default::default());
    let begin = Instant::now();
    let mut all = Vec::new();
    while begin.elapsed().as_secs_f32() < seconds {
        let at = Instant::now();
        h.frame(FRAME, size);
        h.render(gpu, &view, size);
        all.push((at.elapsed().as_secs_f32() * 1000.0, begin.elapsed().as_secs_f32()));
        gpu.device.poll(wgpu::PollType::wait_indefinitely())?;
        std::thread::sleep(Duration::from_secs_f32(FRAME).saturating_sub(at.elapsed()));
    }
    all.sort_by(|a, b| a.0.total_cmp(&b.0));
    let part = |n: usize| all[(all.len() * n / 100).min(all.len() - 1)].0;
    println!("{} frames: middle {:.1} ms, 95 % below {:.1} ms", all.len(), part(50), part(95));
    for (ms, at) in all.iter().rev().take(5) {
        println!("  {ms:.1} ms after {at:.2} s");
    }
    Ok(())
}

/// Go on until something is as it should be, and then until the page stands
/// still.
fn frames(h: &mut Home, size: (u32, u32), begun: &mut Vec<Act>, done: impl Fn(&Home) -> bool) -> Result<()> {
    let started = Instant::now();
    let mut still = 0;
    while still < 40 && begun.is_empty() {
        ensure!(started.elapsed() < PATIENCE, "page {}: nothing comes of it", h.menu.page());
        for a in h.frame(FRAME, size) {
            match a {
                Act::Begin(_) | Act::Load(_) | Act::Watch(_) | Act::WatchFrom(..) | Act::Earlier(_) => begun.push(a),
                Act::Choose(what) => h.keep_question(what),
                Act::Help => h.menu.open_help(&mut h.ui),
                _ => {}
            }
        }
        let clock = h.clock;
        h.ui.paint(clock);
        h.lay_out_choosing();
        still = if still > 0 || done(h) { still + 1 } else { 0 };
        std::thread::sleep(Duration::from_millis(5));
    }
    done(h).then_some(()).or(begun.first().map(|_| ())).context("it did not stay so")
}
