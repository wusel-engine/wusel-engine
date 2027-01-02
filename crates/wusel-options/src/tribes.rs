// SPDX-License-Identifier: GPL-3.0-or-later

//! Whom people may play in a match of Settlers IV: the option `tribes` has a bit for each tribe, by its
//! number there. 0 to 2 and 4 are its own, 3 is the Dark Tribe, 5 to 8 are those of Settlers III. Every new match
//! begins with its own four; its host allows others, or excludes some.

/// The option.
pub const KEY: &str = "tribes";
/// The four of Settlers IV.
pub const OWN: i32 = 0b1_0111;
pub const DARK: i32 = 1 << 3;
/// Those of Settlers III.
pub const OF_THREE: i32 = 0b1_1110_0000;
pub const ALL: i32 = OWN | DARK | OF_THREE;

/// The switches there were before, one for the Dark Tribe and one for those of Settlers III.
const DARK_BEFORE: &str = "dark_tribe";
const MORE_BEFORE: &str = "more_tribes";

/// The tribes of a match with these rules, a bit for each. There is always somebody to play besides the Dark Tribe, of
/// which a team has only one.
pub fn allowed(rules: &[(String, i32)]) -> i32 {
    match crate::value_in(rules, KEY) & ALL {
        0 => OWN,
        DARK => OWN | DARK,
        all => all,
    }
}

/// What the switches of an older release allowed.
pub(crate) fn before(rules: &[(String, i32)]) -> i32 {
    let on = |key: &str, more: i32| if rules.iter().any(|(k, v)| k == key && *v != 0) { more } else { 0 };
    OWN | on(DARK_BEFORE, DARK) | on(MORE_BEFORE, OF_THREE)
}

/// This was an option of its own in an older release, and [`crate::renew_rules`] knows what it means today.
pub fn was_option(key: &str) -> bool {
    key == DARK_BEFORE
}

/// Rules of an older release say it as those of today. (The switch for the tribes of Settlers III stays: in a match of that
/// game it allows those of Settlers IV.)
pub(crate) fn renew(rules: &mut Vec<(String, i32)>) {
    if !rules.iter().any(|r| r.0 == DARK_BEFORE) {
        return;
    }
    let all = before(rules);
    rules.retain(|r| r.0 != DARK_BEFORE);
    if !rules.iter().any(|r| r.0 == KEY) {
        rules.push((KEY.into(), if all == OWN { 0 } else { all }));
    }
}
