// Ported from JSettlers (https://github.com/paulwedeck/settlers-remake), commit 6ad8c4230a4a
// Copyright (c) 2015 - 2018
// The original is under the MIT License, see NOTICE.md.

//! The look of The Settlers III, with the pictures of the user's own copy.
//! Which picture shows what, and the speed of the animations, come from
//! JSettlers (`MapObjectDrawer` and the building files); the numbers of the
//! decorations in map files were found by comparing maps with the pictures.

use crate::{grid, look::*};
use anyhow::{Context, Result, anyhow, bail};
use std::sync::{Mutex, MutexGuard};
use wusel_drawings::small::{self, Small, Ware};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
};
use wusel_drawings::{self as drawings, Art, Manner};
use wusel_formats_s3::{
    contents::{
        self, Action, Building, Direction, Good, Landscape, People, PictureRef, Settler, landscape,
        machines, objects, settlers, settlers::Animation, ui,
    },
    graphics::{self, Graphics},
    map::types::Resource,
    picture::Picture,
    version::Edition,
};

/// Milliseconds per picture of trees, flags and so on.
const FRAME_TIME: u32 = 100;
/// Smoke starts this far above its foot.
const SMOKE_HEIGHT: f32 = 60.0;
/// Arrows fly at the height of the bow, and in an arc.
const SHOT_HEIGHT: f32 = 20.0;
/// Stones leave a catapult above its arm and fly high.
const STONE_HEIGHT: f32 = 45.0;
const STONE_ARC: f32 = 280.0;
/// Marks above a settler's feet.
const SELECTION_HEIGHT: f32 = 20.0;
const HEALTH_HEIGHT: f32 = 38.0;
const PLACES: &str = include_str!("../data/building-places.txt");

/// The stock is six pictures around the goods inside; rows nearer to the viewer.
const STOCK_ROWS: [f32; 6] = [-4.0, -2.0, 2.0, 3.0, 2.0, -2.0];

/// Grown trees in the order of the map files' kinds, and the sequences with
/// their young and falling pictures. Always two kinds share these.
const TREES: [(u16, u16); TREE_KINDS as usize] = [
    (7, 9),
    (8, 9),
    (1, 3),
    (2, 3),
    (4, 6),
    (5, 6),
    (10, 12),
    (11, 12),
    (13, 15),
    (14, 15),
    (16, 18),
    (17, 18),
    (19, 21),
    (20, 21),
];

/// Places of one building, with those the view does not ask for.
#[derive(Default)]
struct Places {
    public: BuildingPlaces,
    metal: Option<(i32, i32)>,
    bowl: Option<(i32, i32)>,
}

pub struct S3Look {
    graphics: Graphics,
    places: HashMap<(People, Building), Places>,
    /// The same of our own buildings.
    own_places: Vec<((Manner, Own), BuildingPlaces)>,
    /// Number of frames of a sequence, 0: does not exist.
    frames: Mutex<HashMap<(u8, u16), u16>>,
    /// The animation of the people and the Romans' one.
    animations: Mutex<HashMap<SettlerKey, [Animation; 2]>>,
}

/// Which edition is in a folder. All its files are read for this, which takes a phone seconds, so
/// it is found out once while the program runs.
fn edition(folder: &Path, graphics: &Graphics) -> Result<Option<Edition>> {
    static KNOWN: Mutex<Vec<(PathBuf, Option<Edition>)>> = Mutex::new(Vec::new());
    if let Some(known) = open(&KNOWN).iter().find(|k| k.0 == folder) {
        return Ok(known.1);
    }
    let edition = graphics.detect_edition()?;
    open(&KNOWN).push((folder.to_owned(), edition));
    Ok(edition)
}

/// Nothing in them can be half done.
fn open<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

type SettlerKey = (People, Settler, Action, Good, Direction);

impl S3Look {
    /// From the folder of an installation.
    pub fn open(installation: &Path) -> Result<Self> {
        let folder = std::fs::read_dir(installation)?
            .flatten()
            .find(|e| e.file_name().eq_ignore_ascii_case("GFX"))
            .with_context(|| format!("no folder GFX in {}", installation.display()))?;
        let graphics = Graphics::open(&folder.path())?;
        let edition = edition(&folder.path(), &graphics)?;
        let graphics = match graphics::pack() {
            Some(pack) => graphics.with_pack(&pack),
            None => graphics,
        };
        Self::new(graphics.with_edition(edition))
    }

    pub fn new(graphics: Graphics) -> Result<Self> {
        Ok(Self {
            graphics,
            places: read_places(PLACES)?,
            own_places: own_places(),
            frames: Mutex::default(),
            animations: Mutex::default(),
        })
    }

    pub fn graphics(&self) -> &Graphics {
        &self.graphics
    }

    fn frames(&self, file: u8, sequence: u16) -> u16 {
        *open(&self.frames).entry((file, sequence)).or_insert_with(|| {
            let count = self.graphics.file(file).and_then(|f| Ok(f.frame_count(sequence as usize)?));
            count.unwrap_or(0).min(u16::MAX as usize) as u16
        })
    }

    /// The frame that belongs to a progress of 0 to 1.
    fn by_progress(&self, file: u8, sequence: u16, progress: f32) -> PictureRef {
        let count = self.frames(file, sequence).max(1);
        let frame = (progress.max(0.0) * count as f32) as u16;
        PictureRef::settler(file, sequence, frame.min(count - 1))
    }

    fn by_time(&self, file: u8, sequence: u16, at: Moment, shift: u32) -> PictureRef {
        let count = self.frames(file, sequence) as u32;
        PictureRef::settler(file, sequence, at.frame(count, FRAME_TIME, shift) as u16)
    }

