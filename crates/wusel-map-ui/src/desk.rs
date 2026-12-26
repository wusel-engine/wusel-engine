// SPDX-License-Identifier: GPL-3.0-or-later

//! The open map in front of one person: devices in, pictures out.

use crate::{
    acts::Do,
    canvas::{
        Canvas, Moment,
        dots::{Dot, Dots, Form},
        pass, pass_on,
    },
    eye::{Eye, Sight, bounds},
    hand::{Hand, Heights, Kit},
    keep::{self, Done, Keeper, Study, Task},
    look::{Stock, owner_color},
    marks::{Pencil, Show},
    pages::Sheet,
    paper::{Paper, Pen},
    picked::{Picked, Site},
    script::Writing,
    words::{Names, Words},
};
use std::{
    collections::{BTreeMap, HashMap},
    path::PathBuf,
    rc::Rc,
    sync::Arc,
};
use wusel_gpu::Gpu;
use wusel_input::{
    action::{Action, Actions, Context},
    controls::Controls,
    defaults::{self, Profile},
    devices::Devices,
    draw::Image,
    feel::{self, Radial, Rect},
    hints::Hints,
    input::{self, Input, View},
    mapper::{Act, Phase},
    touch,
};
use wusel_map::{
    brush::{self, Brush},
    doc::{Document, Game, Layer, ThingKind},
    edit::{Changed, Editor},
    grid::Symmetry,
    houses::Houses,
    select::{self, Clip, Paste},
    tools::Tool,
};
use wusel_match::modes::Mode;
use wusel_ui::{
    draw::Pic,
    node::{Id, MONO},
    render::Renderer,
    screen::Screen,
    skin::Skin,
    text::Fonts,
    ui::{self, Ui},
};

/// Draws the land of a map; called again for another game or landscape.
pub type MakeCanvas = Box<dyn FnMut(&Document) -> Box<dyn Canvas>>;

/// How the mouse drags the map. A finger always pulls the land along.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Drag {
    /// The land follows the mouse; otherwise the view does.
    pub pulls: bool,
    /// No pointer is seen meanwhile.
    pub hides_pointer: bool,
}

#[derive(Clone, Copy)]
struct Grab {
    last: (f32, f32),
    /// Where it began.
    from: (f32, f32),
    finger: bool,
}

/// What the program around the editor brings.
pub struct With {
    /// Wrapped in `wusel_menu::usual::Usual`, as for the menu.
    pub skin: Rc<dyn Skin>,
    pub fonts: Fonts,
    /// Safe edges, millimetres, touch and the player's zoom; the size comes with every frame.
    pub screen: Screen,
    /// `en`, `de` … as in [`crate::TEXTS`].
    pub language: String,
    /// Names of buildings, settlers and goods in this language; `None`: the editor makes a word
    /// of the name itself.
    pub names: Names,
    /// Of the pictures `render` draws into.
    pub format: wgpu::TextureFormat,
    pub canvas: MakeCanvas,
    /// Where maps are saved that have no file yet.
    pub folder: PathBuf,
    /// Where copies go that nobody asked for; `None`: there are none.
    pub autosaves: Option<PathBuf>,
    /// Name of the player, for new maps.
    pub author: String,
    /// What people have changed about their keys.
    pub controls: Controls,
    pub profile: Profile,
    /// What a match says about buildings; without it they can be put anywhere.
    pub houses: Option<Arc<dyn Houses>>,
    /// As [`Desk::tools`] was the last time.
    pub tools: BTreeMap<String, i32>,
    /// No movements, only changes.
    pub calm: bool,
}

impl With {
    pub fn new(skin: Rc<dyn Skin>, format: wgpu::TextureFormat, canvas: impl FnMut(&Document) -> Box<dyn Canvas> + 'static) -> With {
        With {
            skin,
            fonts: Fonts::default(),
            screen: Screen::new(1280.0, 720.0),
            language: "en".into(),
            names: Rc::new(|_| None),
            format,
            canvas: Box::new(canvas),
            folder: PathBuf::from("."),
            autosaves: None,
            author: String::new(),
            controls: Controls::default(),
            profile: Profile::new(defaults::Game::S4),
            houses: None,
            tools: BTreeMap::new(),
            calm: false,
        }
    }
}

/// A map to try in a match.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Trial {
    /// The map in the format of its game.
    pub file: Vec<u8>,
    pub game: Game,
    pub title: String,
    /// Which player's start is nearest to what is seen, from 0: the best place for whoever tries.
    pub player: usize,
    /// Players who have nothing on the map yet, from 0. They stay out, or the match would be won
    /// before it begins.
    pub idle: Vec<usize>,
    /// The map's own script with the places it can name; the file may have no room for it.
    pub script: Option<Mode>,
}

/// What the program has to do.
#[derive(Clone, Debug, PartialEq)]
pub enum Out {
    /// Back to the menu. The map is saved, or the person has said that it need not be.
    Leave,
    Try(Trial),
    /// The working file has been written.
    Saved(PathBuf),
    /// The map as a file for the game itself.
    Exported(PathBuf),
    /// Put the code of a random map, with its sketch, where it can be pasted from.
    Code(Box<wusel_mapgen::Recipe>),
    /// The recipe is finished: whoever asked for it with [`Desk::begin_sketch`] goes on with it.
    Recipe(Box<wusel_mapgen::Recipe>),
    /// Show the maps, and give the chosen one to [`Desk::open`].
    Open,
    Fullscreen,
    Screenshot,
    /// Put the pointer of the system there.
    Pointer { x: f32, y: f32 },
    /// A sound of the skin, by name.
    Sound(String),
    /// A text for the clipboard.
    Copy(String),
    /// What is in the clipboard is wanted: give it to [`Desk::paste`].
    Paste,
}

/// What the button that is held does.
pub(crate) enum Doing {
    Nothing,
    /// The press belongs to the interface.
    Panel,
    /// Painting.
    Stroke { tool: Tool, brush: Brush, last: usize, seed: u64, next: f64 },
    /// A box from this point, or a choice if the pointer (there at first) stays where it is.
    Box(usize, (f32, f32)),
    /// The chosen thing goes along with the pointer, which was there at first.
    Carry((f32, f32)),
    Start(usize),
    /// An area with a name goes along with the pointer, its middle so far from it.
    Area { n: usize, by: wusel_map::grid::Hex },
    Mini,
    /// Drawing on the sheet.
    Pen,
}

pub struct Desk {
    pub(crate) ed: Editor,
    pub(crate) hand: Hand,
    pub(crate) words: Words,
    pub(crate) ui: Ui,
    skin: Rc<dyn Skin>,
    /// When the look wants to be drawn again by itself.
    lively: f64,
    /// Names of areas were over the land in the last picture.
    had_names: bool,
    pub input: Input,
    make_canvas: MakeCanvas,
    /// How many maps were open before this one.
    pub(crate) maps: usize,
    /// For random maps: the last one taken from the list.
    pub(crate) preset: usize,
    pub(crate) canvas: Box<dyn Canvas>,
    format: wgpu::TextureFormat,
    renderer: Option<Renderer>,
    dots: Option<Dots>,
    /// The same for what lies over the interface.
    over: Option<Dots>,
    /// Since the last picture, and since the last small map.
    changed: Changed,
    mini_old: bool,
    pub(crate) mini: Option<Pic>,
    mini_at: f64,
    highest: u16,

    pub(crate) file: Option<PathBuf>,
    /// The file for the game itself, once there is one.
    pub(crate) exported: Option<PathBuf>,
    /// The last time a script has gone with it.
    exported_script: bool,
    pub(crate) folder: PathBuf,
    autosaves: Option<PathBuf>,
    pub(crate) author: String,
    controls: Controls,
    profile: Profile,
    keeper: Keeper,
    /// The state of the map in the newest copy, and when that was.
    kept: (u64, f64),
    /// Leave as soon as it is saved.
    pub(crate) leaving: bool,
    pub(crate) study: Study,
    /// The state a study has been asked for.
    asked: u64,

    pub(crate) middle: (f32, f32),
    pub(crate) zoom: f32,
    pub(crate) size: (u32, u32),
    screen: Screen,
    pub(crate) now: f64,
    pub(crate) pointer: (f32, f32),
    /// The pointer has left the window.
    outside: bool,
    grab: Option<Grab>,
    drag: Drag,
    pub(crate) doing: Doing,
    /// Where the last stroke ended, for a line from there.
    pub(crate) last: Option<usize>,
    hints: Hints,
    pub(crate) wheel: Option<(Wheel, Radial)>,
    pub(crate) erasing: bool,

    pub(crate) shows: Vec<Show>,
    pub(crate) symmetry: Symmetry,
    pub(crate) selection: Vec<usize>,
    pub(crate) clip: Option<Clip>,
    pub(crate) pasting: bool,
    pub(crate) houses: Option<Arc<dyn Houses>>,
    /// What is chosen on the land.
    pub(crate) picked: Option<Picked>,
    /// And since when.
    pub(crate) picked_at: f64,
    /// The next press puts it down somewhere else.
    pub(crate) carry: bool,
    /// The slider that was pulled last, the state of the map it made, and when.
    pub(crate) tuned: Option<(String, u64, f64)>,
    pub(crate) site: Option<Site>,
    /// Somebody with a mouse is there: the page says what its buttons do.
    at_desk: bool,
    pub(crate) alarms: Vec<usize>,
    alarm_until: f64,

