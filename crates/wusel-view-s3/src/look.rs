// SPDX-License-Identifier: GPL-3.0-or-later

//! What things look like. The view of a Settlers III match knows the rules'
//! things (a sawmill, a bearer with a plank, a tree) and where they are, but
//! not one picture: it asks a [`Look`]. [`crate::s3look::S3Look`] answers with
//! the pictures of The Settlers III; a look with the pictures of another game
//! can stand in front of it. The Settlers II view has the same interface with
//! that game's things.
//!
//! # How the view uses a look
//!
//! 1. For every visible thing it calls the method for that kind of thing, for
//!    example [`Look::building`], in every frame.
//! 2. The look pushes the [`Part`]s the thing is made of into [`Parts`], in
//!    drawing order (shadows first), and returns `true`. A part names a
//!    picture by a [`PictureId`] that only this look understands.
//! 3. The first time an id comes up, the view calls [`Look::image`] and keeps
//!    the picture on the graphics card. Ids must stay valid and must always
//!    mean the same picture.
//! 4. `false` means "I have nothing for this": the view asks the next look in
//!    its list ([`Looks`]). What was pushed before is thrown away. All methods
//!    have a default that answers so; a look starts with one method and grows.
//!
//! # Sizes
//!
//! All positions are in **land pixels**: the pixels of the original Settlers
//! III picture, in which a point is 16 wide, a row 9 high and one step of
//! height 2 ([`crate::grid`]). x goes right, y down. A thing's own point is
//! `[0, 0]`: the point of the map it stands on, on the ground.
//!
//! A look with larger pictures sets [`Parts::scale`] first: how many land
//! pixels one picture pixel covers. With 0.5 the pictures appear at half their
//! size while the land is shown 1:1, and at their own size when the land is
//! enlarged twice. [`Look::native_zoom`] tells the enlargement of the land at
//! which the look is at its best.
//!
//! # Time
//!
//! Two kinds of animation exist:
//! - **Loops** (trees, flags, waves) run by [`Moment::time`]. The look knows
//!   how many frames there are and how long they last: [`Moment::frame`].
//! - **Actions** (walking, felling a tree, falling down) follow the rules: the
//!   view passes how far the action is, 0 to 1, and the look spreads as many
//!   frames over it as it has. An action never ends early or late.

pub use wusel_drawings::Kind as Own;
pub use wusel_drawings::small::{LANDS as BLOW_LANDS, Spell as Miracle};
pub use wusel_gpu::fine::InFiles;
use std::sync::Arc;
use wusel_formats_s3::contents::{Action, Building, Direction, Good, Landscape, People, Settler};
use wusel_formats_s3::map::types::Resource;

/// In whose manner our own drawings for a people are.
pub fn manner(people: People) -> wusel_drawings::Manner {
    use wusel_drawings::Manner::*;
    match people {
        People::Roman => S3Romans,
        People::Egyptian => S3Egyptians,
        People::Asian => S3Asians,
        People::Amazon => S3Amazons,
    }
}

/// A picture of a look; the number means whatever the look wants.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PictureId(pub u64);

/// A decoded picture.
#[derive(Debug, Clone, PartialEq)]
pub struct Image {
    pub width: u32,
    pub height: u32,
    /// The pixel (from the top left corner) that lies on the part's position.
    pub origin: [i32; 2],
    /// Red, green, blue, alpha per pixel (sRGB, alpha not premultiplied). For a
    /// shadow only alpha counts: how dark the ground becomes, 136 in Settlers III.
    pub rgba: Vec<u8>,
    /// A second picture of the same size, drawn over the first after
    /// multiplying it with the player's colour: white gives the pure colour,
    /// grey a darker one, alpha 0 leaves the first picture visible.
    pub player: Option<Vec<u8>>,
}