    /// A settler's picture; the Romans' one if the people has none.
    fn settler_picture(&self, key: SettlerKey, progress: f32) -> PictureRef {
        let (people, kind, action, good, direction) = key;
        let [own, roman] = *open(&self.animations).entry(key).or_insert_with(|| {
            [people, People::Roman].map(|p| settlers::animation(p, kind, action, good, direction))
        });
        let picture = own.at(progress);
        match picture {
            PictureRef::Settler { file, sequence, frame } if frame >= self.frames(file, sequence) => {
                roman.at(progress)
            }
            _ => picture,
        }
    }

    /// Somebody with a good that the files show in nobody's hands. `carried`: our drawing of it,
    /// without what his trunk hides.
    fn with_ware(&self, what: &SettlerInfo, carried: usize, out: &mut Parts) -> bool {
        let done = what.progress.clamp(0.0, 1.0);
        let down = match what.action {
            Action::BendDown => done,
            Action::RaiseUp => 1.0 - done,
            _ => 0.0,
        };
        let row = row(what.direction);
        let empty = SettlerInfo { good: Good::NoMaterial, ..*what };
        // it comes from the back early, and then goes down before him, or behind whoever turns
        // his back to us
        let laid = down > 0.4 || !matches!(what.action, Action::NoAction | Action::Walking | Action::BendDown | Action::RaiseUp);
        let mut piece = Parts::default();
        self.stack(what.good, 1, &mut piece);
        let piece = piece.list.iter().find(|p| !p.shadow).map(|p| p.picture);
        let lay = |out: &mut Parts| {
            if let Some(piece) = piece.filter(|_| down > 0.4) {
                let [x, y] = HANDS[row];
                let left = (1.0 - down) / 0.6;
                out.push(piece).at((x * (0.4 + 0.6 * left)).round(), (y * left).round());
            }
        };
        let behind = matches!(row, 4 | 5);
        if behind {
            lay(out);
        }
        self.settler(&empty, out);
        if !behind {
            lay(out);
        }
        if !laid {
            // he goes down a little with every step, and forward when he bends
            let step = what.action == Action::Walking && matches!((done * 12.0) as u32 % 6, 2..=4);
            let [x, _] = HANDS[row];
            out.push(small_id(carried, row, 0)).at((x * down).round(), (down * 12.0).round() + f32::from(u8::from(step)));
        }
        true
    }

    fn decode(&self, picture: PictureRef, shadow: bool) -> Option<Image> {
        let layers = self.graphics.picture(picture).ok()?;
        if shadow {
            return Some(image(&layers.shadow?, None)).filter(|i| i.width > 0);
        }
        Some(image(&layers.picture, layers.player.as_ref())).filter(|i| i.width > 0)
    }
}

/// Bit in a [`PictureId`] of this look.
const SHADOW: u64 = 1 << 40;
/// And this one: a drawing of our own, `manner << 16 | kind << 8 | picture`.
const OWN: u64 = 1 << 41;
/// And this one: a small thing of our own, `sheet << 16 | row << 8 | frame`.
const SMALL: u64 = 1 << 42;

/// Our own drawing of a building that the game does not have, or not for this people.
fn own(what: &BuildingInfo) -> Option<&'static Art> {
    let kind = what.own.or_else(|| {
        let lacks = contents::building(what.people, what.kind).is_none();
        lacks.then(|| for_others(what.kind)).flatten()
    });
    drawings::art(kind?, manner(what.people))
}

/// Whether there is a picture of the people's own: from the game's files, or drawn by us.
pub fn has_picture(kind: Building, people: People) -> bool {
    contents::building(people, kind).is_some() || own(&BuildingInfo::new(kind, people)).is_some()
}

/// What we have drawn of a building that only some of the four peoples have.
fn for_others(kind: Building) -> Option<Own> {
    Some(match kind {
        Building::CharcoalBurner => Own::Charburner,
        Building::Gemsmine => Own::GemsMine,
        Building::Laboratory => Own::Laboratory,
        Building::PowderMaker => Own::AmmoMaker,
        Building::Sulfurmine => Own::SulfurMine,
        Building::Stonemine => Own::Stonemine,
        _ => return None,
    })
}

/// What we have drawn of a good that a people does not have at home. Ammunition has piles in the
/// files, but nobody who carries it.
fn ware(good: Good) -> Option<Ware> {
    Some(match good {
        Good::Sling => Ware::Sling,
        Good::FireLance => Ware::FireLance,
        Good::Net => Ware::Net,
        Good::Standard => Ware::Standard,
        Good::FirePots => Ware::FirePot,
        Good::Grapes => Ware::Grapes,
        Good::CatapultAmmo | Good::CannonAmmo => Ware::StoneBalls,
        Good::BallistaAmmo => Ware::Bolts,
        _ => return None,
    })
}

fn small_id(sheet: usize, row: usize, frame: usize) -> PictureId {
    PictureId(SMALL | (sheet as u64) << 16 | (row as u64) << 8 | frame as u64)
}

/// From the first frame of one of our own effects to the last.
fn own_effect(what: Small, progress: f32, out: &mut Parts) -> bool {
    let Some((sheet, all)) = small::find(what) else { return false };
    out.push(small_id(sheet, 0, (progress.clamp(0.0, 0.9999) * all.frames() as f32) as usize));
    true
}