    // the interface
    pub(crate) fresh: bool,
    pub(crate) panel: bool,
    /// On a small screen: the open drawer.
    pub(crate) drawer: Option<Drawer>,
    pub(crate) sheets: Vec<Sheet>,
    pub(crate) acts: HashMap<Id, Do>,
    pub(crate) pics: HashMap<Pic, Small>,
    images: Vec<(Pic, Image)>,
    /// Somebody else has painted the interface since the last picture.
    stale: bool,
    /// What the interface knows already, with its size.
    given: HashMap<Pic, (u32, u32)>,
    pub(crate) search: String,
    /// The script, while somebody works on it.
    pub(crate) writing: Option<Writing>,
    pub(crate) texts_in: usize,
    pub(crate) new_size: (u16, u16),
    pub(crate) tiles: Tiles,
    pub(crate) recipe: Option<Box<wusel_mapgen::Recipe>>,
    pub(crate) made: Made,
    /// Maps to choose from, each with its seed.
    pub(crate) four: Vec<(String, Made)>,
    /// Which of them.
    pub(crate) chosen: usize,
    /// The sheet for a sketch, once there is one.
    pub(crate) paper: Option<Paper>,
    /// Where the map was looked at before the sheet came over it.
    map_view: ((f32, f32), f32),
    /// Whoever opened the sheet wants the recipe and no map.
    pub(crate) gives_recipe: bool,
    /// The map is tried as soon as it is made.
    pub(crate) plays: bool,
    pub(crate) recent: Recent,
    /// Of the list of problems: the one that is looked at.
    pub(crate) problem: usize,
    panels: Vec<wusel_ui::geom::Rect>,
    under: Option<usize>,
    pub(crate) out: Vec<Out>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Wheel {
    Tools,
    Kinds,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Drawer {
    Tools,
    Settings,
}

/// The random map that is being made.
#[derive(Default)]
pub(crate) struct Made {
    pub number: u64,
    pub picture: Option<Pic>,
    pub waits: bool,
    pub why: String,
    /// Of the picture.
    pub size: (f32, f32),
}

/// What was used last, for the panel.
#[derive(Default)]
pub(crate) struct Recent {
    pub grounds: Vec<u16>,
    pub stocks: Vec<Rc<Stock>>,
    pub things: Vec<String>,
}

/// What is chosen on the page of symmetries.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Tiles {
    pub across: u16,
    pub down: u16,
    pub mirrored: bool,
    /// Done to the whole map at once instead of kept while painting.
    pub once: bool,
}

impl Default for Tiles {
    fn default() -> Self {
        Tiles { across: 2, down: 2, mirrored: false, once: false }
    }
}

/// A small picture that is made when a page first shows it.
#[derive(Clone, Debug)]
pub(crate) enum Small {
    Patch([u8; 3]),
    /// Ground with a name the canvas may have a picture for.
    Ground(String, [u8; 3]),
    Coin([u8; 3]),
    /// The flag of a player (from 0), and whether it stands somewhere.
    Flag(usize, bool),
    /// Natural things: name of the picture, and what kind it is.
    Growth(String, wusel_map::names::ObjectKind),
    Thing(String),
    Pattern(wusel_map::doc::Game, Symmetry),
}

/// A world that Settlers I makes from a number cannot follow a sketch: then it is one of ours.
fn drawn(recipe: &mut wusel_mapgen::Recipe) {
    if recipe.is_world() {
        let usual = wusel_mapgen::Recipe::new(recipe.game(), "").get("style").cloned();
        if let Some(Err(e)) = usual.map(|style| recipe.set("style", style)) {
            log::warn!("sketch: {e}");
        }
    }
}

/// Seconds between copies that nobody asked for.
const AUTOSAVE: f64 = 45.0;

impl Desk {
    /// `file`: where the map comes from, if from the editor's own file.
    pub fn new(doc: Document, file: Option<PathBuf>, with: With) -> Desk {
        let With { skin, mut fonts, screen, language, names, format, mut canvas, folder, autosaves, author, controls, profile, houses, tools, calm } = with;
        let bindings = controls.bindings(profile, &Actions::new());
        let mut input = Input::new(Devices::simulated(), bindings, screen.touch);
        input.seats.single = true;
        input.player_mut(0).touch.mode = touch::Mode::Use;
        fonts.add(MONO, include_bytes!("../fonts/LiberationMono-Regular.ttf").as_slice());
        let mut ui = Ui::new(skin.clone(), fonts, screen);
        ui.language = language.clone();
        (ui.calm, ui.pointers, ui.pad_pointers) = (calm, true, true);
        ui.mouse_hints = !profile.paints;
        let made = canvas(&doc);
        let rest = if profile.paints { Kit::Ground } else { Kit::Select };
        let mut hand = Hand { rest, ..Hand::new(&doc) };
        hand.take_up(&doc, &tools);
        let mut desk = Desk {
            hand,
            ed: Editor::new(doc),
            words: Words::new(&language, names),
            ui,
            skin,
            had_names: false,
            lively: f64::INFINITY,
            input,
            make_canvas: canvas,
            maps: 0,
            preset: 0,
            canvas: made,
            format,
            renderer: None,
            dots: None,
            over: None,
            changed: Changed { whole: true, ..Changed::default() },
            mini_old: true,
            mini: None,
            mini_at: f64::NEG_INFINITY,
            highest: 0,
            file,
            exported: None,
            exported_script: false,
            folder,
            autosaves,
            author,
            controls,
            profile,
            keeper: Keeper::default(),
            kept: (0, 0.0),
            leaving: false,
            study: Study { state: u64::MAX, ..Study::default() },
            asked: u64::MAX,
            middle: (0.0, 0.0),
            zoom: 1.0,
            size: (screen.w as u32, screen.h as u32),
            screen,
            now: 0.0,
            pointer: (screen.w / 2.0, screen.h / 2.0),
            outside: false,
            grab: None,
            drag: Drag::default(),
            doing: Doing::Nothing,
            last: None,
            hints: Hints::None,
            wheel: None,
            erasing: false,
            shows: Vec::new(),
            symmetry: Symmetry::None,
            selection: Vec::new(),
            clip: None,
            pasting: false,
            houses,
            picked: None,
            picked_at: 0.0,
            carry: false,
            tuned: None,
            site: None,
            at_desk: false,
            alarms: Vec::new(),
            alarm_until: 0.0,
            fresh: true,
            panel: true,
            drawer: None,
            sheets: Vec::new(),
            acts: HashMap::new(),
            pics: HashMap::new(),
            images: Vec::new(),
            stale: false,
            given: HashMap::new(),
            search: String::new(),
            writing: None,
            texts_in: 0,
            new_size: (0, 0),
            tiles: Tiles::default(),
            recipe: None,
            made: Made::default(),
            four: Vec::new(),
            chosen: 0,
            paper: None,
            map_view: ((0.0, 0.0), 1.0),
            gives_recipe: false,
            plays: false,
            recent: Recent::default(),
            problem: 0,
            panels: Vec::new(),
            under: None,
            out: Vec::new(),
        };
        desk.begin();
        desk
    }

    /// Everything that depends on which map it is.
    fn begin(&mut self) {
        self.ui.done_word = self.words.say("map-done");
        self.kept = (self.ed.state(), self.now);
        self.changed = Changed { whole: true, ..Changed::default() };
        self.new_size = self.ed.doc().size();
        (self.selection, self.last, self.under, self.pasting) = (Vec::new(), None, None, false);
        (self.drawer, self.wheel, self.erasing) = (None, None, false);
        (self.picked, self.carry, self.tuned, self.site) = (None, false, None, None);
        self.hand.kit = self.hand.rest;
        self.alarms.clear();
        self.symmetry = Symmetry::None;
        self.doing = Doing::Nothing;
        self.recent = Recent::default();
        self.highest = self.ed.doc().layer(Layer::Height).iter().copied().max().unwrap_or(0);
        self.show_all();
        self.fresh = true;
        let page = self.land_page();
        if self.ui.page().is_none() { self.ui.open(page) } else { self.ui.set("land", page) }
    }

    /// Another map in the same window. The map before is gone: ask first (`is_saved`).
    pub fn open(&mut self, doc: Document, file: Option<PathBuf>) {
        self.close_all();
        // (or it would be kept in the other map)
        self.writing = None;
        self.canvas = (self.make_canvas)(&doc);
        // other pictures under the same names
        self.maps += 1;
        (self.paper, self.gives_recipe, self.plays) = (None, false, false);
        self.recipe = None;
        self.hand.fit(&doc);
        self.ed = Editor::new(doc);
        (self.file, self.exported, self.exported_script) = (file, None, false);
        self.begin();
    }

    /// The map was made just now and is in no file yet: ask before it is gone.
    pub fn set_unsaved(&mut self) {
        self.ed.set_unsaved();
    }

    /// The whole land in the picture, or as much as makes sense.
    pub(crate) fn show_all(&mut self) {
        let [l, t, r, b] = self.bounds();
        self.middle = ((l + r) / 2.0, (t + b) / 2.0);
        let (w, h) = (self.size.0 as f32, self.size.1 as f32);
        if self.on_paper() {
            // all of it, beside the tools and their panel
            let k = self.ui.measures().k;
            let (bars, rim) = if self.small() { (110.0 * k, 20.0 * k) } else { (620.0 * k, 90.0 * k) };
            self.zoom = self.limit(((w - bars) / (r - l)).min((h - rim) / (b - t)));
            self.middle.0 -= bars / 2.0 / self.zoom * 0.95;
            return;
        }
        self.zoom = self.limit((w / (r - l)).min(h / (b - t)).max(0.3));
    }

    /// What is worked on, map or sheet, at zoom 1: left, top, right, bottom.
    fn bounds(&self) -> [f32; 4] {
        match self.open_paper() {
            Some(p) => bounds(p.grid(), &p.measure()),
            None => bounds(self.ed.grid(), &self.canvas.measure()),
        }
    }

    fn limit(&self, zoom: f32) -> f32 {
        let z = if self.on_paper() { 0.2..=6.0 } else { self.canvas.zoom() };
        zoom.clamp(*z.start(), *z.end())
    }

    // ---- what the program tells ----

    pub fn doc(&self) -> &Document {
        self.ed.doc()
    }

    /// The point of the map under a pixel, by its number in the document's layers.
    pub fn point(&self, at: (f32, f32)) -> Option<usize> {
        self.sight().point(at)
    }

    /// Whether everything is in a file.
    pub fn is_saved(&self) -> bool {
        self.ed.is_saved() && !self.writing.as_ref().is_some_and(Writing::is_newer)
    }

