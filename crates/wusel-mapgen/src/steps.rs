// SPDX-License-Identifier: GPL-3.0-or-later

//! The steps of the generator, one after the other or one alone.

use crate::balance::{Report, balance_goods, balance_grounds, balance_land, report};
use crate::game::rules;
use crate::guide::{Guide, fit_homes, kept};
use crate::picture::{Preview, draw};
use crate::plan::{Class, Plan};
use crate::recipe::{Recipe, Values};
use crate::sketch::{Paint, Trouble};
use crate::space::{STEP, Same, Space};
use crate::{Error, GENERATOR, Note, Result, land, mountains, nature, num, starts, write};
use wusel_map::doc::{Document, Game};
use wusel_map::edit::Editor;
use wusel_map::grid::Grid;
use wusel_map::repeat::{Joined, Repeat};

type Run = fn(&mut Plan, &Values, u64);

/// One way a step has worked.
pub struct Version {
    /// The first [`GENERATOR`] that used it.
    pub since: u32,
    /// `None`: it was taken out; recipes that want it get the newest one.
    run: Option<Run>,
}

pub struct Step {
    /// Part of the seed: never change it.
    pub id: &'static str,
    /// For a progress bar.
    pub text: &'static str,
    /// Whether it can run alone on a map that is there.
    pub alone: bool,
    pub versions: &'static [Version],
}

const fn first(run: Run) -> [Version; 1] {
    [Version { since: 1, run: Some(run) }]
}

const STARTS: &[Version] =
    &[Version { since: 1, run: Some(starts_and_copies) }, Version { since: 2, run: Some(starts_in_groups) }];

/// All steps in their order. New ones can go anywhere.
#[rustfmt::skip]
pub const STEPS: &[Step] = &[
    Step { id: "starts", text: "Looking for places to begin", alone: false, versions: STARTS },
    Step { id: "land", text: "Raising land from the sea", alone: false, versions: &first(land::land) },
    Step { id: "mountains", text: "Folding mountains", alone: true, versions: &first(mountains::mountains) },
    Step { id: "grounds", text: "Spreading deserts and swamps", alone: true, versions: &first(mountains::grounds) },
    Step { id: "even_land", text: "Giving everybody the same room", alone: false, versions: &first(balance_land) },
    Step { id: "rivers", text: "Letting rivers run", alone: true, versions: &first(rivers) },
    Step { id: "harbours", text: "Looking for harbours", alone: true, versions: &first(nature::harbours) },
    Step { id: "beaches", text: "Bringing sand to the coasts", alone: true, versions: &first(mountains::beaches) },
    Step { id: "heights", text: "Shaping hills", alone: true, versions: &first(heights) },
    Step { id: "treasures", text: "Hiding treasures", alone: true, versions: &first(nature::treasures) },
    Step { id: "stones", text: "Scattering stones", alone: true, versions: &first(nature::stones) },
    Step { id: "forest", text: "Planting trees", alone: true, versions: &first(nature::forest) },
    Step { id: "ores", text: "Burying ores", alone: true, versions: &first(nature::ores) },
    Step { id: "fish", text: "Filling the sea with fish", alone: true, versions: &first(nature::fish) },
    Step { id: "even_goods", text: "Giving everybody the same", alone: false, versions: &first(balance_goods) },
    Step { id: "animals", text: "Letting animals go", alone: true, versions: &first(nature::animals) },
    Step { id: "dark", text: "Darkening the land", alone: true, versions: &first(nature::dark) },
    Step { id: "decoration", text: "Adding flowers", alone: true, versions: &first(nature::decoration) },
];

/// With a sketch the homes are made even once more: a drawn river takes its room where it is drawn.
fn rivers(plan: &mut Plan, set: &Values, seed: u64) {
    mountains::rivers(plan, set, seed);
    balance_grounds(plan, set, seed);
}

/// Levels harbours as well.
fn heights(plan: &mut Plan, set: &Values, seed: u64) {
    mountains::heights(plan, set, seed);
    if plan.harbour.contains(&true) {
        mountains::level_harbours(plan);
    }
}

