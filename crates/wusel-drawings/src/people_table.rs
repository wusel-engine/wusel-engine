// SPDX-License-Identifier: GPL-3.0-or-later

//! Written by `art/people/pack.py`.

use crate::people::{Act, Good, Job, Move, Person, Tribe};

#[rustfmt::skip]
static S3_ROMAN_CART: [Act; 4] = [
    Act::new(Move::Walk, include_bytes!("../people/s3-roman/cart-empty.png"), [6, 12], [41, 43]),
    Act::new(Move::Loaded, include_bytes!("../people/s3-roman/cart-full.png"), [6, 12], [41, 43]),
    Act::new(Move::Turn, include_bytes!("../people/s3-roman/cart-turn.png"), [16, 2], [41, 47]),
    Act::new(Move::Built, include_bytes!("../people/s3-roman/cart-build.png"), [1, 1], [23, 43]),
];

#[rustfmt::skip]
static S3_ROMAN_HUNTER: [Act; 5] = [
    Act::new(Move::Walk, include_bytes!("../people/s3-roman/hunter-walk.png"), [6, 12], [19, 29]),
    Act::new(Move::Work, include_bytes!("../people/s3-roman/hunter-shoot.png"), [6, 20], [20, 34]),
    Act::new(Move::Skin, include_bytes!("../people/s3-roman/hunter-take_game.png"), [6, 8], [19, 26]),
    Act::new(Move::Take(Good::Meat), include_bytes!("../people/s3-roman/hunter-take_meat.png"), [6, 8], [17, 29]),
    Act::new(Move::Carry(Good::Meat), include_bytes!("../people/s3-roman/hunter-walk_meat.png"), [6, 12], [19, 29]),
];

#[rustfmt::skip]
static S3_ROMAN_GROWER: [Act; 7] = [
    Act::new(Move::Walk, include_bytes!("../people/s3-roman/grower-walk.png"), [6, 12], [14, 30]),
    Act::new(Move::Work, include_bytes!("../people/s3-roman/grower-work.png"), [6, 12], [15, 30]),
    Act::new(Move::Stoop, include_bytes!("../people/s3-roman/grower-take.png"), [6, 7], [17, 29]),
    Act::new(Move::Plant, include_bytes!("../people/s3-roman/grower-plant.png"), [6, 25], [16, 30]),
    Act::new(Move::Take(Good::Crop), include_bytes!("../people/s3-roman/grower-take_crop.png"), [6, 7], [14, 31]),
    Act::new(Move::Carry(Good::Crop), include_bytes!("../people/s3-roman/grower-walk_crop.png"), [6, 12], [14, 31]),
    Act::new(Move::Carry(Good::Plant), include_bytes!("../people/s3-roman/grower-walk_plant.png"), [6, 12], [14, 30]),
];

#[rustfmt::skip]
static S3_ROMAN_AMMOMAN: [Act; 10] = [
    Act::new(Move::Walk, include_bytes!("../people/s3-roman/ammoman-walk.png"), [6, 12], [14, 29]),
    Act::new(Move::Stoop, include_bytes!("../people/s3-roman/ammoman-take.png"), [6, 7], [17, 29]),
    Act::new(Move::Take(Good::Ammunition), include_bytes!("../people/s3-roman/ammoman-take_ammo.png"), [6, 7], [17, 29]),
    Act::new(Move::Take(Good::Coal), include_bytes!("../people/s3-roman/ammoman-take_coal.png"), [6, 7], [17, 29]),
    Act::new(Move::Take(Good::Stone), include_bytes!("../people/s3-roman/ammoman-take_stone.png"), [6, 7], [17, 29]),
    Act::new(Move::Take(Good::Sulfur), include_bytes!("../people/s3-roman/ammoman-take_sulfur.png"), [6, 7], [17, 29]),
    Act::new(Move::Carry(Good::Ammunition), include_bytes!("../people/s3-roman/ammoman-walk_ammo.png"), [6, 12], [14, 29]),
    Act::new(Move::Carry(Good::Coal), include_bytes!("../people/s3-roman/ammoman-walk_coal.png"), [6, 12], [14, 29]),
    Act::new(Move::Carry(Good::Stone), include_bytes!("../people/s3-roman/ammoman-walk_stone.png"), [6, 12], [14, 29]),
    Act::new(Move::Carry(Good::Sulfur), include_bytes!("../people/s3-roman/ammoman-walk_sulfur.png"), [6, 12], [14, 29]),
];

#[rustfmt::skip]
static S3_ROMAN_VEHICLEMAKER: [Act; 8] = [
    Act::new(Move::Walk, include_bytes!("../people/s3-roman/vehiclemaker-walk.png"), [6, 12], [14, 29]),
    Act::new(Move::Work, include_bytes!("../people/s3-roman/vehiclemaker-work.png"), [6, 12], [17, 38]),
    Act::new(Move::Take(Good::Board), include_bytes!("../people/s3-roman/vehiclemaker-take_board.png"), [6, 9], [17, 29]),
    Act::new(Move::Take(Good::Iron), include_bytes!("../people/s3-roman/vehiclemaker-take_iron.png"), [6, 7], [17, 29]),
    Act::new(Move::Take(Good::Stone), include_bytes!("../people/s3-roman/vehiclemaker-take_stone.png"), [6, 7], [17, 29]),
    Act::new(Move::Carry(Good::Board), include_bytes!("../people/s3-roman/vehiclemaker-walk_board.png"), [6, 12], [15, 31]),
    Act::new(Move::Carry(Good::Iron), include_bytes!("../people/s3-roman/vehiclemaker-walk_iron.png"), [6, 12], [14, 29]),
    Act::new(Move::Carry(Good::Stone), include_bytes!("../people/s3-roman/vehiclemaker-walk_stone.png"), [6, 12], [14, 29]),
];

#[rustfmt::skip]
static S3_ROMAN_SERVANT: [Act; 4] = [
    Act::new(Move::Walk, include_bytes!("../people/s3-roman/servant-walk.png"), [6, 12], [14, 29]),
    Act::new(Move::Work, include_bytes!("../people/s3-roman/servant-work.png"), [6, 14], [18, 30]),
    Act::new(Move::Take(Good::Drink), include_bytes!("../people/s3-roman/servant-take_drink.png"), [6, 7], [17, 29]),
    Act::new(Move::Carry(Good::Drink), include_bytes!("../people/s3-roman/servant-walk_drink.png"), [6, 12], [14, 29]),
];

#[rustfmt::skip]
static S3_ROMAN_GARDENER: [Act; 2] = [
    Act::new(Move::Walk, include_bytes!("../people/s3-roman/gardener-walk.png"), [6, 12], [14, 33]),
    Act::new(Move::Work, include_bytes!("../people/s3-roman/gardener-work.png"), [6, 13], [19, 29]),
];

#[rustfmt::skip]
static S3_ROMAN_SABOTEUR: [Act; 2] = [
    Act::new(Move::Walk, include_bytes!("../people/s3-roman/saboteur-walk.png"), [6, 12], [14, 30]),
    Act::new(Move::Work, include_bytes!("../people/s3-roman/saboteur-work.png"), [6, 25], [18, 24]),
];

#[rustfmt::skip]
static S3_ROMAN_LEADER: [Act; 3] = [
    Act::new(Move::Walk, include_bytes!("../people/s3-roman/leader-walk.png"), [6, 12], [16, 35]),
    Act::new(Move::Fight, include_bytes!("../people/s3-roman/leader-fight.png"), [6, 13], [28, 39]),
    Act::new(Move::Die, include_bytes!("../people/s3-roman/leader-die.png"), [6, 12], [32, 37]),
];

#[rustfmt::skip]
static S3_ROMAN_WARSHIP: [Act; 4] = [
    Act::new(Move::Walk, include_bytes!("../people/s3-roman/warship-walk.png"), [6, 1], [106, 110]),
    Act::new(Move::Fight, include_bytes!("../people/s3-roman/warship-fight.png"), [6, 6], [124, 110]),
    Act::new(Move::Turn, include_bytes!("../people/s3-roman/warship-turn.png"), [16, 1], [106, 112]),
    Act::new(Move::Built, include_bytes!("../people/s3-roman/warship-build.png"), [1, 1], [75, 100]),
];

#[rustfmt::skip]
static S3_ROMAN_SPECIAL1: [Act; 4] = [
    Act::new(Move::Walk, include_bytes!("../people/s3-roman/special1-walk.png"), [6, 12], [18, 49]),
    Act::new(Move::Fight, include_bytes!("../people/s3-roman/special1-fight.png"), [6, 25], [30, 50]),
    Act::new(Move::Heal, include_bytes!("../people/s3-roman/special1-heal.png"), [6, 17], [17, 53]),
    Act::new(Move::Die, include_bytes!("../people/s3-roman/special1-die.png"), [6, 12], [45, 52]),
];

#[rustfmt::skip]
static S3_ROMAN_SPECIAL2: [Act; 4] = [
    Act::new(Move::Walk, include_bytes!("../people/s3-roman/special2-walk.png"), [6, 12], [18, 49]),
    Act::new(Move::Fight, include_bytes!("../people/s3-roman/special2-fight.png"), [6, 25], [30, 49]),
    Act::new(Move::Heal, include_bytes!("../people/s3-roman/special2-heal.png"), [6, 17], [17, 53]),
    Act::new(Move::Die, include_bytes!("../people/s3-roman/special2-die.png"), [6, 12], [45, 52]),
];

#[rustfmt::skip]
static S3_ROMAN_SPECIAL3: [Act; 4] = [
    Act::new(Move::Walk, include_bytes!("../people/s3-roman/special3-walk.png"), [6, 12], [18, 51]),
    Act::new(Move::Fight, include_bytes!("../people/s3-roman/special3-fight.png"), [6, 25], [33, 51]),
    Act::new(Move::Heal, include_bytes!("../people/s3-roman/special3-heal.png"), [6, 17], [17, 54]),
    Act::new(Move::Die, include_bytes!("../people/s3-roman/special3-die.png"), [6, 12], [47, 55]),
];