    /// `paints`: the left button works at once, see [`Profile::paints`].
    pub fn set_controls(&mut self, controls: Controls, paints: bool) {
        self.profile.paints = paints;
        self.ui.mouse_hints = !paints;
        self.hand.rest = if paints { Kit::Ground } else { Kit::Select };
        self.input.player_mut(0).bindings = controls.bindings(self.profile, &Actions::new());
        self.controls = controls;
    }

    pub fn set_devices(&mut self, devices: Devices) {
        self.input.devices = devices;
    }

    /// The tool in the hand and how all of them are set, for the next map.
    pub fn tools(&self) -> BTreeMap<String, i32> {
        self.hand.kept()
    }

    pub fn take_devices(&mut self) -> Devices {
        std::mem::take(&mut self.input.devices)
    }

    /// Other safe edges, touch, or the player's zoom.
    pub fn set_screen(&mut self, screen: Screen) {
        self.screen = screen;
        self.fresh = true;
    }

    pub fn wear(&mut self, skin: Rc<dyn Skin>) {
        self.ui.wear(skin.clone());
        self.skin = skin;
        self.fresh = true;
    }

    pub fn speak(&mut self, language: &str, names: Names) {
        self.words = Words::new(language, names);
        self.ui.language = language.into();
        self.ui.done_word = self.words.say("map-done");
        self.fresh = true;
    }

    /// Something to read for a few seconds.
    pub fn message(&mut self, text: &str) {
        self.ui.notify(text, 4.0);
    }

    pub(crate) fn tell(&mut self, key: &str) {
        let text = self.words.say(key);
        self.message(&text);
    }

    pub fn window_event(&mut self, event: &winit::event::WindowEvent) {
        use winit::event::WindowEvent as E;
        match event {
            E::CursorLeft { .. } | E::Focused(false) => self.outside = true,
            E::CursorMoved { .. } => self.outside = false,
            _ => {}
        }
        self.input.devices.window_event(event);
    }

    pub fn device_event(&mut self, id: winit::event::DeviceId, event: &winit::event::DeviceEvent) {
        self.input.devices.device_event(id, event);
    }

    /// Text goes to the editor: the program's own keys have to wait.
    pub fn is_typing(&self) -> bool {
        self.ui.typing(0).is_some()
    }

    /// The field that the system's keyboard is for.
    pub fn wanted_entry(&self) -> Option<wusel_input::entry::Field> {
        self.ui.wanted_entry()
    }

    /// So many pixels at the lower edge of the window are under that keyboard.
    pub fn covered(&mut self, pixels: f32) {
        self.ui.covered(pixels);
    }

    /// How large the pointer is, times the usual.
    pub fn set_pointer_size(&mut self, size: f32) {
        self.ui.pointer_size = size;
    }

    pub fn set_drag(&mut self, drag: Drag) {
        self.drag = drag;
    }

    /// Where the hand with the mouse began to drag the map, if it does: the pointer has to stay
    /// there.
    pub fn holds_pointer(&self) -> Option<(f32, f32)> {
        self.grab.filter(|g| !g.finger).map(|g| g.from)
    }

    /// The editor draws the pointer itself, in the look of the menu.
    pub fn hides_pointer(&self) -> bool {
        !self.outside
    }

    // ---- places ----

    pub(crate) fn sight(&self) -> Sight<'_> {
        let eye = Eye { middle: self.middle, zoom: self.zoom, size: self.size };
        Sight { doc: self.ed.doc(), grid: *self.ed.grid(), measure: self.canvas.measure(), eye, highest: self.highest }
    }

    /// The point under the pointer, if the land is there.
    pub(crate) fn under(&self) -> Option<usize> {
        (!self.outside && !self.on_panel()).then(|| self.sight().point(self.pointer)).flatten()
    }

    /// The pointer is over a part of the interface.
    pub(crate) fn on_panel(&self) -> bool {
        self.panels.iter().any(|p| p.contains(self.pointer.0, self.pointer.1))
    }

    /// Put a point into the middle of the picture.
    pub(crate) fn go_to(&mut self, i: usize) {
        let g = *self.ed.grid();
        if i < g.len() {
            self.middle = self.canvas.measure().flat(g.hex(i));
            self.zoom = self.zoom.max(self.limit(1.0).min(24.0 / self.canvas.measure().across));
        }
    }

    pub(crate) fn alarm(&mut self, places: &[usize]) {
        self.alarms = places.iter().copied().take(200).collect();
        self.alarm_until = self.now + 12.0;
        if let Some(i) = places.first() {
            self.go_to(*i);
        }
    }

    /// A small screen, or fingers: one drawer at a time instead of a panel.
    pub(crate) fn small(&self) -> bool {
        let r = self.ui.room();
        r.h < 680.0 || r.w < 1100.0 || r.finger > 90.0
    }

    fn view(&mut self, size: (u32, u32)) {
        let size = (size.0.max(1), size.1.max(1));
        let screen = Screen { w: size.0 as f32, h: size.1 as f32, ..self.screen };
        if screen != self.ui.screen() {
            let first = self.now < 0.2;
            self.size = size;
            self.ui.set_screen(screen);
            self.fresh = true;
            if first {
                self.show_all();
            }
        }
    }

    // ---- every picture ----

    /// Takes in what happened since the last picture. `size`: of the window, in pixels.
    pub fn frame(&mut self, dt: f32, size: (u32, u32)) -> Vec<Out> {
        self.now += f64::from(dt.clamp(0.0, 1.0));
        self.view(size);
        self.answers();
        self.panels = self.ui.panels();
        self.take_input(dt.clamp(0.0, 0.1));
        self.leave_script();
        self.check_script();
        self.fit_script();
        self.go_on();
        self.follow_changes();
        self.keep_safe();
        self.renew();
        let sounds = self.ui.take_sounds();
        self.out.extend(sounds.into_iter().map(|s| Out::Sound(s.1)));
        std::mem::take(&mut self.out)
    }

    fn contexts(&self) -> Vec<Context> {
        if self.wheel.is_some() {
            vec![Context::Radial, Context::Editor, Context::Global]
        } else if self.writes() {
            vec![Context::Text, Context::Menu, Context::Global]
        } else if !self.sheets.is_empty() || self.is_typing() {
            self.ui.contexts(0)
        } else {
            vec![Context::Editor, Context::Global]
        }
    }

    fn take_input(&mut self, dt: f32) {
        let view = View {
            rect: Rect::new(0.0, 0.0, self.size.0 as f32, self.size.1 as f32),
            contexts: self.contexts(),
            targets: self.panels.iter().filter(|p| p.w * p.h < self.size.0 as f32 * self.size.1 as f32 * 0.5).map(|p| (*p).into()).collect(),
        };
        let looks = !self.profile.paints && self.hand.kit == Kit::Select && !self.pasting && !self.carry && !self.on_paper();
        let touch = &mut self.input.player_mut(0).touch;
        touch.mode = if self.erasing {
            touch::Mode::Erase
        } else if looks {
            // one finger moves the map while there is nothing in the hand
            touch::Mode::MoveMap
        } else {
            touch::Mode::Use
        };
        touch.panels = self.panels.iter().map(|p| [p.x, p.y, p.right(), p.bottom()]).collect();
        self.input.writes = self.writes();
        let out = self.input.update(self.now, &[view]);
        self.ui.sense(&self.input);
        let at_desk = !self.screen.touch && self.input.mouse_hint(0, Context::Editor, Action::Paint).is_some();
        self.fresh |= std::mem::replace(&mut self.at_desk, at_desk) != at_desk;
        for (_, o) in out.into_iter().filter(|o| o.0 == 0) {
            self.take(&o);
        }
        if self.wheel.is_some() {
            self.point_wheel();
        } else {
            self.glide(dt);
        }
        for e in self.ui.tick(self.now) {
            self.event(&e);
        }
    }

    fn take(&mut self, o: &input::Out) {
        match o {
            input::Out::Pointer { x, y, warp } => {
                self.outside = false;
                if let Some(g) = &mut self.grab {
                    let way = if g.finger || self.drag.pulls { -1.0 } else { 1.0 };
                    self.middle.0 += way * (x - g.last.0) / self.zoom;
                    self.middle.1 += way * (y - g.last.1) / self.zoom;
                    g.last = (*x, *y);
                    let stands = !g.finger;
                    self.stay();
                    if stands {
                        // the pointer stays where the hand began
                        return;
                    }
                }
                self.pointer = (*x, *y);
                if *warp {
                    self.out.push(Out::Pointer { x: *x, y: *y });
                }
                if let Doing::Mini = self.doing {
                    self.look_at_mini();
                }
                if !matches!(self.doing, Doing::Stroke { .. } | Doing::Box(..) | Doing::Carry(_) | Doing::Start(_) | Doing::Area { .. } | Doing::Pen) {
                    self.ui.take(0, o);
                }
            }
            input::Out::Act(a) if a.context == Context::Editor => self.act(a),
            input::Out::Act(a) if a.context == Context::Radial => self.act_wheel(a),
            input::Out::Act(a) if a.context == Context::Global => match (a.action, a.phase) {
                (Action::Fullscreen, Phase::Down) => self.out.push(Out::Fullscreen),
                (Action::Screenshot, Phase::Down) => self.out.push(Out::Screenshot),
                _ => {}
            },
            input::Out::Key { key, ch, mods } => self.key_in_script(*key, *ch, *mods),
            input::Out::Text(t) if self.writes() => self.write_in_script(t),
            input::Out::Hints(h) => {
                self.hints = *h;
                self.fresh = true;
                self.ui.take(0, o);
            }
            _ => self.ui.take(0, o),
        }
    }

    /// Somebody with a mouse, who wants to know what its buttons do.
    pub(crate) fn uses_mouse(&self) -> bool {
        self.at_desk && !self.uses_pad() && !self.profile.paints
    }

    pub(crate) fn uses_pad(&self) -> bool {
        matches!(self.hints, Hints::Pad(_))
    }

    pub(crate) fn rumble(&mut self, r: wusel_input::devices::Rumble) {
        self.input.rumble(0, r);
    }

    /// The same press for the interface: whatever paints on the land clicks on a panel.
    fn click(&mut self, action: Action, phase: Phase, amount: f32) {
        self.ui.take(0, &input::Out::Act(Act { context: Context::Menu, action, phase, amount }));
    }

