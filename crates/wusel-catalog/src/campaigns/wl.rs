// SPDX-License-Identifier: GPL-3.0-or-later

//! Widelands: its tutorials, its campaigns and the scenarios that stand alone,
//! as its own lists name them.

use super::{Campaign, Difficulty, Kind, Mission, game, map_file, missing, mission};
use crate::{Language, Text, files::Files};
use wusel_formats_wl::campaigns::{TEXTS, about, read};
use wusel_formats_wl::po::Texts;
use wusel_match::GameId;

/// Scenarios for one player that belong to no campaign.
const SINGLE: [&str; 2] = ["The_Green_Plateau", "Along_The_River"];
const LEVELS: [Difficulty; 3] = [Difficulty::Easy, Difficulty::Normal, Difficulty::Hard];

fn some(text: String) -> Option<String> {
    Some(text).filter(|t| !t.trim().is_empty())
}

struct Shelf<'a> {
    own: Option<&'a wusel_formats_wl::Files>,
    texts: Texts,
}

impl Shelf<'_> {
    /// `row`: every mission is opened by the one before.
    fn missions(&self, files: &mut Option<&mut Files>, folder: &str, names: &[String], row: bool) -> Vec<Mission> {
        let one = |(i, name): (usize, &String)| {
            let place = format!("{folder}/{name}.wmf");
            let (title, story) = self.own.and_then(|own| about(own, &place, &self.texts)).unwrap_or_default();
            let title = game(some(title)).unwrap_or(Text::Game(name.replace('_', " ")));
            let mut m = mission(i, title, map_file(files, place));
            m.id = name.clone();
            m.story = game(some(story));
            if !row {
                m.after = Vec::new();
            }
            m
        };
        (1..).zip(names).map(one).collect()
    }
}

pub fn campaigns(mut files: Option<&mut Files>, language: Language) -> Vec<Campaign> {
    let mut own = wusel_formats_wl::Files::new();
    let there = files.as_ref().is_some_and(|f| own.mount("", f.root()).is_ok());
    let texts = Texts::of(&own, language.tag(), &[TEXTS]);
    let list = if there { read(&own, &texts).inspect_err(|e| log::warn!("Widelands' campaigns: {e}")).unwrap_or_default() } else { Default::default() };
    let shelf = Shelf { own: there.then_some(&own), texts };
    let campaign = |id: &str, kind, title, missions: Vec<Mission>| Campaign {
        id: format!("wl:{id}"),
        game: GameId::Wl,
        source: "wl".into(),
        kind,
        pack: None,
        title,
        story: None,
        tribe: None,
        difficulties: Vec::new(),
        missing: missing(&missions),
        missions,
        installed: there,
    };
    let lessons = shelf.missions(&mut files, "campaigns", &list.tutorials, false);
    let mut all = vec![campaign("tutorials", Kind::Tutorial, Text::own("catalog-wl-tutorials"), lessons)];
    all[0].story = Some(Text::own("catalog-wl-tutorials-story"));
    for c in &list.campaigns {
        let missions = shelf.missions(&mut files, "campaigns", &c.scenarios, true);
        // (named by its people: a campaign has no name of its own there)
        all.push(Campaign {
            story: game(some(c.story.clone())),
            tribe: some(c.tribe.clone()),
            difficulties: LEVELS[..c.difficulties.len().min(LEVELS.len())].to_vec(),
            ..campaign(&c.tribe, Kind::Main, Text::Game(c.title.clone()), missions)
        });
    }
    let single = shelf.missions(&mut files, "maps/SP_Scenarios", &SINGLE.map(String::from), false);
    let mut single = campaign("single", Kind::Single, Text::own("catalog-wl-single"), single);
    single.story = Some(Text::own("catalog-wl-single-story"));
    all.push(single);
    all
}