fn starts_and_copies(plan: &mut Plan, set: &Values, seed: u64) {
    starts::starts(plan, set, seed);
    if !plan.same.near.is_empty() {
        // the same surroundings up to almost half of the way to the next
        let whole = (plan.spacing * STEP * 46 / 100).max(1);
        plan.same.near = (0..plan.len())
            .map(|i| {
                let left = (whole - plan.first_distance[i]).clamp(0, whole / 3);
                (plan.sites[plan.nearest[i] as usize] as u32, (left * 256 / (whole / 3).max(1)) as u16)
            })
            .collect();
    }
}

/// The same, and flags on a mirrored sheet that belong together stay images of each other.
fn starts_in_groups(plan: &mut Plan, set: &Values, seed: u64) {
    if let Some(guide) = &mut plan.guide {
        guide.join_images(&plan.space);
    }
    starts_and_copies(plan, set, seed);
}

/// The version of a step for a recipe, and whether it is another one than the
/// recipe was made with.
fn choose(versions: &[Version], generator: u32) -> Option<(Run, bool)> {
    let wanted = versions.iter().rfind(|v| v.since <= generator);
    match wanted.and_then(|v| v.run) {
        Some(run) => Some((run, false)),
        None => versions.iter().rev().find_map(|v| v.run).map(|run| (run, true)),
    }
}

/// A finished map.
pub struct Map {
    pub doc: Document,
    pub report: Report,
    /// By player; 0 = no team.
    pub teams: Vec<u8>,
    pub notes: Vec<Note>,
    /// With a sketch: what cannot work as it was drawn.
    pub troubles: Vec<Trouble>,
    /// With a sketch: by what was painted the number of cells, and how many
    /// of them became it.
    pub kept: Vec<(Paint, u32, u32)>,
}

/// Makes a map step by step. Between two steps the caller can show how far it
/// is, or stop by dropping it.
pub struct Generator {
    recipe: Recipe,
    set: Values,
    seed: u64,
    pub(crate) plan: Plan,
    next: usize,
}

impl Generator {
    pub fn new(recipe: &Recipe) -> Result<Self> {
        let game = recipe.game();
        if recipe.is_world() {
            return Err(Error::World);
        }
        let seed = recipe.number();
        let mut set = recipe.values();
        let mut notes = Vec::new();
        let (w, h) = size(game, &mut set, &mut notes);
        // (this machine is asked before it works for long on land that it cannot play on)
        if w.max(h) > crate::settings::usual_largest(game) {
            wusel_map::memory::check(game, w as u64 * h as u64, set.n("players").max(1) as u64)?;
        }
        let grid = Grid::new(game, w as u16, h as u16);
        if let Some(sketch) = recipe.sketch.as_ref().filter(|_| set.word("symmetry") == "auto") {
            // the drawing has one, or it has none
            set.put("symmetry", own_symmetry(sketch, game));
        }
        let (images, copies) = starts::choose_symmetry(&grid, &set, seed, &mut notes);
        let landscape = match set.word("theme") {
            "wasteland" => 1,
            "winter" => 2,
            // only Widelands has it
            "desert" => 3,
            _ => 0,
        };
        let mut plan = Plan::new(Space::new(game, grid, images), landscape);
        plan.notes = notes;
        if copies {
            // filled in when the starts are known
            plan.same = Same { near: vec![(0, 0)] };
        }
        land::decide_style(&mut plan, &mut set, seed);
        if let Some(sketch) = &recipe.sketch {
            plan.guide = Some(Guide::new(&plan.space, sketch, &set, num::hash(seed, "sketch")));
        }
        Ok(Generator { recipe: recipe.clone(), set, seed, plan, next: 0 })
    }

    /// Runs the next step; `false` if there is none left.
    pub fn step(&mut self) -> bool {
        let Some(step) = STEPS.get(self.next) else { return false };
        self.next += 1;
        let versions = step.versions;
        if let Some((run, is_other)) = choose(versions, self.recipe.generator) {
            if is_other {
                self.plan.notes.push(Note::StepGone { step: step.id });
            }
            run(&mut self.plan, &self.set, num::hash(self.seed, step.id));
        }
        if step.id == "starts" && self.plan.guide.is_some() {
            fit_homes(&mut self.plan, &mut self.set);
        }
        self.next < STEPS.len()
    }

