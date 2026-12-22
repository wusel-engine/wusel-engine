// Copyright (C) CrazyL, Spikeone, ArthurMurray47 and the Settlers Freaks (sf-team at siedler25.org)
//
// Ported from s25client (https://github.com/Return-To-The-Roots/s25client), commit ae98f3f488e6,
// data/RTTR/campaigns/roman/MISS200.lua to MISS209.lua
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! The ten chapters of the Romans.
//!
//! Every chapter ends at a gate: whoever owns the land it stands on has opened it.
//!
//! Return to the Roots and the game's own scripts differ in places; here it is as in the
//! latest edition of the game. The older ones have two other lines: in the first chapter the
//! land at (34, 29) instead of a finished barracks, and in the ninth a text at the end that
//! does not exist.

use super::Trigger::{Built, Contact, Explored, Found, Land, Occupied, Stock};
use super::{Campaign, Character, Event, Goods, Mission, MissionId, Seat};
use crate::animals::Species as S;
use crate::data::{BuildingType as B, Good as G, Job as J};
use crate::ground::ResourceKind as R;

const fn new(id: u8, when: &'static [super::Trigger]) -> Event {
    Event::new(id, when)
}

#[rustfmt::skip]
pub static MISSIONS: [Mission; 10] = [
    Mission {
        id: MissionId { campaign: Campaign::Roman, number: 1 },
        name: "1",
        map: "DATA/MAPS/MISS200.WLD",
        seats: &[
            Seat {
                character: Character::Octavius,
                friends: &[],
                hq: Some((33, 39)),
                houses: &[],
                stock: Some(Goods {
                    goods: &[
                        (G::Boards, 15), (G::Stones, 12), (G::Fish, 2), (G::Meat, 2), (G::Bread, 4),
                        (G::Water, 12), (G::Beer, 12), (G::Coal, 20),
                    ],
                    people: &[
                        (J::Helper, 40), (J::Woodcutter, 8), (J::Fisher, 4), (J::Forester, 4),
                        (J::Carpenter, 3), (J::Stonemason, 4), (J::Hunter, 4), (J::Farmer, 6),
                        (J::Miller, 3), (J::Baker, 3), (J::Butcher, 3), (J::Miner, 8), (J::PigBreeder, 4),
                        (J::IronFounder, 4), (J::Minter, 4), (J::Metalworker, 4), (J::Armorer, 4),
                        (J::Builder, 4), (J::Planner, 4), (J::Geologist, 4), (J::Private, 8),
                        (J::Scout, 8), (J::PackDonkey, 15),
                    ],
                }),
            },
        ],
        forbidden: &[
            B::Forester, B::Fishery, B::Hunter, B::Farm, B::PigFarm, B::DonkeyBreeder, B::Slaughterhouse,
            B::Mill, B::Bakery, B::IronSmelter, B::Metalworks, B::Armory, B::Mint, B::Shipyard, B::Brewery,
            B::GoldMine, B::IronMine, B::CoalMine, B::GraniteMine, B::Storehouse, B::HarborBuilding,
            B::Barracks, B::Guardhouse, B::Watchtower, B::Fortress, B::LookoutTower, B::Well, B::Catapult,
        ],
        animals: &[
            (S::Duck, 3, (41, 44)), (S::WhiteRabbit, 1, (30, 36)), (S::GreyRabbit, 1, (28, 37)),
        ],
        gate: Some((14, 8)),
        barriers: &[],
        tent: true,
        events: &[
            new(8, &[]).says(0).with_hint(),
            new(3, &[Built(B::Woodcutter), Built(B::Quarry), Built(B::Sawmill)])
                .task(1).says(2).with_hint().allows(&[B::Forester]),
            new(7, &[Built(B::Forester)]).after(3).task(3).says(4).with_hint().allows(&[B::Barracks]),
            // Older editions ask for the land at (34, 29) instead.
            new(16, &[Built(B::Barracks)]).after(7).task(5).says(6).with_hint(),
            new(10, &[Found(R::Iron)]).after(16).task(7).says(8).with_hint()
                .allows(&[B::IronMine, B::IronSmelter, B::Armory, B::Hunter, B::Fishery]),
            new(14, &[Built(B::IronMine), Built(B::IronSmelter), Built(B::Armory)])
                .after(10).task(9).says(10).with_hint(),
            new(20, &[Occupied((39, 19))]).after(14).task(11).says(12).with_hint().allows(&[B::Farm]),
            new(17, &[Found(R::Gold)]).says(14).allows(&[B::Mint, B::GoldMine]),
            new(18, &[Found(R::Coal)]).says(16).allows(&[B::CoalMine]),
            new(19, &[Found(R::Granite)]).says(18).allows(&[B::GraniteMine]),
            new(24, &[Found(R::Water)]).says(20).allows(&[B::Well]),
            new(25, &[Stock(G::Coins, 1)]).says(22),
            new(21, &[Built(B::Farm)]).says(24).allows(&[B::PigFarm, B::Mill]),
            new(22, &[Built(B::PigFarm)]).says(26).allows(&[B::Slaughterhouse]),
            new(23, &[Built(B::Mill)]).says(28).allows(&[B::Bakery]),
            new(26, &[Explored((14, 8))]).says(30),
            new(99, &[Occupied((14, 8))]).says(100).with_hint().wins(),
        ],
    },
    Mission {
        id: MissionId { campaign: Campaign::Roman, number: 2 },
        name: "2",
        map: "DATA/MAPS/MISS201.WLD",
        seats: &[
            Seat {
                character: Character::Octavius,
                friends: &[],
                hq: Some((14, 77)),
                houses: &[],
                stock: Some(Goods {
                    goods: &[
                        (G::Boards, 50), (G::Stones, 50), (G::Fish, 20), (G::Meat, 20), (G::Bread, 20),
                        (G::Water, 10), (G::Coal, 10), (G::Sword, 10), (G::ShieldRomans, 10), (G::Boat, 4),
                    ],
                    people: &[
                        (J::Helper, 50), (J::Woodcutter, 15), (J::Fisher, 8), (J::Forester, 10),
                        (J::Carpenter, 5), (J::Stonemason, 5), (J::Hunter, 3), (J::Farmer, 8),
                        (J::Miller, 5), (J::Baker, 5), (J::Butcher, 5), (J::Miner, 10), (J::Brewer, 1),
                        (J::PigBreeder, 5), (J::DonkeyBreeder, 5), (J::IronFounder, 5), (J::Minter, 5),
                        (J::Metalworker, 3), (J::Armorer, 3), (J::Builder, 12), (J::Planner, 6),
                        (J::Geologist, 4), (J::Private, 30), (J::Scout, 5),
                    ],
                }),
            },
            Seat {
                character: Character::Shaka,
                friends: &[0],
                hq: Some((44, 11)),
                houses: &[(B::Catapult, (41, 16)), (B::Woodcutter, (42, 18)), (B::Forester, (43, 16)), (B::Sawmill, (45, 16))],
                stock: Some(Goods {
                    goods: &[
                        (G::Wood, 40), (G::Boards, 30), (G::Stones, 50), (G::Fish, 30), (G::Meat, 1),
                        (G::Beer, 5), (G::Coal, 10),
                    ],
                    people: &[
                        (J::Helper, 50), (J::Woodcutter, 15), (J::Fisher, 10), (J::Forester, 10),
                        (J::Carpenter, 10), (J::Stonemason, 10), (J::Hunter, 5), (J::Farmer, 5),
                        (J::Miller, 5), (J::Baker, 5), (J::Butcher, 5), (J::Miner, 10), (J::Brewer, 5),
                        (J::PigBreeder, 5), (J::DonkeyBreeder, 5), (J::IronFounder, 5), (J::Minter, 5),
                        (J::Metalworker, 5), (J::Armorer, 5), (J::Builder, 15), (J::Planner, 10),
                        (J::Geologist, 5), (J::Private, 12), (J::Scout, 10),
                    ],
                }),
            },
        ],
        forbidden: &[
            B::Shipyard, B::Brewery, B::Storehouse, B::HarborBuilding, B::Guardhouse, B::Watchtower,
            B::Fortress, B::LookoutTower, B::Catapult,
        ],
        animals: &[
            (S::Duck, 1, (43, 24)), (S::Duck, 1, (16, 21)), (S::Duck, 3, (33, 50)), (S::Duck, 3, (29, 29)),
            (S::WhiteRabbit, 3, (16, 76)), (S::GreyRabbit, 3, (17, 75)),
        ],
        gate: Some((48, 9)),
        barriers: &[],
        tent: false,
        events: &[
            new(4, &[]).says(0).with_hint(),
            new(3, &[Explored((20, 63))]).says(2).with_hint().allows(&[B::Brewery]),
            new(0, &[Explored((18, 56))]).says(4).with_hint().allows(&[B::Guardhouse]),
            new(1, &[Explored((31, 61))]).says(6).with_hint().allows(&[B::Watchtower]),
            new(2, &[Explored((33, 73))]).says(8).with_hint().allows(&[B::Fortress]),
            new(5, &[Explored((19, 43))]).says(10),
            new(6, &[Land(800)]).says(12).allows(&[B::Storehouse]),
            new(10, &[Contact(1)]).says(14).with_hint(),
            new(20, &[Explored((41, 16))]).says(16).with_hint(),
            // The place of the catapult; there is no text for this.
            new(21, &[Occupied((41, 16))]).task(17).allows(&[B::Catapult]),
            new(99, &[Occupied((48, 9))]).says(18).with_hint().wins(),
        ],
    },
    Mission {
        id: MissionId { campaign: Campaign::Roman, number: 3 },
        name: "3",
        map: "DATA/MAPS/MISS202.WLD",
        seats: &[
            Seat {
                character: Character::Octavius,
                friends: &[],
                hq: Some((25, 97)),
                houses: &[],
                stock: Some(Goods {
                    goods: &[
                        (G::Wood, 20), (G::Boards, 50), (G::Stones, 46), (G::Ham, 6), (G::Grain, 10),
                        (G::Flour, 8), (G::Fish, 4), (G::Meat, 3), (G::Bread, 6), (G::Water, 20),
                        (G::Beer, 8), (G::Coal, 30), (G::IronOre, 15), (G::Gold, 8), (G::Iron, 10),
                        (G::Coins, 4), (G::Tongs, 4), (G::Axe, 2), (G::Saw, 5), (G::PickAxe, 4),
                        (G::Hammer, 3), (G::Shovel, 4), (G::Crucible, 5), (G::RodAndLine, 2),
                        (G::Scythe, 3), (G::Cleaver, 1), (G::RollingPin, 2), (G::Bow, 3), (G::Sword, 3),
                        (G::ShieldRomans, 4), (G::Boat, 15),
                    ],
                    people: &[
                        (J::Helper, 100), (J::Woodcutter, 4), (J::Fisher, 2), (J::Forester, 2),
                        (J::Carpenter, 2), (J::Stonemason, 4), (J::Hunter, 2), (J::Farmer, 2),
                        (J::Miller, 1), (J::Baker, 1), (J::Butcher, 1), (J::Miner, 6), (J::Brewer, 3),
                        (J::PigBreeder, 1), (J::DonkeyBreeder, 1), (J::IronFounder, 2), (J::Minter, 2),
                        (J::Metalworker, 1), (J::Armorer, 4), (J::Builder, 8), (J::Planner, 2),
                        (J::Geologist, 3), (J::Private, 16), (J::PrivateFirstClass, 6), (J::Sergeant, 4),
                        (J::Officer, 2), (J::General, 1), (J::Scout, 5), (J::Shipwright, 1),
                    ],
                }),
            },
            Seat {
                character: Character::MngaTscha,
                friends: &[0, 2],
                hq: Some((66, 34)),
                houses: &[],
                stock: Some(Goods {
                    goods: &[
                        (G::Boards, 80), (G::Stones, 80), (G::Fish, 10), (G::Meat, 10), (G::Bread, 10),
                        (G::Beer, 10), (G::Coal, 20),
                    ],
                    people: &[
                        (J::Helper, 50), (J::Woodcutter, 20), (J::Fisher, 10), (J::Forester, 10),
                        (J::Carpenter, 10), (J::Stonemason, 10), (J::Hunter, 10), (J::Farmer, 10),
                        (J::Miller, 10), (J::Baker, 10), (J::Butcher, 10), (J::Miner, 20), (J::Brewer, 10),
                        (J::PigBreeder, 5), (J::DonkeyBreeder, 5), (J::IronFounder, 10), (J::Minter, 10),
                        (J::Metalworker, 5), (J::Armorer, 10), (J::Builder, 20), (J::Planner, 20),
                        (J::Geologist, 1), (J::Private, 20), (J::PrivateFirstClass, 8), (J::Sergeant, 4),
                        (J::Officer, 1), (J::Scout, 10), (J::PackDonkey, 40),
                    ],
                }),
            },
            Seat {
                character: Character::Todo,
                friends: &[0, 1],
                hq: Some((87, 96)),
                houses: &[],
                stock: Some(Goods {
                    goods: &[
                        (G::Boards, 80), (G::Stones, 80), (G::Fish, 20), (G::Meat, 20), (G::Bread, 20),
                        (G::Beer, 20), (G::Coal, 30),
                    ],
                    people: &[
                        (J::Helper, 50), (J::Woodcutter, 20), (J::Fisher, 10), (J::Forester, 10),
                        (J::Carpenter, 10), (J::Stonemason, 10), (J::Hunter, 10), (J::Farmer, 10),
                        (J::Miller, 10), (J::Baker, 10), (J::Butcher, 10), (J::Miner, 20), (J::Brewer, 10),
                        (J::PigBreeder, 5), (J::DonkeyBreeder, 5), (J::IronFounder, 10), (J::Minter, 10),
                        (J::Metalworker, 5), (J::Armorer, 10), (J::Builder, 20), (J::Planner, 20),
                        (J::Geologist, 1), (J::Private, 20), (J::PrivateFirstClass, 10), (J::Sergeant, 6),
                        (J::Officer, 1), (J::Scout, 10), (J::PackDonkey, 40),
                    ],
                }),
            },
        ],
        forbidden: &[
            B::Shipyard, B::HarborBuilding, B::LookoutTower,
        ],
        animals: &[
            (S::Duck, 1, (70, 72)), (S::Duck, 1, (71, 71)), (S::Duck, 1, (37, 100)),
            (S::Duck, 1, (37, 104)), (S::Duck, 1, (35, 104)), (S::WhiteRabbit, 1, (26, 86)),
            (S::GreyRabbit, 1, (26, 87)), (S::Fox, 1, (27, 88)), (S::Stag, 1, (30, 88)),
            (S::Deer, 1, (31, 86)), (S::Sheep, 1, (26, 101)), (S::Sheep, 1, (22, 102)),
            (S::WhiteRabbit, 1, (31, 104)), (S::GreyRabbit, 1, (32, 106)), (S::Fox, 1, (30, 102)),
            (S::Stag, 1, (30, 106)), (S::Sheep, 1, (35, 108)), (S::WhiteRabbit, 1, (44, 78)),
            (S::GreyRabbit, 1, (45, 76)), (S::WhiteRabbit, 1, (42, 77)), (S::Fox, 1, (46, 77)),
            (S::Stag, 1, (45, 76)), (S::Duck, 1, (87, 26)), (S::Duck, 1, (86, 26)),
            (S::Duck, 1, (109, 53)), (S::Sheep, 1, (54, 70)), (S::Sheep, 1, (49, 75)),
            (S::Sheep, 1, (79, 39)), (S::Sheep, 1, (58, 28)), (S::Sheep, 1, (29, 94)),
            (S::Duck, 1, (29, 94)), (S::Deer, 1, (29, 94)), (S::Deer, 1, (29, 94)), (S::Fox, 1, (26, 93)),
            (S::Duck, 1, (109, 94)), (S::Duck, 1, (109, 93)), (S::WhiteRabbit, 1, (103, 89)),
            (S::GreyRabbit, 1, (104, 87)), (S::GreyRabbit, 1, (96, 106)), (S::WhiteRabbit, 1, (97, 103)),
            (S::WhiteRabbit, 1, (98, 105)), (S::Fox, 1, (100, 105)), (S::Sheep, 1, (100, 100)),
        ],
        gate: Some((89, 20)),
        barriers: &[(6, (70, 71)), (6, (59, 60))],
        tent: false,
        events: &[
            new(0, &[]).says(0).with_hint(),
            new(10, &[Contact(2)]).says(2).with_hint().allows(&[B::LookoutTower]),
            new(11, &[Contact(1)]).says(4).with_hint(),
            new(99, &[Occupied((89, 20))]).says(6).with_hint().wins(),
        ],
    },
    Mission {
        id: MissionId { campaign: Campaign::Roman, number: 4 },
        name: "4",
        map: "DATA/MAPS/MISS203.WLD",
        seats: &[
            Seat {
                character: Character::Octavius,
                friends: &[],
                hq: Some((16, 27)),
                houses: &[],
                stock: Some(Goods {
                    goods: &[
                        (G::Wood, 25), (G::Boards, 60), (G::Stones, 46), (G::Ham, 6), (G::Grain, 10),
                        (G::Flour, 8), (G::Fish, 4), (G::Meat, 3), (G::Bread, 6), (G::Water, 25),
                        (G::Beer, 8), (G::Coal, 40), (G::IronOre, 33), (G::Gold, 24), (G::Iron, 15),
                        (G::Coins, 4), (G::Axe, 6), (G::Saw, 2), (G::PickAxe, 5), (G::Hammer, 13),
                        (G::Shovel, 3), (G::Crucible, 4), (G::RodAndLine, 5), (G::Scythe, 2),
                        (G::Cleaver, 3), (G::RollingPin, 1), (G::Bow, 2), (G::Sword, 3),
                        (G::ShieldRomans, 2), (G::Boat, 2),
                    ],
                    people: &[
                        (J::Helper, 100), (J::Woodcutter, 4), (J::Fisher, 2), (J::Forester, 2),
                        (J::Carpenter, 2), (J::Stonemason, 4), (J::Hunter, 2), (J::Farmer, 2),
                        (J::Miller, 1), (J::Baker, 1), (J::Butcher, 1), (J::Miner, 6), (J::Brewer, 3),
                        (J::PigBreeder, 1), (J::DonkeyBreeder, 2), (J::IronFounder, 2), (J::Minter, 2),
                        (J::Metalworker, 1), (J::Armorer, 4), (J::Builder, 8), (J::Planner, 2),
                        (J::Geologist, 8), (J::Private, 16), (J::PrivateFirstClass, 6), (J::Sergeant, 4),
                        (J::Officer, 2), (J::General, 1), (J::Scout, 7), (J::Shipwright, 1),
                        (J::PackDonkey, 15),
                    ],
                }),
            },
            Seat {
                character: Character::Erik,
                friends: &[0, 2],
                hq: Some((97, 24)),
                houses: &[],
                stock: Some(Goods {
                    goods: &[
                        (G::Wood, 25), (G::Boards, 60), (G::Stones, 46), (G::Ham, 6), (G::Grain, 10),
                        (G::Flour, 8), (G::Fish, 4), (G::Meat, 3), (G::Bread, 6), (G::Water, 25),
                        (G::Beer, 8), (G::Coal, 40), (G::IronOre, 13), (G::Gold, 30), (G::Iron, 15),
                        (G::Coins, 4), (G::Axe, 6), (G::Saw, 2), (G::PickAxe, 5), (G::Hammer, 13),
                        (G::Shovel, 3), (G::Crucible, 4), (G::RodAndLine, 5), (G::Scythe, 2),
                        (G::Cleaver, 3), (G::RollingPin, 1), (G::Bow, 2), (G::Sword, 3),
                        (G::ShieldRomans, 2), (G::Boat, 2),
                    ],
                    people: &[
                        (J::Helper, 50), (J::Woodcutter, 10), (J::Fisher, 10), (J::Forester, 5),
                        (J::Carpenter, 5), (J::Stonemason, 10), (J::Hunter, 10), (J::Farmer, 10),
                        (J::Miller, 10), (J::Baker, 5), (J::Butcher, 5), (J::Miner, 20), (J::Brewer, 5),
                        (J::PigBreeder, 10), (J::DonkeyBreeder, 5), (J::IronFounder, 10), (J::Minter, 10),
                        (J::Metalworker, 5), (J::Armorer, 10), (J::Builder, 15), (J::Planner, 15),
                        (J::Geologist, 8), (J::Private, 36), (J::PrivateFirstClass, 16), (J::Sergeant, 4),
                        (J::Officer, 2), (J::General, 1), (J::Scout, 7), (J::Shipwright, 1),
                        (J::PackDonkey, 15),
                    ],
                }),
            },
            Seat {
                character: Character::Knut,
                friends: &[0, 1],
                hq: Some((97, 84)),
                houses: &[],
                stock: Some(Goods {
                    goods: &[
                        (G::Wood, 25), (G::Boards, 60), (G::Stones, 46), (G::Ham, 6), (G::Grain, 10),
                        (G::Flour, 8), (G::Fish, 4), (G::Meat, 3), (G::Bread, 6), (G::Water, 25),
                        (G::Beer, 8), (G::Coal, 40), (G::IronOre, 33), (G::Gold, 24), (G::Iron, 15),
                        (G::Coins, 8), (G::Axe, 6), (G::Saw, 2), (G::PickAxe, 5), (G::Hammer, 13),
                        (G::Shovel, 3), (G::Crucible, 4), (G::RodAndLine, 5), (G::Scythe, 2),
                        (G::Cleaver, 3), (G::RollingPin, 1), (G::Bow, 2), (G::Sword, 3),
                        (G::ShieldRomans, 2), (G::Boat, 2),
                    ],
                    people: &[
                        (J::Helper, 50), (J::Woodcutter, 10), (J::Fisher, 10), (J::Forester, 5),
                        (J::Carpenter, 5), (J::Stonemason, 10), (J::Hunter, 10), (J::Farmer, 10),
                        (J::Miller, 10), (J::Baker, 5), (J::Butcher, 5), (J::Miner, 20), (J::Brewer, 5),
                        (J::PigBreeder, 10), (J::DonkeyBreeder, 5), (J::IronFounder, 10), (J::Minter, 10),
                        (J::Metalworker, 5), (J::Armorer, 10), (J::Builder, 15), (J::Planner, 15),
                        (J::Geologist, 8), (J::Private, 26), (J::PrivateFirstClass, 16), (J::Sergeant, 12),
                        (J::Officer, 8), (J::General, 1), (J::Scout, 7), (J::Shipwright, 1),
                        (J::PackDonkey, 15),
                    ],
                }),
            },
        ],
        forbidden: &[
            B::Shipyard, B::HarborBuilding,
        ],
        animals: &[
            (S::PolarBear, 1, (8, 17)), (S::PolarBear, 1, (16, 11)), (S::PolarBear, 1, (24, 7)),
            (S::PolarBear, 1, (40, 7)), (S::PolarBear, 1, (45, 14)), (S::PolarBear, 1, (43, 13)),
            (S::Stag, 1, (13, 18)), (S::Duck, 1, (8, 45)), (S::Duck, 1, (7, 38)), (S::Duck, 1, (92, 39)),
            (S::Duck, 1, (58, 24)), (S::WhiteRabbit, 1, (33, 25)), (S::GreyRabbit, 1, (34, 23)),
            (S::WhiteRabbit, 1, (32, 22)), (S::Fox, 1, (33, 24)), (S::Deer, 1, (32, 28)),
            (S::WhiteRabbit, 1, (27, 33)), (S::GreyRabbit, 1, (28, 35)), (S::WhiteRabbit, 1, (29, 33)),
            (S::Sheep, 1, (22, 25)), (S::Sheep, 1, (10, 33)),
        ],
        gate: Some((97, 68)),
        barriers: &[(14, (61, 75)), (13, (62, 92)), (12, (77, 37)), (12, (79, 24))],
        tent: false,
        events: &[
            new(0, &[]).says(0).with_hint(),
            new(1, &[Occupied((10, 37))]).says(2).with_hint().allows(&[B::HarborBuilding, B::Shipyard]),
            new(2, &[Explored((36, 47))]).says(4).with_hint(),
            new(99, &[Occupied((97, 68))]).says(6).with_hint().wins(),
        ],
    },
    Mission {
        id: MissionId { campaign: Campaign::Roman, number: 5 },
        name: "5",
        map: "DATA/MAPS/MISS204.WLD",
        seats: &[
            Seat {
                character: Character::Octavius,
                friends: &[],
                hq: Some((78, 24)),
                houses: &[],
                stock: Some(Goods {
                    goods: &[
                        (G::Boards, 50), (G::Stones, 50), (G::Fish, 20), (G::Meat, 20), (G::Bread, 20),
                        (G::Beer, 20), (G::Coal, 10),
                    ],
                    people: &[
                        (J::Helper, 50), (J::Woodcutter, 15), (J::Fisher, 8), (J::Forester, 10),
                        (J::Carpenter, 5), (J::Stonemason, 2), (J::Hunter, 3), (J::Farmer, 8),
                        (J::Miller, 5), (J::Baker, 4), (J::Butcher, 3), (J::Miner, 8), (J::Brewer, 1),
                        (J::PigBreeder, 5), (J::DonkeyBreeder, 2), (J::IronFounder, 3), (J::Minter, 2),
                        (J::Metalworker, 3), (J::Armorer, 3), (J::Builder, 12), (J::Planner, 6),
                        (J::Geologist, 4), (J::Private, 30), (J::Scout, 5),
                    ],
                }),
            },
            Seat {
                character: Character::Hakirawashi,
                friends: &[0, 2],
                hq: Some((28, 37)),
                houses: &[],
                stock: Some(Goods {
                    goods: &[
                        (G::Boards, 100), (G::Stones, 50), (G::Fish, 40), (G::Meat, 60), (G::Beer, 40),
                        (G::Coal, 10), (G::Boat, 15),
                    ],
                    people: &[
                        (J::Helper, 50), (J::Woodcutter, 15), (J::Fisher, 10), (J::Forester, 10),
                        (J::Carpenter, 10), (J::Stonemason, 10), (J::Hunter, 5), (J::Farmer, 10),
                        (J::Miller, 5), (J::Baker, 5), (J::Butcher, 5), (J::Miner, 20), (J::Brewer, 5),
                        (J::PigBreeder, 5), (J::DonkeyBreeder, 5), (J::IronFounder, 10), (J::Minter, 15),
                        (J::Metalworker, 5), (J::Armorer, 10), (J::Builder, 20), (J::Planner, 15),
                        (J::Geologist, 5), (J::Private, 30), (J::PrivateFirstClass, 4), (J::Sergeant, 2),
                        (J::Scout, 10), (J::PackDonkey, 20),
                    ],
                }),
            },
            Seat {
                character: Character::Tsunami,
                friends: &[0, 1],
                hq: Some((45, 95)),
                houses: &[],
                stock: Some(Goods {
                    goods: &[
                        (G::Boards, 100), (G::Stones, 50), (G::Fish, 40), (G::Meat, 50), (G::Beer, 40),
                        (G::Coal, 10),
                    ],
                    people: &[
                        (J::Helper, 50), (J::Woodcutter, 15), (J::Fisher, 10), (J::Forester, 10),
                        (J::Carpenter, 10), (J::Stonemason, 10), (J::Hunter, 5), (J::Farmer, 10),
                        (J::Miller, 5), (J::Baker, 5), (J::Butcher, 5), (J::Miner, 20), (J::Brewer, 5),
                        (J::PigBreeder, 5), (J::DonkeyBreeder, 5), (J::IronFounder, 10), (J::Minter, 10),
                        (J::Metalworker, 5), (J::Armorer, 10), (J::Builder, 20), (J::Planner, 15),
                        (J::Geologist, 5), (J::Private, 30), (J::PrivateFirstClass, 1), (J::Sergeant, 1),
                        (J::Officer, 1), (J::General, 1), (J::Scout, 10), (J::PackDonkey, 20),
                    ],
                }),
            },
        ],
        forbidden: &[
            B::Shipyard, B::HarborBuilding,
        ],
        animals: &[],
        gate: Some((19, 37)),
        barriers: &[],
        tent: false,
        events: &[
            new(0, &[]).says(0).with_hint(),
            new(10, &[Contact(1)]).says(2),
            new(20, &[Contact(2)]).says(4),
            new(99, &[Occupied((19, 37))]).says(6).with_hint().wins(),
        ],
    },
    Mission {
        id: MissionId { campaign: Campaign::Roman, number: 6 },
        name: "6",
        map: "DATA/MAPS/MISS205.WLD",
        seats: &[
            Seat {
                character: Character::Octavius,
                friends: &[],
                hq: Some((39, 26)),
                houses: &[],
                stock: Some(Goods {
                    goods: &[
                        (G::Boards, 25), (G::Stones, 20), (G::Fish, 7), (G::Meat, 7), (G::Bread, 7),
                        (G::Beer, 12), (G::Coal, 35), (G::IronOre, 10), (G::Gold, 15), (G::Iron, 10),
                        (G::Coins, 5),
                    ],
                    people: &[
                        (J::Helper, 25), (J::Woodcutter, 8), (J::Fisher, 2), (J::Forester, 3),
                        (J::Carpenter, 4), (J::Stonemason, 3), (J::Hunter, 2), (J::Farmer, 8),
                        (J::Miller, 2), (J::Baker, 2), (J::Butcher, 2), (J::Miner, 6), (J::Brewer, 2),
                        (J::PigBreeder, 4), (J::DonkeyBreeder, 1), (J::IronFounder, 2), (J::Minter, 2),
                        (J::Metalworker, 2), (J::Armorer, 4), (J::Builder, 14), (J::Planner, 12),
                        (J::Geologist, 8), (J::Private, 35), (J::PrivateFirstClass, 10), (J::Sergeant, 5),
                        (J::Officer, 3), (J::General, 1), (J::Scout, 8), (J::Shipwright, 1),
                    ],
                }),
            },
            Seat {
                character: Character::Erik,
                friends: &[],
                hq: Some((140, 61)),
                houses: &[],
                stock: Some(Goods {
                    goods: &[
                        (G::Boards, 90), (G::Stones, 120), (G::Fish, 20), (G::Meat, 20), (G::Bread, 20),
                        (G::Beer, 20), (G::Coal, 30),
                    ],
                    people: &[
                        (J::Helper, 50), (J::Woodcutter, 10), (J::Fisher, 10), (J::Forester, 10),
                        (J::Carpenter, 10), (J::Stonemason, 10), (J::Hunter, 10), (J::Farmer, 10),
                        (J::Miller, 10), (J::Baker, 5), (J::Butcher, 10), (J::Miner, 20), (J::Brewer, 10),
                        (J::PigBreeder, 10), (J::DonkeyBreeder, 10), (J::IronFounder, 8), (J::Minter, 5),
                        (J::Metalworker, 5), (J::Armorer, 10), (J::Builder, 20), (J::Planner, 20),
                        (J::Geologist, 10), (J::Private, 50), (J::PrivateFirstClass, 10), (J::Sergeant, 4),
                        (J::Officer, 2), (J::Scout, 10), (J::PackDonkey, 40),
                    ],
                }),
            },
            Seat {
                character: Character::Olof,
                friends: &[],
                hq: Some((86, 102)),
                houses: &[],
                stock: Some(Goods {
                    goods: &[
                        (G::Boards, 90), (G::Stones, 60), (G::Fish, 20), (G::Meat, 20), (G::Bread, 20),
                        (G::Beer, 20), (G::Coal, 30),
                    ],
                    people: &[
                        (J::Helper, 50), (J::Woodcutter, 10), (J::Fisher, 10), (J::Forester, 10),
                        (J::Carpenter, 10), (J::Stonemason, 10), (J::Hunter, 10), (J::Farmer, 20),
                        (J::Miller, 10), (J::Baker, 10), (J::Butcher, 10), (J::Miner, 20), (J::Brewer, 10),
                        (J::PigBreeder, 10), (J::DonkeyBreeder, 10), (J::IronFounder, 10), (J::Minter, 5),
                        (J::Metalworker, 10), (J::Armorer, 10), (J::Builder, 20), (J::Planner, 20),
                        (J::Geologist, 10), (J::Private, 50), (J::PrivateFirstClass, 10), (J::Sergeant, 2),
                        (J::Scout, 10), (J::PackDonkey, 40),
                    ],
                }),
            },
        ],
        forbidden: &[],
        animals: &[
            (S::Duck, 2, (126, 48)), (S::Duck, 3, (141, 54)), (S::WhiteRabbit, 2, (153, 59)),
            (S::GreyRabbit, 2, (154, 60)), (S::GreyRabbit, 1, (72, 74)), (S::WhiteRabbit, 1, (72, 74)),
            (S::WhiteRabbit, 1, (40, 33)), (S::GreyRabbit, 1, (40, 33)), (S::WhiteRabbit, 2, (92, 54)),
            (S::GreyRabbit, 2, (82, 103)), (S::WhiteRabbit, 1, (82, 103)), (S::GreyRabbit, 1, (69, 81)),
            (S::WhiteRabbit, 2, (69, 81)), (S::WhiteRabbit, 1, (31, 82)), (S::GreyRabbit, 22, (31, 82)),
        ],
        gate: Some((148, 50)),
        barriers: &[
            (16, (162, 69)), (17, (148, 107)), (15, (131, 71)), (16, (103, 40)), (13, (124, 93)),
            (13, (103, 49)), (12, (108, 66)), (14, (61, 111)), (13, (48, 41)), (14, (40, 52)),
            (14, (25, 45)),
        ],
        tent: false,
        events: &[
            new(0, &[]).says(0).with_hint(),
            new(10, &[Contact(2)]).says(2),
            new(20, &[Occupied((102, 50))]).says(4),
            new(99, &[Occupied((148, 50))]).says(6).with_hint().wins(),
        ],
    },
    Mission {
        id: MissionId { campaign: Campaign::Roman, number: 7 },
        name: "7",
        map: "DATA/MAPS/MISS206.WLD",
        seats: &[
            Seat {
                character: Character::Octavius,
                friends: &[],
                hq: Some((90, 18)),
                houses: &[],
                stock: Some(Goods {
                    goods: &[
                        (G::Wood, 30), (G::Boards, 50), (G::Stones, 46), (G::Ham, 6), (G::Grain, 10),
                        (G::Flour, 8), (G::Fish, 4), (G::Meat, 3), (G::Bread, 6), (G::Water, 20),
                        (G::Beer, 8), (G::Coal, 30), (G::IronOre, 15), (G::Gold, 15), (G::Iron, 10),
                        (G::Coins, 4), (G::Tongs, 1), (G::Axe, 1), (G::Saw, 1), (G::PickAxe, 1),
                        (G::Hammer, 2), (G::Shovel, 1), (G::Crucible, 1), (G::RodAndLine, 3),
                        (G::Scythe, 3), (G::Cleaver, 1), (G::RollingPin, 1), (G::Bow, 2), (G::Sword, 4),
                        (G::ShieldRomans, 4), (G::Boat, 15),
                    ],
                    people: &[
                        (J::Helper, 100), (J::Woodcutter, 6), (J::Fisher, 4), (J::Forester, 2),
                        (J::Carpenter, 2), (J::Stonemason, 4), (J::Hunter, 2), (J::Farmer, 4),
                        (J::Miller, 2), (J::Baker, 2), (J::Butcher, 2), (J::Miner, 6), (J::Brewer, 2),
                        (J::PigBreeder, 2), (J::DonkeyBreeder, 1), (J::IronFounder, 1), (J::Minter, 2),
                        (J::Metalworker, 1), (J::Armorer, 1), (J::Builder, 8), (J::Planner, 4),
                        (J::Geologist, 4), (J::Private, 24), (J::PrivateFirstClass, 4), (J::Sergeant, 3),
                        (J::Officer, 2), (J::General, 1), (J::Scout, 7), (J::Shipwright, 1),
                    ],
                }),
            },
            Seat {
                character: Character::Erik,
                friends: &[0, 2],
                hq: Some((112, 82)),
                houses: &[],
                stock: Some(Goods {
                    goods: &[
                        (G::Boards, 90), (G::Stones, 90), (G::Fish, 20), (G::Meat, 20), (G::Bread, 20),
                        (G::Beer, 20), (G::Coal, 40), (G::IronOre, 15), (G::Gold, 35), (G::Iron, 10),
                        (G::Coins, 4),
                    ],
                    people: &[
                        (J::Helper, 50), (J::Woodcutter, 10), (J::Fisher, 10), (J::Forester, 10),
                        (J::Carpenter, 10), (J::Stonemason, 10), (J::Hunter, 10), (J::Farmer, 20),
                        (J::Miller, 10), (J::Baker, 10), (J::Butcher, 10), (J::Miner, 20), (J::Brewer, 5),
                        (J::PigBreeder, 10), (J::DonkeyBreeder, 10), (J::IronFounder, 8), (J::Minter, 5),
                        (J::Metalworker, 5), (J::Armorer, 10), (J::Builder, 20), (J::Planner, 20),
                        (J::Geologist, 10), (J::Private, 35), (J::PrivateFirstClass, 20),
                        (J::Sergeant, 10), (J::Officer, 8), (J::General, 3), (J::Scout, 10),
                        (J::PackDonkey, 40),
                    ],
                }),
            },
            Seat {
                character: Character::Olof,
                friends: &[0, 1],
                hq: Some((40, 54)),
                houses: &[(B::Fortress, (43, 59))],
                stock: Some(Goods {
                    goods: &[
                        (G::Boards, 90), (G::Stones, 120), (G::Fish, 20), (G::Meat, 20), (G::Bread, 20),
                        (G::Beer, 20), (G::Coal, 30),
                    ],
                    people: &[
                        (J::Helper, 50), (J::Woodcutter, 10), (J::Fisher, 10), (J::Forester, 10),
                        (J::Carpenter, 10), (J::Stonemason, 10), (J::Hunter, 10), (J::Farmer, 20),
                        (J::Miller, 10), (J::Baker, 10), (J::Butcher, 10), (J::Miner, 20), (J::Brewer, 5),
                        (J::PigBreeder, 10), (J::DonkeyBreeder, 10), (J::IronFounder, 8), (J::Minter, 8),
                        (J::Metalworker, 10), (J::Armorer, 10), (J::Builder, 20), (J::Planner, 20),
                        (J::Geologist, 10), (J::Private, 40), (J::PrivateFirstClass, 9), (J::Sergeant, 3),
                        (J::Officer, 2), (J::General, 1), (J::Scout, 10), (J::PackDonkey, 40),
                    ],
                }),
            },
        ],
        forbidden: &[
            B::Shipyard, B::HarborBuilding,
        ],
        animals: &[],
        gate: Some((13, 66)),
        barriers: &[(10, (51, 22)), (10, (36, 23)), (8, (50, 60)), (8, (49, 64)), (8, (47, 68))],
        tent: false,
        events: &[
            new(0, &[]).says(0).with_hint(),
            new(10, &[Contact(1)]).says(2),
            new(20, &[Explored((43, 59))]).says(4),
            new(99, &[Occupied((13, 66))]).says(6).with_hint().wins(),
        ],
    },
    Mission {
        id: MissionId { campaign: Campaign::Roman, number: 8 },
        name: "8",
        map: "DATA/MAPS/MISS207.WLD",
        seats: &[
            Seat {
                character: Character::Octavius,
                friends: &[],
                hq: Some((76, 26)),
                houses: &[],
                stock: Some(Goods {
                    goods: &[
                        (G::Wood, 20), (G::Boards, 50), (G::Stones, 50), (G::Ham, 12), (G::Grain, 10),
                        (G::Flour, 8), (G::Fish, 14), (G::Meat, 13), (G::Bread, 16), (G::Water, 20),
                        (G::Beer, 10), (G::Coal, 30), (G::IronOre, 15), (G::Gold, 15), (G::Iron, 10),
                        (G::Coins, 2), (G::Tongs, 2), (G::Axe, 2), (G::Saw, 2), (G::PickAxe, 5),
                        (G::Hammer, 8), (G::Shovel, 4), (G::Crucible, 4), (G::RodAndLine, 8),
                        (G::Scythe, 4), (G::Cleaver, 3), (G::RollingPin, 2), (G::Bow, 4), (G::Sword, 9),
                        (G::ShieldRomans, 9),
                    ],
                    people: &[
                        (J::Helper, 100), (J::Woodcutter, 4), (J::Fisher, 4), (J::Forester, 3),
                        (J::Carpenter, 3), (J::Stonemason, 4), (J::Hunter, 2), (J::Farmer, 2),
                        (J::Miller, 1), (J::Baker, 1), (J::Butcher, 1), (J::Miner, 6), (J::Brewer, 3),
                        (J::PigBreeder, 1), (J::IronFounder, 2), (J::Minter, 2), (J::Metalworker, 2),
                        (J::Armorer, 4), (J::Builder, 8), (J::Planner, 4), (J::Geologist, 4),
                        (J::Private, 20), (J::PrivateFirstClass, 6), (J::Sergeant, 4), (J::Officer, 2),
                        (J::General, 1), (J::Scout, 7), (J::Shipwright, 1), (J::PackDonkey, 15),
                    ],
                }),
            },
            Seat {
                character: Character::MngaTscha,
                friends: &[2],
                hq: Some((49, 60)),
                houses: &[],
                stock: Some(Goods {
                    goods: &[
                        (G::Boards, 120), (G::Stones, 220), (G::Fish, 40), (G::Meat, 40), (G::Bread, 40),
                        (G::Beer, 40), (G::Coal, 40), (G::Gold, 25),
                    ],
                    people: &[
                        (J::Helper, 50), (J::Woodcutter, 20), (J::Fisher, 10), (J::Forester, 10),
                        (J::Carpenter, 10), (J::Stonemason, 10), (J::Hunter, 10), (J::Farmer, 20),
                        (J::Miller, 10), (J::Baker, 10), (J::Butcher, 10), (J::Miner, 20), (J::Brewer, 10),
                        (J::PigBreeder, 8), (J::DonkeyBreeder, 2), (J::IronFounder, 10), (J::Minter, 6),
                        (J::Metalworker, 5), (J::Armorer, 10), (J::Builder, 20), (J::Planner, 20),
                        (J::Geologist, 10), (J::Private, 30), (J::PrivateFirstClass, 16), (J::Sergeant, 5),
                        (J::Officer, 4), (J::General, 3), (J::Scout, 10), (J::PackDonkey, 40),
                    ],
                }),
            },
            Seat {
                character: Character::Todo,
                friends: &[0, 1],
                hq: Some((59, 83)),
                houses: &[],
                stock: Some(Goods {
                    goods: &[
                        (G::Boards, 90), (G::Stones, 70), (G::Fish, 20), (G::Meat, 20), (G::Bread, 20),
                        (G::Beer, 20), (G::Coal, 20),
                    ],
                    people: &[
                        (J::Helper, 50), (J::Woodcutter, 20), (J::Fisher, 10), (J::Forester, 10),
                        (J::Carpenter, 10), (J::Stonemason, 10), (J::Hunter, 10), (J::Farmer, 10),
                        (J::Miller, 10), (J::Baker, 10), (J::Butcher, 10), (J::Miner, 20), (J::Brewer, 10),
                        (J::PigBreeder, 5), (J::DonkeyBreeder, 2), (J::IronFounder, 8), (J::Minter, 5),
                        (J::Metalworker, 5), (J::Armorer, 15), (J::Builder, 20), (J::Planner, 20),
                        (J::Geologist, 10), (J::Private, 20), (J::PrivateFirstClass, 16), (J::Sergeant, 5),
                        (J::Officer, 4), (J::General, 3), (J::Scout, 10), (J::PackDonkey, 40),
                    ],
                }),
            },
        ],
        forbidden: &[],
        animals: &[],
        gate: Some((11, 125)),
        barriers: &[(10, (41, 122)), (10, (72, 111)), (15, (72, 97)), (10, (19, 100))],
        tent: false,
        events: &[
            new(0, &[]).says(0).with_hint(),
            new(99, &[Occupied((11, 125))]).says(2).with_hint().wins(),
        ],
    },
    Mission {
        id: MissionId { campaign: Campaign::Roman, number: 9 },
        name: "9",
        map: "DATA/MAPS/MISS208.WLD",
        seats: &[
            Seat {
                character: Character::Octavius,
                friends: &[],
                hq: Some((17, 57)),
                houses: &[],
                stock: Some(Goods {
                    goods: &[
                        (G::Boards, 50), (G::Stones, 50), (G::Fish, 20), (G::Meat, 20), (G::Bread, 20),
                        (G::Beer, 20), (G::Coal, 30), (G::IronOre, 15), (G::Iron, 10),
                    ],
                    people: &[
                        (J::Helper, 50), (J::Woodcutter, 15), (J::Fisher, 8), (J::Forester, 10),
                        (J::Carpenter, 5), (J::Stonemason, 5), (J::Hunter, 3), (J::Farmer, 8),
                        (J::Miller, 5), (J::Baker, 4), (J::Butcher, 3), (J::Miner, 10), (J::Brewer, 1),
                        (J::PigBreeder, 5), (J::DonkeyBreeder, 2), (J::IronFounder, 3), (J::Minter, 2),
                        (J::Metalworker, 3), (J::Armorer, 3), (J::Builder, 12), (J::Planner, 6),
                        (J::Geologist, 4), (J::Private, 30), (J::Scout, 5), (J::Shipwright, 1),
                    ],
                }),
            },
            Seat {
                character: Character::Yamauchi,
                friends: &[2],
                hq: Some((87, 30)),
                houses: &[],
                stock: Some(Goods {
                    goods: &[
                        (G::Boards, 100), (G::Stones, 80), (G::Fish, 40), (G::Meat, 60), (G::Beer, 40),
                        (G::Coal, 10),
                    ],
                    people: &[
                        (J::Helper, 50), (J::Woodcutter, 15), (J::Fisher, 10), (J::Forester, 10),
                        (J::Carpenter, 10), (J::Stonemason, 10), (J::Hunter, 5), (J::Farmer, 10),
                        (J::Miller, 5), (J::Baker, 5), (J::Butcher, 5), (J::Miner, 20), (J::Brewer, 5),
                        (J::PigBreeder, 5), (J::DonkeyBreeder, 5), (J::IronFounder, 10), (J::Minter, 15),
                        (J::Metalworker, 5), (J::Armorer, 10), (J::Builder, 20), (J::Planner, 15),
                        (J::Geologist, 5), (J::Private, 30), (J::PrivateFirstClass, 4), (J::Sergeant, 2),
                        (J::Scout, 10), (J::PackDonkey, 20),
                    ],
                }),
            },
            Seat {
                character: Character::Tsunami,
                friends: &[1],
                hq: Some((130, 60)),
                houses: &[],
                stock: Some(Goods {
                    goods: &[
                        (G::Boards, 100), (G::Stones, 80), (G::Fish, 40), (G::Meat, 40), (G::Beer, 40),
                        (G::Coal, 10),
                    ],
                    people: &[
                        (J::Helper, 50), (J::Woodcutter, 15), (J::Fisher, 10), (J::Forester, 10),
                        (J::Carpenter, 10), (J::Stonemason, 10), (J::Hunter, 5), (J::Farmer, 10),
                        (J::Miller, 5), (J::Baker, 5), (J::Butcher, 5), (J::Miner, 20), (J::Brewer, 5),
                        (J::PigBreeder, 5), (J::DonkeyBreeder, 5), (J::IronFounder, 10), (J::Minter, 10),
                        (J::Metalworker, 5), (J::Armorer, 10), (J::Builder, 20), (J::Planner, 15),
                        (J::Geologist, 5), (J::Private, 30), (J::PrivateFirstClass, 1), (J::Sergeant, 1),
                        (J::Officer, 1), (J::General, 1), (J::Scout, 10), (J::PackDonkey, 20),
                    ],
                }),
            },
        ],
        forbidden: &[],
        animals: &[],
        gate: Some((127, 48)),
        barriers: &[(12, (112, 85)), (12, (103, 29))],
        tent: false,
        events: &[
            new(0, &[]).says(0).with_hint(),
            new(99, &[Occupied((127, 48))]).says(2).with_hint().wins(),
        ],
    },
    Mission {
        id: MissionId { campaign: Campaign::Roman, number: 10 },
        name: "10",
        map: "DATA/MAPS/MISS209.WLD",
        seats: &[
            Seat {
                character: Character::Octavius,
                friends: &[],
                hq: Some((101, 98)),
                houses: &[],
                stock: Some(Goods {
                    goods: &[
                        (G::Wood, 30), (G::Boards, 50), (G::Stones, 46), (G::Ham, 6), (G::Grain, 10),
                        (G::Flour, 8), (G::Fish, 4), (G::Meat, 3), (G::Bread, 6), (G::Water, 20),
                        (G::Beer, 8), (G::Coal, 30), (G::IronOre, 15), (G::Gold, 15), (G::Iron, 10),
                        (G::Coins, 4), (G::Tongs, 1), (G::Axe, 1), (G::Saw, 1), (G::PickAxe, 1),
                        (G::Hammer, 2), (G::Shovel, 1), (G::Crucible, 1), (G::RodAndLine, 3),
                        (G::Scythe, 3), (G::Cleaver, 1), (G::RollingPin, 1), (G::Bow, 2), (G::Sword, 4),
                        (G::ShieldRomans, 4), (G::Boat, 2),
                    ],
                    people: &[
                        (J::Helper, 100), (J::Woodcutter, 6), (J::Fisher, 4), (J::Forester, 2),
                        (J::Carpenter, 2), (J::Stonemason, 4), (J::Hunter, 2), (J::Farmer, 4),
                        (J::Miller, 2), (J::Baker, 2), (J::Butcher, 2), (J::Miner, 6), (J::Brewer, 2),
                        (J::PigBreeder, 2), (J::DonkeyBreeder, 1), (J::IronFounder, 1), (J::Minter, 2),
                        (J::Metalworker, 1), (J::Armorer, 1), (J::Builder, 8), (J::Planner, 4),
                        (J::Geologist, 4), (J::Private, 24), (J::PrivateFirstClass, 4), (J::Sergeant, 3),
                        (J::Officer, 2), (J::General, 1), (J::Scout, 7), (J::Shipwright, 1),
                    ],
                }),
            },
            Seat {
                character: Character::Brutus,
                friends: &[0, 2],
                hq: Some((57, 67)),
                houses: &[(B::Fortress, (57, 73)), (B::Fortress, (61, 68)), (B::Fortress, (53, 71))],
                stock: Some(Goods {
                    goods: &[
                        (G::Boards, 120), (G::Stones, 120), (G::Fish, 20), (G::Meat, 20), (G::Bread, 20),
                        (G::Beer, 20), (G::Coal, 40), (G::IronOre, 15), (G::Gold, 35), (G::Iron, 10),
                        (G::Coins, 4),
                    ],
                    people: &[
                        (J::Helper, 50), (J::Woodcutter, 20), (J::Fisher, 10), (J::Forester, 10),
                        (J::Carpenter, 10), (J::Stonemason, 10), (J::Hunter, 10), (J::Farmer, 20),
                        (J::Miller, 10), (J::Baker, 10), (J::Butcher, 10), (J::Miner, 20), (J::Brewer, 10),
                        (J::PigBreeder, 10), (J::DonkeyBreeder, 10), (J::IronFounder, 8), (J::Minter, 7),
                        (J::Metalworker, 10), (J::Armorer, 10), (J::Builder, 20), (J::Planner, 20),
                        (J::Geologist, 10), (J::Private, 40), (J::PrivateFirstClass, 20),
                        (J::Sergeant, 10), (J::Officer, 8), (J::General, 3), (J::Scout, 10),
                        (J::PackDonkey, 40),
                    ],
                }),
            },
            Seat {
                character: Character::Olof,
                friends: &[1],
                hq: Some((107, 26)),
                houses: &[],
                stock: Some(Goods {
                    goods: &[
                        (G::Boards, 90), (G::Stones, 60), (G::Fish, 20), (G::Meat, 20), (G::Bread, 20),
                        (G::Beer, 20), (G::Coal, 30),
                    ],
                    people: &[
                        (J::Helper, 50), (J::Woodcutter, 20), (J::Fisher, 10), (J::Forester, 10),
                        (J::Carpenter, 10), (J::Stonemason, 10), (J::Hunter, 10), (J::Farmer, 20),
                        (J::Miller, 10), (J::Baker, 10), (J::Butcher, 10), (J::Miner, 10), (J::Brewer, 10),
                        (J::PigBreeder, 10), (J::DonkeyBreeder, 10), (J::IronFounder, 8), (J::Minter, 5),
                        (J::Metalworker, 10), (J::Armorer, 10), (J::Builder, 20), (J::Planner, 20),
                        (J::Geologist, 10), (J::Private, 20), (J::PrivateFirstClass, 9), (J::Sergeant, 3),
                        (J::Officer, 2), (J::General, 1), (J::Scout, 10), (J::PackDonkey, 40),
                    ],
                }),
            },
        ],
        forbidden: &[
            B::Shipyard, B::HarborBuilding,
        ],
        animals: &[],
        gate: Some((75, 40)),
        barriers: &[(10, (57, 73)), (10, (39, 29))],
        tent: false,
        events: &[
            new(0, &[]).says(4).with_hint(),
            new(10, &[Contact(1)]).says(0).with_hint(),
            new(99, &[Occupied((75, 40))]).says(2).with_hint().wins(),
        ],
    },
];
