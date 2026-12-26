//! The panels of whoever plays the Dark Tribe: its houses on the first build
//! page, with their price in mana, and what temple, fortress, farm and sites
//! have to say. The pages are those of the Romans, whose files the tribe has.

use super::{Extra, Ui, labels_below, tables};
use crate::objects::SpriteCache;
use crate::sprite::SpriteRef;
use wusel_formats::gfx::GfxFile;
use wusel_formats::guidat::Control;
use wusel_game::dark::set::{self, HOUSES};
use wusel_game::dark::{ENDLESS, ORDER_SLOTS, SPHERE, play};
use wusel_game::entity::{Id, Kind};
use wusel_game::game::{Command, Game};
use wusel_game::military::{DARK_TRIBE, TowerOp, warrior_type, wt};

/// The build page that shows the houses.
const PAGE: usize = 9;
/// Its picture of boards becomes the one of mana.
pub(super) const MANA_ICON: u16 = 503;

const SLOTS: [&str; 4] = ["ui-dark-swordsmen", "ui-dark-bowmen", "ui-dark-shamans", "ui-dark-gardeners"];

fn name(btype: u16) -> String {
    tr!(match btype {
        set::FARM => "dark-house-farm",
        set::CAMP => "dark-house-camp",
        set::TOWER => "dark-house-tower",
        set::FORTRESS => "dark-house-fortress",
        set::TEMPLE => "dark-house-temple",
        _ => "dark-house-hall",
    })
}

fn about(btype: u16) -> String {
    tr!(match btype {
        set::FARM => "dark-house-farm-about",
        set::CAMP => "dark-house-camp-about",
        set::TOWER => "dark-house-tower-about",
        set::FORTRESS => "dark-house-fortress-about",
        set::TEMPLE => "dark-house-temple-about",
        _ => "dark-house-hall-about",
    })
}

/// Names of the houses, `building:…`, and what they do, `about:building:…`.
pub fn titles() -> impl Iterator<Item = (String, String)> {
    use wusel_formats::{defines, own};
    let of = |h: &set::House| {
        let word = own::name(defines::BUILDING_TYPES, own::BUILDING_TYPES, h.id.into()).unwrap_or_default();
        [(format!("building:{word}"), name(h.id)), (format!("about:building:{word}"), about(h.id))]
    };
    HOUSES.iter().flat_map(of)
}

/// Their names for the list of all numbers, which every tribe shares. A house that is the tribe's own
/// in the game's files stands there with its number of the campaigns; one that has the number of
/// somebody else's house here is called so by this tribe only (`…@<tribe>`).
pub fn titles_of_numbers() -> impl Iterator<Item = (String, String)> {
    use wusel_formats::{defines, own};
    let word = |id: u16| own::name(defines::BUILDING_TYPES, own::BUILDING_TYPES, id.into()).unwrap_or_default();
    let of = move |h: &set::House| {
        let files = (h.look.tribe == DARK_TRIBE).then(|| (format!("building:{}", word(h.look.btype)), name(h.id)));
        let here = (h.look.tribe != DARK_TRIBE || h.look.btype != h.id).then(|| (format!("{}@{DARK_TRIBE}", word(h.id)), name(h.id)));
        files.into_iter().chain(here)
    };
    HOUSES.iter().flat_map(of)
}

/// A house whose panel takes orders for new people: temples, fortresses, and
/// the tower that stands in for them.
pub(super) fn makes(g: &Game, id: Id) -> bool {
    g.entities.get(id).is_some_and(|e| {
        e.tribe == DARK_TRIBE
            && match &e.kind {
                Kind::Building(b) => {
                    matches!(b.btype, set::TEMPLE | set::FORTRESS) || b.btype == set::TOWER && g.dark_seat(id).is_some()
                }
                _ => false,
            }
    })
}

