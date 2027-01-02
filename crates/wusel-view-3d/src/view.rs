// SPDX-License-Identifier: GPL-3.0-or-later

//! All of it together: where everything comes from, a picture of a world, and a match of the second game.

use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use anyhow::Result;
use wusel_gpu::Camera;
use wusel_gpu::gpu::Gpu;
use wusel_gpu3d::crowd::Crowd;
use wusel_gpu3d::land::Look;
use wusel_gpu3d::moving::LEAST;
use wusel_gpu3d::{Light, Next, Place, Renderer, Terrain, View, World};
use wusel_land::{Land, Shape};
use wusel_view_s2::scene::Scene;

use crate::air::Air;
use crate::cast::{Cast, everybody};
use crate::day;
use crate::free::{Files, Free};
use crate::hand::{Hand, submit};
use crate::pick::Sight;
use crate::maps::Scale;
use crate::pose::Site;
use crate::second::{BEASTS, Choice, PACKS, Second, homes, is_wide, names};
use crate::set::{Set, Sets};
use crate::stage::Stage;
use crate::stock::{Shelf, Stock, Wanted};
use crate::terms::Who;
use crate::wild::{self, Painted, Soil};
use crate::Ground;

/// Where everything comes from.
pub struct Sources {
    /// The folder of the fourth game: the painted ground
    pub fourth: PathBuf,
    /// Our own pictures of the ground, seen from close by
    pub files: Files,
    pub sets: Arc<Sets>,
}

impl Sources {
    /// Models of people and houses, the best ones first, and the folder of the fourth game. What grows is
    /// in our own `files`.
    pub fn new(mut sets: Vec<Box<dyn Set>>, fourth: &Path, files: Files) -> Sources {
        sets.push(Box::new(Free::new(files.clone())));
        Sources { fourth: fourth.to_owned(), files, sets: Sets::new(sets).into() }
    }
}

/// A world as it is on the card.
pub struct Show {
    pub renderer: Renderer,
    pub terrain: Terrain,
    pub crowd: Crowd,
    /// Does the pass it is painted in count for the size of the next pictures? Then that one gets
    /// [`Renderer::last`], and [`Renderer::done`] has to follow.
    pub whole: bool,
    /// Do day and night follow each other ([`crate::day`])? Otherwise it is always day.
    pub days: bool,
    /// Tells how many milliseconds the processor has worked, for whoever wants to know
    pub watch: Option<fn() -> f64>,
    /// How many of them the last picture took: the land, what stands there and moves, handing it over, and until the card has it
    pub spent: [f32; 4],
    /// How many pixels high the last picture counted as, for whether something is large enough to be seen
    high: f32,
    /// And that before the care for this card made it less: see [`kept`]
    tall: f32,
    hand: Option<Hand>,
}

/// How many pixels high a picture counts as for what is drawn finer the more pixels it has, if the last one counted as
/// `last`. Pictures get a little larger and smaller all the time, just as the card has time. Trees,
/// people and the ground would change with every step, and back with the next one: so they stay as they are until it
/// makes a real difference, or the picture is as large as the window (`whole`).
fn kept(last: f32, now: f32, whole: f32) -> f32 {
    /// (less than what the next `Care` makes of it)
    const GAP: f32 = 1.25;
    if now < whole && (last / GAP..last * GAP).contains(&now) { last } else { now }
}

impl Show {
    pub fn new(renderer: Renderer, terrain: Terrain, crowd: Crowd) -> Show {
        Show { renderer, terrain, crowd, whole: false, days: false, watch: None, spent: [0.0; 4], high: f32::MAX, tall: f32::MAX, hand: None }
    }

    /// From now on `next` draws it, with everything that is there: see [`Renderer::covers`].
    pub fn follow(&mut self, gpu: &Gpu, next: Next) {
        self.handed();
        next.replace(gpu, &mut self.renderer, &mut self.terrain, &mut self.crowd);
    }