    fn act(&mut self, a: &Act) {
        use Action as A;
        let down = a.phase == Phase::Down;
        let again = matches!(a.phase, Phase::Down | Phase::Repeat | Phase::Step);
        let steps = if a.phase == Phase::Step { a.amount.round().max(1.0) as i32 } else { 1 };
        match a.action {
            A::Paint | A::Erase if down => {
                if self.on_panel() {
                    let mini = self.ui.rect(wusel_ui::node::id("mini"));
                    if a.action == A::Paint && !self.on_paper() && mini.is_some_and(|r| r.contains(self.pointer.0, self.pointer.1)) {
                        self.doing = Doing::Mini;
                        return self.look_at_mini();
                    }
                    if a.action == A::Paint {
                        self.doing = Doing::Panel;
                    }
                    return self.click(if a.action == A::Paint { A::Click } else { A::RightClick }, Phase::Down, 1.0);
                }
                self.finish();
                // a drawer over the land goes away by itself
                if self.drawer.take().is_some() {
                    self.fresh = true;
                }
                let other = (a.action == A::Erase) != (self.erasing && !matches!(self.input.player(0).touch.mode, touch::Mode::Erase));
                self.press(other);
            }
            A::Paint | A::Erase if a.phase == Phase::Up => {
                if let Doing::Panel = self.doing {
                    self.doing = Doing::Nothing;
                    return self.click(A::Click, Phase::Up, 0.0);
                }
                self.release();
            }
            A::PaintLine if down => self.line(),
            A::DropTool if down => {
                if self.on_panel() {
                    return self.click(A::RightClick, Phase::Down, 1.0);
                }
                self.put_away();
                self.fresh = true;
            }
            A::DragMap => {
                let finger = !self.input.player(0).touch.idle();
                let starts = down && !self.on_panel();
                self.grab = starts.then_some(Grab { last: self.pointer, from: self.pointer, finger });
                self.ui.pointers = self.grab.is_none() || finger || !self.drag.hides_pointer;
            }
            A::ZoomIn | A::ZoomOut if a.phase == Phase::Step => {
                if self.on_panel() {
                    return self.click(if a.action == A::ZoomIn { A::ListUp } else { A::ListDown }, Phase::Step, a.amount);
                }
                self.zoom_by(if a.action == A::ZoomIn { a.amount } else { -a.amount }, self.pointer);
            }
            A::ZoomReset if down => self.zoom = self.limit(1.0),
            A::Pick if down && !self.on_panel() => self.pick(),
            A::BrushBigger | A::BrushSmaller if again => {
                let by = if a.action == A::BrushBigger { steps } else { -steps };
                match &mut self.paper {
                    Some(p) if p.open => p.wide = (p.wide + by).clamp(1, crate::paper::WIDEST),
                    _ if self.pasting => self.turn_clip(by),
                    _ => self.hand.resize(by),
                }
                self.fit_area();
                self.fresh = true;
            }
            A::Stronger | A::Weaker if again => {
                let by = if a.action == A::Stronger { steps } else { -steps };
                let doc = self.ed.doc();
                self.hand.strengthen(doc, by);
                self.fresh = true;
            }
            A::ToolWheel | A::TerrainWheel if down => {
                self.finish();
                self.open_wheel(if a.action == A::ToolWheel { Wheel::Tools } else { Wheel::Kinds });
            }
            A::ToolWheel | A::TerrainWheel if a.phase == Phase::Up => self.close_wheel(true),
            A::NextTool | A::PreviousTool if down && self.on_paper() => {
                let n = self.open_paper().map_or(0, |p| p.pen as usize);
                let by = if a.action == A::NextTool { 1 } else { Pen::ALL.len() - 1 };
                self.run(Do::Pen(Pen::ALL[(n + by) % Pen::ALL.len()]));
            }
            A::Tool(n) if down && self.on_paper() => {
                if let Some(p) = Pen::ALL.get(usize::from(n).wrapping_sub(1)) {
                    self.run(Do::Pen(*p));
                }
            }
            // these are about the map below
            A::Search | A::Copy | A::Cut | A::Paste | A::DeleteSelected | A::SelectAll | A::Layers | A::CheckMap | A::TryMap
                if self.on_paper() => {}
            A::NextTool | A::PreviousTool if down => {
                let all = Kit::of(self.ed.doc().ground());
                let n = all.iter().position(|k| *k == self.hand.kit).unwrap_or(0);
                let by = if a.action == A::NextTool { 1 } else { all.len() - 1 };
                self.choose_kit(all[(n + by) % all.len()]);
            }
            A::Tool(n) if down => {
                // the same number in every game, whatever it has
                if let Some(k) = Kit::of(self.ed.doc().ground()).into_iter().find(|k| k.number() == n) {
                    self.choose_kit(k);
                }
            }
            A::Undo if again => self.run(Do::Undo),
            A::Redo if again => self.run(Do::Redo),
            A::Search if down => self.run(Do::More),
            A::Copy if down => self.run(Do::Copy),
            A::Cut if down => self.run(Do::Cut),
            A::Paste if down => self.run(Do::Paste),
            A::DeleteSelected if down => self.run(Do::Delete),
            A::SelectAll if down => self.run(Do::SelectAll),
            A::Layers if down => self.run(Do::Layers),
            A::CheckMap if down => self.run(Do::Tab(crate::pages::CHECK)),
            A::TryMap if down => self.run(Do::Try),
            A::SaveMap if down => self.run(Do::Save),
            A::OpenMap if down => self.run(Do::Open),
            A::GameMenu if down => self.run(Do::Menu),
            A::Cancel if down => self.cancel(),
            _ => {}
        }
    }

    /// Esc: end the smallest thing that is going on, or show the menu.
    fn cancel(&mut self) {
        if !self.put_away() {
            self.run(Do::Menu);
        }
        self.fresh = true;
    }

    /// Ends the smallest thing that is going on: what the button does now, then the tool, then
    /// what is chosen. `false`: there was nothing.
    fn put_away(&mut self) -> bool {
        if !matches!(self.doing, Doing::Nothing | Doing::Panel) {
            self.ed.abort();
            if let Some(p) = &mut self.paper {
                p.cancel();
            }
            self.doing = Doing::Nothing;
            return true;
        }
        if self.drawer.take().is_some() || std::mem::take(&mut self.pasting) || std::mem::take(&mut self.carry) {
            return true;
        }
        if self.on_paper() {
            return false;
        }
        if self.hand.rest == Kit::Select && self.hand.kit != Kit::Select {
            self.choose_kit(Kit::Select);
            return true;
        }
        self.picked.take().is_some() || !std::mem::take(&mut self.selection).is_empty()
    }

    // ---- the view ----

    fn zoom_by(&mut self, steps: f32, at: (f32, f32)) {
        let before = self.sight().eye.to_land(at);
        self.zoom = self.limit(self.zoom * 1.15f32.powf(steps));
        let after = self.sight().eye.to_land(at);
        self.middle.0 += before.0 - after.0;
        self.middle.1 += before.1 - after.1;
        self.stay();
    }

    fn glide(&mut self, dt: f32) {
        if !self.sheets.is_empty() || self.is_typing() {
            return;
        }
        let (mut x, mut y) = self.input.scroll(0);
        let (w, h) = (self.size.0 as f32, self.size.1 as f32);
        // the pointer at the edge of the screen, but not a finger and not on its way to a panel
        let free = !self.outside && !self.screen.touch && !self.uses_pad() && self.input.player(0).touch.idle();
        if free && !self.on_panel() && self.now > 1.0 {
            let (px, py) = self.pointer;
            x += f32::from(u8::from(px >= w - 2.0)) - f32::from(u8::from(px <= 1.0));
            y += f32::from(u8::from(py >= h - 2.0)) - f32::from(u8::from(py <= 1.0));
        }
        if x != 0.0 || y != 0.0 {
            let speed = h.max(600.0) * 0.9 * dt / self.zoom;
            self.middle.0 += x.clamp(-1.0, 1.0) * speed;
            self.middle.1 += y.clamp(-1.0, 1.0) * speed;
            self.stay();
        }
        let z = self.input.zoom(0);
        if z != 0.0 {
            self.zoom_by(z * dt * 9.0, self.pointer);
        }
    }

    /// The land cannot be lost out of sight; one without an edge begins again.
    fn stay(&mut self) {
        let [l, t, r, b] = self.bounds();
        if self.ed.grid().wraps && !self.on_paper() {
            let m = self.canvas.measure();
            // below the last row a slanted map goes on farther to the side
            let times = self.middle.1.div_euclid(b - t);
            let aside = if self.ed.doc().ground().is_slanted() { times * (b - t) / m.down / 2.0 * m.across } else { 0.0 };
            self.middle = ((self.middle.0 + aside).rem_euclid(r - l), self.middle.1.rem_euclid(b - t));
        } else {
            self.middle = (self.middle.0.clamp(l, r), self.middle.1.clamp(t, b));
        }
    }

    /// Where the small map is pressed goes into the middle.
    fn look_at_mini(&mut self) {
        let Some(r) = self.ui.rect(wusel_ui::node::id("mini")) else { return };
        let part = |v: f32, from: f32, size: f32| ((v - from) / size.max(1.0)).clamp(0.0, 1.0);
        let (x, y) = (part(self.pointer.0, r.x, r.w), part(self.pointer.1, r.y, r.h));
        let [l, t, right, b] = bounds(self.ed.grid(), &self.canvas.measure());
        self.middle = (l + (right - l) * x, t + (b - t) * y);
        self.stay();
    }

    // ---- painting ----

    pub(crate) fn seed(&self) -> u64 {
        (self.now * 1000.0) as u64 ^ self.ed.state().wrapping_mul(0x9E37_79B9)
    }

