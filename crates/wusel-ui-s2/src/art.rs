//! Pictures, fonts and texts from the player's own copy of the game.

use crate::{
    gpu::Pictures,
    kinds,
    look::{Look, Part, Pic, PicSize, Shade, Sign, Texts},
    spare,
    words::Language,
};
use std::{collections::HashMap, path::Path};
use wusel_formats_s2::{
    Archive, Error, Image, Palette, Picture, Result,
    bob::{Bob, Direction},
    content::{self, Building, Good, Job, Nation, resource},
    extra, font, resolve,
    terrain::Landscape,
    text,
};

pub struct Art {
    palette: Palette,
    io: Archive,
    resource: Archive,
    map: Archive,
    ship: Archive,
    people: Bob,
    /// Icons and buildings of the nations that were asked for.
    nations: Vec<(Nation, Archive, Archive)>,
    fonts: [font::Font; 3],
    border: HashMap<Part, Image>,
    winter: bool,
}

const FONTS: [&str; 3] = [resource::FONT_SMALL, resource::FONT_MEDIUM, resource::FONT_LARGE];

impl Art {
    /// `root`: the folder with `DATA` and `GFX`. `nations`: whose buildings
    /// can be seen; every one costs some time to load.
    pub fn open(root: &Path, landscape: Landscape, nations: &[Nation]) -> Result<Self> {
        let archive = |name: &str| Archive::open(&resolve(root, name));
        let resource = archive(content::RESOURCE_ARCHIVE)?;
        let font = |name: &str| {
            resource
                .font_like(name)
                .cloned()
                .ok_or_else(|| Error::Invalid(format!("no font {name} in the game's files")))
        };
        let fonts = [font(FONTS[0])?, font(FONTS[1])?, font(FONTS[2])?];
        let winter = landscape.is_winter();
        let nations = nations
            .iter()
            .map(|n| Ok((*n, archive(n.icon_file())?, archive(n.file(winter))?)))
            .collect::<Result<_>>()?;
        let people = archive(content::JOBS_BOB)?.bob().cloned();
        let people = people.ok_or_else(|| Error::Invalid("no settlers in the game's files".into()))?;
        let mut art = Self {
            palette: Palette::open(&resolve(root, content::PALETTE))?,
            io: archive(content::IO_ARCHIVE)?,
            map: archive(landscape.map_file())?,
            ship: archive(content::SHIP_ARCHIVE)?,
            people,
            resource,
            nations,
            fonts,
            border: HashMap::new(),
            winter,
        };
        art.border = art.make_border();
        Ok(art)
    }

