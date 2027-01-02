// SPDX-License-Identifier: GPL-3.0-or-later

//! Smoke, fire, dust, sparks. A cloud is a few numbers for the card, which works out by itself where
//! each puff of it is: nothing is kept from one picture to the next.

use std::ops::Range;

use bytemuck::{Pod, Zeroable};
use wusel_gpu::gpu::Gpu;
use wusel_land::Shape;
use wusel_model::{Effect, Picture, effect};

use crate::draw::{self, Count, Renderer};
use crate::load::{Texture, Use};
use crate::math::{Vec3, add, dot, times};
use crate::span::Span;
use crate::{View, land};

/// So many effects there may be, as `smoke.wgsl` has it.
const EFFECTS: usize = 64;
/// A cloud whose puffs are this large in the picture, in pixels, shows all of them; the smaller the
/// fewer, down to a part of them.
const ALL: f32 = 90.0;
const FEWEST: f32 = 0.3;
/// Puffs smaller than this are not to be seen.
const LEAST: f32 = 1.0;

/// Something that smokes, burns or raises dust.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cloud {
    /// Which of the effects given to [`Smoke::new`]
    pub effect: usize,
    /// Where it comes from, now
    pub at: Vec3,
    pub turn: f32,
    pub size: f32,
    /// Seconds since it began
    pub age: f32,
    /// How old it was when nothing more came out of it; what was there already lives on
    pub ended: Option<f32>,
    /// Where its source goes, in units a second: what has come out stays behind
    pub way: Vec3,
    /// Another one for each, so not all are the same
    pub dice: u32,
    /// By how much its colours are multiplied, as they are on a screen
    pub tint: [f32; 3],
}

impl Cloud {
    pub fn new(effect: usize, at: Vec3, age: f32, dice: u32) -> Cloud {
        Cloud { effect, at, turn: 0.0, size: 1.0, age, ended: None, way: [0.0; 3], dice, tint: [1.0; 3] }
    }
}

/// An effect, for the card: see `smoke.wgsl`.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Told([[f32; 4]; 13]);

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
struct Drawn {
    at: [f32; 4],
    how: [f32; 4],
    way: [f32; 4],
    effect: [u32; 2],
    tint: [f32; 3],
}

pub(crate) const GIVEN: &draw::Given = &[(
    size_of::<Drawn>(),
    true,
    &wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32x4, 3 => Uint32x2, 4 => Float32x3],
)];

/// What has to be known about an effect to find out whether it is seen.
struct Known {
    many: u32,
    /// The longest life of one
    life: f32,
    /// When the last one is gone, if everyone lives only once
    over: Option<f32>,
    /// A ball around all of them, and how large one becomes
    ball: (Vec3, f32),
    size: f32,
}

/// All effects there are, and what of them is in the picture.
pub struct Smoke {
    known: Vec<Known>,
    bind: wgpu::BindGroup,
    drawn: Vec<Drawn>,
    /// Those with the same effect beside each other: how many puffs one shows at most, and which ones
    runs: Vec<(u32, Range<u32>)>,
    buffer: Option<wgpu::Buffer>,
}

impl Known {
    /// How far anything of a cloud is from its place at most.
    fn most(&self, cloud: &Cloud) -> f32 {
        let (middle, radius) = self.ball;
        (dot(middle, middle).sqrt() + radius) * cloud.size + dot(cloud.way, cloud.way).sqrt() * self.life
    }

    fn of(effect: &Effect) -> Known {
        let moments = || (0..=16).map(|i| i as f32 / 16.0);
        let life = effect.life.middle + effect.life.off;
        let size = (effect.size.middle + effect.size.off) * moments().map(|t| effect.larger.at(t)).fold(0.0, f32::max);
        // How far the way goes at most and at least, as a part of the speed
        let ways = moments().map(|t| effect.faster.at(t) * t * life);
        let (least, most) = ways.fold((0.0f32, 0.0f32), |(a, b), w| (a.min(w), b.max(w)));
        let ends: [[f32; 2]; 3] = std::array::from_fn(|i| {
            let (place, speed) = ((effect.place.middle[i], effect.place.off[i].abs()), (effect.speed.middle[i], effect.speed.off[i].abs()));
            let speeds = [speed.0 - speed.1, speed.0 + speed.1];
            let ways = speeds.iter().flat_map(|s| [s * least, s * most]);
            let (low, high) = ways.fold((0.0f32, 0.0f32), |(a, b), w| (a.min(w), b.max(w)));
            [place.0 - place.1 + low, place.0 + place.1 + high]
        });
        let middle = ends.map(|[a, b]| (a + b) / 2.0);
        let half = ends.map(|[a, b]| (b - a) / 2.0);
        let gap = (effect.gap.middle + effect.gap.off).max(0.0);
        Known {
            many: effect.many,
            life,
            over: effect.once.then_some(gap * effect.many as f32 + life),
            // (a corner is further from its middle than an edge)
            ball: (middle, dot(half, half).sqrt() + size * 0.71),
            size,
        }
    }

    /// Is there anything left of it?
    fn lives(&self, cloud: &Cloud) -> bool {
        cloud.age > 0.0 && self.over.is_none_or(|o| cloud.age < o) && cloud.ended.is_none_or(|e| cloud.age < e + self.life)
    }
}

