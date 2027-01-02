// SPDX-License-Identifier: GPL-3.0-or-later

//! A look that fits the game below it, for what lies over a running match: its panels' own stone,
//! wood or cloth, read from the player's installation, with a rim of metal drawn around it here.
//! A box as large as a page has the frame and the ground of our own menu for the game instead: what
//! a panel is made of would be repeated there until it is a pattern. Without the files it is `None`,
//! and the look of the menu takes its place.

use std::path::Path;
use std::rc::Rc;
use std::sync::Mutex;
use wusel_input::draw::Image;
use wusel_match::{GameId, files};
use wusel_menu::usual::Usual;
use wusel_skin_glass::{calm::DUSK, coat, stuff};
use wusel_ui::skin::{Plain, Skin};

type Rgb = [u8; 3];

/// What the panels of a game are made of.
#[derive(Clone)]
struct Ground {
    /// Can be repeated in both directions.
    tile: Image,
    /// What a page has instead of the tile, with its frame.
    page: Option<Image>,
    metal: Rgb,
    ink: Rgb,
    note: Rgb,
}

/// The page made last. (It takes a moment, and the next one is most likely for the same match.)
static PAGE: Mutex<Option<(GameId, Image)>> = Mutex::new(None);

/// What pages over a match of this game stand on. (The panels of the first two games are of a fine
/// weave in which nothing can be seen to repeat.)
fn page(game: GameId) -> Option<Image> {
    if matches!(game, GameId::S1 | GameId::S2) {
        return None;
    }
    // (whoever comes while it is being made waits for it)
    let mut kept = PAGE.lock().unwrap_or_else(|e| e.into_inner());
    if kept.as_ref().is_none_or(|k| k.0 != game) {
        *kept = Some((game, coat::ground(game)));
    }
    kept.as_ref().map(|k| k.1.clone())
}

/// Makes what takes long before a page is opened: not for the thread that draws.
pub(super) fn prepare(game: GameId) {
    page(game);
}

/// What lies over a match of this game wears.
pub(super) fn skin(game: GameId) -> Option<Rc<dyn Skin>> {
    let ground = ground(game).or_else(|| log_none(game))?;
    let theme = theme(&ground);
    match Plain::read(&theme, pictures(&ground)) {
        Ok(plain) => Some(Rc::new(Usual(Rc::new(plain), None))),
        Err(e) => {
            log::warn!("the look of {game:?}: {e}");
            None
        }
    }
}

fn log_none<T>(game: GameId) -> Option<T> {
    log::debug!("no pictures of the panels of {game:?}");
    None
}

fn ground(game: GameId) -> Option<Ground> {
    let root = files::folder(game);
    let root = root.as_deref();
    Some(match game {
        GameId::S4 => {
            let root = root.map(Path::to_path_buf).or_else(wusel_formats::install::find)?;
            // (the ground of the lowest panel, without its own rim)
            let p = wusel_formats::gfx::GfxFile::open(&root.join("Gfx"), 9).ok()?.image(587).ok()?;
            let p = Image { w: p.width, h: p.height, rgba: p.rgba };
            let tile = mirrored(&p, [16, 14, 176, 136])?;
            Ground { tile, page: page(game), metal: [232, 170, 62], ink: [255, 240, 196], note: [222, 214, 176] }
        }
        GameId::S3 => {
            let art = wusel_ui_s3::art::Art::open(root?).ok()?;
            let p = art.image(wusel_ui_s3::look::Pic::Cloth)?;
            let tile = Image { w: p.width, h: p.height, rgba: p.rgba };
            Ground { tile, page: page(game), metal: [214, 176, 84], ink: [255, 246, 214], note: [214, 220, 236] }
        }
        GameId::S2 => {
            let p = wusel_play_s2::table::ground_of_second(root?)?;
            let tile = Image { w: p.width, h: p.height, rgba: p.rgba };
            Ground { tile, page: page(game), metal: [176, 168, 146], ink: [255, 232, 60], note: [230, 222, 190] }
        }
        GameId::S1 => {
            let p = wusel_play_s2::table::ground_of_first(root?)?;
            let tile = Image { w: p.width, h: p.height, rgba: p.rgba };
            Ground { tile, page: page(game), metal: [210, 176, 80], ink: [240, 240, 220], note: [206, 210, 196] }
        }
        GameId::Wl => {
            let all = files::widelands().ok()?;
            let mut p = wusel_formats_wl::sheet::Picture::read(&all.files, wusel_play_wl::node::TEXTURE).ok()?;
            for c in p.rgba.chunks_exact_mut(4) {
                (0..3).for_each(|i| c[i] = c[i].saturating_add(wusel_play_wl::node::BROWN[i]));
            }
            let tile = Image { w: p.width, h: p.height, rgba: p.rgba };
            Ground { tile, page: page(game), metal: [196, 150, 70], ink: [255, 238, 190], note: [226, 206, 160] }
        }
    })
}