/// A picture made smaller, every new pixel the mean of those it covers.
fn smaller(rgba: &[u8], (w, h): (usize, usize), (nw, nh): (usize, usize)) -> Vec<u8> {
    let mut out = Vec::with_capacity(nw * nh * 4);
    let span = |i: usize, old: usize, new: usize| i * old / new..((i + 1) * old).div_ceil(new).min(old);
    for y in 0..nh {
        for x in 0..nw {
            let (mut sum, mut n) = ([0u32; 4], 0);
            for oy in span(y, h, nh) {
                for ox in span(x, w, nw) {
                    let p = &rgba[(oy * w + ox) * 4..][..4];
                    let a = u32::from(p[3]);
                    (0..3).for_each(|k| sum[k] += u32::from(p[k]) * a);
                    sum[3] += a;
                    n += 1;
                }
            }
            let a = sum[3].max(1);
            out.extend([sum[0] / a, sum[1] / a, sum[2] / a, sum[3] / n.max(1)].map(|v| v as u8));
        }
    }
    out
}

impl Ui {
    /// Picture `(set, image, grey)` as big as it is shown in a frame of this
    /// size.
    pub(super) fn small_pic(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        cache: &mut SpriteCache,
        gfx: &GfxFile,
        (set, i, grey): (u32, usize, bool),
        frame: [f32; 2],
    ) -> Option<SpriteRef> {
        let key = (set, i, grey, frame[0] as u32, frame[1] as u32);
        if let Some(s) = self.small_pics.get(&key) {
            return Some(*s);
        }
        let im = gfx.image_for(i, 0).ok()?;
        let (w, h) = (im.width as f32, im.height as f32);
        let k = (frame[0] / w).min(frame[1] / h).min(1.0);
        let size = (((w * k) as usize).max(1), ((h * k) as usize).max(1));
        let mut rgba = smaller(&im.rgba, (im.width as usize, im.height as usize), size);
        if grey {
            for p in rgba.chunks_mut(4) {
                let mean = p[..3].iter().map(|&c| u16::from(c)).sum::<u16>() / 3;
                p[..3].fill(mean as u8);
            }
        }
        let s = cache.atlas.add(device, queue, size.0 as u32, size.1 as u32, &rgba, [0.0, 0.0]);
        self.small_pics.insert(key, s);
        Some(s)
    }

    /// The pages for building are the tribe's from now on.
    fn dark_pages(&mut self) {
        let mut cells = self.dark_cells().into_iter();
        self.build_buttons.clear();
        for h in &HOUSES {
            self.building_names.insert(h.id, name(h.id));
            if let Some(k) = cells.next() {
                self.build_buttons.insert(k.id, h.id);
            }
        }
        self.dark = true;
    }

    /// The build buttons of the page in reading order.
    fn dark_cells(&self) -> Vec<Control> {
        let all = self.container(PAGE).map(|c| c.controls.clone()).unwrap_or_default();
        let mut cells: Vec<Control> = all.into_iter().filter(|k| k.kind == 3 && k.width == 64 && k.height == 50).collect();
        cells.sort_by_key(|k| (k.y / 16, k.x));
        cells
    }

