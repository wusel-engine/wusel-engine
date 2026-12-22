//! The settlers: one body, and for each people its hat, hair, beard and what
//! it wears. All of it was drawn for this skin.
//!
//! The drawings stand on a sheet 240 wide and 300 high: the head around
//! (120, 114), the hem of the tunic at 250, the soles at 290.

use crate::raster::{Canvas, Ink, Path, Turn, ellipse, path};

pub const INK: u32 = 0x1b1236;
const GOLD: Ink = Ink::Is(0xffc93c);
const GOLD2: Ink = Ink::Is(0xd98e0b);
const STEEL: Ink = Ink::Is(0xc9d2e0);
const STEEL2: Ink = Ink::Is(0x8e9bb4);
const BRONZE: Ink = Ink::Is(0xe08a35);
const BRONZE2: Ink = Ink::Is(0xa85414);
const BONE: Ink = Ink::Is(0xfff1d0);
const LEATHER: Ink = Ink::Is(0x8a4b22);
const WOOD: Ink = Ink::Is(0xc98a4b);
const GRASS: Ink = Ink::Is(0x2fa04a);
const JADE: Ink = Ink::Is(0x19b28c);
const NILE: Ink = Ink::Is(0x2453c8);
const SEA: Ink = Ink::Is(0x22c7db);
const RED: Ink = Ink::Is(0xe0322b);
const GLOW: Ink = Ink::Is(0xd6ff5c);
const POISON: Ink = Ink::Is(0x8cf03c);
const WHITE: Ink = Ink::Is(0xffffff);
const LINE: Ink = Ink::Is(INK);
/// The player's colour in the light and in the shade.
const OWN: Ink = Ink::Own(1.0);
const OWN2: Ink = Ink::Own(0.68);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Folk {
    Settler,
    Roman,
    Viking,
    Maya,
    Trojan,
    Egypt,
    Asia,
    Amazon,
    Dark,
    Nubian,
    Japan,
    Barbar,
    Empire,
    Atlant,
    Frisian,
    /// Amazons with leaves in their hair.
    Forest,
    Explorer,
    Builder,
}

