// SPDX-License-Identifier: GPL-3.0-or-later

//! The pictures of other games for a match: which ones the options want, and how they come from
//! the files. Everybody at the screen may see something else; the match knows nothing of it.

use crate::options::{Options, Style};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use wusel_formats_s2::content::Nation;
use wusel_formats_s2::terrain::Landscape;
use wusel_looks::equals::{Tribe, people_for};
use wusel_looks::fitted::{Fitted, Sizes};
use wusel_looks::guise::{Game, Guise};
use wusel_looks::{s3, s4};
use wusel_view_s2::look::{Group, Look, Looks};

/// Groups in which a people has pictures of its own.
const PEOPLES_OWN: [Group; 3] = [Group::Buildings, Group::Settlers, Group::Goods];

/// The folders of the games that can be seen instead.
#[derive(Clone, Debug, Default)]
pub struct Folders {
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
    three: Option<Option<Arc<s3::Source>>>,
    four: Option<Option<Arc<s4::Source>>>,
}

/// What of a match does not change.
#[derive(Clone)]
struct Place {
    folders: Folders,
    landscape: Landscape,
    nations: Vec<Nation>,
    /// The pictures of Settlers II.
    second: Option<Arc<dyn Look>>,
    /// Land and people of Settlers I.
    is_first: bool,
}