#[rustfmt::skip]
static S3_EGYPTIAN_CART: [Act; 4] = [
    Act::new(Move::Walk, include_bytes!("../people/s3-egyptian/cart-empty.png"), [6, 12], [41, 44]),
    Act::new(Move::Loaded, include_bytes!("../people/s3-egyptian/cart-full.png"), [6, 12], [41, 45]),
    Act::new(Move::Turn, include_bytes!("../people/s3-egyptian/cart-turn.png"), [16, 2], [41, 49]),
    Act::new(Move::Built, include_bytes!("../people/s3-egyptian/cart-build.png"), [1, 1], [23, 44]),
];

#[rustfmt::skip]
static S3_EGYPTIAN_BURNER: [Act; 5] = [
    Act::new(Move::Walk, include_bytes!("../people/s3-egyptian/burner-walk.png"), [6, 12], [13, 30]),
    Act::new(Move::Take(Good::Coal), include_bytes!("../people/s3-egyptian/burner-take_coal.png"), [6, 7], [14, 31]),
    Act::new(Move::Take(Good::Log), include_bytes!("../people/s3-egyptian/burner-take_log.png"), [6, 9], [17, 29]),
    Act::new(Move::Carry(Good::Coal), include_bytes!("../people/s3-egyptian/burner-walk_coal.png"), [6, 12], [13, 30]),
    Act::new(Move::Carry(Good::Log), include_bytes!("../people/s3-egyptian/burner-walk_log.png"), [6, 12], [14, 31]),
];

#[rustfmt::skip]
static S3_EGYPTIAN_HUNTER: [Act; 5] = [
    Act::new(Move::Walk, include_bytes!("../people/s3-egyptian/hunter-walk.png"), [6, 12], [19, 30]),
    Act::new(Move::Work, include_bytes!("../people/s3-egyptian/hunter-shoot.png"), [6, 20], [20, 34]),
    Act::new(Move::Skin, include_bytes!("../people/s3-egyptian/hunter-take_game.png"), [6, 8], [19, 26]),
    Act::new(Move::Take(Good::Meat), include_bytes!("../people/s3-egyptian/hunter-take_meat.png"), [6, 8], [17, 29]),
    Act::new(Move::Carry(Good::Meat), include_bytes!("../people/s3-egyptian/hunter-walk_meat.png"), [6, 12], [19, 30]),
];

#[rustfmt::skip]
static S3_EGYPTIAN_GROWER: [Act; 7] = [
    Act::new(Move::Walk, include_bytes!("../people/s3-egyptian/grower-walk.png"), [6, 12], [13, 30]),
    Act::new(Move::Work, include_bytes!("../people/s3-egyptian/grower-work.png"), [6, 12], [15, 29]),
    Act::new(Move::Stoop, include_bytes!("../people/s3-egyptian/grower-take.png"), [6, 7], [17, 29]),
    Act::new(Move::Plant, include_bytes!("../people/s3-egyptian/grower-plant.png"), [6, 25], [16, 30]),
    Act::new(Move::Take(Good::Crop), include_bytes!("../people/s3-egyptian/grower-take_crop.png"), [6, 7], [14, 31]),
    Act::new(Move::Carry(Good::Crop), include_bytes!("../people/s3-egyptian/grower-walk_crop.png"), [6, 12], [13, 30]),
    Act::new(Move::Carry(Good::Plant), include_bytes!("../people/s3-egyptian/grower-walk_plant.png"), [6, 12], [13, 30]),
];

#[rustfmt::skip]
static S3_EGYPTIAN_AMMOMAN: [Act; 10] = [
    Act::new(Move::Walk, include_bytes!("../people/s3-egyptian/ammoman-walk.png"), [6, 12], [13, 30]),
    Act::new(Move::Stoop, include_bytes!("../people/s3-egyptian/ammoman-take.png"), [6, 7], [17, 29]),
    Act::new(Move::Take(Good::Ammunition), include_bytes!("../people/s3-egyptian/ammoman-take_ammo.png"), [6, 7], [17, 29]),
    Act::new(Move::Take(Good::Coal), include_bytes!("../people/s3-egyptian/ammoman-take_coal.png"), [6, 7], [17, 29]),
    Act::new(Move::Take(Good::Stone), include_bytes!("../people/s3-egyptian/ammoman-take_stone.png"), [6, 7], [17, 29]),
    Act::new(Move::Take(Good::Sulfur), include_bytes!("../people/s3-egyptian/ammoman-take_sulfur.png"), [6, 7], [17, 29]),
    Act::new(Move::Carry(Good::Ammunition), include_bytes!("../people/s3-egyptian/ammoman-walk_ammo.png"), [6, 12], [15, 30]),
    Act::new(Move::Carry(Good::Coal), include_bytes!("../people/s3-egyptian/ammoman-walk_coal.png"), [6, 12], [13, 30]),
    Act::new(Move::Carry(Good::Stone), include_bytes!("../people/s3-egyptian/ammoman-walk_stone.png"), [6, 12], [13, 30]),
    Act::new(Move::Carry(Good::Sulfur), include_bytes!("../people/s3-egyptian/ammoman-walk_sulfur.png"), [6, 12], [13, 30]),
];

#[rustfmt::skip]
static S3_EGYPTIAN_VEHICLEMAKER: [Act; 8] = [
    Act::new(Move::Walk, include_bytes!("../people/s3-egyptian/vehiclemaker-walk.png"), [6, 12], [13, 30]),
    Act::new(Move::Work, include_bytes!("../people/s3-egyptian/vehiclemaker-work.png"), [6, 12], [17, 38]),
    Act::new(Move::Take(Good::Board), include_bytes!("../people/s3-egyptian/vehiclemaker-take_board.png"), [6, 9], [17, 29]),
    Act::new(Move::Take(Good::Iron), include_bytes!("../people/s3-egyptian/vehiclemaker-take_iron.png"), [6, 7], [17, 29]),
    Act::new(Move::Take(Good::Stone), include_bytes!("../people/s3-egyptian/vehiclemaker-take_stone.png"), [6, 7], [17, 29]),
    Act::new(Move::Carry(Good::Board), include_bytes!("../people/s3-egyptian/vehiclemaker-walk_board.png"), [6, 12], [15, 31]),
    Act::new(Move::Carry(Good::Iron), include_bytes!("../people/s3-egyptian/vehiclemaker-walk_iron.png"), [6, 12], [13, 30]),
    Act::new(Move::Carry(Good::Stone), include_bytes!("../people/s3-egyptian/vehiclemaker-walk_stone.png"), [6, 12], [13, 30]),
];

#[rustfmt::skip]
static S3_EGYPTIAN_SERVANT: [Act; 4] = [
    Act::new(Move::Walk, include_bytes!("../people/s3-egyptian/servant-walk.png"), [6, 12], [13, 30]),
    Act::new(Move::Work, include_bytes!("../people/s3-egyptian/servant-work.png"), [6, 14], [18, 30]),
    Act::new(Move::Take(Good::Drink), include_bytes!("../people/s3-egyptian/servant-take_drink.png"), [6, 7], [17, 29]),
    Act::new(Move::Carry(Good::Drink), include_bytes!("../people/s3-egyptian/servant-walk_drink.png"), [6, 12], [13, 30]),
];

#[rustfmt::skip]
static S3_EGYPTIAN_GARDENER: [Act; 2] = [
    Act::new(Move::Walk, include_bytes!("../people/s3-egyptian/gardener-walk.png"), [6, 12], [13, 33]),
    Act::new(Move::Work, include_bytes!("../people/s3-egyptian/gardener-work.png"), [6, 13], [19, 29]),
];

#[rustfmt::skip]
static S3_EGYPTIAN_SABOTEUR: [Act; 2] = [
    Act::new(Move::Walk, include_bytes!("../people/s3-egyptian/saboteur-walk.png"), [6, 12], [13, 30]),
    Act::new(Move::Work, include_bytes!("../people/s3-egyptian/saboteur-work.png"), [6, 25], [18, 25]),
];

#[rustfmt::skip]
static S3_EGYPTIAN_LEADER: [Act; 3] = [
    Act::new(Move::Walk, include_bytes!("../people/s3-egyptian/leader-walk.png"), [6, 12], [15, 34]),
    Act::new(Move::Fight, include_bytes!("../people/s3-egyptian/leader-fight.png"), [6, 13], [27, 39]),
    Act::new(Move::Die, include_bytes!("../people/s3-egyptian/leader-die.png"), [6, 12], [29, 35]),
];

#[rustfmt::skip]
static S3_EGYPTIAN_WARSHIP: [Act; 4] = [
    Act::new(Move::Walk, include_bytes!("../people/s3-egyptian/warship-walk.png"), [6, 1], [111, 110]),
    Act::new(Move::Fight, include_bytes!("../people/s3-egyptian/warship-fight.png"), [6, 6], [124, 110]),
    Act::new(Move::Turn, include_bytes!("../people/s3-egyptian/warship-turn.png"), [16, 1], [111, 130]),
    Act::new(Move::Built, include_bytes!("../people/s3-egyptian/warship-build.png"), [1, 1], [80, 108]),
];

#[rustfmt::skip]
static S3_EGYPTIAN_SPECIAL1: [Act; 3] = [
    Act::new(Move::Walk, include_bytes!("../people/s3-egyptian/special1-walk.png"), [6, 12], [13, 30]),
    Act::new(Move::Fight, include_bytes!("../people/s3-egyptian/special1-fight.png"), [6, 25], [30, 37]),
    Act::new(Move::Die, include_bytes!("../people/s3-egyptian/special1-die.png"), [6, 12], [26, 31]),
];

#[rustfmt::skip]
static S3_EGYPTIAN_SPECIAL2: [Act; 3] = [
    Act::new(Move::Walk, include_bytes!("../people/s3-egyptian/special2-walk.png"), [6, 12], [13, 30]),
    Act::new(Move::Fight, include_bytes!("../people/s3-egyptian/special2-fight.png"), [6, 25], [30, 37]),
    Act::new(Move::Die, include_bytes!("../people/s3-egyptian/special2-die.png"), [6, 12], [26, 31]),
];

