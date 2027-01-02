// SPDX-License-Identifier: GPL-3.0-or-later

//! All settings of a map, as data: an interface can build its page from
//! [`about`], and recipes are read and written by this table.
//!
//! Rules for changing it, because of the codes people have shared:
//!
//! - An id, once released, stays for ever. If one has to change, the old one
//!   goes into [`crate::recipe::RENAMES`]. The same for the words of a choice.
//! - A new setting gets a `before`: the value with which maps look as they did
//!   when the setting did not exist. Codes without it get that value.
//! - Defaults, limits and texts may change at any time.

use wusel_map::doc::Game;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Value {
    Word(String),
    Number(i32),
    Switch(bool),
}

impl std::fmt::Display for Value {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            Value::Word(w) => f.write_str(w),
            Value::Number(n) => write!(f, "{n}"),
            Value::Switch(on) => f.write_str(if *on { "yes" } else { "no" }),
        }
    }
}

impl From<&str> for Value {
    fn from(w: &str) -> Self {
        Value::Word(w.to_owned())
    }
}

impl From<i32> for Value {
    fn from(n: i32) -> Self {
        Value::Number(n)
    }
}

impl From<bool> for Value {
    fn from(on: bool) -> Self {
        Value::Switch(on)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Kind {
    /// One of these: (id, English text). `usual` are the ones "surprise me"
    /// takes.
    Choice { options: Vec<(&'static str, &'static str)>, usual: Vec<&'static str> },
    /// From `min` to `max`; "surprise me" stays between the `usual` two.
    Amount { min: i32, max: i32, step: i32, usual: (i32, i32) },
    Switch,
}

#[derive(Debug, Clone, PartialEq, Eq, Copy, PartialOrd, Ord)]
pub enum Group {
    Map,
    Players,
    Land,
    Mountains,
    Ground,
    Nature,
    Ores,
    Extras,
    Fairness,
}

impl Group {
    pub const ALL: [Group; 9] = [
        Group::Map, Group::Players, Group::Land, Group::Mountains, Group::Ground, Group::Nature, Group::Ores,
        Group::Extras, Group::Fairness,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Group::Map => "map",
            Group::Players => "players",
            Group::Land => "land",
            Group::Mountains => "mountains",
            Group::Ground => "ground",
            Group::Nature => "nature",
            Group::Ores => "ores",
            Group::Extras => "extras",
            Group::Fairness => "fairness",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Setting {
    pub id: &'static str,
    pub group: Group,
    pub kind: Kind,
    pub default: Value,
    /// The value that behaves as if the setting did not exist, for codes
    /// from before its time.
    pub before: Value,
    /// Short English text.
    pub text: &'static str,
    /// Whether "surprise me" leaves it alone unless it is unlocked.
    pub locked: bool,
}

impl Setting {
    /// The nearest possible value; `None` if it is of another kind or an
    /// unknown choice.
    pub fn fit(&self, value: &Value) -> Option<Value> {
        match (&self.kind, value) {
            (Kind::Choice { options, .. }, Value::Word(w)) => {
                options.iter().any(|o| o.0 == w).then(|| value.clone())
            }
            (Kind::Amount { min, max, step, .. }, Value::Number(n)) => {
                let n = (*n).clamp(*min, *max) - min;
                Some(Value::Number(min + (n + step / 2) / step * step).min_of(*max))
            }
            (Kind::Switch, Value::Switch(_)) => Some(value.clone()),
            _ => None,
        }
    }

    /// Reads what a person typed.
    pub fn parse(&self, text: &str) -> Option<Value> {
        let text = text.trim();
        let value = match &self.kind {
            Kind::Choice { .. } => Value::from(text),
            Kind::Amount { .. } => Value::Number(text.parse().ok()?),
            Kind::Switch => Value::Switch(match text {
                "yes" | "on" | "true" | "1" => true,
                "no" | "off" | "false" | "0" => false,
                _ => return None,
            }),
        };
        self.fit(&value)
    }
}

impl Value {
    fn min_of(self, most: i32) -> Value {
        match self {
            Value::Number(n) => Value::Number(n.min(most)),
            v => v,
        }
    }
}

/// Games there are maps for.
pub const GAMES: [Game; 5] = [Game::S1, Game::S2, Game::S3, Game::S4, Game::Widelands];

/// The style of a world that Settlers I itself makes from a number, see [`crate::Recipe::world`].
/// Only its size matters then.
pub const WORLD: &str = "world";
/// The settings that such a world has.
pub const OF_WORLD: [&str; 4] = ["style", "world_size", "tiles_across", "tiles_down"];

/// Whether a setting does anything: such a world has few, and only it has a size of its own.
pub fn matters(id: &str, is_world: bool) -> bool {
    if is_world { OF_WORLD.contains(&id) } else { id != "world_size" }
}

/// Points along a side of the largest maps.
pub fn largest(game: Game) -> i32 {
    wusel_map::memory::longest_side(game).into()
}

/// Up to here a map does not grow by itself, and nobody has to think about memory: as large as those
/// of the original games, or a little larger.
pub fn usual_largest(game: Game) -> i32 {
    wusel_map::memory::usual_side(game).into()
}

pub const SYMMETRIES: [(&str, &str); 15] = [
    ("none", "None"),
    ("auto", "Fits the players"),
    ("copies", "Same start areas"),
    ("diagonal", "One diagonal"),
    ("antidiagonal", "The other diagonal"),
    ("both_diagonals", "Both diagonals"),
    ("half_turn", "Half a turn"),
    ("left_right", "Left and right"),
    ("up_down", "Top and bottom"),
    ("four_mirrors", "Both ways"),
    ("repeat_across", "Twice, side by side"),
    ("repeat_down", "Twice, below each other"),
    ("repeat_both", "Four equal parts"),
    ("eight", "Eight parts"),
    ("third_turns", "Thirds of a turn"),
];
const SIXTH: (&str, &str) = ("sixth_turns", "Sixths of a turn");

/// Goods at the start that no file of a map knows: the map has few then, and only a match on it that is arranged right after
/// it was made begins with less.
pub const OF_A_MATCH: [&str; 2] = ["minimal", "minimal_plus"];

/// How often the made land lies side by side and below each other. As many
/// as there can be players: a copy without any would be of no use.
fn tiles(game: Game) -> Vec<Setting> {
    let most = wusel_map::doc::MAX_PLAYERS as i32;
    let times = |id, text| Setting {
        id, group: Group::Map, kind: Kind::Amount { min: 1, max: most, step: 1, usual: (1, 1) },
        default: 1.into(), before: 1.into(), text, locked: true,
    };
    let mut out = vec![times("tiles_across", "Exact copies of the land side by side"), times("tiles_down", "Exact copies of the land below each other")];
    if wusel_map::repeat::Repeat::can_mirror(game) {
        out.push(Setting {
            id: "tiles_mirrored", group: Group::Map, kind: Kind::Switch,
            default: false.into(), before: false.into(), text: "Every other copy is a mirror image", locked: true,
        });
    }
    out
}

/// All settings a game has, in the order to show them.
#[rustfmt::skip]
pub fn about(game: Game) -> Vec<Setting> {
    let (s1, s2, s3, s4, wl) =
        (game == Game::S1, game == Game::S2, game == Game::S3, game == Game::S4, game == Game::Widelands);
    let rings = s3 || s4;
    // their points are few and far between
    let small = !rings;
    let mut out: Vec<Setting> = Vec::new();
    let mut add = |id, group, kind, default: Value, text| {
        // all of these exist since the first version
        out.push(Setting { id, group, kind, before: default.clone(), default, text, locked: false });
    };
    let amount = |min, max, usual| Kind::Amount { min, max, step: 1, usual };
    let choice = |options: &[(&'static str, &'static str)], usual: &[&'static str]| {
        Kind::Choice { options: options.to_vec(), usual: usual.to_vec() }
    };

    use Group::*;
    let sizes = match game {
        Game::S1 | Game::S2 => (32, largest(game), 8),
        // (what its own editor offers)
        Game::Widelands => (64, largest(game), 16),
        _ => (128, largest(game), 16),
    };
    add("size", Map, Kind::Amount { min: sizes.0, max: sizes.1, step: sizes.2, usual: if small { (96, 192) } else { (384, 768) } },
        if small { 128 } else { 512 }.into(), "Points from left to right (and from top to bottom)");
    if small {
        add("height", Map, Kind::Amount { min: 0, max: sizes.1, step: sizes.2, usual: (0, 0) }, 0.into(), "Rows of the map; 0 = as many as it is wide");
    }
    let mut all: Vec<(&'static str, &'static str)> = SYMMETRIES.to_vec();
    all.push(SIXTH);
    all.retain(|(id, _)| match *id {
        "diagonal" | "antidiagonal" | "both_diagonals" => rings || s1,
        "left_right" | "up_down" | "four_mirrors" | "eight" => s2 || wl,
        "repeat_across" | "repeat_down" | "repeat_both" => small,
        _ => true,
    });
    add("symmetry", Map, choice(&all, &["none"]), "none".into(), "Exactly equal parts of the map");
    let mut styles = vec![
        ("continent", "One continent in the sea"),
        ("islands", "An island for each player"),
        ("shared_islands", "Islands for two or a team"),
        ("lakes", "Land with lakes"),
        ("rivers", "Land cut by wide rivers"),
        ("inland_sea", "Land around a sea"),
        ("pangaea", "One large land with long mountains"),
        ("valleys", "Valleys between mountains"),
        ("archipelago", "Many islands of all sizes"),
        ("fjords", "Land with deep inlets"),
        ("plateau", "High plains on several levels"),
        ("original", "Like a map that came with the game"),
    ];
    if s1 {
        styles.push((WORLD, "The game's own world of a number"));
    }
    add("style", Map, choice(&styles, &["continent", "islands", "shared_islands", "lakes", "rivers", "inland_sea", "pangaea", "valleys", "archipelago", "fjords", "plateau"]),
        "continent".into(), "What the land looks like");
    let themes: &[(&'static str, &'static str)] = match game {
        Game::S1 => &[],
        Game::S2 => &[("greenland", "Greenland"), ("wasteland", "Wasteland"), ("winter", "Winter world")],
        Game::Widelands => &[("summer", "Summer"), ("wasteland", "Wasteland"), ("winter", "Winter world"), ("desert", "Desert")],
        _ => &[("temperate", "Temperate"), ("north", "Cold north: snow and firs"), ("south", "Hot south: deserts and palms"), ("wet", "Wet: swamps and rivers")],
    };
    if let Some(first) = themes.first() {
        add("theme", Map, choice(themes, &themes.iter().map(|t| t.0).collect::<Vec<_>>()), first.0.into(), "Landscape or climate");
    }
    if small {
        add("border", Map, choice(&[("open", "None: the map goes round"), ("sea", "Sea"), ("mountains", "Mountains nobody can cross")], &["open", "sea"]),
            "open".into(), "What lies at the edge of the map");
    } else {
        add("edge", Map, amount(9, 64, (10, 30)), 16.into(), "Width of the sea at the edge of the map");
    }

    let most = wusel_map::doc::MAX_PLAYERS as i32;
    add("players", Players, amount(1, most, (2, 6)), 4.into(), "Number of players");
    add("teams", Players, amount(0, most, (0, 0)), 0.into(), "Number of teams; 0 = everybody alone");
    add("team_layout", Players, choice(&[("together", "Side by side"), ("opposite", "Far apart"), ("mixed", "By chance"), ("west_east", "West against east")],
        &["together", "opposite", "mixed"]),
        "together".into(), "Where the players of a team begin");
    add("layout", Players, choice(&[("spread", "Spread over the map"), ("ring", "In a ring"), ("line", "In a line"), ("free", "By chance")], &["spread", "ring"]),
        "spread".into(), "Where players begin");
    add("distance", Players, amount(30, 100, (70, 100)), 90.into(), "Distance between the starts, in percent of the largest possible");
    add("start_area", Players, if small { amount(5, 24, (8, 14)) } else { amount(16, 80, (24, 45)) }, if small { 10 } else { 30 }.into(), "Steps of open land around every start");
    let mut goods = vec![("default", "Usual"), ("minimal", "Minimal"), ("minimal_plus", "Minimal, with a small reserve"), ("few", "Few"), ("medium", "Medium"), ("many", "Many")];
    // (Widelands has starts of its own)
    goods.retain(|(id, _)| !wl || !OF_A_MATCH.contains(id));
    add("start_goods", Players, choice(&goods, &["default"]),
        "default".into(), "Goods and settlers to begin with");

    let half = |usual| amount(0, 100, usual);
    add("water", Land, half((30, 70)), 50.into(), "Amount of water; 50 = usual for the style");
    add("coast", Land, half((20, 80)), 50.into(), "How rough coasts are");
    add("scale", Land, half((30, 70)), 50.into(), "Size of bays, lakes and other shapes of the land");
    add("islands", Land, amount(0, 24, (0, 8)), 0.into(), "Small islands nobody begins on");
    add("island_size", Land, half((20, 70)), 40.into(), "Size of the small islands");
    add("lakes", Land, half((0, 50)), 15.into(), "Lakes on the land");
    // (in Settlers I a river lies as low as the sea)
    add("rivers", Land, half(if s1 { (0, 15) } else if small { (0, 40) } else { (20, 80) }), if s1 { 0 } else if small { 10 } else { 50 }.into(), "Number of rivers");
    if small {
        add("fords", Land, half((30, 100)), 60.into(), "How often rivers can be crossed");
    }
    add("connected", Land, choice(&[("auto", "As the style says"), ("yes", "All starts by land"), ("teams", "Only teams by land"), ("no", "Water between all starts")], &["auto"]),
        "auto".into(), "Which starts are connected by land");
    add("frontier", Land, choice(&[("open", "Nothing"), ("mountains", "Mountains"), ("water", "Water")], &["open", "open", "mountains", "water"]),
        "open".into(), "What lies between neighbours");
    add("passes", Land, amount(0, 3, (1, 3)), 1.into(), "Ways through between two neighbours");
    add("pass_width", Land, if small { amount(3, 30, (4, 12)) } else { amount(6, 80, (10, 30)) }, if small { 7 } else { 18 }.into(), "Width of the ways through");
    add("middle", Land, choice(&[("nothing", "Nothing special"), ("mountain", "A mountain with all ores"), ("gold", "A mountain full of gold"), ("lake", "A lake"), ("treasure", "A treasure"),
        ("hill", "A hill to fight for")], &["nothing", "nothing", "mountain", "gold", "lake", "treasure", "hill"]), "nothing".into(), "What lies in the middle of the map");

    add("mountains", Mountains, half((30, 70)), 50.into(), "Amount of mountains; 50 = usual for the style");
    add("mountain_size", Mountains, half((25, 75)), 50.into(), "Few large mountains or many small ones");
    add("ridges", Mountains, half((0, 80)), 30.into(), "Round mountains or long chains");
    add("mountain_height", Mountains, half((30, 75)), 50.into(), "Height of the mountains");
    add("hills", Mountains, half((20, 75)), 45.into(), "Hills in the open country");
    add("start_flat", Mountains, half((40, 90)), 65.into(), "How flat the land around the starts is");
    add("snow", Mountains, half((10, 70)), 40.into(), "Snow on the mountains");

    add("desert", Ground, half((0, 50)), if s2 { 25 } else { 20 }.into(), "Deserts");
    if !s1 {
        add("swamp", Ground, half((0, 35)), 10.into(), "Swamps");
    }
    if rings {
        add("mud", Ground, half((0, 30)), 5.into(), "Mud");
    }
    if s4 {
        add("dry_grass", Ground, half((0, 40)), 10.into(), "Dry grass");
        add("dark", Ground, half((0, 0)), 0.into(), "Land of the Dark Tribe, far away from the starts");
    }
    if s2 || wl {
        add("lava", Ground, half((0, 15)), 0.into(), "Lava in the mountains");
        add("variety", Ground, half((30, 80)), 50.into(), "How much the meadows change");
    }

    add("forest", Nature, half((25, 75)), 50.into(), "Number of trees");
    add("forest_clump", Nature, half((35, 90)), 65.into(), "Single trees or dense forests");
    let woods = [("auto", "As the climate says"), ("mixed", "All kinds"), ("broad", "Broad-leaved trees"), ("firs", "Firs"), ("palms", "Palms")];
    // nobody fells the palms of Settlers I
    let woods = if s1 { &woods[..4] } else { &woods };
    add("trees", Nature, choice(woods, &["auto"]),
        "auto".into(), "Kinds of trees");
    add("stone", Nature, half((30, 70)), 50.into(), "Stone to cut");
    add("fish", Nature, half((25, 75)), 50.into(), "Fish");
    if s2 || wl {
        add("animals", Nature, half((25, 75)), 50.into(), "Game animals");
    }
    add("decoration", Nature, half((30, 80)), 50.into(), "Bushes, flowers, small stones and the like");

    let share = |usual| amount(0, 100, usual);
    add("coal", Ores, share((30, 55)), if small { 50 } else { 45 }.into(), "Coal, in parts of all ores");
    add("iron", Ores, share((15, 35)), 25.into(), "Iron, in parts of all ores");
    add("gold", Ores, share((5, 25)), if s3 { 10 } else { 14 }.into(), "Gold, in parts of all ores");
    if !s3 {
        add("granite", Ores, share((3, 18)), if small { 8 } else { 14 }.into(), "Granite, in parts of all ores");
    }
    if rings {
        add("sulfur", Ores, share((0, 12)), 6.into(), "Sulphur, in parts of all ores");
    }
    if s3 {
        add("gems", Ores, share((0, 10)), 5.into(), "Gems, in parts of all ores");
    }
    add("ore_cover", Ores, amount(0, 100, (40, 90)), if small { 85 } else { 50 }.into(), "How much of the mountains holds ore, in percent");
    add("richness", Ores, half((30, 75)), 50.into(), "How much ore lies at one place");
    add("vein_size", Ores, half((30, 80)), 50.into(), "Many small or few large veins");
    add("near_start", Ores, half((30, 75)), 60.into(), "Whether riches lie near the starts or in the contested middle");

    add("start_kit", Extras, Kind::Switch, true.into(), "A mountain, forest, stones and water near every start");
    if !s1 {
        add("harbours", Extras, amount(0, 8, (0, 4)), if small { 2 } else { 1 }.into(), "Places for harbours, for every start that lies at the sea");
    }
    if rings {
        add("treasures", Extras, amount(0, 24, (0, 6)), 0.into(), "Piles of goods to be found, on small islands first");
    }

    add("balance", Fairness, choice(&[("off", "Nothing"), ("report", "Only count"), ("repair", "Make starts equal")], &["repair"]),
        "repair".into(), "What to do about unfair starts");
    add("fairness", Fairness, amount(2, 60, (5, 20)), 12.into(), "Largest difference between two starts that is left, in percent");

    for s in &mut out {
        s.locked = matches!(s.id, "size" | "height" | "players" | "teams" | "team_layout" | "symmetry" | "start_goods" | "start_kit" | "balance" | "fairness");
    }
    if s1 {
        // For years a recipe of this game had nothing but the size of a world.
        if let Some(s) = out.iter_mut().find(|s| s.id == "style") {
            s.before = WORLD.into();
        }
        let at = out.iter().position(|s| s.id == "style").map_or(0, |n| n + 1);
        out.insert(at, Setting {
            id: "world_size", group: Map, kind: Kind::Amount { min: 1, max: 8, step: 1, usual: (3, 5) },
            default: 3.into(), before: 3.into(), text: "How large the world of a number is", locked: false,
        });
    }
    // beside the symmetry
    let at = out.iter().position(|s| s.id == "symmetry").map_or(0, |n| n + 1);
    out.splice(at..at, tiles(game));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn the_table_is_sound() {
        for game in GAMES {
            let all = about(game);
            let ids: BTreeSet<&str> = all.iter().map(|s| s.id).collect();
            assert_eq!(ids.len(), all.len(), "an id twice");
            for s in &all {
                assert!(s.id.bytes().all(|b| b.is_ascii_lowercase() || b == b'_'), "{}", s.id);
                assert_eq!(s.fit(&s.default).as_ref(), Some(&s.default), "{}", s.id);
                assert_eq!(s.fit(&s.before).as_ref(), Some(&s.before), "{}", s.id);
                assert!(!s.text.is_empty() && s.text.len() < 80, "{}", s.id);
                match &s.kind {
                    Kind::Choice { options, usual } => {
                        assert!(options.len() > 1 && !usual.is_empty());
                        assert!(usual.iter().all(|u| options.iter().any(|o| o.0 == *u)), "{}", s.id);
                    }
                    Kind::Amount { min, max, step, usual } => {
                        assert!(min < max && (max - min) % step == 0 && usual.0 >= *min && usual.1 <= *max, "{}", s.id);
                        assert_eq!(s.fit(&Value::Number(i32::MAX)), Some(Value::Number(*max)));
                        assert_eq!(s.fit(&Value::Number(i32::MIN)), Some(Value::Number(*min)));
                    }
                    Kind::Switch => {}
                }
                assert_eq!(s.parse(&s.default.to_string()).as_ref(), Some(&s.default));
            }
        }
        // a recipe of Settlers I from before it had all these settings
        let old = about(Game::S1);
        let style = old.iter().find(|s| s.id == "style").unwrap();
        assert!(style.before == Value::from(WORLD) && style.default != style.before);
        assert!(OF_WORLD.iter().all(|id| old.iter().any(|s| s.id == *id)));
        // each has one size: the world of a number its own, any other map that of every game
        assert!(matters("world_size", true) && !matters("size", true));
        assert!(matters("size", false) && !matters("world_size", false));
    }
}