    /// The sizes of everything, and the texts in `language`.
    pub fn look(&self, root: &Path, language: Language) -> Look {
        let mut sizes = HashMap::new();
        let extras = [Pic::NoArmor]
            .into_iter()
            .chain(Good::EXTRA.map(|g| Pic::Good(g.into())))
            .chain(Job::EXTRA.map(|j| Pic::Job(j.into())));
        let houses = self.nations.iter().flat_map(|n| {
            let of = |b: kinds::Building| [Pic::Icon(n.0, b), Pic::House(n.0, b), Pic::HouseShadow(n.0, b)];
            kinds::Building::EXTRA.into_iter().flat_map(of)
        });
        for pic in extras.chain(houses) {
            if let Some(i) = self.addon(pic) {
                let (w, h) = (i.width as i32, i.height as i32);
                sizes.insert(pic, PicSize { w, h, ox: i.origin_x as i32, oy: i.origin_y as i32 });
            }
        }
        let mut add = |pic: Pic, p: &Picture| {
            let (w, h) = (p.width as i32, p.height as i32);
            sizes.insert(pic, PicSize { w, h, ox: p.origin_x as i32, oy: p.origin_y as i32 });
        };
        fn all(a: &Archive) -> impl Iterator<Item = (usize, &Picture)> {
            (0..a.len()).filter_map(|i| Some((i, a.picture(i)?)))
        }
        all(&self.io).for_each(|(i, p)| add(Pic::Io(i as u16), p));
        all(&self.map).for_each(|(i, p)| add(Pic::Map(i as u16), p));
        all(&self.ship).for_each(|(i, p)| add(Pic::Ship(i as u16), p));
        for (n, icons, houses) in &self.nations {
            for job in Job::ALL {
                if let Some(p) = self.person(*n, job) {
                    let job = job.into();
                    add(Pic::Person { nation: *n, job, colored: false }, &p);
                    add(Pic::Person { nation: *n, job, colored: true }, &p);
                }
            }
            for b in Building::ALL {
                if let Some(p) = icons.picture(b as usize) {
                    add(Pic::Icon(*n, b.into()), p);
                }
                let s = b.sprite();
                if let Some(p) = houses.picture(s.picture) {
                    add(Pic::House(*n, b.into()), p);
                }
                if let Some(p) = s.shadow.and_then(|s| houses.picture(s)) {
                    add(Pic::HouseShadow(*n, b.into()), p);
                }
            }
        }
        for part in Part::ALL {
            if let Some(p) = name_of(part).and_then(|n| self.resource.picture_named(n)) {
                add(Pic::Part(part), p);
            }
        }
        for (part, i) in &self.border {
            let (w, h) = (i.width as i32, i.height as i32);
            sizes.insert(Pic::Part(*part), PicSize { w, h, ox: 0, oy: 0 });
        }
        let mut widths = [[0; 256]; 3];
        for (font, widths) in self.fonts.iter().zip(&mut widths) {
            for (glyph, width) in font.glyphs.iter().zip(widths) {
                let most = font.width as u16 + 2;
                *width = glyph.as_ref().map_or(0, |g| g.width.min(most) as u8);
            }
        }
        let heights = std::array::from_fn(|i| self.fonts[i].height as i32);
        Look { sizes, widths, heights, texts: texts(root, language), language, first: None }
    }

    fn person(&self, nation: Nation, job: Job) -> Option<Picture> {
        let (set, fat) = job.bob_set(nation);
        self.people.figure(set, fat, Direction::SouthWest, 0)
    }

    /// The pictures of what the addons bring: own ones, or the original's with a sign.
    fn addon(&self, pic: Pic) -> Option<Image> {
        let of = |p: &Picture| p.rgba(&self.palette);
        let own = |n: usize| Some(of(extra::archive().picture(n)?));
        let good = |good: Good, place| match extra::good(good, place) {
            Some(extra::Thing::Own(n)) => own(n),
            Some(extra::Thing::Like(like, tint)) => {
                let mut image = of(self.map.picture(like.icon())?);
                for p in image.rgba.chunks_exact_mut(4) {
                    for (c, tint) in p.iter_mut().zip(tint) {
                        *c = (*c as u16 * tint as u16 / 255) as u8;
                    }
                }
                Some(image)
            }
            None => Some(of(self.map.picture(good.icon())?)),
        };
        // The good that tells it from what it looks like, small in the lower right corner.
        let signed = |mut image: Image, sign: Good| {
            let sign = smaller(&good(sign, extra::Place::Icon)?);
            let right = |all: u32, part: u32| all.saturating_sub(part);
            let at = (right(image.width, sign.width), right(image.height, sign.height));
            put(&mut image, &sign, at);
            Some(image)
        };
        match pic {
            Pic::Good(g) => good(g.own()?, extra::Place::Icon),
            Pic::NoArmor => own(extra::NO_ARMOR),
            Pic::Job(j) => {
                let (like, sign) = extra::job(j.own()?)?;
                signed(of(self.map.picture(like.icon())?), sign)
            }
            Pic::Icon(n, b) => match extra::building(b.own()?, n)? {
                extra::House::Own(house) => own(house.icon),
                extra::House::Like(like, sign) => signed(self.picture(Pic::Icon(n, like.into()), false)?, sign),
            },
            Pic::House(n, b) | Pic::HouseShadow(n, b) => {
                let nation = self.nations.iter().find(|x| x.0 == n)?;
                let shadow = matches!(pic, Pic::HouseShadow(..));
                match extra::building(b.own()?, n)? {
                    extra::House::Own(house) => {
                        let sprite = house.sprite(self.winter);
                        own(if shadow { sprite.shadow? } else { sprite.picture })
                    }
                    extra::House::Like(like, _) => {
                        let sprite = like.sprite();
                        Some(of(nation.2.picture(if shadow { sprite.shadow? } else { sprite.picture })?))
                    }
                }
            }
            _ => None,
        }
    }