#[rustfmt::skip]
static S3_EGYPTIAN_SPECIAL3: [Act; 3] = [
    Act::new(Move::Walk, include_bytes!("../people/s3-egyptian/special3-walk.png"), [6, 12], [13, 33]),
    Act::new(Move::Fight, include_bytes!("../people/s3-egyptian/special3-fight.png"), [6, 25], [30, 37]),
    Act::new(Move::Die, include_bytes!("../people/s3-egyptian/special3-die.png"), [6, 12], [28, 34]),
];

#[rustfmt::skip]
static S3_ASIAN_CART: [Act; 4] = [
    Act::new(Move::Walk, include_bytes!("../people/s3-asian/cart-empty.png"), [6, 12], [41, 42]),
    Act::new(Move::Loaded, include_bytes!("../people/s3-asian/cart-full.png"), [6, 12], [41, 44]),
    Act::new(Move::Turn, include_bytes!("../people/s3-asian/cart-turn.png"), [16, 2], [41, 51]),
    Act::new(Move::Built, include_bytes!("../people/s3-asian/cart-build.png"), [1, 1], [23, 41]),
];

#[rustfmt::skip]
static S3_ASIAN_BURNER: [Act; 5] = [
    Act::new(Move::Walk, include_bytes!("../people/s3-asian/burner-walk.png"), [6, 12], [14, 30]),
    Act::new(Move::Take(Good::Coal), include_bytes!("../people/s3-asian/burner-take_coal.png"), [6, 7], [14, 30]),
    Act::new(Move::Take(Good::Log), include_bytes!("../people/s3-asian/burner-take_log.png"), [6, 9], [17, 29]),
    Act::new(Move::Carry(Good::Coal), include_bytes!("../people/s3-asian/burner-walk_coal.png"), [6, 12], [14, 30]),
    Act::new(Move::Carry(Good::Log), include_bytes!("../people/s3-asian/burner-walk_log.png"), [6, 12], [14, 31]),
];

#[rustfmt::skip]
static S3_ASIAN_HUNTER: [Act; 5] = [
    Act::new(Move::Walk, include_bytes!("../people/s3-asian/hunter-walk.png"), [6, 12], [21, 30]),
    Act::new(Move::Work, include_bytes!("../people/s3-asian/hunter-shoot.png"), [6, 20], [22, 35]),
    Act::new(Move::Skin, include_bytes!("../people/s3-asian/hunter-take_game.png"), [6, 8], [19, 25]),
    Act::new(Move::Take(Good::Meat), include_bytes!("../people/s3-asian/hunter-take_meat.png"), [6, 8], [17, 29]),
    Act::new(Move::Carry(Good::Meat), include_bytes!("../people/s3-asian/hunter-walk_meat.png"), [6, 12], [21, 30]),
];

#[rustfmt::skip]
static S3_ASIAN_VEHICLEMAKER: [Act; 8] = [
    Act::new(Move::Walk, include_bytes!("../people/s3-asian/vehiclemaker-walk.png"), [6, 12], [14, 30]),
    Act::new(Move::Work, include_bytes!("../people/s3-asian/vehiclemaker-work.png"), [6, 12], [17, 38]),
    Act::new(Move::Take(Good::Board), include_bytes!("../people/s3-asian/vehiclemaker-take_board.png"), [6, 9], [17, 29]),
    Act::new(Move::Take(Good::Iron), include_bytes!("../people/s3-asian/vehiclemaker-take_iron.png"), [6, 7], [17, 29]),
    Act::new(Move::Take(Good::Stone), include_bytes!("../people/s3-asian/vehiclemaker-take_stone.png"), [6, 7], [17, 29]),
    Act::new(Move::Carry(Good::Board), include_bytes!("../people/s3-asian/vehiclemaker-walk_board.png"), [6, 12], [15, 31]),
    Act::new(Move::Carry(Good::Iron), include_bytes!("../people/s3-asian/vehiclemaker-walk_iron.png"), [6, 12], [14, 30]),
    Act::new(Move::Carry(Good::Stone), include_bytes!("../people/s3-asian/vehiclemaker-walk_stone.png"), [6, 12], [14, 30]),
];

#[rustfmt::skip]
static S3_ASIAN_SERVANT: [Act; 4] = [
    Act::new(Move::Walk, include_bytes!("../people/s3-asian/servant-walk.png"), [6, 12], [14, 30]),
    Act::new(Move::Work, include_bytes!("../people/s3-asian/servant-work.png"), [6, 14], [18, 30]),
    Act::new(Move::Take(Good::Drink), include_bytes!("../people/s3-asian/servant-take_drink.png"), [6, 7], [17, 29]),
    Act::new(Move::Carry(Good::Drink), include_bytes!("../people/s3-asian/servant-walk_drink.png"), [6, 12], [14, 30]),
];

#[rustfmt::skip]
static S3_ASIAN_GARDENER: [Act; 2] = [
    Act::new(Move::Walk, include_bytes!("../people/s3-asian/gardener-walk.png"), [6, 12], [14, 33]),
    Act::new(Move::Work, include_bytes!("../people/s3-asian/gardener-work.png"), [6, 13], [19, 29]),
];

#[rustfmt::skip]
static S3_ASIAN_SABOTEUR: [Act; 2] = [
    Act::new(Move::Walk, include_bytes!("../people/s3-asian/saboteur-walk.png"), [6, 12], [14, 30]),
    Act::new(Move::Work, include_bytes!("../people/s3-asian/saboteur-work.png"), [6, 25], [18, 24]),
];

#[rustfmt::skip]
static S3_ASIAN_LEADER: [Act; 3] = [
    Act::new(Move::Walk, include_bytes!("../people/s3-asian/leader-walk.png"), [6, 12], [19, 38]),
    Act::new(Move::Fight, include_bytes!("../people/s3-asian/leader-fight.png"), [6, 13], [31, 42]),
    Act::new(Move::Die, include_bytes!("../people/s3-asian/leader-die.png"), [6, 12], [36, 39]),
];

#[rustfmt::skip]
static S3_ASIAN_WARSHIP: [Act; 4] = [
    Act::new(Move::Walk, include_bytes!("../people/s3-asian/warship-walk.png"), [6, 1], [120, 117]),
    Act::new(Move::Fight, include_bytes!("../people/s3-asian/warship-fight.png"), [6, 6], [124, 117]),
    Act::new(Move::Turn, include_bytes!("../people/s3-asian/warship-turn.png"), [16, 1], [120, 130]),
    Act::new(Move::Built, include_bytes!("../people/s3-asian/warship-build.png"), [1, 1], [86, 100]),
];

#[rustfmt::skip]
static S3_ASIAN_SPECIAL1: [Act; 3] = [
    Act::new(Move::Walk, include_bytes!("../people/s3-asian/special1-walk.png"), [6, 12], [28, 30]),
    Act::new(Move::Fight, include_bytes!("../people/s3-asian/special1-fight.png"), [6, 25], [43, 39]),
    Act::new(Move::Die, include_bytes!("../people/s3-asian/special1-die.png"), [6, 12], [39, 46]),
];

#[rustfmt::skip]
static S3_ASIAN_SPECIAL2: [Act; 3] = [
    Act::new(Move::Walk, include_bytes!("../people/s3-asian/special2-walk.png"), [6, 12], [28, 35]),
    Act::new(Move::Fight, include_bytes!("../people/s3-asian/special2-fight.png"), [6, 25], [46, 54]),
    Act::new(Move::Die, include_bytes!("../people/s3-asian/special2-die.png"), [6, 12], [39, 46]),
];

#[rustfmt::skip]
static S3_ASIAN_SPECIAL3: [Act; 3] = [
    Act::new(Move::Walk, include_bytes!("../people/s3-asian/special3-walk.png"), [6, 12], [28, 35]),
    Act::new(Move::Fight, include_bytes!("../people/s3-asian/special3-fight.png"), [6, 25], [46, 54]),
    Act::new(Move::Die, include_bytes!("../people/s3-asian/special3-die.png"), [6, 12], [39, 46]),
];

#[rustfmt::skip]
static S3_AMAZON_CART: [Act; 4] = [
    Act::new(Move::Walk, include_bytes!("../people/s3-amazon/cart-empty.png"), [6, 12], [41, 42]),
    Act::new(Move::Loaded, include_bytes!("../people/s3-amazon/cart-full.png"), [6, 12], [41, 42]),
    Act::new(Move::Turn, include_bytes!("../people/s3-amazon/cart-turn.png"), [16, 2], [41, 45]),
    Act::new(Move::Built, include_bytes!("../people/s3-amazon/cart-build.png"), [1, 1], [23, 40]),
];

#[rustfmt::skip]
static S3_AMAZON_BURNER: [Act; 5] = [
    Act::new(Move::Walk, include_bytes!("../people/s3-amazon/burner-walk.png"), [6, 12], [14, 37]),
    Act::new(Move::Take(Good::Coal), include_bytes!("../people/s3-amazon/burner-take_coal.png"), [6, 7], [14, 39]),
    Act::new(Move::Take(Good::Log), include_bytes!("../people/s3-amazon/burner-take_log.png"), [6, 9], [26, 37]),
    Act::new(Move::Carry(Good::Coal), include_bytes!("../people/s3-amazon/burner-walk_coal.png"), [6, 12], [13, 38]),
    Act::new(Move::Carry(Good::Log), include_bytes!("../people/s3-amazon/burner-walk_log.png"), [6, 12], [14, 38]),
];

#[rustfmt::skip]
static S3_AMAZON_HUNTER: [Act; 5] = [
    Act::new(Move::Walk, include_bytes!("../people/s3-amazon/hunter-walk.png"), [6, 12], [22, 38]),
    Act::new(Move::Work, include_bytes!("../people/s3-amazon/hunter-shoot.png"), [6, 20], [22, 40]),
    Act::new(Move::Skin, include_bytes!("../people/s3-amazon/hunter-take_game.png"), [6, 8], [19, 33]),
    Act::new(Move::Take(Good::Meat), include_bytes!("../people/s3-amazon/hunter-take_meat.png"), [6, 8], [26, 36]),
    Act::new(Move::Carry(Good::Meat), include_bytes!("../people/s3-amazon/hunter-walk_meat.png"), [6, 12], [22, 38]),
];