    /// What cannot work as it was drawn; complete after the first step.
    pub fn troubles(&self) -> &[Trouble] {
        self.plan.guide.as_ref().map_or(&[], |g| &g.troubles)
    }

    /// Steps done, all steps, and what comes next.
    pub fn progress(&self) -> (usize, usize, &'static str) {
        (self.next, STEPS.len(), STEPS.get(self.next).map_or("Done", |s| s.text))
    }

    /// A picture of what is there so far. `slanted`: as Settlers III and IV
    /// show their maps.
    pub fn preview(&self, side: usize, slanted: bool, ores: bool) -> Preview {
        let repeat = self.recipe.repeat();
        if repeat.copies() == 1 {
            return draw(&self.plan, &self.set, side, slanted, ores);
        }
        let game = self.plan.game();
        let one = (side / usize::from(repeat.across.max(repeat.down))).max(2);
        draw(&self.plan, &self.set, one, false, ores).several(repeat, slanted && game.is_slanted(), game == Game::S1)
    }

    /// Runs what is left and writes the map.
    pub fn finish(mut self) -> Result<Map> {
        while self.step() {}
        let report = report(&self.plan);
        let kept = kept(&self.plan).unwrap_or_default();
        let troubles = self.troubles().to_vec();
        let doc = write::document(&self.plan, &self.set, &self.recipe, self.seed)?;
        let mut notes = std::mem::take(&mut self.plan.notes);
        if self.recipe.generator > GENERATOR {
            notes.push(Note::Newer { generator: self.recipe.generator });
        }
        notes.extend(write::losses(&self.plan, self.recipe.repeat().copies()));
        let mut seen = Vec::new();
        notes.retain(|n| !seen.contains(n) && { seen.push(n.clone()); true });
        let one = Map { doc, report, teams: self.plan.teams, notes, troubles, kept };
        several(one, self.recipe.repeat())
    }
}

/// The finished map as often as the recipe says: every copy with its own
/// players and teams, one as good as the other.
fn several(one: Map, repeat: Repeat) -> Result<Map> {
    let players = one.report.goods.len();
    if repeat.copies() == 1 || players == 0 {
        return Ok(one);
    }
    let large = wusel_map::repeat::document_for(&one.doc, repeat, players)?;
    let copies = (large.doc.info().players.len() / players).max(1);
    let Report { goods, reach, lands, difference } = one.report;
    // whoever lives on one land can walk to the next copy as well
    let apart = large.joined == Joined::BySea || lands.iter().any(|l| *l != lands[0]);
    let next = lands.iter().max().map_or(0, |l| l + 1);
    let groups = one.teams.iter().copied().max().unwrap_or(0);
    let of_copy = 0..copies;
    let team = |copy: usize, t: u8| if t == 0 { 0 } else { u8::try_from(copy * usize::from(groups) + usize::from(t)).unwrap_or(0) };
    let report = Report {
        goods: of_copy.clone().flat_map(|_| goods.iter().copied()).collect(),
        reach,
        lands: of_copy.clone().flat_map(|c| lands.iter().map(move |l| l + if apart { c as u32 * next } else { 0 })).collect(),
        difference,
    };
    let teams = of_copy.flat_map(|c| one.teams.iter().map(move |t| team(c, *t))).collect();
    Ok(Map { doc: large.doc, report, teams, ..one })
}

/// The symmetry a drawing has by itself, or only equal surroundings.
fn own_symmetry(sketch: &crate::Sketch, game: Game) -> &'static str {
    let grid = sketch.grid(game);
    let words = [
        "eight", "four_mirrors", "both_diagonals", "sixth_turns", "third_turns", "repeat_both", "left_right", "up_down", "diagonal",
        "antidiagonal", "half_turn", "repeat_across", "repeat_down",
    ];
    let has = |w: &&str| crate::space::symmetry(&grid, w).is_some_and(|images| sketch.evenness(&grid, &images) >= 96);
    words.into_iter().find(has).unwrap_or("copies")
}