/// One picture of a thing. Built by [`Parts::push`] and the setters.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Part {
    pub picture: PictureId,
    /// Darkens what is below instead of covering it.
    pub shadow: bool,
    /// Where the picture's origin goes, in land pixels from the thing's point.
    pub at: [f32; 2],
    /// Land pixels per picture pixel.
    pub scale: f32,
    /// How much of the picture is visible, from its lower edge up (0-1): walls
    /// that grow.
    pub visible: f32,
    /// 1 is opaque.
    pub alpha: f32,
    /// Multiplied with the picture, white changes nothing.
    pub tint: [u8; 3],
    /// Colour for the player's parts instead of the owner's.
    pub player_color: Option<[u8; 3]>,
    /// Drawn as if it stood this many rows nearer to the viewer: the front
    /// wall of a tower stands before the soldiers on it, the parts of a store
    /// around the goods in it.
    pub row: f32,
    /// Lies on the ground, below everything that stands (a paved place).
    pub flat: bool,
}

impl Part {
    /// Moves the part; in picture pixels, so times the scale.
    pub fn at(&mut self, x: f32, y: f32) -> &mut Self {
        self.at = [x * self.scale, y * self.scale];
        self
    }

    pub fn visible(&mut self, fraction: f32) -> &mut Self {
        self.visible = fraction.clamp(0.0, 1.0);
        self
    }

    pub fn alpha(&mut self, alpha: f32) -> &mut Self {
        self.alpha = alpha.clamp(0.0, 1.0);
        self
    }

    pub fn tint(&mut self, color: [u8; 3]) -> &mut Self {
        self.tint = color;
        self
    }

    pub fn player_color(&mut self, color: [u8; 3]) -> &mut Self {
        self.player_color = Some(color);
        self
    }

    pub fn row(&mut self, rows: f32) -> &mut Self {
        self.row = rows;
        self
    }

    pub fn flat(&mut self) -> &mut Self {
        self.flat = true;
        self
    }
}

/// The parts of one thing in drawing order.
#[derive(Debug, Clone)]
pub struct Parts {
    pub list: Vec<Part>,
    /// Land pixels per picture pixel for the parts pushed from now on. 1 at
    /// the beginning of every call.
    pub scale: f32,
}

impl Default for Parts {
    fn default() -> Self {
        Self { list: Vec::new(), scale: 1.0 }
    }
}

impl Parts {
    pub fn clear(&mut self) {
        self.list.clear();
        self.scale = 1.0;
    }

    /// Adds a picture at the thing's point.
    pub fn push(&mut self, picture: PictureId) -> &mut Part {
        self.add(picture, false)
    }

    /// Adds a shadow. Shadows fall on the ground and on things that stand
    /// clearly farther away, never on the thing itself or its neighbours.
    pub fn shadow(&mut self, picture: PictureId) -> &mut Part {
        self.add(picture, true)
    }

    fn add(&mut self, picture: PictureId, shadow: bool) -> &mut Part {
        self.list.push(Part {
            picture,
            shadow,
            at: [0.0; 2],
            scale: self.scale,
            visible: 1.0,
            alpha: 1.0,
            tint: [255; 3],
            player_color: None,
            row: 0.0,
            flat: false,
        });
        let last = self.list.len() - 1;
        &mut self.list[last]
    }
}

/// When and where something is drawn, for loops.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Moment {
    /// Milliseconds of game time.
    pub time: u64,
    /// The point of the thing, so that not all trees sway in step.
    pub x: u16,
    pub y: u16,
}

impl Moment {
    /// Which of `frames` is due when each takes `length` milliseconds; `shift`
    /// frames ahead.
    pub fn frame(&self, frames: u32, length: u32, shift: u32) -> u32 {
        let step = self.time / length.max(1) as u64 + shift as u64;
        (step % frames.max(1) as u64) as u32
    }

    /// Frames to be ahead of others: a number that looks random but depends
    /// only on the place.
    pub fn shift(&self) -> u32 {
        self.x as u32 * 167 + self.y as u32 * 1223
    }
}

/// Kinds of things for which a look can be chosen separately.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Group {
    /// With flags and border posts.
    Buildings,
    /// With donkeys, ships, arrows and spells.
    Settlers,
    Goods,
    /// Trees, stones, fields, waves, animals, signs.
    Nature,
    Ground,
    /// Selection, work area, places to build.
    Marks,
}