    /// The button goes down on the land.
    fn press(&mut self, other: bool) {
        if self.on_paper() {
            let at = self.spot();
            if let Some(p) = &mut self.paper {
                p.press(at, other);
                self.doing = Doing::Pen;
            }
            return;
        }
        let Some(at) = self.sight().point(self.pointer) else { return };
        if self.pasting {
            return if other { self.cancel() } else { self.put_down(at) };
        }
        if self.carry && !other {
            return self.move_to(at);
        }
        let kit = self.hand.kit;
        match kit {
            Kit::Starts => {
                let near = self.start_near(at, 4);
                if other {
                    if let Some(p) = near {
                        self.ed.edit_info("start", |i| i.players[p].start = None);
                    }
                    return;
                }
                if let Some(p) = near {
                    self.hand.player = p;
                }
                self.doing = Doing::Start(self.hand.player);
                self.fresh = true;
            }
            Kit::Things if other => {
                // (what else stands there is not meant)
                let (rules, kind, before) = (self.rules(), self.hand.thing_kind(), self.ed.state());
                let doc = self.ed.doc();
                let there = self.thing_of(at, Some(kind)).map(|n| &doc.things()[n]);
                let at = there.and_then(|t| doc.grid().index(t.x, t.y)).unwrap_or(at);
                self.ed.erase_things(rules.as_deref(), at, 0, kind);
                if self.ed.state() == before {
                    self.refused("map-none-here");
                }
            }
            Kit::Things => self.place_thing(at),
            Kit::Select if other => {
                (self.picked, self.carry) = (None, false);
                self.selection.clear();
                self.fresh = true;
            }
            // what is chosen already can be pulled to another place
            Kit::Select if self.is_picked(at) => self.doing = Doing::Carry(self.pointer),
            Kit::Select => self.doing = Doing::Box(at, self.pointer),
            Kit::Areas if self.names_areas() => self.press_area(at, other),
            _ => {
                if kit == Kit::Height && self.hand.heights == Heights::Level && self.hand.from_start {
                    self.hand.level = self.ed.doc().get(Layer::Height, at).into();
                }
                let Some(tool) = self.hand.tool(self.ed.doc(), other) else { return };
                let seed = self.seed();
                if self.hand.flood && matches!(kit, Kit::Ground | Kit::Nature) {
                    let doc = self.ed.doc();
                    let ground = doc.get(Layer::Ground, at);
                    let cells = brush::flood(self.ed.grid(), at, |i| doc.get(Layer::Ground, i) == ground);
                    let density = if kit == Kit::Nature { self.hand.brush().density } else { 100 };
                    let done = self.ed.fill(&tool, &cells, density, seed);
                    return self.worked(done);
                }
                let brush = Brush { radius: self.hand.radius(), ..*self.hand.brush() };
                self.ed.begin(tool.label());
                let done = self.ed.stroke(&tool, &brush, at, at, seed);
                self.worked(done);
                self.last = Some(at);
                self.doing = Doing::Stroke { tool, brush, last: at, seed, next: self.now + 0.25 };
            }
        }
    }

    pub(crate) fn worked(&mut self, done: wusel_map::Result<()>) {
        if let Err(e) = done {
            log::warn!("map editor: {e}");
            self.tell("map-cannot");
            self.rumble(feel::REFUSED);
        }
    }

    /// Why a tool has changed nothing, if it is the ground's fault.
    fn explain(&mut self, tool: &Tool, at: usize) {
        let why = match tool {
            Tool::Resource(Some(kind), _) if !self.ed.resource_fits(at, *kind) => "map-no-place-resource",
            Tool::Objects { mix, fitting: true, .. } if mix.iter().all(|m| !self.ed.object_fits(at, &m.0)) => "map-no-place-plant",
            _ => return,
        };
        self.refused(why);
    }

    /// While the button is held.
    fn go_on(&mut self) {
        if let Doing::Pen = self.doing {
            let at = self.spot();
            if let Some(p) = &mut self.paper {
                p.go_on(at);
            }
            return;
        }
        let under = self.sight().point(self.pointer);
        match &mut self.doing {
            Doing::Stroke { tool, brush, last, seed, next } => {
                let Some(at) = under else { return };
                let from = *last;
                if self.hand.repeats() {
                    // what adds up works by the clock, or it would depend on how fast somebody
                    // moves and how many pictures there are in a second
                    if self.now < *next {
                        return;
                    }
                    *next = self.now + 0.12;
                } else if at == from {
                    return;
                }
                *last = at;
                self.last = Some(at);
                let (tool, brush, seed) = (tool.clone(), *brush, *seed);
                let done = self.ed.stroke(&tool, &brush, from, at, seed);
                self.worked(done);
            }
            Doing::Box(from, first) => {
                let (from, first) = (*from, *first);
                if self.is_pulled(first) {
                    let to = self.sight().nearest(self.pointer);
                    self.selection = select::rectangle(self.ed.grid(), from, to);
                }
            }
            _ => {}
        }
    }

    /// The pointer has gone farther than a hand that only presses.
    fn is_pulled(&self, first: (f32, f32)) -> bool {
        (self.pointer.0 - first.0).hypot(self.pointer.1 - first.1) > self.ui.measures().k * 8.0
    }

    /// The button goes up.
    fn release(&mut self) {
        match std::mem::replace(&mut self.doing, Doing::Nothing) {
            Doing::Stroke { tool, last, .. } => {
                if !self.ed.commit() {
                    self.explain(&tool, last);
                }
            }
            Doing::Pen => {
                let at = self.spot();
                if let Some(p) = &mut self.paper {
                    p.release(at);
                }
                self.drew();
            }
            Doing::Box(from, first) if self.is_pulled(first) => {
                let to = self.sight().nearest(self.pointer);
                self.selection = select::rectangle(self.ed.grid(), from, to);
                self.picked = None;
                self.fresh = true;
            }
            Doing::Box(at, _) => self.choose_at(at),
            Doing::Carry(first) if self.is_pulled(first) => {
                if let Some(at) = self.sight().point(self.pointer) {
                    self.move_to(at);
                }
            }
            // pressed again without pulling it: what else is there
            Doing::Carry(_) => {
                if let Some(at) = self.sight().point(self.pointer) {
                    self.choose_at(at);
                }
            }
            Doing::Start(p) => {
                let Some(at) = self.sight().point(self.pointer) else { return };
                self.put_start(p, at);
                self.hand.player = self.next_start(p);
            }
            Doing::Area { n, by } => self.drop_area(n, by),
            _ => {}
        }
    }

    /// The player whose start is next after that of `p`: the first without a place.
    pub(crate) fn next_start(&self, p: usize) -> usize {
        self.ed.doc().info().players.iter().position(|p| p.start.is_none()).unwrap_or(p)
    }

    pub(crate) fn put_start(&mut self, p: usize, at: usize) {
        let done = self.ed.place_start(p, at);
        self.worked(done);
        self.rumble(feel::DONE);
        if self.ed.doc().ground().has_rings() && wusel_map::check::start_fits(self.ed.doc(), at) == Some(false) {
            self.tell("map-start-bad");
        }
        self.fresh = true;
    }

    /// Whatever is going on ends as it is.
    pub(crate) fn finish(&mut self) {
        self.release();
        (self.grab, self.ui.pointers) = (None, true);
        while self.ed.is_open() {
            self.ed.commit();
        }
    }

    fn line(&mut self) {
        if self.on_paper() {
            let at = self.spot();
            if !self.outside && !self.on_panel() && self.paper.as_mut().is_some_and(|p| p.line(at)) {
                self.drew();
            }
            return;
        }
        let (Some(at), false) = (self.under(), self.pasting || self.carry) else { return };
        self.finish();
        let from = self.last.unwrap_or(at);
        if let Some(tool) = self.hand.tool(self.ed.doc(), false) {
            let brush = Brush { radius: self.hand.radius(), ..*self.hand.brush() };
            let seed = self.seed();
            let done = self.ed.stroke(&tool, &brush, from, at, seed);
            self.worked(done);
        }
        self.last = Some(at);
    }

    pub(crate) fn start_near(&self, at: usize, reach: i32) -> Option<usize> {
        let g = self.ed.grid();
        let all = self.ed.doc().info().players.iter().enumerate();
        let far = all.filter_map(|(n, p)| Some((g.distance(at, p.start.and_then(|(x, y)| g.index(x, y))?), n)));
        far.filter(|d| d.0 <= reach).min().map(|d| d.1)
    }

    pub(crate) fn how(&self) -> Paste {
        let h = &self.hand;
        Paste { what: h.what, turns: h.turns, mirrored: h.mirrored, follow: h.follow }
    }

    fn put_down(&mut self, at: usize) {
        if let Some(c) = self.clip.take() {
            let done = self.ed.paste(&c, at, &self.how());
            self.clip = Some(c);
            self.worked(done);
            self.rumble(feel::DONE);
        }
    }

    pub(crate) fn turn_clip(&mut self, by: i32) {
        self.hand.turns = (i32::from(self.hand.turns) + by).rem_euclid(6) as u8;
        self.fresh = true;
    }

    // ---- wheels ----

    fn wheel_len(&mut self, w: Wheel) -> usize {
        match w {
            Wheel::Tools if self.on_paper() => Pen::ALL.len(),
            Wheel::Kinds if self.on_paper() => self.paints().len(),
            Wheel::Tools => Kit::of(self.ed.doc().ground()).len(),
            Wheel::Kinds => self.kinds(10).len().max(1),
        }
    }

    fn open_wheel(&mut self, w: Wheel) {
        let n = self.wheel_len(w);
        self.wheel = Some((w, Radial::new(n, 1)));
        self.fresh = true;
    }

    fn point_wheel(&mut self) {
        let (x, y) = self.input.wheel(0);
        // with a mouse the wheel is around the middle of the screen
        let (dx, dy) = (self.pointer.0 - self.size.0 as f32 / 2.0, self.pointer.1 - self.size.1 as f32 / 2.0);
        let reach = self.size.1 as f32 * 0.3;
        let mouse = !self.uses_pad() && dx.hypot(dy) > reach * 0.3;
        let (x, y) = if x == 0.0 && y == 0.0 && mouse { (dx / reach, dy / reach) } else { (x, y) };
        if let Some((_, r)) = &mut self.wheel {
            let before = r.chosen();
            if r.point(x, y, self.now) != before {
                self.fresh = true;
                self.rumble(feel::TICK);
            }
        }
    }

