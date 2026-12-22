// Copyright (C) 2002 - 2026 by the Widelands Development Team
//
// Ported from Widelands (https://github.com/widelands/widelands), commit 9746dcea8b5c
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! The programs of workers, production sites, immovables and critters: every
//! command as a value with its parameters. A line is `command=arguments`,
//! the arguments are separated by spaces.
//!
//! Chances and other percentages are in hundredths of a percent, 0 to
//! [`FULL`]. Times are milliseconds of game time.

use std::fmt;

use serde::{Deserialize, Serialize};

use crate::model::{
    AttributeId, CritterId, ImmovableId, Item, ResourceId, ShipId, Sound, WareId, WorkerId,
};
use crate::names::Names;
use crate::tree::{Res, Within};

/// 100 %.
pub const FULL: u16 = 10_000;

/// Index into the object's `animations`.
pub type AnimationId = u16;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Program<A> {
    pub name: String,
    pub actions: Vec<A>,
}

/// Neighbours of a field, also the order of the pictures of an animation
/// with directions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Direction {
    NorthEast,
    East,
    SouthEast,
    SouthWest,
    West,
    NorthWest,
}

impl Direction {
    pub const ALL: [Direction; 6] = [
        Direction::NorthEast,
        Direction::East,
        Direction::SouthEast,
        Direction::SouthWest,
        Direction::West,
        Direction::NorthWest,
    ];

    /// The short name in files: `ne`, `e`, `se`, `sw`, `w`, `nw`.
    pub fn suffix(self) -> &'static str {
        ["ne", "e", "se", "sw", "w", "nw"][self as usize]
    }
}

