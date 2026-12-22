// Copyright (C) 2002 - 2026 by the Widelands Development Team
//
// Ported from Widelands (https://github.com/widelands/widelands), commit 9746dcea8b5c
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! Starting conditions: with what a player begins.
//!
//! In the data they are functions that act on the running game. All of them
//! do the same few things, so this module calls the function once with
//! objects that only write down what it does. A script that wants more than
//! that is an error.

use serde::{Deserialize, Serialize};

use crate::loader::Loader;
use crate::lua::{Host, Lua, Message, Value};
use crate::model::{BuildingId, BuildingKind, Data, Item, Tribe, WareId};
use crate::tree::{self, Node, Res, Within};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StartingCondition {
    /// The path of the script, which also is its name in savegames.
    pub script: String,
    pub descname: String,
    pub tooltip: String,
    /// Only offered for maps with all these tags.
    pub map_tags: Vec<String>,
    /// Scripts of win conditions that cannot be played with it.
    pub incompatible_with: Vec<String>,
    /// `false`: the player does not begin at the map's starting position.
    pub uses_starting_position: bool,
    /// In this order.
    pub steps: Vec<Step>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Step {
    /// Warehouses may make all workers of the tribe. Left out for the second
    /// player who shares a starting position.
    AllowAllWorkers,
    /// A finished building with all its workers.
    Building {
        building: BuildingId,
        place: Place,
        stock: Stock,
    },
    /// One ship for each entry, on random water from which a port space can
    /// be reached. Each is ready for an expedition: on top of the entry it
    /// carries what a port costs, and a builder. Its capacity is just enough.
    Expeditions(Vec<Vec<(Item, u32)>>),
    /// The player sees this part of the map.
    Reveal {
        radius: u32,
    },
    /// The player owns this part of the map.
    Conquer {
        radius: u32,
    },
    Message {
        title: String,
        text: String,
    },
    /// Help for a start in a poor place, see [`PoorPlace`].
    PoorPlace(PoorPlace),
    /// Every `interval` milliseconds, for the whole game: the next of the
    /// player's warehouses (in turn) gets what is scarce.
    Refill {
        interval: u32,
        rules: Vec<Refill>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Place {
    /// The starting position, even if the ground does not allow it.
    Start,
    /// A random place within this distance where the building fits. Without
    /// one the player only gets a message.
    Near(u32),
}

/// What is in a building at the start.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Stock {
    /// In a warehouse.
    pub items: Vec<(Item, u32)>,
    /// In the queues of a production or training site.
    pub inputs: Vec<(Item, u32)>,
    /// By levels: health, attack, defense, evade. Military and training sites
    /// are full of recruits if the script says nothing.
    pub soldiers: Vec<([u32; 4], u32)>,
}

/// Looks for objects with the attributes `rocks` and `tree` within 10 fields.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PoorPlace {
    /// The player's first building of this kind gets the wares.
    pub warehouse: BuildingId,
    /// Without rocks. A negative number takes away, at most what is there.
    pub no_rocks: Vec<(WareId, i32)>,
    /// With fewer trees than `min_trees`; every tree counts for one `log`.
    pub few_trees: Vec<(WareId, i32)>,
    pub min_trees: u32,
}

/// If there is less than the limit of a ware, add some. Both numbers grow
/// with the number of warehouses.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Refill {
    pub ware: WareId,
    /// Count the wares in all warehouses, not only in this one.
    pub everywhere: bool,
    pub limit: PerWarehouse,
    pub add: PerWarehouse,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PerWarehouse {
    pub base: i32,
    pub each: i32,
}

impl PerWarehouse {
    pub fn value(self, warehouses: u32) -> i64 {
        i64::from(self.base) + i64::from(self.each) * i64::from(warehouses)
    }
}

/// Calls to the functions of the game and of its script library that stand
/// for whole steps.
const FUNCTIONS: [&str; 6] = [
    "array_combine",
    "check_trees_rocks_poor_hamlet",
    "launch_expeditions",
    "place_building_in_region",
    "prefilled_buildings",
    "sleep",
];

#[derive(Debug, Clone, Copy, PartialEq)]
enum Object {
    Function(&'static str),
    /// `wl`
    Library,
    Game,
    Map,
    Slot,
    Tribe,
    Player,
    /// The starting position, and its coordinates.
    Start,
    X,
    Y,
    Region(u32),
    /// Placed by this step.
    Building(usize),
    /// One of the player's warehouses, later in the game.
    Warehouse,
    /// How much of a ware there is, plus a number.
    Amount {
        ware: WareId,
        everywhere: bool,
        plus: i64,
    },
}

/// A refill rule for one number of warehouses.
#[derive(Clone, Copy, PartialEq)]
struct Rule {
    ware: WareId,
    everywhere: bool,
    limit: i64,
    add: i64,
}

struct Recorder<'a, 'b> {
    loader: &'a mut Loader<'b>,
    data: &'a Data,
    tribe: &'a Tribe,
    objects: Vec<Object>,
    steps: Vec<Step>,
    /// The player owns so many warehouses.
    warehouses: usize,
    /// The first building asked for has them all.
    asked: bool,
    interval: Option<u32>,
    rules: Vec<Rule>,
    /// Compared just now: a refill must follow.
    scarce: Option<(WareId, bool, i64)>,
    /// All of the endless loop was seen.
    done: bool,
}

/// Reads one script of a tribe.
pub(crate) fn read(
    loader: &mut Loader,
    data: &Data,
    tribe: &Tribe,
    script: &str,
) -> Res<StartingCondition> {
    let (mut condition, rules) = run(loader, data, tribe, script, 1)?;
    let Some((interval, rules)) = rules else {
        return Ok(condition);
    };
    // The numbers may depend on the number of warehouses.
    let mut more = Vec::new();
    for warehouses in 2..=3 {
        match run(loader, data, tribe, script, warehouses)?.1 {
            Some((_, same)) if same.len() == rules.len() => more.push(same),
            _ => return Err(format!("{script}: the rules of the refill change")),
        }
    }
    let mut refills = Vec::new();
    for (i, one) in rules.iter().enumerate() {
        let (two, three) = (more[0][i], more[1][i]);
        let line = |a: i64, b: i64, c: i64| {
            let each = b.checked_sub(a)?;
            let base = i32::try_from(a.checked_sub(each)?).ok()?;
            let each = i32::try_from(each).ok()?;
            (c.checked_sub(b) == Some(i64::from(each))).then_some(PerWarehouse { base, each })
        };
        let limit = line(one.limit, two.limit, three.limit);
        let add = line(one.add, two.add, three.add);
        let same = |r: Rule| (r.ware, r.everywhere) == (one.ware, one.everywhere);
        match (limit, add) {
            (Some(limit), Some(add)) if same(two) && same(three) => refills.push(Refill {
                ware: one.ware,
                everywhere: one.everywhere,
                limit,
                add,
            }),
            _ => return Err(format!("{script}: a refill that is too complicated")),
        }
    }
    condition.steps.push(Step::Refill {
        interval,
        rules: refills,
    });
    Ok(condition)
}

type Rules = Option<(u32, Vec<Rule>)>;

fn run(
    loader: &mut Loader,
    data: &Data,
    tribe: &Tribe,
    script: &str,
    warehouses: usize,
) -> Res<(StartingCondition, Rules)> {
    let source = loader.source(script)?;
    let mut lua = loader.lua();
    let mut host = Recorder {
        loader,
        data,
        tribe,
        objects: Vec::new(),
        steps: Vec::new(),
        warehouses,
        asked: false,
        interval: None,
        rules: Vec::new(),
        scarce: None,
        done: false,
    };
    let library = host.object(Object::Library);
    lua.set_global("wl", library);
    let table = lua.run(&mut host, script, &source);
    let table = match table.map_err(|e| e.to_string())? {
        Value::Table(table) => table,
        _ => return Err(format!("{script} does not return a table")),
    };
    // Not before the script has read the files that define them.
    for name in FUNCTIONS {
        let function = host.object(Object::Function(name));
        lua.set_global(name, function);
    }
    let func = lua.table(table).field("func");
    if !matches!(func, Value::Func(_)) {
        return Err(format!("{script}: 'func' is missing"));
    }
    let player = host.object(Object::Player);
    let result = lua.call(&mut host, &func, vec![player]);
    if let Err(e) = result
        && !host.done
    {
        return Err(e.to_string());
    }
    let Recorder {
        loader,
        steps,
        interval,
        rules,
        ..
    } = host;
    loader.spent(&lua);

    let mut fields = Vec::new();
    for name in ["map_tags", "incompatible_wc"] {
        let list = lua.table(table).field(name);
        let list = match loader.copy(&lua, &list).within(script)? {
            None => Vec::new(),
            Some(Node::Table(list)) => {
                let numbered = list.numbered().into_iter();
                let texts = numbered.map(|(_, node)| match node {
                    Node::Str(text) => Ok(text.to_string()),
                    _ => Err(format!("{script}: '{name}' needs texts")),
                });
                texts.collect::<Res<Vec<String>>>()?
            }
            Some(_) => return Err(format!("{script}: '{name}' is not a table")),
        };
        fields.push(list);
    }
    let text = |name: &str| match lua.table(table).field(name) {
        Value::Str(text) => Ok(text.to_string()),
        _ => Err(format!("{script}: '{name}' is missing")),
    };
    let incompatible_with = fields.pop().unwrap_or_default();
    let map_tags = fields.pop().unwrap_or_default();
    let condition = StartingCondition {
        script: script.into(),
        descname: text("descname")?,
        tooltip: text("tooltip")?,
        map_tags,
        incompatible_with,
        uses_starting_position: match lua.table(table).field("uses_map_starting_position") {
            Value::Nil => true,
            Value::Bool(yes) => yes,
            _ => {
                return Err(format!(
                    "{script}: 'uses_map_starting_position' is not yes or no"
                ));
            }
        },
        steps,
    };
    Ok((condition, interval.map(|interval| (interval, rules))))
}

fn count(value: &Value) -> Res<u32> {
    let number = value.as_int().and_then(|i| u32::try_from(i).ok());
    number.ok_or_else(|| format!("a number is needed, not a {} value", value.type_name()))
}

impl Recorder<'_, '_> {
    fn object(&mut self, object: Object) -> Value {
        let at = self.objects.iter().position(|o| *o == object);
        let at = at.unwrap_or_else(|| {
            self.objects.push(object);
            self.objects.len() - 1
        });
        Value::Host(at as u32)
    }

    fn at(&self, value: &Value) -> Option<Object> {
        match value {
            Value::Host(id) => self.objects.get(*id as usize).copied(),
            _ => None,
        }
    }

    fn expect(&self, value: Option<&Value>, object: Object, what: &str) -> Res<()> {
        match value.and_then(|v| self.at(v)) {
            Some(found) if found == object => Ok(()),
            _ => Err(format!("{what} is needed here")),
        }
    }

    /// Most steps happen before the game begins.
    fn step(&mut self, step: Step) -> Res<()> {
        if self.interval.is_some() {
            return Err("only wares can be added later in the game".into());
        }
        self.steps.push(step);
        Ok(())
    }

    fn building(&self, name: Option<&Value>) -> Res<BuildingId> {
        let name = name
            .and_then(Value::as_str)
            .ok_or("the name of a building is needed")?;
        let id = self.data.building(name);
        // Military buildings of other tribes are allowed too.
        let of_tribe = |id: &BuildingId| {
            self.tribe.buildings.iter().any(|b| b.0 == *id)
                || matches!(
                    self.data.buildings[id.index()].kind,
                    BuildingKind::MilitarySite(_)
                )
        };
        id.filter(of_tribe)
            .ok_or_else(|| format!("the tribe has no building '{name}'"))
    }

    fn ware(&self, name: Option<&Value>) -> Res<WareId> {
        let name = name
            .and_then(Value::as_str)
            .ok_or("the name of a ware is needed")?;
        self.data
            .ware(name)
            .ok_or_else(|| format!("unknown ware '{name}'"))
    }

    fn items(&self, lua: &Lua, table: &Value) -> Res<Vec<(Item, u32)>> {
        let Value::Table(table) = table else {
            return Err("a table with wares or workers is needed".into());
        };
        let mut out = Vec::new();
        for (key, value) in lua.table(*table).iter() {
            let name = key.as_str().ok_or("wares and workers need names")?;
            let item = self
                .data
                .item(name)
                .ok_or_else(|| format!("unknown ware '{name}'"))?;
            out.push((item, count(value).within(name)?));
        }
        out.sort();
        Ok(out)
    }

    fn some_wares(&self, lua: &Lua, table: Option<&Value>) -> Res<Vec<(WareId, i32)>> {
        let Some(Value::Table(table)) = table else {
            return Err("a table with wares is needed".into());
        };
        let mut out = Vec::new();
        for (key, value) in lua.table(*table).iter() {
            let amount = value.as_int().and_then(|i| i32::try_from(i).ok());
            out.push((self.ware(Some(&key))?, amount.ok_or("a number is needed")?));
        }
        out.sort();
        Ok(out)
    }

    /// `{[{health, attack, defense, evade}] = count}`
    fn soldiers(&self, lua: &Lua, table: &Value, limit: Option<u32>) -> Res<Vec<([u32; 4], u32)>> {
        let Value::Table(table) = table else {
            return Err("a table with soldiers is needed".into());
        };
        let soldier = &self.data.workers[self.tribe.soldier.index()].soldier;
        let skills = soldier.as_ref().ok_or("the tribe has no soldiers")?;
        let skills = [
            &skills.health,
            &skills.attack,
            &skills.defense,
            &skills.evade,
        ];
        let mut out = Vec::new();
        for (key, value) in lua.table(*table).iter() {
            let mut levels = [0; 4];
            let given = match key {
                Value::Table(key) => lua.table(key).array(),
                _ => &[],
            };
            if given.len() != 4 {
                return Err("the levels of soldiers are four numbers".into());
            }
            for (i, level) in given.iter().enumerate() {
                levels[i] = count(level)?;
                if levels[i] > skills[i].max_level {
                    return Err(format!("soldiers have no level {levels:?}"));
                }
            }
            if out.iter().any(|(other, _)| *other == levels) {
                return Err(format!("soldiers of level {levels:?} twice"));
            }
            out.push((levels, count(value)?));
        }
        out.sort();
        let total: u64 = out.iter().map(|s| u64::from(s.1)).sum();
        if limit.is_some_and(|limit| total > u64::from(limit)) {
            return Err("too many soldiers for the building".into());
        }
        Ok(out)
    }

    /// How many soldiers fit; `None` for buildings without such a limit.
    fn capacity(&self, building: BuildingId) -> Option<u32> {
        match &self.data.buildings[building.index()].kind {
            BuildingKind::MilitarySite(site) => Some(site.max_soldiers),
            BuildingKind::TrainingSite(_, site) => Some(site.soldier_capacity),
            _ => None,
        }
    }

    /// `{name, x, y, wares = …}`, or without the first three for a building
    /// whose place is still to be found.
    fn place(&mut self, lua: &Lua, building: BuildingId, place: Place, table: &Value) -> Res<()> {
        let mut stock = Stock::default();
        let mut soldiers = None;
        let capacity = self.capacity(building);
        if let Value::Table(table) = table {
            for (key, value) in lua.table(*table).iter() {
                match key.as_str() {
                    None => {}
                    Some("wares" | "workers") => stock.items.extend(self.items(lua, value)?),
                    Some("inputs") => stock.inputs = self.items(lua, value)?,
                    Some("soldiers") => soldiers = Some(self.soldiers(lua, value, capacity)?),
                    Some(other) => return Err(format!("unknown field '{other}'")),
                }
            }
        }
        stock.items.sort();
        let kind = &self.data.buildings[building.index()];
        if !stock.items.is_empty() && !matches!(kind.kind, BuildingKind::Warehouse(_)) {
            return Err(format!("{} is not a warehouse", kind.object.name));
        }
        for (item, amount) in &stock.inputs {
            let queue = kind
                .site()
                .and_then(|s| s.inputs.iter().find(|i| i.0 == *item));
            if queue.is_none_or(|queue| queue.1 < *amount) {
                let item = self.data.item_name(*item);
                return Err(format!("{} cannot store {amount} {item}", kind.object.name));
            }
        }
        stock.soldiers = match (soldiers, capacity) {
            (Some(soldiers), _) => soldiers,
            (None, Some(capacity)) => vec![([0; 4], capacity)],
            (None, None) => Vec::new(),
        };
        self.step(Step::Building {
            building,
            place,
            stock,
        })
    }

    fn function(&mut self, lua: &mut Lua, name: &str, args: &[Value]) -> Res<Value> {
        if !["array_combine", "Game", "sleep"].contains(&name) {
            self.expect(args.first(), Object::Player, "the player")?;
        }
        match name {
            "Game" => return Ok(self.object(Object::Game)),
            "sleep" => {
                if self.interval.is_some() {
                    self.done = true;
                    return Err("everything is known".into());
                }
                let time = count(args.first().unwrap_or(&Value::Nil))?;
                if time == 0 {
                    return Err("a refill needs some time".into());
                }
                self.interval = Some(time);
            }
            "array_combine" => {
                let mut all = Vec::new();
                for arg in args {
                    match arg {
                        Value::Table(table) => all.extend_from_slice(lua.table(*table).array()),
                        _ => return Err("'array_combine' needs tables".into()),
                    }
                }
                return lua.new_array(all).map_err(|e| e.to_string());
            }
            "prefilled_buildings" => {
                let first = self.steps.len();
                for table in &args[1..] {
                    let Value::Table(id) = table else {
                        return Err("a table for each building is needed".into());
                    };
                    let fields = lua.table(*id).array();
                    self.expect(fields.get(1), Object::X, "the x of the starting position")?;
                    self.expect(fields.get(2), Object::Y, "the y of the starting position")?;
                    let building = self.building(fields.first())?;
                    self.place(lua, building, Place::Start, table)?;
                }
                let placed = first..self.steps.len();
                let placed = placed
                    .map(|step| self.object(Object::Building(step)))
                    .collect();
                return lua.new_array(placed).map_err(|e| e.to_string());
            }
            "place_building_in_region" => {
                let building = self.building(args.get(1))?;
                let Some(Object::Region(radius)) = args.get(2).and_then(|v| self.at(v)) else {
                    return Err("a region around the starting position is needed".into());
                };
                self.place(
                    lua,
                    building,
                    Place::Near(radius),
                    args.get(3).unwrap_or(&Value::Nil),
                )?;
                return Ok(self.object(Object::Building(self.steps.len() - 1)));
            }
            "launch_expeditions" => {
                let Some(Value::Table(ships)) = args.get(1) else {
                    return Err("a table for each ship is needed".into());
                };
                let ships = lua.table(*ships).array().iter();
                let ships: Res<Vec<_>> = ships.map(|ship| self.items(lua, ship)).collect();
                self.step(Step::Expeditions(ships?))?;
            }
            "check_trees_rocks_poor_hamlet" => {
                self.expect(args.get(1), Object::Start, "the starting position")?;
                let warehouse = self.building(args.get(2))?;
                let no_rocks = self.some_wares(lua, args.get(3))?;
                let few_trees = self.some_wares(lua, args.get(4))?;
                let min_trees = match args.get(5) {
                    None | Some(Value::Nil) => {
                        let amount = |name| {
                            let ware = self.data.ware(name);
                            let entry = few_trees.iter().find(|w| Some(w.0) == ware);
                            entry.map_or(0, |w| w.1.max(0) as u32)
                        };
                        amount("log").saturating_add(amount("planks").saturating_mul(2))
                    }
                    Some(number) => count(number)?,
                };
                self.step(Step::PoorPlace(PoorPlace {
                    warehouse,
                    no_rocks,
                    few_trees,
                    min_trees,
                }))?;
            }
            _ => return Err(format!("unknown function '{name}'")),
        }
        Ok(Value::Nil)
    }

    fn method(&mut self, lua: &mut Lua, object: Object, name: &str, args: &[Value]) -> Res<Value> {
        match (object, name) {
            (Object::Game, "get_tribe_description") => match args.first().and_then(Value::as_str) {
                Some(name) if name == self.tribe.name => return Ok(self.object(Object::Tribe)),
                _ => return Err("only the player's own tribe is known".into()),
            },
            (Object::Start, "region") => {
                let radius = count(args.first().unwrap_or(&Value::Nil))?;
                return Ok(self.object(Object::Region(radius)));
            }
            (Object::Player, "allow_workers") => match args.first().and_then(Value::as_str) {
                Some("all") => self.step(Step::AllowAllWorkers)?,
                _ => return Err("'allow_workers' needs \"all\"".into()),
            },
            (Object::Player, "place_building") => {
                let building = self.building(args.first())?;
                self.expect(args.get(1), Object::Start, "the starting position")?;
                let flags = (args.get(2), args.get(3));
                let (Some(Value::Bool(false)), Some(Value::Bool(true))) = flags else {
                    return Err("only finished buildings can be placed, without a check".into());
                };
                // Unlike `prefilled_buildings` this one leaves it empty.
                self.step(Step::Building {
                    building,
                    place: Place::Start,
                    stock: Stock::default(),
                })?;
                return Ok(self.object(Object::Building(self.steps.len() - 1)));
            }
            (Object::Building(step), "set_soldiers") => {
                let Some(Step::Building { building, .. }) = self.steps.get(step) else {
                    return Err("no such building".into());
                };
                let capacity = self.capacity(*building);
                let given = self.soldiers(lua, args.first().unwrap_or(&Value::Nil), capacity)?;
                if let Some(Step::Building { stock, .. }) = self.steps.get_mut(step) {
                    stock.soldiers = given;
                }
            }
            (Object::Player, "reveal_fields") => match args.first().and_then(|v| self.at(v)) {
                Some(Object::Region(radius)) => self.step(Step::Reveal { radius })?,
                _ => return Err("a region around the starting position is needed".into()),
            },
            (Object::Player, "conquer") => {
                self.expect(args.first(), Object::Start, "the starting position")?;
                let radius = args.get(1).map_or(Ok(1), count)?;
                self.step(Step::Conquer { radius })?;
            }
            (Object::Player, "send_to_inbox") => {
                let text = |i: usize| match args.get(i) {
                    Some(Value::Str(text)) => Ok(text.to_string()),
                    _ => Err("a message needs two texts"),
                };
                self.step(Step::Message {
                    title: text(0)?,
                    text: text(1)?,
                })?;
            }
            (Object::Player, "get_buildings") => {
                self.building(args.first())?;
                let count = if self.asked { 0 } else { self.warehouses };
                self.asked = true;
                let warehouse = self.object(Object::Warehouse);
                return lua
                    .new_array(vec![warehouse; count])
                    .map_err(|e| e.to_string());
            }
            (Object::Player | Object::Warehouse, "get_wares") => {
                return Ok(self.object(Object::Amount {
                    ware: self.ware(args.first())?,
                    everywhere: object == Object::Player,
                    plus: 0,
                }));
            }
            (Object::Warehouse, "set_wares") => {
                let ware = self.ware(args.first())?;
                match (args.get(1).and_then(|v| self.at(v)), self.scarce.take()) {
                    (
                        Some(Object::Amount {
                            ware: old,
                            everywhere: false,
                            plus,
                        }),
                        Some((scarce, everywhere, limit)),
                    ) if old == ware && scarce == ware => self.rules.push(Rule {
                        ware,
                        everywhere,
                        limit,
                        add: plus,
                    }),
                    _ => return Err("a refill that is too complicated".into()),
                }
            }
            _ => return Err(format!("unknown function '{name}'")),
        }
        Ok(Value::Nil)
    }
}

impl Host for Recorder<'_, '_> {
    fn read(&mut self, path: &str) -> Res<String> {
        self.loader.source(path)
    }

    fn exists(&mut self, path: &str) -> bool {
        self.loader.files.exists(path)
    }

    fn translate(&mut self, message: &Message) -> Option<String> {
        self.loader.options.translate.and_then(|t| t(message))
    }

    fn get(&mut self, lua: &mut Lua, object: u32, key: &str) -> Res<Value> {
        let object = self.at(&Value::Host(object));
        let list = |lua: &mut Lua, values| lua.new_array(values).map_err(|e| e.to_string());
        Ok(match (object, key) {
            (Some(Object::Library), "Game") => self.object(Object::Function("Game")),
            (Some(Object::Game), "map") => self.object(Object::Map),
            (Some(Object::Map), "player_slots") => {
                let slot = self.object(Object::Slot);
                return list(lua, vec![slot]);
            }
            (Some(Object::Slot), "starting_field") => self.object(Object::Start),
            (Some(Object::Player), "number") => Value::Int(1),
            (Some(Object::Player), "tribe_name") => Value::str(&self.tribe.name),
            (Some(Object::Start), "x") => self.object(Object::X),
            (Some(Object::Start), "y") => self.object(Object::Y),
            (Some(Object::Tribe), "buildings") => {
                let mut buildings = Vec::new();
                for (id, _) in &self.tribe.buildings {
                    let building = &self.data.buildings[id.index()];
                    let table = lua.new_table().map_err(|e| e.to_string())?;
                    let fields = [
                        ("name", &*building.object.name),
                        ("type_name", building.kind.type_name()),
                    ];
                    for (key, value) in fields {
                        lua.set_field(table, key, Value::str(value))
                            .map_err(|e| e.to_string())?;
                    }
                    buildings.push(Value::Table(table));
                }
                return list(lua, buildings);
            }
            _ => return Err(format!("'{key}' is not available here")),
        })
    }

    fn call(
        &mut self,
        lua: &mut Lua,
        object: u32,
        method: &str,
        args: Vec<Value>,
    ) -> Res<Vec<Value>> {
        let value = match self.at(&Value::Host(object)) {
            Some(Object::Function(name)) if method.is_empty() => self.function(lua, name, &args),
            Some(object) => self.method(lua, object, method, &args),
            None => Err("no such object".into()),
        };
        value.map(|value| vec![value])
    }

    fn add(&mut self, _: &mut Lua, a: &Value, b: &Value) -> Res<Value> {
        let (object, number) = match (self.at(a), self.at(b)) {
            (Some(object), None) => (object, b.as_int()),
            (None, Some(object)) => (object, a.as_int()),
            _ => return Err("attempt to add two objects".into()),
        };
        match (object, number) {
            (
                Object::Amount {
                    ware,
                    everywhere,
                    plus,
                },
                Some(number),
            ) => {
                let plus = plus.checked_add(number).ok_or("too much")?;
                Ok(self.object(Object::Amount {
                    ware,
                    everywhere,
                    plus,
                }))
            }
            _ => Err("attempt to add an object".into()),
        }
    }

    /// Always scarce, to see all refills.
    fn less(&mut self, _: &mut Lua, a: &Value, b: &Value) -> Res<bool> {
        match (self.at(a), b.as_int()) {
            (
                Some(Object::Amount {
                    ware,
                    everywhere,
                    plus: 0,
                }),
                Some(limit),
            ) => {
                self.scarce = Some((ware, everywhere, limit));
                Ok(true)
            }
            _ => Err("attempt to compare an object".into()),
        }
    }
}

/// So that `tree` stays the only place that counts copied entries.
impl Loader<'_> {
    fn copy(&mut self, lua: &Lua, value: &Value) -> Res<Option<Node>> {
        tree::copy(lua, value, &mut self.entries)
    }
}
