//! Names of what only the engine's own tribes have (`wusel_game::folk`): the
//! game's texts do not know these goods, buildings and people.

use wusel_game::ids::{building as b, good as g};

pub(super) fn building(btype: u16) -> Option<String> {
    Some(match btype {
        b::BREWERY => tr!("own-brewery"),
        _ => return None,
    })
}

pub(super) fn good(good: u8) -> Option<String> {
    Some(match good {
        g::BEER => tr!("own-beer"),
        g::SLING => tr!("own-sling"),
        _ => return None,
    })
}