/// Width and height, large enough for all players.
fn size(game: Game, set: &mut Values, notes: &mut Vec<Note>) -> (i32, i32) {
    let table = crate::settings::about(game);
    let limits = table.iter().find(|s| s.id == "size").map(|s| &s.kind);
    let (step, most) = match limits {
        Some(crate::settings::Kind::Amount { step, max, .. }) => (*step, *max),
        _ => (16, 512),
    };
    // (more people do not make it larger than usual, only who wants that does)
    let most = most.min(crate::settings::usual_largest(game).max(set.n("size")).max(set.n("height")));
    let least = starts::least_size(game, set.n("players"), set.n("edge"));
    let least = ((least + step - 1) / step * step).min(most);
    let round = |n: i32| n / step * step;
    let w = round(set.n("size").max(step));
    let h = if set.n("height") > 0 { round(set.n("height").max(step)) } else { w };
    // a narrow map is large enough if it is long
    let (mut new_w, mut new_h) = (w.max(least / 2), h.max(least / 2));
    (new_w, new_h) = ((new_w + step - 1) / step * step, (new_h + step - 1) / step * step);
    while i64::from(new_w) * i64::from(new_h) < i64::from(least) * i64::from(least) && new_w.min(new_h) < most {
        if new_w <= new_h { new_w += step } else { new_h += step }
    }
    if game.has_rings() {
        new_w = new_w.max(new_h);
        new_h = new_w;
    }
    if (new_w, new_h) != (w, h) {
        notes.push(Note::Larger { from: w.min(h), to: new_w.min(new_h) });
    }
    // a start needs its place and way to the next one
    let widest = new_w.min(new_h) / 2 - set.n("edge") - 8;
    let area = set.n("start_area");
    let part = num::root(i64::from(new_w) * i64::from(new_h) / i64::from(set.n("players").max(1)));
    let fit = area.min(widest * 2 / 3).min(part * 36 / 100).min(rules(game).starts / 2 + new_w.min(new_h) / 12).max(5);
    set.put("start_area", fit);
    (new_w, new_h)
}

/// The whole map at once.
pub fn generate(recipe: &Recipe) -> Result<Map> {
    Generator::new(recipe)?.finish()
}

/// The steps a picture shows, so that a slider can be followed by the eye.
/// The map is the same, only without what makes starts equal in goods.
pub fn preview(recipe: &Recipe, side: usize, slanted: bool, ores: bool) -> Result<Preview> {
    let mut g = Generator::new(recipe)?;
    while g.next < STEPS.len() {
        if matches!(STEPS[g.next].id, "even_goods" | "animals" | "decoration") || !ores && STEPS[g.next].id == "ores" {
            g.next += 1;
        } else {
            g.step();
        }
    }
    Ok(g.preview(side, slanted, ores))
}

/// The grounds a step makes; what it puts on them it takes away itself.
fn makes(step: &str, class: Class) -> bool {
    match step {
        "mountains" => class.is_high(),
        "grounds" => matches!(class, Class::Desert | Class::Swamp | Class::Mud | Class::Dry),
        "rivers" => class == Class::River,
        "beaches" => class == Class::Beach,
        _ => false,
    }
}

