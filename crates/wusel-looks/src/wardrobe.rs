// SPDX-License-Identifier: GPL-3.0-or-later

//! The pictures of other games for a match: which ones the options want, and how they come from
//! the files. Everybody at the screen may see something else; the match knows nothing of it.

use crate::equals::{Tribe, people_for};
use crate::fitted::{Fitted, Sizes};
use crate::guise::{Game, Guise};
use crate::{s3, s4};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use wusel_formats_s2::content::Nation;
use wusel_formats_s2::terrain::Landscape;
use wusel_view_s2::look::{Folk, Group, Look, Looks};
use wusel_view_s2::s2look::S2Look;

/// Whose pictures are drawn. Without the files of that game, or where it has nothing that fits,
/// the match's own game answers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Style {
    /// Those of the match's own game.
    #[default]
    Original,
    SettlersFour,
    SettlersThree,
    /// For matches of Settlers I and Widelands.
    SettlersTwo,
}

/// What the options say.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Choice {
    /// The pictures of each group, in the order of [`Group::ALL`].
    pub styles: [Style; Group::ALL.len()],
    /// Who shows a people, whatever the styles say about its houses, people and goods. All
    /// others look like whoever fits them in the pictures that the styles name.
    pub guises: Vec<(Folk, Guise)>,
}

/// The game of a match, with its own pictures.
pub enum Own {
    /// Settlers I, and Settlers II for what it does not have, if there is one.
    First(Arc<dyn Look>, Option<Arc<dyn Look>>),
    Second(Arc<dyn Look>),
    /// Settlers II is a game like the others then, see [`Folders::two`].
    Widelands(Arc<dyn Look>),
}

/// Groups in which a people has pictures of its own.
const PEOPLES_OWN: [Group; 3] = [Group::Buildings, Group::Settlers, Group::Goods];

/// The folders of the games that can be seen instead.
#[derive(Clone, Debug, Default)]
pub struct Folders {
    /// In a match of Widelands; the others have opened it already.
    pub two: Option<PathBuf>,
    pub three: Option<PathBuf>,
    pub four: Option<PathBuf>,
}

/// One look among those of a match.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Dress {
    /// A whole game, each nation as the people that fits it.
    Game(Game),
    /// Everybody as one people.
    As(Guise),
}

impl Dress {
    fn game(self) -> Game {
        match self {
            Self::Game(game) => game,
            Self::As(guise) => guise.game(),
        }
    }
}

/// Files that are open, or were tried in vain.
#[derive(Clone, Default)]
struct Sources {
    two: Option<Option<Arc<dyn Look>>>,
    three: Option<Option<Arc<s3::Source>>>,
    four: Option<Option<Arc<s4::Source>>>,
}

/// What of a match does not change.
#[derive(Clone)]
struct Place {
    folders: Folders,
    landscape: Landscape,
    /// Everybody in the match, and the nation of Settlers II that is most like them.
    peoples: Vec<(Folk, Nation)>,
    /// Its own pictures are those of Settlers II.
    is_second: bool,
    /// How large things are on its land, if that is not Settlers II's.
    sizes: Option<Sizes>,
}

impl Place {
    fn two(&self, sources: &mut Sources) -> Option<Arc<dyn Look>> {
        let open = || {
            let look = S2Look::open(self.folders.two.as_ref()?, self.landscape);
            let look = look.inspect_err(|e| log::warn!("no graphics of Settlers II: {e:#}")).ok()?;
            Some(Arc::new(look) as _)
        };
        sources.two.get_or_insert_with(open).clone()
    }

    fn three(&self, sources: &mut Sources) -> Option<Arc<s3::Source>> {
        let open = || {
            let look = s3::Source::open(self.folders.three.as_ref()?, self.landscape);
            look.inspect_err(|e| log::warn!("no graphics of Settlers III: {e}")).ok()
        };
        sources.three.get_or_insert_with(open).clone()
    }

    fn four(&self, sources: &mut Sources) -> Option<Arc<s4::Source>> {
        let open = || {
            let look = s4::Source::open(self.folders.four.as_ref()?, self.landscape);
            look.inspect_err(|e| log::warn!("no graphics of Settlers IV: {e:#}")).ok()
        };
        sources.four.get_or_insert_with(open).clone()
    }