    fn picture(&self, pic: Pic, bright: bool) -> Option<Image> {
        let nation = |n: Nation| self.nations.iter().find(|x| x.0 == n);
        let of = |p: &Picture| p.rgba(&self.palette);
        let mut image = match pic {
            Pic::First(_) | Pic::Hollow => return None,
            Pic::Symbol(symbol, side) => crate::fingers::image(symbol, side),
            Pic::Good(_) | Pic::Job(_) | Pic::NoArmor => self.addon(pic)?,
            Pic::Icon(_, b) | Pic::House(_, b) | Pic::HouseShadow(_, b) if kinds::Building::EXTRA.contains(&b) => {
                self.addon(pic)?
            }
            Pic::White => Image { width: 1, height: 1, origin_x: 0, origin_y: 0, rgba: vec![255; 4] },
            Pic::Io(n) => of(self.io.picture(n as usize)?),
            Pic::Map(n) => of(self.map.picture(n as usize)?),
            Pic::Ship(n) => of(self.ship.picture(n as usize)?),
            Pic::Person { nation, job, colored: false } => of(&self.person(nation, job.own()?)?),
            Pic::Person { nation, job, colored: true } => self.person(nation, job.own()?)?.rgba_player_layer()?,
            Pic::Icon(n, b) => of(nation(n)?.1.picture(b.own()? as usize)?),
            Pic::House(n, b) => of(nation(n)?.2.picture(b.own()?.sprite().picture)?),
            Pic::HouseShadow(n, b) => of(nation(n)?.2.picture(b.own()?.sprite().shadow?)?),
            Pic::Part(p) => match self.border.get(&p) {
                Some(i) => i.clone(),
                None => of(self.resource.picture_named(name_of(p)?)?),
            },
            Pic::Letter { font, sign, shade } => {
                let (face, own) = (shade != Shade::Edge, &self.fonts[font as usize]);
                let mut image = match sign {
                    Sign::Spare(c) => spare::image(font, c, own.height as i32, face)?,
                    Sign::Own(code) => letter(own.glyphs.get(code as usize)?.as_ref()?, &self.palette, face),
                };
                shade.paint(&mut image);
                image
            }
        };
        if bright {
            for p in image.rgba.chunks_exact_mut(4) {
                p[..3].iter_mut().for_each(|c| *c = c.saturating_mul(2));
            }
        }
        Some(image)
    }

    /// The pieces for the border of the screen. The History Edition has them
    /// ready; the Gold Edition has whole borders for four screen sizes, from
    /// which they are cut, and statues that stand on them.
    fn make_border(&self) -> HashMap<Part, Image> {
        let find = |name| self.resource.picture_named(name);
        let of = |p: &Picture| p.rgba(&self.palette);
        let ready = [
            (Part::ScreenTopLeft, "dskov_tl"),
            (Part::ScreenTopRight, "dskov_tr"),
            (Part::ScreenBottomLeft, "dskov_bl"),
            (Part::ScreenBottomRight, "dskov_br"),
            (Part::ScreenTop, "dskov__h"),
            (Part::ScreenSide, "dskov__v"),
        ];
        let mut out: HashMap<Part, Image> =
            ready.into_iter().filter_map(|(part, name)| Some((part, of(find(name)?)))).collect();
        if out.len() == ready.len() {
            return out;
        }
        out.clear();
        let Some(whole) = find("msk_6_1").filter(|p| (p.width, p.height) == (640, 480)) else {
            return out;
        };
        out.insert(Part::ScreenTop, of(&whole.crop(60, 0, 480, 12)));
        out.insert(Part::ScreenSide, of(&whole.crop(0, 100, 12, 260)));
        for (part, name, right, low) in [
            (Part::ScreenTopLeft, "dskbobol", false, false),
            (Part::ScreenTopRight, "dskbobor", true, false),
            (Part::ScreenBottomLeft, "dskbobul", false, true),
            (Part::ScreenBottomRight, "dskbobur", true, true),
        ] {
            let Some(statue) = find(name) else { continue };
            let (w, h) = (statue.width + 12, statue.height + 12);
            let (x, y) = (if right { 640 - w } else { 0 }, if low { 480 - h } else { 0 });
            let mut corner = of(&whole.crop(x, y, w, h));
            let at = (if right { 0 } else { 12 }, if low { 0 } else { 12 });
            put(&mut corner, &of(statue), at);
            out.insert(part, corner);
        }
        out
    }
}

