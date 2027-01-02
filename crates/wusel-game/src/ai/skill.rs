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
            /// Another value for the one with this name, if there is one and it takes this.
            fn set(&mut self, name: &str, value: &str) -> Option<()> {
                match name {
                    $(stringify!($name) => self.$name = Value::read(value)?,)*
                    _ => return None,
                }
                Some(())
            }
        }
    };
}

/// What stands behind a name in [`PlayerAi::try_out`].
trait Value: Sized {
    fn read(text: &str) -> Option<Self>;
}

macro_rules! numbers {
    ($($t:ty)*) => {$(
        impl Value for $t {
            fn read(text: &str) -> Option<$t> {
                text.parse().ok()
            }
        }
    )*};
}
numbers!(i32 u32 usize);

impl Value for [u32; 3] {
    fn read(text: &str) -> Option<[u32; 3]> {
        text.split('-').map(Value::read).collect::<Option<Vec<u32>>>()?.try_into().ok()
    }
}

skill! {
    /// Time to look for the place of a building, in a hundred of the original's.
    think: i32 = 100,
    /// At least so many diggers and builders, and more by its sites (0: as many as the original's want).
    diggers: i32 = 0,
    builders: i32 = 0,
    /// With so many boards and stones in stock it has more sites for what brings boards, and calls its first diggers at
    /// once instead of five by five (0: never).
    full: u32 = 0,
    /// The most barracks, in a big town.
    barracks: usize = 1,
    /// The most castles and large towers beside its barracks.
    castles: i32 = 0,
    large: i32 = 0,
    /// Large towers it has from the start (`gift_tower`).
    begins_large: usize = 0,
    /// 1: small towers whose land others hold as well go, 2: all but one, except towards an enemy, 3: and all of them
    /// at once instead of one after the other.
    tears_down: i32 = 0,
    /// 1: its towers near somebody else's land are full, with its strongest soldiers.
    manned: i32 = 0,
    /// Somebody goes into a castle or a large tower as long as there are so many soldiers at home for each one in
    /// it (0: one is enough there, too).
    garrison: i32 = 0,
    /// Pioneers that take land without towers, in groups.
    pioneers: i32 = 0,
    /// Towers begun at the same time while boards or stones are short.
    short_towers: i32 = 1,
    /// The boards it wants to be able to make, in percent of what the original's want: so many
    /// woodcutters and sawmills it builds before everything else.
    wood: i32 = 100,
    /// The same for stones.
    rocks: i32 = 100,
    /// With a plan: a stonecutter with fewer stones than this within reach has its successor begun at other rocks.
    spent: u32 = 0,
    /// With a plan: trees on its own land for each woodcutter. With fewer its next land is a wood, and its foresters
    /// go to the edge of one (0: it does not look after that).
    grove: i32 = 0,
    /// 1, with a plan: of what lies about in heaps it makes no more for now, and what everybody waits for comes first
    /// (`supply.rs`).
    needs: i32 = 0,
    /// With a plan, 1: its barracks stand where the ways from the weaponsmiths and gold smelters are short.
    ways: i32 = 0,
    /// 1: a store for gold and weapons beside its barracks (`store.rs`).
    store: i32 = 0,
    /// How the groups of soldiers hold its land, see `border.rs`.
    border: i32 = 0,
    /// A forester with fewer places left to plant a tree has paths in his wood turned into earth again
    /// (`open_woods.rs`; 0: nobody).
    open_woods: i32 = 0,
    /// That only in need and seldom: when there are fewer logs and boards than this, and one place in the whole town
    /// at a time (0: always, every forester for himself).
    in_need: u32 = 0,
    /// 1: its foresters plant on paved paths where the rules allow it (`Agreed::paths_planted`), and nobody covers any.
    on_paths: i32 = 0,
    /// 1: foresters, and houses that have nothing to do there, keep away from rivers as long as there is room elsewhere.
    rivers: i32 = 0,
    /// 1: one more mine as soon as its smelters and smiths wait for coal or ore (`at_work.rs`), 2: also for
    /// those that are being built.
    mines: i32 = 0,
    /// Woodcutters go to the nearest square with so many trees (0: to the one with the most of them).
    close_wood: i32 = 0,
    /// Woodcutters in the middle of its town that only clear the land to build on: nobody plants trees
    /// for them, and they go when there are none left.
    clearers: i32 = 0,
    /// Foresters for a hundred woodcutters.
    foresters: i32 = 100,
    /// 1: they plant as long as there is room for a tree, however much wood there is, and elsewhere only
    /// when wood is short.
    plants: i32 = 0,
    /// 1: farms and foresters look for free ground away from the mountains and keep it: whatever else is
    /// built goes elsewhere, as long as there is another place.
    fields: i32 = 0,
    /// With fewer boards or stones than this it looks for more of them.
    enough: u32 = 12,
    /// How big its economy becomes, in percent of a big one (`growth.rs`).
    economy: i32 = 60,
    /// The most gold it wants to be able to make, above what the original wants.
    gold: i32 = 75,
    /// The gold it wants to begin with, at least.
    first_gold: i32 = 0,
    /// Building sites at the same time.
    sites: i32 = 15,
    /// Buildings of the same kind it puts down together, as far as goods, tools and work for them
    /// are there.
    together: i32 = 1,
    /// Percent of the strength over its enemy that the scripts' variables ask for before it attacks.
    caution: i32 = 100,
    /// The same after a peace people have agreed on, in percent of that.
    pressed: i32 = 80,
    /// Of a hundred attacks so many go for a single tower, with one squad.
    raids: i32 = 20,
    /// It attacks with one army that goes on from tower to tower (`campaign.rs`), and only with so many percent of
    /// its enemy's fighters (0: with single squads, as the original's).
    whole: i32 = 0,
    /// Where the rules let it (`campaign/war.rs`), in percent of the strength of whoever stands against it: so strong its
    /// army wants to be to set out, with less than this it turns round, and so strong its bowmen have to be to go first
    /// (three times 0: it wages war as the original's).
    war: [u32; 3] = [0, 0, 0],
    /// Carriers without work that are enough: with fewer it builds another house.
    spare: i32 = 30,
    /// Carriers that stay carriers, for a hundred buildings (0: always the same few).
    crew: i32 = 0,
    /// The most carriers it keeps from learning a trade.
    reserve: u32 = 80,
    /// Carriers it plans its houses for, for a hundred buildings and sites; diggers and builders with nothing
    /// to do carry, too, when nobody else is free (0: a house when hardly anybody is).
    people: i32 = 0,
    /// 1: its first smelter, weaponsmith and barracks are begun one after the other without waiting until
    /// the one before stands, and their material comes first; 2: then the first mill and bakery, too.
    soon: i32 = 0,
    /// The most houses at the same time, when it is very short of people.
    homes: i32 = 1,
    /// Geologists that look at the mountains now and then.
    geologists: i32 = 0,
    /// Leaders it orders at once.
    leaders: i32 = 12,
    /// Only a squad of so many gets a leader.
    led: i32 = 0,
    /// Of a hundred soldiers it trains so many of the first, second and third level.
    mix: [u32; 3] = [100, 0, 0],
    /// 1: as long as gold is on its way it trains lower levels than its own only for its towers, or
    /// when it is attacked.
    only_best: i32 = 0,
    /// So many weapons may lie about while it waits for gold, but never as many as its smiths have room for:
    /// they would stop.
    saves_up: u32 = 0,
    /// What it does without of what the original gives its computer players, a sum of `dial::FAIR_…`. Only to measure what these
    /// are worth: no level has anything here.
    fair: i32 = 0,
}

