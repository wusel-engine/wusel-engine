// SPDX-License-Identifier: GPL-3.0-or-later

//! Things in the pictures of other games, as a match shows them to whoever wants that.

use crate::picture::{Portrait, layers};
use crate::{Source, Who, s2, s3::is_theirs, wl};
use std::path::Path;
use std::sync::Arc;
use wusel_drawings::wares::Ware;
use wusel_formats_s2::content::{Job, Nation};
use wusel_formats_s2::terrain::Landscape;
use wusel_formats_s3::contents::{Action, Building, Direction, Good, People, Settler};
pub use wusel_looks::guise::Guise;
use wusel_looks::s4_for_s3::{self, table::tribe_for};
use wusel_looks::wardrobe::{Choice, Folders, Own, Wardrobe};
pub use wusel_looks::wardrobe::Style;
use wusel_match::setup::WL_TRIBES;
use wusel_match::{GameId, files};
use wusel_view_s2::look::{self as second, Folk, GoodPlace, Group, Image, Looks, Person, PictureId};
use wusel_view_s2::s2look::S2Look;
use wusel_view_s3::look::{BuildingInfo, Look, Moment, Parts, SettlerInfo};
use wusel_view_s3::s3look::S3Look;
use wusel_view_wl::second::equals::{self, Heap, House};

/// Whose pictures the players of a game see, as their options say.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Worn {
    /// Of buildings, units and goods.
    pub styles: [Style; 3],
    /// Who shows a tribe, by its number, whatever the styles say. (Not in Settlers III.)
    pub guises: Vec<(u8, Guise)>,
}

impl Worn {
    /// Everything looks as always.
    pub fn is_plain(&self) -> bool {
        *self == Self::default()
    }
}

/// `Err`: a game is missing, or cannot be read.
pub fn open(game: GameId, worn: &Worn, color: [u8; 3]) -> Result<Box<dyn Source>, String> {
    if game != GameId::S3 {
        return Ok(Box::new(Clothed::open(game, worn, color)));
    }
    let folder = |game: GameId| files::folder(game).ok_or_else(|| format!("no {}", game.title()));
    Ok(Box::new(Third::open(&folder(GameId::S3)?, &folder(GameId::S4)?, worn.styles, color)?))
}

/// The matches of Settlers I and II, and those of Widelands that look like another game: the same
/// view draws them, with the same wardrobe.
struct Clothed {
    game: GameId,
    looks: Looks,
    /// So many of the looks are the game's own, and have nothing here.
    own: usize,
    color: [u8; 3],
}

/// What nobody else has is shown as always, which is not our matter.
struct Nothing;

impl second::Look for Nothing {
    fn name(&self) -> &str {
        "nothing"
    }

    fn image(&self, _: PictureId) -> Option<Image> {
        None
    }
}

impl Clothed {
    fn open(game: GameId, worn: &Worn, color: [u8; 3]) -> Self {
        let own: Arc<dyn second::Look> = Arc::new(Nothing);
        let mut folders = Folders { two: None, three: files::folder(GameId::S3), four: files::folder(GameId::S4) };
        let place = Landscape::Greenland;
        let (own, count) = match game {
            GameId::Wl => {
                folders.two = files::folder(GameId::S2);
                (Own::Widelands(own), 1)
            }
            GameId::S1 => {
                let second = files::folder(GameId::S2).and_then(|f| S2Look::open(&f, place).ok());
                let second = second.map(|l| Arc::new(l) as Arc<dyn second::Look>);
                let count = 1 + usize::from(second.is_some());
                (Own::First(own, second), count)
            }
            _ => (Own::Second(own), 1),
        };
        let peoples = game.tribes().iter().filter_map(|n| Some((Folk(*n), nation(game, *n)?))).collect();
        let mut wardrobe = Wardrobe::new(folders, place, peoples, own);
        let mut choice = Choice { guises: worn.guises.iter().map(|(n, guise)| (Folk(*n), *guise)).collect(), ..Choice::default() };
        choice.styles[..worn.styles.len()].copy_from_slice(&worn.styles);
        wardrobe.open(&choice);
        Self { game, looks: wardrobe.looks(&choice), own: count, color }
    }

    fn ask(&self, who: Who, group: Group, question: impl Fn(&dyn second::Look, &mut second::Parts) -> bool) -> Option<Portrait> {
        let mut parts = second::Parts::default();
        let number = self.looks.ask_for(Some(Folk(who.home)), group, &mut parts, question)?;
        let look = (number >= self.own).then(|| self.looks.get(number))?;
        Portrait::of(&layers!(look, parts, self.color))
    }

    /// What Widelands calls it without the tribe before it, if that is this one.
    fn of_widelands(who: Who, name: &str) -> Option<&str> {
        let (tribe, own) = wl::parts(name)?;
        (WL_TRIBES.get(usize::from(who.home)) == Some(&tribe)).then_some(own)
    }
}

/// Which nation of Settlers II a tribe looks like if nobody chooses.
fn nation(game: GameId, tribe: u8) -> Option<Nation> {
    match game {
        GameId::S1 => Some(Nation::Romans),
        GameId::Wl => WL_TRIBES.get(usize::from(tribe)).map(|t| equals::nation(t)),
        _ => Nation::ALL.get(usize::from(tribe)).copied(),
    }
}

/// With what lies before the door.
fn house(house: House, nation: Nation) -> second::BuildingInfo {
    let ware = |name: &str| equals::ware(name).thing();
    let heap = match house.heap {
        Heap::Nothing => [None; 3],
        Heap::Good(good) => [Some(good); 3],
        Heap::Ware(name) => [ware(name); 3],
        Heap::Dug(name) => [ware(name), ware(name), ware("pick")],
    };
    let mut info = second::BuildingInfo { own: house.own, heap, ..second::BuildingInfo::new(house.like, nation) };
    if house.tent {
        info.stage = second::Stage::Tent;
    }
    info
}