impl Group {
    pub const ALL: [Self; 6] = [
        Self::Buildings,
        Self::Settlers,
        Self::Goods,
        Self::Nature,
        Self::Ground,
        Self::Marks,
    ];
}

/// The look that is asked first about the things of one player, by [`Group`]: its number
/// in [`Looks`]. `None`: as for everybody. So each player can look like another tribe.
pub type Lent = [Option<u8>; Group::ALL.len()];

/// All things of a player from one look.
pub const fn lent(look: u8) -> Lent {
    let mut all = [Some(look); Group::ALL.len()];
    all[Group::Ground as usize] = None;
    all[Group::Marks as usize] = None;
    all
}

/// How far a building is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Stage {
    /// First the frame grows, then the finished building over it; both 0 to 1.
    Construction { frame: f32, walls: f32 },
    Finished,
}

impl Stage {
    /// From a single progress for both phases, as the rules count it: the
    /// first half is the frame. `None`: nothing to be seen yet.
    pub fn from_progress(progress: f32) -> Option<Self> {
        match progress {
            p if p >= 0.99 => Some(Self::Finished),
            p if p >= 0.5 => Some(Self::Construction { frame: 1.0, walls: p * 2.0 - 1.0 }),
            p if p >= 0.01 => Some(Self::Construction { frame: p * 2.0, walls: 0.0 }),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BuildingInfo {
    pub kind: Building,
    /// A building that the game does not have: shown by a drawing of our own if there is one in
    /// the manner of the people, else `kind` stands in for it.
    pub own: Option<Own>,
    pub people: People,
    pub stage: Stage,
    /// The mill turns.
    pub working: bool,
    /// Metal runs out of the smelter, 0 to 1.
    pub metal: Option<f32>,
}

impl BuildingInfo {
    /// A finished building with nobody at work.
    pub fn new(kind: Building, people: People) -> Self {
        Self { kind, own: None, people, stage: Stage::Finished, working: false, metal: None }
    }
}

/// A place at a building, from the building's point.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Place {
    pub at: [f32; 2],
    /// Rows nearer to the viewer than the building, see [`Part::row`].
    pub row: f32,
}

/// Where a soldier stands in a tower.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SoldierPlace {
    pub at: [f32; 2],
    /// On the roof, for bowmen; else behind a window.
    pub roof: bool,
    /// The soldier behind a window looks to the right.
    pub right: bool,
}

/// Places at a building that belong to its pictures.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct BuildingPlaces {
    pub flag: Option<(FlagKind, Place)>,
    /// Foot of the smoke; `true`: with fire.
    pub smoke: Option<(bool, Place)>,
    /// In the order of the rules: first those behind windows, then the roof.
    pub soldiers: Vec<SoldierPlace>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FlagKind {
    /// On a pole in front of the door.
    Door,
    /// Small, on the roof.
    Roof,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SettlerInfo {
    pub kind: Settler,
    pub people: People,
    pub action: Action,
    pub direction: Direction,
    /// Carried or worked on.
    pub good: Good,
    /// How far the action is, 0 to 1. Walking: 0 to 1 are two steps, one with
    /// each foot; a way from point to point is one of them.
    pub progress: f32,
}

/// A ship is drawn in three layers with its load between them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShipLayer {
    Hull,
    Sail,
    /// The side towards the viewer.
    Front,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShipInfo {
    /// [`Settler::Ferry`] or [`Settler::CargoShip`].
    pub kind: Settler,
    pub people: People,
    pub direction: Direction,
    pub sailing: bool,
}

/// Where people and goods stand on a ship.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Deck {
    /// Land pixels above the water.
    pub height: f32,
    /// Steps to the front and to the right of the ship's middle, for each passenger or stack.
    pub seats: [(f32, f32); 7],
}

impl Deck {
    /// On a ship of Settlers III; [`Settler::Ferry`] carries people, the other one goods.
    pub const fn of_three(kind: Settler) -> Self {
        const PEOPLE: [(f32, f32); 7] = [
            (2.0, 0.0), (-2.0, 1.0), (-2.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0),
        ];
        const GOODS: [(f32, f32); 7] = [
            (0.0, 0.0), (3.0, 0.0), (-2.0, 0.0), (0.0, 0.0), (0.0, 0.0), (0.0, 0.0), (0.0, 0.0),
        ];
        match kind {
            Settler::Ferry => Self { height: 10.0, seats: PEOPLE },
            _ => Self { height: 18.0, seats: GOODS },
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TreePhase {
    /// Sways in the wind.
    Grown,
    /// From the sapling (0) to the grown tree (1).
    Growing(f32),
    /// Cut: falls, loses its branches, rots; 0 to 1.
    Dead(f32),
    Burning,
}

/// The seven kinds of trees times two, in the order of the map files' numbers.
pub const TREE_KINDS: u8 = 14;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Crop {
    Corn,
    Rice,
    Wine,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CropPhase {
    Growing(f32),
    Ripe,
    Harvested,
}

/// Things of the land and everything that belongs to nobody.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum NatureInfo {
    /// `kind` is below [`TREE_KINDS`].
    Tree { kind: u8, phase: TreePhase },
    /// Stone to cut with the number of pieces left, 0 to 12.
    Stone { left: u8 },
    Crop { crop: Crop, phase: CropPhase },
    /// Empty, being filled, full.
    Hive { fill: u8 },
    /// Mushrooms, wrecks, rocks and so on by their number in map files, see
    /// [`wusel_formats_s3::map::types::map_object`].
    Decoration(u8),
    /// Glitter on a piece of water 4 points wide and 4 rows high.
    Waves,
    /// A fish that jumps now and then.
    Fish,
    Pig,
    /// Donkey on its pasture.
    Donkey,
    /// The geologist's sign; `amount` from 0 to 1.
    Sign { found: Option<Resource>, amount: f32 },
}

/// Things that happen for a short time; `progress` goes from 0 to 1.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum EffectInfo {
    /// A building collapses.
    Collapse,
    /// Smoke out of a chimney.
    Smoke { fire: bool },
    /// The soul of a dying settler.
    Ghost,
    /// He himself falls. The Settlers III has no pictures of that: only the soul is seen.
    Dying { kind: Settler, people: People, direction: Direction },
    /// A priest's spell, by the number of its animation in the original files.
    Spell(u16),
    /// A miracle that The Settlers III does not have, drawn by us.
    Miracle(Miracle),
    /// The blow of a Viking's war machine, drawn by us too.
    Blow,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShotKind {
    Arrow,
    /// The stone, bolt or ball of a catapult, ballista or cannon.
    Of(Settler),
}

/// What a priest has done to a settler.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Spell {
    Motivated,
    Morale,
    Defeatism,
    Shield,
    NoArrows,
    Frozen,
    GreenThumb,
    /// These three only happen with tribes of Settlers IV.
    Bloodlust,
    Afraid,
    Invisible,
}

impl Spell {
    pub const ALL: [Self; 10] = [
        Self::Motivated,
        Self::Morale,
        Self::Defeatism,
        Self::Shield,
        Self::NoArrows,
        Self::Frozen,
        Self::GreenThumb,
        Self::Bloodlust,
        Self::Afraid,
        Self::Invisible,
    ];

    /// Of whose sign the drawing is ours; `None`: it is in the game's files.
    pub fn own(self) -> Option<Miracle> {
        match self {
            Self::Bloodlust => Some(Miracle::Bloodlust),
            Self::Afraid => Some(Miracle::Fear),
            Self::Invisible => Some(Miracle::Invisibility),
            _ => None,
        }
    }
}

/// Symbols drawn over the land for the person playing.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MarkInfo {
    /// Frame around a settler.
    SelectedSettler,
    /// Above a settler, 0 dead to 1 healthy.
    Health(f32),
    /// Beside a settler; the first of several has the number 0.
    Spell { spell: Spell, number: u8 },
    SelectedBuilding,
    /// Post on the edge of a work area; 0 is the innermost ring, 1 the outermost.
    WorkArea(f32),
    /// A building fits here: 0 = the ground is flat, 1 = much to dig.
    Construction(f32),
    /// Posts around a building site, and the sign in its middle.
    SitePost,
    SiteSign,
    /// Where settlers were sent; fades from 0 to 1.
    MoveTarget(f32),
    /// Place the view jumped to; `small` in its second half.
    Goto { small: bool },
}

/// One picture of a [`Ground`]; it repeats in both directions.
#[derive(Debug, Clone, PartialEq)]
pub struct GroundTexture {
    pub width: u32,
    pub height: u32,
    /// Opaque, sRGB.
    pub rgba: Vec<u8>,
}

/// Everything about the ground.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Ground {
    /// At most 256, best with sides that are powers of two.
    pub textures: Vec<GroundTexture>,
}

/// A triangle of the ground with the landscapes of its corners.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GroundTriangle {
    /// The point it belongs to: its tip when it points up, its left corner
    /// when it points down.
    pub x: i32,
    pub y: i32,
    pub up: bool,
    /// Pointing up: tip `(x, y)`, left `(x, y + 1)`, right `(x + 1, y + 1)`.
    /// Pointing down: left `(x, y)`, tip `(x + 1, y + 1)`, right `(x + 1, y)`.
    pub corners: [Landscape; 3],
}

