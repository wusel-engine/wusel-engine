// SPDX-License-Identifier: GPL-3.0-or-later

//! The plain data of a tribe's economy, the same for all games.

use crate::topics::Topic;
use std::collections::BTreeSet;

/// Something a house needs or makes. The names are those of the rules: `GOOD_LOG` and
/// `SETTLER_PRIEST` in Settlers IV, `TRUNK` in III, `Boards` in II, `log` in Widelands.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Item {
    Good(String),
    /// Settlers, soldiers, animals, ships and machines.
    Unit(String),
    Nature(Nature),
    /// What the priests of Settlers III and IV and the Dark Tribe use up.
    Mana,
}

/// What lies or grows on the map.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Nature {
    Tree,
    Rocks,
    Fish,
    Game,
    Water,
    Coal,
    IronOre,
    GoldOre,
    Granite,
    Sulfur,
    Gems,
    /// Bushes with berries.
    Bush,
    /// A field, or a pond, that somebody else has made ready.
    Field,
    Pond,
}

impl Nature {
    pub const ALL: [Nature; 14] = [
        Nature::Tree,
        Nature::Rocks,
        Nature::Fish,
        Nature::Game,
        Nature::Water,
        Nature::Coal,
        Nature::IronOre,
        Nature::GoldOre,
        Nature::Granite,
        Nature::Sulfur,
        Nature::Gems,
        Nature::Bush,
        Nature::Field,
        Nature::Pond,
    ];

    /// For the keys of texts.
    pub fn word(self) -> &'static str {
        match self {
            Nature::Tree => "tree",
            Nature::Rocks => "rocks",
            Nature::Fish => "fish",
            Nature::Game => "game",
            Nature::Water => "water",
            Nature::Coal => "coal",
            Nature::IronOre => "iron",
            Nature::GoldOre => "gold",
            Nature::Granite => "granite",
            Nature::Sulfur => "sulfur",
            Nature::Gems => "gems",
            Nature::Bush => "bush",
            Nature::Field => "field",
            Nature::Pond => "pond",
        }
    }
}

impl Item {
    pub fn good(name: impl Into<String>) -> Item {
        Item::Good(name.into())
    }

    pub fn unit(name: impl Into<String>) -> Item {
        Item::Unit(name.into())
    }

    /// The name, if it is a good.
    pub fn as_good(&self) -> Option<&str> {
        if let Item::Good(name) = self { Some(name) } else { None }
    }

    /// Goods and units: what can be carried or walks away, not land and magic.
    pub fn is_made(&self) -> bool {
        matches!(self, Item::Good(_) | Item::Unit(_))
    }
}

/// One thing a piece of work takes: all of one kind, whichever is there.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Need {
    /// The kinds that do, the best one first, each with the pieces of work it is enough for:
    /// a loaf lasts longer in a mine whose people like bread.
    pub any: Vec<(Item, u32)>,
    pub count: u32,
}

impl Need {
    pub fn one(item: Item) -> Need {
        Need::of(item, 1)
    }

    pub fn of(item: Item, count: u32) -> Need {
        Need { any: vec![(item, 1)], count }
    }

    pub fn items(&self) -> impl Iterator<Item = &Item> {
        self.any.iter().map(|a| &a.0)
    }
}

/// What a piece of work gives.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Yield {
    pub item: Item,
    pub count: u32,
    /// In percent. 100: always.
    pub chance: u8,
}

impl Yield {
    pub fn of(item: Item, count: u32) -> Yield {
        Yield { item, count, chance: 100 }
    }
}

/// Where the work is done.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum How {
    #[default]
    Inside,
    /// The worker walks into the land around and takes or plants something there.
    Outside,
    /// On fields that the same worker sows and reaps.
    Fields,
    /// Below the house.
    Below,
    /// Not made here, but handed to those who come for it: ammunition for warships.
    Supplies,
}

/// One piece of work.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Recipe {
    pub needs: Vec<Need>,
    pub makes: Vec<Yield>,
    /// Only one of `makes` each time: a smith makes an axe or a saw.
    pub choice: bool,
    pub how: How,
    /// Done here, too, but the page has a better place for it: no reason to stand in a chain.
    pub side: bool,
    /// Milliseconds of the work and the rest after it, without the ways. 0: not known.
    pub time: u32,
}

impl Recipe {
    pub fn needs_item(&self, item: &Item) -> bool {
        self.needs.iter().any(|n| n.items().any(|i| i == item))
    }

    pub fn makes_item(&self, item: &Item) -> bool {
        self.makes.iter().any(|y| y.item == *item)
    }
}

/// Somebody who works in a house.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Worker {
    /// The name of a unit.
    pub name: String,
    pub count: u32,
    /// Goods a carrier needs to become one.
    pub tools: Vec<String>,
}

/// Where a house may stand.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Ground {
    #[default]
    Land,
    Mountain,
    Coast,
}

/// The size of the place it needs, in games that have three.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Size {
    Small,
    Medium,
    Big,
}

/// What a house does besides making things.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fact {
    /// So many settlers come with it.
    Beds(u32),
    /// Soldiers who can stand in it; with a number for those who shoot from above, if the
    /// game keeps places for them.
    Garrison { all: u32, bowmen: u32 },
    /// Land around it becomes the player's, so many fields far.
    Territory(u32),
    /// How far its people go.
    Radius(u32),
    /// How far it sees.
    Sight(u32),
    Heals,
    /// Soldiers become better here.
    Trains,
    /// Keeps goods.
    Stores,
    /// Goods leave by land.
    Trades,
    /// Goods and people leave by sea.
    Harbour,
    /// Shoots at buildings or attackers.
    Shoots,
    /// Mana its building takes, where nobody pays with goods.
    PriceInMana(u32),
    /// Only to look at.
    Ornament,
    /// Its owner's soldiers fight better, by at most so many tenths of a percent.
    Strength(u32),
    /// Can be made of this house.
    From(String),
    /// Can be made into this house.
    Into(String),
    /// Nobody can build it: it is there at the start, or a mission brings it.
    NotBuilt,
}