/// A piece (left, top, width, height) of a picture and its mirror images: no seam is seen where
/// it is repeated.
fn mirrored(p: &Image, [left, top, w, h]: [u32; 4]) -> Option<Image> {
    if left + w > p.w || top + h > p.h {
        return None;
    }
    let mut rgba = Vec::with_capacity((w * h * 16) as usize);
    for y in (0..h).chain((0..h).rev()) {
        for x in (0..w).chain((0..w).rev()) {
            let at = (((top + y) * p.w + left + x) * 4) as usize;
            rgba.extend_from_slice(p.rgba.get(at..at + 4)?);
        }
    }
    Some(Image { w: 2 * w, h: 2 * h, rgba })
}

fn mixed(a: Rgb, b: Rgb, part: f32) -> Rgb {
    std::array::from_fn(|i| (f32::from(a[i]) + (f32::from(b[i]) - f32::from(a[i])) * part).round() as u8)
}

fn lit(c: Rgb, by: i16) -> Rgb {
    c.map(|v| (i16::from(v) + by).clamp(0, 255) as u8)
}

/// How a box differs from the ground itself.
#[derive(Clone, Copy, Default)]
struct Cut {
    light: i16,
    /// So much of the metal's colour.
    metal: f32,
    /// Lines of metal around it, between two dark ones.
    rim: bool,
    /// The edge stands out (more than 0) or lies deeper, by so much light.
    edge: i16,
}

/// Pixels at each side that are not repeated: of a plate, and of what may be smaller than that.
const WIDE: u32 = 8;
const NARROW: u32 = 3;

/// The ground, as large as it is before it repeats, with an edge around it.
fn boxed(g: &Ground, cut: Cut) -> Image {
    let tile = &g.tile;
    let side = if cut.rim { WIDE } else { NARROW };
    let (w, h) = (tile.w + 2 * side, tile.h + 2 * side);
    let mut rgba = Vec::with_capacity((w * h * 4) as usize);
    let dark = [14, 10, 7];
    let lines = [dark, mixed(g.metal, [0; 3], 0.45), lit(g.metal, 30), mixed(g.metal, [0; 3], 0.3), dark];
    let rings = &lines[..if cut.rim { 5 } else { 1 }];
    for y in 0..h {
        for x in 0..w {
            let (right, low) = (w - 1 - x, h - 1 - y);
            let deep = x.min(y).min(right).min(low) as usize;
            let c = rings.get(deep).copied().unwrap_or_else(|| {
                // (between the edges the whole ground, from its beginning)
                let from = |at: u32, all: u32| (at + all - side % all) % all;
                let at = ((from(y, tile.h) * tile.w + from(x, tile.w)) * 4) as usize;
                let c = [tile.rgba[at], tile.rgba[at + 1], tile.rgba[at + 2]];
                // (the light comes from the upper left)
                let bevel = match deep - rings.len() {
                    n @ 0..2 if x.min(y) <= right.min(low) => cut.edge / (n as i16 + 1),
                    n @ 0..2 => -cut.edge / (n as i16 + 1),
                    _ => 0,
                };
                lit(mixed(c, g.metal, cut.metal), cut.light + bevel)
            });
            // (the corners are a little round)
            let corner = x.min(right) + y.min(low);
            rgba.extend([c[0], c[1], c[2], if corner < 2 { 0 } else { 255 }]);
        }
    }
    Image { w, h, rgba }
}

fn pictures(g: &Ground) -> Vec<(String, Image)> {
    let knob = Cut { light: 10, edge: 46, ..Cut::default() };
    let ground = Cut { rim: true, light: -6, edge: -24, ..Cut::default() };
    let all = [
        ("ground", ground),
        ("knob", knob),
        ("knob-focus", Cut { light: 40, ..knob }),
        ("knob-chosen", Cut { light: 26, metal: 0.4, edge: -40, ..knob }),
        ("knob-down", Cut { light: -16, edge: -46, ..knob }),
        ("groove", Cut { light: -44, edge: -30, ..Cut::default() }),
        ("level", Cut { light: 0, metal: 0.75, edge: 30, ..Cut::default() }),
        ("handle", Cut { light: 26, metal: 0.8, edge: 60, ..Cut::default() }),
    ];
    let page = g.page.iter().map(|p| ("match.page".into(), p.clone()));
    all.into_iter().map(|(name, cut)| (format!("match.{name}"), boxed(g, cut))).chain(page).collect()
}

