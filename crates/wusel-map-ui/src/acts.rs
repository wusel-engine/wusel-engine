// SPDX-License-Identifier: GPL-3.0-or-later

//! What happens when something on a page is pressed or a key says the same.

use crate::{
    desk::{Desk, Drawer, Out},
    hand::{Areas, Heights, Kit, PILE},
    keep,
    look::{self, Stock},
    marks::Show,
    pages::{self, Ask, Sheet},
    paper::Pen,
    picked::Picked,
    script::View,
};
use std::rc::Rc;
use wusel_map::{
    check::Fix,
    doc::{Document, Layer, Player, Resource, Setup, StartGoods, Text, TextKind, Thing, ThingKind, slot},
    edit::Editor,
    grid::{Symmetry, WhyNot, hex},
    houses::{self, Houses, Wish},
    names,
    repeat::{self, Repeat},
    select,
    whole,
};
use wusel_mapgen::sketch::Paint;
use wusel_match::script::{blocks::Side, events::EventKind};
use wusel_ui::{
    page::BACK,
    ui::{Event, What},
};

/// What an item or a line of a page does.
#[derive(Clone, Debug)]
pub(crate) enum Do {
    // over the land
    Kit(Kit),
    Heights(Heights),
    Areas(Areas),
    Kind(usize),
    Drawer(Drawer),
    Eraser,
    Undo,
    Redo,
    Set(&'static str),
    Mixing,
    Share,
    Ground(u16),
    Stock(Rc<Stock>),
    Resource(Resource),
    Player(usize),
    AddPlayer,
    Thing(String),
    Animal(u8),
    /// The area with a name; as many as there are: a new one.
    Area(usize),
    AreaName,
    /// From 0: nobody.
    Owner(u8),
    OwnerChoice,
    /// The list of everything there is for this tool.
    More,
    // selected
    Copy,
    Cut,
    Paste,
    Delete,
    SelectAll,
    SelectNone,
    Turn(i32),
    Mirror,
    // what is chosen
    /// One of its values.
    Its(&'static str),
    /// How many soldiers of a kind, by its place in the list of all.
    Men(usize),
    /// It goes along with the pointer until it is put down.
    Carry,
    /// One more like it: into the hand.
    Another,
    TakeAway,
    /// Everything that can be its ground, or grow there (`true`).
    There(bool),
    GroundThere(u16),
    GrowsThere(Option<Rc<Stock>>),
    // sheets and pages
    Menu,
    Tab(usize),
    Tabs,
    Layers,
    Show(Show),
    Symmetry,
    Mirrored(Symmetry),
    /// Kept while painting, or done once.
    SymmetryHow,
    TilesAcross,
    TilesDown,
    TilesMirrored,
    /// The size that can be divided into the parts, then the parts.
    TilesFit,
    /// The whole map again and again on larger land.
    Enlarge,
    Close,
    // the map
    Try,
    Save,
    Export,
    ExportNow,
    Open,
    OpenNow,
    Leave,
    SaveAndLeave,
    LeaveNow,
    Title,
    Author,
    TextLanguage,
    Description,
    Tips,
    Mode,
    Goods,
    // players
    Tribe(usize),
    TribeIs(usize, String),
    Team(usize),
    Who(usize),
    Start(usize),
    RemovePlayer,
    // checks
    Problem(usize),
    Look(usize),
    Fix(Fix),
    FixAll,
    // the whole map
    Width,
    Height,
    Resize,
    Turned(Symmetry),
    Symmetric(Symmetry),
    Centre,
    // a random map
    Random,
    Dial(&'static str),
    Seed,
    Preset(&'static str),
    Surprise,
    TakeMap,
    Group,
    // the sheet for a sketch
    Sketch,
    Pen(Pen),
    Paint(Paint),
    /// `size`, `mirror` or `close`.
    SketchSet(&'static str),
    /// A word of the setting `symmetry`.
    SketchMirror(&'static str),
    /// A symmetry this map cannot have.
    NotHere(WhyNot),
    SketchPlayer(usize),
    /// More players for the map of the sketch.
    SketchMore,
    /// The place of the player whose turn it is goes from the sheet.
    SketchTake,
    SketchClear,
    SketchClose,
    SketchCode,
    SketchDone,
    Four,
    FourMore,
    /// One of the four: to work on it, or to play it at once.
    TakeFour(usize),
    ChooseFour(usize),
    PlayFour,
    // the script
    Script(View),
    ScriptAway,
    ScriptPoint,
    ScriptFind,
    /// To this line of the text.
    ScriptLine(u32),
    /// A step back, or forward again.
    ScriptBack(bool),
    // one line of it in a field
    ScriptWrite,
    ScriptStep(isize),
    ScriptNewLine,
    ScriptNoLine,
    // its rules, by number
    NewRule,
    NoRule(usize),
    RuleName(usize),
    /// One of its texts, by number.
    ScriptSays(usize),
    RulePause(usize),
    RuleTimes(usize),
    RuleAsCode(usize),
    RuleOn(usize, Option<EventKind>),
    Sentence { rule: usize, side: Side, n: Option<usize> },
    TakeSentence { rule: usize, side: Side, n: Option<usize> },
    NoSentence { rule: usize, side: Side, n: usize },
    /// A part of the sentence that is being made.
    Draft(&'static str),
    Word(&'static str),
}

/// The text in a language; empty if there is none.
pub(crate) fn text_of(doc: &Document, kind: TextKind, language: &str) -> String {
    doc.info().texts.iter().find(|t| t.kind == kind && t.language == language).map(|t| t.text.clone()).unwrap_or_default()
}

/// The first choice of teams, with a place for every player.
fn setup(ed: &mut Editor, f: impl FnOnce(&mut Setup)) {
    let first = ed.doc().ground().first_team();
    ed.edit_info("players", |i| {
        if i.setups.is_empty() {
            i.setups.push(Setup::default());
        }
        let n = i.players.len();
        let s = &mut i.setups[0];
        for p in s.places.len()..n {
            s.places.push((p as u8 + first, slot::OPEN));
        }
        f(s);
    });
}

impl Desk {
    /// An event of a page.
    pub(crate) fn happened(&mut self, e: &Event) {
        if e.what == What::Back || (e.id == BACK && e.what == What::Press) {
            return self.close_top();
        }
        let Some(d) = self.acts.get(&e.id).cloned() else {
            if let What::Act(a) = e.what {
                self.key_on_page(a);
            }
            return;
        };
        match &e.what {
            What::Press => self.run(d),
            What::Choose(n) => self.set(d, *n as f32),
            What::Switch(on) => self.set(d, f32::from(u8::from(*on))),
            What::Slide(v) => self.set(d, *v),
            What::Text(t) => {
                if let Do::More = d {
                    self.fresh |= self.search != *t;
                }
                if let Do::ScriptFind = d {
                    self.find_in_script(Some(t), true);
                }
                self.search = t.clone();
            }
            What::Point { at, grip } if matches!(d, Do::ScriptPoint) => self.point_in_script(*at, *grip),
            What::Roll(steps) => self.roll_script(*steps),
            What::Done | What::Left => {
                let text = std::mem::take(&mut self.search);
                self.typed(d, text);
            }
            What::Undone => self.search.clear(),
            What::Act(a) => self.key_on_page(*a),
            _ => {}
        }
    }

    /// Keys that mean the same on a page as over the land.
    fn key_on_page(&mut self, a: wusel_input::action::Action) {
        use wusel_input::action::Action as A;
        match a {
            A::Fullscreen => self.out.push(Out::Fullscreen),
            A::Screenshot => self.out.push(Out::Screenshot),
            _ => {}
        }
    }

    // ---- pages ----

    pub(crate) fn show(&mut self, s: Sheet) {
        self.finish();
        self.drawer = None;
        self.search.clear();
        if let Some(old) = self.sheets.iter().position(|o| o.id() == s.id()) {
            // it is there already: the same page with something else on it
            while self.sheets.len() > old + 1 {
                self.sheets.pop();
                self.ui.back();
            }
            self.sheets[old] = s;
        } else {
            let page = self.sheet_page(&s);
            match s.is_page() {
                true => {
                    self.sheets.retain(|s| s.is_page());
                    self.ui.open(page);
                }
                false => self.ui.open_sheet(s.id(), page, None, wusel_ui::ui::Place::Center),
            }
            self.sheets.push(s);
        }
        self.fresh = true;
    }

    pub(crate) fn close_top(&mut self) {
        self.search.clear();
        if self.sheets.pop().is_some() {
            self.ui.back();
        }
        self.leaving = false;
        self.fresh = true;
    }

    pub(crate) fn close_all(&mut self) {
        while !self.sheets.is_empty() {
            self.close_top();
        }
    }

    // ---- doing ----

    pub(crate) fn run(&mut self, d: Do) {
        self.fresh = true;
        let players = self.ed.doc().info().players.len();
        match d {
            Do::Kit(k) => {
                if self.hand.kit == k && self.drawer.is_none() {
                    // once more: the panel is in the way
                    self.panel = !self.panel;
                } else {
                    self.choose_kit(k);
                    self.panel = true;
                }
                self.drawer = self.small().then_some(Drawer::Settings).filter(|_| self.drawer.is_some());
            }
            Do::Drawer(w) => self.drawer = if self.drawer == Some(w) { None } else { Some(w) },
            Do::Heights(h) => self.hand.heights = h,
            Do::Areas(a) => self.hand.areas = a,
            Do::Kind(k) => self.hand.kind = k,
            Do::Eraser => self.erasing = !self.erasing,
            Do::Undo | Do::Redo if self.on_paper() => {
                self.doing = crate::desk::Doing::Nothing;
                if self.paper.as_mut().is_some_and(|p| p.step(matches!(d, Do::Redo))) {
                    self.drew();
                }
            }
            Do::Undo => {
                self.finish();
                self.undo(false);
            }
            Do::Redo => {
                self.finish();
                self.undo(true);
            }
            Do::Set(_) | Do::Share | Do::OwnerChoice | Do::AreaName => {}
            Do::Mixing => self.hand.mixing = !self.hand.mixing,
            Do::Ground(id) => {
                self.erasing = false;
                self.hand.take_ground(id);
                remember(&mut self.recent.grounds, id);
                self.after_choice();
            }
            Do::Stock(s) => {
                self.erasing = false;
                self.hand.take_stock(s.clone());
                remember(&mut self.recent.stocks, s);
                self.after_choice();
            }
            Do::Resource(r) => {
                self.erasing = false;
                self.hand.resource = r;
                self.hand.amount = self.hand.amount.min(wusel_map::tools::most(self.ed.doc().ground(), r));
            }
            Do::Player(n) => self.hand.player = n,
            Do::AddPlayer => {
                if players < wusel_map::doc::MAX_PLAYERS {
                    self.ed.edit_info("players", |i| i.players.push(Player::default()));
                    self.hand.player = players;
                }
            }
            Do::Thing(name) => {
                self.erasing = false;
                self.hand.men = None;
                self.hand.things[self.hand.kind.min(3)] = name.clone();
                remember(&mut self.recent.things, name);
                self.after_choice();
            }
            Do::Animal(n) => self.hand.animal = n,
            Do::Area(n) => {
                self.erasing = false;
                self.show_area(n);
            }
            Do::Owner(n) => self.hand.owner = n,
            Do::More => {
                if matches!(self.hand.kit, Kit::Ground | Kit::Nature | Kit::Things) {
                    self.close_all();
                    self.show(Sheet::More(self.small()));
                }
            }
            Do::Its(_) | Do::Men(_) => {}
            Do::Carry => {
                self.carry = !self.carry;
                self.drawer = None;
            }
            Do::Another => self.one_more(),
            Do::Copy if self.selection.is_empty() && self.picked.is_some() => self.one_more(),
            Do::TakeAway => self.take_away(),
            Do::Delete if self.selection.is_empty() && self.picked.is_some() => self.take_away(),
            Do::There(grows) => self.show(Sheet::There(grows, self.small())),
            Do::GroundThere(_) | Do::GrowsThere(_) => self.change_there(&d),
            Do::Copy | Do::Cut => {
                let cut = matches!(d, Do::Cut);
                if self.selection.is_empty() {
                    return self.tell("map-nothing-selected");
                }
                let middle = self.middle_of(&self.selection);
                let rules = self.rules();
                self.clip = Some(if cut { self.ed.cut(rules.as_deref(), &self.selection, middle) } else { select::copy(self.ed.doc(), &self.selection, middle) });
                (self.hand.turns, self.hand.mirrored) = (0, false);
                self.tell(if cut { "map-was-cut" } else { "map-was-copied" });
            }
            Do::Paste => {
                if self.clip.is_none() {
                    return self.tell("map-nothing-copied");
                }
                let on = !self.pasting;
                self.choose_kit(Kit::Select);
                self.pasting = on;
                self.drawer = None;
            }
            Do::Delete => {
                if self.selection.is_empty() {
                    return self.tell("map-nothing-selected");
                }
                let cells = std::mem::take(&mut self.selection);
                let rules = self.rules();
                self.ed.clear(rules.as_deref(), &cells);
                self.selection = cells;
            }
            Do::SelectAll => {
                self.choose_kit(Kit::Select);
                self.selection = (0..self.ed.doc().cells()).collect();
            }
            Do::SelectNone => {
                self.selection.clear();
                self.pasting = false;
            }
            Do::Turn(by) => self.turn_clip(by),
            Do::Mirror => self.hand.mirrored = !self.hand.mirrored,

            // the page of a map would be about one that nobody sees
            Do::Menu if self.gives_recipe && self.on_paper() => self.run(Do::SketchDone),
            Do::Menu => self.show(Sheet::Map(self.sheets.iter().find_map(|s| if let Sheet::Map(t) = s { Some(*t) } else { None }).unwrap_or(pages::FILE))),
            Do::Tab(t) => self.show(Sheet::Map(t)),
            Do::Layers => self.show(Sheet::Layers),
            Do::Show(s) => match self.shows.iter().position(|x| *x == s) {
                Some(n) => _ = self.shows.remove(n),
                None => self.shows.push(s),
            },
            Do::Symmetry => self.show(Sheet::Symmetry),
            Do::Mirrored(s) if self.tiles.once => {
                if s != Symmetry::None {
                    self.run(Do::Symmetric(s));
                }
            }
            Do::TilesFit => {
                let t = self.tiles;
                let doc = self.ed.doc();
                if let Some((w, h)) = whole::dividing_size(doc.ground(), doc.size(), t.across, t.down) {
                    self.new_size = (w, h);
                    self.run(Do::Resize);
                    self.run(Do::Mirrored(Symmetry::Repeat { across: t.across, down: t.down }));
                }
            }
            Do::Enlarge => {
                let t = self.tiles;
                let how = Repeat { mirrored: t.mirrored, ..Repeat::new(t.across, t.down) };
                let done = repeat::document(self.ed.doc(), how).map(|r| r.doc);
                self.replaced("repeat", done);
            }
            Do::NotHere(why) => self.tell(&format!("map-why-{}", pages::why_key(why))),
            Do::SketchMirror(word) => {
                if let (Some(p), Some(r)) = (&mut self.paper, &mut self.recipe) {
                    p.set_mirror(word);
                    if let Err(e) = r.set("symmetry", word) {
                        log::warn!("sketch: {e}");
                    }
                }
                self.close_top();
            }
            Do::Mirrored(s) => match self.ed.set_symmetry(s) {
                Ok(()) => {
                    self.symmetry = s;
                    self.close_top();
                }
                Err(e) => log::debug!("no such symmetry here: {e}"),
            },
            Do::Close => self.close_top(),

            Do::Script(view) => self.open_script(view),
            Do::ScriptAway => self.drop_script(),
            Do::ScriptPoint | Do::ScriptFind | Do::ScriptWrite | Do::RuleName(_) | Do::ScriptSays(_) | Do::RulePause(_) | Do::RuleTimes(_) | Do::Draft(_) => {}
            Do::ScriptLine(n) => self.show_line_of_script(n),
            Do::ScriptBack(back) => self.step_script(back),
            Do::ScriptStep(by) => self.step_line(by),
            Do::ScriptNewLine => self.new_line(),
            Do::ScriptNoLine => self.no_line(),
            Do::NewRule => self.new_rule(),
            Do::NoRule(n) => self.no_rule(n),
            Do::RuleAsCode(n) => self.rule_as_code(n),
            Do::RuleOn(n, event) => self.rule_on(n, event),
            Do::Sentence { rule, side, n } => self.open_sentence(rule, side, n),
            Do::TakeSentence { rule, side, n } => self.take_sentence(rule, side, n),
            Do::NoSentence { rule, side, n } => self.no_sentence(rule, side, n),
            Do::Word(word) => self.take_word(word),

            Do::Try => self.try_it(),
            Do::Save => self.save(),
            Do::Export => {
                if self.study.losses.is_empty() { self.run(Do::ExportNow) } else { self.show(Sheet::Ask(Ask::Export)) }
            }
            Do::ExportNow => {
                if let Some(Sheet::Ask(_)) = self.sheets.last() {
                    self.close_top();
                }
                if let Some(f) = wusel_map::formats::Format::for_game(self.ed.doc().ground()) {
                    let path = self.exported.clone().unwrap_or_else(|| keep::free_path(&self.folder, &self.title(), f.extension()));
                    self.export(path);
                }
            }
            Do::Open if !self.ed.is_saved() || self.sketch_waits() => self.show(Sheet::Ask(Ask::Open)),
            Do::Open | Do::OpenNow => {
                self.close_all();
                self.out.push(Out::Open);
            }
            Do::Leave if !self.ed.is_saved() || self.sketch_waits() => self.show(Sheet::Ask(Ask::Leave)),
            Do::Leave | Do::LeaveNow => self.out.push(Out::Leave),
            Do::SaveAndLeave => {
                self.close_all();
                self.leaving = true;
                self.save();
            }

            Do::Tribe(p) => self.show(Sheet::Tribe(p)),
            // the page may be older than the map
            Do::Team(p) | Do::Who(p) | Do::Start(p) | Do::TribeIs(p, _) if p >= players => {}
            Do::TribeIs(p, t) => {
                self.ed.edit_info("players", |i| i.players[p].tribe = t);
                self.close_top();
            }
            Do::Team(p) => {
                let first = self.ed.doc().ground().first_team();
                setup(&mut self.ed, |s| {
                    let last = s.places.len().min(8) as u8 - 1 + first;
                    s.places[p].0 = if s.places[p].0 >= last { 0 } else { s.places[p].0 + 1 };
                });
            }
            Do::Who(p) => setup(&mut self.ed, |s| s.places[p].1 = (s.places[p].1 + 1) % 3),
            Do::Start(p) => {
                let at = self.ed.doc().info().players[p].start.and_then(|(x, y)| self.ed.grid().index(x, y));
                self.close_all();
                self.choose_kit(Kit::Starts);
                self.hand.player = p;
                if let Some(i) = at {
                    self.alarm(&[i]);
                }
            }
            Do::RemovePlayer if players > 1 => {
                self.ed.edit_info("players", |i| {
                    i.players.pop();
                    let n = i.players.len();
                    i.setups.iter_mut().for_each(|s| s.places.truncate(n));
                });
                let doc = self.ed.doc();
                self.hand.fit(doc);
            }

            Do::Problem(n) => {
                self.problem = n;
            }
            Do::Look(n) => {
                let g = *self.ed.grid();
                let places: Vec<usize> = self.study.problems.get(n).map(|p| p.places.iter().filter_map(|(x, y)| g.index(*x, *y)).collect()).unwrap_or_default();
                self.close_all();
                self.alarm(&places);
            }
            Do::Fix(f) => {
                self.finish();
                self.ed.repair_with(f, self.rules().as_deref());
                self.problem = 0;
            }
            Do::FixAll => {
                self.finish();
                let mut all: Vec<Fix> = self.study.problems.iter().filter_map(|p| p.fix).collect();
                all.sort();
                all.dedup();
                let rules = self.rules();
                all.into_iter().for_each(|f| self.ed.repair_with(f, rules.as_deref()));
                self.problem = 0;
            }

            Do::Resize => {
                let (w, h) = self.new_size;
                let doc = self.ed.doc();
                let (ow, oh) = doc.size();
                // the old land stays in the middle
                let (dx, dy) = ((i32::from(w) - i32::from(ow)) / 2, (i32::from(h) - i32::from(oh)) / 2 / 2 * 2);
                let by = if !doc.ground().is_slanted() { hex(dx + dy / 2, dy) } else { hex(dx, dy) };
                let fill = self.hand.ground.first().map_or(0, |g| g.0);
                let done = whole::resize(doc, w, h, by, fill);
                self.replaced("resize", done);
            }
            Do::Turned(s) => {
                let done = whole::transform(self.ed.doc(), s);
                self.replaced("turn", done);
            }
            Do::Symmetric(s) => {
                let done = whole::make_symmetric(self.ed.doc(), s);
                self.replaced("symmetric", done);
            }
            Do::Centre => {
                let at = self.sight().nearest((self.size.0 as f32 / 2.0, self.size.1 as f32 / 2.0));
                let by = whole::to_middle(self.ed.doc(), at);
                let done = Ok(whole::shift(self.ed.doc(), by));
                self.replaced("shift", done);
                self.show_all();
            }

            Do::Random => {
                if self.recipe.is_none() {
                    let seed = wusel_mapgen::recipe::words(self.chance());
                    self.recipe = Some(Box::new(wusel_mapgen::Recipe::new(self.ed.doc().ground(), &seed)));
                }
                self.show(Sheet::Random(0));
                self.make(true);
            }
            Do::Preset(id) => {
                let seed = self.recipe.as_ref().map(|r| r.seed.clone()).unwrap_or_default();
                let old = self.recipe.take();
                let game = old.as_ref().map_or(self.ed.doc().ground(), |r| r.game());
                if let Some(p) = wusel_mapgen::presets::presets().iter().find(|p| p.id == id) {
                    let mut new = p.recipe(game, &seed);
                    if let Some(o) = &old {
                        new.sketch = o.sketch.clone();
                    }
                    self.recipe = Some(Box::new(new));
                } else {
                    self.recipe = old;
                }
                self.follow();
                self.make(true);
            }
            Do::Surprise => {
                let chance = self.chance();
                if let Some(r) = &mut self.recipe {
                    r.seed = wusel_mapgen::recipe::words(chance);
                }
                self.make(true);
            }
            Do::TakeMap => self.make(false),

            Do::Sketch => {
                if self.recipe.is_none() {
                    let seed = wusel_mapgen::recipe::words(self.chance());
                    self.recipe = Some(Box::new(wusel_mapgen::Recipe::new(self.ed.doc().ground(), &seed)));
                }
                self.open_sheet();
            }
            Do::Pen(pen) => {
                self.finish();
                // whoever has set the flags wants a colour next
                let mut colours = false;
                if let Some(p) = &mut self.paper {
                    colours = p.pen == Pen::Start && pen != Pen::Start;
                    p.pen = pen;
                }
                self.drawer = self.drawer.filter(|_| colours);
            }
            Do::Paint(paint) => {
                self.finish();
                self.erasing = false;
                if let Some(p) = &mut self.paper {
                    p.paint = paint;
                    if p.pen == Pen::Start {
                        p.pen = Pen::Brush;
                    }
                }
                self.drawer = None;
            }
            Do::SketchPlayer(n) => {
                if let Some(p) = &mut self.paper {
                    p.player = n;
                }
                self.drawer = None;
            }
            Do::SketchMore => {
                self.finish();
                let most = self.sketch_players().1;
                if let Some(n) = self.paper.as_ref().map(|p| p.more_players(most)) {
                    self.set_paper("players", n);
                }
            }
            Do::SketchTake => {
                self.finish();
                if self.paper.as_mut().is_some_and(|p| p.take_place()) {
                    self.drew();
                }
            }
            Do::SketchClear => {
                self.finish();
                if let Some(p) = &mut self.paper {
                    p.clear();
                }
                self.drew();
            }
            Do::SketchClose => self.close_sheet(),
            Do::SketchCode => {
                if let Some(r) = self.recipe.clone() {
                    // what a message in the usual chats can hold
                    let long = r.code(env!("CARGO_PKG_VERSION")).len();
                    let key = if long <= 2000 { "map-code-copied" } else { "map-code-long" };
                    let text = self.words.fill(key, &[("n", &long.to_string())]);
                    self.message(&text);
                    self.out.push(Out::Code(r));
                    if let Some(p) = &mut self.paper {
                        p.used = Some(p.sketch.clone());
                    }
                }
            }
            Do::SketchDone => {
                self.finish();
                if let Some(r) = self.recipe.take() {
                    self.close_all();
                    self.close_sheet();
                    // the next one brings its own
                    (self.paper, self.gives_recipe) = (None, false);
                    self.out.push(Out::Recipe(r));
                }
            }
            Do::Four => {
                self.finish();
                let fatal = self.open_paper().and_then(|p| p.troubles.iter().find(|t| t.what.is_fatal()));
                if let Some(t) = fatal {
                    let text = self.trouble(t.what);
                    return self.message(&text);
                }
                self.chosen = 0;
                self.make_four(false);
                self.show(Sheet::Four);
            }
            Do::FourMore => {
                self.chosen = 0;
                self.make_four(true);
            }
            Do::ChooseFour(n) => {
                // once more: this is the one
                if std::mem::replace(&mut self.chosen, n) == n {
                    self.run(Do::TakeFour(n));
                }
            }
            Do::TakeFour(n) => {
                let Some(seed) = self.four.get(n).map(|f| f.0.clone()) else { return };
                if let Some(r) = &mut self.recipe {
                    r.seed = seed;
                }
                if self.gives_recipe { self.run(Do::SketchDone) } else { self.make(false) }
            }
            Do::PlayFour => {
                self.plays = true;
                self.run(Do::TakeFour(self.chosen));
            }
            _ => {}
        }
    }

    pub(crate) fn chance(&self) -> u64 {
        let clock = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos() as u64);
        clock ^ (self.now * 1e6) as u64
    }

    /// A choice with a value: a slider, a switch, one of several.
    fn set(&mut self, d: Do, v: f32) {
        self.fresh = true;
        let n = v.round().max(0.0) as usize;
        match d {
            Do::Set(key) => {
                let doc = self.ed.doc();
                self.hand.set(doc, key, v);
                self.fit_area();
            }
            Do::Mixing => self.hand.mixing = v > 0.5,
            Do::SketchSet(key) => self.set_paper(key, n),
            Do::Share => self.hand.set_share(n as u32),
            // (nobody has no buildings and settlers)
            Do::OwnerChoice => self.hand.owner = n as u8 + 1,
            Do::Its(key) => self.set_its(key, v),
            Do::Men(kind) => self.set_men(kind, v),
            Do::Tabs => self.show(Sheet::Map(n)),
            Do::Show(_) | Do::Eraser => self.run(d),
            Do::Width => self.new_size.0 = v as u16,
            Do::SymmetryHow => self.tiles.once = n == 1,
            Do::TilesAcross => self.tiles.across = n as u16 + 1,
            Do::TilesDown => self.tiles.down = n as u16 + 1,
            Do::TilesMirrored => self.tiles.mirrored = v > 0.5,
            Do::Height => self.new_size.1 = v as u16,
            Do::TextLanguage => self.texts_in = n,
            Do::Mode => {
                use wusel_map::doc::Mode;
                self.ed.edit_info("settings", |i| i.mode = [Mode::Conflict, Mode::Mission, Mode::Cooperation][n.min(2)]);
            }
            Do::Goods => {
                let all = [StartGoods::Default, StartGoods::Few, StartGoods::Medium, StartGoods::Many];
                self.ed.edit_info("settings", |i| i.start_goods = all[n.min(3)]);
            }
            Do::Preset(_) => {
                if let Some(p) = wusel_mapgen::presets::presets().get(n) {
                    self.preset = n;
                    self.run(Do::Preset(p.id));
                }
            }
            Do::Group => self.show(Sheet::Random(n)),
            Do::Draft(part) => self.set_draft(part, v),
            Do::RulePause(rule) => self.set_rule_number(rule, "pause", n),
            Do::RuleTimes(rule) => self.set_rule_number(rule, "times", n),
            Do::Dial(id) => {
                let Some(r) = &mut self.recipe else { return };
                let Some(s) = wusel_mapgen::settings::about(r.game()).into_iter().find(|s| s.id == id) else { return };
                use wusel_mapgen::settings::{Kind, OF_A_MATCH, Value};
                let value = match &s.kind {
                    Kind::Choice { options, .. } => options.iter().filter(|o| !OF_A_MATCH.contains(&o.0)).nth(n).map(|o| Value::Word(o.0.to_string())),
                    Kind::Amount { .. } => Some(Value::Number(v.round() as i32)),
                    Kind::Switch => Some(Value::Switch(v > 0.5)),
                };
                if let Some(Err(e)) = value.map(|v| r.set(id, v)) {
                    log::warn!("random map: {e}");
                }
                self.follow();
                self.make(true);
            }
            _ => {}
        }
    }

    /// The settings of the random map say something about the sheet, too.
    fn follow(&mut self) {
        if let (Some(p), Some(r)) = (&mut self.paper, &self.recipe) {
            p.follow(r);
        }
    }

    /// Settings of the sheet.
    fn set_paper(&mut self, key: &str, n: usize) {
        let (key, n) = if key == "player-list" { ("players", n + self.sketch_players().0) } else { (key, n) };
        let (Some(p), Some(r)) = (&mut self.paper, &mut self.recipe) else { return };
        match key {
            "wide" => return p.wide = (n as i32).clamp(1, crate::paper::WIDEST),
            "across" | "down" | "mirrored" => {
                let id = format!("tiles_{key}");
                let done = if key == "mirrored" { r.set(&id, n > 0) } else { r.set(&id, n as i32 + 1) };
                if let Err(e) = done {
                    log::warn!("sketch: {e}");
                }
            }
            "close" => {
                let close = wusel_mapgen::sketch::Close::ALL[n.min(2)];
                p.change(|s| s.close = close);
            }
            "players" => {
                if let Err(e) = r.set("players", n as i32) {
                    log::warn!("sketch: {e}");
                }
                p.follow(r);
            }
            _ => {}
        }
        self.drew();
    }

    /// Somebody has finished typing.
    fn typed(&mut self, d: Do, text: String) {
        self.fresh = true;
        let text = text.trim().replace(pages::NEW_LINE, "\n");
        let kind = if let Do::Tips = d { TextKind::Tips } else { TextKind::Description };
        match d {
            Do::Title => self.ed.edit_info("settings", |i| i.title = text),
            Do::Author => self.ed.edit_info("settings", |i| i.author = text),
            Do::AreaName => self.name_area(&text),
            Do::Description | Do::Tips => {
                let language = pages::text_language(self.texts_in).to_string();
                self.ed.edit_info("texts", |i| {
                    i.texts.retain(|t| (t.kind, &*t.language) != (kind, &*language));
                    if !text.is_empty() {
                        i.texts.push(Text { kind, language, text });
                    }
                });
            }
            Do::Seed => {
                if let Some(r) = &mut self.recipe {
                    r.seed = text;
                }
                self.make(true);
            }
            // the search stays
            Do::More => self.search = text,
            Do::ScriptFind => self.find_in_script(Some(&text), true),
            Do::ScriptWrite => self.write_line(&text),
            Do::RuleName(n) => self.name_rule(n, &text),
            Do::ScriptSays(n) => self.say_in_script(n, &text),
            Do::Draft(_) => self.say_draft(text),
            _ => {}
        }
    }

    fn undo(&mut self, forward: bool) {
        let starts = |d: &Document| d.info().players.iter().map(|p| p.start).collect::<Vec<_>>();
        let before = starts(self.ed.doc());
        if forward { self.ed.redo() } else { self.ed.undo() };
        // the next click is about the player whose start this was
        if let Some(p) = starts(self.ed.doc()).iter().zip(&before).position(|(a, b)| a != b) {
            self.hand.player = if forward { self.next_start(p) } else { p };
        }
        let doc = self.ed.doc();
        self.hand.fit(doc);
        let cells = doc.cells();
        self.selection.retain(|i| *i < cells);
    }

    /// Something was chosen from a list.
    fn after_choice(&mut self) {
        if let Some(Sheet::More(_)) = self.sheets.last()
            && !self.hand.mixing
        {
            self.close_top();
        }
    }

    pub(crate) fn replaced(&mut self, what: &str, done: wusel_map::Result<Document>) {
        self.finish();
        match done {
            Ok(doc) => {
                self.ed.replace(what, doc);
                self.selection.clear();
                self.new_size = self.ed.doc().size();
                let doc = self.ed.doc();
                self.hand.fit(doc);
                self.close_all();
                self.show_all();
            }
            Err(e) => self.worked(Err(e)),
        }
    }

    /// The random map is ready: it takes the place of this one, and can be undone.
    pub(crate) fn take_map(&mut self, doc: Document) {
        self.replaced("random", Ok(doc));
    }

    fn middle_of(&self, cells: &[usize]) -> usize {
        // the point nearest to the middle of the box
        let g = self.ed.grid();
        let Some(first) = cells.first() else { return 0 };
        let ways: Vec<_> = cells.iter().map(|i| g.way(*first, *i)).collect();
        let half = |v: &dyn Fn(&wusel_map::grid::Hex) -> i32| {
            let (low, high) = ways.iter().fold((i32::MAX, i32::MIN), |m, w| (m.0.min(v(w)), m.1.max(v(w))));
            (low + high).div_euclid(2)
        };
        let b = half(&|w| w.b);
        let across = half(&|w| 2 * w.a - w.b);
        g.at(g.hex(*first) + hex((across + b).div_euclid(2), b)).unwrap_or(*first)
    }

    // ---- on the land ----

    /// Takes into the hand what lies under the pointer.
    pub(crate) fn pick(&mut self) {
        if self.on_paper() {
            let at = self.spot();
            if let Some(p) = &mut self.paper {
                p.pick(at);
            }
            self.fresh = true;
            return;
        }
        if let Some(at) = self.under() {
            self.fresh = true;
            self.pick_at(at);
        }
    }

    pub(crate) fn pick_at(&mut self, at: usize) {
        let doc = self.ed.doc();
        let game = doc.ground();
        if self.hand.kit == Kit::Height {
            self.hand.level = doc.get(Layer::Height, at).into();
            self.hand.from_start = false;
            self.hand.heights = Heights::Level;
            return;
        }
        if self.hand.kit == Kit::Resources {
            if let Some((r, n)) = Resource::read(doc.get(Layer::Resource, at)).filter(|r| r.1 > 0) {
                (self.hand.resource, self.hand.amount) = (r, n.into());
            }
            return;
        }
        if let Some(n) = self.thing_under(at) {
            self.picked = Some(Picked::Thing(n, doc.things()[n].clone()));
            return self.one_more();
        }
        if let Some(p) = self.start_near(at, 2) {
            self.picked = Some(Picked::Start(p));
            return self.one_more();
        }
        self.picked = None;
        let object = doc.object(at).to_string();
        if !object.is_empty() {
            let stem = look::stem(&object);
            if let Some(s) = look::stocks(game, doc.landscape()).into_iter().find(|s| s.name == stem) {
                self.choose_kit(Kit::Nature);
                self.hand.mixing = false;
                return self.run(Do::Stock(Rc::new(s)));
            }
        }
        let id = look::meant(game, doc.get(Layer::Ground, at));
        if look::grounds(doc).iter().any(|g| g.id == id) {
            self.choose_kit(Kit::Ground);
            self.hand.mixing = false;
            self.run(Do::Ground(id));
        }
    }

    pub(crate) fn place_thing(&mut self, at: usize) {
        let kind = self.hand.thing_kind();
        let name = self.hand.things[self.hand.kind.min(3)].clone();
        let (x, y) = self.ed.grid().xy(at);
        let (game, players) = (self.ed.doc().ground(), self.ed.doc().info().players.len());
        if name.is_empty() || names::thing_number(game, kind, &houses::turned(&name)[0]).is_none() {
            return;
        }
        let owner = if kind == ThingKind::Goods { 0 } else { self.hand.master() };
        if usize::from(owner) > players {
            return self.refused("map-no-player");
        }
        let thing = Thing { kind, name: 0, x, y, owner, amount: 1, garrison: Vec::new(), marks: 0 };
        remember(&mut self.recent.things, name.clone());
        match (kind, self.rules()) {
            (ThingKind::Building, Some(h)) => self.build(&*h, &name, at, thing),
            (ThingKind::Goods, _) => self.pile(&name, at, thing),
            _ => {
                if let (true, Err(why)) = (kind != ThingKind::Building, self.can_be(&name, at)) {
                    return self.refused(why);
                }
                let done = self.ed.place_thing(&houses::turned(&name)[0], thing);
                self.worked(done);
            }
        }
    }

    /// Builds as a match would, with soldiers in guard houses.
    fn build(&mut self, rules: &dyn Houses, name: &str, at: usize, mut thing: Thing) {
        let (doc, owner) = (self.ed.doc(), thing.owner);
        let state = self.map_state();
        let game = doc.ground();
        let first = houses::turned(name).swap_remove(0);
        let plan = houses::tribes(doc, owner).into_iter().find_map(|t| rules.plan(game, t, &first));
        self.ed.begin("place");
        if let Some((close, bows)) = plan.map(|p| p.places).filter(|p| *p != (0, 0)) {
            let all = houses::soldiers(game);
            let mut men = self.hand.men.clone().unwrap_or_default();
            // as many as there is room for
            let mut room = [close, bows];
            men.retain_mut(|(kind, n)| {
                let Some((_, shoots)) = all.iter().find(|k| k.0 == *kind) else { return false };
                let room = &mut room[usize::from(*shoots)];
                *n = (*n).min(*room);
                *room -= *n;
                *n > 0
            });
            if men.is_empty() {
                men.extend(all.iter().find(|k| k.1 == (close == 0)).map(|k| (k.0.clone(), 1)));
            }
            thing.garrison = men.iter().filter_map(|m| Some((self.ed.name(&m.0).ok()?, m.1))).collect();
        }
        let done = self.ed.build(rules, state, &Wish { name, owner, at, instead: None }, &thing);
        match done {
            Ok(n) => {
                self.ed.commit();
                self.rumble(wusel_input::feel::DONE);
                if n < self.ed.images().of(self.ed.grid(), at).len() {
                    self.tell("map-not-everywhere");
                }
            }
            Err(why) => {
                self.ed.abort();
                self.no_place(why);
            }
        }
    }

    /// Puts goods down: on a pile of the same it gets higher, on another one there is no room.
    fn pile(&mut self, name: &str, at: usize, thing: Thing) {
        if let Err(why) = self.can_be(name, at) {
            return self.refused(why);
        }
        let g = *self.ed.grid();
        self.ed.begin("place");
        let mut why = None;
        for (i, _) in self.ed.images().of(&g, at) {
            let there = self.ed.doc().things().iter().position(|t| t.kind == ThingKind::Goods && g.index(t.x, t.y) == Some(i));
            let Ok(id) = self.ed.name(name) else { continue };
            let (x, y) = g.xy(i);
            match there.map(|n| (n, self.ed.doc().things()[n].clone())) {
                Some((n, t)) if t.name == id => {
                    let amount = t.amount.saturating_add(self.hand.count).min(PILE as u8);
                    self.ed.set_thing(n, Thing { amount, ..t });
                }
                Some(_) => why = Some("map-no-place-taken"),
                None => {
                    let new = Thing { name: id, x, y, amount: self.hand.count, ..thing.clone() };
                    if let Err(e) = self.ed.add_thing(new) {
                        log::warn!("a pile of goods: {e}");
                    }
                }
            }
        }
        self.ed.commit();
        if let Some(why) = why {
            self.refused(why);
        }
    }
}

/// The newest first, each once, not too many.
fn remember<T: PartialEq>(list: &mut Vec<T>, new: T) {
    list.retain(|x| *x != new);
    list.insert(0, new);
    list.truncate(12);
}