    /// What one walks on there.
    pub fn ground(&self) -> Ground<'_> {
        Ground(self.terrain.land())
    }

    /// Draws all of `size`. `time` in seconds moves water, grass and clouds, and the day; what the stage holds has been told before.
    pub fn draw(&mut self, gpu: &Gpu, target: &wgpu::TextureView, size: (u32, u32), view: &View, time: f32, stage: Option<&mut Stage>) {
        self.picture(gpu, Some(target), size, view, time, stage);
    }

    /// The same for whoever has a pass of their own, in which [`Show::paint`] follows. [`Show::handed`] before that
    /// goes to the card.
    pub fn prepare(&mut self, gpu: &Gpu, size: (u32, u32), view: &View, time: f32, stage: Option<&mut Stage>) {
        self.picture(gpu, None, size, view, time, stage);
    }

    /// Waits until the card has what was prepared: a thread hands it over meanwhile.
    pub fn handed(&mut self) {
        if let Some(hand) = &mut self.hand {
            hand.wait();
        }
    }

    /// Lays the picture over the pass's viewport.
    pub fn paint(&self, pass: &mut wgpu::RenderPass<'_>) {
        self.renderer.paint(pass);
    }

    fn picture(&mut self, gpu: &Gpu, target: Option<&wgpu::TextureView>, size: (u32, u32), view: &View, time: f32, mut stage: Option<&mut Stage>) {
        self.handed();
        // (one for each picture: nobody sees that something far away has a model for a moment)
        self.crowd.press(gpu, &self.renderer, 1);
        let watch = self.watch.unwrap_or(|| 0.0);
        let mut times = vec![watch()];
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        self.renderer.guest = target.is_none() && !self.whole;
        let part = self.renderer.begin(gpu, &mut encoder, size);
        // (both are asked)
        if self.crowd.renewed() | self.terrain.renewed() {
            self.renderer.changed();
        }
        let light = &Light { fades: wild::fades(view), ..if self.days { day::light(time) } else { wild::LIGHT } };
        self.tall = kept(self.tall, part.1 as f32, size.1 as f32);
        let (far, high) = (light.fades[1], self.tall / self.renderer.care.coarse);
        self.high = high;
        let suns = &self.renderer.suns(view, light);
        self.terrain.look(gpu, &self.renderer, &mut encoder, view, suns, (far, self.tall));
        times.push(watch());
        self.crowd.look(&self.terrain.shape, view, suns, far, high);
        if let Some(stage) = &mut stage {
            stage.look(gpu, (&self.terrain.shape, view, suns), far, high);
        }
        times.push(watch());
        let (things, shading) = (self.crowd.seen(), self.crowd.shading());
        let world = World {
            light,
            time,
            land: Some(&self.terrain),
            places: self.crowd.places(),
            things: &things,
            stamps: Some(self.crowd.stamps()),
            moving: stage.as_deref().map(Stage::moving),
            smoke: stage.as_deref().and_then(Stage::smoke),
            suns,
            shading: shading.each_ref().map(|s| &s[..]),
        };
        self.renderer.prepare(gpu, &mut encoder, size, view, world);
        if let Some(target) = target {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("window"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: target,
                    depth_slice: None,
                    resolve_target: None,
                    ops: Default::default(),
                })],
                timestamp_writes: self.renderer.last(),
                ..Default::default()
            });
            self.renderer.paint(&mut pass);
            drop(pass);
            self.renderer.done(&mut encoder);
        }
        times.push(watch());
        if target.is_none() {
            self.hand = self.hand.take().or_else(Hand::new);
        }
        let ticket = self.renderer.pace.ticket();
        match &mut self.hand {
            Some(hand) if target.is_none() => hand.give(&gpu.queue, encoder, ticket),
            _ => submit((gpu.queue.clone(), encoder, ticket)),
        }
        times.push(watch());
        self.spent = std::array::from_fn(|i| (times[i + 1] - times[i]) as f32);
    }

    /// Was everything there for the last picture, or will the next one from there be sharper?
    pub fn settled(&self) -> bool {
        self.terrain.settled()
    }

    /// Triangles of the last picture, for people who want to know.
    pub fn told(&self, stage: Option<&Stage>) -> String {
        let ([ground, water, grass], [many, triangles, stamps, shading]) = (self.terrain.triangles(), self.crowd.count());
        let [tiles, ..] = self.terrain.painted();
        let life = stage.map_or_else(String::new, |stage| {
            let [many, triangles, shading, own] = stage.moving().count();
            let clouds = stage.smoke().map_or(0, |s| s.count());
            format!("; {many} moving {triangles}, for the sun {shading}, {own} poses of their own, {clouds} clouds")
        });
        format!("triangles: ground {ground} in {tiles} tiles, water {water}, grass {grass}, {many} things {triangles}, {stamps} pictures of things, for the sun {shading}{life}; {}", self.renderer.drawn())
    }
}

