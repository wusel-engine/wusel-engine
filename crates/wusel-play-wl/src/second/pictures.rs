// SPDX-License-Identifier: GPL-3.0-or-later

//! What the windows of Settlers II show for the buildings, goods and people of Widelands: the pictures of Settlers II that
//! are most like them. Where two of a tribe would look alike, a small coloured sign tells them apart.

use std::collections::HashMap;
use wusel_formats_s2::{Image, content};
use wusel_formats_wl::model::{BuildingKind, BuildingSize, Data};
use wusel_ui_s2::{
    gpu::Pictures,
    kinds::{Building, Good, Job},
    look::{Look, Pic},
};
use wusel_view_wl::second::{equals, split};

/// What stands for a thing, and the sign of its own on it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Like<T> {
    pub like: T,
    /// The same thing as in Settlers II.
    pub same: bool,
    pub sign: Option<u8>,
}

/// By their numbers in the data of Widelands.
#[derive(Debug, Clone, Default)]
pub struct Likes {
    pub buildings: Vec<Like<content::Building>>,
    pub goods: Vec<Like<content::Good>>,
    pub jobs: Vec<Like<content::Job>>,
}

/// The nearest good of Settlers II for what it has nothing like, as [`equals::ware`] says.
fn nearest(ware: &str) -> content::Good {
    use content::Good as G;
    match ware {
        "scrap_iron" | "scrap_metal_mixed" => G::IronOre,
        "gold_dust" | "gold_thread" => G::Gold,
        "beer_strong" | "mead" => G::Beer,
        "fruit" | "honey" => G::Grapes,
        "cassavaroot" | "blackroot" | "cocoa_beans" | "reed" => G::Grain,
        "blackroot_flour" => G::Flour,
        "smoked_fish" => G::Fish,
        "meal" | "ration" | "snack" | "chocolate" | "honey_bread" => G::Ham,
        "stone_bowl" | "basket" | "buckets" => G::WaterEmpty,
        "ironwood" | "balsa" | "rubber" | "liana" => G::Wood,
        "marble" | "marble_column" | "quartz" | "diamond" | "brick" | "clay" | "grout" | "firestones" => G::Stones,
        "cloth" | "wool" | "rope" | "spider_silk" | "spidercloth" => G::Skins,
        "machete" => G::Scythe,
        "milking_tongs" => G::Tongs,
        "hook_pole" => G::RodAndLine,
        "chisel" | "needles" => G::Crucible,
        "shield_advanced" => G::ShieldRomans,
        n if n.starts_with("ax") => G::Axe,
        n if ["sword", "spear", "trident"].iter().any(|w| n.starts_with(w)) => G::Sword,
        n if ["armor", "helmet", "boots", "fur_garment", "tabard", "tunic", "vest", "protector", "warriors"].iter().any(|w| n.starts_with(w)) => G::Armor,
        // (of an add-on)
        _ => G::Stones,
    }
}

/// The nearest house of Settlers II for one of an add-on.
fn nearest_house(size: Option<BuildingSize>, kind: &BuildingKind) -> content::Building {
    use content::Building as B;
    match (kind, size) {
        (_, Some(BuildingSize::Mine)) => B::GraniteMine,
        (_, Some(BuildingSize::Port)) => B::Harbor,
        (BuildingKind::MilitarySite(_), Some(BuildingSize::Small)) => B::Barracks,
        (BuildingKind::MilitarySite(_), Some(BuildingSize::Medium)) => B::Watchtower,
        (BuildingKind::MilitarySite(_), _) => B::Fortress,
        (BuildingKind::Warehouse(_) | BuildingKind::Market { .. }, _) => B::Storehouse,
        (_, Some(BuildingSize::Small)) => B::Woodcutter,
        (_, Some(BuildingSize::Big)) => B::Farm,
        _ => B::Metalworks,
    }
}