/// Which part of which texture lies on a triangle.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GroundPart {
    /// Index in [`Ground::textures`].
    pub texture: u16,
    /// Texture pixels for the corners in the order of [`GroundTriangle::corners`],
    /// 0 to 4095 with a precision of 1/16.
    pub at: [[f32; 2]; 3],
}

/// See the module's documentation.
pub trait Look: Send + Sync {
    /// For messages and settings.
    fn name(&self) -> &str;

    /// What is to be heard of somebody's work in the game that the pictures are from: after
    /// which part of the action (0 to 1), and the number of the sound there. `None`: what
    /// Settlers III has for it.
    fn sound(&self, _what: &SettlerInfo) -> Option<(f32, u16)> {
        None
    }

    /// The picture behind an id that this look has pushed. `None`: it does not
    /// exist (not everything has a shadow); nothing is drawn.
    fn image(&self, picture: PictureId) -> Option<Image>;

    /// Which picture of the game's files is shown as it lies there, or its shadow, which is a
    /// part of the same picture. There may be a finer one of it
    /// ([`crate::view::View::set_finer`]).
    fn in_files(&self, _picture: PictureId) -> Option<InFiles> {
        None
    }

    /// The enlargement of the land at which this look's pictures appear in
    /// their own size.
    fn native_zoom(&self) -> f32 {
        1.0
    }

