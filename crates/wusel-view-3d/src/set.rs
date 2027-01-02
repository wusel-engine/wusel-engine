// SPDX-License-Identifier: GPL-3.0-or-later

//! Where models come from. A [`Set`] has models of people, houses, wares … in its own files and tells what
//! it has in the words of [`crate::terms`]; the names in its files are nobody else's business. There may be
//! several, as many as there are games and packs of models; those that come first are asked first, and none
//! of them has to have everything.
//!
//! All models look to the south, and a person is as high as 2.5 units: a field of The Settlers II is 6 wide.
//! All times are seconds of the game.

use std::collections::BTreeMap;
use std::sync::Arc;

use anyhow::Result;
use wusel_model::{Bone, Clip, Effect, Model, Picture, Suit};

use crate::many::many;
use crate::terms::{Doing, Folk, House, Puff, Ware, Who};

/// The bones of somebody, or of a kind of somebodies.
pub struct Rig {
    pub bones: Vec<Bone>,
    /// The bone that wares and tools hang on, with the axes that they have on the ground: something in a hand,
    /// on a donkey's back. (A set may add a bone for that.)
    pub grip: Option<usize>,
}

/// How somebody looks. The names are the set's own; the same name is loaded only once.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Body {
    pub rig: String,
    pub model: String,
    /// The clothes to choose from, for a model that is [`wusel_model::Material::dyed`]
    pub suits: Option<String>,
}

/// How something is done.
#[derive(Clone, Debug, PartialEq)]
pub struct Move {
    /// Its name in the set; the same name is loaded only once for a rig
    pub clip: String,
    /// It begins again at its end
    pub round: bool,
    /// What flies up at the feet, and when: names of [`Set::effects`]
    pub puffs: Vec<(f32, String)>,
}

/// Where a ware is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum On {
    Ground,
    Hand,
    /// On a donkey
    Back,
    /// Before somebody who rows, from the place of the boat
    Boat,
    /// Of a ship, from its place
    Deck,
}

/// Something of a house that moves.
pub struct Part {
    /// Which mesh of [`Home::model`]
    pub mesh: usize,
    /// Only those that it hangs on
    pub bones: Vec<Bone>,
    /// As it is while nothing happens, a single pose; then what it does
    pub clips: Vec<Clip>,
}

/// Smoke, fire or dust at a house at work.
#[derive(Clone, Debug)]
pub struct Burst {
    /// Name of one of [`Set::effects`]
    pub effect: String,
    pub from: [f32; 3],
    /// When it begins, and when nothing more comes (to the end of the work if that isn't told)
    pub begins: f32,
    pub ends: Option<f32>,
}

/// Animals or people that belong to a house: the more of them are there, the better it works.
pub struct Yard {
    pub rig: Rig,
    pub model: Model,
    pub clip: Clip,
    /// Where each stands, and how far it is turned
    pub stands: Vec<([f32; 3], f32)>,
}

/// A house.
pub struct Home {
    /// Its first mesh is what never moves, its second one the whole house as it is while nothing happens;
    /// then the parts
    pub model: Model,
    /// The first clip opens it, the second one closes it
    pub door: Option<Part>,
    pub work: Option<Part>,
    pub bursts: Vec<Burst>,
    pub yard: Option<Yard>,
    /// The lowest and the highest corner of its walls and roof, without what stands around it
    pub ends: [[f32; 3]; 2],
    /// Where one goes in, on the ground
    pub entry: [f32; 3],
    /// Where flags of its owner fly, and how large they are
    pub flags: Vec<([f32; 3], f32)>,
    /// How it stands in the world of a game that sees all houses from the same side
    pub turn: f32,
    /// What stands there while it is being built, piece by piece: see [`Pieces`]
    pub frame: Option<Pieces>,
}

/// Something that is put together: one bone for each piece, and one pose more than there are pieces, in
/// each of which one more is there.
pub struct Pieces {
    pub model: Model,
    pub clip: Clip,
}

impl Pieces {
    /// The time in the clip at which so much of it is done (from 0 to 1).
    pub fn at(&self, done: f32) -> f32 {
        Pieces::moment(self.clip.steps(), self.clip.seconds, done)
    }

    pub(crate) fn moment(pieces: usize, seconds: f32, done: f32) -> f32 {
        let many = pieces.max(1) as f32;
        ((many + 1.0) * done + 0.5).floor().clamp(0.0, many) / many * seconds
    }
}