#[rustfmt::skip]
static S3_AMAZON_AMMOMAN: [Act; 10] = [
    Act::new(Move::Walk, include_bytes!("../people/s3-amazon/ammoman-walk.png"), [6, 12], [14, 37]),
    Act::new(Move::Stoop, include_bytes!("../people/s3-amazon/ammoman-take.png"), [6, 7], [26, 36]),
    Act::new(Move::Take(Good::Ammunition), include_bytes!("../people/s3-amazon/ammoman-take_ammo.png"), [6, 7], [26, 36]),
    Act::new(Move::Take(Good::Coal), include_bytes!("../people/s3-amazon/ammoman-take_coal.png"), [6, 7], [26, 36]),
    Act::new(Move::Take(Good::Stone), include_bytes!("../people/s3-amazon/ammoman-take_stone.png"), [6, 7], [26, 36]),
    Act::new(Move::Take(Good::Sulfur), include_bytes!("../people/s3-amazon/ammoman-take_sulfur.png"), [6, 7], [26, 36]),
    Act::new(Move::Carry(Good::Ammunition), include_bytes!("../people/s3-amazon/ammoman-walk_ammo.png"), [6, 12], [13, 37]),
    Act::new(Move::Carry(Good::Coal), include_bytes!("../people/s3-amazon/ammoman-walk_coal.png"), [6, 12], [13, 37]),
    Act::new(Move::Carry(Good::Stone), include_bytes!("../people/s3-amazon/ammoman-walk_stone.png"), [6, 12], [13, 37]),
    Act::new(Move::Carry(Good::Sulfur), include_bytes!("../people/s3-amazon/ammoman-walk_sulfur.png"), [6, 12], [13, 37]),
];

#[rustfmt::skip]
static S3_AMAZON_VEHICLEMAKER: [Act; 8] = [
    Act::new(Move::Walk, include_bytes!("../people/s3-amazon/vehiclemaker-walk.png"), [6, 12], [13, 37]),
    Act::new(Move::Work, include_bytes!("../people/s3-amazon/vehiclemaker-work.png"), [6, 12], [26, 40]),
    Act::new(Move::Take(Good::Board), include_bytes!("../people/s3-amazon/vehiclemaker-take_board.png"), [6, 9], [26, 36]),
    Act::new(Move::Take(Good::Iron), include_bytes!("../people/s3-amazon/vehiclemaker-take_iron.png"), [6, 7], [26, 36]),
    Act::new(Move::Take(Good::Stone), include_bytes!("../people/s3-amazon/vehiclemaker-take_stone.png"), [6, 7], [26, 36]),
    Act::new(Move::Carry(Good::Board), include_bytes!("../people/s3-amazon/vehiclemaker-walk_board.png"), [6, 12], [15, 39]),
    Act::new(Move::Carry(Good::Iron), include_bytes!("../people/s3-amazon/vehiclemaker-walk_iron.png"), [6, 12], [13, 37]),
    Act::new(Move::Carry(Good::Stone), include_bytes!("../people/s3-amazon/vehiclemaker-walk_stone.png"), [6, 12], [13, 37]),
];

#[rustfmt::skip]
static S3_AMAZON_SERVANT: [Act; 4] = [
    Act::new(Move::Walk, include_bytes!("../people/s3-amazon/servant-walk.png"), [6, 12], [14, 39]),
    Act::new(Move::Work, include_bytes!("../people/s3-amazon/servant-work.png"), [6, 14], [19, 39]),
    Act::new(Move::Take(Good::Drink), include_bytes!("../people/s3-amazon/servant-take_drink.png"), [6, 7], [26, 38]),
    Act::new(Move::Carry(Good::Drink), include_bytes!("../people/s3-amazon/servant-walk_drink.png"), [6, 12], [13, 39]),
];

#[rustfmt::skip]
static S3_AMAZON_GARDENER: [Act; 2] = [
    Act::new(Move::Walk, include_bytes!("../people/s3-amazon/gardener-walk.png"), [6, 12], [13, 40]),
    Act::new(Move::Work, include_bytes!("../people/s3-amazon/gardener-work.png"), [6, 13], [19, 37]),
];

#[rustfmt::skip]
static S3_AMAZON_SABOTEUR: [Act; 2] = [
    Act::new(Move::Walk, include_bytes!("../people/s3-amazon/saboteur-walk.png"), [6, 12], [14, 38]),
    Act::new(Move::Work, include_bytes!("../people/s3-amazon/saboteur-work.png"), [6, 25], [21, 32]),
];

#[rustfmt::skip]
static S3_AMAZON_LEADER: [Act; 3] = [
    Act::new(Move::Walk, include_bytes!("../people/s3-amazon/leader-walk.png"), [6, 12], [16, 39]),
    Act::new(Move::Fight, include_bytes!("../people/s3-amazon/leader-fight.png"), [6, 13], [29, 46]),
    Act::new(Move::Die, include_bytes!("../people/s3-amazon/leader-die.png"), [6, 12], [34, 44]),
];

#[rustfmt::skip]
static S3_AMAZON_WARSHIP: [Act; 4] = [
    Act::new(Move::Walk, include_bytes!("../people/s3-amazon/warship-walk.png"), [6, 1], [103, 110]),
    Act::new(Move::Fight, include_bytes!("../people/s3-amazon/warship-fight.png"), [6, 6], [124, 110]),
    Act::new(Move::Turn, include_bytes!("../people/s3-amazon/warship-turn.png"), [16, 1], [103, 112]),
    Act::new(Move::Built, include_bytes!("../people/s3-amazon/warship-build.png"), [1, 1], [74, 104]),
];

#[rustfmt::skip]
static S3_AMAZON_SPECIAL1: [Act; 3] = [
    Act::new(Move::Walk, include_bytes!("../people/s3-amazon/special1-walk.png"), [6, 12], [15, 46]),
    Act::new(Move::Fight, include_bytes!("../people/s3-amazon/special1-fight.png"), [6, 25], [43, 46]),
    Act::new(Move::Die, include_bytes!("../people/s3-amazon/special1-die.png"), [6, 12], [33, 47]),
];

#[rustfmt::skip]
static S3_AMAZON_SPECIAL2: [Act; 3] = [
    Act::new(Move::Walk, include_bytes!("../people/s3-amazon/special2-walk.png"), [6, 12], [15, 46]),
    Act::new(Move::Fight, include_bytes!("../people/s3-amazon/special2-fight.png"), [6, 25], [43, 46]),
    Act::new(Move::Die, include_bytes!("../people/s3-amazon/special2-die.png"), [6, 12], [33, 47]),
];

#[rustfmt::skip]
static S3_AMAZON_SPECIAL3: [Act; 3] = [
    Act::new(Move::Walk, include_bytes!("../people/s3-amazon/special3-walk.png"), [6, 12], [15, 46]),
    Act::new(Move::Fight, include_bytes!("../people/s3-amazon/special3-fight.png"), [6, 25], [43, 46]),
    Act::new(Move::Die, include_bytes!("../people/s3-amazon/special3-die.png"), [6, 12], [33, 47]),
];

#[rustfmt::skip]
static S4_ROMAN_BURNER: [Act; 5] = [
    Act::new(Move::Walk, include_bytes!("../people/s4-roman/burner-walk.png"), [6, 13], [19, 43]),
    Act::new(Move::Take(Good::Coal), include_bytes!("../people/s4-roman/burner-take_coal.png"), [6, 7], [20, 44]),
    Act::new(Move::Take(Good::Board), include_bytes!("../people/s4-roman/burner-take_plank.png"), [6, 9], [24, 42]),
    Act::new(Move::Carry(Good::Coal), include_bytes!("../people/s4-roman/burner-walk_coal.png"), [6, 13], [19, 44]),
    Act::new(Move::Carry(Good::Board), include_bytes!("../people/s4-roman/burner-walk_plank.png"), [6, 13], [21, 45]),
];

#[rustfmt::skip]
static S4_ROMAN_ALCHEMIST: [Act; 14] = [
    Act::new(Move::Walk, include_bytes!("../people/s4-roman/alchemist-walk.png"), [6, 13], [20, 43]),
    Act::new(Move::Work, include_bytes!("../people/s4-roman/alchemist-mix.png"), [6, 24], [17, 47]),
    Act::new(Move::Stoop, include_bytes!("../people/s4-roman/alchemist-take.png"), [6, 7], [24, 42]),
    Act::new(Move::Take(Good::Gems), include_bytes!("../people/s4-roman/alchemist-take_gems.png"), [6, 7], [24, 42]),
    Act::new(Move::Take(Good::Gold), include_bytes!("../people/s4-roman/alchemist-take_gold.png"), [6, 7], [24, 42]),
    Act::new(Move::Take(Good::Iron), include_bytes!("../people/s4-roman/alchemist-take_iron.png"), [6, 7], [24, 42]),
    Act::new(Move::Take(Good::Metals), include_bytes!("../people/s4-roman/alchemist-take_metals.png"), [6, 7], [24, 42]),
    Act::new(Move::Take(Good::Sulfur), include_bytes!("../people/s4-roman/alchemist-take_sulfur.png"), [6, 7], [24, 42]),
    Act::new(Move::Carry(Good::Flasks), include_bytes!("../people/s4-roman/alchemist-walk_flasks.png"), [6, 13], [19, 43]),
    Act::new(Move::Carry(Good::Gems), include_bytes!("../people/s4-roman/alchemist-walk_gems.png"), [6, 13], [19, 43]),
    Act::new(Move::Carry(Good::Gold), include_bytes!("../people/s4-roman/alchemist-walk_gold.png"), [6, 13], [19, 43]),
    Act::new(Move::Carry(Good::Iron), include_bytes!("../people/s4-roman/alchemist-walk_iron.png"), [6, 13], [19, 43]),
    Act::new(Move::Carry(Good::Metals), include_bytes!("../people/s4-roman/alchemist-walk_metals.png"), [6, 13], [19, 43]),
    Act::new(Move::Carry(Good::Sulfur), include_bytes!("../people/s4-roman/alchemist-walk_sulfur.png"), [6, 13], [19, 43]),
];