    /// The building itself, without flag, smoke, soldiers and goods.
    fn building(&self, _what: &BuildingInfo, _at: Moment, _out: &mut Parts) -> bool {
        false
    }

    /// The places that belong to the pictures of [`Self::building`]. Only
    /// asked if this look draws the building.
    fn places(&self, _kind: Building, _people: People) -> Option<&BuildingPlaces> {
        None
    }

    /// The same with more knowledge. Asked first.
    fn places_of(&self, what: &BuildingInfo) -> Option<&BuildingPlaces> {
        self.places(what.kind, what.people)
    }

    /// A soldier behind the window of a tower; its origin is a
    /// [`SoldierPlace`]. Soldiers on the roof are ordinary settlers.
    fn guard(&self, _kind: Settler, _people: People, _right: bool, _out: &mut Parts) -> bool {
        false
    }

    /// The bowl of a temple, 0 empty to 1 full, placed from the temple's point.
    fn bowl(&self, _people: People, _fill: f32, _out: &mut Parts) -> bool {
        false
    }

    fn flag(&self, _kind: FlagKind, _people: People, _at: Moment, _out: &mut Parts) -> bool {
        false
    }

    fn border_post(&self, _people: People, _out: &mut Parts) -> bool {
        false
    }

    /// Landing place of ships.
    fn dock(&self, _out: &mut Parts) -> bool {
        false
    }