impl Place {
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
        let nations = if ground { &self.nations[..] } else { &self.nations[..1] };
        let mut nation = None;
        let look: Arc<dyn Look> = match dress.game() {
            Game::Two => {
                if let Dress::As(Guise::Two(other)) = dress {
                    nation = Some(other);
                }
                self.second.clone()?
            }
            Game::Three => {
                let source = self.three(sources)?;
                let look = match dress {
                    Dress::As(Guise::Three(people)) => s3::S3Look::new(source, people),
                    _ => s3::S3Look::of_nations(source, Nation::ALL.map(people_for)),
                };
                if warm {
                    look.warm(nations, ground);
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
                    look.warm(nations, ground);
                }
                Arc::new(look)
            }
        };
        let sizes = self.is_first.then_some(Sizes::FIRST);
        Some(match (nation, sizes) {
            (None, None) => look,
            _ => Arc::new(Fitted::new(look, nation, sizes)),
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
    peoples: Vec<(Nation, Guise)>,
}

impl Wardrobe {
    /// `nations`: those of the players. `first`: the look of Settlers I in a match on its land;
    /// `second`: that of Settlers II.
    pub fn new(
        folders: Folders,
        landscape: Landscape,
        mut nations: Vec<Nation>,
        first: Option<Arc<dyn Look>>,
        second: Option<Arc<dyn Look>>,
    ) -> Self {
        nations.sort_by_key(|n| *n as usize);
        nations.dedup();
        let place = Place { folders, landscape, nations, second: second.clone(), is_first: first.is_some() };
        let own = first.into_iter().chain(second).collect();
        Self { place, sources: Sources::default(), own, others: Vec::new() }
    }

    fn has(&self, game: Game) -> bool {
        match game {
            Game::Two => self.place.second.is_some(),
            Game::Three => self.place.folders.three.is_some() && !matches!(self.sources.three, Some(None)),
            Game::Four => self.place.folders.four.is_some() && !matches!(self.sources.four, Some(None)),
        }
    }

    fn plan(&self, options: &Options) -> Vec<Wish> {
        let is_first = self.place.is_first;
        let plan = |(group, style): (Group, Style)| {
            let game = match style {
                Style::Original => None,
                Style::SettlersFour => Some(Game::Four),
                Style::SettlersThree => Some(Game::Three),
                Style::SettlersTwo => is_first.then_some(Game::Two),
            };
            let game = game.filter(|g| self.has(*g));
            let guise = |&nation: &Nation| {
                let chosen = if is_first { options.first } else { options.guises[nation as usize] };
                let fits = || Some(Guise::for_nation(nation, game?, |g| self.has(g)));
                let guise = chosen.filter(|g| self.has(g.game())).or_else(fits)?;
                // (what the group shows of this nation anyway)
                let usual = match game {
                    Some(Game::Four) => Some(Guise::Four(Tribe::for_nation(nation))),
                    Some(Game::Three) => Some(Guise::Three(people_for(nation))),
                    Some(Game::Two) => Some(Guise::Two(nation)),
                    None => (!is_first).then_some(Guise::Two(nation)),
                };
                (Some(guise) != usual).then_some((nation, guise))
            };
            let peoples = match PEOPLES_OWN.contains(&group) {
                true => self.place.nations.iter().filter_map(guise).collect(),
                false => Vec::new(),
            };
            Wish { group, game, peoples }
        };
        Group::ALL.into_iter().zip(options.styles).map(plan).collect()
    }

    /// Which looks the options want that nobody has opened yet.
    fn missing(&self, options: &Options) -> Vec<Dress> {
        let mut wanted: Vec<Dress> = Vec::new();
        for wish in self.plan(options) {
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
    pub fn open(&mut self, options: &Options) {
        for dress in self.missing(options) {
            let look = self.place.open(dress, &mut self.sources, false);
            self.others.push((dress, look));
        }
    }

    /// The same for a thread while the match goes on. `None`: everything is there.
    pub fn fetch(&self, options: &Options) -> Option<impl FnOnce() -> Fetched + Send + 'static> {
        let missing = self.missing(options);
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
    pub fn looks(&self, options: &Options) -> Looks {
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
        for Wish { group, game, peoples } in self.plan(options) {
            if let Some(&number) = game.and_then(|g| numbers.get(&Dress::Game(g))) {
                looks.prefer(group, number);
            }
            for (nation, guise) in peoples {
                looks.prefer_for(nation, group, numbers.get(&Dress::As(guise)).copied());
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

    fn wardrobe(three: bool, four: bool) -> Wardrobe {
        let folder = |there: bool| there.then(|| PathBuf::from("nowhere"));
        let folders = Folders { three: folder(three), four: folder(four) };
        let nations = vec![Nation::Africans, Nation::Romans, Nation::Africans, Nation::Japanese];
        Wardrobe::new(folders, Landscape::Greenland, nations, None, Some(Arc::new(Nothing)))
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

    fn style(style: Style) -> Options {
        Options::recommended().with_style(style)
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
        let mut options = style(Style::SettlersFour);
        options.guises[Nation::Africans as usize] = Some(Four(Tribe::Dark));
        options.guises[Nation::Japanese as usize] = Some(Two(Nation::Japanese));
        options.guises[Nation::Romans as usize] = Some(Three(People::Amazon));
        options.guises[Nation::Vikings as usize] = Some(Three(People::Roman));
        let all = wardrobe(true, true).missing(&options);
        let (dark, own) = (As(Four(Tribe::Dark)), As(Two(Nation::Japanese)));
        assert_eq!(all, [Game(super::Game::Four), As(Three(People::Amazon)), own, dark]);
        let less = wardrobe(false, true).missing(&options);
        assert_eq!(less, [Game(super::Game::Four), own, dark]);
        // among the originals, too; there the Japanese are themselves anyway
        options.styles = [Style::Original; Group::ALL.len()];
        assert_eq!(wardrobe(true, true).missing(&options), [As(Three(People::Amazon)), dark]);
        options.guises = [None; 4];
        assert!(wardrobe(true, true).missing(&options).is_empty());
    }

    #[test]
    fn settlers_one_has_a_choice_of_its_own() {
        use {Dress::*, Guise::*};
        let mut first = wardrobe(true, true);
        first.place.is_first = true;
        first.place.nations = vec![Nation::Romans];
        let mut options = style(Style::SettlersTwo);
        options.guises = [Some(Three(People::Amazon)); 4];
        assert_eq!(first.missing(&options), [Game(super::Game::Two)]);
        options.first = Some(Two(Nation::Vikings));
        assert_eq!(first.missing(&options), [Game(super::Game::Two), As(Two(Nation::Vikings))]);
        options.styles = [Style::Original; Group::ALL.len()];
        assert_eq!(first.missing(&options), [As(Two(Nation::Vikings))]);
        // Settlers II knows no pictures of itself but its own
        assert!(wardrobe(true, true).missing(&style(Style::SettlersTwo)).is_empty());
    }

    #[test]
    fn files_that_cannot_be_read_are_tried_once() {
        let mut wardrobe = wardrobe(true, true);
        let options = style(Style::SettlersFour);
        while let Some(fetch) = wardrobe.fetch(&options) {
            let fetched = fetch();
            assert!(fetched.looks.iter().all(|l| l.1.is_none()));
            wardrobe.add(fetched);
        }
        assert_eq!(wardrobe.looks(&options).len(), 1, "only its own");
    }
}