    pub(super) fn fill_dark_houses(&mut self, g: &Game, player: u8, open: &[usize]) {
        if !self.dark {
            self.dark_pages();
        }
        for &(tab, page) in tables::SUB_TABS.iter().filter(|t| (PAGE + 1..=PAGE + 4).contains(&t.1)) {
            let ids: Vec<u16> = self
                .container(self.bar)
                .map(|c| c.controls.iter().filter(|k| self.tname(k.tooltip) == tab).map(|k| k.id).collect())
                .unwrap_or_default();
            for id in ids {
                self.set_hidden(self.bar, id, true);
            }
            if open.contains(&page) {
                self.open_page(PAGE);
            }
        }
        let Some(page) = self.container(PAGE).cloned().filter(|_| self.is_open(PAGE)) else { return };
        let mana = g.players.get(usize::from(player) - 1).map_or(0, |p| p.mana);
        let mut counts = std::collections::HashMap::<u16, (u32, u32)>::new();
        for e in g.entities.iter().filter(|e| e.alive && e.owner == player) {
            if let Kind::Building(b) = &e.kind {
                let n = counts.entry(b.btype).or_default();
                if b.site.is_some() { n.1 += 1 } else { n.0 += 1 }
            }
        }
        let hovered = self.hover.filter(|h| h.0 == PAGE).and_then(|h| self.build_buttons.get(&h.1).copied());
        for k in self.dark_cells() {
            // its counters stand outside of it, one above the other
            let side = |l: &&Control| l.kind == 4 && l.width == 30 && (l.x < k.x) == (k.x < 100) && (l.y as i32 - k.y as i32).abs() <= 24;
            let mut labels: Vec<Control> = page.controls.iter().filter(side).cloned().collect();
            labels.retain(|l| l.y >= k.y);
            labels.sort_by_key(|l| l.y);
            let house = self.build_buttons.get(&k.id).copied().and_then(set::house);
            self.set_hidden(PAGE, k.id, house.is_none());
            let n = house.map(|h| counts.get(&h.id).copied().unwrap_or_default());
            for (i, l) in labels.iter().enumerate() {
                let (done, sites) = n.unwrap_or_default();
                self.set_text(PAGE, l.id, if i == 0 { done.to_string() } else { format!("+{sites}") });
                self.set_hidden(PAGE, l.id, n.is_none() || (i > 0 && sites == 0));
            }
            let Some(h) = house else { continue };
            if let Some(s) = self.ctl(PAGE, k.id) {
                s.pic = Some(h.id);
                s.disabled = mana < h.mana;
                s.tip = Some(tr!("dark-price", name = &name(h.id), mana = h.mana));
                s.about = Some(about(h.id));
            }
        }
        // the price where the others have boards, stone and gold
        let mut icons: Vec<Control> =
            page.controls.iter().filter(|k| k.kind == 6 && k.width == 32 && k.y > 250).cloned().collect();
        icons.sort_by_key(|k| k.x);
        let price = hovered.or(self.selected_building).and_then(set::house).map_or(0, |h| h.mana);
        for (i, k) in icons.iter().enumerate() {
            let label = page.controls.iter().filter(|l| l.kind == 4 && l.y > 250 && l.x > k.x).min_by_key(|l| l.x).map(|l| l.id);
            self.set_hidden(PAGE, k.id, i > 0);
            if let Some(s) = self.ctl(PAGE, k.id) {
                s.image = Some((MANA_ICON, 0));
            }
            if let Some(l) = label {
                self.set_hidden(PAGE, l, true);
            }
        }
        if let Some(k) = icons.first() {
            let (x, y) = (f32::from(page.x) + f32::from(k.x) + 34.0, f32::from(page.y) + f32::from(k.y) + 8.0);
            let text = if price > 0 { format!("{price} / {mana}") } else { mana.to_string() };
            self.extras.push(Extra::label([x, y, 90.0, 18.0], text));
        }
    }

    /// What the houses of the tribe show in their panel `c`.
    pub(super) fn update_dark_house(&mut self, g: &Game, id: Id, c: usize) {
        let (Some(cont), Some(b)) = (self.container(c).cloned(), g.entities.building(id)) else { return };
        for k in cont.controls.iter().filter(|k| k.kind == 6 && k.width == 83 && k.height == 74) {
            if let Some(s) = self.ctl(c, k.id) {
                s.pic = Some(b.btype);
            }
        }
        // people who wait in the house: only the camp has any
        for k in cont.controls.iter().filter(|k| self.tname(k.tooltip) == "AO_GUI_CTB_SETTLERS_LEFT").cloned().collect::<Vec<_>>() {
            let on = b.btype == set::CAMP && b.site.is_none();
            self.set_hidden(c, k.id, !on);
            for l in labels_below(&cont, &k) {
                self.set_hidden(c, l.id, !on);
            }
        }
        // (below the row of signs of a site, and the farm's working area)
        let top = if b.site.is_some() || b.btype == set::FARM { 172.0 } else { 136.0 };
        let (x, mut y) = (f32::from(cont.x) + 14.0, f32::from(cont.y) + top);
        let mut line = |ui: &mut Ui, text: String| {
            ui.extras.push(Extra::label([x, y, 184.0, 18.0], text));
            y += 20.0;
        };
        let slaves = |max: usize| tr!("ui-dark-slaves", n = g.slaves_at(id).min(max), max = max);
        if b.site.is_some() {
            line(self, slaves(play::SITE_SLAVES));
            return;
        }
        match b.btype {
            set::FARM => {
                line(self, slaves(play::FARM_SLAVES));
                line(self, tr!("ui-dark-sphere", n = g.sphere_mana(id)));
                let filled = g.dark.farms.get(&id).map_or(0, |f| f.sphere);
                line(self, tr!("ui-dark-mushrooms", n = filled, max = SPHERE));
            }
            _ => {
                if let Some(kind) = g.dark_seat(id) {
                    self.dark_orders(g, id, kind, [x, y]);
                }
            }
        }
    }

