// SPDX-License-Identifier: GPL-3.0-or-later

//! Settlers I has no map files and no words for its missions: each is a world
//! number with a password. The numbers are facts anyone sees in the game.

use super::{Campaign, Kind, Mission, MissionMap, mission};
use crate::{Text, files::Files};
use wusel_match::GameId;

/// Password and world number.
const MISSIONS: [(&str, &str); 30] = [
    ("START", "8667715887436237"),
    ("STATION", "2831713285431227"),
    ("UNITY", "4632253338621228"),
    ("WAVE", "8447342476811762"),
    ("EXPORT", "4276472414845177"),
    ("OPTION", "2333577877517478"),
    ("RECORD", "1416541231242884"),
    ("SCALE", "7845187715476348"),
    ("SIGN", "5185768873118642"),
    ("ACORN", "3183215728814883"),
    ("CHOPPER", "4376241846215474"),
    ("GATE", "6371557668231277"),
    ("ISLAND", "8473352672411117"),
    ("LEGION", "1167854231884464"),
    ("PIECE", "2571462671725414"),
    ("RIVAL", "4563653871271587"),
    ("SAVAGE", "7212145428156114"),
    ("XAVER", "4276472414435177"),
    ("BLADE", "7142748441424786"),
    ("BEACON", "6882188351133886"),
    ("PASTURE", "7742136435163436"),
    ("OMNUS", "6764387728224725"),
    ("TRIBUTE", "5848744734731253"),
    ("FOUNTAIN", "6183541838474434"),
    ("CHUDE", "7633126817245833"),
    ("TRAILER", "5554144773646312"),
    ("CANYON", "3122431112682557"),
    ("REPRESS", "2568412624848266"),
    ("YOKI", "3736685353284538"),
    ("PASSIVE", "5471458635555317"),
];

const TRAINING: [&str; 6] = [
    "3762665523225478",
    "1616118277634871",
    "2418554743842118",
    "4454333314864658",
    "4264118313621432",
    "2487251185361288",
];

/// Every mission has a world of this size.
const SIZE: u8 = 3;

pub fn campaigns(files: Option<&mut Files>) -> Vec<Campaign> {
    let installed = files.is_some();
    let world = |number: &str| {
        let path = crate::worlds::path(number, SIZE);
        MissionMap { name: path.as_ref().map_or(String::new(), |p| p.display().to_string()), path: path.filter(|_| installed) }
    };
    let missions = MISSIONS.iter().zip(1..);
    let missions = missions.map(|(&(password, number), i)| mission(i, Text::Game(password.into()), world(number)));
    let training = TRAINING.iter().zip(1..).map(|(number, i)| Mission {
        task: Some(Text::own(format!("catalog-s1-training-{i}-task"))),
        after: Vec::new(),
        ..mission(i, Text::own(format!("catalog-s1-training-{i}")), world(number))
    });
    let campaign = |id: &str, kind, missions: Vec<Mission>| Campaign {
        id: format!("s1:{id}"),
        game: GameId::S1,
        source: "s1".into(),
        kind,
        pack: None,
        title: Text::own(format!("catalog-s1-{id}")),
        story: Some(Text::own(format!("catalog-s1-{id}-story"))),
        tribe: None,
        difficulties: Vec::new(),
        missions,
        installed,
        // one of the language editions' archives, all graphics are in it
        missing: if installed { Vec::new() } else { vec!["SPAE.PA".into()] },
    };
    vec![campaign("missions", Kind::Main, missions.collect()), campaign("training", Kind::Tutorial, training.collect())]
}