impl Likes {
    pub fn new(data: &Data) -> Self {
        // How many of a tribe are like one thing so far. What is the same comes first and stays as it is.
        fn signs<T: Copy + PartialEq>(list: &mut [(Vec<usize>, Like<T>)]) -> Vec<Like<T>> {
            for i in 0..list.len() {
                if list[i].1.same {
                    continue;
                }
                let (tribes, this) = (list[i].0.clone(), list[i].1.like);
                let used: Vec<Option<u8>> = (0..list.len())
                    .filter(|&j| j != i && (list[j].1.same || j < i) && list[j].1.like == this && list[j].0.iter().any(|t| tribes.contains(t)))
                    .map(|j| list[j].1.sign)
                    .collect();
                list[i].1.sign = [None].into_iter().chain((0..SIGNS).map(Some)).find(|s| !used.contains(s)).unwrap_or(Some(SIGNS));
            }
            list.iter().map(|l| l.1).collect()
        }
        let tribe_of = |name: &str| data.tribes.iter().position(|t| t.name == name);
        let mut buildings: Vec<_> = (data.buildings.iter())
            .map(|b| {
                let (tribe, name) = split(data, &b.object.name);
                let equal = equals::building(tribe, name);
                let same = matches!(equal, equals::Equal::Same(_)) && !super::names::keeps_name(name);
                let like = equal.thing().map_or_else(|| nearest_house(b.size, &b.kind), |h| h.like);
                (tribe_of(tribe).into_iter().collect(), Like { like, same, sign: None })
            })
            .collect();
        let of_ware = |n: usize| -> Vec<usize> { (0..data.tribes.len()).filter(|&t| data.tribes[t].wares.iter().flatten().any(|w| w.ware.index() == n)).collect() };
        let mut goods: Vec<_> = (data.wares.iter().enumerate())
            .map(|(n, w)| {
                let equal = equals::ware(&w.object.name);
                let same = matches!(equal, equals::Equal::Same(_));
                (of_ware(n), Like { like: equal.thing().unwrap_or_else(|| nearest(&w.object.name)), same, sign: None })
            })
            .collect();
        let mut jobs: Vec<_> = (data.workers.iter())
            .map(|w| {
                let (tribe, name) = split(data, &w.object.name);
                let equal = equals::worker(name);
                let same = matches!(equal, equals::Equal::Same(_));
                let like = match equal.thing() {
                    Some(equals::Who::Worker(job)) => job,
                    Some(equals::Who::Soldier) => content::Job::Private,
                    _ => content::Job::Helper,
                };
                (tribe_of(tribe).into_iter().collect(), Like { like, same, sign: None })
            })
            .collect();
        Self { buildings: signs(&mut buildings), goods: signs(&mut goods), jobs: signs(&mut jobs) }
    }

    /// The picture of Settlers II that is shown, and the sign on it.
    pub fn of(&self, pic: Pic) -> (Pic, Option<u8>) {
        fn get<T: Copy>(list: &[Like<T>], n: Option<u16>) -> Option<Like<T>> {
            list.get(usize::from(n?)).copied()
        }
        match pic {
            Pic::Icon(nation, b) => get(&self.buildings, b.other()).map(|l| (Pic::Icon(nation, l.like.into()), l.sign)),
            Pic::House(nation, b) => get(&self.buildings, b.other()).map(|l| (Pic::House(nation, l.like.into()), None)),
            Pic::HouseShadow(nation, b) => get(&self.buildings, b.other()).map(|l| (Pic::HouseShadow(nation, l.like.into()), None)),
            Pic::Good(g) => get(&self.goods, g.other()).map(|l| (Pic::good(l.like.into()), l.sign)),
            Pic::Job(j) => get(&self.jobs, j.other()).map(|l| (Pic::job(l.like.into()), l.sign)),
            Pic::Person { nation, job, colored } => get(&self.jobs, job.other()).map(|l| {
                let like = if content::Job::EXTRA.contains(&l.like) { content::Job::Helper } else { l.like };
                (Pic::Person { nation, job: like.into(), colored }, None)
            }),
            _ => None,
        }
        .unwrap_or((pic, None))
    }

    /// The windows have to know how large they are.
    pub fn measure(&self, look: &mut Look, nations: &[content::Nation]) {
        let number = |n: usize| n as u16;
        let mut pics: Vec<Pic> = (0..self.goods.len()).map(|n| Pic::Good(Good::Other(number(n)))).collect();
        pics.extend((0..self.jobs.len()).map(|n| Pic::Job(Job::Other(number(n)))));
        for &nation in nations {
            for b in (0..self.buildings.len()).map(|n| Building::Other(number(n))) {
                pics.extend([Pic::Icon(nation, b), Pic::House(nation, b), Pic::HouseShadow(nation, b)]);
            }
            for job in (0..self.jobs.len()).map(|n| Job::Other(number(n))) {
                pics.extend([false, true].map(|colored| Pic::Person { nation, job, colored }));
            }
        }
        let sizes: HashMap<Pic, _> = pics.into_iter().filter_map(|pic| Some((pic, *look.sizes.get(&self.of(pic).0)?))).collect();
        look.sizes.extend(sizes);
    }
}