/// Something that walks, swims or sails on the map.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Bob {
    Critter(CritterId),
    Worker(WorkerId),
    Ship(ShipId),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum FindKind {
    Immovable,
    Bob,
    /// Reserved by the engine for scripts.
    Special,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum FindBy {
    Anything,
    Attribute(AttributeId),
    Name(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SpaceSize {
    Any,
    /// Any building fits.
    Build,
    Small,
    Medium,
    Big,
    Mine,
    Port,
    Swim,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum WalkTo {
    Object,
    Coords,
    ObjectOrCoords,
    Direction(Direction),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum WorkerAction {
    Mine {
        resource: ResourceId,
        radius: u32,
    },
    Breed {
        resource: ResourceId,
        radius: u32,
    },
    CreateWare(WareId),
    FindObject {
        /// Without a radius: the worker's own field.
        radius: Option<u32>,
        kind: FindKind,
        by: FindBy,
        /// Tell the player when nothing is found.
        notify: bool,
    },
    FindSpace {
        radius: u32,
        size: SpaceSize,
        /// The place must have (or for `breed` lack) this resource.
        resource: Option<ResourceId>,
        breed: bool,
        /// No immovable on the neighbouring fields either.
        space: bool,
        /// Only places that can be terraformed in one of these ways.
        terraform: Vec<String>,
        /// Only where a ferry can go.
        ferry: bool,
        /// Not next to something with this attribute.
        avoid: Option<AttributeId>,
        /// How many places are compared for a sapling; 1 takes the first.
        sapling_searches: u32,
        notify: bool,
    },
    Walk(WalkTo),
    Animate {
        animation: AnimationId,
        duration: u32,
    },
    /// Go home, with the ware if there is one.
    Return,
    /// Starts a program of the object that was found.
    CallObject(String),
    Plant {
        attributes: Vec<AttributeId>,
        unless_object: bool,
    },
    /// One of them, by chance.
    CreateBob(Vec<Bob>),
    RemoveObject,
    /// Runs another program of the worker again and again on the way.
    RepeatSearch {
        program: String,
        repetitions: u32,
        radius: u32,
    },
    FindResources,
    Scout {
        radius: u32,
        duration: u32,
    },
    PlaySound(Sound),
    Construct,
    Terraform(String),
    /// A function of the map's scripts.
    Script(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Outcome {
    Failed,
    Completed,
    Skipped,
}

/// What a calling program does after the called one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum After {
    Continue,
    Fail,
    Complete,
    Skip,
    Repeat,
}

/// Any mixture of these items, together `amount`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Group {
    pub items: Vec<Item>,
    pub amount: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Condition {
    Not(Box<Condition>),
    EconomyNeeds(Item),
    SiteHas(Group),
    WorkersNeedExperience,
    FleetNeedsShip,
    FleetNeedsFerry,
}

/// When a `return` happens.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum When {
    Always,
    /// If all are true.
    When(Vec<Condition>),
    /// If none is true.
    Unless(Vec<Condition>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Skill {
    Health,
    Attack,
    Defense,
    Evade,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum SiteAction {
    Return {
        outcome: Outcome,
        when: When,
    },
    Call {
        program: String,
        on_failure: After,
        on_completion: After,
        on_skip: After,
    },
    /// A program of the main worker, the first of the `working_positions`.
    CallWorker {
        program: String,
        on_failure: Outcome,
    },
    Sleep(u32),
    Animate {
        animation: AnimationId,
        duration: u32,
    },
    Consume(Vec<Group>),
    Produce(Vec<(WareId, u32)>),
    Recruit(Vec<(WorkerId, u32)>),
    Mine {
        resource: ResourceId,
        radius: u32,
        /// The part of the resource that can be dug out normally …
        yields: u16,
        /// … and the chance to find something afterwards.
        when_empty: u16,
        /// Chance to gain experience although nothing was found.
        experience_on_fail: u16,
        notify: bool,
    },
    CheckSoldier {
        skill: Skill,
        level: u32,
    },
    Train {
        skill: Skill,
        level: u32,
    },
    PlaySound(Sound),
    /// Ships and ferries: the worker's program builds the object.
    Construct {
        object: ImmovableId,
        program: String,
        radius: u32,
    },
    Script(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ImmovableAction {
    /// For `duration` with a random deviation: see [`immovable_animation_time`].
    /// 0: until something else happens.
    Animate {
        animation: AnimationId,
        duration: u32,
    },
    Transform {
        into: Become,
        /// [`FULL`] without `chance`; the original also takes 0 as always.
        chance: u16,
    },
    /// Becomes the next stage if the terrain allows it, else goes on.
    Grow(ImmovableId),
    Remove {
        chance: u16,
    },
    /// Puts a new object nearby.
    Seed {
        object: ImmovableId,
        /// Chance to go one more field away.
        proximity: u16,
    },
    PlaySound(Sound),
    /// Wait for the wares of the `buildcost`, one after the other.
    Construct {
        animation: AnimationId,
        /// Per ware.
        duration: u32,
        decay_after: u32,
    },
    Script(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Become {
    Immovable(ImmovableId),
    Bob(Bob),
}

/// The time that an `animate` of an immovable takes, from two random numbers.
pub fn immovable_animation_time(duration: u32, a: u32, b: u32) -> u32 {
    match duration {
        0 => 0,
        _ => 1u32
            .saturating_add(a % duration)
            .saturating_add(b % duration),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CritterAction {
    Remove,
}

/// Command and arguments of a line.
fn split(line: &str) -> (&str, Vec<&str>) {
    let (command, arguments) = line.split_once('=').unwrap_or((line, ""));
    let parts = arguments.split([' ', '\t', '\n']);
    (command, parts.filter(|p| !p.is_empty()).collect())
}

/// `key:value`; without a colon the value is empty.
fn pair(argument: &str) -> (&str, &str) {
    argument.split_once(':').unwrap_or((argument, ""))
}

fn unknown<T>(argument: &str) -> Res<T> {
    Err(format!("unknown parameter '{argument}'"))
}

/// A number as C's `strtol` reads it: `0x…` and a leading 0 are special.
fn number(text: &str, min: u32) -> Res<u32> {
    let digits = text.trim_start();
    let digits = digits.strip_prefix('+').unwrap_or(digits);
    let hex = digits.strip_prefix("0x").or(digits.strip_prefix("0X"));
    let n = if digits.starts_with(['-', '+']) {
        None
    } else if let Some(hex) = hex {
        u32::from_str_radix(hex, 16).ok()
    } else if digits.len() > 1 && digits.starts_with('0') {
        u32::from_str_radix(digits, 8).ok()
    } else {
        digits.parse().ok()
    };
    match n {
        Some(n) if n >= min => Ok(n),
        _ => Err(format!("expected a number from {min} on, found '{text}'")),
    }
}

fn positive(text: &str) -> Res<u32> {
    number(text, 1)
}

/// `2m`, `1m30s`, `30s400ms`, `500ms` … in milliseconds.
pub fn duration(text: &str) -> Res<u32> {
    let bad = || format!("'{text}' is not a duration like 1m30s500ms");
    let mut rest = text;
    let mut total = 0u32;
    // The units must come in this order, each at most once.
    let mut left = &[("m", 60_000), ("s", 1000), ("ms", 1)][..];
    while !rest.is_empty() {
        let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
        let n: u32 = rest[..digits].parse().map_err(|_| bad())?;
        rest = &rest[digits..];
        let end = rest.bytes().take_while(u8::is_ascii_alphabetic).count();
        let at = left.iter().position(|u| u.0 == &rest[..end]);
        let at = at.filter(|_| n > 0).ok_or_else(bad)?;
        let ms = n.checked_mul(left[at].1);
        total = ms.and_then(|ms| total.checked_add(ms)).ok_or_else(bad)?;
        left = &left[at + 1..];
        rest = &rest[end..];
    }
    match total {
        0 => Err(bad()),
        _ => Ok(total),
    }
}

/// `12.34%` in hundredths of a percent.
pub fn percent(text: &str) -> Res<u16> {
    let bad = || format!("'{text}' is not a percentage from 0% to 100%");
    let number = text.strip_suffix('%').ok_or_else(bad)?;
    let (whole, part) = match number.split_once('.') {
        Some((_, "")) => return Err(bad()),
        Some((whole, part)) => (whole, part),
        None => (number, ""),
    };
    let digits = |s: &str| s.bytes().all(|c| c.is_ascii_digit());
    if whole.is_empty() || !digits(whole) || !digits(part) || part.len() > 2 {
        return Err(bad());
    }
    let whole: u32 = whole.parse().map_err(|_| bad())?;
    let part: u32 = format!("{part:0<2}").parse().map_err(|_| bad())?;
    let total = whole.checked_mul(100).and_then(|w| w.checked_add(part));
    match total {
        Some(n) if n <= u32::from(FULL) => Ok(n as u16),
        _ => Err(bad()),
    }
}

/// What the parsers need from the object that owns the program.
pub struct Owner<'a> {
    pub names: &'a Names,
    pub name: &'a str,
    /// Names of its animations.
    pub animations: &'a [String],
    /// Of a production site.
    pub inputs: &'a [(Item, u32)],
    pub training: bool,
    pub grows: bool,
}

impl Owner<'_> {
    fn animation(&self, name: &str) -> Res<AnimationId> {
        let at = self.animations.iter().position(|a| a == name);
        let at = at.ok_or_else(|| format!("unknown animation '{name}'"))?;
        Ok(at as AnimationId)
    }

    fn ware(&self, name: &str) -> Res<WareId> {
        self.names
            .ware(name)
            .ok_or_else(|| format!("unknown ware '{name}'"))
    }

    fn worker(&self, name: &str) -> Res<WorkerId> {
        let id = self.names.worker(name);
        id.ok_or_else(|| format!("unknown worker '{name}'"))
    }

    fn resource(&self, name: &str) -> Res<ResourceId> {
        let id = self.names.resource(name);
        id.ok_or_else(|| format!("unknown resource '{name}'"))
    }

    fn immovable(&self, name: &str) -> Res<ImmovableId> {
        let id = self.names.immovable(name);
        id.ok_or_else(|| format!("unknown immovable '{name}'"))
    }

    fn attribute(&self, name: &str) -> Res<AttributeId> {
        let id = self.names.attribute(name);
        id.ok_or_else(|| format!("unknown attribute '{name}'"))
    }

    fn bob(&self, name: &str) -> Res<Bob> {
        let names = self.names;
        let bob = names.critter(name).map(Bob::Critter);
        let bob = bob.or_else(|| names.worker(name).map(Bob::Worker));
        let bob = bob.or_else(|| names.ship(name).map(Bob::Ship));
        bob.ok_or_else(|| format!("unknown bob '{name}'"))
    }

    fn animate(&self, args: &[&str], idle: bool) -> Res<(AnimationId, u32)> {
        let (name, time) = match args {
            [name] => (name, 0),
            [name, time] => match pair(time) {
                ("duration", time) => (name, duration(time)?),
                _ => return unknown(time),
            },
            _ => return Err("usage: animate=<animation> [duration:<time>]".into()),
        };
        if *name == "idle" && !idle {
            return Err("'idle' is the default and cannot be started".into());
        }
        Ok((self.animation(name)?, time))
    }

    /// `a,b:2`
    fn group(&self, argument: &str) -> Res<Group> {
        let (names, amount) = match argument.split_once(':') {
            Some((names, amount)) => (names, positive(amount)?),
            None => (argument, 1),
        };
        let mut items = Vec::new();
        let mut room = 0;
        for name in names.split(',').filter(|n| !n.is_empty()) {
            let item = self.names.item(name);
            let item = item.ok_or_else(|| format!("unknown ware or worker '{name}'"))?;
            let input = self.inputs.iter().find(|i| i.0 == item);
            let input = input.ok_or_else(|| format!("'{name}' is not one of the inputs"))?;
            room += input.1;
            items.push(item);
        }
        if items.is_empty() {
            return Err("a ware or worker is missing".into());
        }
        if amount > room {
            return Err(format!(
                "'{argument}' needs more than there is room for ({room})"
            ));
        }
        Ok(Group { items, amount })
    }
}

fn sound(args: &[&str]) -> Res<Sound> {
    let (path, priority) = match args {
        [path, priority] | [path, priority, "allow_multiple"] => (path, priority),
        _ => return Err("usage: playsound=<file> priority:<percent> [allow_multiple]".into()),
    };
    let ("priority", percentage) = pair(priority) else {
        return unknown(priority);
    };
    Ok(Sound {
        path: path.to_string(),
        priority: percent(percentage)?,
        allow_multiple: args.len() == 3,
    })
}

fn script(args: &[&str]) -> Res<String> {
    let valid = |c: u8| c.is_ascii_alphanumeric() || c == b'_';
    match args {
        [name] if name.bytes().all(valid) => Ok(name.to_string()),
        _ => Err("usage: script=<name of a function>".into()),
    }
}

/// One argument without a key.
fn single<'a>(args: &[&'a str], what: &str) -> Res<&'a str> {
    match args {
        [one] => Ok(one),
        _ => Err(format!("exactly one argument expected: <{what}>")),
    }
}

fn nothing(args: &[&str]) -> Res<()> {
    match args {
        [] => Ok(()),
        [first, ..] => unknown(first),
    }
}

/// Parses all lines with one of the functions below.
pub fn parse<A>(
    owner: &Owner,
    name: &str,
    lines: &[String],
    action: fn(&Owner, &str, &[&str]) -> Res<A>,
) -> Res<Program<A>> {
    if lines.is_empty() {
        return Err(format!("program '{name}' is empty"));
    }
    let mut actions = Vec::new();
    for line in lines {
        let (command, args) = split(line);
        let parsed = action(owner, command, &args);
        actions.push(parsed.within(&format!("program '{name}', '{line}'"))?);
    }
    Ok(Program {
        name: name.to_string(),
        actions,
    })
}

pub fn worker_action(owner: &Owner, command: &str, args: &[&str]) -> Res<WorkerAction> {
    Ok(match command {
        "mine" | "breed" => {
            let [name, radius] = args else {
                return Err("usage: <resource> radius:<number>".into());
            };
            let ("radius", radius) = pair(radius) else {
                return unknown(radius);
            };
            let resource = owner.resource(name)?;
            let radius = positive(radius)?;
            match command {
                "mine" => WorkerAction::Mine { resource, radius },
                _ => WorkerAction::Breed { resource, radius },
            }
        }
        "createware" => WorkerAction::CreateWare(owner.ware(single(args, "ware")?)?),
        "findobject" => find_object(owner, args)?,
        "findspace" => find_space(owner, args)?,
        "walk" => {
            let to = single(args, "object, coords or a direction")?;
            let direction = Direction::ALL.iter().find(|d| d.suffix() == to);
            WorkerAction::Walk(match (to, direction) {
                ("object", _) => WalkTo::Object,
                ("coords", _) => WalkTo::Coords,
                ("object-or-coords", _) => WalkTo::ObjectOrCoords,
                (_, Some(direction)) => WalkTo::Direction(*direction),
                _ => return unknown(to),
            })
        }
        "animate" => {
            let (animation, duration) = owner.animate(args, true)?;
            WorkerAction::Animate {
                animation,
                duration,
            }
        }
        "return" => {
            nothing(args)?;
            WorkerAction::Return
        }
        "callobject" => WorkerAction::CallObject(single(args, "program")?.into()),
        "plant" => {
            let (args, unless_object) = match args {
                [rest @ .., "unless", "object"] => (rest, true),
                _ => (args, false),
            };
            let mut attributes = Vec::new();
            for arg in args {
                let ("attrib", name) = pair(arg) else {
                    return unknown(arg);
                };
                attributes.push(owner.attribute(name)?);
            }
            if attributes.is_empty() {
                return Err("an attribute is missing".into());
            }
            WorkerAction::Plant {
                attributes,
                unless_object,
            }
        }
        "createbob" => {
            if args.is_empty() {
                return Err("a name is missing".into());
            }
            let bobs: Res<Vec<Bob>> = args.iter().map(|name| owner.bob(name)).collect();
            WorkerAction::CreateBob(bobs?)
        }
        // The original does not look at arguments here.
        "removeobject" => {
            nothing(args)?;
            WorkerAction::RemoveObject
        }
        "repeatsearch" => {
            let (mut program, mut repetitions, mut radius) = (None, None, None);
            for arg in args {
                match pair(arg) {
                    ("repetitions", n) => repetitions = Some(positive(n)?),
                    ("radius", n) => radius = Some(positive(n)?),
                    (name, "") => program = Some(name.to_string()),
                    _ => return unknown(arg),
                }
            }
            match (program, repetitions, radius) {
                (Some(program), Some(repetitions), Some(radius)) => WorkerAction::RepeatSearch {
                    program,
                    repetitions,
                    radius,
                },
                _ => return Err("usage: <program> repetitions:<number> radius:<number>".into()),
            }
        }
        "findresources" => {
            nothing(args)?;
            WorkerAction::FindResources
        }
        "scout" => {
            let (mut radius, mut time) = (None, None);
            for arg in args {
                match pair(arg) {
                    ("radius", n) => radius = Some(positive(n)?),
                    ("duration", t) => time = Some(duration(t)?),
                    _ => return unknown(arg),
                }
            }
            match (radius, time) {
                (Some(radius), Some(duration)) => WorkerAction::Scout { radius, duration },
                _ => return Err("usage: radius:<number> duration:<time>".into()),
            }
        }
        "playsound" => WorkerAction::PlaySound(sound(args)?),
        "construct" => {
            nothing(args)?;
            WorkerAction::Construct
        }
        "terraform" => WorkerAction::Terraform(single(args, "category")?.into()),
        "script" => WorkerAction::Script(script(args)?),
        _ => return Err(format!("unknown command '{command}'")),
    })
}

fn find_object(owner: &Owner, args: &[&str]) -> Res<WorkerAction> {
    let mut radius = None;
    let mut kind = FindKind::Immovable;
    let mut by = FindBy::Anything;
    let mut notify = true;
    for arg in args {
        let previous = by.clone();
        match pair(arg) {
            ("no_notify", "") => notify = false,
            ("radius", n) => radius = Some(positive(n)?),
            ("type", "immovable") => kind = FindKind::Immovable,
            ("type", "bob") => kind = FindKind::Bob,
            ("type", "special") => kind = FindKind::Special,
            ("attrib", name) => by = FindBy::Attribute(owner.attribute(name)?),
            ("name", name) => by = FindBy::Name(name.into()),
            _ => return unknown(arg),
        }
        if by != previous && previous != FindBy::Anything {
            return Err("only one 'attrib' or 'name' is possible".into());
        }
    }
    let known = match (&by, &kind) {
        (FindBy::Name(name), FindKind::Immovable) => {
            owner.immovable(name).is_ok() || owner.names.building(name).is_some()
        }
        (FindBy::Name(name), FindKind::Bob) => owner.bob(name).is_ok(),
        _ => true,
    };
    match known {
        true => Ok(WorkerAction::FindObject {
            radius,
            kind,
            by,
            notify,
        }),
        false => Err("nothing has this name".into()),
    }
}

fn find_space(owner: &Owner, args: &[&str]) -> Res<WorkerAction> {
    let (mut radius, mut size, mut resource, mut avoid) = (None, None, None, None);
    let (mut breed, mut space, mut ferry, mut notify) = (false, false, false, true);
    let mut terraform = Vec::new();
    let mut sapling_searches = 1;
    for arg in args {
        match pair(arg) {
            ("radius", n) => radius = Some(positive(n)?),
            ("size", name) => {
                size = Some(match name {
                    "any" => SpaceSize::Any,
                    "build" => SpaceSize::Build,
                    "small" => SpaceSize::Small,
                    "medium" => SpaceSize::Medium,
                    "big" => SpaceSize::Big,
                    "mine" => SpaceSize::Mine,
                    "port" => SpaceSize::Port,
                    "swim" => SpaceSize::Swim,
                    _ => return unknown(arg),
                });
            }
            ("breed", "") => breed = true,
            ("terraform", category) => terraform.push(category.to_string()),
            ("resource", name) => resource = Some(owner.resource(name)?),
            ("space", "") => space = true,
            ("no_notify", "") => notify = false,
            ("ferry", "") => ferry = true,
            ("avoid", name) => avoid = Some(owner.attribute(name)?),
            ("saplingsearches", n) => sapling_searches = number(n, 2)?,
            _ => return unknown(arg),
        }
    }
    Ok(WorkerAction::FindSpace {
        radius: radius.ok_or("a radius is needed")?,
        size: size.ok_or("a size is needed")?,
        resource,
        breed,
        space,
        terraform,
        ferry,
        avoid,
        sapling_searches,
        notify,
    })
}

pub fn site_action(owner: &Owner, command: &str, args: &[&str]) -> Res<SiteAction> {
    Ok(match command {
        "return" => {
            let (outcome, rest) = args.split_first().ok_or("a result is missing")?;
            let outcome = match *outcome {
                "failed" => Outcome::Failed,
                "completed" => Outcome::Completed,
                "skipped" => Outcome::Skipped,
                _ => return unknown(outcome),
            };
            let when = match rest {
                [] => When::Always,
                ["when", rest @ ..] => When::When(conditions(owner, rest, "and")?),
                ["unless", rest @ ..] => When::Unless(conditions(owner, rest, "or")?),
                [other, ..] => return unknown(other),
            };
            SiteAction::Return { outcome, when }
        }
        "call" => {
            let (mut failure, mut completion, mut skip) =
                (After::Continue, After::Continue, After::Continue);
            let program = match args {
                [program] => program,
                [program, "on", event, handling] => {
                    let after = match *handling {
                        "fail" => After::Fail,
                        "complete" => After::Complete,
                        "skip" => After::Skip,
                        "repeat" => After::Repeat,
                        _ => return unknown(handling),
                    };
                    match *event {
                        "failure" => failure = after,
                        "completion" => completion = after,
                        "skip" => skip = after,
                        _ => return unknown(event),
                    }
                    program
                }
                _ => {
                    return Err("usage: <program> [on failure|completion|skip \
                                fail|complete|skip|repeat]"
                        .into());
                }
            };
            SiteAction::Call {
                program: program.to_string(),
                on_failure: failure,
                on_completion: completion,
                on_skip: skip,
            }
        }
        "callworker" => {
            let (program, on_failure) = match args {
                [program] => (program, Outcome::Failed),
                [program, "on", "failure", "fail"] => (program, Outcome::Failed),
                [program, "on", "failure", "complete"] => (program, Outcome::Completed),
                [program, "on", "failure", "skip"] => (program, Outcome::Skipped),
                _ => return Err("usage: <program> [on failure fail|complete|skip]".into()),
            };
            SiteAction::CallWorker {
                program: program.to_string(),
                on_failure,
            }
        }
        "sleep" => match pair(single(args, "duration:time")?) {
            ("duration", time) => SiteAction::Sleep(duration(time)?),
            _ => return unknown(args[0]),
        },
        "animate" => {
            let (animation, duration) = owner.animate(args, false)?;
            SiteAction::Animate {
                animation,
                duration,
            }
        }
        "consume" => {
            if args.is_empty() {
                return Err("a ware is missing".into());
            }
            let groups: Res<Vec<Group>> = args.iter().map(|arg| owner.group(arg)).collect();
            SiteAction::Consume(groups?)
        }
        "produce" => SiteAction::Produce(bill(args, |name| owner.ware(name))?),
        "recruit" => SiteAction::Recruit(bill(args, |name| owner.worker(name))?),
        "mine" => {
            let (mut resource, mut radius, mut yields, mut when_empty) = (None, None, None, None);
            let (mut experience_on_fail, mut notify) = (0, true);
            for arg in args {
                match pair(arg) {
                    ("no_notify", "") => notify = false,
                    ("radius", n) => radius = Some(positive(n)?),
                    ("yield", n) => yields = Some(percent(n)?),
                    ("when_empty", n) => when_empty = Some(percent(n)?),
                    ("experience_on_fail", n) => experience_on_fail = percent(n)?,
                    (name, "") => resource = Some(owner.resource(name)?),
                    _ => return unknown(arg),
                }
            }
            SiteAction::Mine {
                resource: resource.ok_or("a resource is needed")?,
                radius: radius.ok_or("a radius is needed")?,
                yields: yields.ok_or("'yield' is needed")?,
                when_empty: when_empty.ok_or("'when_empty' is needed")?,
                experience_on_fail,
                notify,
            }
        }
        "checksoldier" | "train" => {
            if !owner.training {
                return Err("only training sites can do this".into());
            }
            let (mut skill, mut level) = (None, None);
            for arg in args {
                match pair(arg) {
                    ("soldier", "health") => skill = Some(Skill::Health),
                    ("soldier", "attack") => skill = Some(Skill::Attack),
                    ("soldier", "defense") => skill = Some(Skill::Defense),
                    ("soldier", "evade") => skill = Some(Skill::Evade),
                    ("level", n) => level = Some(number(n, 0)?),
                    _ => return unknown(arg),
                }
            }
            let (Some(skill), Some(level)) = (skill, level) else {
                return Err("usage: soldier:attack|defense|evade|health level:<number>".into());
            };
            match command {
                "train" => SiteAction::Train { skill, level },
                _ => SiteAction::CheckSoldier { skill, level },
            }
        }
        "playsound" => SiteAction::PlaySound(sound(args)?),
        "construct" => {
            let (mut object, mut program, mut radius) = (None, None, None);
            for arg in args {
                match pair(arg) {
                    ("worker", name) => program = Some(name.to_string()),
                    ("radius", n) => radius = Some(positive(n)?),
                    (name, "") => object = Some(owner.immovable(name)?),
                    _ => return unknown(arg),
                }
            }
            match (object, program, radius) {
                (Some(object), Some(program), Some(radius)) => SiteAction::Construct {
                    object,
                    program,
                    radius,
                },
                _ => return Err("usage: <immovable> worker:<program> radius:<number>".into()),
            }
        }
        "script" => SiteAction::Script(script(args)?),
        _ => return Err(format!("unknown command '{command}'")),
    })
}

/// `name[:amount]`, several of them.
fn bill<T>(args: &[&str], find: impl Fn(&str) -> Res<T>) -> Res<Vec<(T, u32)>> {
    if args.is_empty() {
        return Err("a name is missing".into());
    }
    let entry = |arg: &&str| match arg.split_once(':') {
        Some((name, amount)) => Ok((find(name)?, positive(amount)?)),
        None => Ok((find(arg)?, 1)),
    };
    args.iter().map(entry).collect()
}

fn conditions(owner: &Owner, args: &[&str], separator: &str) -> Res<Vec<Condition>> {
    let parts = args.split(|a| *a == separator);
    parts.map(|part| condition(owner, part)).collect()
}

fn condition(owner: &Owner, words: &[&str]) -> Res<Condition> {
    Ok(match words {
        // A few are enough, and thousands would use up the stack.
        ["not", "not", "not", "not", ..] => return Err("too many 'not'".into()),
        ["not", rest @ ..] => Condition::Not(Box::new(condition(owner, rest)?)),
        ["economy", "needs", name] => {
            let item = owner.names.item(name);
            Condition::EconomyNeeds(item.ok_or_else(|| format!("unknown ware '{name}'"))?)
        }
        ["site", "has", group] => Condition::SiteHas(owner.group(group)?),
        ["workers", "need", "experience"] => Condition::WorkersNeedExperience,
        ["fleet", "needs", "ship"] => Condition::FleetNeedsShip,
        ["fleet", "needs", "ferry"] => Condition::FleetNeedsFerry,
        [] => return Err("a condition is missing".into()),
        _ => return Err(format!("unknown condition '{}'", words.join(" "))),
    })
}

pub fn immovable_action(owner: &Owner, command: &str, args: &[&str]) -> Res<ImmovableAction> {
    let other = |name: &str| match name == owner.name {
        true => Err("it cannot become itself".to_string()),
        false => owner.immovable(name),
    };
    let chance = |arg: &str| match pair(arg) {
        ("chance", n) => percent(n),
        _ => unknown(arg),
    };
    Ok(match command {
        "animate" => {
            let (animation, duration) = owner.animate(args, true)?;
            ImmovableAction::Animate {
                animation,
                duration,
            }
        }
        "transform" => {
            let (name, chance) = match args {
                [name] => (*name, FULL),
                [name, arg] => (*name, chance(arg)?),
                _ => return Err("usage: [bob:]<name> [chance:<percent>]".into()),
            };
            let into = match name.strip_prefix("bob:") {
                Some(name) => Become::Bob(owner.bob(name)?),
                None => Become::Immovable(other(name)?),
            };
            ImmovableAction::Transform { into, chance }
        }
        "grow" | "seed" if !owner.grows => {
            return Err("this needs a 'terrain_affinity'".into());
        }
        "grow" => ImmovableAction::Grow(owner.immovable(single(args, "immovable")?)?),
        "remove" => ImmovableAction::Remove {
            chance: match args {
                [] => FULL,
                [arg] => chance(arg)?,
                _ => return Err("usage: remove=[chance:<percent>]".into()),
            },
        },
        "seed" => {
            let (mut object, mut proximity) = (None, None);
            for arg in args {
                match pair(arg) {
                    ("proximity", n) => proximity = Some(percent(n)?),
                    (name, "") => object = Some(owner.immovable(name)?),
                    _ => return unknown(arg),
                }
            }
            match (object, proximity) {
                (Some(object), Some(proximity)) => ImmovableAction::Seed { object, proximity },
                _ => return Err("usage: <immovable> proximity:<percent>".into()),
            }
        }
        "playsound" => ImmovableAction::PlaySound(sound(args)?),
        "construct" => {
            let (mut animation, mut time, mut decay) = (None, None, None);
            for arg in args {
                match pair(arg) {
                    ("duration", t) => time = Some(duration(t)?),
                    ("decay_after", t) => decay = Some(duration(t)?),
                    (name, "") => animation = Some(owner.animation(name)?),
                    _ => return unknown(arg),
                }
            }
            match (animation, time, decay) {
                (Some(animation), Some(duration), Some(decay_after)) => {
                    ImmovableAction::Construct {
                        animation,
                        duration,
                        decay_after,
                    }
                }
                _ => {
                    return Err("usage: <animation> duration:<time> decay_after:<time>".into());
                }
            }
        }
        "script" => ImmovableAction::Script(script(args)?),
        _ => return Err(format!("unknown command '{command}'")),
    })
}

pub fn critter_action(_: &Owner, command: &str, args: &[&str]) -> Res<CritterAction> {
    match command {
        "remove" => nothing(args).map(|()| CritterAction::Remove),
        _ => Err(format!("unknown command '{command}'")),
    }
}

impl fmt::Display for Skill {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(match self {
            Skill::Health => "health",
            Skill::Attack => "attack",
            Skill::Defense => "defense",
            Skill::Evade => "evade",
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names() -> Names {
        let list = |names: &[&str]| names.iter().map(|n| n.to_string()).collect();
        Names {
            wares: list(&["fish", "log", "meat"]),
            workers: list(&["carrier", "hunter"]),
            buildings: list(&["hut"]),
            immovables: list(&["ship_frame", "tree"]),
            critters: list(&["deer", "elk"]),
            resources: list(&["gold", "water"]),
            attributes: list(&["eatable", "tree"]),
            ..Names::default()
        }
    }

    type Parser<A> = fn(&Owner, &str, &[&str]) -> Res<A>;

    fn read<A>(parser: Parser<A>, line: &str) -> Res<A> {
        let names = names();
        let owner = Owner {
            names: &names,
            name: "bush",
            animations: &["idle".into(), "work".into()],
            inputs: &[
                (Item::Ware(WareId(0)), 4),
                (Item::Ware(WareId(2)), 4),
                (Item::Worker(WorkerId(0)), 1),
            ],
            training: true,
            grows: true,
        };
        let (command, args) = split(line);
        parser(&owner, command, &args)
    }

    #[test]
    fn times_and_percentages() {
        let times = [
            ("1m30s500ms", 90_500),
            ("2m", 120_000),
            ("5s", 5000),
            ("7ms", 7),
        ];
        for (text, ms) in times {
            assert_eq!(duration(text), Ok(ms), "{text}");
        }
        for text in [
            "",
            "5",
            "s",
            "0s",
            "1s1m",
            "1s1s",
            "1.5s",
            "-1s",
            "99999999m",
            "5\u{fc}",
        ] {
            assert!(duration(text).is_err(), "{text}");
        }
        for (text, part) in [
            ("0%", 0),
            ("5%", 500),
            ("12.5%", 1250),
            ("100%", FULL),
            ("0.07%", 7),
        ] {
            assert_eq!(percent(text), Ok(part), "{text}");
        }
        for text in [
            "", "%", "5", "101%", "100.01%", "1.%", ".5%", "1.234%", "-1%", "5%%",
        ] {
            assert!(percent(text).is_err(), "{text}");
        }
        assert_eq!(immovable_animation_time(0, 5, 5), 0);
        assert_eq!(immovable_animation_time(10, 25, 9), 15);
        assert_eq!(
            immovable_animation_time(u32::MAX, u32::MAX - 1, 9),
            u32::MAX
        );
    }

    #[test]
    fn workers() {
        let read = |line| read(worker_action, line);
        let space = WorkerAction::FindSpace {
            radius: 5,
            size: SpaceSize::Swim,
            resource: Some(ResourceId(1)),
            breed: true,
            space: false,
            terraform: vec!["arable".into(), "diking".into()],
            ferry: false,
            avoid: Some(AttributeId(1)),
            sapling_searches: 6,
            notify: true,
        };
        let line = "findspace=size:swim radius:5 breed resource:water avoid:tree \
            terraform:arable terraform:diking saplingsearches:6";
        assert_eq!(read(line), Ok(space));
        let object = WorkerAction::FindObject {
            radius: Some(13),
            kind: FindKind::Bob,
            by: FindBy::Attribute(AttributeId(0)),
            notify: false,
        };
        assert_eq!(
            read("findobject=type:bob radius:13 attrib:eatable no_notify"),
            Ok(object)
        );
        let bobs = vec![Bob::Critter(CritterId(1)), Bob::Critter(CritterId(0))];
        assert_eq!(
            read("createbob=elk deer"),
            Ok(WorkerAction::CreateBob(bobs))
        );
        let plant = WorkerAction::Plant {
            attributes: vec![AttributeId(1)],
            unless_object: true,
        };
        assert_eq!(read("plant=attrib:tree unless object"), Ok(plant));
        let still = WorkerAction::Animate {
            animation: 0,
            duration: 0,
        };
        assert_eq!(read("animate=idle"), Ok(still));
        let west = WorkerAction::Walk(WalkTo::Direction(Direction::West));
        assert_eq!(read("walk=w"), Ok(west));
        for wrong in [
            "",
            "walk",
            "walk=home",
            "mine=gold",
            "mine=gold radius:0",
            "mine=silver radius:3",
            "findobject=attrib:tree name:tree",
            "findobject=radius:x",
            "findspace=size:big",
            "findspace=size:huge radius:1",
            "animate=sleep duration:1s",
            "animate=idle duration:0s",
            "createware=log fish",
            "repeatsearch=dig radius:5",
            "return=home",
            "dance=idle",
        ] {
            assert!(read(wrong).is_err(), "{wrong}");
        }
    }

    #[test]
    fn sites() {
        let read = |line: &str| read(site_action, line);
        let needs = |ware| Condition::EconomyNeeds(Item::Ware(WareId(ware)));
        let group = Group {
            items: vec![Item::Ware(WareId(0)), Item::Ware(WareId(2))],
            amount: 3,
        };
        let when = SiteAction::Return {
            outcome: Outcome::Failed,
            when: When::When(vec![
                Condition::Not(Box::new(needs(1))),
                Condition::SiteHas(group.clone()),
            ]),
        };
        let line = "return=failed when not economy needs log and site has fish,meat:3";
        assert_eq!(read(line), Ok(when));
        let unless = SiteAction::Return {
            outcome: Outcome::Skipped,
            when: When::Unless(vec![needs(0), Condition::WorkersNeedExperience]),
        };
        let line = "return=skipped unless economy needs fish or workers need experience";
        assert_eq!(read(line), Ok(unless));
        assert_eq!(
            read("consume=fish,meat:3"),
            Ok(SiteAction::Consume(vec![group]))
        );
        let produce = SiteAction::Produce(vec![(WareId(1), 2), (WareId(0), 1)]);
        assert_eq!(read("produce=log:2 fish"), Ok(produce));
        let mine = SiteAction::Mine {
            resource: ResourceId(0),
            radius: 3,
            yields: 3333,
            when_empty: 500,
            experience_on_fail: 1700,
            notify: true,
        };
        let line = "mine=gold radius:3 yield:33.33% when_empty:5% experience_on_fail:17%";
        assert_eq!(read(line), Ok(mine));
        let call = SiteAction::Call {
            program: "fish".into(),
            on_failure: After::Skip,
            on_completion: After::Continue,
            on_skip: After::Continue,
        };
        assert_eq!(read("call=fish on failure skip"), Ok(call));
        let train = SiteAction::Train {
            skill: Skill::Evade,
            level: 0,
        };
        assert_eq!(read("train=soldier:evade level:0"), Ok(train));
        for wrong in [
            "return",
            "return=done",
            "return=failed if economy needs log",
            "return=failed when",
            "return=failed when economy needs log or economy needs fish",
            "return=failed when economy needs gold",
            "call=fish on failure",
            "call=fish on fire skip",
            "callworker=dig on skip fail",
            "sleep=5s",
            "consume=log",
            "consume=fish:5",
            "consume=fish:0",
            "produce=carrier",
            "recruit=log",
            "mine=gold radius:3 yield:33.33%",
            "train=soldier:luck level:1",
            "train=soldier:evade",
        ] {
            assert!(read(wrong).is_err(), "{wrong}");
        }
        // Must not use up the stack.
        let many = format!(
            "return=failed when {}economy needs log",
            "not ".repeat(1_000_000)
        );
        assert!(read(&many).is_err());
    }

    #[test]
    fn immovables() {
        let read = |line| read(immovable_action, line);
        let bob = ImmovableAction::Transform {
            into: Become::Bob(Bob::Critter(CritterId(0))),
            chance: 2500,
        };
        assert_eq!(read("transform=bob:deer chance:25%"), Ok(bob));
        assert_eq!(
            read("remove="),
            Ok(ImmovableAction::Remove { chance: FULL })
        );
        let construct = ImmovableAction::Construct {
            animation: 1,
            duration: 5000,
            decay_after: 210_000,
        };
        let line = "construct=work duration:5s decay_after:3m30s";
        assert_eq!(read(line), Ok(construct));
        for wrong in [
            "transform=bush",
            "transform=rock",
            "grow=bush tree",
            "seed=tree",
            "seed=tree proximity:300",
            "remove=now",
            "construct=work duration:5s",
        ] {
            assert!(read(wrong).is_err(), "{wrong}");
        }
        let sound = ImmovableAction::PlaySound(Sound {
            path: "sound/a".into(),
            priority: 5000,
            allow_multiple: true,
        });
        assert_eq!(
            read("playsound=sound/a priority:50% allow_multiple"),
            Ok(sound)
        );
    }
}
