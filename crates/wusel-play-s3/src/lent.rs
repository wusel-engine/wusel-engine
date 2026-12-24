// SPDX-License-Identifier: GPL-3.0-or-later

//! Pictures for the panel of a player whose things look like another tribe's: the pages show
//! the same buildings, settlers and goods as the map.

use std::sync::Arc;
use wusel_formats_s3::contents::{Action, Direction, Good, Settler};
use wusel_formats_s3::picture::Picture;
use wusel_ui_s3::art::Lender;
use wusel_ui_s3::look::Thing;
use wusel_view_s3::compose::{fitted, miracle, on_button};
use wusel_view_s3::look::{BuildingInfo, Group, Look, Parts, SettlerInfo};

/// Which of the looks that a player has shows the thing.
pub fn group(thing: Thing) -> Group {
    match thing {
        Thing::House(..) | Thing::HouseButton(..) => Group::Buildings,
        Thing::Settler(..) => Group::Settlers,
        Thing::Good(_) | Thing::Ammunition(..) | Thing::Miracle(_) => Group::Goods,
    }
}

/// `looks`: by their numbers. The first one has a picture of everything.
pub fn lender(looks: Vec<Arc<dyn Look>>) -> Lender {
    Arc::new(move |number, thing, width, height| {
        let own = looks.get(number as usize).into_iter().chain(looks.first());
        own.filter_map(|look| picture(&**look, thing, width, height)).next()
    })
}

fn good_or_pile(look: &dyn Look, good: Good, height: u32, pressed: bool, parts: &mut Parts) -> bool {
    look.icon(good, height, pressed, parts) || {
        parts.clear();
        look.stack(good, 1, parts)
    }
}

fn picture(look: &dyn Look, thing: Thing, width: u32, height: u32) -> Option<Picture> {
    let mut parts = Parts::default();
    let (shown, color) = match thing {
        // The same whatever the player looks like.
        Thing::Miracle(name) => return miracle(name, height),
        Thing::House(kind, people, color) | Thing::HouseButton(kind, people, color) => {
            (look.building(&BuildingInfo::new(kind, people), Default::default(), &mut parts), color)
        }
        Thing::Settler(kind, people, color) => {
            let animal = matches!(kind, Settler::Donkey);
            let direction = if animal { Direction::West } else { Direction::SouthWest };
            let info = SettlerInfo { kind, people, action: Action::NoAction, direction, good: Good::NoMaterial, progress: 0.0 };
            (look.settler(&info, &mut parts), color)
        }
        Thing::Good(good) => (good_or_pile(look, good, height, false, &mut parts), [255; 3]),
        Thing::Ammunition(good, pressed) => (good_or_pile(look, good, height, pressed, &mut parts), [255; 3]),
    };
    let make = if matches!(thing, Thing::HouseButton(..)) { on_button } else { fitted };
    shown.then(|| make(look, &parts, color, width, height)).flatten()
}

#[cfg(test)]
mod tests {
    use super::*;
    use wusel_ui_s3::guest::Guest;
    use wusel_ui_s3::kinds::Miracle;

    /// No miracle of a tribe of Settlers IV shows the button of another one.
    #[test]
    fn every_miracle_has_its_own_button() {
        let mut seen = Vec::new();
        for guest in Guest::ALL {
            for m in Miracle::all(guest.like(), Some(guest)) {
                let Some(name) = m.own() else { continue };
                for (w, h) in [(36, 24), (48, 32), (60, 40)] {
                    let button = miracle(name, h).unwrap_or_else(|| panic!("{name}: another's button"));
                    assert_eq!((button.width, button.height), (w, h), "{name}");
                    seen.push((name, button.rgba));
                }
            }
        }
        for (i, a) in seen.iter().enumerate() {
            assert!(seen[..i].iter().all(|b| a.0 == b.0 || a.1 != b.1), "{}", a.0);
        }
        seen.sort();
        seen.dedup();
        assert_eq!(seen.len(), 11 * 3);
    }
}