#[rustfmt::skip]
static S4_ROMAN_GROWER: [Act; 7] = [
    Act::new(Move::Walk, include_bytes!("../people/s4-roman/grower-walk.png"), [6, 13], [19, 43]),
    Act::new(Move::Work, include_bytes!("../people/s4-roman/grower-work.png"), [6, 12], [21, 42]),
    Act::new(Move::Stoop, include_bytes!("../people/s4-roman/grower-take.png"), [6, 7], [24, 42]),
    Act::new(Move::Plant, include_bytes!("../people/s4-roman/grower-plant.png"), [6, 25], [23, 43]),
    Act::new(Move::Take(Good::Crop), include_bytes!("../people/s4-roman/grower-take_crop.png"), [6, 7], [20, 44]),
    Act::new(Move::Carry(Good::Crop), include_bytes!("../people/s4-roman/grower-walk_crop.png"), [6, 13], [19, 44]),
    Act::new(Move::Carry(Good::Plant), include_bytes!("../people/s4-roman/grower-walk_plant.png"), [6, 13], [19, 43]),
];

#[rustfmt::skip]
static S4_ROMAN_PIKEMAN1: [Act; 3] = [
    Act::new(Move::Walk, include_bytes!("../people/s4-roman/pikeman1-walk.png"), [6, 13], [35, 43]),
    Act::new(Move::Fight, include_bytes!("../people/s4-roman/pikeman1-fight.png"), [6, 12], [40, 45]),
    Act::new(Move::Die, include_bytes!("../people/s4-roman/pikeman1-die.png"), [6, 12], [55, 65]),
];

#[rustfmt::skip]
static S4_ROMAN_PIKEMAN2: [Act; 3] = [
    Act::new(Move::Walk, include_bytes!("../people/s4-roman/pikeman2-walk.png"), [6, 13], [35, 49]),
    Act::new(Move::Fight, include_bytes!("../people/s4-roman/pikeman2-fight.png"), [6, 12], [40, 48]),
    Act::new(Move::Die, include_bytes!("../people/s4-roman/pikeman2-die.png"), [6, 12], [55, 65]),
];

#[rustfmt::skip]
static S4_ROMAN_PIKEMAN3: [Act; 3] = [
    Act::new(Move::Walk, include_bytes!("../people/s4-roman/pikeman3-walk.png"), [6, 13], [35, 48]),
    Act::new(Move::Fight, include_bytes!("../people/s4-roman/pikeman3-fight.png"), [6, 12], [40, 51]),
    Act::new(Move::Die, include_bytes!("../people/s4-roman/pikeman3-die.png"), [6, 12], [55, 65]),
];

#[rustfmt::skip]
static S4_VIKING_ALCHEMIST: [Act; 14] = [
    Act::new(Move::Walk, include_bytes!("../people/s4-viking/alchemist-walk.png"), [6, 13], [20, 41]),
    Act::new(Move::Work, include_bytes!("../people/s4-viking/alchemist-mix.png"), [6, 24], [17, 45]),
    Act::new(Move::Stoop, include_bytes!("../people/s4-viking/alchemist-take.png"), [6, 7], [24, 40]),
    Act::new(Move::Take(Good::Gems), include_bytes!("../people/s4-viking/alchemist-take_gems.png"), [6, 7], [24, 40]),
    Act::new(Move::Take(Good::Gold), include_bytes!("../people/s4-viking/alchemist-take_gold.png"), [6, 7], [24, 40]),
    Act::new(Move::Take(Good::Iron), include_bytes!("../people/s4-viking/alchemist-take_iron.png"), [6, 7], [24, 40]),
    Act::new(Move::Take(Good::Metals), include_bytes!("../people/s4-viking/alchemist-take_metals.png"), [6, 7], [24, 40]),
    Act::new(Move::Take(Good::Sulfur), include_bytes!("../people/s4-viking/alchemist-take_sulfur.png"), [6, 7], [24, 40]),
    Act::new(Move::Carry(Good::Flasks), include_bytes!("../people/s4-viking/alchemist-walk_flasks.png"), [6, 13], [18, 41]),
    Act::new(Move::Carry(Good::Gems), include_bytes!("../people/s4-viking/alchemist-walk_gems.png"), [6, 13], [18, 41]),
    Act::new(Move::Carry(Good::Gold), include_bytes!("../people/s4-viking/alchemist-walk_gold.png"), [6, 13], [18, 41]),
    Act::new(Move::Carry(Good::Iron), include_bytes!("../people/s4-viking/alchemist-walk_iron.png"), [6, 13], [18, 41]),
    Act::new(Move::Carry(Good::Metals), include_bytes!("../people/s4-viking/alchemist-walk_metals.png"), [6, 13], [18, 41]),
    Act::new(Move::Carry(Good::Sulfur), include_bytes!("../people/s4-viking/alchemist-walk_sulfur.png"), [6, 13], [18, 41]),
];

#[rustfmt::skip]
static S4_VIKING_AMMOMAN: [Act; 8] = [
    Act::new(Move::Walk, include_bytes!("../people/s4-viking/ammoman-walk.png"), [6, 13], [19, 42]),
    Act::new(Move::Stoop, include_bytes!("../people/s4-viking/ammoman-take.png"), [6, 7], [24, 41]),
    Act::new(Move::Take(Good::Ammunition), include_bytes!("../people/s4-viking/ammoman-take_ammo.png"), [6, 7], [24, 41]),
    Act::new(Move::Take(Good::Coal), include_bytes!("../people/s4-viking/ammoman-take_coal.png"), [6, 7], [24, 41]),
    Act::new(Move::Take(Good::Sulfur), include_bytes!("../people/s4-viking/ammoman-take_sulfur.png"), [6, 7], [24, 41]),
    Act::new(Move::Carry(Good::Ammunition), include_bytes!("../people/s4-viking/ammoman-walk_ammo.png"), [6, 13], [19, 42]),
    Act::new(Move::Carry(Good::Coal), include_bytes!("../people/s4-viking/ammoman-walk_coal.png"), [6, 13], [19, 42]),
    Act::new(Move::Carry(Good::Sulfur), include_bytes!("../people/s4-viking/ammoman-walk_sulfur.png"), [6, 13], [19, 42]),
];

#[rustfmt::skip]
static S4_VIKING_PIKEMAN1: [Act; 3] = [
    Act::new(Move::Walk, include_bytes!("../people/s4-viking/pikeman1-walk.png"), [6, 13], [35, 46]),
    Act::new(Move::Fight, include_bytes!("../people/s4-viking/pikeman1-fight.png"), [6, 12], [40, 45]),
    Act::new(Move::Die, include_bytes!("../people/s4-viking/pikeman1-die.png"), [6, 12], [55, 65]),
];

#[rustfmt::skip]
static S4_VIKING_PIKEMAN2: [Act; 3] = [
    Act::new(Move::Walk, include_bytes!("../people/s4-viking/pikeman2-walk.png"), [6, 13], [35, 46]),
    Act::new(Move::Fight, include_bytes!("../people/s4-viking/pikeman2-fight.png"), [6, 12], [40, 46]),
    Act::new(Move::Die, include_bytes!("../people/s4-viking/pikeman2-die.png"), [6, 12], [55, 65]),
];

#[rustfmt::skip]
static S4_VIKING_PIKEMAN3: [Act; 3] = [
    Act::new(Move::Walk, include_bytes!("../people/s4-viking/pikeman3-walk.png"), [6, 13], [35, 48]),
    Act::new(Move::Fight, include_bytes!("../people/s4-viking/pikeman3-fight.png"), [6, 12], [40, 47]),
    Act::new(Move::Die, include_bytes!("../people/s4-viking/pikeman3-die.png"), [6, 12], [55, 65]),
];

#[rustfmt::skip]
static S4_MAYAN_BURNER: [Act; 5] = [
    Act::new(Move::Walk, include_bytes!("../people/s4-mayan/burner-walk.png"), [6, 13], [18, 42]),
    Act::new(Move::Take(Good::Coal), include_bytes!("../people/s4-mayan/burner-take_coal.png"), [6, 7], [20, 43]),
    Act::new(Move::Take(Good::Board), include_bytes!("../people/s4-mayan/burner-take_plank.png"), [6, 9], [24, 41]),
    Act::new(Move::Carry(Good::Coal), include_bytes!("../people/s4-mayan/burner-walk_coal.png"), [6, 13], [19, 43]),
    Act::new(Move::Carry(Good::Board), include_bytes!("../people/s4-mayan/burner-walk_plank.png"), [6, 13], [21, 43]),
];

#[rustfmt::skip]
static S4_MAYAN_ALCHEMIST: [Act; 14] = [
    Act::new(Move::Walk, include_bytes!("../people/s4-mayan/alchemist-walk.png"), [6, 13], [20, 42]),
    Act::new(Move::Work, include_bytes!("../people/s4-mayan/alchemist-mix.png"), [6, 24], [17, 46]),
    Act::new(Move::Stoop, include_bytes!("../people/s4-mayan/alchemist-take.png"), [6, 7], [23, 41]),
    Act::new(Move::Take(Good::Gems), include_bytes!("../people/s4-mayan/alchemist-take_gems.png"), [6, 7], [23, 41]),
    Act::new(Move::Take(Good::Gold), include_bytes!("../people/s4-mayan/alchemist-take_gold.png"), [6, 7], [23, 41]),
    Act::new(Move::Take(Good::Iron), include_bytes!("../people/s4-mayan/alchemist-take_iron.png"), [6, 7], [23, 41]),
    Act::new(Move::Take(Good::Metals), include_bytes!("../people/s4-mayan/alchemist-take_metals.png"), [6, 7], [23, 41]),
    Act::new(Move::Take(Good::Sulfur), include_bytes!("../people/s4-mayan/alchemist-take_sulfur.png"), [6, 7], [23, 41]),
    Act::new(Move::Carry(Good::Flasks), include_bytes!("../people/s4-mayan/alchemist-walk_flasks.png"), [6, 13], [18, 42]),
    Act::new(Move::Carry(Good::Gems), include_bytes!("../people/s4-mayan/alchemist-walk_gems.png"), [6, 13], [18, 42]),
    Act::new(Move::Carry(Good::Gold), include_bytes!("../people/s4-mayan/alchemist-walk_gold.png"), [6, 13], [18, 42]),
    Act::new(Move::Carry(Good::Iron), include_bytes!("../people/s4-mayan/alchemist-walk_iron.png"), [6, 13], [18, 42]),
    Act::new(Move::Carry(Good::Metals), include_bytes!("../people/s4-mayan/alchemist-walk_metals.png"), [6, 13], [18, 42]),
    Act::new(Move::Carry(Good::Sulfur), include_bytes!("../people/s4-mayan/alchemist-walk_sulfur.png"), [6, 13], [18, 42]),
];