    /// `warm`: does everything that takes a while at once.
    fn open(&self, dress: Dress, sources: &mut Sources, warm: bool) -> Option<Arc<dyn Look>> {
        let ground = matches!(dress, Dress::Game(_));
        let mut nations: Vec<Nation> = self.peoples.iter().map(|p| p.1).collect();
        nations.sort_by_key(|n| *n as usize);
        nations.dedup();
        if !ground {
            nations.truncate(1);
        }
        let mut nation = None;
        let look: Arc<dyn Look> = match dress.game() {
            Game::Two => {
                if let Dress::As(Guise::Two(other)) = dress {
                    nation = Some(other);
                }
                self.two(sources)?
            }
            Game::Three => {
                let source = self.three(sources)?;
                let look = match dress {
                    Dress::As(Guise::Three(people)) => s3::S3Look::new(source, people),
                    _ => s3::S3Look::of_nations(source, Nation::ALL.map(people_for)),
                };
                if warm {
                    look.warm(&nations, ground);
                }
                Arc::new(look)
            }
            Game::Four => {
                let source = self.four(sources)?;
                let look = match dress {
                    Dress::As(Guise::Four(tribe)) => s4::S4Look::new(source, tribe),
                    _ => s4::S4Look::of_nations(source, Nation::ALL.map(Tribe::for_nation)),
                };
                if warm {
                    look.warm(&nations, ground);
                }
                Arc::new(look)
            }
        };
        Some(match (nation, self.sizes) {
            (None, None) => look,
            (_, sizes) => Arc::new(Fitted::new(look, nation, sizes)),
        })
    }
}

/// What a thread brings.
pub struct Fetched {
    sources: Sources,
    looks: Vec<(Dress, Option<Arc<dyn Look>>)>,
}

/// All looks of a match that have been open. Their numbers stay while it goes on.
pub struct Wardrobe {
    place: Place,
    sources: Sources,
    /// The match's own, asked in this order for what the others do not have.
    own: Vec<Arc<dyn Look>>,
    /// In the order in which they came; `None`: tried in vain.
    others: Vec<(Dress, Option<Arc<dyn Look>>)>,
}

/// What the options want for one group.
struct Wish {
    group: Group,
    /// `None`: the match's own pictures.
    game: Option<Game>,
    /// Those who look like somebody else than `game` says.
    peoples: Vec<(Folk, Guise)>,
}

impl Wardrobe {
    /// `peoples`: those of the players, each with the nation of Settlers II that is most like it.
    pub fn new(folders: Folders, landscape: Landscape, mut peoples: Vec<(Folk, Nation)>, own: Own) -> Self {
        peoples.sort_by_key(|p| p.0.0);
        peoples.dedup();
        let (is_second, sizes) = match &own {
            Own::First(..) => (false, Some(Sizes::FIRST)),
            Own::Second(_) => (true, None),
            Own::Widelands(_) => (false, Some(Sizes::WIDELANDS)),
        };
        let (own, two) = match own {
            Own::First(first, second) => (std::iter::once(first).chain(second.clone()).collect(), Some(second)),
            Own::Second(second) => (vec![second.clone()], Some(Some(second))),
            Own::Widelands(own) => (vec![own], None),
        };
        let place = Place { folders, landscape, peoples, is_second, sizes };
        Self { place, sources: Sources { two, ..Default::default() }, own, others: Vec::new() }
    }

    /// In a match of Settlers I.
    pub fn is_first(&self) -> bool {
        self.place.sizes == Some(Sizes::FIRST)
    }

    fn has(&self, game: Game) -> bool {
        let Folders { two, three, four } = &self.place.folders;
        let Sources { two: second, three: third, four: fourth } = &self.sources;
        match game {
            Game::Two => second.as_ref().map_or(two.is_some(), Option::is_some),
            Game::Three => third.as_ref().map_or(three.is_some(), Option::is_some),
            Game::Four => fourth.as_ref().map_or(four.is_some(), Option::is_some),
        }
    }

