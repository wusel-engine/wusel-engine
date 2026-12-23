// SPDX-License-Identifier: GPL-3.0-or-later

//! Written by `art/people/pack.py`.

use crate::people::{Act, Good, Job, Move, Person, Tribe};

#[rustfmt::skip]
static S4MAYANS_ALCHEMIST: [Act; 3] = [
    Act::new(Move::Work, include_bytes!("../people/s4-mayan/alchemist-mix.png"), [6, 24], [18, 49]),
    Act::new(Move::Walk, include_bytes!("../people/s4-mayan/alchemist-walk.png"), [6, 13], [20, 48]),
    Act::new(Move::Carry(Good::Gems), include_bytes!("../people/s4-mayan/alchemist-walk_gems.png"), [6, 13], [19, 48]),
];

#[rustfmt::skip]
static S4MAYANS_CHARBURNER: [Act; 5] = [
    Act::new(Move::Take(Good::Coal), include_bytes!("../people/s4-mayan/burner-take_coal.png"), [6, 7], [20, 44]),
    Act::new(Move::Take(Good::Board), include_bytes!("../people/s4-mayan/burner-take_plank.png"), [6, 9], [24, 42]),
    Act::new(Move::Walk, include_bytes!("../people/s4-mayan/burner-walk.png"), [6, 13], [20, 42]),
    Act::new(Move::Carry(Good::Coal), include_bytes!("../people/s4-mayan/burner-walk_coal.png"), [6, 13], [19, 43]),
    Act::new(Move::Carry(Good::Board), include_bytes!("../people/s4-mayan/burner-walk_plank.png"), [6, 13], [21, 43]),
];

#[rustfmt::skip]
static S4ROMANS_ALCHEMIST: [Act; 3] = [
    Act::new(Move::Work, include_bytes!("../people/s4-roman/alchemist-mix.png"), [6, 24], [18, 47]),
    Act::new(Move::Walk, include_bytes!("../people/s4-roman/alchemist-walk.png"), [6, 13], [20, 43]),
    Act::new(Move::Carry(Good::Gems), include_bytes!("../people/s4-roman/alchemist-walk_gems.png"), [6, 13], [20, 43]),
];

#[rustfmt::skip]
static S4ROMANS_CHARBURNER: [Act; 5] = [
    Act::new(Move::Take(Good::Coal), include_bytes!("../people/s4-roman/burner-take_coal.png"), [6, 7], [20, 46]),
    Act::new(Move::Take(Good::Board), include_bytes!("../people/s4-roman/burner-take_plank.png"), [6, 9], [24, 42]),
    Act::new(Move::Walk, include_bytes!("../people/s4-roman/burner-walk.png"), [6, 13], [20, 43]),
    Act::new(Move::Carry(Good::Coal), include_bytes!("../people/s4-roman/burner-walk_coal.png"), [6, 13], [20, 44]),
    Act::new(Move::Carry(Good::Board), include_bytes!("../people/s4-roman/burner-walk_plank.png"), [6, 13], [21, 45]),
];

#[rustfmt::skip]
static S4TROJANS_CHARBURNER: [Act; 5] = [
    Act::new(Move::Take(Good::Coal), include_bytes!("../people/s4-trojan/burner-take_coal.png"), [6, 7], [20, 46]),
    Act::new(Move::Take(Good::Board), include_bytes!("../people/s4-trojan/burner-take_plank.png"), [6, 9], [24, 43]),
    Act::new(Move::Walk, include_bytes!("../people/s4-trojan/burner-walk.png"), [6, 13], [20, 44]),
    Act::new(Move::Carry(Good::Coal), include_bytes!("../people/s4-trojan/burner-walk_coal.png"), [6, 13], [20, 45]),
    Act::new(Move::Carry(Good::Board), include_bytes!("../people/s4-trojan/burner-walk_plank.png"), [6, 13], [21, 45]),
];

#[rustfmt::skip]
static S4VIKINGS_ALCHEMIST: [Act; 3] = [
    Act::new(Move::Work, include_bytes!("../people/s4-viking/alchemist-mix.png"), [6, 24], [18, 47]),
    Act::new(Move::Walk, include_bytes!("../people/s4-viking/alchemist-walk.png"), [6, 13], [20, 44]),
    Act::new(Move::Carry(Good::Gems), include_bytes!("../people/s4-viking/alchemist-walk_gems.png"), [6, 13], [20, 44]),
];

#[rustfmt::skip]
pub static ALL: [Person; 6] = [
    Person { job: Job::Alchemist, tribe: Tribe::S4Mayans, acts: &S4MAYANS_ALCHEMIST },
    Person { job: Job::Charburner, tribe: Tribe::S4Mayans, acts: &S4MAYANS_CHARBURNER },
    Person { job: Job::Alchemist, tribe: Tribe::S4Romans, acts: &S4ROMANS_ALCHEMIST },
    Person { job: Job::Charburner, tribe: Tribe::S4Romans, acts: &S4ROMANS_CHARBURNER },
    Person { job: Job::Charburner, tribe: Tribe::S4Trojans, acts: &S4TROJANS_CHARBURNER },
    Person { job: Job::Alchemist, tribe: Tribe::S4Vikings, acts: &S4VIKINGS_ALCHEMIST },
];