/// Something that stands or lies about, or grows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Thing {
    /// At a road
    Flag,
    /// How far a country goes, on land and on the sea
    Border,
    Buoy,
    /// In front of a house with so many soldiers
    Soldiers(u8),
    /// How near a strange country is: 0 far, 2 next to it
    Near(u8),
    /// What is left of a house: 0 small, 2 large
    Ruin(Folk, u8),
    /// What a geologist has found, and how much of it (0 little, 2 much)
    Sign(Found, u8),
    Bones(u8),
    /// Everything else has a name, such as `oak`, `granite`, `mushroom`
    Named(&'static str),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Found {
    Nothing,
    Water,
    Stones,
    Coal,
    Iron,
    Gold,
    Sulfur,
    Gems,
}

/// Models of some of what there is. `None` and [`Ok`]`(None)` are for what it hasn't got: then others are asked.
pub trait Set: Send + Sync {
    /// For messages and settings.
    fn name(&self) -> &str;

    /// Whose houses or people it has.
    fn folks(&self) -> &[Folk] {
        &[]
    }

    fn body(&self, _who: Who) -> Option<Body> {
        None
    }

    /// How it is done by somebody whom [`Set::body`] knows. What they hold may be from another set: then it is
    /// done as with whatever is most like it ([`Ware::chain`]).
    fn moves(&self, _who: Who, _doing: Doing, _holds: Option<Ware>) -> Option<Move> {
        None
    }

    /// What somebody at work has in the hand.
    fn tool(&self, _who: Who, _doing: Doing) -> Option<Ware> {
        None
    }

    fn rig(&self, name: &str) -> Result<Rig> {
        anyhow::bail!("{} has no {name}", self.name())
    }

    /// A [`Body::model`] on its rig.
    fn model(&self, body: &Body) -> Result<Model> {
        anyhow::bail!("{} has no {}", self.name(), body.model)
    }

    /// Clothes. For each kind of stuff there are some colours: `choose` gets how many and tells which one.
    fn suit(&self, name: &str, _choose: &mut dyn FnMut(usize) -> usize) -> Result<Suit> {
        anyhow::bail!("{} has no {name}", self.name())
    }

    fn clip(&self, rig: &str, name: &str, _round: bool) -> Result<Clip> {
        anyhow::bail!("{} has no {name} for {rig}", self.name())
    }

    fn house(&self, _folk: Folk, _house: House) -> Result<Option<Home>> {
        Ok(None)
    }

    /// A ware lying there, or as it hangs on the grip of whoever carries it.
    fn ware(&self, _ware: Ware, _on: On) -> Result<Option<Model>> {
        Ok(None)
    }

    /// Where a ware lies beside a flag: which one of its heap, and which heap; from its own box (lowest and
    /// highest corner). And how far it is turned.
    fn heap(&self, _ware: Ware, number: usize, heap: usize, ends: [[f32; 3]; 2]) -> ([f32; 3], f32) {
        let turn = heap as f32 * std::f32::consts::TAU / 6.0;
        let far = ends[1][2] - ends[0][2] + 0.5;
        ([-far * turn.sin(), number as f32 * (ends[1][1] - ends[0][1]), far * turn.cos()], turn)
    }

    /// Something that stands there as a whole. Things of nature may have meshes named `<which>.<level>`:
    /// some that differ, each from fine to coarse. Where the variants are steps of one thing, `which` is a number.
    fn thing(&self, _thing: Thing) -> Result<Option<Model>> {
        Ok(None)
    }

    /// A ship being built.
    fn ship_site(&self, _folk: Folk) -> Result<Option<Pieces>> {
        Ok(None)
    }

    /// All kinds of smoke, fire and dust it has, by name, and the picture they are cut out of.
    fn effects(&self) -> Result<Option<(Arc<Picture>, Vec<Effect>)>> {
        Ok(None)
    }

    /// Which of [`Set::effects`] that is.
    fn puff(&self, _puff: Puff) -> Option<&str> {
        None
    }

    /// Nothing more is needed for now: what it keeps only to be faster may go.
    fn rest(&self) {}
}

/// All sets there are, in the order in which they are asked.
#[derive(Default)]
pub struct Sets(Vec<Box<dyn Set>>);

impl Sets {
    pub fn new(sets: Vec<Box<dyn Set>>) -> Sets {
        Sets(sets)
    }

    pub fn get(&self, set: usize) -> &dyn Set {
        &*self.0[set]
    }

    pub fn iter(&self) -> impl Iterator<Item = &dyn Set> {
        self.0.iter().map(|s| &**s)
    }

    /// Everybody somebody has models of, each once.
    pub fn folks(&self) -> Vec<Folk> {
        let mut all: Vec<Folk> = self.iter().flat_map(|s| s.folks().iter().copied()).collect();
        all.sort();
        all.dedup();
        all
    }

    /// All of them have a [`Set::rest`].
    pub fn rest(&self) {
        self.iter().for_each(|set| set.rest());
    }

    /// Whom to show for somebody, and from which set.
    pub fn body(&self, who: Who) -> Option<(usize, Who, Body)> {
        who.chain().into_iter().find_map(|who| self.iter().enumerate().find_map(|(n, set)| Some((n, who, set.body(who)?))))
    }