    fn plan(&self, choice: &Choice) -> Vec<Wish> {
        let is_second = self.place.is_second;
        let plan = |(group, style): (Group, Style)| {
            let game = match style {
                Style::Original => None,
                Style::SettlersFour => Some(Game::Four),
                Style::SettlersThree => Some(Game::Three),
                Style::SettlersTwo => (!is_second).then_some(Game::Two),
            };
            let game = game.filter(|g| self.has(*g));
            let guise = |&(folk, nation): &(Folk, Nation)| {
                let chosen = choice.guises.iter().find(|g| g.0 == folk).map(|g| g.1);
                let fits = || Some(Guise::for_nation(nation, game?, |g| self.has(g)));
                let guise = chosen.filter(|g| self.has(g.game())).or_else(fits)?;
                // (what the group shows of this people anyway)
                let usual = match game {
                    Some(Game::Four) => Some(Guise::Four(Tribe::for_nation(nation))),
                    Some(Game::Three) => Some(Guise::Three(people_for(nation))),
                    Some(Game::Two) => Some(Guise::Two(nation)),
                    None => is_second.then_some(Guise::Two(nation)),
                };
                (Some(guise) != usual).then_some((folk, guise))
            };
            let peoples = match PEOPLES_OWN.contains(&group) {
                true => self.place.peoples.iter().filter_map(guise).collect(),
                false => Vec::new(),
            };
            Wish { group, game, peoples }
        };
        Group::ALL.into_iter().zip(choice.styles).map(plan).collect()
    }

    /// Which looks the options want that nobody has opened yet.
    fn missing(&self, choice: &Choice) -> Vec<Dress> {
        let mut wanted: Vec<Dress> = Vec::new();
        for wish in self.plan(choice) {
            let peoples = wish.peoples.into_iter().map(|(_, guise)| Dress::As(guise));
            for dress in wish.game.map(Dress::Game).into_iter().chain(peoples) {
                if !wanted.contains(&dress) && self.others.iter().all(|o| o.0 != dress) {
                    wanted.push(dress);
                }
            }
        }
        wanted
    }

    /// Opens what the options want, for a match that begins.
    pub fn open(&mut self, choice: &Choice) {
        for dress in self.missing(choice) {
            let look = self.place.open(dress, &mut self.sources, false);
            self.others.push((dress, look));
        }
    }