pub const FOLKS: [(Folk, &str); 18] = [
    (Folk::Settler, "settler"),
    (Folk::Roman, "roman"),
    (Folk::Viking, "viking"),
    (Folk::Maya, "maya"),
    (Folk::Trojan, "trojan"),
    (Folk::Egypt, "egypt"),
    (Folk::Asia, "asia"),
    (Folk::Amazon, "amazon"),
    (Folk::Dark, "dark"),
    (Folk::Nubian, "nubian"),
    (Folk::Japan, "japan"),
    (Folk::Barbar, "barbar"),
    (Folk::Empire, "empire"),
    (Folk::Atlant, "atlant"),
    (Folk::Frisian, "frisian"),
    (Folk::Forest, "forest"),
    (Folk::Explorer, "explorer"),
    (Folk::Builder, "builder"),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Beard {
    None,
    Braid,
    Huge,
    Short,
    Thin,
    Moustache,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Item {
    None,
    Hammer,
    Axe,
    Spear,
    Sword,
    Flag,
    Scroll,
    Staff,
    Trident,
    Fish,
    Cup,
    Bow,
}

/// Where the hands are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pose {
    Hips,
    Wave,
    Cheer,
    /// Something in the hand on the right.
    Hold,
    /// Holds on to something in front of it, such as an edge.
    Grip,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Legs {
    Stand,
    Walk,
    /// Hanging over an edge at the hem.
    Sit,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Eyes {
    Open,
    Shut,
    Happy,
}

/// Everything about one drawing.
#[derive(Clone, Copy, Debug)]
pub struct Figure {
    pub folk: Folk,
    pub pose: Pose,
    pub legs: Legs,
    pub item: Item,
    pub eyes: Eyes,
    pub grin: bool,
    /// Looks to the left.
    pub left: bool,
    /// How far a movement is: -1 to 1.
    pub swing: f32,
}

impl Figure {
    pub fn new(folk: Folk, pose: Pose) -> Figure {
        Figure { folk, pose, legs: Legs::Stand, item: Item::None, eyes: Eyes::Open, grin: false, left: false, swing: 0.0 }
    }

    /// With what this people is known for.
    pub fn armed(folk: Folk) -> Figure {
        let item = match folk {
            Folk::Settler | Folk::Builder | Folk::Barbar => Item::Hammer,
            Folk::Roman | Folk::Japan | Folk::Empire => Item::Sword,
            Folk::Viking => Item::Axe,
            Folk::Trojan | Folk::Nubian | Folk::Maya | Folk::Forest => Item::Spear,
            Folk::Egypt | Folk::Asia | Folk::Explorer => Item::Scroll,
            Folk::Amazon => Item::Bow,
            Folk::Dark => Item::Staff,
            Folk::Atlant => Item::Trident,
            Folk::Frisian => Item::Fish,
        };
        Figure { item, ..Figure::new(folk, Pose::Hold) }
    }

    /// Hands: left, right; each with how far the elbow stands out.
    fn hands(&self) -> [(f32, f32, f32); 2] {
        let s = self.swing;
        match self.pose {
            Pose::Hips => [(84.0, 222.0, -44.0), (156.0, 222.0, 44.0)],
            Pose::Wave => [(84.0, 222.0, -44.0), (206.0 + 13.0 * s, 92.0 + 9.0 * s.abs(), 26.0 - 6.0 * s)],
            Pose::Cheer => [(36.0 - 8.0 * s, 86.0 - 12.0 * s, -26.0), (204.0 + 8.0 * s, 86.0 - 12.0 * s, 26.0)],
            Pose::Hold => [(80.0, 214.0, -30.0), (196.0, 190.0 - 7.0 * s, 20.0)],
            Pose::Grip => [(58.0, 214.0, -26.0), (182.0, 214.0, 26.0)],
        }
    }
}

struct Draw<'a> {
    c: &'a mut Canvas,
    t: Turn,
    k: f32,
}

impl Draw<'_> {
    fn with(&mut self, t: Turn, f: impl FnOnce(&mut Draw)) {
        let t = self.t.then(t);
        f(&mut Draw { c: self.c, t, k: self.k });
    }

    fn turned(&mut self, degrees: f32, around: (f32, f32), f: impl FnOnce(&mut Draw)) {
        self.with(Turn::NONE.turned(degrees, around), f);
    }

    /// Filled, with the dark line around it.
    fn p(&mut self, d: &str, ink: Ink) {
        let p = path(d, self.t);
        self.shape(&p, ink, 7.0);
    }

    fn shape(&mut self, p: &Path, ink: Ink, line: f32) {
        self.c.fill(p, ink);
        if line > 0.0 {
            self.c.stroke(p, line * self.k, LINE);
        }
    }

    fn f(&mut self, d: &str, ink: Ink) {
        self.c.fill(&path(d, self.t), ink);
    }

    fn l(&mut self, d: &str, wide: f32, ink: Ink) {
        self.c.stroke(&path(d, self.t), wide * self.k, ink);
    }

    fn e(&mut self, x: f32, y: f32, rx: f32, ry: f32, ink: Ink, line: f32) {
        self.shape(&ellipse(x, y, rx, ry, self.t), ink, line);
    }

    /// A line of one colour with a dark one on both sides.
    fn limb(&mut self, d: &str, wide: f32, ink: Ink) {
        self.l(d, wide + 13.0, LINE);
        self.l(d, wide, ink);
    }
}

struct Wear {
    skin: u32,
    hair: Ink,
    beard: Beard,
    ears: bool,
    lashes: bool,
}

fn wear(f: Folk) -> Wear {
    use Folk::*;
    let (a, b, c, d, e) = (0xffcfa3, 0xf0b07c, 0xc98352, 0x8f5533, 0x6b3d26);
    let (brown, blond, red, black) = (Ink::Is(0x6b3518), Ink::Is(0xf2c14b), Ink::Is(0xe07a1e), Ink::Is(0x2b1a1c));
    let (skin, hair, beard) = match f {
        Settler => (a, brown, Beard::None),
        Roman => (b, brown, Beard::None),
        Viking => (a, blond, Beard::Braid),
        Maya => (c, brown, Beard::None),
        Trojan => (b, brown, Beard::Short),
        Egypt => (d, brown, Beard::None),
        Asia => (b, black, Beard::Thin),
        Amazon => (c, black, Beard::None),
        Dark => (0x5a4a86, brown, Beard::None),
        Nubian => (e, black, Beard::None),
        Japan => (b, black, Beard::None),
        Barbar => (a, red, Beard::Huge),
        Empire => (b, brown, Beard::None),
        Atlant => (c, brown, Beard::None),
        Frisian => (a, red, Beard::None),
        Forest => (c, blond, Beard::None),
        Explorer => (c, black, Beard::Moustache),
        Builder => (a, brown, Beard::None),
    };
    Wear { skin, hair, beard, ears: f == Nubian, lashes: matches!(f, Amazon | Frisian | Forest) }
}

const BODY: &str = "M86 168 C96 156 144 156 154 168 C168 188 176 220 176 242 C160 254 80 254 64 242 C64 220 72 188 86 168Z";

/// Draw somebody; `t` leads from the sheet to pixels.
pub fn draw(c: &mut Canvas, t: Turn, g: &Figure) {
    let t = if g.left { t.moved(240.0, 0.0).then(Turn::scale(-1.0, 1.0)) } else { t };
    let mut d = Draw { c, t, k: t.size() };
    let d = &mut d;
    let w = wear(g.folk);
    let skin = Ink::Is(w.skin);
    let glows = g.folk == Folk::Dark;
    behind(d, g.folk, w.hair);
    legs(d, g, skin);
    let above = g.pose == Pose::Cheer;
    if above {
        arms(d, g, skin);
    }
    d.p(BODY, OWN);
    let shade = d.c.inside(&path("M146 150 C158 190 156 226 138 262 L190 262 L190 150Z", d.t), false);
    let body = d.c.inside(&path(BODY, d.t), false);
    d.c.paint(&shade.within(&body), OWN2);
    d.l("M66 232 C90 244 150 244 174 232", 9.0, LINE);
    chest(d, g.folk);
    d.l(BODY, 7.0, LINE);
    // the head
    d.e(120.0, 114.0, 43.0, 42.0, skin, 7.0);
    let shade = d.c.inside(&path("M142 70 C156 100 154 134 132 160 L170 160 L170 70Z", d.t), false);
    let head = d.c.inside(&ellipse(120.0, 114.0, 40.0, 39.0, d.t), false);
    d.c.paint(&shade.within(&head), Ink::Thin(INK, 0.14));
    for x in [78.0, 162.0] {
        d.e(x, 118.0, 9.0, 11.0, skin, 7.0);
        if w.ears {
            d.e(x, 134.0, 6.0, 7.0, GOLD, 7.0);
        }
    }
    beard(d, w.beard, w.hair);
    // everybody looks a little to the side
    d.with(Turn::NONE.moved(6.0, 0.0), |d| face(d, g, &w, skin, glows));
    hat(d, g.folk, w.hair);
    if !above {
        arms(d, g, skin);
    }
}

fn legs(d: &mut Draw, g: &Figure, skin: Ink) {
    let s = g.swing;
    match g.legs {
        Legs::Walk => {
            d.limb("M106 236 L88 268", 17.0, skin);
            d.limb("M134 236 L156 262", 17.0, skin);
            d.p("M74 262 L100 270 L96 288 C82 292 66 286 64 276 C64 268 68 262 74 262Z", LEATHER);
            d.p("M146 256 L166 252 C182 256 186 268 180 274 L152 280Z", LEATHER);
        }
        Legs::Stand => {
            d.limb("M104 236 L103 266", 17.0, skin);
            d.limb("M136 236 L137 266", 17.0, skin);
            d.p("M88 264 L116 264 L116 290 L80 290 C76 278 80 268 88 264Z", LEATHER);
            d.p("M124 264 L152 264 C160 268 164 278 160 290 L124 290Z", LEATHER);
        }
        Legs::Sit => {
            for (x, way) in [(100.0, s), (140.0, -s)] {
                d.turned(way * 9.0, (x, 240.0), |d| {
                    d.with(Turn::NONE.moved(x - 104.0, 0.0), |d| {
                        d.limb("M104 238 L104 268", 17.0, skin);
                        d.p("M90 264 L118 264 L120 290 C110 296 94 296 84 290 C82 278 84 268 90 264Z", LEATHER);
                    });
                });
            }
        }
    }
}

fn arms(d: &mut Draw, g: &Figure, skin: Ink) {
    let hands = g.hands();
    for (n, (x, y, bend)) in hands.into_iter().enumerate() {
        let from = [88.0, 152.0][n];
        if n == 1 && g.item != Item::None {
            d.with(Turn::NONE.moved(x, y).turned(g.swing * 5.0, (0.0, 0.0)), |d| item(d, g.item));
        }
        d.limb(&format!("M{from} 182 Q{} {} {x} {y}", (from + x) / 2.0 + bend, (182.0 + y) / 2.0), 19.0, OWN);
        d.e(x, y, 13.0, 13.0, skin, 7.0);
    }
}

fn face(d: &mut Draw, g: &Figure, w: &Wear, skin: Ink, glows: bool) {
    let line = if glows { GLOW } else { LINE };
    match g.eyes {
        Eyes::Shut => d.l("M94 112 q8 7 15 0 M131 112 q8 7 15 0", 5.5, line),
        Eyes::Happy => d.l("M94 114 q8 -11 15 0 M131 114 q8 -11 15 0", 5.5, line),
        Eyes::Open if glows => {
            for (x, look) in [(102.0, 2.0), (138.0, -2.0)] {
                d.e(x, 110.0, 9.0, 11.0, GLOW, 0.0);
                d.e(x + look, 112.0, 3.5, 6.0, LINE, 0.0);
            }
        }
        Eyes::Open => {
            for x in [100.0, 138.0] {
                d.e(x, 112.0, 11.0, 13.0, WHITE, 4.0);
                d.e(x + 3.0, 113.0, 5.0, 7.0, LINE, 0.0);
            }
        }
    }
    if w.lashes {
        d.l("M90 106 l-8 -5 M148 106 l8 -5", 4.5, LINE);
    }
    let covered = !matches!(w.beard, Beard::None | Beard::Thin);
    if covered {
        d.p("M120 130 C108 122 92 128 84 142 C100 148 112 146 120 138 C128 146 140 148 154 142 C148 128 132 122 120 130Z", w.hair);
    } else if g.grin {
        let p = path("M102 137 Q120 162 140 135 Z", d.t);
        d.shape(&p, if glows { GLOW } else { WHITE }, 5.0);
    } else {
        d.l("M104 140 Q120 153 137 138", 5.5, line);
    }
    d.e(122.0, 123.0, 15.0, 12.0, skin, 0.0);
    d.l("M108 119 C104 134 116 137 124 136 C138 135 142 122 133 114", 5.0, LINE);
}

fn beard(d: &mut Draw, b: Beard, hair: Ink) {
    match b {
        Beard::Braid => {
            d.p("M80 122 C82 150 92 176 104 196 L112 210 L120 194 L128 210 L136 196 C148 176 158 150 160 122 C146 134 94 134 80 122Z", hair);
            d.l("M106 160 L112 200 M134 160 L128 200", 4.0, LINE);
        }
        Beard::Huge => {
            d.p("M74 116 C66 150 80 196 120 212 C160 196 174 150 166 116 C152 132 88 132 74 116Z", hair);
            d.l("M100 150 L104 188 M120 152 L120 198 M140 150 L136 188", 4.0, LINE);
        }
        Beard::Short => d.p("M80 122 C82 146 98 164 120 164 C142 164 158 146 160 122 C146 136 94 136 80 122Z", hair),
        Beard::Thin => d.l("M108 134 C96 140 92 156 92 172 M132 134 C144 140 148 156 148 172 M120 146 L120 176", 7.0, hair),
        Beard::None | Beard::Moustache => {}
    }
}

/// Hair and cloth behind the body.
fn behind(d: &mut Draw, f: Folk, hair: Ink) {
    match f {
        Folk::Egypt => {
            d.p("M72 78 C60 108 54 140 58 172 L92 172 L92 100 Z M168 78 C180 108 186 140 182 172 L148 172 L148 100Z", NILE);
            d.l("M64 128 L90 128 M61 146 L90 146 M60 162 L90 162 M176 128 L150 128 M179 146 L150 146 M180 162 L150 162", 7.0, GOLD);
        }
        Folk::Amazon => {
            d.p("M76 84 C52 110 52 160 62 192 C76 200 92 194 96 180 L144 180 C148 194 164 200 178 192 C188 160 188 110 164 84Z", hair)
        }
        Folk::Frisian => d.p(
            "M70 108 C58 130 56 160 64 184 C76 188 84 180 84 168 L84 112Z M170 108 C182 130 184 160 176 184 C164 188 156 180 156 168 L156 112Z",
            hair,
        ),
        Folk::Forest => {
            d.p("M74 84 C54 110 54 158 64 184 C78 190 90 184 94 174 L146 174 C150 184 162 190 176 184 C186 158 186 110 166 84Z", hair)
        }
        _ => {}
    }
}

fn chest(d: &mut Draw, f: Folk) {
    match f {
        Folk::Settler | Folk::Viking => {}
        Folk::Roman => d.p("M80 196 C96 206 144 206 160 196 L164 216 C144 226 96 226 76 216Z", GOLD),
        Folk::Maya => d.p("M84 182 C100 206 140 206 156 182 L160 194 C142 220 98 220 80 194Z", JADE),
        Folk::Trojan => d.p("M88 190 L120 204 L152 190 L156 206 L120 222 L84 206Z", BRONZE),
        Folk::Egypt => {
            d.p("M78 178 C94 214 146 214 162 178 L150 172 C140 194 100 194 90 172Z", GOLD);
            d.l("M92 190 C104 206 136 206 148 190", 5.0, NILE);
        }
        Folk::Asia => d.l("M96 168 L128 206 L128 240 M144 168 L118 198", 8.0, BONE),
        Folk::Amazon => d.p("M84 184 L156 208 L152 222 L80 198Z", GOLD),
        Folk::Dark => d.p("M106 188 L120 176 L134 188 L130 214 L110 214Z", POISON),
        Folk::Nubian => {
            d.l("M88 176 C98 202 142 202 152 176", 9.0, GOLD);
            d.l("M88 176 C98 202 142 202 152 176", 3.0, LINE);
        }
        Folk::Japan => d.l("M84 186 L156 186 M82 204 L158 204", 6.0, LINE),
        Folk::Barbar => d.p(
            "M74 188 C66 168 84 158 96 164 C104 154 136 154 144 164 C156 158 174 168 166 188 C156 200 146 190 140 194 C130 202 110 202 100 194 C94 190 84 200 74 188Z",
            Ink::Is(0xb98a5b),
        ),
        Folk::Empire => d.p("M84 168 L112 164 L172 236 L170 246 L138 246Z", WHITE),
        Folk::Atlant => d.l("M82 192 q9.5 14 19 0 q9.5 14 19 0 q9.5 14 19 0 q9.5 14 19 0", 7.0, BONE),
        Folk::Frisian => d.p("M84 172 C98 188 142 188 156 172 L162 186 C142 204 98 204 78 186Z", BONE),
        Folk::Forest => d.l("M88 176 C98 202 142 202 152 176", 7.0, BONE),
        Folk::Explorer => d.l("M92 168 L154 232", 9.0, LEATHER),
        Folk::Builder => d.p("M98 180 L142 180 L146 230 L94 230Z", LEATHER),
    }
}

fn hat(d: &mut Draw, f: Folk, hair: Ink) {
    match f {
        Folk::Settler => {
            d.p("M74 98 C70 52 104 26 142 34 C176 40 196 62 204 92 C190 84 178 82 168 88 L166 100 C140 86 100 86 74 98Z", OWN);
            d.f("M146 40 C172 46 188 62 197 84 C186 78 176 78 168 82 C166 66 160 50 146 40Z", OWN2);
            d.p("M70 104 C70 90 84 84 120 84 C156 84 170 90 170 104 C150 96 90 96 70 104Z", BONE);
        }
        Folk::Roman => {
            d.p("M62 66 C64 18 98 -2 128 2 C166 6 186 34 184 74 C176 52 158 38 126 36 C98 34 78 46 62 66Z", OWN);
            d.l("M86 40 L78 22 M106 32 L102 8 M128 31 L130 6 M150 38 L160 16 M168 52 L182 38", 4.0, OWN2);
            d.p("M72 106 C68 60 92 36 120 36 C150 36 172 60 168 106 C152 92 88 92 72 106Z", GOLD);
            d.f("M138 42 C160 52 168 78 165 100 C160 96 152 94 146 93 C150 74 148 56 138 42Z", GOLD2);
            d.p("M66 104 C86 88 154 88 174 104 L172 114 C150 100 90 100 68 114Z", GOLD);
            d.p("M74 108 C70 126 74 142 86 150 C90 136 88 120 86 106Z", GOLD);
            d.p("M166 108 C170 126 166 142 154 150 C150 136 152 120 154 106Z", GOLD2);
        }
        Folk::Viking => {
            d.p("M74 74 C48 78 28 58 30 22 C40 42 58 48 80 50Z", BONE);
            d.p("M166 74 C192 78 212 58 210 22 C200 42 182 48 160 50Z", BONE);
            d.f("M192 66 C204 58 209 44 209 32 C202 44 190 50 176 54Z", Ink::Is(0xe3c793));
            d.p("M70 104 C66 58 90 34 120 34 C150 34 174 58 170 104 C150 92 90 92 70 104Z", STEEL);
            d.f("M138 40 C162 50 170 76 167 99 C160 96 152 94 147 93 C150 74 148 54 138 40Z", STEEL2);
            d.p("M66 106 C66 90 174 90 174 106 C160 100 80 100 66 106Z", LEATHER);
            d.p("M112 34 L128 34 L130 96 L110 96Z", LEATHER);
        }
        Folk::Maya => {
            for (turn, ink) in [(-56.0, GRASS), (56.0, GRASS), (-30.0, OWN), (30.0, OWN), (0.0, Ink::Is(0x17a5c4))] {
                d.turned(turn, (120.0, 92.0), |d| {
                    d.p("M120 92 C100 62 100 14 120 -8 C140 14 140 62 120 92Z", ink);
                    d.l("M120 84 L120 18", 4.0, LINE);
                });
            }
            d.p("M72 106 C70 78 88 66 120 66 C152 66 170 78 168 106 C150 94 90 94 72 106Z", GOLD);
            d.e(120.0, 82.0, 10.0, 10.0, JADE, 7.0);
            d.l("M88 88 L94 78 M152 88 L146 78", 4.0, LINE);
        }
        Folk::Trojan => {
            d.p("M64 40 C80 -6 142 -20 184 10 C214 34 214 88 198 120 C190 84 178 58 150 44 C120 32 90 32 64 40Z", OWN);
            d.l("M100 28 L96 4 M126 26 L130 -6 M152 36 L166 8 M174 56 L198 36 M188 82 L210 74", 4.0, OWN2);
            d.p(
                "M70 106 C64 58 90 30 122 32 C156 34 176 62 172 112 L176 150 C168 158 160 158 157 150 L157 118 C154 84 86 84 83 118 L83 150 C80 158 72 158 64 150Z",
                BRONZE,
            );
            d.f("M142 40 C164 54 172 82 169 112 L172 148 C166 152 160 153 156 150 L154 112 C152 88 152 62 142 40Z", BRONZE2);
            d.p("M116 78 L136 78 L131 107 L121 107Z", BRONZE);
        }
        Folk::Egypt => {
            d.p("M66 108 C62 60 88 32 120 32 C152 32 178 60 174 108 C158 90 82 90 66 108Z", NILE);
            let stripes = "M92 46 C100 60 104 72 104 86 M120 36 L120 84 M148 46 C140 60 136 72 136 86 M76 68 C82 76 86 84 88 92 M164 68 C158 76 154 84 152 92";
            d.l(stripes, 8.0, GOLD);
            d.p("M66 108 C70 86 170 86 174 108 C154 98 86 98 66 108Z", GOLD);
            d.p("M112 92 C108 72 112 60 120 54 C128 60 132 72 128 92Z", GOLD);
        }
        Folk::Asia => {
            d.p("M28 104 C62 84 98 48 120 18 C142 48 178 84 212 104 C176 118 64 118 28 104Z", Ink::Is(0xf2c86b));
            d.f("M124 26 C144 54 178 84 206 103 C184 110 160 112 144 113 C148 84 142 54 124 26Z", Ink::Is(0xc9923a));
            d.l("M120 26 L120 108 M108 44 L74 104 M132 44 L166 104", 3.5, Ink::Is(0xa9702a));
            d.p("M58 108 C80 100 160 100 182 108 L170 116 C140 110 100 110 70 116Z", OWN);
        }
        Folk::Amazon => {
            d.p("M70 112 C66 62 92 40 122 40 C154 40 176 62 170 112 C160 90 146 80 128 76 C112 88 88 96 70 112Z", hair);
            d.p("M68 92 C90 74 150 74 172 92 L170 104 C150 88 90 88 70 104Z", GOLD);
            d.p("M120 62 L131 78 L120 94 L109 78Z", RED);
        }
        Folk::Dark => {
            d.p(
                "M58 150 C44 78 74 22 122 14 C172 22 198 78 182 150 C172 158 158 156 152 146 C160 106 146 78 120 76 C94 78 80 106 88 146 C82 156 68 158 58 150Z",
                Ink::Is(0x33244f),
            );
            d.f("M134 20 C170 34 190 84 178 146 C172 151 164 150 159 144 C168 100 158 50 134 20Z", Ink::Is(0x20143a));
            d.p("M78 44 C58 40 46 24 48 2 C62 12 80 18 98 26Z", Ink::Is(0x8c7bb8));
            d.p("M164 44 C184 40 196 24 194 2 C180 12 162 18 144 26Z", Ink::Is(0x8c7bb8));
            d.p("M120 40 L132 58 L120 76 L108 58Z", POISON);
        }
        Folk::Nubian => {
            d.p("M72 104 C66 60 92 42 120 42 C148 42 174 60 168 104 C152 88 88 88 72 104Z", hair);
            d.p("M150 66 C160 30 184 6 206 2 C214 26 198 58 166 76Z", WHITE);
            d.l("M160 66 C174 44 188 26 202 10", 4.0, LINE);
            d.p("M68 100 C88 82 152 82 172 100 L170 112 C150 96 90 96 70 112Z", OWN);
            d.l("M88 98 L96 91 M110 93 L118 89 M132 92 L140 95 M152 98 L158 103", 5.0, GOLD);
        }
        Folk::Japan => {
            d.p("M50 118 C48 98 58 84 74 78 L166 78 C182 84 192 98 190 118 C180 128 168 126 162 114 C150 100 90 100 78 114 C72 126 60 128 50 118Z", OWN);
            d.f("M150 80 L166 80 C180 86 188 98 187 116 C180 122 172 120 166 110Z", OWN2);
            d.p("M72 90 C70 52 92 32 120 32 C148 32 170 52 168 90 C150 82 90 82 72 90Z", Ink::Is(0x3d3658));
            d.p("M120 62 C96 58 76 36 74 4 C88 26 104 36 120 38 C136 36 152 26 166 4 C164 36 144 58 120 62Z", GOLD);
            d.e(120.0, 62.0, 10.0, 10.0, RED, 7.0);
        }
        Folk::Barbar => {
            d.p(
                "M66 112 C52 74 60 52 74 56 C70 38 92 30 102 40 C108 22 134 22 138 38 C152 26 172 38 168 56 C184 54 188 78 174 112 C160 90 80 90 66 112Z",
                hair,
            );
            d.p("M68 98 C90 82 150 82 172 98 L170 110 C150 94 90 94 70 110Z", LEATHER);
            d.e(120.0, 92.0, 7.0, 7.0, STEEL, 7.0);
        }
        Folk::Empire => {
            d.p("M72 108 C66 66 90 44 120 44 C150 44 174 66 168 108 C158 88 146 82 132 78 C116 88 88 88 72 108Z", hair);
            for turn in [-68.0, -44.0, -20.0, 68.0, 44.0, 20.0] {
                d.turned(turn, (120.0, 104.0), |d| d.p("M120 54 C108 42 110 26 120 20 C130 26 132 42 120 54Z", GRASS));
            }
        }
        Folk::Atlant => {
            d.p("M104 38 C100 6 122 -14 150 -14 C142 0 150 14 170 24 C160 32 150 40 142 44Z", SEA);
            d.l("M122 28 C124 14 130 4 138 -2 M136 30 C140 22 146 20 152 20", 4.0, LINE);
            d.p("M68 112 C62 60 90 34 120 34 C152 34 178 60 172 112 C164 96 152 92 146 96 L120 84 L94 96 C88 92 76 96 68 112Z", Ink::Is(0x17a5c4));
            d.f("M140 40 C164 52 174 80 169 106 C163 96 156 93 150 94 C152 74 150 56 140 40Z", Ink::Is(0x0e7089));
            d.p("M66 100 C48 104 40 118 42 136 C54 134 66 128 72 118Z M174 100 C192 104 200 118 198 136 C186 134 174 128 168 118Z", SEA);
            d.e(120.0, 66.0, 9.0, 9.0, BONE, 7.0);
        }
        Folk::Frisian => {
            d.p("M64 98 C58 58 88 38 120 38 C152 38 182 58 176 98 C150 84 90 84 64 98Z", OWN);
            d.f("M142 43 C168 54 177 74 173 93 C164 88 156 86 150 85 C152 68 150 54 142 43Z", OWN2);
            d.p("M60 108 C58 88 80 82 120 82 C160 82 182 88 180 108 C158 98 82 98 60 108Z", BONE);
            d.e(120.0, 32.0, 12.0, 11.0, BONE, 7.0);
        }
        Folk::Forest => {
            d.p("M70 112 C66 62 92 40 122 40 C154 40 176 62 170 112 C158 88 140 80 120 78 C100 80 82 88 70 112Z", hair);
            for (turn, ink) in [(-50.0, GRASS), (-25.0, OWN), (0.0, GRASS), (25.0, OWN), (50.0, GRASS)] {
                d.turned(turn, (120.0, 110.0), |d| {
                    d.p("M120 46 C104 34 104 10 120 -4 C136 10 136 34 120 46Z", ink);
                    d.l("M120 40 L120 12", 3.5, LINE);
                });
            }
            d.p("M68 94 C90 76 150 76 172 94 L170 104 C150 88 90 88 70 104Z", LEATHER);
        }
        Folk::Explorer => {
            d.p("M24 104 C40 84 72 86 84 88 C82 56 96 40 120 40 C144 40 158 56 156 88 C168 86 200 84 216 104 C190 118 160 104 120 104 C80 104 50 118 24 104Z", LEATHER);
            d.p("M84 90 C100 82 140 82 156 90 L156 78 C140 70 100 70 84 78Z", OWN);
            d.p("M150 76 C162 46 184 34 198 38 C196 60 178 76 154 84Z", WHITE);
        }
        Folk::Builder => {
            d.p("M68 100 C64 60 90 40 120 40 C150 40 176 60 172 100Z", OWN);
            d.f("M142 45 C166 56 174 78 171 98 L152 98 C153 76 152 58 142 45Z", OWN2);
            d.p("M58 102 C58 90 182 90 182 102 C182 112 58 112 58 102Z", OWN);
            d.p("M110 40 L130 40 L130 92 L110 92Z", OWN2);
        }
    }
}

/// Something around the hand at (0, 0).
fn item(d: &mut Draw, i: Item) {
    match i {
        Item::None => {}
        Item::Hammer => {
            d.limb("M0 26 L0 -52", 9.0, WOOD);
            d.p("M-30 -76 L24 -76 L34 -62 L24 -48 L-30 -48Z", STEEL);
        }
        Item::Axe => {
            d.limb("M0 34 L0 -58", 9.0, WOOD);
            d.p("M4 -72 C28 -84 40 -66 38 -44 C28 -36 14 -38 4 -44Z", STEEL);
        }
        Item::Spear => {
            d.limb("M0 90 L0 -86", 7.0, WOOD);
            d.p("M0 -128 L15 -96 L0 -82 L-15 -96Z", STEEL);
        }
        Item::Sword => {
            d.p("M-7 -10 L-7 -84 L0 -98 L7 -84 L7 -10Z", STEEL);
            d.p("M-22 -14 L22 -14 L22 -4 L-22 -4Z", GOLD);
        }
        Item::Flag => {
            d.limb("M0 30 L0 -120", 7.0, WOOD);
            d.p("M4 -122 C24 -134 44 -110 74 -120 L74 -68 C44 -58 24 -82 4 -70Z", OWN);
            d.f("M50 -112 C58 -114 64 -116 70 -115 L70 -71 C62 -69 56 -70 50 -72Z", OWN2);
        }
        Item::Scroll => {
            d.p("M-34 -26 L30 -26 L30 26 L-34 26Z", BONE);
            d.l("M-20 -10 L16 -10 M-20 4 L8 4", 5.0, LINE);
            d.p("M-44 -32 L-30 -32 L-30 32 L-44 32Z", Ink::Is(0xe3c793));
            d.p("M26 -32 L40 -32 L40 32 L26 32Z", Ink::Is(0xe3c793));
        }
        Item::Staff => {
            d.limb("M0 90 L0 -80", 8.0, LEATHER);
            d.p("M0 -112 L16 -94 L0 -76 L-16 -94Z", POISON);
        }
        Item::Trident => {
            d.limb("M0 90 L0 -76", 7.0, GOLD2);
            d.l("M-20 -112 L-20 -86 C-20 -76 20 -76 20 -86 L20 -112 M0 -118 L0 -76", 15.0, LINE);
            d.l("M-20 -110 L-20 -86 C-20 -76 20 -76 20 -86 L20 -110 M0 -116 L0 -76", 5.0, GOLD);
        }
        Item::Fish => {
            d.p("M-36 0 C-16 -24 18 -20 30 0 L46 -14 L46 14 L30 0 C18 20 -16 24 -36 0Z", Ink::Is(0x7fb9e8));
            d.e(-18.0, -4.0, 2.5, 2.5, LINE, 0.0);
        }
        Item::Cup => {
            d.p("M-26 -44 L26 -44 C26 -14 14 0 5 4 L5 16 L18 16 L18 26 L-18 26 L-18 16 L-5 16 L-5 4 C-14 0 -26 -14 -26 -44Z", GOLD);
            d.l("M-27 -36 C-46 -38 -44 -12 -20 -12 M27 -36 C46 -38 44 -12 20 -12", 6.0, LINE);
        }
        Item::Bow => {
            for (wide, ink) in [(16.0, LINE), (7.0, WOOD)] {
                d.l("M-4 -74 C40 -40 40 40 -4 74", wide, ink);
            }
            d.l("M-4 -74 L-4 74", 3.0, LINE);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every path can be read, everybody stays on the sheet, and everybody
    /// wears something in the player's colour.
    #[test]
    fn everybody_can_be_drawn() {
        let poses = [Pose::Hips, Pose::Wave, Pose::Cheer, Pose::Hold, Pose::Grip];
        for (n, (folk, name)) in FOLKS.into_iter().enumerate() {
            for g in [Figure::armed(folk), Figure { left: true, legs: Legs::Sit, eyes: Eyes::Shut, ..Figure::new(folk, poses[n % 5]) }] {
                let mut c = Canvas::new(130, 163);
                draw(&mut c, Turn::scale(0.5, 0.5).moved(10.0, 30.0), &g);
                let (own, rest) = c.images();
                let seen = |i: &wusel_input::draw::Image| i.rgba.chunks(4).filter(|p| p[3] > 128).count();
                assert!(seen(&own) > 500 && seen(&rest) > 2000, "{name}: {} {}", seen(&own), seen(&rest));
            }
        }
    }
}
