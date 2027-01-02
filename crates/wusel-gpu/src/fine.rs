//! Finer pictures: an optional store beside the sprite atlas for pictures
//! with more detail than the originals, drawn in a sprite's place.
//!
//! All of them lie on the layers of two array textures (colours, and how much
//! of a pixel has the player's colour), each with smaller levels for zooming
//! out. So one binding serves all, and one picture serves all players. The
//! store has a fixed budget: when it is full, the layer that was not drawn
//! for longest is emptied. What was on it is noticed by its age
//! ([`FineStore::alive`]) and has to be loaded again.
//!
//! Cards that can read compressed blocks (BC3, BC4) get those as they are in
//! the files; for the others the loader unpacks them, which takes four times
//! the memory.

/// Side of a layer in pixels.
pub const PAGE: u32 = 2048;
/// Sizes of each picture: whole, half, quarter.
pub const LEVELS: u32 = 3;
/// Pictures lie on a grid of this, so that the smallest level too consists of
/// whole blocks.
pub const CELL: u32 = 4 << (LEVELS - 1);
/// Of four layers so many may hold pictures one can do without: the large ones of things
/// that are there in small, too. So there is always room for the small ones.
const EXTRA: usize = 3;
/// A layer drawn this recently is never emptied (milliseconds).
const IN_USE: u64 = 1500;
/// What is not needed yet takes the place of something only if that was not drawn for so long.
const FORGOTTEN: u64 = 10_000;
/// Bits of a layer's number in [`Fine::layer`]; above them is how soft the picture is drawn.
const LAYER_BITS: u32 = 16;

/// How pictures are kept on the card.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Form {
    /// BC3 blocks, the masks BC4.
    Blocks,
    /// RGBA pixels, the masks one byte each.
    Pixels,
}

impl Form {
    pub fn of(device: &wgpu::Device) -> Self {
        if device.features().contains(wgpu::Features::TEXTURE_COMPRESSION_BC) { Self::Blocks } else { Self::Pixels }
    }

    /// Not as sRGB: the card is to mix the shown values (see `fine.wgsl`).
    fn formats(self) -> [wgpu::TextureFormat; 2] {
        match self {
            Self::Blocks => [wgpu::TextureFormat::Bc3RgbaUnorm, wgpu::TextureFormat::Bc4RUnorm],
            Self::Pixels => [wgpu::TextureFormat::Rgba8Unorm, wgpu::TextureFormat::R8Unorm],
        }
    }

    /// Bytes in a row and rows in the data of a picture with these sides.
    fn rows(self, mask: bool, width: u32, height: u32) -> (u32, u32) {
        match (self, mask) {
            (Self::Blocks, false) => (width / 4 * 16, height / 4),
            (Self::Blocks, true) => (width / 4 * 8, height / 4),
            (Self::Pixels, false) => (width * 4, height),
            (Self::Pixels, true) => (width, height),
        }
    }

    /// Both textures of one layer with all levels.
    pub fn layer_bytes(self) -> u64 {
        (0..LEVELS)
            .flat_map(|l| [false, true].map(|mask| self.rows(mask, PAGE >> l, PAGE >> l)))
            .map(|(bytes, rows)| bytes as u64 * rows as u64)
            .sum()
    }
}

/// A picture to be stored, in the store's [`Form`]. Around what is visible
/// there has to be an empty border of two pixels.
pub struct Picture {
    /// Sides of the first level, multiples of [`CELL`].
    pub size: [u32; 2],
    /// Colours, [`LEVELS`] of them.
    pub levels: Vec<Vec<u8>>,
    /// How much of each pixel has the player's colour, for the same levels.
    pub mask: Option<Vec<Vec<u8>>>,
}

impl Picture {
    pub fn bytes(&self) -> usize {
        self.levels.iter().chain(self.mask.iter().flatten()).map(Vec::len).sum()
    }
}

/// Where a picture lies.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Spot {
    pub layer: u32,
    /// The layer's age when the picture was put there.
    pub age: u32,
    pub at: [u32; 2],
}

impl Spot {
    /// Texture coordinates of a rectangle (x, y, w, h) of the picture.
    pub fn uv(&self, inner: [f32; 4]) -> [f32; 4] {
        let [x, y] = self.at.map(|v| v as f32);
        let s = PAGE as f32;
        [(x + inner[0]) / s, (y + inner[1]) / s, (x + inner[0] + inner[2]) / s, (y + inner[1] + inner[3]) / s]
    }
}