    fn act_wheel(&mut self, a: &Act) {
        match (a.action, a.phase) {
            (Action::Confirm, Phase::Down) => self.close_wheel(true),
            (Action::Cancel, Phase::Down) => self.close_wheel(false),
            _ => {}
        }
    }

    fn close_wheel(&mut self, take: bool) {
        let Some((w, r)) = self.wheel.take() else { return };
        self.fresh = true;
        if let (true, Some((_, n))) = (take, r.chosen()) {
            match w {
                Wheel::Tools if self.on_paper() => self.run(Do::Pen(Pen::ALL[n.min(Pen::ALL.len() - 1)])),
                Wheel::Kinds if self.on_paper() => {
                    if let Some(p) = self.paints().get(n) {
                        self.run(Do::Paint(*p));
                    }
                }
                Wheel::Tools => {
                    if let Some(k) = Kit::of(self.ed.doc().ground()).get(n) {
                        self.choose_kit(*k);
                    }
                }
                Wheel::Kinds => {
                    if let Some(d) = self.kinds(10).get(n).map(|i| i.1.clone()) {
                        self.run(d);
                    }
                }
            }
        }
    }

    pub(crate) fn choose_kit(&mut self, k: Kit) {
        self.finish();
        self.hand.kit = k;
        (self.pasting, self.carry, self.picked) = (false, false, None);
        if k == Kit::Select {
            self.erasing = false;
        }
        self.fresh = true;
        self.rumble(feel::TICK);
        // fingers have no line that says what they do now
        if self.screen.touch && !self.uses_pad() && !self.profile.paints {
            self.tell(if k == Kit::Select { "map-finger-looks" } else { "map-finger-works" });
        }
    }

    // ---- what follows ----

    fn follow_changes(&mut self) {
        let c = self.ed.take_changes();
        if !c.is_empty() {
            if c.has(Layer::Height) {
                self.highest = self.ed.doc().layer(Layer::Height).iter().copied().max().unwrap_or(0);
            }
            if c.info || c.things || c.whole {
                self.refind();
                self.fresh = true;
            }
            // the panel shows what is there
            self.fresh |= self.picked.is_some();
            if c.whole {
                self.symmetry = self.ed.images().symmetry;
                self.stay();
            }
            self.mini_old = true;
            self.add_changes(c);
        }
        let quiet = matches!(self.doing, Doing::Nothing | Doing::Panel) && !self.ed.is_open();
        if self.mini_old && self.now - self.mini_at > 0.4 && (quiet || self.ed.doc().cells() < 300_000) {
            (self.mini_old, self.mini_at) = (false, self.now);
            self.draw_mini();
        }
        // the page tells what lies under the pointer
        let under = self.under();
        if under != self.under {
            self.under = under;
            self.fresh |= !self.small();
        }
        self.look_for_site();
        let state = self.ed.state();
        let wanted = self.shows.iter().any(|s| s.is_studied()) || self.sheets.iter().any(|s| s.is_studied());
        if wanted && quiet && self.study.state != state && self.asked != state {
            self.asked = state;
            self.keeper.ask(Task::Study { doc: Arc::new(self.ed.doc().clone()), state, houses: self.rules() });
        }
    }

    fn add_changes(&mut self, c: Changed) {
        let all = &mut self.changed;
        all.whole |= c.whole;
        (all.layers, all.things, all.info) = (all.layers | c.layers, all.things | c.things, all.info | c.info);
        if all.cells.is_empty() {
            all.cells = c.cells;
        } else {
            all.cells.extend(c.cells);
            all.cells.sort_unstable();
            all.cells.dedup();
        }
    }

    fn draw_mini(&mut self) {
        use wusel_map::picture::{Layout, render};
        let p = render(self.ed.doc(), 260, Layout::Slanted);
        let slanted = self.ed.doc().ground().has_rings();
        // beside a leaning map there is nothing
        let clear = |c: &[u8]| if slanted && c == [0; 3] { 0 } else { 255 };
        let rgba = p.rgb.chunks_exact(3).flat_map(|c| [c[0], c[1], c[2], clear(c)]).collect();
        let image = Image { w: p.width as u32, h: p.height as u32, rgba };
        let pic = wusel_ui::node::id("mini picture");
        self.fresh |= self.mini.is_none();
        self.mini = Some(pic);
        self.give(pic, image);
    }

    pub(crate) fn give(&mut self, pic: Pic, image: Image) {
        // a picture that is new to the interface fades in: not the small map after every stroke
        let size = (image.w, image.h);
        if self.given.insert(pic, size) != Some(size) {
            self.ui.picture(pic, image.w as f32, image.h as f32);
        }
        self.images.push((pic, image));
    }

    /// A copy of the map every now and then, in case something goes wrong.
    fn keep_safe(&mut self) {
        let Some(folder) = &self.autosaves else { return };
        let state = self.ed.state();
        let still = matches!(self.doing, Doing::Nothing | Doing::Panel) && !self.ed.is_open();
        let writes = self.writing.as_ref().is_some_and(Writing::is_newer);
        if !writes && (self.ed.is_saved() || state == self.kept.0) {
            // the time runs from the first change
            self.kept.1 = self.now;
        } else if still && self.now - self.kept.1 >= AUTOSAVE {
            let path = keep::autosave_path(folder, &self.title());
            self.keep_script();
            let state = self.ed.state();
            self.kept = (state, self.now);
            self.keeper.ask(Task::Save { doc: Arc::new(self.ed.doc().clone()), path, state, auto: true });
        }
    }

    /// A copy at once, because the program ends: whatever is not saved can be found again.
    pub fn rescue(&mut self) {
        self.finish();
        self.keep_script();
        if let Some(folder) = self.autosaves.as_ref().filter(|_| !self.ed.is_saved()) {
            let path = keep::autosave_path(folder, &self.title());
            let doc = Arc::new(self.ed.doc().clone());
            self.keeper.ask(Task::Save { doc, path, state: self.ed.state(), auto: true });
        }
    }

    pub(crate) fn title(&self) -> String {
        let t = &self.ed.doc().info().title;
        if t.trim().is_empty() { self.words.say("map-unnamed") } else { t.clone() }
    }

    pub(crate) fn save(&mut self) {
        self.finish();
        self.keep_script();
        if self.ed.doc().info().author.is_empty() && !self.author.is_empty() {
            let author = self.author.clone();
            self.ed.edit_info("settings", |i| i.author = author);
        }
        let path = match &self.file {
            Some(f) if f.extension().is_some_and(|e| e == wusel_map::file::EXTENSION) => f.clone(),
            _ => keep::free_path(&self.folder, &self.title(), wusel_map::file::EXTENSION),
        };
        let doc = Arc::new(self.ed.doc().clone());
        self.keeper.ask(Task::Save { doc, path, state: self.ed.state(), auto: false });
    }

    pub(crate) fn export(&mut self, path: PathBuf) {
        self.keep_script();
        self.keeper.ask(Task::Export { doc: Arc::new(self.ed.doc().clone()), path, script: self.exported_script });
    }

    pub(crate) fn try_it(&mut self) {
        self.finish();
        self.keep_script();
        if self.idle().len() == self.ed.doc().info().players.len() {
            let text = self.words.say("map-no-try-nobody");
            return self.message(&text);
        }
        self.keeper.ask(Task::Try { doc: Arc::new(self.ed.doc().clone()) });
    }

    /// Asks for the picture of the random map, or for the map itself.
    pub(crate) fn make(&mut self, picture: bool) {
        if let Some(r) = &self.recipe {
            self.made.number += 1;
            self.made.waits = true;
            self.keeper.ask(Task::Make { recipe: r.clone(), picture, number: self.made.number, place: 0 });
        }
    }

    // ---- the sheet for a sketch ----

    /// The sheet, if it lies over the map.
    pub(crate) fn open_paper(&self) -> Option<&Paper> {
        self.paper.as_ref().filter(|p| p.open)
    }

    pub(crate) fn on_paper(&self) -> bool {
        self.open_paper().is_some()
    }

    /// Where the pointer is on the sheet.
    pub(crate) fn spot(&self) -> wusel_mapgen::sketch::Place {
        let eye = self.sight().eye;
        self.open_paper().map_or((0, 0), |p| p.at(&eye, self.pointer))
    }

    /// Begins with a sheet for this recipe. `gives_recipe`: it is not the map that is wanted, but
    /// [`Out::Recipe`].
    pub fn begin_sketch(&mut self, mut recipe: wusel_mapgen::Recipe, gives_recipe: bool) {
        self.close_sheet();
        drawn(&mut recipe);
        self.recipe = Some(Box::new(recipe));
        self.gives_recipe = gives_recipe;
        self.paper = None;
        self.open_sheet();
    }

    /// What the next random map is made from, with the sketch.
    pub fn recipe(&self) -> Option<&wusel_mapgen::Recipe> {
        self.recipe.as_deref()
    }

    /// The next random map is made from this one.
    pub fn set_recipe(&mut self, recipe: wusel_mapgen::Recipe) {
        self.recipe = Some(Box::new(recipe));
    }

    /// The sheet as it was left, or a new one.
    pub(crate) fn open_sheet(&mut self) {
        self.finish();
        if let Some(r) = &mut self.recipe {
            drawn(r);
        }
        self.close_all();
        if !self.on_paper() {
            self.map_view = (self.middle, self.zoom);
        }
        let Some(r) = &self.recipe else { return };
        match &mut self.paper {
            Some(p) if p.game == r.game() => p.take(r),
            _ => self.paper = Some(Paper::new(r)),
        }
        if let Some(p) = &mut self.paper {
            p.open = true;
        }
        (self.pasting, self.erasing, self.drawer, self.panel) = (false, false, None, true);
        self.show_all();
        self.fresh = true;
        self.drew();
    }

    /// Somebody has drawn something and made nothing of it yet.
    pub(crate) fn sketch_waits(&self) -> bool {
        self.paper.as_ref().is_some_and(|p| !p.sketch.is_blank() && p.used.as_ref() != Some(&p.sketch))
    }