/// What all three levels do.
const OURS: Skill = Skill {
    // (a leader costs armour and the gold of his level, and makes only the few of his own group stronger)
    leaders: 0,
    diggers: 30,
    builders: 30,
    foresters: 50,
    enough: 24,
    barracks: 2,
    castles: 2,
    large: 3,
    tears_down: 3,
    rivers: 1,
    on_paths: 1,
    manned: 1,
    garrison: 2,
    crew: 100,
    homes: 3,
    fields: 1,
    plants: 1,
    wood: 200,
    rocks: 200,
    close_wood: 8,
    clearers: 2,
    mines: 2,
    people: 150,
    soon: 2,
    grove: 14,
    needs: 1,
    ways: 1,
    spent: 12,
    ..USUAL
};

/// The easy and the middle one of a free match ([`PlayerAi::is_original`]): the original's, but they send out those of their people who take
/// land and look into the mountains. Theirs knew no pioneers at all: where no tower found a place they stood still for the rest of the match.
const ORIGINAL: [Skill; 2] = [Skill { pioneers: 3, geologists: 1, ..USUAL }, Skill { pioneers: 5, geologists: 2, war: WAR, ..USUAL }];

/// How the middle and the hard one wage war ([`Skill::war`]).
const WAR: [u32; 3] = [100, 60, 50];