/// What the batch needs to draw a finer picture instead of a sprite.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fine {
    pub layer: u32,
    pub uv: [f32; 4],
    pub size: [f32; 2],
    /// Offset of the top-left corner from the anchor point.
    pub offset: [f32; 2],
    /// The player's colour; the last byte is 0 for pictures without any.
    pub team: [u8; 4],
}

impl Fine {
    /// Drawn as from its next smaller size (1), as it is (0), or between the two: so the large one takes
    /// the place of the small one without a step. Only the batch's own shader knows this.
    pub fn softer(self, by: f32) -> Self {
        let by = (by.clamp(0.0, 1.0) * 255.0).round() as u32;
        Self { layer: self.layer & ((1 << LAYER_BITS) - 1) | by << LAYER_BITS, ..self }
    }
}

/// A picture of a game's files, by its place there.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct InFiles {
    pub set: u32,
    pub number: u32,
}

/// Makes a [`Finer`] for a view that has something to show it could be for, and tells how many
/// bytes on the card its store may have.
pub type Maker = std::sync::Arc<dyn Fn(&wgpu::Device) -> Option<(Box<dyn Finer>, u64)> + Send + Sync>;

/// Whoever has finer pictures for those in a game's files. Each view has one of its own, and a
/// store that it fills.
pub trait Finer: Send {
    /// Once for every frame, before anything is asked for. `scale`: pixels of the target for one
    /// of the original pictures'.
    fn update(&mut self, store: &mut FineStore, device: &wgpu::Device, queue: &wgpu::Queue, scale: f32);

    /// What to draw instead of an original, in that one's pixels from its anchor. `None`: there is
    /// nothing, or nothing yet; once asked for it is on its way.
    fn get(&mut self, store: &mut FineStore, which: InFiles, color: [u8; 3]) -> Option<Fine>;

    /// Something that was asked for is still to come.
    fn is_busy(&self) -> bool;
}

#[derive(Clone)]
struct Shelf {
    y: u32,
    h: u32,
    x: u32,
}

#[derive(Clone, Default)]
struct Layer {
    shelves: Vec<Shelf>,
    bottom: u32,
    age: u32,
    used: u64,
    /// For pictures one can do without.
    extra: bool,
}

impl Layer {
    fn place(&mut self, w: u32, h: u32) -> Option<[u32; 2]> {
        let mut fits: Vec<&mut Shelf> = self.shelves.iter_mut().filter(|s| s.h >= h && s.x + w <= PAGE).collect();
        fits.sort_by_key(|s| s.h);
        let new = self.bottom + h <= PAGE;
        // rather a new shelf than one much too high
        let shelf = match fits.into_iter().next().filter(|s| !new || s.h <= h + h / 4 + CELL) {
            Some(s) => s,
            None if new => {
                self.shelves.push(Shelf { y: self.bottom, h, x: 0 });
                self.bottom += h;
                self.shelves.last_mut()?
            }
            None => return None,
        };
        let at = [shelf.x, shelf.y];
        shelf.x += w;
        Some(at)
    }
}

/// Which places on the layers are taken.
#[derive(Clone)]
struct Space {
    layers: Vec<Layer>,
    most: usize,
    /// The layers that are being filled: with what is needed, and with the rest.
    open: [usize; 2],
    now: u64,
    /// What is placed now is not needed yet.
    ahead: bool,
}

impl Space {
    fn new(most: usize) -> Self {
        Self { layers: Vec::new(), most: most.max(1), open: [usize::MAX; 2], now: 0, ahead: false }
    }

    /// A place of its own for a picture; `None` when everything is in use. `extra`: one can do
    /// without it.
    fn place(&mut self, w: u32, h: u32, extra: bool) -> Option<Spot> {
        if w == 0 || h == 0 || w > PAGE || h > PAGE {
            return None;
        }
        let (w, h) = (w.next_multiple_of(CELL), h.next_multiple_of(CELL));
        let open = self.open[usize::from(extra)];
        // (it may have been emptied for the others)
        let layer = self.layers.get_mut(open).filter(|l| l.extra == extra);
        let (open, at) = match layer.and_then(|l| l.place(w, h)) {
            Some(at) => (open, at),
            None => {
                let new = self.empty_layer(extra)?;
                self.open[usize::from(extra)] = new;
                (new, self.layers[new].place(w, h)?)
            }
        };
        let layer = &mut self.layers[open];
        layer.used = self.now;
        Some(Spot { layer: open as u32, age: layer.age, at })
    }