/// What a game's world is to whoever looks at it, whatever the rules are that it follows: how its nodes lie
/// in space, and what stands on them.
pub trait Realm {
    fn shape(&self) -> &Shape;

    fn scale(&self) -> Scale;

    /// How far off the land would be seen a second time, if that is to be hidden.
    fn again(&self) -> f32 {
        self.shape().until_again()
    }

    /// Where a node of the game is here.
    fn node(&self, x: u16, y: u16) -> (i32, i32);

    /// And the game's node next to a place.
    fn nearest(&self, at: [f32; 2]) -> (u16, u16);

    /// How high one stands on each node.
    fn levels(&self) -> &[f32];

    /// The lowest and the highest of them.
    fn ends(&self) -> [f32; 2];

    /// How high it is somewhere, but for what is between the nodes.
    fn level(&self, [x, z]: [f32; 2]) -> f32 {
        let (shape, levels) = (self.shape(), self.levels());
        let [column, row] = shape.grid(x, z);
        let spot = shape.spot(column, row);
        (0..3).map(|i| levels[shape.index(spot.corners[i])] * spot.near[i]).sum()
    }

    /// Does a flag stand there that one can press?
    fn has_flag(&self, _: (u16, u16)) -> bool {
        false
    }

    /// All houses that the player knows: their nodes as the game counts them, where they stand, and the lowest and
    /// the highest corner of each in its own directions.
    fn boxes<'a>(&'a self, stock: &'a Stock) -> Box<dyn Iterator<Item = ((u16, u16), Place, [[f32; 3]; 2])> + 'a>;

    /// What the player knows of the land, if the renderer has not been told yet: see [`Renderer::known`].
    fn known(&mut self) -> Option<Vec<u8>>;
}

/// All that has to be on the card before a match can be shown.
pub(crate) struct Loaded {
    pub ground: Look,
    pub stock: Stock,
    pub cast: Cast,
    pub air: Option<Air>,
    pub crowd: Crowd,
}

