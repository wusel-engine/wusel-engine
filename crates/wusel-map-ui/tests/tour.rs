// SPDX-License-Identifier: GPL-3.0-or-later

//! Every tool of the editor in every game, used with real clicks: something has to happen, it has
//! to be what the tool says, one step back brings everything back, and the next one does it again.
//! `cargo test -p wusel-map-ui --test tour -- --nocapture` prints the table.
//!
//! The buildings of Settlers III follow the rules of a match. Those of Settlers IV need its files
//! for that; without them everybody can build anywhere.

use crate::person;
use person::{Person, screens, skin, terrain};
use std::{path::PathBuf, sync::Arc};
use wusel_input::{device::MouseButton, key::Key};
use wusel_map::{
    doc::{Document, Game, Info, Layer, Player, Resource, Thing, ThingKind},
    edit::Editor,
    grid::hex,
    houses::{self, Houses, Wish},
    names,
    rings::Grow,
    terrain::MOUNTAIN,
    tools::Tool,
};
use wusel_map_ui::{
    canvas::plain::Plain,
    hand::{HEIGHTS, height_key},
    look,
};
use wusel_match::{GameId, files, houses::Rulers};
use wusel_ui::node::id;

const SIDE: u16 = 128;

/// Everything there is on a map.
#[derive(Clone, PartialEq)]
struct Shot {
    size: (u16, u16),
    layers: Vec<Vec<u16>>,
    things: Vec<Thing>,
    info: Info,
}

impl Shot {
    fn of(p: &Person) -> Shot {
        let d = p.desk.doc();
        Shot { size: d.size(), layers: Layer::ALL.iter().map(|l| d.full_layer(*l).to_vec()).collect(), things: d.things().to_vec(), info: d.info().clone() }
    }

    fn layer(&self, l: Layer) -> &[u16] {
        &self.layers[l as usize]
    }

    fn count(&self, l: Layer, is: impl Fn(u16) -> bool) -> usize {
        self.layer(l).iter().filter(|v| is(**v)).count()
    }
}

/// More points of such a kind than before.
fn more(l: Layer, is: impl Fn(u16) -> bool) -> impl Fn(&Shot, &Shot) -> bool {
    move |a, b| b.count(l, &is) > a.count(l, &is)
}

fn changed(l: Layer) -> impl Fn(&Shot, &Shot) -> bool {
    move |a, b| a.layer(l) != b.layer(l)
}

/// Does something; if that is impossible, why.
fn tried(act: impl FnOnce()) -> Option<String> {
    let e = std::panic::catch_unwind(std::panic::AssertUnwindSafe(act)).err()?;
    let why = e.downcast_ref::<String>().cloned().or_else(|| e.downcast_ref::<&str>().map(|s| s.to_string()));
    Some(why.unwrap_or_else(|| "it fails".into()).chars().take(300).collect())
}

struct Tour {
    p: Person,
    game: Game,
    rulers: Arc<Rulers>,
    /// Another number for every question.
    asked: u64,
    /// What was done and what was wrong with it.
    rows: Vec<(String, Vec<String>)>,
    /// Points of the map with the place on the screen where they are.
    places: Vec<(usize, (f32, f32))>,
}

/// Land for everything: a meadow with a mountain in the east, a lake in the west and hills in the
/// north.
fn land(game: Game) -> Document {
    let mut e = Editor::new(Document::new(game, 0, SIDE, SIDE).unwrap());
    let grid = *e.grid();
    let middle = grid.index(SIDE / 2, SIDE / 2).unwrap();
    let there = |a: i32, b: i32, r: i32| grid.around(grid.at(grid.hex(middle) + hex(a, b)).unwrap(), r);
    if game.has_rings() {
        for (key, cells) in [("grass", there(0, 0, 54)), ("mountain", there(26, 0, 11)), ("water_1", there(-26, 0, 9))] {
            let id = if key == "mountain" { MOUNTAIN } else { terrain(game, key) };
            e.fill(&Tool::Ground { mix: vec![(id, 1)], grow: Grow::Auto }, &cells, 100, 1).unwrap();
        }
    } else {
        let all = look::grounds(e.doc());
        let find = |words: &[&str]| all.iter().find(|g| words.iter().any(|w| g.name.contains(w))).map(|g| g.id);
        for (id, cells) in [(find(&["mountain", "berg"]), there(26, 0, 9)), (find(&["water", "wasser"]), there(-26, 0, 8))] {
            let id = id.unwrap_or_else(|| panic!("{game:?}: {:?}", all.iter().map(|g| &g.name).collect::<Vec<_>>()));
            e.fill(&Tool::Ground { mix: vec![(id, 1)], grow: Grow::Auto }, &cells, 100, 1).unwrap();
        }
    }
    for t in [Tool::Raise(12), Tool::Rough(-6, 6)] {
        e.fill(&t, &there(8, -16, 7), 100, 1).unwrap();
    }
    let tribe = match game {
        Game::S3 => "s3:roman",
        Game::S4 => "s4:roman",
        _ => "",
    };
    e.edit_info("players", |i| i.players = vec![Player { tribe: tribe.into(), ..Player::default() }, Player::default()]);
    let doc = e.doc().clone();
    // (nothing to take back)
    wusel_map::file::read(&wusel_map::file::write(&doc)).unwrap()
}