    /// What temple and fortress make, and their garrison.
    fn dark_orders(&mut self, g: &Game, id: Id, btype: u16, [x, mut y]: [f32; 2]) {
        let player = self.player;
        let orders = g.dark_player_ref(player).map(|d| d.orders).unwrap_or_default();
        let mana = g.players.get(usize::from(player) - 1).map_or(0, |p| p.mana);
        self.extras.push(Extra::label([x, y, 184.0, 18.0], tr!("ui-dark-mana", n = mana)));
        y += 22.0;
        for (slot, key) in SLOTS.iter().enumerate() {
            let stype = ORDER_SLOTS[slot];
            if !play::made_in(stype, btype) {
                continue;
            }
            let now = orders[slot];
            let shown = if now >= ENDLESS { "\u{221e}".to_string() } else { now.to_string() };
            self.extras.push(Extra::label([x, y, 106.0, 16.0], format!("{}: {shown}", tr!(key))));
            let price = play::unit_price(stype).map_or(0, |p| p.0);
            self.extras.push(Extra::label([x + 8.0, y + 14.0, 98.0, 14.0], tr!("ui-dark-each", mana = price)));
            let set = |count: u8| vec![Command::DarkTempleOrder { player, slot: slot as u8, count }];
            let less = if now >= ENDLESS { ENDLESS - 1 } else { now.saturating_sub(1) };
            let more = if now >= ENDLESS { ENDLESS } else { (now + 1).min(ENDLESS - 1) };
            for (i, (t, v)) in [("-", less), ("+", more), ("\u{221e}", ENDLESS), ("0", 0)].into_iter().enumerate() {
                self.extras.push(Extra::button([x + 108.0 + i as f32 * 19.0, y + 3.0, 17.0, 20.0], t, set(v)));
            }
            y += 31.0;
        }
        // the soldiers inside
        let mut inside = [0u32; 2];
        for &s in g.mil.towers.get(&id).map_or(&[][..], |t| &t.slots) {
            match g.entities.settler(s).map(|s| warrior_type(s.stype)) {
                Some(wt::BOW) => inside[0] += 1,
                Some(_) => inside[1] += 1,
                None => {}
            }
        }
        y += 4.0;
        self.extras.push(Extra::label([x, y, 184.0, 18.0], tr!("ui-dark-garrison", bows = inside[0], swords = inside[1])));
        y += 20.0;
        for (i, (key, op)) in [("ui-dark-fill", TowerOp::Fill), ("ui-dark-empty", TowerOp::ReleaseAllButOne)].into_iter().enumerate() {
            let rect = [x + i as f32 * 93.0, y, 90.0, 20.0];
            self.extras.push(Extra::button(rect, tr!(key), vec![Command::TowerCommand { id, op }]));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::smaller;

    #[test]
    fn a_smaller_picture_is_the_mean() {
        let (white, none) = ([255, 255, 255, 255], [0, 0, 0, 0]);
        let four = [white, none, white, none].concat();
        // two by two: half covered, still white
        assert_eq!(smaller(&four, (2, 2), (1, 1)), [255, 255, 255, 127]);
        assert_eq!(smaller(&four, (2, 2), (2, 2)), four);
        assert_eq!(smaller(&[9; 7 * 5 * 4], (7, 5), (3, 2)).len(), 24);
    }
}
