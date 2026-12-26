// SPDX-License-Identifier: GPL-3.0-or-later

//! The games' own map files: reading them into a document, writing them, and
//! saying beforehand what would be lost.

mod s2;
mod s3;
mod s4;
mod text;
mod widelands;

pub use s2::areas as s2_areas;
pub use s4::chunks as s4_chunks;
pub(crate) use widelands::FLAGS as WIDELANDS_FLAGS;
pub use widelands::for_playing as for_widelands;

use crate::doc::{Document, Game, Layer, Resource, ThingKind};
use crate::{Error, Result, file, names, s1};
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    /// The editor's own files.
    Own,
    /// Settlers IV `.map` and `.edm`.
    S4,
    /// Settlers III `.map` and `.edm`.
    S3,
    /// Settlers II `.swd` and `.wld`.
    S2,
    /// Widelands `.wmf`.
    Widelands,
}

impl Format {
    /// What a file is, by its first bytes.
    pub fn of(data: &[u8]) -> Option<Format> {
        let version = data.get(4..8).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]));
        if data.starts_with(file::MAGIC) {
            Some(Format::Own)
        } else if data.starts_with(b"WORLD_V1.0") {
            Some(Format::S2)
        } else if data.starts_with(b"PK\x03\x04") {
            Some(Format::Widelands)
        } else {
            match version? {
                10 | 11 => Some(Format::S3),
                12..=100 => Some(Format::S4),
                _ => None,
            }
        }
    }

    /// The format of a game's own maps. Settlers I has none: its worlds are
    /// numbers, and maps of one's own stay in the editor's files.
    pub fn for_game(game: Game) -> Option<Format> {
        match game {
            Game::S2 => Some(Format::S2),
            Game::S3 => Some(Format::S3),
            Game::S4 => Some(Format::S4),
            Game::Widelands => Some(Format::Widelands),
            Game::S1 => None,
        }
    }

    /// Usual extension of new files.
    pub fn extension(self) -> &'static str {
        match self {
            Format::Own => file::EXTENSION,
            Format::S4 | Format::S3 => "map",
            Format::S2 => "swd",
            Format::Widelands => "wmf",
        }
    }

    fn game(self) -> Option<Game> {
        match self {
            Format::Own => None,
            Format::S4 => Some(Game::S4),
            Format::S3 => Some(Game::S3),
            Format::S2 => Some(Game::S2),
            Format::Widelands => Some(Game::Widelands),
        }
    }
}

/// Reads a map of any kind.
pub fn read(data: Vec<u8>) -> Result<Document> {
    let doc = match Format::of(&data) {
        Some(Format::Own) => file::read(&data),
        Some(Format::S4) => s4::read(data),
        Some(Format::S3) => s3::read(data),
        Some(Format::S2) => s2::read(&data),
        Some(Format::Widelands) => widelands::read(data),
        None => Err(Error::Invalid("this is no map file".into())),
    }?;
    doc.validate()?;
    Ok(doc)
}

/// A map of Settlers II that has been read already.
pub fn of_s2(map: &wusel_formats_s2::Map) -> Result<Document> {
    let doc = s2::document(map)?;
    doc.validate()?;
    Ok(doc)
}

/// A numbered world of Settlers I, as a map that can be changed.
pub fn of_s1(map: &wusel_formats_s1::map::Map) -> Result<Document> {
    s1::document(map)
}

/// Opens a map file of any kind. Maps of Widelands can be folders, and a
/// numbered world of Settlers I has a name instead of a file.
pub fn open(path: &Path) -> Result<Document> {
    if let Some(world) = wusel_formats_s1::map::World::from_path(path) {
        return s1::numbered(&world);
    }
    if path.is_dir() {
        let doc = widelands::read_folder(path)?;
        doc.validate()?;
        return Ok(doc);
    }
    read(file::read_limited(path)?)
}

/// Writes the map in a format. Ask [`losses`] before.
pub fn write(doc: &Document, format: Format) -> Result<Vec<u8>> {
    encode(doc, format, true)
}

/// The map as the file of its own game, for playing it at once: written as
/// fast as possible, for this engine only.
pub fn for_playing(doc: &Document) -> Result<Vec<u8>> {
    encode(doc, Format::for_game(doc.ground()).unwrap_or(Format::Own), false)
}