/// `names`: what may grow and lie about there; `painted`: how the ground is.
pub(crate) fn load(
    gpu: &Gpu,
    renderer: &Renderer,
    Sources { fourth, files, sets }: &Sources,
    (wanted, names, painted): (&Wanted, impl Iterator<Item = &'static str> + Send, Painted),
    all: &[Who],
) -> Result<Loaded> {
    let began = std::time::Instant::now();
    let after = |what: &str| log::info!("{what} after {:.1} s", began.elapsed().as_secs_f32());
    let things = || -> Result<_> {
        let mut shelf = Shelf::default();
        let mut stock = Stock::new(gpu, renderer, sets, wanted, &mut shelf)?;
        after("houses");
        stock.sow(gpu, renderer, names, &mut shelf)?;
        after("plants");
        let air = Air::new(gpu, renderer, sets)?;
        let cast = Cast::new(gpu, renderer, sets, all, (&stock, &shelf, air.as_ref()))?;
        after("people");
        Ok((stock, air, cast, Crowd::new(gpu, renderer, shelf.models, shelf.kinds, Vec::new())))
    };
    // The ground of the fourth game and the models of all others have nothing to do with each other
    let (ground, things) = std::thread::scope(|scope| {
        let ground = scope.spawn(|| {
            let look = wild::ground(renderer, painted, (fourth, files));
            after("ground");
            look
        });
        let things = things();
        (ground.join().unwrap_or_else(|panic| std::panic::resume_unwind(panic)), things)
    });
    let (ground, (stock, air, cast, crowd)) = (ground?, things?);
    gpu.memory().inspect(|memory| log::info!("the card's memory: {memory}"));
    sets.rest();
    Ok(Loaded { ground, stock, cast, air, crowd })
}

/// A match on the stage. That of the second game, or of the first one, is told by the same scene as `wusel-view-s2`
/// draws, but with the whole map in it. Any other game brings its own [`Realm`].
pub struct Played<R = Second> {
    pub show: Show,
    pub stage: Stage,
    pub realm: R,
    /// From where what was told last was to be seen, and when that was
    from: Option<(View, Instant)>,
    /// The time of the next picture, if nothing was told for it
    now: Option<f32>,
}

impl Played {
    pub fn new(gpu: &Gpu, renderer: Renderer, sources: &Sources, scene: &Scene, choice: &Choice) -> Result<Played> {
        let cast = Second::cast(scene, &sources.sets.folks().into_iter().collect::<Vec<_>>(), choice);
        let folks: std::collections::BTreeSet<_> = cast.iter().map(|(_, by)| *by).collect();
        let (houses, wide) = (homes(scene), is_wide(&scene.land.grid));
        let beasts: Vec<_> = BEASTS.into_iter().chain(PACKS.into_iter().filter(|_| wide)).collect();
        let wanted = Wanted { houses: folks.iter().flat_map(|folk| houses.iter().map(|house| (*folk, *house))).collect(), folks, alive: true, wide };
        let (large, country) = Second::large(&scene.land);
        let painted = Painted { large, country, soil: Soil::First };
        let loaded = load(gpu, &renderer, sources, (&wanted, names(&scene.land), painted), &everybody(&wanted.folks, &beasts))?;
        let (realm, land) = Second::new(scene, &loaded.stock, cast, choice);
        let mut played = Played::of(gpu, renderer, loaded, realm, land);
        played.tell(scene);
        played.settle(gpu);
        Ok(played)
    }

    pub fn tell(&mut self, scene: &Scene) {
        self.tell_on(scene, 0..scene.land.height.into());
    }

    /// The same, but trees, stones and whatever else stands still may be missing in the scene outside of these rows:
    /// it stays as it was told the last time.
    pub fn tell_on(&mut self, scene: &Scene, rows: Range<usize>) {
        self.show.handed();
        self.realm.show(scene, rows, &mut self.show.terrain, &mut self.show.crowd, &mut self.stage);
    }
}

impl<R: Realm> Played<R> {
    pub(crate) fn of(gpu: &Gpu, renderer: Renderer, Loaded { ground, stock, cast, air, crowd }: Loaded, realm: R, land: Land) -> Played<R> {
        let terrain = renderer.terrain(gpu, land, &ground);
        Played { show: Show::new(renderer, terrain, crowd), stage: Stage::new(stock, cast, air), realm, from: None, now: None }
    }

    /// Everything that would otherwise come little by little while somebody looks.
    pub(crate) fn settle(&mut self, gpu: &Gpu) {
        self.show.terrain.settle(gpu);
        self.show.crowd.press_all(gpu, &self.show.renderer);
    }

    /// Tells the renderer what the player knows of the land by now; before each picture.
    fn know(&mut self, gpu: &Gpu) {
        if let Some(known) = self.realm.known() {
            self.show.renderer.known(gpu, self.realm.shape(), &known);
        }
    }

    pub fn draw(&mut self, gpu: &Gpu, target: &wgpu::TextureView, size: (u32, u32), view: &View) {
        self.know(gpu);
        let time = self.now.take().unwrap_or(self.stage.time());
        self.show.draw(gpu, target, size, view, time, Some(&mut self.stage));
    }

    /// See [`Show::prepare`]; [`Show::paint`] and [`Show::handed`] follow.
    pub fn prepare(&mut self, gpu: &Gpu, size: (u32, u32), view: &View) {
        self.show.handed();
        self.know(gpu);
        let time = self.now.take().unwrap_or(self.stage.time());
        self.show.prepare(gpu, size, view, time, Some(&mut self.stage));
    }

    /// What is where on the picture, for whoever has a mouse or wants to draw something on it.
    pub fn sight(&self, view: &View, size: (u32, u32)) -> Sight<'_, R> {
        Sight::new(self, view, [size.0 as f32, size.1 as f32])
    }

    /// What the camera looks at, and how far around it something can be seen: nobody has to tell more.
    pub fn about(view: &View) -> ([f32; 2], f32) {
        let ([x, _, z], far) = view.reach(wild::fades(view)[1]);
        ([x, z], far)
    }

    /// From where the next picture will be seen. Nobody who is too small there takes any work, and nobody has to tell
    /// of people and animals further away from the eye ([`View::distance`]) than this says. `sizes`: how many times as
    /// large as their models they are at most.
    pub fn seen_from(&mut self, view: &View, sizes: [f32; 2]) -> [f32; 2] {
        // (a little further than drawn: that picture can be a little finer than the last one)
        const MORE: f32 = 1.2;
        let least = LEAST * view.pixel(self.show.high) / MORE;
        self.stage.eye = Some((*view, least));
        (self.from, self.now) = (Some((*view, Instant::now())), None);
        let largest = self.stage.cast.largest;
        [0, 1].map(|i| largest[i] * sizes[i] / least)
    }

    /// So many units around the picture people have to be told of for [`Played::holds`]: the camera may move that far
    /// until they are told of again.
    pub fn room(view: &View) -> f32 {
        view.reach(wild::fades(view)[1]).1 * 0.03
    }

    /// Is what was told last just as good for a picture at this time and from there? Seen from far above nobody walks
    /// a pixel between two pictures. Then nobody has to tell anything for this one. Whoever asks calls
    /// [`Played::seen_from`] whenever they tell, and tells if they know of something else that is different.
    pub fn holds(&mut self, view: &View, time: f32) -> bool {
        /// Fields that somebody walks or drives in a second at most
        const FAST: f32 = 2.0;
        /// Units that somebody or a house is high, and the ground may have risen meanwhile
        const TALL: f32 = 15.0;
        /// What doesn't walk may be different as well
        const LONGEST: Duration = Duration::from_millis(100);
        let Some((from, at)) = &self.from else { return false };
        let ([_, eye, _, one], care) = (view.eye, &self.show.renderer.care);
        let closest = if one == 0.0 { 1.0 } else { (eye - self.realm.ends()[1] - TALL).max(0.0) };
        let pixel = view.pixel(self.show.high * care.coarse) * closest;
        // (an edge can be seen to move by less than a pixel only if that is painted with several samples)
        let least = pixel * if care.samples > 1 { 0.25 } else { 0.5 };
        let walked = (time - self.stage.time()) * FAST * self.realm.scale().field;
        let holds = (0.0..least).contains(&walked)
            && at.elapsed() < LONGEST
            && view.beyond(from, wild::fades(view)[1]) < Self::room(view);
        self.now = holds.then_some(time);
        holds
    }

    /// Where a node of the scene is.
    pub fn place(&self, x: u16, y: u16) -> [f32; 2] {
        self.show.terrain.shape.place(self.realm.node(x, y))
    }

    pub fn pixels(&self) -> [f32; 2] {
        self.realm.scale().pixels
    }

    /// For a [`crate::pose::Pose`]: what a flat picture with this camera shows.
    pub fn site<'a>(
        &'a self,
        camera: Camera,
        size: (u32, u32),
        keep: &'a dyn Fn([f32; 2]) -> [f32; 2],
        walls: &'a dyn Fn([f32; 3]) -> bool,
    ) -> Site<'a> {
        let (flat, again) = (self.realm.scale().flat(), self.realm.again());
        Site { ground: self.show.ground(), flat, again, camera, size, keep, walls }
    }

    /// Is that in a house, or so close to its wall that one would see through it?
    pub fn walls(&self, [x, y, z]: [f32; 3]) -> bool {
        const CLOSE: f32 = 0.7;
        let shape = self.realm.shape();
        self.realm.boxes(&self.stage.stock).any(|(_, place, [low, high])| {
            let [dx, dz] = shape.way([place.at[0], place.at[2]], [x, z]);
            let at = place.within([dx, y - place.at[1], dz]);
            let close = CLOSE / place.size;
            (0..3).all(|i| at[i] > low[i] - close && at[i] < high[i] + close)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_that_gets_a_little_larger_and_smaller_changes_nothing() {
        const WHOLE: f32 = 1080.0;
        let go = |last: f32, sizes: &[f32]| sizes.iter().fold(last, |last, now| kept(last, *now, WHOLE));
        // The first one counts as what it is, and so does one as large as the window
        assert_eq!(go(f32::MAX, &[600.0]), 600.0);
        assert_eq!(go(f32::MAX, &[900.0, WHOLE]), WHOLE);
        // From then on a step to and fro is none
        assert_eq!(go(f32::MAX, &[600.0, 654.0, 600.0, 545.0, 709.0]), 600.0);
        assert_eq!(go(f32::MAX, &[WHOLE, 1026.0, WHOLE, 972.0]), WHOLE);
        // But a card that is much slower gets less to do, and more when it is as fast again
        assert_eq!(go(f32::MAX, &[WHOLE, 700.0]), 700.0);
        assert_eq!(go(f32::MAX, &[WHOLE, 700.0, 880.0, 830.0]), 880.0);
    }
}