    /// Back to the map; the sheet stays as it is.
    pub(crate) fn close_sheet(&mut self) {
        self.finish();
        if let Some(p) = self.paper.as_mut().filter(|p| p.open) {
            p.open = false;
            (self.middle, self.zoom) = self.map_view;
            self.stay();
        }
        self.fresh = true;
    }

    /// The sheet has changed: the recipe follows, and a small picture shows what would come out.
    pub(crate) fn drew(&mut self) {
        self.fresh = true;
        if let (Some(p), Some(r)) = (&self.paper, &mut self.recipe) {
            if p.is_down() {
                return;
            }
            r.sketch = (!p.sketch.is_blank()).then(|| p.sketch.clone());
            self.make(true);
        }
    }

    /// Four maps to choose from. The first has the seed of the recipe unless there have been some.
    pub(crate) fn make_four(&mut self, others: bool) {
        let chance = self.chance();
        let Some(r) = &self.recipe else { return };
        let number = self.made.number + 1;
        self.made.number = number;
        let seed = |n: u64| if n == 0 && !others { r.seed.clone() } else { wusel_mapgen::recipe::words(chance.wrapping_add(n)) };
        self.four = (0..4).map(|n| (seed(n), Made { number, waits: true, ..Made::default() })).collect();
        for (n, (seed, _)) in self.four.iter().enumerate() {
            let mut recipe = r.clone();
            recipe.seed.clone_from(seed);
            self.keeper.ask(Task::Make { recipe, picture: true, number, place: n + 1 });
        }
    }

    /// What cannot work, in words and on the sheet.
    fn show_troubles(&mut self, troubles: Vec<wusel_mapgen::sketch::Trouble>) {
        let fatal = troubles.iter().any(|t| t.what.is_fatal());
        if let Some(p) = &mut self.paper {
            p.troubles = troubles;
        }
        if fatal && matches!(self.sheets.last(), Some(Sheet::Four)) {
            self.close_top();
            self.open_sheet();
        }
    }

    /// What the thread has finished.
    fn answers(&mut self) {
        while let Some(d) = self.keeper.take() {
            self.fresh = true;
            match d {
                Done::Saved { path, state, auto: false } => {
                    self.ed.mark_saved(state);
                    if let Some(folder) = &self.autosaves {
                        keep::forget_copies(folder, &self.title());
                    }
                    let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                    let text = self.words.fill("map-saved", &[("file", &name)]);
                    self.file = Some(path.clone());
                    self.out.push(Out::Saved(path));
                    if std::mem::take(&mut self.leaving) {
                        self.out.push(Out::Leave);
                    } else {
                        self.message(&text);
                    }
                }
                Done::Saved { path, .. } => log::debug!("a copy of the map: {}", path.display()),
                Done::Exported { path, script } => {
                    let name = |p: &std::path::Path| p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                    if let Some(script) = &script {
                        let text = self.words.fill("map-saved-both", &[("file", &name(&path)), ("script", &name(script))]);
                        self.ui.notify(&text, 9.0);
                    } else {
                        let text = self.words.fill("map-saved", &[("file", &name(&path))]);
                        self.message(&text);
                    }
                    self.exported_script = script.is_some();
                    self.exported = Some(path.clone());
                    self.out.push(Out::Exported(path));
                }
                Done::Failed { path, why, auto } => {
                    log::error!("{}: {why}", path.display());
                    self.leaving = false;
                    if !auto {
                        let text = self.words.fill("map-not-saved", &[("why", &why)]);
                        self.message(&text);
                    }
                }
                Done::Study(s) => {
                    if s.state == self.ed.state() {
                        self.study = *s;
                    } else {
                        // changed in the meantime: once more
                        self.asked = u64::MAX;
                    }
                }
                Done::Try(file) => {
                    self.close_all();
                    let idle = self.idle();
                    let who = (0..self.ed.doc().info().players.len()).find(|n| !idle.contains(n)).unwrap_or(0);
                    let player = self.nearest_start().filter(|n| !idle.contains(n)).unwrap_or(who);
                    let script = match Mode::of_document(self.ed.doc()).transpose() {
                        Ok(s) => s,
                        Err(why) => {
                            let text = self.words.fill("map-no-try", &[("why", &why)]);
                            self.message(&text);
                            continue;
                        }
                    };
                    let trial = Trial { file, game: self.ed.doc().ground(), title: self.title(), player, idle, script };
                    self.out.push(Out::Try(trial));
                }
                Done::NoTry(why) => {
                    log::warn!("the map cannot be tried: {why}");
                    let text = self.words.fill("map-no-try", &[("why", &why)]);
                    self.message(&text);
                }
                Done::Drawn { image, number, place, troubles } if place > 0 => {
                    let Some((_, m)) = self.four.get_mut(place - 1).filter(|m| m.1.number == number) else { continue };
                    let pic = wusel_ui::node::id("one of four").at(number as usize * 4 + place);
                    (m.picture, m.waits) = (Some(pic), false);
                    self.give(pic, image);
                    self.show_troubles(troubles);
                }
                Done::NotMade { why, number, place } if place > 0 => {
                    if let Some((_, m)) = self.four.get_mut(place - 1).filter(|m| m.1.number == number) {
                        (m.waits, m.why) = (false, why);
                    }
                }
                Done::Drawn { image, number, troubles, .. } => {
                    if number == self.made.number {
                        self.show_troubles(troubles);
                        self.made.size = (image.w as f32, image.h as f32);
                        let pic = wusel_ui::node::id("random map").at(number as usize);
                        self.made.picture = Some(pic);
                        (self.made.waits, self.made.why) = (false, String::new());
                        self.give(pic, image);
                    }
                }
                Done::Made { doc, number } => {
                    if number == self.made.number {
                        self.made.waits = false;
                        if let Some(p) = &mut self.paper {
                            p.used = Some(p.sketch.clone());
                        }
                        self.close_sheet();
                        self.take_map(*doc);
                        if std::mem::take(&mut self.plays) {
                            self.run(Do::Try);
                        }
                    }
                }
                Done::NotMade { why, number, .. } => {
                    if number == self.made.number {
                        self.plays = false;
                        (self.made.waits, self.made.why) = (false, why);
                    }
                }
            }
        }
    }

    fn nearest_start(&self) -> Option<usize> {
        let at = self.sight().nearest((self.size.0 as f32 / 2.0, self.size.1 as f32 / 2.0));
        self.start_near(at, i32::MAX)
    }

    /// Players without a start and without anybody or anything of their own.
    fn idle(&self) -> Vec<usize> {
        let doc = self.ed.doc();
        let has = |n: usize| doc.things().iter().any(|t| usize::from(t.owner) == n + 1 && matches!(t.kind, ThingKind::Building | ThingKind::Settler));
        let players = doc.info().players.iter().enumerate();
        players.filter(|(n, p)| p.start.is_none() && !has(*n)).map(|(n, _)| n).collect()
    }

    // ---- drawing ----

    /// New pages if anything on them has changed.
    fn renew(&mut self) {
        if !std::mem::take(&mut self.fresh) {
            return;
        }
        self.acts.clear();
        let page = self.land_page();
        self.ui.set("land", page);
        for s in self.sheets.clone() {
            let page = self.sheet_page(&s);
            self.ui.set(s.id(), page);
        }
    }

    /// The sheet and everything on it.
    fn paper_marks(&self, paper: &Paper) -> Vec<Dot> {
        let thin = (self.ui.measures().k * 1.4).max(1.0);
        let mut p = Pencil { sight: self.sight(), thin, cloth: Vec::new(), out: Vec::new() };
        let eye = p.sight.eye;
        // cells the sea at the edge takes in any case
        let edge = self.recipe.as_ref().and_then(|r| match (r.get("edge"), r.get("size")) {
            (Some(wusel_mapgen::settings::Value::Number(e)), Some(wusel_mapgen::settings::Value::Number(s))) => {
                Some((e * paper.grid().w + s / 2) / (*s).max(1))
            }
            _ => None,
        });
        paper.draw(&eye, edge.unwrap_or(0), &mut p.out);
        for (n, i) in paper.sketch.starts() {
            p.start(paper.screen(&eye, i), n, n >= paper.players);
        }
        for i in paper.troubles.iter().filter(|t| t.cells.len() < 8).flat_map(|t| &t.cells) {
            p.alarm(paper.screen(&eye, *i), self.now);
        }
        let busy = paper.is_down();
        let seen = !self.input.player(0).touch.idle() || !self.screen.touch || self.uses_pad();
        let free = !self.outside && !self.on_panel() && self.sheets.is_empty() && self.wheel.is_none();
        if !seen || self.grab.is_some() || !(busy || free) {
            return p.out;
        }
        let spot = paper.at(&eye, self.pointer);
        let color = if self.erasing { [200, 60, 40, 255] } else { [40, 34, 26, 255] };
        if paper.pen == Pen::Start {
            // the flag that would be taken, or where the next ones would stand
            if let Some(i) = paper.flag_at(spot).and_then(|n| paper.sketch.start(n)) {
                let (at, r) = (paper.screen(&eye, i), thin * 16.0);
                p.out.push(Dot::new(Form::Ring, at, (r + thin, r + thin), [255, 255, 255, 255]));
                p.out.push(Dot::new(Form::Ring, at, (r, r), color));
            } else if !busy && !self.erasing {
                paper.would_begin(spot).into_iter().for_each(|(n, i)| p.start(paper.screen(&eye, i), n, true));
            }
            return p.out;
        }
        for (n, i) in paper.images_of(spot).into_iter().enumerate() {
            let at = if n == 0 { self.pointer } else { paper.screen(&eye, i) };
            let r = if paper.pen == Pen::Fill { thin * 5.0 } else { paper.reach(&eye) };
            let faded = [color[0], color[1], color[2], if n == 0 { 255 } else { 120 }];
            p.out.push(Dot::new(Form::Ring, at, (r + thin, r + thin), [255, 255, 255, faded[3]]));
            p.out.push(Dot::new(Form::Ring, at, (r, r), faded));
        }
        p.out
    }