fn encode(doc: &Document, format: Format, packed: bool) -> Result<Vec<u8>> {
    match format {
        Format::Own => return Ok(file::write(doc)),
        _ if format.game() == Some(doc.ground()) => {}
        _ => return Err(Error::Invalid("the map has the ground of another game".into())),
    }
    // this engine plays any size
    let matters = |l: &Loss| l.fatal && (packed || !matches!(l.what, Lost::Size(..)));
    if let Some(l) = losses(doc, format).into_iter().find(matters) {
        return Err(Error::Invalid(l.to_string()));
    }
    Ok(match format {
        Format::S4 if packed => s4::write(doc),
        Format::S4 => s4::write_unpacked(doc),
        Format::S3 => s3::write(doc, !packed),
        Format::Widelands => widelands::write(doc)?,
        Format::S2 | Format::Own => s2::write(doc, !packed),
    })
}

/// Something a format cannot hold.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Loss {
    pub what: Lost,
    /// How many of them.
    pub count: usize,
    /// Where the first few are.
    pub places: Vec<(u16, u16)>,
    /// The map cannot be written at all.
    pub fatal: bool,
}

/// For texts in the player's language; [`Loss`] prints it in English.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Lost {
    /// The map has the ground of another game.
    Ground(Game),
    /// The format does not know this size.
    Size(u16, u16),
    /// Natural objects of another game.
    Objects(Game),
    /// Buildings, settlers, goods and so on of another game, or of a kind the
    /// format has no place for.
    Things(Game, ThingKind),
    Resource(Resource),
    /// Players beyond this number.
    Players(usize),
    /// Players bound to a tribe the format does not have.
    Tribes,
    PlayerNames,
    /// Choices of teams.
    Setups,
    Title,
    Author,
    /// Kind of the game and start goods.
    Settings,
    /// Texts in a language the format has no place for.
    Texts,
    /// Characters the game's code page does not have.
    Letters,
    /// The end of a title, name or text that is too long.
    Length,
    Script,
    /// Places with names.
    Places,
    /// Values of a layer the format does not have.
    Layer(Layer),
    /// Heights above the largest.
    Heights(u16),
}

impl std::fmt::Display for Loss {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        let n = self.count;
        match &self.what {
            Lost::Ground(g) => write!(f, "the ground belongs to the game \"{}\"", g.prefix()),
            Lost::Size(w, h) => write!(f, "maps of {w}×{h} points are not possible"),
            Lost::Objects(g) => write!(f, "{n} natural objects of the game \"{}\"", g.prefix()),
            Lost::Things(g, kind) => {
                let kind = format!("{kind:?}").to_lowercase();
                write!(f, "{n} things of the game \"{}\" ({kind})", g.prefix())
            }
            Lost::Resource(r) => write!(f, "{n} points with {}", format!("{r:?}").to_lowercase()),
            Lost::Players(most) => write!(f, "{n} players beyond the {most} possible"),
            Lost::Tribes => write!(f, "the fixed tribe of {n} players"),
            Lost::PlayerNames => write!(f, "the names of {n} players"),
            Lost::Setups => write!(f, "{n} choices of teams"),
            Lost::Title => write!(f, "the title"),
            Lost::Author => write!(f, "the author"),
            Lost::Settings => write!(f, "the kind of game and the start goods"),
            Lost::Texts => write!(f, "{n} texts in other languages"),
            Lost::Letters => write!(f, "{n} letters the game cannot show"),
            Lost::Length => write!(f, "the end of {n} texts that are too long"),
            Lost::Script => write!(f, "the script"),
            Lost::Places => write!(f, "{n} named places"),
            Lost::Layer(l) => write!(f, "{n} values of the layer {l:?}"),
            Lost::Heights(most) => write!(f, "{n} heights above {most}"),
        }
    }
}

/// Collects losses of the same kind.
#[derive(Default)]
struct Losses(Vec<Loss>);

impl Losses {
    fn add(&mut self, what: Lost, place: Option<(u16, u16)>) {
        self.many(what, 1);
        if let Some(l) = self.0.last_mut().filter(|l| l.places.len() < 10) {
            l.places.extend(place);
        }
    }

    /// The entry comes last in the list, for `add`.
    fn many(&mut self, what: Lost, count: usize) {
        if count == 0 {
            return;
        }
        match self.0.iter().position(|l| l.what == what) {
            Some(i) => {
                self.0[i].count += count;
                let last = self.0.len() - 1;
                self.0.swap(i, last);
            }
            None => self.0.push(Loss { what, count, places: Vec::new(), fatal: false }),
        }
    }

    fn fatal(&mut self, what: Lost) {
        self.0.push(Loss { what, count: 1, places: Vec::new(), fatal: true });
    }
}