fn small_image(number: u64) -> Option<Image> {
    let part = |shift: u32| (number >> shift) as usize & 0xFF;
    let frame = small::get(part(16))?.frame(part(8), part(0));
    let cut = if number & SHADOW != 0 { frame.shadow } else { frame.body };
    let (width, height, rgba) = (cut.pixels.width, cut.pixels.height, cut.pixels.rgba);
    (width > 0).then_some(Image { width, height, origin: cut.origin, rgba, player: None })
}

/// Where the hands are that lay something down, by the rows of our drawings.
const HANDS: [[f32; 2]; 6] = [[7.0, -8.0], [5.0, -5.0], [-5.0, -5.0], [-7.0, -8.0], [-4.0, -11.0], [4.0, -11.0]];

/// The row of a direction in our drawings: clockwise from the east.
fn row(direction: Direction) -> usize {
    match direction {
        Direction::East => 0,
        Direction::SouthEast => 1,
        Direction::SouthWest => 2,
        Direction::West => 3,
        Direction::NorthWest => 4,
        Direction::NorthEast => 5,
    }
}

fn own_id(art: &Art, picture: usize) -> PictureId {
    PictureId(OWN | (art.manner.number() as u64) << 16 | (art.kind.number() as u64) << 8 | picture as u64)
}

fn own_image(number: u64) -> Option<Image> {
    let part = |shift: u32| (number >> shift) as usize & 0xFF;
    let (manner, kind) = (*Manner::ALL.get(part(16))?, *Own::ALL.get(part(8))?);
    let picture = drawings::picture(kind, manner, part(0))?;
    let p = picture.get();
    let (width, height, rgba) = (p.width, p.height, p.rgba.clone());
    Some(Image { width, height, origin: picture.origin, rgba, player: None })
}

fn own_places() -> Vec<((Manner, Own), BuildingPlaces)> {
    let place = |[x, y]: [i16; 2], row| Place { at: [x as f32, y as f32], row };
    let places = drawings::all().iter().filter_map(|a| {
        let flag = Some((FlagKind::Roof, place(a.yard?.flag, 0.6)));
        let smoke = a.smoke.map(|(fire, at)| (fire > 0, place(at, 5.0)));
        Some(((a.manner, a.kind), BuildingPlaces { flag, smoke, soldiers: Vec::new() }))
    });
    places.collect()
}

fn drawn(art: &Art, stage: Stage, out: &mut Parts) {
    let mut pair = |shadow, picture, visible| {
        out.shadow(own_id(art, shadow)).visible(visible);
        out.push(own_id(art, picture)).visible(visible);
    };
    match stage {
        Stage::Construction { frame, walls } => {
            pair(drawings::FRAME_SHADOW, drawings::FRAME, frame);
            if walls > 0.0 {
                pair(drawings::SHADOW, drawings::HOUSE, walls);
            }
        }
        Stage::Finished => pair(drawings::SHADOW, drawings::HOUSE, 1.0),
    }
}

fn id(picture: PictureRef) -> PictureId {
    match picture {
        PictureRef::Settler { file, sequence, frame } => {
            PictureId((file as u64) << 32 | (sequence as u64) << 16 | frame as u64)
        }
        // the view draws nothing else
        _ => PictureId(u64::MAX >> 1),
    }
}

fn from_id(id: PictureId) -> (PictureRef, bool) {
    let n = id.0;
    (PictureRef::settler((n >> 32) as u8, (n >> 16) as u16, n as u16), n & SHADOW != 0)
}

/// Picture with its shadow.
fn both(out: &mut Parts, picture: PictureRef) -> &mut Part {
    shadow(out, picture);
    out.push(id(picture))
}

fn shadow(out: &mut Parts, picture: PictureRef) {
    out.shadow(PictureId(id(picture).0 | SHADOW));
}

/// Puts picture and player layer into one frame. In the files the player's
/// layer lies below the picture; here it is above, so it keeps only the
/// pixels that the picture leaves free.
fn image(picture: &Picture, player: Option<&Picture>) -> Image {
    let all: Vec<&Picture> =
        [Some(picture), player].into_iter().flatten().filter(|p| !p.is_empty()).collect();
    let min = |f: fn(&Picture) -> i32| all.iter().map(|p| f(p)).min().unwrap_or(0);
    let max = |f: fn(&Picture) -> i32| all.iter().map(|p| f(p)).max().unwrap_or(0);
    let (left, top) = (min(|p| p.offset_x), min(|p| p.offset_y));
    let width = (max(|p| p.offset_x + p.width as i32) - left).max(0) as u32;
    let height = (max(|p| p.offset_y + p.height as i32) - top).max(0) as u32;
    let spread = |p: &Picture| {
        let mut rgba = vec![0; width as usize * height as usize * 4];
        let (dx, dy) = ((p.offset_x - left) as usize, (p.offset_y - top) as usize);
        let line = p.width as usize * 4;
        for (y, source) in p.rgba.chunks_exact(line.max(4)).enumerate() {
            let start = ((y + dy) * width as usize + dx) * 4;
            rgba[start..start + line].copy_from_slice(source);
        }
        rgba
    };
    let empty = || vec![0; width as usize * height as usize * 4];
    let mut rgba = if picture.is_empty() { empty() } else { spread(picture) };
    let player = player.filter(|p| !p.is_empty()).map(|p| {
        let mut layer = spread(p);
        for (own, plain) in layer.chunks_exact_mut(4).zip(rgba.chunks_exact_mut(4)) {
            let [r, g, b, share] = [own[0], own[1], own[2], own[3]];
            if plain[3] > 0 || share == 0 {
                own.copy_from_slice(&[0; 4]);
            } else if [r, g, b] == [0; 3] {
                // darker than the player's colour: only that, multiplied
                own.copy_from_slice(&[share, share, share, 255]);
            } else {
                // between another colour and the player's
                plain.copy_from_slice(&[r, g, b, 255]);
                own.copy_from_slice(&[255, 255, 255, share]);
            }
        }
        layer
    });
    Image { width, height, origin: [-left, -top], rgba, player }
}