#[rustfmt::skip]
static S4_MAYAN_PIKEMAN1: [Act; 3] = [
    Act::new(Move::Walk, include_bytes!("../people/s4-mayan/pikeman1-walk.png"), [6, 13], [35, 49]),
    Act::new(Move::Fight, include_bytes!("../people/s4-mayan/pikeman1-fight.png"), [6, 12], [40, 49]),
    Act::new(Move::Die, include_bytes!("../people/s4-mayan/pikeman1-die.png"), [6, 12], [55, 65]),
];

#[rustfmt::skip]
static S4_MAYAN_PIKEMAN2: [Act; 3] = [
    Act::new(Move::Walk, include_bytes!("../people/s4-mayan/pikeman2-walk.png"), [6, 13], [35, 51]),
    Act::new(Move::Fight, include_bytes!("../people/s4-mayan/pikeman2-fight.png"), [6, 12], [40, 52]),
    Act::new(Move::Die, include_bytes!("../people/s4-mayan/pikeman2-die.png"), [6, 12], [55, 65]),
];

#[rustfmt::skip]
static S4_MAYAN_PIKEMAN3: [Act; 3] = [
    Act::new(Move::Walk, include_bytes!("../people/s4-mayan/pikeman3-walk.png"), [6, 13], [35, 55]),
    Act::new(Move::Fight, include_bytes!("../people/s4-mayan/pikeman3-fight.png"), [6, 12], [40, 57]),
    Act::new(Move::Die, include_bytes!("../people/s4-mayan/pikeman3-die.png"), [6, 12], [55, 65]),
];

#[rustfmt::skip]
static S4_TROJAN_BURNER: [Act; 5] = [
    Act::new(Move::Walk, include_bytes!("../people/s4-trojan/burner-walk.png"), [6, 13], [19, 43]),
    Act::new(Move::Take(Good::Coal), include_bytes!("../people/s4-trojan/burner-take_coal.png"), [6, 7], [20, 45]),
    Act::new(Move::Take(Good::Board), include_bytes!("../people/s4-trojan/burner-take_plank.png"), [6, 9], [24, 42]),
    Act::new(Move::Carry(Good::Coal), include_bytes!("../people/s4-trojan/burner-walk_coal.png"), [6, 13], [19, 44]),
    Act::new(Move::Carry(Good::Board), include_bytes!("../people/s4-trojan/burner-walk_plank.png"), [6, 13], [21, 45]),
];

#[rustfmt::skip]
static S4_TROJAN_ALCHEMIST: [Act; 14] = [
    Act::new(Move::Walk, include_bytes!("../people/s4-trojan/alchemist-walk.png"), [6, 13], [20, 43]),
    Act::new(Move::Work, include_bytes!("../people/s4-trojan/alchemist-mix.png"), [6, 24], [17, 47]),
    Act::new(Move::Stoop, include_bytes!("../people/s4-trojan/alchemist-take.png"), [6, 7], [24, 42]),
    Act::new(Move::Take(Good::Gems), include_bytes!("../people/s4-trojan/alchemist-take_gems.png"), [6, 7], [24, 42]),
    Act::new(Move::Take(Good::Gold), include_bytes!("../people/s4-trojan/alchemist-take_gold.png"), [6, 7], [24, 42]),
    Act::new(Move::Take(Good::Iron), include_bytes!("../people/s4-trojan/alchemist-take_iron.png"), [6, 7], [24, 42]),
    Act::new(Move::Take(Good::Metals), include_bytes!("../people/s4-trojan/alchemist-take_metals.png"), [6, 7], [24, 42]),
    Act::new(Move::Take(Good::Sulfur), include_bytes!("../people/s4-trojan/alchemist-take_sulfur.png"), [6, 7], [24, 42]),
    Act::new(Move::Carry(Good::Flasks), include_bytes!("../people/s4-trojan/alchemist-walk_flasks.png"), [6, 13], [19, 43]),
    Act::new(Move::Carry(Good::Gems), include_bytes!("../people/s4-trojan/alchemist-walk_gems.png"), [6, 13], [19, 43]),
    Act::new(Move::Carry(Good::Gold), include_bytes!("../people/s4-trojan/alchemist-walk_gold.png"), [6, 13], [19, 43]),
    Act::new(Move::Carry(Good::Iron), include_bytes!("../people/s4-trojan/alchemist-walk_iron.png"), [6, 13], [19, 43]),
    Act::new(Move::Carry(Good::Metals), include_bytes!("../people/s4-trojan/alchemist-walk_metals.png"), [6, 13], [19, 43]),
    Act::new(Move::Carry(Good::Sulfur), include_bytes!("../people/s4-trojan/alchemist-walk_sulfur.png"), [6, 13], [19, 43]),
];

#[rustfmt::skip]
static S4_TROJAN_PIKEMAN1: [Act; 3] = [
    Act::new(Move::Walk, include_bytes!("../people/s4-trojan/pikeman1-walk.png"), [6, 13], [35, 43]),
    Act::new(Move::Fight, include_bytes!("../people/s4-trojan/pikeman1-fight.png"), [6, 12], [40, 45]),
    Act::new(Move::Die, include_bytes!("../people/s4-trojan/pikeman1-die.png"), [6, 12], [55, 65]),
];

#[rustfmt::skip]
static S4_TROJAN_PIKEMAN2: [Act; 3] = [
    Act::new(Move::Walk, include_bytes!("../people/s4-trojan/pikeman2-walk.png"), [6, 13], [35, 43]),
    Act::new(Move::Fight, include_bytes!("../people/s4-trojan/pikeman2-fight.png"), [6, 12], [40, 46]),
    Act::new(Move::Die, include_bytes!("../people/s4-trojan/pikeman2-die.png"), [6, 12], [55, 65]),
];

#[rustfmt::skip]
static S4_TROJAN_PIKEMAN3: [Act; 3] = [
    Act::new(Move::Walk, include_bytes!("../people/s4-trojan/pikeman3-walk.png"), [6, 13], [35, 48]),
    Act::new(Move::Fight, include_bytes!("../people/s4-trojan/pikeman3-fight.png"), [6, 12], [40, 51]),
    Act::new(Move::Die, include_bytes!("../people/s4-trojan/pikeman3-die.png"), [6, 12], [55, 65]),
];

#[rustfmt::skip]
static S4_ROMAN_SCOUT: [Act; 1] = [
    Act::new(Move::Walk, include_bytes!("../people/s4-roman/scout-walk.png"), [6, 13], [22, 50]),
];

#[rustfmt::skip]
static S4_ROMAN_OFFICER: [Act; 2] = [
    Act::new(Move::Walk, include_bytes!("../people/s4-roman/officer-walk.png"), [6, 13], [20, 52]),
    Act::new(Move::Fight, include_bytes!("../people/s4-roman/officer-fight.png"), [6, 13], [37, 53]),
];

#[rustfmt::skip]
static S4_ROMAN_ROWER: [Act; 2] = [
    Act::new(Move::Walk, include_bytes!("../people/s4-roman/rower-walk.png"), [6, 13], [44, 44]),
    Act::new(Move::Over, include_bytes!("../people/s4-roman/rower-over.png"), [6, 13], [44, 36]),
];

#[rustfmt::skip]
static S4_ROMAN_CATAPULT: [Act; 2] = [
    Act::new(Move::Walk, include_bytes!("../people/s4-roman/catapult-walk.png"), [6, 1], [52, 48]),
    Act::new(Move::Fight, include_bytes!("../people/s4-roman/catapult-fight.png"), [6, 12], [52, 57]),
];

#[rustfmt::skip]
static S4_VIKING_SCOUT: [Act; 1] = [
    Act::new(Move::Walk, include_bytes!("../people/s4-viking/scout-walk.png"), [6, 13], [24, 54]),
];

#[rustfmt::skip]
static S4_VIKING_OFFICER: [Act; 2] = [
    Act::new(Move::Walk, include_bytes!("../people/s4-viking/officer-walk.png"), [6, 13], [23, 52]),
    Act::new(Move::Fight, include_bytes!("../people/s4-viking/officer-fight.png"), [6, 13], [41, 57]),
];

#[rustfmt::skip]
static S4_VIKING_ROWER: [Act; 2] = [
    Act::new(Move::Walk, include_bytes!("../people/s4-viking/rower-walk.png"), [6, 13], [50, 53]),
    Act::new(Move::Over, include_bytes!("../people/s4-viking/rower-over.png"), [6, 13], [45, 36]),
];

#[rustfmt::skip]
static S4_VIKING_CATAPULT: [Act; 2] = [
    Act::new(Move::Walk, include_bytes!("../people/s4-viking/catapult-walk.png"), [6, 1], [42, 65]),
    Act::new(Move::Fight, include_bytes!("../people/s4-viking/catapult-fight.png"), [6, 12], [70, 89]),
];

#[rustfmt::skip]
static S4_MAYAN_SCOUT: [Act; 1] = [
    Act::new(Move::Walk, include_bytes!("../people/s4-mayan/scout-walk.png"), [6, 13], [20, 51]),
];

#[rustfmt::skip]
static S4_MAYAN_OFFICER: [Act; 2] = [
    Act::new(Move::Walk, include_bytes!("../people/s4-mayan/officer-walk.png"), [6, 13], [20, 53]),
    Act::new(Move::Fight, include_bytes!("../people/s4-mayan/officer-fight.png"), [6, 13], [38, 54]),
];

#[rustfmt::skip]
static S4_MAYAN_ROWER: [Act; 2] = [
    Act::new(Move::Walk, include_bytes!("../people/s4-mayan/rower-walk.png"), [6, 13], [49, 45]),
    Act::new(Move::Over, include_bytes!("../people/s4-mayan/rower-over.png"), [6, 13], [28, 45]),
];

