//! Which sign of the accessories (graphics set 7) stands above a selected unit, as in the
//! original.

use wusel_game::military::{PRIEST, SQUAD_LEADER, level};
use wusel_game::vehicle::{is_ship, vt};

/// The brackets above settlers of a type: plain ones for soldiers of the first level and all
/// specialists, others for better soldiers, squad leaders and priests.
pub(super) fn settler(stype: u16) -> usize {
    match (stype, level(stype)) {
        (SQUAD_LEADER, _) => 95,
        (PRIEST, _) => 94,
        (_, 2) => 92,
        (_, 3) => 93,
        _ => 1,
    }
}

/// How much is gone of `max`, in `steps`: 0 = nothing.
pub(super) fn left(now: i32, max: i32, steps: i32) -> usize {
    let max = max.max(1);
    (steps - steps * now.clamp(0, max) / max) as usize
}

/// Brackets, ammunition and health of a vehicle. Carts, which nobody orders about, have only
/// the brackets, in blue.
pub(super) fn vehicle(vtype: u8, (hp, max): (i32, i32), ammo: Option<(i32, i32)>) -> (usize, Option<usize>, Option<usize>) {
    let (frame, shots, health) = match vtype {
        _ if is_ship(vtype) => (27, 76, 81),
        vt::WARMACHINE => (73, 60, 65),
        _ => (90, 60, 65),
    };
    let shown = is_ship(vtype) || vtype == vt::WARMACHINE;
    (frame, ammo.map(|(n, full)| shots + left(n, full, 4)), shown.then(|| health + left(hp, max, 7)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signs_as_in_the_original() {
        // geologist, pioneer, thief, saboteur, gardener, soldiers of the first level
        for stype in [49, 47, 48, 46, 50, 29, 32, 35, 38, 41, 61] {
            assert_eq!(settler(stype), 1, "{stype}");
        }
        assert_eq!([30, 33, 36, 39, 42, 62].map(settler), [92; 6]);
        assert_eq!([31, 34, 37, 40, 43, 63].map(settler), [93; 6]);
        assert_eq!([PRIEST, SQUAD_LEADER].map(settler), [94, 95]);
        // unhurt, one point gone, half, nearly dead
        assert_eq!([25, 24, 12, 3, 0].map(|hp| left(hp, 25, 7)), [0, 1, 4, 7, 7]);
        assert_eq!(vehicle(vt::WARMACHINE, (100, 100), Some((0, 20))), (73, Some(64), Some(65)));
        assert_eq!(vehicle(vt::WARSHIP, (125, 250), Some((20, 20))), (27, Some(76), Some(85)));
        assert_eq!(vehicle(vt::FERRY, (75, 75), None), (27, None, Some(81)));
        assert_eq!(vehicle(vt::CART, (1, 75), None), (90, None, None));
    }
}