/// Buildings where somebody works alone have a small flag on the roof, all
/// others one before the door.
fn flag_kind(kind: Building) -> FlagKind {
    if crate::needs_worker(kind) { FlagKind::Roof } else { FlagKind::Door }
}

fn read_places(text: &str) -> Result<HashMap<(People, Building), Places>> {
    let pair = |word: Option<&str>| -> Result<(i32, i32)> {
        let (x, y) = word.and_then(|w| w.split_once(',')).context("two numbers expected")?;
        Ok((x.parse()?, y.parse()?))
    };
    let mut all = HashMap::new();
    for (number, line) in text.lines().enumerate() {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let mut read = || -> Result<()> {
            let mut fields = line.split(';').map(str::trim);
            let (people, kind) =
                fields.next().and_then(|f| f.split_once(' ')).context("name expected")?;
            let people = People::from_name(people).context("unknown people")?;
            let kind = Building::from_name(kind).context("unknown building")?;
            let mut places = Places::default();
            // points of the map from the building's own; its ground is flat
            let point = |(x, y): (i32, i32)| grid::to_land(x as f32, y as f32, 0.0);
            let mut roof = Vec::new();
            for field in fields {
                let mut words = field.split(' ');
                let what = words.next().unwrap_or("");
                let (x, y) = pair(words.next())?;
                let soldier = |roof, right| SoldierPlace { at: [x as f32, -y as f32], roof, right };
                match what {
                    "flag" => {
                        let flag = flag_kind(kind);
                        // on the roof: just before the building
                        let row = if flag == FlagKind::Roof { 0.6 } else { y as f32 };
                        places.public.flag = Some((flag, Place { at: point((x, y)), row }));
                    }
                    "smoke" => {
                        let more = words.next();
                        let fire = more == Some("fire");
                        let (right, down) = if fire { (0, 0) } else { pair(more)? };
                        let at = point((x, y));
                        let at = [at[0] + right as f32, at[1] + down as f32 - SMOKE_HEIGHT];
                        let place = Place { at, row: (y as f32).max(0.7) };
                        places.public.smoke = Some((fire, place));
                    }
                    "metal" => places.metal = Some((x, y)),
                    "bowl" => places.bowl = Some((x, y)),
                    "window" => {
                        let right = words.next() == Some("R");
                        places.public.soldiers.push(soldier(false, right));
                    }
                    "roof" => roof.push(soldier(true, false)),
                    _ => bail!("unknown place {what:?}"),
                }
            }
            places.public.soldiers.extend(roof);
            all.insert((people, kind), places);
            Ok(())
        };
        read().map_err(|e| anyhow!("building places, line {}: {e}", number + 1))?;
    }
    Ok(all)
}

/// Picture for a decoration of map files.
fn decoration(number: u8) -> Option<PictureRef> {
    let (sequence, frame) = match number {
        1..=20 => (29, number - 1),
        21..=28 => (30, number - 21),
        29..=34 => (28, number - 29),
        35..=67 => (objects::DECORATIONS, number - 35),
        // the reefs follow the boundary stones
        111..=114 => (29, number - 111 + 20),
        _ => return None,
    };
    Some(PictureRef::settler(objects::FILE, sequence, frame as u16))
}

impl Look for S3Look {
    fn name(&self) -> &str {
        "The Settlers III"
    }

    fn image(&self, picture: PictureId) -> Option<Image> {
        if picture.0 & OWN != 0 && picture.0 >> 42 == 0 {
            return own_image(picture.0 & 0xFF_FFFF);
        }
        if picture.0 & SMALL != 0 && picture.0 >> 43 == 0 {
            return small_image(picture.0);
        }
        let (picture, shadow) = from_id(picture);
        self.decode(picture, shadow)
    }

    fn building(&self, what: &BuildingInfo, at: Moment, out: &mut Parts) -> bool {
        if let Some(art) = own(what) {
            drawn(art, what.stage, out);
            return true;
        }
        // a building of a people that never had it and that we have not drawn: as others build it
        let pictures = std::iter::once(what.people)
            .chain(People::ALL.iter().copied())
            .find_map(|p| contents::building(p, what.kind));
        let Some(pictures) = pictures else { return false };
        let people = pictures.people;
        let finished = pictures.finished;
        let Some(&main) = finished.first() else { return false };
        match what.stage {
            Stage::Construction { frame, walls } => {
                let skeleton = pictures.skeleton;
                if skeleton.is_empty() {
                    for &p in finished {
                        out.push(id(p)).visible((frame + walls) / 2.0);
                    }
                    return true;
                }
                for &p in skeleton {
                    if frame >= 1.0 {
                        both(out, p);
                    } else {
                        out.push(id(p)).visible(frame);
                    }
                }
                if walls > 0.0 {
                    for &p in finished {
                        out.push(id(p)).visible(walls);
                    }
                }
            }
            Stage::Finished if what.kind == Building::Mill && what.working => {
                let (file, sequence) = contents::mill_sequence(people);
                shadow(out, main);
                out.push(id(self.by_time(file, sequence, at, at.shift())));
            }
            Stage::Finished if what.kind == Building::Stock => {
                for (&p, row) in finished.iter().zip(STOCK_ROWS) {
                    shadow(out, p);
                    out.push(id(p)).row(row);
                }
            }
            Stage::Finished => {
                let part = both(out, main);
                if what.kind == Building::MarketPlace {
                    part.flat();
                }
                // the front of a tower, before the soldiers
                for &p in &finished[1..] {
                    both(out, p).row(0.5);
                }
            }
        }
        if let Some(progress) = what.metal {
            let gold = what.kind == Building::Goldmelt;
            let (file, sequence) = contents::molten_metal_sequence(people, gold);
            if let Some((x, y)) = self.places.get(&(people, what.kind)).and_then(|p| p.metal) {
                // it flows during the first two thirds of the work
                let frame = ((progress.max(0.0) * 36.0) as u16)
                    .min(self.frames(file, sequence).max(1) - 1);
                let [px, py] = grid::to_land(x as f32, y as f32, 0.0);
                let picture = PictureRef::settler(file, sequence, frame);
                out.push(id(picture)).at(px, py).row(y as f32 + 1.0);
            }
        }
        true
    }