#[rustfmt::skip]
static S4_MAYAN_CATAPULT: [Act; 2] = [
    Act::new(Move::Walk, include_bytes!("../people/s4-mayan/catapult-walk.png"), [6, 1], [44, 51]),
    Act::new(Move::Fight, include_bytes!("../people/s4-mayan/catapult-fight.png"), [6, 12], [44, 65]),
];

#[rustfmt::skip]
static S4_TROJAN_SCOUT: [Act; 1] = [
    Act::new(Move::Walk, include_bytes!("../people/s4-trojan/scout-walk.png"), [6, 13], [23, 54]),
];

#[rustfmt::skip]
static S4_TROJAN_OFFICER: [Act; 2] = [
    Act::new(Move::Walk, include_bytes!("../people/s4-trojan/officer-walk.png"), [6, 13], [20, 50]),
    Act::new(Move::Fight, include_bytes!("../people/s4-trojan/officer-fight.png"), [6, 13], [37, 53]),
];

#[rustfmt::skip]
static S4_TROJAN_ROWER: [Act; 2] = [
    Act::new(Move::Walk, include_bytes!("../people/s4-trojan/rower-walk.png"), [6, 13], [47, 53]),
    Act::new(Move::Over, include_bytes!("../people/s4-trojan/rower-over.png"), [6, 13], [47, 53]),
];

#[rustfmt::skip]
static S4_TROJAN_CATAPULT: [Act; 2] = [
    Act::new(Move::Walk, include_bytes!("../people/s4-trojan/catapult-walk.png"), [6, 1], [42, 66]),
    Act::new(Move::Fight, include_bytes!("../people/s4-trojan/catapult-fight.png"), [6, 12], [48, 66]),
];

#[rustfmt::skip]
static S3_ROMAN_SCOUT: [Act; 1] = [
    Act::new(Move::Walk, include_bytes!("../people/s3-roman/scout-walk.png"), [6, 12], [15, 35]),
];

#[rustfmt::skip]
static S3_ROMAN_OFFICER: [Act; 2] = [
    Act::new(Move::Walk, include_bytes!("../people/s3-roman/officer-walk.png"), [6, 12], [15, 37]),
    Act::new(Move::Fight, include_bytes!("../people/s3-roman/officer-fight.png"), [6, 13], [27, 38]),
];

#[rustfmt::skip]
static S3_ROMAN_ROWER: [Act; 2] = [
    Act::new(Move::Walk, include_bytes!("../people/s3-roman/rower-walk.png"), [6, 13], [32, 28]),
    Act::new(Move::Over, include_bytes!("../people/s3-roman/rower-over.png"), [6, 13], [31, 26]),
];

#[rustfmt::skip]
static S3_ROMAN_CATAPULT: [Act; 2] = [
    Act::new(Move::Walk, include_bytes!("../people/s3-roman/catapult-walk.png"), [6, 1], [36, 33]),
    Act::new(Move::Fight, include_bytes!("../people/s3-roman/catapult-fight.png"), [6, 12], [36, 39]),
];

#[rustfmt::skip]
static S3_EGYPTIAN_SCOUT: [Act; 1] = [
    Act::new(Move::Walk, include_bytes!("../people/s3-egyptian/scout-walk.png"), [6, 12], [18, 39]),
];

#[rustfmt::skip]
static S3_EGYPTIAN_OFFICER: [Act; 2] = [
    Act::new(Move::Walk, include_bytes!("../people/s3-egyptian/officer-walk.png"), [6, 12], [15, 32]),
    Act::new(Move::Fight, include_bytes!("../people/s3-egyptian/officer-fight.png"), [6, 13], [27, 39]),
];

#[rustfmt::skip]
static S3_EGYPTIAN_ROWER: [Act; 2] = [
    Act::new(Move::Walk, include_bytes!("../people/s3-egyptian/rower-walk.png"), [6, 13], [34, 36]),
    Act::new(Move::Over, include_bytes!("../people/s3-egyptian/rower-over.png"), [6, 13], [32, 36]),
];

#[rustfmt::skip]
static S3_EGYPTIAN_CATAPULT: [Act; 2] = [
    Act::new(Move::Walk, include_bytes!("../people/s3-egyptian/catapult-walk.png"), [6, 1], [29, 35]),
    Act::new(Move::Fight, include_bytes!("../people/s3-egyptian/catapult-fight.png"), [6, 12], [57, 62]),
];

#[rustfmt::skip]
static S3_ASIAN_SCOUT: [Act; 1] = [
    Act::new(Move::Walk, include_bytes!("../people/s3-asian/scout-walk.png"), [6, 12], [15, 35]),
];

#[rustfmt::skip]
static S3_ASIAN_OFFICER: [Act; 2] = [
    Act::new(Move::Walk, include_bytes!("../people/s3-asian/officer-walk.png"), [6, 12], [18, 42]),
    Act::new(Move::Fight, include_bytes!("../people/s3-asian/officer-fight.png"), [6, 13], [30, 44]),
];

#[rustfmt::skip]
static S3_ASIAN_ROWER: [Act; 2] = [
    Act::new(Move::Walk, include_bytes!("../people/s3-asian/rower-walk.png"), [6, 13], [33, 37]),
    Act::new(Move::Over, include_bytes!("../people/s3-asian/rower-over.png"), [6, 13], [33, 37]),
];

#[rustfmt::skip]
static S3_ASIAN_CATAPULT: [Act; 2] = [
    Act::new(Move::Walk, include_bytes!("../people/s3-asian/catapult-walk.png"), [6, 1], [32, 43]),
    Act::new(Move::Fight, include_bytes!("../people/s3-asian/catapult-fight.png"), [6, 12], [55, 62]),
];

#[rustfmt::skip]
static S3_AMAZON_SCOUT: [Act; 1] = [
    Act::new(Move::Walk, include_bytes!("../people/s3-amazon/scout-walk.png"), [6, 12], [14, 40]),
];

#[rustfmt::skip]
static S3_AMAZON_OFFICER: [Act; 2] = [
    Act::new(Move::Walk, include_bytes!("../people/s3-amazon/officer-walk.png"), [6, 12], [16, 40]),
    Act::new(Move::Fight, include_bytes!("../people/s3-amazon/officer-fight.png"), [6, 13], [29, 46]),
];

#[rustfmt::skip]
static S3_AMAZON_ROWER: [Act; 2] = [
    Act::new(Move::Walk, include_bytes!("../people/s3-amazon/rower-walk.png"), [6, 13], [37, 31]),
    Act::new(Move::Over, include_bytes!("../people/s3-amazon/rower-over.png"), [6, 13], [20, 28]),
];

#[rustfmt::skip]
static S3_AMAZON_CATAPULT: [Act; 2] = [
    Act::new(Move::Walk, include_bytes!("../people/s3-amazon/catapult-walk.png"), [6, 1], [27, 36]),
    Act::new(Move::Fight, include_bytes!("../people/s3-amazon/catapult-fight.png"), [6, 12], [27, 47]),
];