/// Runs steps of the generator on the map in an editor: only forests, only
/// ores and so on, by the settings and the seed of the recipe. `area`: the
/// points that may change; `None` = all. It is one undo step, and a symmetry
/// that is switched on in the editor is kept.
pub fn apply(editor: &mut Editor, recipe: &Recipe, steps: &[&str], area: Option<&[usize]>) -> Result<Vec<Note>> {
    let game = editor.doc().ground();
    let mut recipe = recipe.clone();
    if recipe.game() != game {
        recipe.set_game(game);
    }
    let list: Vec<&Step> = steps
        .iter()
        .map(|id| STEPS.iter().find(|s| s.id == *id && s.alone).ok_or_else(|| Error::Step((*id).to_owned())))
        .collect::<Result<_>>()?;
    let space = || Space::new(game, *editor.grid(), editor.images().clone());
    let old = write::read(editor.doc(), space())?;
    let mut plan = write::read(editor.doc(), space())?;
    if let Some(area) = area {
        plan.area = vec![false; plan.len()];
        for &i in area.iter().filter(|&&i| i < old.len()) {
            for j in plan.space.orbit(i) {
                plan.area[j] = true;
            }
        }
    }
    let seed = recipe.number();
    let mut set = recipe.values();
    land::decide_style(&mut plan, &mut set, seed);
    // mountains and rivers need their heights
    let shapes = |id: &str| matches!(id, "mountains" | "rivers" | "harbours");
    let mut heights_after = false;
    for (n, step) in list.iter().enumerate() {
        // a step replaces what it has made before
        for i in 0..plan.len() {
            if plan.may(i) && makes(step.id, plan.class[i]) {
                plan.class[i] = Class::Grass;
            }
        }
        if let Some((run, _)) = choose(step.versions, recipe.generator) {
            run(&mut plan, &set, num::hash(seed, step.id));
        }
        heights_after |= shapes(step.id) && !list[n..].iter().any(|s| s.id == "heights");
    }
    if heights_after {
        let changed = |i: usize| old.class[i] != plan.class[i] || old.harbour[i] != plan.harbour[i];
        let near = plan.space.far(if plan.has_triangles() { 2 } else { 6 }, changed);
        let area = std::mem::replace(&mut plan.area, near.iter().map(|&d| d != crate::space::FAR).collect());
        let kept = plan.height.clone();
        heights(&mut plan, &set, num::hash(seed, "heights"));
        for i in 0..plan.len() {
            if !plan.area[i] || !area.is_empty() && !area[i] {
                plan.height[i] = kept[i];
            }
        }
        plan.area = area;
    }
    for i in 0..plan.len() {
        // nothing stays standing in new water, no ore in new meadows
        if old.class[i] != plan.class[i] && plan.class[i] != Class::Grass {
            plan.object[i] = 0;
        }
    }
    editor.begin(list.first().map_or("generator", |s| s.id));
    match write::change(editor, &old, &plan, &set, seed) {
        Ok(()) => {
            editor.commit();
            Ok(plan.notes)
        }
        Err(e) => {
            editor.abort();
            Err(e)
        }
    }
}

/// A number for a whole map. Machines in a match can compare it instead of
/// the map; the test of the old codes does the same.
pub fn sum(doc: &Document) -> u64 {
    let mut out = num::hash(u64::from(doc.size().0) << 16 | u64::from(doc.size().1), doc.ground().prefix());
    let mut add = |v: u64| out = num::mix(out ^ v);
    for layer in wusel_map::doc::Layer::ALL.into_iter().filter(|l| !l.is_derived()) {
        let values = doc.layer(layer);
        if values.iter().any(|&v| v != 0) {
            add(layer as u64 + 1);
            values.iter().for_each(|&v| add(v.into()));
        }
    }
    for (_, name) in doc.names().iter() {
        add(num::hash(0, name));
    }
    for t in doc.things() {
        add(u64::from(t.x) << 48 | u64::from(t.y) << 32 | u64::from(t.name) << 16 | u64::from(t.amount));
    }
    for p in &doc.info().players {
        let (x, y) = p.start.unwrap_or_default();
        add(u64::from(x) << 16 | u64::from(y));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_right_version() {
        let (a, b, c): (Run, Run, Run) = (land::land, mountains::rivers, nature::fish);
        let is = |x: Option<(Run, bool)>, run: Run, other: bool| x.is_some_and(|x| std::ptr::fn_addr_eq(x.0, run) && x.1 == other);
        let all = [
            Version { since: 1, run: Some(a) },
            Version { since: 3, run: None },
            Version { since: 5, run: Some(b) },
            Version { since: 8, run: Some(c) },
        ];
        assert!(is(choose(&all, 1), a, false) && is(choose(&all, 2), a, false));
        assert!(is(choose(&all, 3), c, true), "gone: the newest, and it is said");
        assert!(is(choose(&all, 7), b, false) && is(choose(&all, 99), c, false));
        // a step that did not exist yet does what it does today
        assert!(is(choose(&all[2..], 1), c, true));
    }

    #[test]
    fn steps_are_in_order() {
        let mut ids: Vec<&str> = STEPS.iter().map(|s| s.id).collect();
        for s in STEPS {
            assert!(s.versions.windows(2).all(|v| v[0].since < v[1].since));
            assert!(s.versions.last().is_some_and(|v| v.run.is_some() && v.since <= GENERATOR));
        }
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), STEPS.len());
    }
}