impl Pictures for Art {
    fn image(&self, pic: Pic, bright: bool) -> Option<Image> {
        self.picture(pic, bright)
    }
}

/// Two thirds of the size, without an empty edge.
fn smaller(image: &Image) -> Image {
    let (w, h) = (image.width.max(1), image.height.max(1));
    let alpha = |x: u32, y: u32| image.rgba[((y * w + x) * 4 + 3) as usize] != 0;
    let (mut left, mut top, mut right, mut bottom) = (w, h, 0, 0);
    for (x, y) in (0..h).flat_map(|y| (0..w).map(move |x| (x, y))).filter(|&(x, y)| alpha(x, y)) {
        (left, top, right, bottom) = (left.min(x), top.min(y), right.max(x + 1), bottom.max(y + 1));
    }
    let (width, height) = ((right.saturating_sub(left) * 2).div_ceil(3), (bottom.saturating_sub(top) * 2).div_ceil(3));
    let mut rgba = Vec::with_capacity((width * height * 4) as usize);
    for (x, y) in (0..height).flat_map(|y| (0..width).map(move |x| (x, y))) {
        let at = (((top + y * 3 / 2) * w + left + x * 3 / 2) * 4) as usize;
        rgba.extend_from_slice(&image.rgba[at..at + 4]);
    }
    Image { width, height, origin_x: 0, origin_y: 0, rgba }
}

/// Paints `top` over a picture that is large enough.
fn put(on: &mut Image, top: &Image, at: (u32, u32)) {
    for y in 0..top.height.min(on.height.saturating_sub(at.1)) {
        for x in 0..top.width.min(on.width.saturating_sub(at.0)) {
            let from = ((y * top.width + x) * 4) as usize;
            let to = (((y + at.1) * on.width + x + at.0) * 4) as usize;
            if top.rgba[from + 3] != 0 {
                on.rgba[to..to + 4].copy_from_slice(&top.rgba[from..from + 4]);
            }
        }
    }
}

/// The letters use the player's colours for their face and black for their
/// outline.
fn letter(glyph: &Picture, palette: &Palette, face: bool) -> Image {
    let layer = glyph.rgba_player_layer();
    if face {
        return layer.unwrap_or_else(|| glyph.rgba(palette));
    }
    let mut image = glyph.rgba(palette);
    if let Some(layer) = layer {
        for (p, l) in image.rgba.chunks_exact_mut(4).zip(layer.rgba.chunks_exact(4)) {
            if l[3] != 0 {
                p.copy_from_slice(&[0; 4]);
            }
        }
    }
    image
}