    fn places(&self, kind: Building, people: People) -> Option<&BuildingPlaces> {
        Some(&self.places.get(&(people, kind))?.public)
    }

    fn places_of(&self, what: &BuildingInfo) -> Option<&BuildingPlaces> {
        match own(what) {
            Some(art) => self.own_places.iter().find(|(k, _)| *k == (art.manner, art.kind)).map(|(_, p)| p),
            None => self.places(what.kind, what.people),
        }
    }

    fn guard(&self, kind: Settler, people: People, right: bool, out: &mut Parts) -> bool {
        let Some(picture) = ui::garrison(people, kind, right) else { return false };
        out.push(id(picture));
        true
    }

    fn bowl(&self, people: People, fill: f32, out: &mut Parts) -> bool {
        let place = self.places.get(&(people, Building::Temple)).and_then(|p| p.bowl);
        let Some((x, y)) = place else { return false };
        let (file, sequence) = contents::manna_bowl_sequence(people);
        let picture = PictureRef::settler(file, sequence, (fill.clamp(0.0, 1.0) * 8.0) as u16);
        let [px, py] = grid::to_land(x as f32, y as f32, 0.0);
        both(out, picture);
        for part in &mut out.list {
            part.at(px, py).row(y as f32);
        }
        true
    }

    fn flag(&self, kind: FlagKind, _: People, at: Moment, out: &mut Parts) -> bool {
        let sequence = match kind {
            FlagKind::Door => objects::DOOR_FLAG,
            FlagKind::Roof => objects::ROOF_FLAG,
        };
        both(out, self.by_time(objects::FLAG_FILE, sequence, at, 0));
        true
    }

    fn border_post(&self, _: People, out: &mut Parts) -> bool {
        both(out, PictureRef::settler(objects::FLAG_FILE, objects::BORDER_POST, 0));
        true
    }

    fn dock(&self, out: &mut Parts) -> bool {
        both(out, PictureRef::settler(objects::FILE, objects::DOCK, 0));
        true
    }

    fn settler(&self, what: &SettlerInfo, out: &mut Parts) -> bool {
        // whatever a donkey carries is in its baskets
        let has_hands = !what.kind.is_machine() && !matches!(what.kind, Settler::Donkey | Settler::WhiteflaggedDonkey);
        let good = ware(what.good).filter(|_| has_hands);
        if let Some((carried, _)) = good.and_then(|w| small::find(Small::Carried(w))) {
            return self.with_ware(what, carried, out);
        }
        let key = (what.people, what.kind, what.action, what.good, what.direction);
        both(out, self.settler_picture(key, what.progress));
        if matches!(what.action, Action::NoAction | Action::Walking)
            && let Some(wheels) = machines::wheels(what.kind, what.direction, what.progress)
        {
            out.push(id(wheels));
        }
        true
    }

    fn ship(&self, what: &ShipInfo, layer: ShipLayer, out: &mut Parts) -> bool {
        // the tables name the layers of a ship like goods
        let good = match layer {
            ShipLayer::Hull => Good::Iron,
            ShipLayer::Sail => Good::Trunk,
            ShipLayer::Front => Good::Plank,
        };
        let action = if what.sailing { Action::Walking } else { Action::NoAction };
        let key = (what.people, what.kind, action, good, what.direction);
        both(out, self.settler_picture(key, 0.0));
        true
    }

    fn ship_site(&self, what: &ShipInfo, progress: f32, out: &mut Parts) -> bool {
        let key = (what.people, what.kind, Action::NoAction, Good::Tree, what.direction);
        out.push(id(self.settler_picture(key, 0.0))).visible(progress);
        true
    }

    fn stack(&self, good: Good, count: u8, out: &mut Parts) -> bool {
        let count = count.clamp(1, 8);
        if let Some((pile, _)) = ware(good).and_then(|w| small::find(Small::Pile(w))) {
            let picture = small_id(pile, 0, count as usize - 1);
            out.shadow(PictureId(picture.0 | SHADOW));
            out.push(picture);
            return true;
        }
        let Some(picture) = good.stack(count as u16) else { return false };
        both(out, picture);
        true
    }

    /// For the panels of Settlers IV: this game's own show a good only to those who have it.
    fn icon(&self, good: Good, size: u32, _: bool, out: &mut Parts) -> bool {
        let Some((sheet, _)) = ware(good).and_then(|w| small::icon(w, size)) else { return false };
        out.push(small_id(sheet, 0, 0));
        true
    }