    /// A settler with its shadow and what it carries, at its point. The view
    /// moves it between the points.
    fn settler(&self, _what: &SettlerInfo, _out: &mut Parts) -> bool {
        false
    }

    fn ship(&self, _what: &ShipInfo, _layer: ShipLayer, _out: &mut Parts) -> bool {
        false
    }

    /// Where the load of this look's ships stands.
    fn deck(&self, kind: Settler) -> Deck {
        Deck::of_three(kind)
    }

    /// A ship being built, 0 to 1.
    fn ship_site(&self, _what: &ShipInfo, _progress: f32, _out: &mut Parts) -> bool {
        false
    }

    /// `count` pieces (1 to 8) on one stack.
    fn stack(&self, _good: Good, _count: u8, _out: &mut Parts) -> bool {
        false
    }

    /// The picture of a good for a panel, made for a height of `size` pixels, `pressed` if it is on
    /// a button that is on. `false`: there is none, so the panel takes a stack of one.
    fn icon(&self, _good: Good, _size: u32, _pressed: bool, _out: &mut Parts) -> bool {
        false
    }

    fn nature(&self, _what: &NatureInfo, _at: Moment, _out: &mut Parts) -> bool {
        false
    }

    /// `progress` 0 to 1 over the whole flight; 1: it lies on the ground.
    fn shot(&self, _what: ShotKind, _to: Direction, _progress: f32, _out: &mut Parts) -> bool {
        false
    }

    fn effect(&self, _what: EffectInfo, _progress: f32, _out: &mut Parts) -> bool {
        false
    }

    fn mark(&self, _what: MarkInfo, _out: &mut Parts) -> bool {
        false
    }

    /// The ground textures. Asked once; [`Self::ground_part`] follows if there
    /// are any. One look draws the whole ground, so it should answer for every
    /// landscape, if need be with a similar one.
    fn ground(&self) -> Option<Ground> {
        None
    }

    fn ground_part(&self, _what: &GroundTriangle) -> Option<GroundPart> {
        None
    }
}

/// The looks a view may use and in which order, for each [`Group`] separately.
#[derive(Clone)]
pub struct Looks {
    looks: Vec<Arc<dyn Look>>,
    order: [Vec<usize>; Group::ALL.len()],
}

impl Looks {
    /// The first look is asked first, for everything. The last one should be
    /// [`crate::s3look::S3Look`], which has an answer to every question.
    pub fn new(looks: Vec<Box<dyn Look>>) -> Self {
        let all: Vec<usize> = (0..looks.len()).collect();
        let looks = looks.into_iter().map(Arc::from).collect();
        Self { looks, order: std::array::from_fn(|_| all.clone()) }
    }

    /// Adds a look that is asked only where a player ([`Lent`]) or [`Self::prefer`] says so,
    /// and returns its number.
    pub fn add(&mut self, look: Box<dyn Look>) -> usize {
        self.share(look.into())
    }

    /// The same for one that others use, too.
    pub fn share(&mut self, look: Arc<dyn Look>) -> usize {
        self.looks.push(look);
        self.looks.len() - 1
    }

    /// Everybody is asked in the same order.
    pub fn is_like(&self, other: &Looks) -> bool {
        self.order == other.order
    }

    pub fn len(&self) -> usize {
        self.looks.len()
    }

    pub fn is_empty(&self) -> bool {
        self.looks.is_empty()
    }

    pub fn get(&self, look: usize) -> &dyn Look {
        &*self.looks[look]
    }

    pub(crate) fn all(&self) -> &[Arc<dyn Look>] {
        &self.looks
    }

    /// Asks `look` first for things of this group, then the others as before.
    pub fn prefer(&mut self, group: Group, look: usize) {
        if look < self.looks.len() {
            let order = &mut self.order[group as usize];
            order.retain(|&l| l != look);
            order.insert(0, look);
        }
    }

    /// Asks the looks of a group one after another. Returns which one answered;
    /// its parts are in `out`.
    pub fn ask(
        &self,
        group: Group,
        out: &mut Parts,
        question: impl Fn(&dyn Look, &mut Parts) -> bool,
    ) -> Option<usize> {
        self.ask_first(None, group, out, question)
    }

