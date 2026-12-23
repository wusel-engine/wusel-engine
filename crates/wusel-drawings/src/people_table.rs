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
static S4_ROMAN_BURNER: [Act; 5] = [
    Act::new(Move::Walk, include_bytes!("../people/s4-roman/burner-walk.png"), [6, 13], [19, 43]),
    Act::new(Move::Take(Good::Coal), include_bytes!("../people/s4-roman/burner-take_coal.png"), [6, 7], [20, 44]),
    Act::new(Move::Take(Good::Board), include_bytes!("../people/s4-roman/burner-take_plank.png"), [6, 9], [24, 42]),
    Act::new(Move::Carry(Good::Coal), include_bytes!("../people/s4-roman/burner-walk_coal.png"), [6, 13], [19, 44]),
    Act::new(Move::Carry(Good::Board), include_bytes!("../people/s4-roman/burner-walk_plank.png"), [6, 13], [21, 45]),
];

#[rustfmt::skip]
static S4_ROMAN_ALCHEMIST: [Act; 3] = [
    Act::new(Move::Walk, include_bytes!("../people/s4-roman/alchemist-walk.png"), [6, 13], [20, 43]),
    Act::new(Move::Work, include_bytes!("../people/s4-roman/alchemist-mix.png"), [6, 24], [17, 47]),
    Act::new(Move::Carry(Good::Gems), include_bytes!("../people/s4-roman/alchemist-walk_gems.png"), [6, 13], [19, 43]),
];

#[rustfmt::skip]
static S4_VIKING_ALCHEMIST: [Act; 3] = [
    Act::new(Move::Walk, include_bytes!("../people/s4-viking/alchemist-walk.png"), [6, 13], [20, 41]),
    Act::new(Move::Work, include_bytes!("../people/s4-viking/alchemist-mix.png"), [6, 24], [17, 45]),
    Act::new(Move::Carry(Good::Gems), include_bytes!("../people/s4-viking/alchemist-walk_gems.png"), [6, 13], [18, 41]),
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
static S4_MAYAN_ALCHEMIST: [Act; 3] = [
    Act::new(Move::Walk, include_bytes!("../people/s4-mayan/alchemist-walk.png"), [6, 13], [20, 42]),
    Act::new(Move::Work, include_bytes!("../people/s4-mayan/alchemist-mix.png"), [6, 24], [17, 46]),
    Act::new(Move::Carry(Good::Gems), include_bytes!("../people/s4-mayan/alchemist-walk_gems.png"), [6, 13], [18, 42]),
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
static S4_TROJAN_ALCHEMIST: [Act; 3] = [
    Act::new(Move::Walk, include_bytes!("../people/s4-trojan/alchemist-walk.png"), [6, 13], [20, 43]),
    Act::new(Move::Work, include_bytes!("../people/s4-trojan/alchemist-mix.png"), [6, 24], [17, 47]),
    Act::new(Move::Carry(Good::Gems), include_bytes!("../people/s4-trojan/alchemist-walk_gems.png"), [6, 13], [19, 43]),
];

#[rustfmt::skip]
pub static ALL: [Person; 18] = [
    Person { job: Job::TradeCart, tribe: Tribe::S3Romans, acts: &S3_ROMAN_CART },
    Person { job: Job::Hunter, tribe: Tribe::S3Romans, acts: &S3_ROMAN_HUNTER },
    Person { job: Job::TradeCart, tribe: Tribe::S3Egyptians, acts: &S3_EGYPTIAN_CART },
    Person { job: Job::Charburner, tribe: Tribe::S3Egyptians, acts: &S3_EGYPTIAN_BURNER },
    Person { job: Job::Hunter, tribe: Tribe::S3Egyptians, acts: &S3_EGYPTIAN_HUNTER },
    Person { job: Job::TradeCart, tribe: Tribe::S3Asians, acts: &S3_ASIAN_CART },
    Person { job: Job::Charburner, tribe: Tribe::S3Asians, acts: &S3_ASIAN_BURNER },
    Person { job: Job::Hunter, tribe: Tribe::S3Asians, acts: &S3_ASIAN_HUNTER },
    Person { job: Job::TradeCart, tribe: Tribe::S3Amazons, acts: &S3_AMAZON_CART },
    Person { job: Job::Charburner, tribe: Tribe::S3Amazons, acts: &S3_AMAZON_BURNER },
    Person { job: Job::Hunter, tribe: Tribe::S3Amazons, acts: &S3_AMAZON_HUNTER },
    Person { job: Job::Charburner, tribe: Tribe::S4Romans, acts: &S4_ROMAN_BURNER },
    Person { job: Job::Alchemist, tribe: Tribe::S4Romans, acts: &S4_ROMAN_ALCHEMIST },
    Person { job: Job::Alchemist, tribe: Tribe::S4Vikings, acts: &S4_VIKING_ALCHEMIST },
    Person { job: Job::Charburner, tribe: Tribe::S4Mayans, acts: &S4_MAYAN_BURNER },
    Person { job: Job::Alchemist, tribe: Tribe::S4Mayans, acts: &S4_MAYAN_ALCHEMIST },
    Person { job: Job::Charburner, tribe: Tribe::S4Trojans, acts: &S4_TROJAN_BURNER },
    Person { job: Job::Alchemist, tribe: Tribe::S4Trojans, acts: &S4_TROJAN_ALCHEMIST },
];