    fn nature(&self, what: &NatureInfo, at: Moment, out: &mut Parts) -> bool {
        let thing = |sequence, frame| PictureRef::settler(objects::FILE, sequence, frame);
        let picture = match *what {
            NatureInfo::Tree { kind, phase } => {
                let (grown, change) = TREES[(kind % TREE_KINDS) as usize];
                match phase {
                    TreePhase::Grown => self.by_time(objects::FILE, grown, at, at.shift()),
                    TreePhase::Growing(p) if p < 0.33 => thing(objects::SAPLING, 0),
                    TreePhase::Growing(p) if p < 0.66 => thing(change, objects::TREE_SMALL),
                    TreePhase::Growing(_) => thing(change, objects::TREE_MEDIUM),
                    TreePhase::Dead(p) => thing(change, dead_tree(p)),
                    TreePhase::Burning => {
                        let count = self.frames(objects::FILE, objects::BURNING_TREE) as u32;
                        let frame = at.frame(count, FRAME_TIME / 5, at.shift());
                        thing(objects::BURNING_TREE, frame as u16)
                    }
                }
            }
            NatureInfo::Stone { left } => thing(objects::STONE, 12 - left.min(12) as u16),
            NatureInfo::Crop { crop, phase } => {
                let pictures = match crop {
                    Crop::Corn => objects::CORN,
                    Crop::Rice => objects::RICE,
                    Crop::Wine => objects::WINE,
                };
                let frame = match phase {
                    CropPhase::Growing(p) => {
                        ((p.max(0.0) * pictures.ripe as f32) as u16).min(pictures.ripe)
                    }
                    CropPhase::Ripe => pictures.ripe,
                    CropPhase::Harvested => pictures.harvested,
                };
                thing(pictures.sequence, frame)
            }
            NatureInfo::Hive { fill } => {
                let sequence = match fill {
                    0 => objects::EMPTY_HIVE,
                    1 => *objects::HIVES.start(),
                    _ => *objects::HIVES.end(),
                };
                self.by_time(objects::ANIMAL_FILE, sequence, at, at.shift())
            }
            NatureInfo::Decoration(number) => match decoration(number) {
                Some(picture) => picture,
                None => return false,
            },
            NatureInfo::Waves => {
                let count = self.frames(objects::FILE, objects::WAVES) as u32;
                // every patch comes and goes on its own
                let mixed = (at.x as u32).wrapping_mul(0x9e37_79b1)
                    ^ (at.y as u32).wrapping_mul(0x85eb_ca77);
                let frame = at.frame(count, FRAME_TIME * 2, mixed >> 12) as u16;
                // always seen from above, never before anything
                both(out, thing(objects::WAVES, frame)).flat();
                return true;
            }
            NatureInfo::Fish => {
                // a jump of 15 pictures every 100 seconds, four different ones
                let step = at.time / FRAME_TIME as u64 + at.shift() as u64;
                let (frame, jump) = (step % 1024, step / 1024 % 4);
                if frame >= 15 {
                    return true;
                }
                let frame = (jump * 15 + frame) as u16;
                PictureRef::settler(objects::ANIMAL_FILE, objects::FISH, frame)
            }
            NatureInfo::Pig => {
                let count = self.frames(objects::ANIMAL_FILE, objects::PIG) as u32;
                let frame = at.frame(count, FRAME_TIME * 2, at.shift());
                PictureRef::settler(objects::ANIMAL_FILE, objects::PIG, frame as u16)
            }
            NatureInfo::Donkey => match objects::DONKEY {
                PictureRef::Settler { file, sequence, frame } => {
                    let turned = at.frame(6, FRAME_TIME * 20, at.shift()) as u16;
                    PictureRef::settler(file, sequence, frame + turned)
                }
                other => other,
            },
            NatureInfo::Sign { found, amount } => {
                let sequence = match found {
                    Some(Resource::Coal) => 94,
                    Some(Resource::Gems) => 95,
                    Some(Resource::GoldOre) => 96,
                    Some(Resource::IronOre) => 97,
                    Some(Resource::Sulfur) => 98,
                    Some(Resource::Fish) | None => 99,
                };
                self.by_progress(objects::FILE, sequence, amount)
            }
        };
        both(out, picture);
        true
    }

    fn shot(&self, what: ShotKind, to: Direction, progress: f32, out: &mut Parts) -> bool {
        let picture = match what {
            ShotKind::Arrow => {
                // rising, level, falling
                let frame = (progress.clamp(0.0, 1.0) * 2.0).round() as u16;
                PictureRef::settler(objects::FILE, objects::ARROWS[arrow(to)], frame)
            }
            ShotKind::Of(machine) => match machines::shot(machine, to, progress) {
                Some(picture) => picture,
                None => return false,
            },
        };
        let p = progress.clamp(0.0, 1.0);
        let height = match what {
            ShotKind::Of(Settler::Catapult) => STONE_HEIGHT * (1.0 - p) + STONE_ARC * p * (1.0 - p),
            _ => SHOT_HEIGHT + SHOT_HEIGHT * p * (1.0 - p),
        };
        both(out, picture);
        for part in &mut out.list {
            part.at(0.0, -height);
            part.flat = p >= 1.0;
        }
        true
    }

    fn effect(&self, what: EffectInfo, progress: f32, out: &mut Parts) -> bool {
        let (file, sequence) = match what {
            EffectInfo::Collapse => (objects::FLAG_FILE, objects::COLLAPSE_SMOKE),
            EffectInfo::Smoke { fire: false } => (objects::FLAG_FILE, objects::SMOKE),
            EffectInfo::Smoke { fire: true } => (objects::FLAG_FILE, objects::SMOKE_WITH_FIRE),
            EffectInfo::Ghost => objects::DYING_SETTLER,
            EffectInfo::Spell(sequence) => (objects::FILE, sequence),
            EffectInfo::Dying { .. } => return true,
            EffectInfo::Miracle(miracle) => return own_effect(Small::Effect(miracle), progress, out),
            EffectInfo::Blow => return own_effect(Small::Blow, progress, out),
        };
        both(out, self.by_progress(file, sequence, progress));
        true
    }