/// The easy and the middle one only for those that build by a plan: without one they play as the original's ([`ORIGINAL`]).
/// (Measured over all tribes on six maps, 80 minutes: the hard one is ahead of the middle one in more
/// than four matches of five, the middle one of the easy one in nearly all. For the hard one gold
/// early on, houses, carriers to spare and towers torn down did most, and later one forester for two
/// woodcutters and looking for boards and stones before they are short; more bowmen, only soldiers
/// of high levels, and swordsmen that go for bowmen first did nothing or harm.)
const LEVELS: [Skill; 3] = [
    // (many hands would only be people who carry nothing: it builds slowly)
    Skill {
        think: 250,
        diggers: 10,
        builders: 15,
        wood: 100,
        rocks: 100,
        economy: 30,
        pioneers: 5,
        geologists: 3,
        mix: [92, 8, 0],
        saves_up: 5,
        castles: 1,
        large: 0,
        tears_down: 0,
        homes: 2,
        spare: 50,
        ..OURS
    },
    Skill { together: 2, large: 1, begins_large: 1, spare: 70, pioneers: 10, geologists: 3, mix: [0, 100, 0], only_best: 1, saves_up: 15, led: 4, whole: 100, war: WAR, ..OURS },
    Skill {
        think: 30,
        pioneers: 20,
        geologists: 5,
        short_towers: 2,
        economy: 100,
        begins_large: 1,
        barracks: 3,
        gold: 200,
        first_gold: 30,
        sites: 25,
        together: 4,
        homes: 3,
        spare: 80,
        caution: 70,
        // (against an equal one, too: two that train as well as each other would sit at home for ever)
        pressed: 60,
        raids: 40,
        mix: [0, 0, 100],
        only_best: 1,
        saves_up: 20,
        led: 4,
        // (16 matches against single squads: 57 percent of the land, and no coming and going)
        whole: 100,
        war: WAR,
        store: 1,
        border: 13,
        // (only where the rules of the match forbid its foresters to plant on paths)
        open_woods: 80,
        in_need: 12,
        full: 28,
        // (as many soldiers as with 80, and more people for everything else)
        reserve: 20,
        ..OURS
    },
];

/// The Mayans and the Trojans ([`PlayerAi::plain`]) have more soldiers without all that only a plan can use: on hard
/// 343 instead of 257 after 90 minutes, 174 of them of level 3 instead of 148 (better in every match of eighteen), on
/// the middle level 134 instead of 118 after an hour; and in war they win as often or more often. Not the Vikings:
/// they grow better so, too, and lost four matches of four. Who follows a plan would lose a quarter of its soldiers.
fn without_a_plan(own: Skill) -> Skill {
    let Skill { think, enough, economy, sites, wood, rocks, plants, fields, geologists, .. } = USUAL;
    let Skill { open_woods, first_gold, people, mines, crew, begins_large, saves_up, clearers, .. } = USUAL;
    let own = Skill { think, enough, economy, sites, wood, rocks, plants, fields, geologists, ..own };
    Skill { open_woods, first_gold, people, mines, crew, begins_large, saves_up, clearers, ..own }
}

/// The most diggers and builders it wants when it follows a plan, however few sites it has: that brings its first
/// iron to the smiths instead of into thirty shovels and hammers (level 3 after an hour: 76 instead of 69).
const WITH_A_PLAN: [i32; 2] = [20, 22];
/// So many homes at a time while it follows one: after an hour 78 carriers are free instead of 25, and there are as
/// many soldiers of level 3 and twelve more of the others.
const HOMES_WITH_A_PLAN: i32 = 5;