#[rustfmt::skip]
pub static ALL: [Person; 105] = [
    Person { job: Job::TradeCart, tribe: Tribe::S3Romans, acts: &S3_ROMAN_CART },
    Person { job: Job::Hunter, tribe: Tribe::S3Romans, acts: &S3_ROMAN_HUNTER },
    Person { job: Job::Grower, tribe: Tribe::S3Romans, acts: &S3_ROMAN_GROWER },
    Person { job: Job::AmmunitionMaker, tribe: Tribe::S3Romans, acts: &S3_ROMAN_AMMOMAN },
    Person { job: Job::VehicleMaker, tribe: Tribe::S3Romans, acts: &S3_ROMAN_VEHICLEMAKER },
    Person { job: Job::TempleServant, tribe: Tribe::S3Romans, acts: &S3_ROMAN_SERVANT },
    Person { job: Job::Gardener, tribe: Tribe::S3Romans, acts: &S3_ROMAN_GARDENER },
    Person { job: Job::Saboteur, tribe: Tribe::S3Romans, acts: &S3_ROMAN_SABOTEUR },
    Person { job: Job::Leader, tribe: Tribe::S3Romans, acts: &S3_ROMAN_LEADER },
    Person { job: Job::Warship, tribe: Tribe::S3Romans, acts: &S3_ROMAN_WARSHIP },
    Person { job: Job::Special(1), tribe: Tribe::S3Romans, acts: &S3_ROMAN_SPECIAL1 },
    Person { job: Job::Special(2), tribe: Tribe::S3Romans, acts: &S3_ROMAN_SPECIAL2 },
    Person { job: Job::Special(3), tribe: Tribe::S3Romans, acts: &S3_ROMAN_SPECIAL3 },
    Person { job: Job::TradeCart, tribe: Tribe::S3Egyptians, acts: &S3_EGYPTIAN_CART },
    Person { job: Job::Charburner, tribe: Tribe::S3Egyptians, acts: &S3_EGYPTIAN_BURNER },
    Person { job: Job::Hunter, tribe: Tribe::S3Egyptians, acts: &S3_EGYPTIAN_HUNTER },
    Person { job: Job::Grower, tribe: Tribe::S3Egyptians, acts: &S3_EGYPTIAN_GROWER },
    Person { job: Job::AmmunitionMaker, tribe: Tribe::S3Egyptians, acts: &S3_EGYPTIAN_AMMOMAN },
    Person { job: Job::VehicleMaker, tribe: Tribe::S3Egyptians, acts: &S3_EGYPTIAN_VEHICLEMAKER },
    Person { job: Job::TempleServant, tribe: Tribe::S3Egyptians, acts: &S3_EGYPTIAN_SERVANT },
    Person { job: Job::Gardener, tribe: Tribe::S3Egyptians, acts: &S3_EGYPTIAN_GARDENER },
    Person { job: Job::Saboteur, tribe: Tribe::S3Egyptians, acts: &S3_EGYPTIAN_SABOTEUR },
    Person { job: Job::Leader, tribe: Tribe::S3Egyptians, acts: &S3_EGYPTIAN_LEADER },
    Person { job: Job::Warship, tribe: Tribe::S3Egyptians, acts: &S3_EGYPTIAN_WARSHIP },
    Person { job: Job::Special(1), tribe: Tribe::S3Egyptians, acts: &S3_EGYPTIAN_SPECIAL1 },
    Person { job: Job::Special(2), tribe: Tribe::S3Egyptians, acts: &S3_EGYPTIAN_SPECIAL2 },
    Person { job: Job::Special(3), tribe: Tribe::S3Egyptians, acts: &S3_EGYPTIAN_SPECIAL3 },
    Person { job: Job::TradeCart, tribe: Tribe::S3Asians, acts: &S3_ASIAN_CART },
    Person { job: Job::Charburner, tribe: Tribe::S3Asians, acts: &S3_ASIAN_BURNER },
    Person { job: Job::Hunter, tribe: Tribe::S3Asians, acts: &S3_ASIAN_HUNTER },
    Person { job: Job::VehicleMaker, tribe: Tribe::S3Asians, acts: &S3_ASIAN_VEHICLEMAKER },
    Person { job: Job::TempleServant, tribe: Tribe::S3Asians, acts: &S3_ASIAN_SERVANT },
    Person { job: Job::Gardener, tribe: Tribe::S3Asians, acts: &S3_ASIAN_GARDENER },
    Person { job: Job::Saboteur, tribe: Tribe::S3Asians, acts: &S3_ASIAN_SABOTEUR },
    Person { job: Job::Leader, tribe: Tribe::S3Asians, acts: &S3_ASIAN_LEADER },
    Person { job: Job::Warship, tribe: Tribe::S3Asians, acts: &S3_ASIAN_WARSHIP },
    Person { job: Job::Special(1), tribe: Tribe::S3Asians, acts: &S3_ASIAN_SPECIAL1 },
    Person { job: Job::Special(2), tribe: Tribe::S3Asians, acts: &S3_ASIAN_SPECIAL2 },
    Person { job: Job::Special(3), tribe: Tribe::S3Asians, acts: &S3_ASIAN_SPECIAL3 },
    Person { job: Job::TradeCart, tribe: Tribe::S3Amazons, acts: &S3_AMAZON_CART },
    Person { job: Job::Charburner, tribe: Tribe::S3Amazons, acts: &S3_AMAZON_BURNER },
    Person { job: Job::Hunter, tribe: Tribe::S3Amazons, acts: &S3_AMAZON_HUNTER },
    Person { job: Job::AmmunitionMaker, tribe: Tribe::S3Amazons, acts: &S3_AMAZON_AMMOMAN },
    Person { job: Job::VehicleMaker, tribe: Tribe::S3Amazons, acts: &S3_AMAZON_VEHICLEMAKER },
    Person { job: Job::TempleServant, tribe: Tribe::S3Amazons, acts: &S3_AMAZON_SERVANT },
    Person { job: Job::Gardener, tribe: Tribe::S3Amazons, acts: &S3_AMAZON_GARDENER },
    Person { job: Job::Saboteur, tribe: Tribe::S3Amazons, acts: &S3_AMAZON_SABOTEUR },
    Person { job: Job::Leader, tribe: Tribe::S3Amazons, acts: &S3_AMAZON_LEADER },
    Person { job: Job::Warship, tribe: Tribe::S3Amazons, acts: &S3_AMAZON_WARSHIP },
    Person { job: Job::Special(1), tribe: Tribe::S3Amazons, acts: &S3_AMAZON_SPECIAL1 },
    Person { job: Job::Special(2), tribe: Tribe::S3Amazons, acts: &S3_AMAZON_SPECIAL2 },
    Person { job: Job::Special(3), tribe: Tribe::S3Amazons, acts: &S3_AMAZON_SPECIAL3 },
    Person { job: Job::Charburner, tribe: Tribe::S4Romans, acts: &S4_ROMAN_BURNER },
    Person { job: Job::Alchemist, tribe: Tribe::S4Romans, acts: &S4_ROMAN_ALCHEMIST },
    Person { job: Job::Grower, tribe: Tribe::S4Romans, acts: &S4_ROMAN_GROWER },
    Person { job: Job::Pikeman(1), tribe: Tribe::S4Romans, acts: &S4_ROMAN_PIKEMAN1 },
    Person { job: Job::Pikeman(2), tribe: Tribe::S4Romans, acts: &S4_ROMAN_PIKEMAN2 },
    Person { job: Job::Pikeman(3), tribe: Tribe::S4Romans, acts: &S4_ROMAN_PIKEMAN3 },
    Person { job: Job::Alchemist, tribe: Tribe::S4Vikings, acts: &S4_VIKING_ALCHEMIST },
    Person { job: Job::AmmunitionMaker, tribe: Tribe::S4Vikings, acts: &S4_VIKING_AMMOMAN },
    Person { job: Job::Pikeman(1), tribe: Tribe::S4Vikings, acts: &S4_VIKING_PIKEMAN1 },
    Person { job: Job::Pikeman(2), tribe: Tribe::S4Vikings, acts: &S4_VIKING_PIKEMAN2 },
    Person { job: Job::Pikeman(3), tribe: Tribe::S4Vikings, acts: &S4_VIKING_PIKEMAN3 },
    Person { job: Job::Charburner, tribe: Tribe::S4Mayans, acts: &S4_MAYAN_BURNER },
    Person { job: Job::Alchemist, tribe: Tribe::S4Mayans, acts: &S4_MAYAN_ALCHEMIST },
    Person { job: Job::Pikeman(1), tribe: Tribe::S4Mayans, acts: &S4_MAYAN_PIKEMAN1 },
    Person { job: Job::Pikeman(2), tribe: Tribe::S4Mayans, acts: &S4_MAYAN_PIKEMAN2 },
    Person { job: Job::Pikeman(3), tribe: Tribe::S4Mayans, acts: &S4_MAYAN_PIKEMAN3 },
    Person { job: Job::Charburner, tribe: Tribe::S4Trojans, acts: &S4_TROJAN_BURNER },
    Person { job: Job::Alchemist, tribe: Tribe::S4Trojans, acts: &S4_TROJAN_ALCHEMIST },
    Person { job: Job::Pikeman(1), tribe: Tribe::S4Trojans, acts: &S4_TROJAN_PIKEMAN1 },
    Person { job: Job::Pikeman(2), tribe: Tribe::S4Trojans, acts: &S4_TROJAN_PIKEMAN2 },
    Person { job: Job::Pikeman(3), tribe: Tribe::S4Trojans, acts: &S4_TROJAN_PIKEMAN3 },
    Person { job: Job::Scout, tribe: Tribe::S4Romans, acts: &S4_ROMAN_SCOUT },
    Person { job: Job::Officer, tribe: Tribe::S4Romans, acts: &S4_ROMAN_OFFICER },
    Person { job: Job::Rower, tribe: Tribe::S4Romans, acts: &S4_ROMAN_ROWER },
    Person { job: Job::Catapult, tribe: Tribe::S4Romans, acts: &S4_ROMAN_CATAPULT },
    Person { job: Job::Scout, tribe: Tribe::S4Vikings, acts: &S4_VIKING_SCOUT },
    Person { job: Job::Officer, tribe: Tribe::S4Vikings, acts: &S4_VIKING_OFFICER },
    Person { job: Job::Rower, tribe: Tribe::S4Vikings, acts: &S4_VIKING_ROWER },
    Person { job: Job::Catapult, tribe: Tribe::S4Vikings, acts: &S4_VIKING_CATAPULT },
    Person { job: Job::Scout, tribe: Tribe::S4Mayans, acts: &S4_MAYAN_SCOUT },
    Person { job: Job::Officer, tribe: Tribe::S4Mayans, acts: &S4_MAYAN_OFFICER },
    Person { job: Job::Rower, tribe: Tribe::S4Mayans, acts: &S4_MAYAN_ROWER },
    Person { job: Job::Catapult, tribe: Tribe::S4Mayans, acts: &S4_MAYAN_CATAPULT },
    Person { job: Job::Scout, tribe: Tribe::S4Trojans, acts: &S4_TROJAN_SCOUT },
    Person { job: Job::Officer, tribe: Tribe::S4Trojans, acts: &S4_TROJAN_OFFICER },
    Person { job: Job::Rower, tribe: Tribe::S4Trojans, acts: &S4_TROJAN_ROWER },
    Person { job: Job::Catapult, tribe: Tribe::S4Trojans, acts: &S4_TROJAN_CATAPULT },
    Person { job: Job::Scout, tribe: Tribe::S3Romans, acts: &S3_ROMAN_SCOUT },
    Person { job: Job::Officer, tribe: Tribe::S3Romans, acts: &S3_ROMAN_OFFICER },
    Person { job: Job::Rower, tribe: Tribe::S3Romans, acts: &S3_ROMAN_ROWER },
    Person { job: Job::Catapult, tribe: Tribe::S3Romans, acts: &S3_ROMAN_CATAPULT },
    Person { job: Job::Scout, tribe: Tribe::S3Egyptians, acts: &S3_EGYPTIAN_SCOUT },
    Person { job: Job::Officer, tribe: Tribe::S3Egyptians, acts: &S3_EGYPTIAN_OFFICER },
    Person { job: Job::Rower, tribe: Tribe::S3Egyptians, acts: &S3_EGYPTIAN_ROWER },
    Person { job: Job::Catapult, tribe: Tribe::S3Egyptians, acts: &S3_EGYPTIAN_CATAPULT },
    Person { job: Job::Scout, tribe: Tribe::S3Asians, acts: &S3_ASIAN_SCOUT },
    Person { job: Job::Officer, tribe: Tribe::S3Asians, acts: &S3_ASIAN_OFFICER },
    Person { job: Job::Rower, tribe: Tribe::S3Asians, acts: &S3_ASIAN_ROWER },
    Person { job: Job::Catapult, tribe: Tribe::S3Asians, acts: &S3_ASIAN_CATAPULT },
    Person { job: Job::Scout, tribe: Tribe::S3Amazons, acts: &S3_AMAZON_SCOUT },
    Person { job: Job::Officer, tribe: Tribe::S3Amazons, acts: &S3_AMAZON_OFFICER },
    Person { job: Job::Rower, tribe: Tribe::S3Amazons, acts: &S3_AMAZON_ROWER },
    Person { job: Job::Catapult, tribe: Tribe::S3Amazons, acts: &S3_AMAZON_CATAPULT },
];