    fn mark(&self, what: MarkInfo, out: &mut Parts) -> bool {
        use objects::MARK_FILE;
        match what {
            MarkInfo::SelectedSettler => {
                let picture = PictureRef::settler(MARK_FILE, objects::SELECTED_SETTLER, 0);
                out.push(id(picture)).at(0.0, -SELECTION_HEIGHT);
            }
            MarkInfo::Health(health) => {
                let picture = self.by_progress(MARK_FILE, objects::HEALTH, 1.0 - health);
                out.push(id(picture)).at(0.0, -HEALTH_HEIGHT);
            }
            MarkInfo::Spell { spell, number } => {
                // three in a line, the first line has room for two
                let place = number as f32 + 1.0;
                let (x, y) = (place % 3.0 * 10.0, (place / 3.0).floor() * 10.0);
                let own = spell.own().and_then(|s| small::find(Small::Mark(s)));
                let picture = match (own, objects::EFFECTS.get(spell as usize)) {
                    (Some((sheet, _)), _) => small_id(sheet, 0, 0),
                    (None, Some(&sequence)) => id(PictureRef::settler(objects::FILE, sequence, 0)),
                    (None, None) => return false,
                };
                out.push(picture).at(x, y - SELECTION_HEIGHT);
            }
            MarkInfo::SelectedBuilding => {
                out.push(id(PictureRef::settler(MARK_FILE, objects::SELECTED_BUILDING, 0)));
            }
            MarkInfo::WorkArea(p) => {
                both(out, self.by_progress(objects::FILE, objects::WORK_AREA_MARK, p));
            }
            MarkInfo::Construction(p) => {
                out.push(id(self.by_progress(MARK_FILE, objects::HEALTH, p)));
            }
            MarkInfo::SitePost => {
                both(out, PictureRef::settler(objects::FILE, objects::BUILDING_SITE_POST, 0));
            }
            MarkInfo::SiteSign => {
                both(out, PictureRef::settler(objects::FILE, objects::BUILDING_SITE_SIGN, 0));
            }
            MarkInfo::MoveTarget(p) => {
                out.push(id(self.by_progress(objects::MOVE_TARGET.0, 0, p)));
            }
            MarkInfo::Goto { small } => {
                let (file, sequence) = objects::MOVE_TARGET;
                out.push(id(PictureRef::settler(file, sequence, small as u16)));
            }
        }
        true
    }

    fn ground(&self) -> Option<Ground> {
        let file = self.graphics.file(landscape::FILE).ok()?;
        let count = landscape::ATLAS_CELLS.len();
        let textures = (0..count).map(|i| {
            let picture = file.landscape(i).unwrap_or(Picture {
                width: 0,
                height: 0,
                offset_x: 0,
                offset_y: 0,
                rgba: Vec::new(),
            });
            ground_texture(i, &picture)
        });
        Some(Ground { textures: textures.collect() })
    }

    fn ground_part(&self, what: &GroundTriangle) -> Option<GroundPart> {
        let GroundTriangle { x, y, up, corners } = *what;
        // the tables want the four corners of the point's two triangles
        let at = |px: i32, py: i32| match (px - x, py - y, up) {
            (0, 0, _) => corners[0],
            (0, 1, true) => corners[1],
            (1, 1, true) => corners[2],
            (1, 1, false) => corners[1],
            (1, 0, false) => corners[2],
            _ => Landscape::Grass, // belongs to the other triangle
        };
        let [first, second] = landscape::triangles(x, y, at);
        let triangle = if up { first } else { second };
        let (column, row, _) = landscape::ATLAS_CELLS[triangle.texture as usize];
        let size = landscape::ATLAS_SIZE as f32;
        let at = triangle.uv.map(|(u, v)| {
            [(u * size - column as f32 * 32.0).max(0.0), (v * size - row as f32 * 32.0).max(0.0)]
        });
        Some(GroundPart { texture: triangle.texture, at })
    }
}

fn arrow(to: Direction) -> usize {
    // the table starts in the south west
    match to {
        Direction::SouthWest => 0,
        Direction::West => 1,
        Direction::NorthWest => 2,
        Direction::NorthEast => 3,
        Direction::East => 4,
        Direction::SouthEast => 5,
    }
}

/// Falls within a moment, is cut to pieces, and what is left rots slowly.
fn dead_tree(progress: f32) -> u16 {
    match progress {
        p if p < 0.03 => objects::TREE_FALLING.start + ((p.max(0.0) * 1000.0) as u16).min(3),
        p if p < 0.06 => objects::TREE_CUT.start,
        p if p < 0.09 => objects::TREE_CUT.start + 1,
        p if p < 0.1 => objects::TREE_CUT.start + 2,
        p => objects::TREE_ROTTING.start + (((p - 0.1) / 0.9 * 4.0) as u16).min(3),
    }
}