impl PlayerAi {
    /// For what only those do who keep going ([`PlayerAi::sturdy`]).
    pub(super) fn skill(&self) -> Skill {
        let own = LEVELS[usize::from(self.level.clamp(1, 3)) - 1];
        let [diggers, builders] = WITH_A_PLAN;
        let planned = |own: Skill| Skill { diggers: own.diggers.min(diggers), builders: own.builders.min(builders), homes: own.homes.max(HOMES_WITH_A_PLAN), ..own };
        self.trial.unwrap_or_else(|| match self.level {
            _ if self.follows_a_plan() => planned(own),
            1 if self.is_original() => ORIGINAL[0],
            _ if self.is_original() => ORIGINAL[1],
            2.. if self.plain => without_a_plan(own),
            _ => own,
        })
    }

    /// Plays with other values than those of its level, `wood=150,mix=0-90-10`: to measure what each of them
    /// does (the example `cup` of `wusel-mind`). No match of players calls this, and a saved game forgets it.
    pub fn try_out(&mut self, text: &str) -> Result<(), String> {
        self.trial = None;
        let mut skill = self.skill();
        for one in text.split(',').map(str::trim).filter(|one| !one.is_empty()) {
            one.split_once('=').and_then(|(name, value)| skill.set(name, value)).ok_or_else(|| format!("{one}: no such value, see skill.rs"))?;
        }
        self.trial = Some(skill);
        Ok(())
    }

    /// Its foresters dig up paved paths, if computer players may.
    pub(crate) fn plants_on_paths(&self, g: &Game) -> bool {
        self.level > 0 && self.sturdy(g) && self.skill().on_paths > 0
    }

    pub(super) fn skill_if_sturdy(&self, g: &Game) -> Skill {
        if self.sturdy(g) { self.skill() } else { USUAL }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn single_values_can_be_tried_out() {
        let mut pa = PlayerAi { level: 2, ..PlayerAi::default() };
        let usual = pa.skill();
        pa.try_out("wood=150, mix=0-90-10,barracks=5").unwrap();
        let tried = pa.skill();
        assert_eq!((tried.wood, tried.mix, tried.barracks), (150, [0, 90, 10], 5));
        // everything else stays as its level has it, also the second time
        pa.try_out("rocks=1").unwrap();
        assert_eq!(format!("{:?}", pa.skill()), format!("{:?}", Skill { rocks: 1, ..usual }));
        for wrong in ["nothing=1", "wood", "wood=much", "mix=1-2"] {
            assert!(pa.try_out(wrong).is_err(), "{wrong}");
        }
        // what the original gives it can be taken away, one by one
        use crate::ai::steer::dial::{FAIR_MINES, FAIR_STRENGTH};
        assert!(!pa.fair(FAIR_MINES) && !pa.miners_are_people());
        pa.try_out("fair=1").unwrap();
        assert!(pa.fair(FAIR_MINES) && pa.miners_are_people() && !pa.fair(FAIR_STRENGTH));
        assert_eq!(pa.skill().rocks, usual.rocks, "after a mistake it plays as usual");
    }

    #[test]
    fn mayans_and_trojans_do_without_what_only_a_plan_can_use() {
        let of = |plain, level| format!("{:?}", PlayerAi { level, plain, ..PlayerAi::default() }.skill());
        for (plain, level) in [(true, 1), (false, 1), (true, 2), (false, 2)] {
            let Skill { pioneers, geologists, war, .. } = ORIGINAL[usize::from(level) - 1];
            assert_eq!(of(plain, level), format!("{:?}", Skill { pioneers, geologists, war, ..USUAL }), "easy and normal are as in the original but for their specialists and their wars");
            assert!(pioneers > 0 && geologists > 0 && (war[0] > 0) == (level > 1));
        }
        assert_ne!(of(true, 3), of(false, 3));
        let mut pa = PlayerAi { level: 3, plain: true, ..PlayerAi::default() };
        assert_eq!((pa.skill().open_woods, pa.skill().begins_large, pa.skill().economy), (0, 0, USUAL.economy));
        assert_eq!(pa.skill().leaders, LEVELS[2].leaders, "in war it is as good as ever");
        pa.steer = Some(super::super::steer::Steer { dials: vec![(super::super::steer::dial::PLAN, super::super::steer::dial::ONLY_WANTS)], ..Default::default() });
        let planned = pa.skill();
        assert_eq!((planned.open_woods, planned.economy), (LEVELS[2].open_woods, LEVELS[2].economy), "with a plan it needs all of it");
    }
}