impl Tour {
    fn new(game: Game) -> Tour {
        let s4 = files::folder(GameId::S4).filter(|_| game == Game::S4);
        let rulers = Arc::new(Rulers::new(move || wusel_game::rules::Rules::load(&s4?, true).ok().map(Arc::new)));
        let screen = screens()[1].1;
        let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("map-editor-tour-{}", game.prefix()));
        _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        let canvas = |_: &Document| Box::new(Plain::new(person::FORMAT)) as Box<dyn wusel_map_ui::Canvas>;
        let p = Person::knowing(Some(rulers.clone()), canvas, skin("living", screen), "en", screen, land(game), &folder);
        let mut t = Tour { p, game, rulers, asked: 1 << 60, rows: Vec::new(), places: Vec::new() };
        // the whole land between the panels
        while t.p.desk.point(t.p.land(-0.35, 0.0)).is_none_or(|i| t.p.desk.doc().grid().xy(i).0 > 40) {
            let (x, y) = t.p.land(0.0, 0.0);
            t.p.point(x, y);
            t.p.wheel(-1.0);
            assert!(t.p.now < 60.0, "{game:?}: the map does not get smaller");
        }
        t.p.wait(0.5);
        t.look_around();
        t
    }

    fn look_around(&mut self) {
        self.places.clear();
        for y in -34..=34 {
            for x in -40..=40 {
                let at = self.p.land(x as f32 / 80.0, y as f32 / 80.0);
                self.places.extend(self.p.desk.point(at).map(|i| (i, at)));
            }
        }
    }

    fn doc(&self) -> &Document {
        self.p.desk.doc()
    }

    /// On the screen, the point so many steps from the middle of the map.
    fn at(&self, a: i32, b: i32) -> (f32, f32) {
        let g = self.doc().grid();
        let there = g.at(g.hex(g.index(SIDE / 2, SIDE / 2).unwrap()) + hex(a, b)).unwrap();
        let near = self.places.iter().min_by_key(|p| g.distance(p.0, there)).unwrap();
        assert!(self.p.desk.point(near.1) == Some(near.0) && g.distance(near.0, there) < 4, "the map has moved by itself");
        near.1
    }

    fn kit(&mut self, name: &str) {
        self.p.click(id(&format!("tool-{name}")));
    }

    /// Somebody does something, and `right` looks at the map before and after it.
    fn does(&mut self, what: &str, act: impl FnOnce(&mut Tour), right: impl Fn(&Shot, &Shot) -> bool) {
        let before = Shot::of(&self.p);
        let mut wrong: Vec<String> = Vec::new();
        wrong.extend(tried(|| act(self)));
        self.p.wait(0.1);
        let after = Shot::of(&self.p);
        if after == before {
            wrong.push("nothing happens".into());
        } else if !right(&before, &after) {
            wrong.push("something else happens".into());
        }
        let mut steps = 0;
        while Shot::of(&self.p) != before && steps < 10 {
            self.p.ctrl(Key::KeyZ);
            steps += 1;
        }
        if Shot::of(&self.p) != before {
            wrong.push("cannot be taken back".into());
        } else {
            (0..steps).for_each(|_| self.p.ctrl(Key::KeyY));
            if Shot::of(&self.p) != after {
                wrong.push("is not the same when done again".into());
            }
            (0..steps).for_each(|_| self.p.ctrl(Key::KeyZ));
            if steps > 1 {
                wrong.push("takes several steps back".into());
            }
        }
        self.rows.push((what.into(), wrong));
    }

    /// Paints a short line with the tool in the hand, and its opposite.
    fn both(&mut self, what: &str, (a, b): (i32, i32), right: impl Fn(&Shot, &Shot) -> bool, against: impl Fn(&Shot, &Shot) -> bool) {
        let (from, to) = (self.at(a, b), self.at(a + 3, b));
        self.does(what, |t| t.p.drag(MouseButton::Left, from, to), right);
        let other = format!("{what}, the opposite");
        self.p.drag(MouseButton::Left, from, to);
        self.does(&other, |t| t.against(from, to), against);
        self.p.ctrl(Key::KeyZ);
    }

    fn against(&mut self, from: (f32, f32), to: (f32, f32)) {
        self.p.hold(Key::ControlLeft, true);
        self.p.drag(MouseButton::Left, from, to);
        self.p.hold(Key::ControlLeft, false);
    }

    /// Takes the thing with this number from the page with all of them.
    fn take(&mut self, n: usize) {
        self.p.click(id("more"));
        let row = format!("more:{n}");
        if !self.p.has(&row) {
            // farther down in a long list
            self.p.desk.interface().focus(0, id("all"), n);
            self.p.wait(0.4);
        }
        self.p.click(id(&row));
        self.p.wait(0.2);
        if self.p.has("search") {
            self.p.key(Key::Escape);
            self.p.wait(0.2);
        }
    }

    /// The next value of a line of the panel: a switch, or the arrow at the right of a choice.
    fn next(&mut self, line: &str) {
        self.press_at(line, 0.93);
    }

    /// Takes the knob of a line of the panel to a part of its way.
    fn pull(&mut self, line: &str, part: f32) {
        // (the number is behind it)
        self.press_at(line, 0.1 + 0.45 * part);
    }

    fn press_at(&mut self, line: &str, part: f32) {
        self.p.show(id(line));
        // (the name is above it)
        let r = self.p.place_of(id(line)).unwrap();
        self.p.press(MouseButton::Left, (r.x + r.w * part, r.y + r.h * 0.7));
        self.p.wait(0.2);
    }

    /// Without a tool and with nothing chosen.
    fn rest(&mut self) {
        self.kit("ground");
        self.kit("select");
    }

    /// A place in view where a player can build this, by the rules of a match.
    fn site(&mut self, name: &str, owner: u8) -> Option<(f32, f32)> {
        self.asked += 1;
        let (doc, state) = (self.p.desk.doc(), self.asked);
        let g = doc.grid();
        let xy = |i: usize| (g.xy(i).0 / 32, g.xy(i).1 / 32);
        let mut all: Vec<&(usize, (f32, f32))> = self.places.iter().collect();
        all.sort_by_key(|p| (xy(p.0), p.0));
        let fits = |i: usize| houses::turned(name).iter().any(|n| self.rulers.look(doc, state, &Wish { name: n, owner, at: i, instead: None }).is_ok());
        // away from the edge of the screen's places, for the pointer means points, not pixels
        all.iter().find(|p| fits(p.0)).map(|p| p.1)
    }

    fn done(self) {
        let broken: Vec<_> = self.rows.iter().filter(|r| !r.1.is_empty()).collect();
        for (what, wrong) in &self.rows {
            println!("{:<9} | {what:<44} | {}", self.game.prefix(), if wrong.is_empty() { "works".into() } else { wrong.join(", ") });
        }
        assert!(broken.is_empty(), "{:?}: {broken:#?}", self.game);
    }

    // ---- the tools ----

    fn grounds(&mut self) {
        self.kit("ground");
        let game = self.game;
        let all = look::grounds(self.doc());
        let of = move |v: u16| look::meant(game, v);
        for (n, g) in all.iter().enumerate() {
            self.take(n);
            let to = self.at(2, 6);
            let id = g.id;
            // (what is there already does not change)
            if of(self.doc().get(Layer::Ground, self.p.desk.point(to).unwrap())) == id {
                continue;
            }
            self.does(&format!("ground {}", g.name), |t| t.p.press(MouseButton::Left, to), more(Layer::Ground, move |v| of(v) == id));
        }
        let water = all.iter().position(|g| g.name.contains("water")).unwrap();
        self.take(water);
        let is_water = move |v: u16| of(v) == all[water].id;
        self.both("ground, water and back", (4, 4), more(Layer::Ground, &is_water), |a, b| a.layer(Layer::Ground) != b.layer(Layer::Ground));
        let to = self.at(0, 8);
        for (line, values) in [("shape", 3), ("edge", 3)] {
            for n in 0..values {
                self.does(&format!("ground, {line} {n}"), |t| t.p.press(MouseButton::Left, to), more(Layer::Ground, &is_water));
                self.next(line);
            }
        }
        if game.has_rings() {
            for n in 0..3 {
                self.does(&format!("ground, grow {n}"), |t| t.p.drag(MouseButton::Left, to, t.at(5, 8)), changed(Layer::Ground));
                self.next("grow");
            }
        }
        self.pull("size", 0.9);
        self.does("ground, larger", |t| t.p.press(MouseButton::Left, to), move |a, b| b.layer(Layer::Ground).iter().zip(a.layer(Layer::Ground)).filter(|x| x.0 != x.1).count() > 100);
        self.pull("size", 0.1);
        self.next("flood");
        let lake = self.at(-26, 0);
        self.take(0);
        self.does("ground, a whole area", |t| t.p.press(MouseButton::Left, lake), changed(Layer::Ground));
        self.next("flood");
        self.next("mixing");
        self.take(water);
        self.does("ground, a mix", |t| t.p.press(MouseButton::Left, to), changed(Layer::Ground));
        self.next("mixing");
    }

    fn heights(&mut self) {
        self.kit("height");
        let sum = |s: &Shot| s.layer(Layer::Height).iter().map(|h| i64::from(*h)).sum::<i64>();
        for h in HEIGHTS {
            let key = height_key(h);
            self.p.click(id(&format!("heights-{key}")));
            // (on the hills there is something to do for each)
            let (at, to) = (self.at(8, -16), self.at(10, -14));
            let hold = move |t: &mut Tour| {
                t.p.point(at.0, at.1);
                t.p.button(MouseButton::Left, true);
                t.p.wait(0.4);
                t.p.point(to.0, to.1);
                t.p.wait(0.4);
                t.p.button(MouseButton::Left, false);
            };
            self.does(&format!("heights, {key}"), hold, move |a, b| key != "raise" || sum(b) > sum(a));
            let lowers = move |a: &Shot, b: &Shot| key == "smooth" || sum(b) < sum(a);
            self.does(&format!("heights, {key}, the opposite"), |t| t.against(at, to), lowers);
        }
        self.p.click(id("heights-level"));
        self.next("from-start");
        self.pull("level", 0.6);
        let at = self.at(8, -16);
        self.does("heights, to a level", |t| t.p.press(MouseButton::Left, at), changed(Layer::Height));
        self.next("from-start");
        self.p.click(id("heights-raise"));
        self.pull("step", 0.7);
        self.does("heights, in larger steps", |t| t.p.press(MouseButton::Left, at), changed(Layer::Height));
    }

    fn plants(&mut self) {
        self.kit("nature");
        let all = look::stocks(self.game, self.doc().landscape());
        self.next("fitting");
        for (n, s) in all.iter().enumerate() {
            self.take(n);
            let (from, to) = (self.at(-6, 12), self.at(6, 12));
            self.does(&format!("plants, {}", s.name), |t| t.p.drag(MouseButton::Left, from, to), more(Layer::Object, |v| v != 0));
        }
        self.next("fitting");
        self.take(all.iter().position(|s| s.name.starts_with("mix:")).unwrap_or(0));
        self.both("plants that fit", (-4, 12), more(Layer::Object, |v| v != 0), |a, b| b.count(Layer::Object, |v| v != 0) < a.count(Layer::Object, |v| v != 0));
        let to = self.at(0, 12);
        self.pull("density", 0.9);
        self.does("plants, denser", |t| t.p.press(MouseButton::Left, to), more(Layer::Object, |v| v != 0));
        self.pull("spacing", 0.5);
        self.does("plants, farther apart", |t| t.p.press(MouseButton::Left, to), more(Layer::Object, |v| v != 0));
        self.next("replace");
        self.does("plants, instead of others", |t| t.p.press(MouseButton::Left, to), more(Layer::Object, |v| v != 0));
        self.next("replace");
        if self.game == Game::Widelands {
            for n in 0..5 {
                self.does(&format!("plants, age {n}"), |t| t.p.press(MouseButton::Left, to), more(Layer::Object, |v| v != 0));
                self.next("age");
            }
        }
        self.next("flood");
        self.does("plants, a whole area", |t| t.p.press(MouseButton::Left, to), more(Layer::Object, |v| v != 0));
        self.next("flood");
    }

    fn resources(&mut self) {
        self.kit("resources");
        for (n, r) in look::resources(self.game).iter().enumerate() {
            self.p.click(id(&format!("kind:{n}")));
            let r = *r;
            let is = move |v: u16| Resource::read(v).is_some_and(|x| x.0 == r && x.1 > 0);
            // (drinking water is under every meadow already)
            let amount = move |s: &Shot| s.layer(Layer::Resource).iter().filter_map(|v| Resource::read(*v)).filter(|x| x.0 == r).map(|x| u32::from(x.1)).sum::<u32>();
            let there = match r {
                Resource::Fish => (-25, 0),
                Resource::Water => (0, 10),
                _ => (24, 0),
            };
            self.both(&format!("resources, {r:?}"), there, move |a, b| amount(b) > amount(a), move |a, b| b.count(Layer::Resource, is) < a.count(Layer::Resource, is));
        }
        self.p.click(id("kind:0"));
        self.next("add");
        let rock = self.at(26, 0);
        let sum = |s: &Shot| s.layer(Layer::Resource).iter().filter_map(|v| Resource::read(*v)).map(|r| u32::from(r.1)).sum::<u32>();
        self.does("resources, more of them", |t| t.p.press(MouseButton::Left, rock), move |a, b| sum(b) > sum(a));
        self.next("add");
    }

    fn starts(&mut self) {
        self.kit("starts");
        for (n, a) in [(0, -8), (1, 12)] {
            self.p.click(id(&format!("kind:{n}")));
            let at = self.at(a, 10);
            self.does(&format!("start of player {}", n + 1), |t| t.p.press(MouseButton::Left, at), move |_, b| b.info.players[n].start.is_some());
            self.p.press(MouseButton::Left, at);
            let to = self.at(a, 16);
            self.does(&format!("start of player {}, moved", n + 1), |t| t.p.drag(MouseButton::Left, at, to), move |a, b| b.info.players[n].start != a.info.players[n].start && b.info.players[n].start.is_some());
            self.does(&format!("start of player {}, away", n + 1), |t| t.against(at, at), move |_, b| b.info.players[n].start.is_none());
        }
        self.does("one more player", |t| t.p.click(id("kind:2")), |a, b| b.info.players.len() == a.info.players.len() + 1);
        // chosen without a tool
        self.kit("select");
        let at = self.at(12, 10);
        self.p.press(MouseButton::Left, at);
        assert!(self.p.reads("Player 2") && self.p.has("move-it"), "{:?}: {:?}", self.game, self.p.texts());
        let to = self.at(12, 14);
        self.does("chosen start, moved", |t| { t.p.click(id("move-it")); t.p.press(MouseButton::Left, to) }, |a, b| b.info.players[1].start != a.info.players[1].start);
        self.does("chosen start, pulled", |t| t.p.drag(MouseButton::Left, at, to), |a, b| b.info.players[1].start != a.info.players[1].start);
        self.does("chosen start, away", |t| t.p.click(id("take-off")), |_, b| b.info.players[1].start.is_none());
        self.rest();
    }

    fn areas(&mut self) {
        self.kit("areas");
        let game = self.game;
        let to = (2, 10);
        if matches!(game, Game::S3 | Game::S4) {
            if game == Game::S4 {
                self.p.click(id("areas-owner"));
            }
            for n in 1..=2u16 {
                self.p.click(id(&format!("kind:{n}")));
                self.both(&format!("land of player {n}"), to, more(Layer::Owner, move |v| v == n), more(Layer::Owner, |v| v == 0));
            }
            // (whose land one paints is whose buildings come next)
            self.p.click(id("kind:1"));
        }
        if game == Game::S4 {
            self.p.click(id("areas-dark"));
            self.both("dark land", to, more(Layer::Dark, |v| v != 0), more(Layer::Dark, |v| v == 0));
        }
        if matches!(game, Game::S2 | Game::Widelands) {
            self.p.click(id("areas-animals"));
            for n in 0..look::animals(game).len().min(11) {
                self.p.click(id(&format!("kind:{n}")));
                self.both(&format!("animals, {}", look::animals(game)[n]), to, more(Layer::Animal, move |v| usize::from(v) == n + 1), more(Layer::Animal, |v| v == 0));
            }
            self.p.click(id("areas-harbour"));
            self.both("places for harbours", to, more(Layer::Harbour, |v| v != 0), more(Layer::Harbour, |v| v == 0));
        }
    }

    /// One building, settler, pile or ship after the other.
    fn things(&mut self) {
        let game = self.game;
        self.kit("things");
        self.p.click(id("kind-buildings"));
        let rules = self.rulers.knows(game);
        let tribe = self.doc().info().players[0].tribe.clone();
        let all: Vec<String> = look::things(game, ThingKind::Building)
            .into_iter()
            .filter(|n| !rules || self.rulers.plan(game, &tribe, &houses::turned(n)[0]).is_some())
            .collect();
        let tower = if game == Game::S3 { "s3:tower" } else { "s4:guardtowersmall" };
        let first = all.iter().position(|n| n == tower).unwrap();
        // the land for all others
        self.take(first);
        for (a, b) in [(0, 0), (22, -4), (-14, -4), (0, 26)] {
            let spot = if rules { self.near(tower, (a, b)) } else { self.at(a, b) };
            let lands = |s: &Shot| s.count(Layer::Owner, |v| v == 1);
            self.does(&format!("a guard house at {a}, {b}"), |t| t.p.press(MouseButton::Left, spot), move |a, b| b.things.len() == a.things.len() + 1 && (!rules || lands(b) > lands(a)));
            self.p.press(MouseButton::Left, spot);
        }
        let towers = self.doc().things().len();
        assert_eq!(towers, 4, "{game:?}: {:?}", self.p.texts());
        for (n, name) in all.iter().enumerate() {
            let Some(spot) = (if rules { self.site(name, 1) } else { Some(self.at(8, 8)) }) else {
                self.rows.push((format!("building {name}"), vec!["there is no place for it".into()]));
                continue;
            };
            self.take(n);
            self.does(&format!("building {name}"), |t| t.p.press(MouseButton::Left, spot), |a, b| b.things.len() == a.things.len() + 1);
        }
        // chosen: its soldiers, its owner, moved, one more, away
        self.rest();
        let (x, y) = { let t = &self.doc().things()[0]; (t.x, t.y) };
        let home = self.doc().grid().index(x, y).unwrap();
        let grid = self.doc().grid();
        let on = self.places.iter().min_by_key(|p| grid.distance(p.0, home)).unwrap().1;
        self.p.press(MouseButton::Left, on);
        assert!(self.p.has("owner") && self.p.has("move-it"), "{game:?}: {:?}", self.p.texts());
        // pressed again: the ground under it, and then the building once more
        for line in ["its-height", "owner"] {
            self.p.wait(0.5);
            self.p.press(MouseButton::Left, on);
            assert!(self.p.has(line), "{game:?} {line}: {:?}", self.p.texts());
        }
        if rules {
            self.does("chosen guard house, a better soldier", |t| t.pull("men:1", 0.95), |a, b| a.things.len() == b.things.len() && a.things != b.things);
        }
        self.does("chosen building, of somebody else", |t| t.next("owner"), |a, b| b.things.iter().filter(|t| t.owner == 2).count() > a.things.iter().filter(|t| t.owner == 2).count());
        let to = if rules { self.near(tower, (6, 10)) } else { self.at(6, 10) };
        self.does("chosen building, moved", |t| { t.p.click(id("move-it")); t.p.press(MouseButton::Left, to) }, |a, b| a.things.len() == b.things.len() && a.things != b.things);
        self.does("chosen building, pulled", |t| t.p.drag(MouseButton::Left, on, to), |a, b| a.things.len() == b.things.len() && a.things != b.things);
        self.does("one more like the chosen one", |t| { t.p.click(id("another")); t.p.press(MouseButton::Left, to) }, |a, b| b.things.len() == a.things.len() + 1);
        self.rest();
        self.p.press(MouseButton::Left, on);
        self.does("chosen building, away", |t| t.p.click(id("take-off")), |a, b| b.things.len() + 1 == a.things.len());
        self.kit("things");
        self.does("building, the opposite", |t| t.against(on, on), |a, b| b.things.len() + 1 == a.things.len());

        for (n, (kind, key)) in look::KINDS[look::kinds(game)].iter().enumerate().skip(1) {
            self.p.click(id(&format!("kind-{key}")));
            let all = look::things(game, *kind);
            let is_ship = |name: &str| ["s4:warship", "s4:ferry", "s4:transportship", "s3:cargo_ship", "s3:ferry"].contains(&name);
            for (n, name) in all.iter().enumerate() {
                self.take(n);
                let ship = is_ship(name);
                let spot = if ship { self.at(-26, 0) } else { self.at(-8, 14) };
                let kind = *kind;
                self.does(&format!("{key} {name}"), |t| t.p.press(MouseButton::Left, spot), move |a, b| b.things.len() == a.things.len() + 1 && b.things.last().is_some_and(|t| t.kind == kind));
            }
            let spot = self.at(-8, 14);
            self.take(all.iter().position(|name| !is_ship(name)).unwrap());
            self.p.press(MouseButton::Left, spot);
            self.does(&format!("{key}, the opposite"), |t| t.against(spot, spot), |a, b| b.things.len() + 1 == a.things.len());
            self.rest();
            self.p.press(MouseButton::Left, spot);
            // (those of the kinds before stand there as well)
            for _ in 1..n {
                self.p.wait(0.5);
                self.p.press(MouseButton::Left, spot);
            }
            assert!(self.p.has("move-it") && self.p.has("count") == (*kind == ThingKind::Goods), "{game:?} {key}: {:?}", self.p.texts());
            if *kind == ThingKind::Goods {
                self.does("chosen goods, more of them", |t| t.pull("count", 0.9), |a, b| b.things.last().unwrap().amount > a.things.last().unwrap().amount);
            }
            let to = self.at(-8, 18);
            self.does(&format!("chosen {key}, moved"), |t| { t.p.click(id("move-it")); t.p.press(MouseButton::Left, to) }, |a, b| a.things.len() == b.things.len() && a.things != b.things);
            self.does(&format!("chosen {key}, away"), |t| t.p.click(id("take-off")), |a, b| b.things.len() + 1 == a.things.len());
            self.rest();
            self.kit("things");
        }
    }

    /// The nearest place to one where this can be built.
    fn near(&mut self, name: &str, (a, b): (i32, i32)) -> (f32, f32) {
        self.asked += 1;
        let (doc, state) = (self.p.desk.doc(), self.asked);
        let g = doc.grid();
        let there = g.at(g.hex(g.index(SIDE / 2, SIDE / 2).unwrap()) + hex(a, b)).unwrap();
        let mut all: Vec<&(usize, (f32, f32))> = self.places.iter().collect();
        all.sort_by_key(|p| g.distance(p.0, there));
        let fits = |i: usize| self.rulers.look(doc, state, &Wish { name, owner: 1, at: i, instead: None }).is_ok();
        all.iter().find(|p| fits(p.0)).unwrap_or_else(|| panic!("{:?}: no place for {name} near {a}, {b}", self.game)).1
    }

    /// Without a tool: what is at a place, with its values.
    fn choosing(&mut self) {
        let game = self.game;
        self.kit("select");
        let at = self.at(4, 8);
        self.p.press(MouseButton::Left, at);
        let here = self.p.desk.point(at).unwrap();
        let height = move |s: &Shot| s.layer(Layer::Height)[here];
        self.does("a place, its height", |t| t.pull("its-height", 0.6), move |a, b| height(b) > height(a));
        let water = look::grounds(self.doc()).into_iter().find(|g| g.name.contains("water")).unwrap().id;
        let is_water = move |s: &Shot| look::meant(game, s.layer(Layer::Ground)[here]) == water;
        self.does("a place, its ground", |t| { t.p.click(id("its-ground")); t.p.click(id(&format!("there:{water}"))) }, move |a, b| !is_water(a) && is_water(b));
        let object = move |s: &Shot| s.layer(Layer::Object)[here];
        self.does("a place, what grows there", |t| { t.p.click(id("its-object")); t.p.click(id("there:0")) }, move |a, b| object(a) == 0 && object(b) != 0);
        for (line, l) in [("its-land", Layer::Owner), ("its-dark", Layer::Dark), ("its-harbour", Layer::Harbour), ("its-animal", Layer::Animal)] {
            if self.p.has(line) {
                self.does(&format!("a place, {line}"), |t| t.next(line), changed(l));
            }
        }
        self.p.ctrl(Key::KeyZ);
        self.does("one more like this place", |t| { let to = t.at(-26, 0); t.p.click(id("another")); t.p.press(MouseButton::Left, to) }, changed(Layer::Ground));
        self.rest();
        let rock = self.at(26, 0);
        self.p.press(MouseButton::Left, rock);
        self.does("a mountain, its ore", |t| t.next("its-resource"), changed(Layer::Resource));
        self.next("its-resource");
        self.does("a mountain, more of the ore", |t| t.pull("its-amount", 0.95), changed(Layer::Resource));
        self.does("a mountain, empty again", |t| t.p.click(id("empty-it")), more(Layer::Resource, |v| Resource::read(v).is_none_or(|r| r.1 == 0)));
        self.rest();

        // a box around the hills
        let (from, to) = (self.at(2, -20), self.at(14, -10));
        self.p.drag(MouseButton::Left, from, to);
        let free = self.at(0, 14);
        self.p.click(id("copy"));
        self.does("copied and put down", |t| { t.p.click(id("paste")); t.p.press(MouseButton::Left, free) }, changed(Layer::Height));
        self.rest();
        self.p.drag(MouseButton::Left, from, to);
        self.does("copied, turned and put down", |t| { t.p.click(id("turn")); t.p.click(id("paste")); t.p.press(MouseButton::Left, free) }, changed(Layer::Height));
        self.rest();
        self.p.drag(MouseButton::Left, from, to);
        self.does("copied, mirrored and put down", |t| { t.p.click(id("mirror")); t.p.click(id("paste")); t.p.press(MouseButton::Left, free) }, changed(Layer::Height));
        self.rest();
        // something to take away
        self.kit("nature");
        self.p.drag(MouseButton::Left, self.at(-6, 14), self.at(6, 14));
        self.kit("select");
        self.p.drag(MouseButton::Left, self.at(-10, 8), self.at(10, 20));
        let plants = |s: &Shot| s.count(Layer::Object, |v| v != 0);
        assert!(plants(&Shot::of(&self.p)) > 0, "{game:?}");
        self.does("everything in the box away", |t| t.p.click(id("delete")), move |a, b| plants(b) < plants(a));
        self.p.drag(MouseButton::Left, self.at(-10, 8), self.at(10, 20));
        self.does("cut out", |t| t.p.click(id("cut")), move |a, b| plants(b) < plants(a));
        self.rest();
        self.does("the whole map empty", |t| { t.p.click(id("select-all")); t.p.key(Key::Delete) }, move |_, b| plants(b) == 0);
        self.rest();
        self.p.ctrl(Key::KeyZ);
    }

    fn all(mut self) {
        let mut parts: Vec<(&str, fn(&mut Tour))> = vec![
            ("choosing", Tour::choosing),
            ("grounds", Tour::grounds),
            ("heights", Tour::heights),
            ("plants", Tour::plants),
            ("resources", Tour::resources),
            ("starts", Tour::starts),
        ];
        if self.game != Game::S1 {
            parts.push(("areas", Tour::areas));
        }
        if matches!(self.game, Game::S3 | Game::S4) {
            parts.push(("things", Tour::things));
        }
        for (name, part) in parts {
            // (whatever is in the way, the others are tried as well)
            if let Some(why) = tried(|| part(&mut self)) {
                self.rows.push((format!("everything after that, {name}"), vec![why]));
                for _ in 0..6 {
                    if self.p.has("tool-select") && !self.p.has("search") {
                        break;
                    }
                    self.p.key(Key::Escape);
                    self.p.wait(0.3);
                }
                self.kit("select");
                self.look_around();
            }
        }
        self.done();
    }
}

#[test]
fn settlers_1() {
    Tour::new(Game::S1).all();
}

#[test]
fn settlers_2() {
    Tour::new(Game::S2).all();
}

#[test]
fn settlers_3() {
    Tour::new(Game::S3).all();
}

#[test]
fn settlers_4() {
    Tour::new(Game::S4).all();
}

#[test]
fn widelands() {
    Tour::new(Game::Widelands).all();
}

/// The names of all things that can be put down have their number in the map's file.
#[test]
fn everything_has_a_number() {
    for game in [Game::S3, Game::S4] {
        for (kind, _) in look::KINDS {
            for name in look::things(game, kind) {
                let number = names::thing_number(game, kind, &houses::turned(&name)[0]);
                assert!(number.is_some(), "{game:?} {kind:?} {name}");
            }
        }
    }
}
