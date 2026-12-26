//! What a computer player that keeps going does better at the higher levels, besides the
//! variables its scripts know ([`super::VARS`]). The original's own play as they always did.

use super::PlayerAi;
use crate::game::Game;

macro_rules! skill {
    ($($(#[$doc:meta])* $name:ident: $type:ty = $usual:expr,)*) => {
        #[derive(Debug, Clone, Copy)]
        pub(super) struct Skill { $($(#[$doc])* pub $name: $type,)* }
        /// As the original's.
        const USUAL: Skill = Skill { $($name: $usual,)* };
        impl Skill {
            /// (While trying things out: `WUSEL_TRIAL3="think=40,pace=150"`.)
            fn set(&mut self, name: &str, value: &str) {
                match name {
                    $(stringify!($name) => self.$name = Trial::read(value),)*
                    _ => panic!("nobody knows {name}"),
                }
            }
        }
    };
}

/// (While trying things out.)
trait Trial {
    fn read(text: &str) -> Self;
}
impl Trial for i32 {
    fn read(text: &str) -> i32 {
        text.parse().expect("a number")
    }
}
impl Trial for u32 {
    fn read(text: &str) -> u32 {
        text.parse().expect("a number")
    }
}
impl Trial for [u32; 3] {
    fn read(text: &str) -> [u32; 3] {
        let n: Vec<u32> = text.split('/').map(Trial::read).collect();
        [n[0], n[1], n[2]]
    }
}

skill! {
    /// Time to look for the place of a building, in a hundred of the original's.
    think: i32 = 100,
    /// Diggers and builders it wants at least; with many building sites more of them.
    diggers: i32 = 10,
    builders: i32 = 15,
    /// Pioneers that take land without towers, in groups.
    pioneers: i32 = 0,
    /// Towers begun at the same time while boards or stones are short.
    short_towers: i32 = 1,
    /// Foresters for a hundred woodcutters.
    foresters: i32 = 50,
    /// Boards it shall be able to make at least when it is short of them, whatever its tribe builds
    /// with.
    boards: i32 = 155,
    /// So many more stones than the original's, when it is short of them.
    stones: i32 = 0,
    /// With fewer boards or stones than this it looks for more of them.
    enough: u32 = 12,
    /// How early it wants mines, weapons and gold: percent of the time that has gone by.
    pace: i32 = 100,
    /// The most gold it wants to be able to make in time, above what the original wants, as far as
    /// its army needs that much (`plan.rs`).
    gold: i32 = 75,
    /// The gold it wants to begin with, at least.
    first_gold: i32 = 0,
    /// Building sites at the same time.
    sites: i32 = 15,
    /// Buildings of the same kind it puts down together, as far as goods, tools and work for them
    /// are there.
    together: i32 = 1,
    /// Fish for each mine whose people eat, in the count of what its fishers can make.
    fish: i32 = 42,
    /// Bread for each mine whose people like it best, in the same count.
    bread: i32 = 14,
    /// Its farms, mills and bakeries are ahead of the rest of its town by so many percent of it
    /// (`plan.rs`): corn takes its time to grow.
    ahead: i32 = 0,
    /// Bowmen for a hundred swordsmen.
    bows: i32 = 50,
    /// Percent of the strength over its enemy that the scripts' variables ask for before it attacks.
    caution: i32 = 100,
    /// The same after a peace people have agreed on, in percent of that.
    pressed: i32 = 80,
    /// Of a hundred attacks so many go for a single tower, with one squad.
    raids: i32 = 20,
    /// Carriers without work that are enough: with fewer it builds another house.
    spare: i32 = 30,
    /// Houses at the same time when nobody at all is left to carry anything.
    homes: i32 = 1,
    /// Geologists that look at the mountains now and then.
    geologists: i32 = 0,
    /// Leaders it orders at once.
    leaders: i32 = 12,
    /// Only a squad of so many gets a leader.
    led: i32 = 0,
    /// Of a hundred soldiers it trains so many of the first, second and third level.
    mix: [u32; 3] = [100, 0, 0],
    /// So many weapons may lie about while it waits for gold.
    saves_up: u32 = 0,
    /// With less than so many percent of the strongest enemy's army it does not wait for gold.
    watch: i32 = 0,
}

/// (Measured over all tribes on six maps, 80 minutes: the hard one is ahead of the middle one in more
/// than four matches of five, the middle one of the easy one in nearly all. For the hard one gold
/// early on, houses, carriers to spare and towers torn down did most; more bowmen, only soldiers of
/// high levels, and swordsmen that go for bowmen first did nothing or harm.)
const LEVELS: [Skill; 3] = [
    Skill { think: 250, pioneers: 5, geologists: 3, mix: [92, 8, 0], saves_up: 5, ..USUAL },
    Skill { together: 2, homes: 2, spare: 40, pioneers: 10, geologists: 3, mix: [0, 92, 8], saves_up: 15, led: 4, ..USUAL },
    Skill {
        think: 30,
        pioneers: 20,
        geologists: 5,
        short_towers: 2,
        gold: 200,
        first_gold: 30,
        sites: 25,
        together: 4,
        homes: 3,
        spare: 60,
        caution: 70,
        raids: 40,
        mix: [0, 0, 100],
        saves_up: 20,
        led: 4,
        ..USUAL
    },
];

impl PlayerAi {
    /// For what only those do who keep going ([`PlayerAi::sturdy`]).
    pub(super) fn skill(&self) -> Skill {
        static LEVEL: std::sync::OnceLock<[Skill; 3]> = std::sync::OnceLock::new();
        let of = |level: usize| {
            let mut s = LEVELS[level];
            let text = std::env::var(format!("WUSEL_TRIAL{}", level + 1)).unwrap_or_default();
            text.split(',').filter_map(|x| x.split_once('=')).for_each(|(k, v)| s.set(k.trim(), v.trim()));
            s
        };
        LEVEL.get_or_init(|| [of(0), of(1), of(2)])[usize::from(self.level.clamp(1, 3)) - 1]
    }

    pub(super) fn skill_if_sturdy(&self, g: &Game) -> Skill {
        if self.sturdy(g) { self.skill() } else { USUAL }
    }
}