    /// The same for a thread while the match goes on. `None`: everything is there.
    pub fn fetch(&self, choice: &Choice) -> Option<impl FnOnce() -> Fetched + Send + 'static> {
        let missing = self.missing(choice);
        let (place, mut sources) = (self.place.clone(), self.sources.clone());
        (!missing.is_empty()).then(|| {
            move || {
                let open = |dress| (dress, place.open(dress, &mut sources, true));
                let looks = missing.into_iter().map(open).collect();
                Fetched { sources, looks }
            }
        })
    }

    pub fn add(&mut self, fetched: Fetched) {
        self.sources = fetched.sources;
        self.others.extend(fetched.looks);
    }

    /// The looks in the order that the options want, as far as they are open.
    pub fn looks(&self, choice: &Choice) -> Looks {
        let mut looks = Looks::new(Vec::new());
        for look in &self.own {
            looks.share(look.clone());
        }
        let mut numbers = HashMap::new();
        for (dress, look) in &self.others {
            if let Some(look) = look {
                numbers.insert(*dress, looks.lend(look.clone()));
            }
        }
        for Wish { group, game, peoples } in self.plan(choice) {
            if let Some(&number) = game.and_then(|g| numbers.get(&Dress::Game(g))) {
                looks.prefer(group, number);
            }
            for (folk, guise) in peoples {
                looks.prefer_for(folk, group, numbers.get(&Dress::As(guise)).copied());
            }
        }
        looks
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wusel_formats_s3::contents::People;
    use wusel_view_s2::look::{Image, PictureId};

    fn folders(two: bool, three: bool, four: bool) -> Folders {
        let folder = |there: bool| there.then(|| PathBuf::from("nowhere"));
        Folders { two: folder(two), three: folder(three), four: folder(four) }
    }

    fn wardrobe(three: bool, four: bool) -> Wardrobe {
        let nations = [Nation::Africans, Nation::Romans, Nation::Africans, Nation::Japanese];
        let peoples = nations.map(|n| (n.into(), n)).to_vec();
        Wardrobe::new(folders(false, three, four), Landscape::Greenland, peoples, Own::Second(Arc::new(Nothing)))
    }

    struct Nothing;

    impl Look for Nothing {
        fn name(&self) -> &str {
            "nothing"
        }

        fn image(&self, _: PictureId) -> Option<Image> {
            None
        }
    }

    fn style(style: Style) -> Choice {
        Choice { styles: [style; Group::ALL.len()], guises: Vec::new() }
    }

    #[test]
    fn only_what_is_seen_is_opened() {
        use {Dress::*, Guise::*};
        assert!(wardrobe(true, true).missing(&style(Style::Original)).is_empty());
        let egyptian = As(Three(People::Egyptian));
        let asian = As(Three(People::Asian));
        let four = style(Style::SettlersFour);
        assert_eq!(wardrobe(true, true).missing(&four), [Game(super::Game::Four), asian, egyptian]);
        assert_eq!(wardrobe(false, true).missing(&four), [Game(super::Game::Four)]);
        assert!(wardrobe(true, false).missing(&four).is_empty(), "the original stays");
        assert_eq!(wardrobe(true, true).missing(&style(Style::SettlersThree)), [Game(super::Game::Three)]);
    }

    #[test]
    fn a_choice_counts_where_its_files_are() {
        use {Dress::*, Guise::*};
        let mut choice = style(Style::SettlersFour);
        choice.guises = vec![
            (Nation::Romans.into(), Three(People::Amazon)),
            (Nation::Vikings.into(), Three(People::Roman)),
            (Nation::Japanese.into(), Two(Nation::Japanese)),
            (Nation::Africans.into(), Four(Tribe::Dark)),
        ];
        let all = wardrobe(true, true).missing(&choice);
        let (dark, own) = (As(Four(Tribe::Dark)), As(Two(Nation::Japanese)));
        assert_eq!(all, [Game(super::Game::Four), As(Three(People::Amazon)), own, dark]);
        let less = wardrobe(false, true).missing(&choice);
        assert_eq!(less, [Game(super::Game::Four), own, dark]);
        // among the originals, too; there the Japanese are themselves anyway
        choice.styles = [Style::Original; Group::ALL.len()];
        assert_eq!(wardrobe(true, true).missing(&choice), [As(Three(People::Amazon)), dark]);
        choice.guises.clear();
        assert!(wardrobe(true, true).missing(&choice).is_empty());
    }

    #[test]
    fn other_games_can_look_like_settlers_two() {
        use {Dress::*, Guise::*};
        let two = style(Style::SettlersTwo);
        let vikings = As(Two(Nation::Vikings));
        // Settlers II knows no pictures of itself but its own
        assert!(wardrobe(true, true).missing(&two).is_empty());
        let peoples = vec![(Nation::Romans.into(), Nation::Romans)];
        let own = Own::First(Arc::new(Nothing), Some(Arc::new(Nothing)));
        let first = Wardrobe::new(folders(false, true, true), Landscape::Greenland, peoples, own);
        assert_eq!(first.missing(&two), [Game(super::Game::Two)]);
        let mut choice = Choice { guises: vec![(Nation::Romans.into(), Two(Nation::Vikings))], ..two.clone() };
        assert_eq!(first.missing(&choice), [Game(super::Game::Two), vikings]);
        choice.styles = [Style::Original; Group::ALL.len()];
        assert_eq!(first.missing(&choice), [vikings]);
        // Two tribes of Widelands that look like the same nation have a choice each.
        let peoples = vec![(Folk(4), Nation::Vikings), (Folk(7), Nation::Vikings), (Folk(4), Nation::Vikings)];
        let match_of = |second| Wardrobe::new(folders(second, false, false), Landscape::Greenland, peoples.clone(), Own::Widelands(Arc::new(Nothing)));
        let choice = Choice { guises: vec![(Folk(7), Two(Nation::Romans))], ..two };
        assert_eq!(match_of(true).missing(&choice), [Game(super::Game::Two), As(Two(Nation::Romans))]);
        assert!(match_of(false).missing(&choice).is_empty(), "Widelands stays as it is");
    }

    #[test]
    fn files_that_cannot_be_read_are_tried_once() {
        let mut wardrobe = wardrobe(true, true);
        let choice = style(Style::SettlersFour);
        while let Some(fetch) = wardrobe.fetch(&choice) {
            let fetched = fetch();
            assert!(fetched.looks.iter().all(|l| l.1.is_none()));
            wardrobe.add(fetched);
        }
        assert_eq!(wardrobe.looks(&choice).len(), 1, "only its own");
    }
}