/// How many signs there are: eight colours, each as a square, a bar and a post.
const SIGNS: u8 = 24;

/// Draws a sign into the lower right corner.
fn sign(image: &mut Image, n: u8) {
    const COLORS: [[u8; 3]; 8] = [[226, 60, 44], [64, 120, 232], [240, 200, 40], [60, 180, 80], [240, 240, 240], [232, 128, 32], [176, 80, 208], [60, 200, 208]];
    let color = COLORS[usize::from(n % 8)];
    let (w, h) = [(4, 4), (7, 3), (3, 7)][usize::from(n / 8 % 3)];
    let (right, below) = (image.width as i32, image.height as i32);
    for y in below - h - 2..below {
        for x in right - w - 2..right {
            if x < 0 || y < 0 {
                continue;
            }
            let edge = x == right - 1 || y == below - 1 || x == right - w - 2 || y == below - h - 2;
            let [r, g, b] = if edge { [24, 20, 16] } else { color };
            let at = (y as usize * image.width as usize + x as usize) * 4;
            if let Some(pixel) = image.rgba.get_mut(at..at + 4) {
                pixel.copy_from_slice(&[r, g, b, 255]);
            }
        }
    }
}

/// The pictures of Settlers II for a match of Widelands.
pub struct Mixed<P> {
    pub art: P,
    pub likes: Likes,
}

impl<P: Pictures> Pictures for Mixed<P> {
    fn image(&self, pic: Pic, bright: bool) -> Option<Image> {
        let (like, mark) = self.likes.of(pic);
        let mut image = self.art.image(like, bright)?;
        if let Some(n) = mark {
            sign(&mut image, n);
        }
        Some(image)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn likes() -> Likes {
        let like = |like, sign| Like { like, same: sign == None, sign };
        Likes {
            buildings: vec![Like { like: content::Building::Woodcutter, same: true, sign: None }],
            goods: vec![like(content::Good::Axe, None), like(content::Good::Axe, Some(0))],
            jobs: vec![Like { like: content::Job::CharBurner, same: true, sign: None }],
        }
    }

    /// Nothing that only the match knows is asked of the pictures of Settlers II.
    #[test]
    fn every_picture_is_one_of_the_second_game() {
        struct Asked;
        impl Pictures for Asked {
            fn image(&self, pic: Pic, _: bool) -> Option<Image> {
                let other = match pic {
                    Pic::Icon(_, b) | Pic::House(_, b) | Pic::HouseShadow(_, b) => b.other(),
                    Pic::Good(g) => g.other(),
                    Pic::Job(j) | Pic::Person { job: j, .. } => j.other(),
                    _ => None,
                };
                assert_eq!(other, None);
                Some(Image { width: 16, height: 16, origin_x: 0, origin_y: 0, rgba: vec![0; 16 * 16 * 4] })
            }
        }
        let mixed = Mixed { art: Asked, likes: likes() };
        let nation = content::Nation::Romans;
        let plain = mixed.image(Pic::Good(Good::Other(0)), false).unwrap();
        let marked = mixed.image(Pic::Good(Good::Other(1)), false).unwrap();
        assert_ne!(plain.rgba, marked.rgba);
        for pic in [Pic::Icon(nation, Building::Other(0)), Pic::House(nation, Building::Other(0)), Pic::Job(Job::Other(0)), Pic::Person { nation, job: Job::Other(0), colored: true }] {
            assert!(mixed.image(pic, false).is_some());
        }
    }

    #[test]
    fn a_sign_fits_into_any_picture() {
        for n in 0..=SIGNS {
            let mut image = Image { width: 2, height: 3, origin_x: 0, origin_y: 0, rgba: vec![0; 24] };
            sign(&mut image, n);
        }
    }
}