/// What a map written in this format would lack. Empty = nothing.
pub fn losses(doc: &Document, format: Format) -> Vec<Loss> {
    let Some(game) = format.game() else { return Vec::new() };
    let mut out = Losses::default();
    if doc.ground() != game {
        out.fatal(Lost::Ground(doc.ground()));
        return out.0;
    }
    let grid = doc.grid();
    // natural objects
    let known: Vec<Option<Game>> = std::iter::once(None)
        .chain(doc.names().iter().map(|(_, n)| {
            let fits = match format {
                // (its maps have names instead of numbers)
                Format::Widelands => Game::of(n) == Some(game),
                Format::S4 => names::object_number(game, n).is_some_and(|id| id <= 255),
                _ => names::object_number(game, n).is_some(),
            };
            if fits { None } else { Some(Game::of(n).unwrap_or(game)) }
        }))
        .collect();
    for (i, &v) in doc.layer(Layer::Object).iter().enumerate() {
        if let Some(Some(other)) = known.get(v as usize) {
            out.add(Lost::Objects(*other), Some(grid.xy(i)));
        }
    }
    // things
    for t in doc.things() {
        let name = doc.names().get(t.name);
        let place = match format {
            Format::S4 => t.kind != ThingKind::Animal,
            Format::S2 => t.kind == ThingKind::Animal,
            // (nobody has neither settlers nor buildings)
            Format::S3 => t.kind == ThingKind::Goods || matches!(t.kind, ThingKind::Building | ThingKind::Settler) && t.owner > 0,
            // (things of a player are read as goods)
            Format::Widelands => matches!(t.kind, ThingKind::Animal | ThingKind::Goods),
            Format::Own => true,
        };
        let is_known = match format {
            Format::Widelands => Game::of(name) == Some(game),
            _ => names::thing_number(game, t.kind, name).is_some_and(|n| n <= 255),
        };
        if !place || !is_known {
            out.add(Lost::Things(Game::of(name).unwrap_or(game), t.kind), Some((t.x, t.y)));
        }
        // who is inside
        for (name, count) in &t.garrison {
            let name = doc.names().get(*name);
            let kept = match format {
                Format::S4 => s4::is_soldier(name),
                Format::S3 => s3::rank(name).is_some() && *count <= 15,
                _ => true,
            };
            if !kept {
                out.add(Lost::Things(Game::of(name).unwrap_or(game), ThingKind::Settler), Some((t.x, t.y)));
            }
        }
    }
    // what lies in the ground
    let (missing, unused): (&[Resource], &[Layer]) = match format {
        Format::S4 => {
            (&[Resource::Gems, Resource::Water], &[Layer::Animal, Layer::Harbour, Layer::Road, Layer::Ground2])
        }
        Format::S3 => {
            let unused = &[Layer::Animal, Layer::Harbour, Layer::Road, Layer::Ground2, Layer::Dark];
            (&[Resource::Stone, Resource::Water], unused)
        }
        Format::S2 => (&[Resource::Sulfur, Resource::Gems], &[Layer::Owner, Layer::Dark, Layer::Blocked]),
        Format::Widelands => (&[Resource::Sulfur, Resource::Gems], &[Layer::Dark, Layer::Blocked, Layer::Road]),
        Format::Own => (&[], &[]),
    };
    for (i, &v) in doc.layer(Layer::Resource).iter().enumerate() {
        if let Some((r, _)) = Resource::read(v).filter(|r| missing.contains(&r.0)) {
            out.add(Lost::Resource(r), Some(grid.xy(i)));
        }
    }
    for &l in unused {
        out.many(Lost::Layer(l), doc.layer(l).iter().filter(|&&v| v != 0).count());
    }
    out.many(Lost::Heights(255), doc.layer(Layer::Height).iter().filter(|&&h| h > 255).count());

    let info = doc.info();
    // (the files of a game know its own tribes only)
    let strange = |n: u32| match format {
        Format::S3 => n > 3,
        Format::S4 => names::S4_OWN_TRIBES.contains(&n),
        _ => false,
    };
    let tribe = |t: &str| {
        let known = match format {
            Format::S2 => false,
            Format::Widelands => Game::of(t) == Some(game),
            _ => names::tribe_number(game, t).is_some_and(|n| !strange(n)),
        };
        !t.is_empty() && !known
    };
    out.many(Lost::Tribes, info.players.iter().filter(|p| tribe(&p.tribe)).count());
    out.many(Lost::Places, info.places.len());
    match format {
        Format::S4 => s4::losses(doc, &mut out),
        Format::S3 => s3::losses(doc, &mut out),
        Format::S2 => s2::losses(doc, &mut out),
        Format::Widelands => widelands::losses(doc, &mut out),
        Format::Own => {}
    }
    out.0
}