    /// The same for a house. Another people's house of this kind is better than another kind of house.
    pub fn house(&self, folk: Folk, house: House) -> Result<Option<(usize, House, Home)>> {
        for house in house.chain() {
            for folk in folk.near() {
                for (n, set) in self.iter().enumerate() {
                    if let Some(home) = set.house(folk, house)? {
                        return Ok(Some((n, house, home)));
                    }
                }
            }
        }
        Ok(None)
    }

    /// Models of all wares there are any of, and from which set each is. The others look like the first one of
    /// their [`Ware::chain`] that is among them. `wide`: with those that only Widelands has.
    pub fn wares(&self, on: On, wide: bool) -> Result<BTreeMap<Ware, (usize, Model)>> {
        let first = |ware: &Ware| -> Result<_> {
            for (n, set) in self.iter().enumerate() {
                if let Some(model) = set.ware(*ware, on)? {
                    return Ok(Some((*ware, (n, model))));
                }
            }
            Ok(None)
        };
        let all: Vec<Ware> = Ware::ALL.iter().copied().filter(|ware| wide || !ware.of_widelands()).collect();
        Ok(many(&all, first)?.into_iter().flatten().collect())
    }

    /// A ship of these people being built, or of those who look most like them.
    pub fn ship_site(&self, folk: Folk) -> Result<Option<Pieces>> {
        for folk in folk.near() {
            for set in self.iter() {
                if let Some(site) = set.ship_site(folk)? {
                    return Ok(Some(site));
                }
            }
        }
        Ok(None)
    }

    pub fn thing(&self, thing: Thing) -> Result<Option<(usize, Model)>> {
        let all = match thing {
            Thing::Ruin(folk, size) => folk.near().map(|f| Thing::Ruin(f, size)).collect(),
            Thing::Sign(Found::Sulfur, much) => vec![thing, Thing::Sign(Found::Coal, much)],
            Thing::Sign(Found::Gems, much) => vec![thing, Thing::Sign(Found::Gold, much)],
            _ => vec![thing],
        };
        for thing in all {
            for (n, set) in self.iter().enumerate() {
                if let Some(model) = set.thing(thing)? {
                    return Ok(Some((n, model)));
                }
            }
        }
        Ok(None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::terms::Trade;

    /// Has only what is told.
    struct Has(&'static str, Vec<Folk>, Vec<Trade>);

    impl Set for Has {
        fn name(&self) -> &str {
            self.0
        }

        fn folks(&self) -> &[Folk] {
            &self.1
        }

        fn body(&self, who: Who) -> Option<Body> {
            match who {
                Who::Person(folk, trade) if self.1.contains(&folk) && self.2.contains(&trade) => {
                    Some(Body { rig: String::new(), model: format!("{}-{}", folk.name(), trade.name()), suits: None })
                }
                _ => None,
            }
        }
    }

    #[test]
    fn pieces_are_put_up_one_after_the_other() {
        let clip = Clip { name: String::new(), seconds: 1.5, bones: 3, poses: vec![wusel_model::Affine::ONE; 12] };
        let pieces = Pieces { model: Model::default(), clip };
        assert_eq!([0.0, 0.1, 0.2, 0.5, 0.9, 1.0].map(|d| pieces.at(d)), [0.0, 0.0, 0.5, 1.0, 1.5, 1.5]);
    }

    #[test]
    fn the_first_set_that_has_it_shows_it() {
        let base = Has("base", vec![Folk::Roman, Folk::African], vec![Trade::Carrier, Trade::Farmer, Trade::Private]);
        let more = Has("more", vec![Folk::Viking, Folk::Roman], vec![Trade::Private]);
        let sets = Sets::new(vec![Box::new(more), Box::new(base)]);
        assert_eq!(sets.folks(), [Folk::Roman, Folk::Viking, Folk::African]);
        let who = |folk, trade| sets.body(Who::Person(folk, trade)).map(|(set, _, body)| (set, body.model)).unwrap();
        assert_eq!(who(Folk::Viking, Trade::Private), (0, "viking-private".to_owned()));
        assert_eq!(who(Folk::Roman, Trade::Private), (0, "roman-private".to_owned()));
        // Nobody has made a Viking farmer: a Roman one works there, not a Viking soldier
        assert_eq!(who(Folk::Viking, Trade::Farmer), (1, "roman-farmer".to_owned()));
        assert_eq!(who(Folk::Mayan, Trade::Beekeeper), (1, "african-farmer".to_owned()));
        assert_eq!(who(Folk::Viking, Trade::General), (0, "viking-private".to_owned()));
        assert!(sets.body(Who::Donkey).is_none());
    }
}