/// Border pictures show a hexagon; the corners around it have a colour that
/// means "nothing". They are filled from their neighbours, else the colour
/// would shine through where the ground is drawn smaller or smoothed.
fn ground_texture(index: usize, picture: &Picture) -> GroundTexture {
    let Picture { width, height, .. } = *picture;
    let mut rgba = picture.rgba.clone();
    if landscape::ATLAS_CELLS[index].2 == 1 && width > 0 && height > 0 {
        let nothing = |p: &[u8]| p[3] == 0 || (p[0] < 24 && p[1] > 230 && p[2] > 230);
        for pixel in rgba.chunks_exact_mut(4) {
            if nothing(pixel) {
                pixel.copy_from_slice(&[0; 4]);
            }
        }
        crate::pixels::spread_colors(&mut rgba, width as usize, 32);
    }
    for pixel in rgba.chunks_exact_mut(4) {
        pixel[3] = 255;
    }
    GroundTexture { width, height, rgba }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_drawing_is_found_by_its_number() {
        for art in drawings::all() {
            for (n, picture) in art.pictures.iter().enumerate() {
                let image = own_image(own_id(art, n).0 & !OWN);
                let image = image.unwrap_or_else(|| panic!("{:?} {:?} {n}", art.kind, art.manner));
                assert_eq!((image.origin, image.rgba.len()), (picture.origin, picture.get().rgba.len()));
            }
        }
    }

    #[test]
    fn goods_of_another_economy_are_drawn() {
        for &good in Good::GUESTS.iter().chain(&[Good::CannonAmmo, Good::BallistaAmmo, Good::CatapultAmmo]) {
            let ware = ware(good).unwrap_or_else(|| panic!("{good:?}"));
            let (sheet, _) = small::find(Small::Carried(ware)).unwrap_or_else(|| panic!("{good:?}: nobody carries it"));
            for row in 0..6 {
                assert!(small_image(small_id(sheet, row, 0).0).is_some(), "{good:?} {row}");
            }
            assert!(small::icon(ware, 32).is_some(), "{good:?}: no picture for the panels");
            // either the files have the pile or we have
            let ours = small::find(Small::Pile(ware));
            assert_ne!(ours.is_some(), good.stack(1).is_some(), "{good:?}");
            if let Some((sheet, _)) = ours {
                let id = small_id(sheet, 0, 7);
                assert!(small_image(id.0).is_some() && small_image(id.0 | SHADOW).is_some(), "{good:?}");
            }
        }
        assert!(ware(Good::Plank).is_none());
    }

    #[test]
    fn what_a_people_lacks_is_drawn_in_its_manner() {
        use Building as B;
        for &people in People::ALL {
            for kind in [B::CharcoalBurner, B::Gemsmine, B::Laboratory, B::PowderMaker, B::Sulfurmine, B::Stonemine] {
                let ours = own(&BuildingInfo::new(kind, people));
                assert_ne!(ours.is_some(), contents::building(people, kind).is_some(), "{people:?} {kind:?}");
                assert!(ours.is_none_or(|a| a.manner == manner(people) && a.yard.is_some()));
            }
            assert!(own(&BuildingInfo::new(B::Farm, people)).is_none());
        }
    }

    #[test]
    fn places_of_all_buildings() {
        let places = read_places(PLACES).unwrap();
        assert!(places.len() > 140, "{}", places.len());
        let castle = &places[&(People::Roman, Building::Castle)].public;
        assert_eq!(castle.soldiers.len(), 11);
        assert_eq!(castle.soldiers[0], SoldierPlace { at: [-85.0, -41.0], roof: false, right: false });
        assert!(castle.soldiers[5].roof);
        assert_eq!(castle.flag.unwrap().0, FlagKind::Door);
        let melt = &places[&(People::Roman, Building::Ironmelt)];
        assert_eq!(melt.metal, Some((0, 0)));
        assert_eq!(melt.public.flag.unwrap().0, FlagKind::Roof);
        assert!(places[&(People::Asian, Building::Temple)].bowl.is_some());
        for (&(people, kind), p) in &places {
            let windows = p.public.soldiers.iter().take_while(|s| !s.roof).count();
            assert_eq!(windows, crate::from_map::window_count(kind, people), "{people:?} {kind:?}");
        }
        assert!(read_places("ROMAN CASTLE; flag 1").is_err());
        assert!(read_places("ROMAN CAVE; flag 1,2").is_err());
    }

    #[test]
    fn picture_numbers() {
        let picture = PictureRef::settler(13, 64, 7);
        assert_eq!(from_id(id(picture)), (picture, false));
        assert_eq!(from_id(PictureId(id(picture).0 | SHADOW)), (picture, true));
    }

    #[test]
    fn player_layer_fills_the_gaps() {
        let picture = |x, width: u32, rgba: Vec<u8>| Picture {
            width,
            height: 1,
            offset_x: x,
            offset_y: -5,
            rgba,
        };
        let main = picture(-2, 2, vec![9, 9, 9, 255, 0, 0, 0, 0]);
        let player = picture(-2, 3, [[0, 0, 0, 100], [0, 0, 0, 200], [41, 123, 41, 60]].concat());
        let all = image(&main, Some(&player));
        assert_eq!((all.width, all.height, all.origin), (3, 1, [2, 5]));
        assert_eq!(all.rgba[..4], [9, 9, 9, 255]);
        assert_eq!(all.rgba[4..], [0, 0, 0, 0, 41, 123, 41, 255]);
        assert_eq!(all.player.unwrap(), [[0; 4], [200, 200, 200, 255], [255, 255, 255, 60]].concat());
        assert_eq!(image(&picture(0, 0, vec![]), None).width, 0);
    }

    #[test]
    fn trees_die_in_order() {
        let frames: Vec<u16> =
            [0.0, 0.001, 0.02, 0.05, 0.08, 0.095, 0.1, 0.5, 1.0].map(dead_tree).to_vec();
        assert_eq!(frames, [0, 1, 3, 4, 5, 6, 7, 8, 10]);
    }
}