    /// Places for all of these, or for none: what belongs together is of no use in parts, and would
    /// only take the room of something else.
    fn place_all(&mut self, sizes: impl IntoIterator<Item = [u32; 2]>, extra: bool) -> Option<Vec<Spot>> {
        let mut tried = self.clone();
        let spots = sizes.into_iter().map(|[w, h]| tried.place(w, h, extra)).collect::<Option<_>>()?;
        *self = tried;
        Some(spots)
    }

    /// The same for what nobody has asked for yet: nothing that is needed goes for it.
    fn place_ahead(&mut self, sizes: impl IntoIterator<Item = [u32; 2]>, extra: bool) -> Option<Vec<Spot>> {
        self.ahead = true;
        let spots = self.place_all(sizes, extra);
        self.ahead = false;
        spots
    }

    /// What was put on this layer is not there any more.
    fn clear(&mut self, layer: usize) {
        if let Some(l) = self.layers.get_mut(layer) {
            *l = Layer { age: l.age.wrapping_add(1), extra: l.extra, ..Default::default() };
        }
    }

    /// So many layers pictures may have that one can do without.
    fn most_extra(&self) -> usize {
        (self.most * EXTRA / 4).max(1)
    }

    /// Nothing that was put anywhere is there any more.
    fn forget(&mut self) {
        for l in &mut self.layers {
            *l = Layer { age: l.age.wrapping_add(1), ..Default::default() };
        }
        self.open = [usize::MAX; 2];
    }

    fn empty_layer(&mut self, extra: bool) -> Option<usize> {
        let extras = self.layers.iter().filter(|l| l.extra).count();
        let enough = extra && extras >= self.most_extra();
        // (small ones that are not needed yet take half of the layers at most, and nothing goes for them)
        if self.ahead && !extra && (self.layers.len() - extras >= (self.most / 2).max(1) || self.layers.len() >= self.most) {
            return None;
        }
        if !enough && self.layers.len() < self.most {
            self.layers.push(Layer { extra, ..Default::default() });
            return Some(self.layers.len() - 1);
        }
        let quiet = if self.ahead { FORGOTTEN } else { IN_USE };
        let all = (0..self.layers.len()).filter(|&i| {
            let l = &self.layers[i];
            (l.extra || !enough && !self.ahead) && l.used + quiet <= self.now
        });
        // (the large ones go first: for them there are small ones)
        let oldest = all.min_by_key(|&i| (!self.layers[i].extra, self.layers[i].used))?;
        let l = &mut self.layers[oldest];
        *l = Layer { age: l.age.wrapping_add(1), extra, ..Default::default() };
        Some(oldest)
    }
}

struct Arrays {
    textures: [wgpu::Texture; 2],
    bind: wgpu::BindGroup,
    layers: u32,
}

pub struct FineStore {
    form: Form,
    layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    arrays: Arrays,
    space: Space,
    start: std::time::Instant,
}