    /// The same, but first the look of a player, see [`Lent`].
    pub fn ask_first(
        &self,
        first: Option<u8>,
        group: Group,
        out: &mut Parts,
        question: impl Fn(&dyn Look, &mut Parts) -> bool,
    ) -> Option<usize> {
        let first = first.map(|l| l as usize).filter(|&l| l < self.looks.len());
        for i in first.into_iter().chain(self.order[group as usize].iter().copied()) {
            out.clear();
            if question(&*self.looks[i], out) {
                return Some(i);
            }
        }
        out.clear();
        None
    }

    /// The ground of the first look that has one, and which look it is.
    pub fn ground(&self) -> Option<(usize, Ground)> {
        self.grounds().find_map(|i| Some((i, self.looks[i].ground()?)))
    }

    /// The looks in the order in which they are asked for a ground.
    pub(crate) fn grounds(&self) -> impl Iterator<Item = usize> {
        self.order[Group::Ground as usize].iter().copied()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Draws goods as picture `n`, but only iron ones if `picky`.
    struct Test {
        n: u64,
        picky: bool,
    }

    impl Look for Test {
        fn name(&self) -> &str {
            "test"
        }

        fn image(&self, _: PictureId) -> Option<Image> {
            None
        }

        fn stack(&self, good: Good, _: u8, out: &mut Parts) -> bool {
            out.scale = 0.5;
            out.push(PictureId(self.n)).at(4.0, 2.0);
            !self.picky || good == Good::Iron
        }
    }

    #[test]
    fn falls_back_to_the_next_look() {
        let test = |n, picky| Box::new(Test { n, picky }) as Box<dyn Look>;
        let mut looks = Looks::new(vec![test(1, true), test(2, false)]);
        let mut out = Parts::default();
        let mut ask = |looks: &Looks, good| {
            let who = looks.ask(Group::Goods, &mut out, |l, o| l.stack(good, 1, o));
            assert_eq!(out.list.len(), 1);
            assert_eq!(out.list[0].at, [2.0, 1.0]);
            (who, out.list[0].picture.0)
        };
        assert_eq!(ask(&looks, Good::Iron), (Some(0), 1));
        assert_eq!(ask(&looks, Good::Wine), (Some(1), 2));
        looks.prefer(Group::Goods, 1);
        assert_eq!(ask(&looks, Good::Iron), (Some(1), 2));
        let third = looks.add(test(3, true)) as u8;
        assert_eq!(ask(&looks, Good::Iron), (Some(1), 2), "nobody has asked for it");
        let mut out = Parts::default();
        let mut first = |look, good| {
            looks.ask_first(look, Group::Goods, &mut out, |l, o| l.stack(good, 1, o))
        };
        assert_eq!(first(Some(third), Good::Iron), Some(2));
        assert_eq!(first(Some(third), Good::Wine), Some(1), "it has no wine");
        assert_eq!(first(Some(77), Good::Iron), Some(1));
        let mut out = Parts::default();
        let mark = |l: &dyn Look, o: &mut Parts| l.mark(MarkInfo::SelectedSettler, o);
        assert_eq!(looks.ask(Group::Marks, &mut out, mark), None);
        assert!(looks.ground().is_none());
    }

    #[test]
    fn time_and_stages() {
        let m = Moment { time: 1000, x: 0, y: 0 };
        assert_eq!(m.frame(8, 100, 0), 2);
        assert_eq!(m.frame(8, 100, 7), 1);
        assert_eq!(m.frame(0, 0, 3), 0);
        assert_eq!(Stage::from_progress(0.0), None);
        let half = Stage::Construction { frame: 0.5, walls: 0.0 };
        assert_eq!(Stage::from_progress(0.25), Some(half));
        let walls = Stage::Construction { frame: 1.0, walls: 0.5 };
        assert_eq!(Stage::from_progress(0.75), Some(walls));
        assert_eq!(Stage::from_progress(1.0), Some(Stage::Finished));
    }
}