fn told(effect: &Effect, high: u32) -> Told {
    let four = |[x, y, z]: Vec3, w| [x, y, z, w];
    let lit = match effect.lit {
        effect::Lit::Flat => 0.0,
        effect::Lit::Ball => 1.0,
        effect::Lit::Cloud => 2.0,
        effect::Lit::Glow => 3.0,
        effect::Lit::Flame => 4.0,
    };
    let is = |yes| f32::from(u8::from(yes));
    Told([
        four(effect.place.middle, effect.gap.middle),
        four(effect.place.off, effect.gap.off),
        four(effect.speed.middle, effect.life.middle),
        four(effect.speed.off, effect.life.off),
        effect.colour.middle,
        effect.colour.off,
        effect.picture,
        effect.faster.0,
        effect.larger.0,
        effect.brighter.0,
        effect.denser.0,
        [effect.size.middle, effect.size.off, effect.frames as f32, lit],
        [effect.many as f32, is(effect.once), is(effect.lies), high as f32],
    ])
}

impl Smoke {
    /// All effects are cut out of one picture.
    pub fn new(gpu: &Gpu, renderer: &Renderer, picture: &Picture, effects: &[Effect]) -> Smoke {
        assert!(effects.len() <= EFFECTS, "too many effects");
        let mut all = [Told::zeroed(); EFFECTS];
        all.iter_mut().zip(effects).for_each(|(to, effect)| *to = told(effect, picture.height));
        let buffer = draw::uniform(&gpu.device, size_of_val(&all));
        gpu.queue.write_buffer(&buffer, 0, bytemuck::cast_slice(&all));
        let texture = Texture::new(gpu, picture, Use::Colour);
        let resources = vec![
            buffer.as_entire_binding(),
            wgpu::BindingResource::TextureView(&texture.0),
            wgpu::BindingResource::Sampler(&renderer.stay),
        ];
        Smoke {
            known: effects.iter().map(Known::of).collect(),
            bind: draw::bind(&gpu.device, &renderer.smoke_layout, resources),
            drawn: Vec::new(),
            runs: Vec::new(),
            buffer: None,
        }
    }

    /// Finds out which of them this view shows, at most `far` away, in a picture `high` pixels high.
    pub fn look(&mut self, gpu: &Gpu, all: &[Cloud], (shape, view): (&Shape, &View), far: f32, high: f32) {
        let (edges, pixel) = (view.edges(), view.pixel(high));
        let balls = all.iter().map(|cloud| (cloud.at, self.known[cloud.effect].most(cloud)));
        let rounds = Span::new(balls).rounds(shape, view, &[], far);
        let (at, far) = view.reach(far);
        let mut seen = Vec::new();
        for cloud in all {
            let known = &self.known[cloud.effect];
            if !known.lives(cloud) {
                continue;
            }
            let (s, c) = cloud.turn.sin_cos();
            let ([x, y, z], radius) = known.ball;
            // What has come out stays behind
            let behind = times(cloud.way, -known.life / 2.0);
            let middle = add(add(cloud.at, times([x * c - z * s, y, x * s + z * c], cloud.size)), behind);
            let radius = radius * cloud.size + dot(behind, behind).sqrt();
            for land::Round { moved: [x, z], .. } in &rounds {
                let ball = add(middle, [*x, 0.0, *z]);
                let dot = pixel * view.distance(ball, 0.0);
                let large = known.size * cloud.size / dot;
                if (ball[0] - at[0]).hypot(ball[2] - at[2]) - radius > far || large < LEAST || !edges.see(ball, radius) {
                    continue;
                }
                let [a, b, c] = add(cloud.at, [*x, 0.0, *z]);
                let [i, j, k] = cloud.way;
                let part = (large / ALL).clamp(FEWEST, 1.0);
                // (as in the shader)
                let puffs = known.many.min((part * (known.many + 4) as f32).ceil() as u32);
                seen.push((view.away(ball), puffs, Drawn {
                    at: [a, b, c, cloud.size],
                    how: [cloud.turn, cloud.age, cloud.ended.unwrap_or(f32::MAX), part],
                    way: [i, j, k, pixel],
                    effect: [cloud.effect as u32, cloud.dice],
                    tint: cloud.tint,
                }));
            }
        }
        // What is behind comes first
        seen.sort_by(|a, b| b.0.total_cmp(&a.0));
        self.drawn.clear();
        self.runs.clear();
        for (_, puffs, drawn) in seen {
            let last = self.drawn.last().map(|d| d.effect[0]);
            let number = self.drawn.len() as u32;
            self.drawn.push(drawn);
            match self.runs.last_mut() {
                Some((most, run)) if last == Some(drawn.effect[0]) => (*most, run.end) = (puffs.max(*most), number + 1),
                _ => self.runs.push((puffs, number..number + 1)),
            }
        }
        draw::write(gpu, &mut self.buffer, "3d smoke", bytemuck::cast_slice(&self.drawn));
    }

    /// Tells how much that is.
    pub(crate) fn draw(&self, pass: &mut wgpu::RenderPass<'_>) -> Count {
        let mut count = Count::default();
        let Some(buffer) = self.buffer.as_ref().filter(|_| !self.runs.is_empty()) else { return count };
        pass.set_bind_group(1, &self.bind, &[]);
        pass.set_vertex_buffer(0, buffer.slice(..));
        for (many, clouds) in &self.runs {
            pass.draw(0..many * 6, clouds.clone());
            count.one(many * 6, clouds.len() as u32);
        }
        count
    }

    /// How many clouds are in the last picture.
    pub fn count(&self) -> usize {
        self.drawn.len()
    }
}