fn theme(g: &Ground) -> String {
    let hex = |c: Rgb| format!("{:02x}{:02x}{:02x}", c[0], c[1], c[2]);
    let (ink, note, metal) = (hex(g.ink), hex(g.note), hex(g.metal));
    let mut all = format!(
        "name = match\npanels = false\ngo = cut\nveil = 00000000\ndark_hints = true\nring = 3\nring_gap = 2\n\
         ring_color = {metal}\nring_edge = 000000c0\naccent = {metal}\noff = 0.5\nknob_w = 20\nknob_h = 30\n"
    );
    let mut plate = |name: &str, picture: &str, more: &str| {
        let edge = if picture == "ground" { WIDE } else { NARROW };
        all += &format!("{name}.picture = match.{picture}\n{name}.edge = {edge}\n{name}.edge_scale = 1\n{name}.repeat = both\n");
        all += &format!("{name}.ink = {ink}\n{name}.note = {note}\n{more}");
    };
    for name in ["panel", "sheet", "bar", "strip", "bubble"] {
        let pads = if name == "bubble" { (18, 10) } else { (14, 12) };
        plate(name, "ground", &format!("{name}.pad_x = {}\n{name}.pad_y = {}\n{name}.shadow = 6\n", pads.0, pads.1));
    }
    for name in ["button", "main", "card", "tab", "key", "row"] {
        let states = ["focus", "chosen", "down"].map(|s| format!("{name}.picture_{s} = match.knob-{s}\n")).concat();
        plate(name, "knob", &states);
    }
    plate("field", "groove", "");
    plate("groove", "groove", "");
    plate("level", "level", "");
    plate("knob", "handle", "");
    plate("rail", "groove", "");
    plate("grip", "handle", "");
    if g.page.is_some() {
        for name in ["panel", "sheet"] {
            all += &format!("{name}.wide = match.page\n{name}.wide_dusk = {DUSK}\n{name}.wide_edge = {}\n", stuff::EDGE);
            // (its frame needs some air)
            all += &format!("{name}.wide_scale = {}\n{name}.pad_x = 22\n{name}.pad_y = 18\n", stuff::SCALE);
        }
        // (a long field would show the game's own piece again and again: the page is seen through it instead)
        all += "field.picture = \nfield.fill = 00000080\nfield.fill2 = 00000080\nfield.line = 1\nfield.line_color = 000000b0\nfield.radius = 0\nfield.depth = 0\nfield.shadow = 0\n";
    }
    all += "focus.fill = none\nfocus.ink = none\nfocus.note = none\nchosen.fill = none\nchosen.ink = ffffff\nchosen.note = ffffff\n";
    all += "down.fill = none\ndown.ink = none\ndown.note = none\n";
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    fn made_up() -> Ground {
        let tile = Image { w: 3, h: 2, rgba: vec![90; 24] };
        Ground { page: Some(tile.clone()), tile, metal: [200, 150, 60], ink: [255; 3], note: [220; 3] }
    }

    #[test]
    fn a_theme_that_can_be_read() {
        let g = made_up();
        let plain = Plain::read(&theme(&g), pictures(&g)).unwrap();
        let named = |name: &str| plain.pictures().into_iter().any(|p| p.0 == name);
        for look in &plain.theme().looks {
            for p in [&look.picture, &look.picture_focus, &look.picture_chosen, &look.picture_down, &look.wide] {
                assert!(p.is_empty() || named(p), "{p}");
            }
        }
    }

    #[test]
    fn pages_are_made_once() {
        assert!(page(GameId::S2).is_none());
        prepare(GameId::S4);
        let one = page(GameId::S4).unwrap();
        assert!(one.w > 2 * stuff::EDGE && one.h > 2 * stuff::EDGE);
        assert!(page(GameId::S3).unwrap().rgba != one.rgba);
        assert!(page(GameId::S4).unwrap().rgba == one.rgba);
    }

    #[test]
    fn what_is_mirrored_has_no_seams() {
        let p = Image { w: 2, h: 1, rgba: vec![1, 1, 1, 255, 9, 9, 9, 255] };
        let m = mirrored(&p, [0, 0, 2, 1]).unwrap();
        assert_eq!((m.w, m.h), (4, 2));
        assert_eq!(m.rgba[0..16].iter().step_by(4).copied().collect::<Vec<_>>(), [1, 9, 9, 1]);
        assert!(mirrored(&p, [1, 0, 2, 1]).is_none());
    }
}