impl FineStore {
    /// `budget`: bytes on the card.
    pub fn new(device: &wgpu::Device, budget: u64) -> Self {
        let form = Form::of(device);
        let most = (budget / form.layer_bytes()).clamp(2, device.limits().max_texture_array_layers as u64) as usize;
        let entry = |binding, ty| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty,
            count: None,
        };
        let array = wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: true },
            view_dimension: wgpu::TextureViewDimension::D2Array,
            multisampled: false,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("finer pictures"),
            entries: &[
                entry(0, array),
                entry(1, array),
                entry(2, wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering)),
            ],
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("finer pictures"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });
        let arrays = Self::arrays(device, form, &layout, &sampler, 2);
        Self { form, layout, sampler, arrays, space: Space::new(most), start: std::time::Instant::now() }
    }

    fn arrays(
        device: &wgpu::Device,
        form: Form,
        layout: &wgpu::BindGroupLayout,
        sampler: &wgpu::Sampler,
        layers: u32,
    ) -> Arrays {
        let textures = form.formats().map(|format| {
            device.create_texture(&wgpu::TextureDescriptor {
                label: Some("finer pictures"),
                size: wgpu::Extent3d { width: PAGE, height: PAGE, depth_or_array_layers: layers },
                mip_level_count: LEVELS,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::TEXTURE_BINDING
                    | wgpu::TextureUsages::COPY_DST
                    | wgpu::TextureUsages::COPY_SRC,
                view_formats: &[],
            })
        });
        let views = textures.each_ref().map(|t| {
            t.create_view(&wgpu::TextureViewDescriptor {
                dimension: Some(wgpu::TextureViewDimension::D2Array),
                ..Default::default()
            })
        });
        let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("finer pictures"),
            layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&views[0]) },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&views[1]) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(sampler) },
            ],
        });
        Arrays { textures, bind, layers }
    }

    pub fn form(&self) -> Form {
        self.form
    }

    pub fn layout(&self) -> &wgpu::BindGroupLayout {
        &self.layout
    }

    pub fn bind(&self) -> &wgpu::BindGroup {
        &self.arrays.bind
    }

    /// Bytes the textures take on the card now.
    pub fn bytes(&self) -> u64 {
        self.arrays.layers as u64 * self.form.layer_bytes()
    }

    /// Call once for every frame, before asking for pictures.
    pub fn begin_frame(&mut self) {
        self.space.now = self.start.elapsed().as_millis() as u64;
    }

    /// The picture put at `spot` is still there. Keeps its layer for a while.
    pub fn alive(&mut self, layer: u32, age: u32) -> bool {
        let now = self.space.now;
        match self.space.layers.get_mut(layer as usize) {
            Some(l) if l.age == age => {
                l.used = now;
                true
            }
            _ => false,
        }
    }

    /// The picture put at `spot` is still there. Does not keep it.
    pub fn holds(&self, layer: u32, age: u32) -> bool {
        self.space.layers.get(layer as usize).is_some_and(|l| l.age == age)
    }

    /// So many pixels there are, with the gaps between the pictures.
    pub fn pixels(&self) -> u64 {
        self.space.most as u64 * u64::from(PAGE) * u64::from(PAGE)
    }

    /// So many of them for pictures one can do without.
    pub fn extra_pixels(&self) -> u64 {
        self.space.most_extra() as u64 * u64::from(PAGE) * u64::from(PAGE)
    }

    /// The layers that hold such pictures, or those with the others.
    pub fn layers(&self, extra: bool) -> Vec<u32> {
        (0..).zip(&self.space.layers).filter(|(_, l)| l.extra == extra).map(|(i, _)| i).collect()
    }

    /// Everything on this layer goes, to make room.
    pub fn clear(&mut self, layer: u32) {
        self.space.clear(layer as usize);
    }

    /// Store pictures that are of use only together. `None`: there is no room for all of them now, and nothing has
    /// changed. `extra`: one can do without them, and they leave some room for the others.
    pub fn add(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, pictures: &[&Picture], extra: bool) -> Option<Vec<Spot>> {
        let spots = self.place(device, queue, pictures, extra, false)?;
        for (p, spot) in pictures.iter().zip(&spots) {
            self.write(queue, p, *spot);
        }
        Some(spots)
    }

    /// The same without the pictures themselves: each has to follow by [`Self::write`] before it is drawn.
    /// `ahead`: nobody has asked for them yet, so nothing that is needed goes for them.
    pub fn place(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, pictures: &[&Picture], extra: bool, ahead: bool) -> Option<Vec<Spot>> {
        let fits = |p: &Picture, mask: bool, levels: &[Vec<u8>]| {
            let size = |level: usize| self.form.rows(mask, p.size[0] >> level, p.size[1] >> level);
            let whole = levels.len() >= LEVELS as usize && p.size.iter().all(|s| s % CELL == 0);
            whole && levels.iter().take(LEVELS as usize).enumerate().all(|(n, data)| data.len() == (size(n).0 * size(n).1) as usize)
        };
        if !pictures.iter().all(|p| fits(p, false, &p.levels) && p.mask.as_ref().is_none_or(|m| fits(p, true, m))) {
            log::warn!("finer pictures with too much or too little in them");
            return None;
        }
        let sizes = pictures.iter().map(|p| p.size);
        let spots = if ahead { self.space.place_ahead(sizes, extra) } else { self.space.place_all(sizes, extra) }?;
        while spots.iter().any(|s| s.layer >= self.arrays.layers) {
            self.grow(device, queue, self.arrays.layers * 2);
        }
        Some(spots)
    }

    /// Bytes the textures may take on the card.
    pub fn most_bytes(&self) -> u64 {
        self.space.most as u64 * self.form.layer_bytes()
    }

    /// All the memory it may have, now: to grow in a match would hold up a picture.
    pub fn grow_whole(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) {
        if (self.arrays.layers as usize) < self.space.most {
            self.grow(device, queue, self.space.most as u32);
        }
    }

    /// A picture to where it was placed.
    pub fn write(&self, queue: &wgpu::Queue, p: &Picture, spot: Spot) {
        for (mask, levels) in [(false, Some(&p.levels)), (true, p.mask.as_ref())] {
            for (level, data) in levels.into_iter().flatten().enumerate().take(LEVELS as usize) {
                let (w, h) = (p.size[0] >> level, p.size[1] >> level);
                let (row, rows) = self.form.rows(mask, w, h);
                queue.write_texture(
                    wgpu::TexelCopyTextureInfo {
                        texture: &self.arrays.textures[mask as usize],
                        mip_level: level as u32,
                        origin: wgpu::Origin3d { x: spot.at[0] >> level, y: spot.at[1] >> level, z: spot.layer },
                        aspect: wgpu::TextureAspect::All,
                    },
                    data,
                    wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: Some(rows) },
                    wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
                );
            }
        }
    }

    /// Everything goes, and most of the memory: the machine needs it for something else.
    pub fn give_back(&mut self, device: &wgpu::Device) {
        self.space.forget();
        self.arrays = Self::arrays(device, self.form, &self.layout, &self.sampler, 1);
    }

    /// More layers, with what is there.
    fn grow(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, layers: u32) {
        let old = self.arrays.layers;
        let layers = layers.min(self.space.most as u32).max(old + 1);
        let new = Self::arrays(device, self.form, &self.layout, &self.sampler, layers);
        let mut enc = device.create_command_encoder(&Default::default());
        for (from, to) in self.arrays.textures.iter().zip(&new.textures) {
            for level in 0..LEVELS {
                let at = |texture| wgpu::TexelCopyTextureInfo {
                    texture,
                    mip_level: level,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                };
                enc.copy_texture_to_texture(
                    at(from),
                    at(to),
                    wgpu::Extent3d { width: PAGE >> level, height: PAGE >> level, depth_or_array_layers: old },
                );
            }
        }
        queue.submit([enc.finish()]);
        self.arrays = new;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pictures_never_overlap() {
        let mut space = Space::new(3);
        let mut taken: Vec<(Spot, [u32; 2])> = Vec::new();
        let mut n = 7u32;
        let mut full = false;
        for _ in 0..4000 {
            n = n.wrapping_mul(1103515245).wrapping_add(12345);
            let (w, h) = (16 + (n >> 8) % 300, 16 + (n >> 20) % 200);
            let Some(s) = space.place(w, h, false) else {
                full = true;
                break;
            };
            assert!(s.at[0] + w <= PAGE && s.at[1] + h <= PAGE);
            assert!(s.at.iter().all(|v| v % CELL == 0));
            for (o, [ow, oh]) in taken.iter().filter(|(o, _)| o.layer == s.layer) {
                let apart = s.at[0] >= o.at[0] + ow
                    || o.at[0] >= s.at[0] + w
                    || s.at[1] >= o.at[1] + oh
                    || o.at[1] >= s.at[1] + h;
                assert!(apart, "{s:?} {w}x{h} on {o:?} {ow}x{oh}");
            }
            taken.push((s, [w, h]));
        }
        assert!(full, "everything was drawn just now, so nothing may be dropped");
        let area: u64 = taken.iter().map(|(_, [w, h])| *w as u64 * *h as u64).sum();
        let all = 3 * PAGE as u64 * PAGE as u64;
        assert!(area * 10 > all * 6, "only {} % used", area * 100 / all);
    }

    #[test]
    fn the_layer_not_drawn_for_longest_goes_first() {
        let mut space = Space::new(2);
        let a = space.place(PAGE, PAGE, false).unwrap();
        space.now = 100;
        let b = space.place(PAGE, PAGE, false).unwrap();
        assert_eq!((a.layer, b.layer), (0, 1));
        space.now = 200;
        assert!(space.place(16, 16, false).is_none());
        // the first one is drawn again, the second one is not
        space.now = 5000;
        space.layers[0].used = 5000;
        let c = space.place(16, 16, false).unwrap();
        assert_eq!((c.layer, c.age), (1, 1));
        assert_eq!(space.layers[0].age, 0);
        assert!(space.place(PAGE + 1, 1, false).is_none());
    }

    #[test]
    fn large_pictures_leave_room_for_the_small_ones() {
        let mut space = Space::new(4);
        for n in 0..3 {
            assert_eq!(space.place(PAGE, PAGE, true).map(|s| s.layer), Some(n));
        }
        assert!(space.place(16, 16, true).is_none(), "the last layer is not for them");
        assert_eq!(space.place(16, 16, false).map(|s| s.layer), Some(3));
        assert_eq!(space.place(PAGE - 16, 16, false).map(|s| s.at), Some([16, 0]));
        // nothing large is seen any more: all of it may be filled with small ones
        space.now = 5000;
        for n in 0..3 {
            assert_eq!(space.place(PAGE, PAGE, false).map(|s| (s.layer, s.age)), Some((n, 1)));
        }
        space.layers[3].used = 5000;
        assert!(space.place(PAGE, PAGE, false).is_none() && space.place(16, 16, true).is_none());
    }

    #[test]
    fn what_is_not_needed_yet_takes_nothing_away() {
        let mut space = Space::new(4);
        let whole = || [[PAGE, PAGE]];
        // small ones: half of the layers
        assert!(space.place_ahead(whole(), false).is_some() && space.place_ahead(whole(), false).is_some());
        assert!(space.place_ahead(whole(), false).is_none());
        // large ones: what is free, then the place of large ones that nobody has seen for long
        assert!(space.place_ahead(whole(), true).is_some() && space.place_ahead(whole(), true).is_some());
        space.now = IN_USE * 2;
        assert!(space.place_ahead(whole(), true).is_none());
        // (what is needed gets a large one's place at once)
        assert_eq!(space.place(PAGE, PAGE, false).map(|s| (s.layer, s.age)), Some((2, 1)));
        space.now = FORGOTTEN * 2;
        assert_eq!(space.place_ahead(whole(), true).map(|s| (s[0].layer, s[0].age)), Some((3, 1)));
        assert!(space.place_ahead(whole(), true).is_none() && space.place_ahead(whole(), false).is_none());
        assert!(!space.ahead);
    }

    #[test]
    fn a_picture_gets_sharp_little_by_little() {
        let fine = Fine { layer: 2047, uv: [0.0; 4], size: [8.0; 2], offset: [0.0; 2], team: [0; 4] };
        assert_eq!(fine.softer(0.0), fine);
        assert_eq!(fine.softer(1.0).layer, 255 << 16 | 2047);
        assert_eq!(fine.softer(1.0).softer(0.0), fine);
        assert!(fine.softer(9.0).layer < u32::MAX - 2, "the numbers above are for ordinary pictures");
    }

    #[test]
    fn what_belongs_together_is_placed_as_a_whole() {
        let mut space = Space::new(2);
        let half = [PAGE, PAGE / 2];
        assert_eq!(space.place_all([half, half, half], false).map(|s| s.len()), Some(3));
        // the last one of these has no place, so the first one takes none either
        assert!(space.place_all([half, half], false).is_none());
        assert_eq!(space.layers.iter().map(|l| l.bottom).collect::<Vec<_>>(), [PAGE, PAGE / 2]);
        assert_eq!(space.place_all([half], false).map(|s| (s[0].layer, s[0].at)), Some((1, [0, PAGE / 2])));
        // one is given up for something better
        space.clear(0);
        assert_eq!(space.layers[0].age, 1);
        space.now = 5000;
        space.layers[1].used = 5000;
        assert_eq!(space.place_all([half, half], false).map(|s| (s[0].layer, s[0].age)), Some((0, 2)));
    }

    #[test]
    fn nothing_is_left_after_giving_back() {
        let mut space = Space::new(2);
        let old = [space.place(PAGE, PAGE, false).unwrap(), space.place(16, 16, true).unwrap()];
        space.forget();
        assert!(old.iter().all(|s| space.layers[s.layer as usize].age != s.age));
        space.now = 5000;
        assert!(space.place(PAGE, PAGE, false).is_some_and(|new| !old.contains(&new)));
    }

    #[test]
    fn budget_in_layers() {
        assert_eq!(Form::Blocks.layer_bytes(), 2048 * 2048 * 21 / 16 * 3 / 2);
        assert_eq!(Form::Pixels.layer_bytes(), 2048 * 2048 * 21 / 16 * 5);
    }
}