fn name_of(part: Part) -> Option<&'static str> {
    Some(match part {
        Part::Background => resource::WINDOW_BACKGROUND,
        Part::Title => resource::TITLE,
        Part::TitleActive => resource::TITLE_ACTIVE,
        Part::TitleHeld => resource::TITLE_SELECTED,
        Part::CornerLeft => resource::CORNER_LEFT,
        Part::CornerRight => resource::CORNER_RIGHT,
        Part::Left => resource::FRAME_LEFT,
        Part::Right => resource::FRAME_RIGHT,
        Part::Bottom => resource::FRAME_BOTTOM,
        Part::Knob => "dmmyicup",
        Part::Close => "closicup",
        Part::CloseOver => "closicsl",
        Part::CloseDown => "closicdn",
        Part::Fold => "iconicup",
        Part::FoldOver => "iconicsl",
        Part::FoldDown => "iconicdn",
        Part::Pin => "zoomicup",
        Part::PinOver => "zoomicsl",
        Part::PinDown => "zoomicdn",
        Part::Bar => "dskbobic",
        Part::Hand => resource::CURSOR,
        Part::HandDown => resource::CURSOR_PRESSED,
        Part::HandScroll => resource::CURSOR_SCROLL,
        Part::HandWait => "handw",
        Part::HandRoad => "handk",
        Part::ScreenTopLeft
        | Part::ScreenTopRight
        | Part::ScreenBottomLeft
        | Part::ScreenBottomRight
        | Part::ScreenTop
        | Part::ScreenSide => return None,
    })
}

/// "ReadMe" of the player's edition, in the language if there is one.
fn read_me(root: &Path, language: Language) -> String {
    let name = match language {
        Language::German => "german",
        Language::French => "french",
        _ => "english",
    };
    [&format!("Gold_Edition_README_{name}.TXT"), "README.TXT", "LIESMICH.TXT"]
        .into_iter()
        .find_map(|name| std::fs::read(resolve(root, name)).ok())
        .map(|bytes| text::decode(&bytes).replace('\r', "").replace('\t', "  "))
        .unwrap_or_default()
}

/// What these texts lack comes from another copy of the game, if that has it.
pub fn fill(texts: &mut Texts, other: &Path) {
    let whole = !texts.game.is_empty() && !texts.names.is_empty() && !texts.help.is_empty();
    if whole {
        return;
    }
    let more = self::texts(other, texts.language);
    if texts.game.is_empty() {
        texts.game = more.game;
    }
    if texts.names.is_empty() {
        texts.names = more.names;
    }
    if texts.keys.is_empty() {
        texts.keys = more.keys;
    }
    if texts.read_me.is_empty() {
        texts.read_me = more.read_me;
    }
    if texts.help.is_empty() {
        texts.help = more.help;
    }
}

/// The editions keep their texts in different folders. What is not found
/// stays empty: the interface can be used without, by its pictures.
/// The game's texts, as far as the folder has them.
pub fn texts(root: &Path, language: Language) -> Texts {
    texts_of(root, language.folder(), language)
}

/// The texts of an edition that has none of our languages, in its own: the last that is asked for, as another copy of the
/// game may have the player's.
pub fn own_texts(root: &Path, language: Language) -> Option<Texts> {
    Some(texts_of(root, &text::own_language(root)?, language))
}

fn texts_of(root: &Path, code: &str, language: Language) -> Texts {
    let find = |name: &str| {
        let places = [
            format!("LOCA/{code}/{name}.ENG"),
            format!("LOCA/{code}/{name}.{code}"),
            format!("DATA/TXT/{name}.{code}"),
            format!("DATA/TXT2/{name}.{code}"),
            format!("DATA/TXT3/{name}.{code}"),
        ];
        let mut all = places.iter().find_map(|p| text::open(&resolve(root, p)).ok())?;
        // The game's sign for a new line.
        all.iter_mut().flatten().for_each(|t| *t = t.replace('@', "\n"));
        Some(all)
    };
    let one = |name: &str| find(name)?.into_iter().next().flatten();
    Texts {
        game: find("ONGAME").unwrap_or_default(),
        names: find("NAMES").unwrap_or_default(),
        keys: one("KEYS").unwrap_or_default(),
        read_me: read_me(root, language),
        help: (0..32)
            .chain(1000..1011)
            .filter_map(|n| Some((n, one(&format!("HELP{n:04}"))?)))
            .collect(),
        language,
        others: Default::default(),
    }
}
