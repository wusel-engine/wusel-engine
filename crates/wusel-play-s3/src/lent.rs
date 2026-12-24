// SPDX-License-Identifier: GPL-3.0-or-later

//! Pictures for the panel of a player whose things look like another tribe's: the pages show
//! the same buildings, settlers and goods as the map.

use std::sync::Arc;
use wusel_formats_s3::contents::{Action, Direction, Good, Settler};
use wusel_formats_s3::picture::Picture;
use wusel_ui_s3::art::Lender;
use wusel_ui_s3::look::Thing;
use wusel_view_s3::compose::{fitted, on_button};
use wusel_view_s3::look::{BuildingInfo, Group, Look, Parts, SettlerInfo};

/// Which of the looks that a player has shows the thing.
pub fn group(thing: Thing) -> Group {
    match thing {
        Thing::House(..) | Thing::HouseButton(..) => Group::Buildings,
        Thing::Settler(..) => Group::Settlers,
        Thing::Good(_) => Group::Goods,
    }
}

/// `looks`: by their numbers. The first one has a picture of everything.
pub fn lender(looks: Vec<Arc<dyn Look>>) -> Lender {
    Box::new(move |number, thing, width, height| {
        let own = looks.get(number as usize).into_iter().chain(looks.first());
        own.filter_map(|look| picture(&**look, thing, width, height)).next()
    })
}

fn picture(look: &dyn Look, thing: Thing, width: u32, height: u32) -> Option<Picture> {
    let mut parts = Parts::default();
    let (shown, color) = match thing {
        Thing::House(kind, people, color) | Thing::HouseButton(kind, people, color) => {
            (look.building(&BuildingInfo::new(kind, people), Default::default(), &mut parts), color)
        }
        Thing::Settler(kind, people, color) => {
            let animal = matches!(kind, Settler::Donkey);
            let direction = if animal { Direction::West } else { Direction::SouthWest };
            let info = SettlerInfo { kind, people, action: Action::NoAction, direction, good: Good::NoMaterial, progress: 0.0 };
            (look.settler(&info, &mut parts), color)
        }
        Thing::Good(good) => (look.stack(good, 1, &mut parts), [255; 3]),
    };
    let make = if matches!(thing, Thing::HouseButton(..)) { on_button } else { fitted };
    shown.then(|| make(look, &parts, color, width, height)).flatten()
}