/// Somebody who does nothing, and has his hands free for his tool.
fn worker(name: &str, nation: Nation) -> Option<second::SettlerInfo> {
    let person = match equals::worker(name).thing()? {
        equals::Who::Worker(job) => Person::Worker(job),
        equals::Who::Soldier => Person::Worker(Job::Private),
        equals::Who::Carrier => Person::Carrier { fat: false },
        equals::Who::Donkey => Person::Donkey,
        equals::Who::Ferry => Person::Boat,
    };
    Some(second::SettlerInfo { clothes: equals::clothes(name), ..s2::standing(person, nation) })
}

impl Source for Clothed {
    fn building(&mut self, who: Who, name: &str) -> Option<Portrait> {
        let nation = nation(self.game, who.home)?;
        let info = match self.game {
            GameId::Wl => house(equals::building(WL_TRIBES[usize::from(who.home)], Self::of_widelands(who, name)?).thing()?, nation),
            _ => s2::house(name, nation)?,
        };
        self.ask(who, Group::Buildings, |l, o| l.building(&info, second::Moment::default(), o))
    }

    fn unit(&mut self, who: Who, name: &str) -> Option<Portrait> {
        let nation = nation(self.game, who.home)?;
        let (name, ship) = match self.game {
            GameId::Wl => (Self::of_widelands(who, name)?, "ship"),
            _ => (name, wusel_s2::numbers::SHIP),
        };
        if name == ship {
            return self.ask(who, Group::Settlers, |l, o| l.ship(&s2::sailing(nation), second::Moment::default(), o));
        }
        let info = match self.game {
            GameId::Wl => worker(name, nation)?,
            _ => s2::standing(s2::person(name)?, nation),
        };
        self.ask(who, Group::Settlers, |l, o| l.settler(&info, second::Moment::default(), o))
    }

    fn good(&mut self, who: Who, name: &str) -> Option<Portrait> {
        let good = match self.game {
            GameId::Wl => equals::ware(name).thing(),
            _ => Some(s2::good_of(name, nation(self.game, who.home)?)?),
        };
        match good {
            Some(good) => self.ask(who, Group::Goods, |l, o| l.good(good, GoodPlace::Icon, o)),
            None => {
                let ware = Ware::of_widelands(name)?;
                self.ask(who, Group::Goods, |l, o| l.foreign_good(ware, GoodPlace::Icon, o))
            }
        }
    }

    fn typical(&self, _tribe: u8) -> String {
        String::new()
    }
}

/// Settlers III in the pictures of IV.
struct Third {
    source: Arc<s4_for_s3::Source>,
    /// Buildings, units and goods.
    shown: [bool; 3],
    /// Of the people somebody asked for last.
    look: Option<(People, s4_for_s3::S4Look)>,
    color: [u8; 3],
}

impl Third {
    /// `three`: the folder of Settlers III, whose sites are the measure.
    fn open(three: &Path, four: &Path, styles: [Style; 3], color: [u8; 3]) -> Result<Self, String> {
        let original = S3Look::open(three).map_err(|e| format!("{e:#}"))?;
        // (nobody goes in and out here)
        let source = s4_for_s3::Source::open(four, Arc::new(original), |_, _| None).map_err(|e| e.to_string())?;
        Ok(Self { source, shown: styles.map(|s| s == Style::SettlersFour), look: None, color })
    }

    fn look(&mut self, who: Who) -> Option<(People, &s4_for_s3::S4Look)> {
        let people = *People::ALL.get(usize::from(who.home))?;
        if self.look.as_ref().is_none_or(|l| l.0 != people) {
            self.look = Some((people, s4_for_s3::S4Look::new(self.source.clone(), tribe_for(people))));
        }
        self.look.as_ref().map(|l| (l.0, &l.1))
    }
}

impl Source for Third {
    fn building(&mut self, who: Who, name: &str) -> Option<Portrait> {
        self.shown[0].then_some(())?;
        let color = self.color;
        let (people, look) = self.look(who)?;
        let kind = Building::from_name(name).filter(|b| is_theirs(people, *b))?;
        let mut parts = Parts::default();
        look.building(&BuildingInfo::new(kind, people), Moment::default(), &mut parts).then_some(())?;
        Portrait::of(&layers!(look, parts, color))
    }

    fn unit(&mut self, who: Who, name: &str) -> Option<Portrait> {
        self.shown[1].then_some(())?;
        let color = self.color;
        let (people, look) = self.look(who)?;
        let kind = Settler::from_name(name).filter(|k| !matches!(k, Settler::Ferry | Settler::CargoShip))?;
        let is_animal = matches!(kind, Settler::Donkey | Settler::WhiteflaggedDonkey);
        let direction = if is_animal { Direction::West } else { Direction::SouthWest };
        let info = SettlerInfo { kind, people, action: Action::NoAction, direction, good: Good::NoMaterial, progress: 0.0 };
        let mut parts = Parts::default();
        look.settler(&info, &mut parts).then_some(())?;
        Portrait::of(&layers!(look, parts, color))
    }

    fn good(&mut self, who: Who, name: &str) -> Option<Portrait> {
        self.shown[2].then_some(())?;
        let color = self.color;
        let (_, look) = self.look(who)?;
        let mut parts = Parts::default();
        look.stack(Good::from_name(name)?, 1, &mut parts).then_some(())?;
        Portrait::of(&layers!(look, parts, color))
    }

    fn typical(&self, _tribe: u8) -> String {
        String::new()
    }
}