/// A building of the tribe.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct House {
    pub name: String,
    pub recipes: Vec<Recipe>,
    pub crew: Vec<Worker>,
    /// Goods, in the order of the rules.
    pub cost: Vec<(String, u32)>,
    pub ground: Ground,
    pub size: Option<Size>,
    /// Fields it takes, in games whose houses have shapes of their own.
    pub fields: u32,
    pub facts: Vec<Fact>,
}

impl House {
    /// Everything it can use, without repeats, in the order of the recipes.
    pub fn needs(&self) -> Vec<&Item> {
        once(self.main().flat_map(|r| &r.needs).flat_map(|n| n.items()))
    }

    /// Everything it can make.
    pub fn makes(&self) -> Vec<&Item> {
        once(self.main().filter(|r| r.how != How::Supplies).flat_map(|r| &r.makes).map(|y| &y.item))
    }

    fn main(&self) -> impl Iterator<Item = &Recipe> {
        self.recipes.iter().filter(|r| !r.side)
    }

    pub fn needs_item(&self, item: &Item) -> bool {
        self.recipes.iter().any(|r| r.needs_item(item))
    }

    pub fn makes_item(&self, item: &Item) -> bool {
        self.recipes.iter().any(|r| r.how != How::Supplies && r.makes_item(item))
    }

    /// Pieces of work that differ only in what comes out become one with a choice, and what is
    /// written down twice is there once.
    pub(crate) fn tidy(mut self) -> House {
        let single = |r: &Recipe| r.choice || r.makes.len() == 1;
        let mut tidy: Vec<Recipe> = Vec::new();
        for r in std::mem::take(&mut self.recipes) {
            let alike = |o: &&mut Recipe| o.needs == r.needs && (o.how, o.side, o.time) == (r.how, r.side, r.time);
            match tidy.iter_mut().find(alike) {
                Some(o) if o.makes == r.makes => {}
                // (what needs nothing happens all the time, not instead of something else)
                Some(o) if single(o) && single(&r) && !r.needs.is_empty() => {
                    let new: Vec<Yield> = r.makes.into_iter().filter(|y| !o.makes.contains(y)).collect();
                    o.makes.extend(new);
                    o.choice = true;
                }
                _ => tidy.push(r),
            }
        }
        self.recipes = tidy;
        self
    }

    pub fn is_ornament(&self) -> bool {
        self.facts.contains(&Fact::Ornament)
    }
}

fn once<'a>(items: impl Iterator<Item = &'a Item>) -> Vec<&'a Item> {
    let mut seen = BTreeSet::new();
    items.filter(|i| seen.insert(*i)).collect()
}

/// A house in a strand.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Step {
    /// Its place in [`Economy::houses`].
    pub house: usize,
    /// It was shown in full before, in this chain or another.
    pub short: bool,
    /// What goes from here to the next step.
    pub hands: Option<Item>,
}

/// Houses from left to right, each with something for the next one.
pub type Strand = Vec<Step>;

/// The houses that together make something.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Chain {
    pub topic: Topic,
    pub strands: Vec<Strand>,
}

/// All about the houses of one tribe under the rules in force.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Economy {
    pub houses: Vec<House>,
    /// In the order of [`Topic::ALL`], without empty ones. Every house is in at least one.
    pub chains: Vec<Chain>,
}

impl Economy {
    pub fn house(&self, name: &str) -> Option<&House> {
        self.houses.iter().find(|h| h.name == name)
    }

    /// The houses that make something.
    pub fn makers<'a>(&'a self, item: &'a Item) -> impl Iterator<Item = &'a House> {
        self.houses.iter().filter(move |h| h.makes_item(item))
    }

    /// The houses that use it up in their work.
    pub fn users<'a>(&'a self, item: &'a Item) -> impl Iterator<Item = &'a House> {
        self.houses.iter().filter(move |h| h.needs_item(item))
    }

    /// The houses whose workers need it as a tool.
    pub fn tool_of<'a>(&'a self, good: &'a str) -> impl Iterator<Item = &'a House> {
        self.houses.iter().filter(move |h| h.crew.iter().any(|w| w.tools.iter().any(|t| t == good)))
    }

    /// Whether houses are built of it.
    pub fn builds_with(&self, good: &str) -> bool {
        self.houses.iter().any(|h| h.cost.iter().any(|c| c.0 == good))
    }

    /// All goods that somebody makes, uses, builds with or works with: first those of the
    /// chains, in their order.
    pub fn goods(&self) -> Vec<&str> {
        let steps = self.chains.iter().flat_map(|c| c.strands.iter().flatten()).map(|s| &self.houses[s.house]);
        let mut names: Vec<&str> = Vec::new();
        for h in steps {
            names.extend(h.needs().into_iter().chain(h.makes()).filter_map(Item::as_good));
        }
        for h in &self.houses {
            names.extend(h.cost.iter().map(|c| c.0.as_str()));
            names.extend(h.crew.iter().flat_map(|w| w.tools.iter().map(String::as_str)));
        }
        let mut seen = BTreeSet::new();
        names.retain(|n| seen.insert(*n));
        names
    }
}