    fn marks(&self) -> Pencil<'_> {
        let thin = (self.ui.measures().k * 1.4).max(1.0);
        let mut p = Pencil { sight: self.sight(), thin, cloth: Vec::new(), out: Vec::new() };
        for s in &self.shows {
            p.layer(*s, &self.study);
        }
        p.lines(self.ed.images());
        if !self.selection.is_empty() && self.hand.kit == Kit::Select {
            p.cells(&self.selection, [255, 255, 255, 80]);
        }
        self.mark_picked(&mut p);
        let grid = *self.ed.grid();
        self.mark_areas(&mut p);
        let faded = self.hand.kit != Kit::Starts;
        let dragged = if let Doing::Start(n) = self.doing { Some(n) } else { None };
        for (n, player) in self.ed.doc().info().players.iter().enumerate() {
            if let Some(i) = player.start.and_then(|(x, y)| grid.index(x, y)).filter(|_| dragged != Some(n)) {
                p.start(p.sight.screen(p.sight.copy(i)), n, faded);
            }
        }
        if self.now < self.alarm_until {
            for i in &self.alarms {
                p.alarm(p.sight.screen(p.sight.copy(*i)), self.now);
            }
        }
        let busy = !matches!(self.doing, Doing::Nothing | Doing::Panel | Doing::Mini);
        let under = if busy { p.sight.point(self.pointer) } else { self.under().filter(|_| self.sheets.is_empty() && self.wheel.is_none()) };
        // after a finger has gone there is nothing under it
        let seen = !self.input.player(0).touch.idle() || !self.screen.touch || self.uses_pad();
        let Some(at) = under.filter(|_| seen && self.grab.is_none()) else { return p };
        if self.pasting {
            if let Some(c) = &self.clip {
                p.cells(&self.ed.paste_cells(c, at, &self.how()), [255, 255, 255, 110]);
            }
            return p;
        }
        let pulled = if let Doing::Carry(first) = self.doing { self.is_pulled(first) } else { false };
        if let Some(s) = self.site.as_ref().filter(|_| self.hand.kit == Kit::Things || self.carry || pulled) {
            p.site(s);
            return p;
        }
        if self.carry || pulled {
            let to = p.sight.screen(p.sight.copy(at));
            match self.picked {
                Some(Picked::Start(n)) => p.start(to, n, true),
                _ => p.dot(to, thin * 4.0, [255, 255, 255, 255]),
            }
            return p;
        }
        match self.hand.kit {
            Kit::Starts => {
                let images = self.ed.images();
                let (parts, me) = (images.parts(), self.hand.player);
                for (n, (j, _)) in images.of(&grid, at).into_iter().enumerate() {
                    let who = if n == 0 { me } else { me / parts * parts + (me % parts + n) % parts };
                    p.start(p.sight.screen(p.sight.copy(j)), who, true);
                }
            }
            Kit::Select => p.dot(p.sight.screen(p.sight.copy(at)), thin * 2.0, [255, 255, 255, 255]),
            Kit::Areas if self.names_areas() => {
                let is_new = self.hand.place >= self.ed.doc().info().places.len();
                if !self.erasing && !busy && (is_new || self.areas_at(at).is_empty()) {
                    p.area(p.sight.copy(at), self.hand.ring, 150, false);
                }
            }
            _ => {
                let color = if self.erasing { [255, 150, 130, 255] } else { [255, 255, 255, 255] };
                p.brush(&self.hand, self.ed.images(), at, color);
            }
        }
        p
    }

    /// Draws the land and everything over it.
    pub fn render(&mut self, gpu: &Gpu, target: &wgpu::TextureView, size: (u32, u32)) {
        self.view(size);
        let changed = std::mem::take(&mut self.changed);
        if !changed.is_empty() {
            self.canvas.show(self.ed.doc(), &changed);
        }
        let eye = self.sight().eye;
        let (cloth, marks) = match self.open_paper() {
            Some(p) => {
                let mut encoder = gpu.device.create_command_encoder(&Default::default());
                // the table the sheet lies on
                let table = if self.format.is_srgb() { [0.022, 0.015, 0.011] } else { [0.16, 0.13, 0.11] };
                let [r, g, b] = table;
                drop(pass_on(&mut encoder, target, Some(wgpu::Color { r, g, b, a: 1.0 })));
                gpu.queue.submit([encoder.finish()]);
                (Vec::new(), self.paper_marks(p))
            }
            None => {
                self.canvas.draw(gpu, target, &Moment { doc: self.ed.doc(), eye, time: self.now });
                let p = self.marks();
                (p.cloth, p.out)
            }
        };
        let every = self.ui.measures().k * 16.0;
        let dots = self.dots.get_or_insert_with(|| Dots::new(gpu, self.format));
        dots.cover(gpu, &cloth, every, eye.to_screen((0.0, 0.0)));
        dots.prepare(gpu, self.size, &marks);

        self.pictures();
        let names = self.area_names();
        // (they move with the land)
        let has_names = !names.cmds.is_empty();
        let (d, q) = (&gpu.device, &gpu.queue);
        let first = self.renderer.is_none();
        let renderer = self.renderer.get_or_insert_with(|| Renderer::new(d, self.format));
        let mut new = first;
        for (pic, i) in self.images.drain(..) {
            renderer.set(d, q, pic, i.w, i.h, &i.rgba);
            new = true;
        }
        new |= self.ui.paint(self.now).changed;
        new |= renderer.take_from(d, q, &mut self.ui);
        new |= self.now >= self.lively;
        new |= std::mem::replace(&mut self.had_names, has_names) || has_names;
        if new || std::mem::take(&mut self.stale) {
            let mut list = self.ui.paint(self.now).list.clone();
            self.lively = self.now + self.skin.alive(&mut list, self.now, self.ui.calm);
            if has_names {
                let above = std::mem::replace(&mut list, names);
                list.append(&above);
            }
            renderer.prepare(d, q, self.size, &list, self.ui.fonts());
        }
        let marks = self.mini_marks();
        let over = self.over.get_or_insert_with(|| Dots::new(gpu, self.format));
        over.prepare(gpu, self.size, &marks);

        let mut encoder = d.create_command_encoder(&Default::default());
        {
            let mut p = pass(&mut encoder, target, false);
            if let Some(dots) = &self.dots {
                dots.draw(&mut p);
            }
            if let Some(r) = &self.renderer {
                r.draw(&mut p);
            }
            if let Some(over) = &self.over {
                over.draw(&mut p);
            }
        }
        q.submit([encoder.finish()]);
    }

    /// On the small map: a frame around what is seen, and the starts.
    fn mini_marks(&self) -> Vec<Dot> {
        let mut out = Vec::new();
        let covered = !self.sheets.is_empty() || self.wheel.is_some() || self.on_paper();
        let Some(r) = self.ui.rect(wusel_ui::node::id("mini")).filter(|_| !covered) else { return out };
        let m = self.canvas.measure();
        let [l, t, right, b] = bounds(self.ed.grid(), &m);
        let place = |x: f32, y: f32| (r.x + (x - l) / (right - l) * r.w, r.y + (y - t) / (b - t) * r.h);
        let inside = |p: (f32, f32)| (p.0.clamp(r.x, r.right()), p.1.clamp(r.y, r.bottom()));
        let k = self.ui.measures().k;
        for (n, player) in self.ed.doc().info().players.iter().enumerate() {
            if let Some(i) = player.start.and_then(|(x, y)| self.ed.grid().index(x, y)) {
                let (x, y) = m.flat(self.ed.grid().hex(i));
                // a row that begins again on the other side
                let x = if self.ed.grid().wraps { l + (x - l).rem_euclid(right - l) } else { x };
                let [red, green, blue] = owner_color(n as u8 + 1);
                let (x, y) = place(x, y);
                let edge = 4.0 * k;
                let at = (x.clamp(r.x + edge, r.right() - edge), y.clamp(r.y + edge, r.bottom() - edge));
                out.push(Dot::new(Form::Disc, at, (edge, edge), [10, 10, 10, 255]));
                out.push(Dot::new(Form::Disc, at, (3.0 * k, 3.0 * k), [red, green, blue, 255]));
            }
        }
        let eye = self.sight().eye;
        let (a, c) = (eye.to_land((0.0, 0.0)), eye.to_land((self.size.0 as f32, self.size.1 as f32)));
        let ((x0, y0), (x1, y1)) = (inside(place(a.0, a.1)), inside(place(c.0, c.1)));
        let (mx, my) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
        for (thick, color) in [(1.6 * k, [0, 0, 0, 140]), (0.8 * k, [255, 255, 255, 255])] {
            for y in [y0, y1] {
                out.push(Dot::new(Form::Square, (mx, y), ((x1 - x0) / 2.0 + thick, thick), color));
            }
            for x in [x0, x1] {
                out.push(Dot::new(Form::Square, (x, my), (thick, (y1 - y0) / 2.0 + thick), color));
            }
        }
        out
    }

    /// Makes the small pictures a page has asked for.
    fn pictures(&mut self) {
        for pic in self.ui.take_wanted() {
            let Some(s) = self.pics.get(&pic).cloned() else { continue };
            use crate::look;
            let image = match s {
                Small::Patch(c) => look::patch(c),
                Small::Ground(name, c) => self.canvas.picture(&name).map_or_else(|| look::patch(c), |i| look::cloth(&i)),
                Small::Coin(c) => look::coin(c),
                Small::Flag(player, stands) => look::flag(player, stands),
                Small::Growth(name, kind) => self.canvas.picture(&name).map_or_else(|| look::growth(&name, kind), look::framed),
                Small::Pattern(game, s) => match wusel_map::pattern::draw(game, s, look::PATTERN.0, look::PATTERN.1) {
                    Some(p) => Image { w: p.width, h: p.height, rgba: p.rgba },
                    None => look::patch([150; 3]),
                },
                Small::Thing(name) => self.canvas.picture(&name).map_or_else(|| look::coin([150; 3]), look::framed),
            };
            self.give(pic, image);
        }
    }

    /// For tests and pictures: the interface as it was painted last.
    pub fn interface(&mut self) -> &mut Ui {
        self.stale = true;
        &mut self.ui
    }

    fn event(&mut self, e: &ui::Event) {
        self.happened(e);
    }
}
