// Copyright (C) 2002 - 2026 by the Widelands Development Team
//
// Ported from Widelands (https://github.com/widelands/widelands), commit 9746dcea8b5c
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! Runs the scripts that describe units and collects their tables; `objects`
//! turns these into the data model.
//!
//! Every folder with a unit has a `register.lua`, which returns the unit's
//! name and attributes, and an `init.lua`, which hands a table to one of the
//! `new_…_type` functions. Tribes have an `init.lua` with a short description
//! and the name of the script with everything else.

use std::collections::BTreeMap;
use std::rc::Rc;

use crate::addon::{Addon, Category};
use crate::files::Files;
use crate::lua::{Host, Limits, Lua, Message, Value};
use crate::model::{Animation, Data};
use crate::objects;
use crate::start;
use crate::tree::{self, Node, Res, Tree, Within};
use crate::{Error, Result};

/// For all scripts of one [`load`] together: the original data needs about a
/// tenth of it.
const STEPS: u64 = 20_000_000;
const ENTRIES: u64 = 5_000_000;
/// Folders in folders.
const MAX_DEPTH: u32 = 12;

/// Looks up a text in another language.
pub type Translate<'a> = &'a dyn Fn(&Message) -> Option<String>;

#[derive(Clone, Copy, Default)]
pub struct Options<'a> {
    /// Without it all texts are English.
    pub translate: Option<Translate<'a>>,
    /// The folder of a scenario such as `campaigns/fri02.wmf`: it can have
    /// units of its own in `scripting/tribes`.
    pub scenario: Option<&'a str>,
}

/// What a scenario's folder with units is called.
const OWN_UNITS: &str = "scripting/tribes";
/// What a scenario can add to a tribe.
const OWN_LISTS: [&str; 3] = ["wares_order", "workers_order", "buildings"];

/// A table given to a `new_…` function.
pub struct Unit {
    /// `ware`, `productionsite`, `tribe` ….
    pub kind: String,
    pub name: String,
    pub attributes: Vec<String>,
    pub table: Rc<Tree>,
    /// Number of the world add-on that defines it, from 1.
    pub addon: u32,
    pub script: String,
}

/// `modify_unit(type, name, property, …)` of an add-on's `postload.lua`.
pub struct Change {
    pub values: Vec<Node>,
    pub script: String,
}

pub struct Collected {
    pub units: Vec<Unit>,
    /// The short descriptions, with the add-on's name.
    pub tribes: Vec<(Rc<Tree>, Option<String>)>,
    pub editor: Option<Rc<Tree>>,
    pub changes: Vec<Change>,
}

struct Registered {
    attributes: Vec<String>,
    script: String,
    addon: Option<(u32, Category)>,
}

/// What came out of a script.
struct Ran {
    result: Option<Node>,
    /// Kind and table of each `new_…` call.
    created: Vec<(String, Node)>,
    /// Arguments of each `modify_unit` call.
    changes: Vec<Vec<Node>>,
}

const WL: u32 = 0;
const DESCRIPTIONS: u32 = 1;

/// What a unit's script sees of the game.
struct UnitHost<'a, 'b> {
    loader: &'a mut Loader<'b>,
    created: Vec<(String, Node)>,
    changes: Vec<Vec<Node>>,
}

pub(crate) struct Loader<'a> {
    pub files: &'a Files,
    pub options: Options<'a>,
    pub errors: Vec<String>,
    pub warnings: Vec<String>,
    pub fingerprint: u64,
    steps: u64,
    pub entries: u64,
}

impl Loader<'_> {
    pub fn new<'a>(files: &'a Files, options: &Options<'a>) -> Loader<'a> {
        Loader {
            files,
            options: *options,
            errors: Vec::new(),
            warnings: Vec::new(),
            // The start value of FNV-1a.
            fingerprint: 0xcbf2_9ce4_8422_2325,
            steps: STEPS,
            entries: ENTRIES,
        }
    }

    /// Reads a script; it counts for the fingerprint.
    pub fn source(&mut self, path: &str) -> Res<String> {
        let text = self.files.read_text(path).map_err(|e| e.to_string())?;
        // Line ends differ between systems, their meaning does not.
        for byte in path
            .bytes()
            .chain([0])
            .chain(text.bytes().filter(|&b| b != b'\r'))
        {
            self.fingerprint = (self.fingerprint ^ u64::from(byte)).wrapping_mul(0x100_0000_01b3);
        }
        Ok(text)
    }

    /// A new state that shares the limit of steps with the others.
    pub fn lua(&self) -> Lua {
        Lua::new(Limits {
            steps: self.steps,
            ..Limits::default()
        })
    }

    pub fn spent(&mut self, lua: &Lua) {
        self.steps = lua.steps_left();
    }

    /// Runs a script and copies what it returns.
    fn run(&mut self, path: &str) -> Res<Ran> {
        let source = self.source(path)?;
        let scenario = self.options.scenario;
        let mut lua = self.lua();
        lua.set_global("wl", Value::Host(WL));
        let mut host = UnitHost {
            loader: self,
            created: Vec::new(),
            changes: Vec::new(),
        };
        // (a map's scripts know their place in the map only)
        let place = scenario.and_then(|s| path.strip_prefix(s)).and_then(|p| p.strip_prefix('/')).unwrap_or(path);
        let result = lua.run(&mut host, place, &source);
        let (created, changes) = (host.created, host.changes);
        self.spent(&lua);
        let result = tree::copy(&lua, &result?, &mut self.entries).within(path)?;
        Ok(Ran {
            result,
            created,
            changes,
        })
    }

    pub fn run_table(&mut self, path: &str) -> Res<Rc<Tree>> {
        match self.run(path)?.result {
            Some(Node::Table(t)) => Ok(t),
            _ => Err(format!("{path} does not return a table")),
        }
    }

    /// All `register.lua` below a folder, in order.
    fn registers(&self, folder: &str, depth: u32, out: &mut Vec<String>) {
        if depth > MAX_DEPTH {
            return;
        }
        for entry in self.files.list(folder) {
            let path = format!("{folder}/{}", entry.name);
            if entry.folder {
                self.registers(&path, depth + 1, out);
            } else if entry.name == "register.lua" {
                out.push(path);
            }
        }
    }

    fn register(
        &mut self,
        folder: &str,
        addon: Option<(u32, Category)>,
        units: &mut BTreeMap<String, Registered>,
    ) {
        let mut files = Vec::new();
        self.registers(folder, 0, &mut files);
        for file in files {
            let table = match self.run_table(&file) {
                Ok(table) => table,
                Err(e) => {
                    self.errors.push(e);
                    continue;
                }
            };
            let named = match table.named_tables() {
                Ok(named) => named,
                Err(e) => {
                    self.errors.push(format!("{file}: {e}"));
                    continue;
                }
            };
            for (name, attributes) in named {
                let result = attributes.strings();
                let result =
                    result.and_then(|attributes| add_unit(name, attributes, &file, addon, units));
                match result {
                    Ok(Some(warning)) => self.warnings.push(format!("{file}: {warning}")),
                    Ok(None) => {}
                    Err(e) => self.errors.push(format!("{file}: {e}")),
                }
            }
        }
    }

    pub fn collect(&mut self, addons: &[Addon]) -> Collected {
        let mut changes = Vec::new();
        let mut units = BTreeMap::new();
        for script in ["tribes", "world"] {
            self.register(script, None, &mut units);
        }
        let with_units = addons.iter().filter(|a| a.category.has_units());
        let with_units: Vec<&Addon> = with_units.collect();
        for addon in &with_units {
            // Only the side effects of a script that is not meant to have any.
            let script = format!("{}/preload.lua", addon.folder());
            if self.files.exists(&script)
                && let Err(e) = self.run(&script)
            {
                self.errors.push(e);
            }
        }
        for (i, addon) in with_units.iter().enumerate() {
            let place = Some((i as u32 + 1, addon.category));
            self.register(&addon.folder(), place, &mut units);
        }
        if let Some(scenario) = self.options.scenario {
            self.register(&format!("{scenario}/{OWN_UNITS}"), None, &mut units);
        }

        // A script can define several units and runs only once.
        let mut scripts: Vec<&str> = units.values().map(|u| &*u.script).collect();
        scripts.sort();
        scripts.dedup();
        let mut out = Vec::new();
        for script in scripts {
            let created = match self.run(script) {
                Ok(ran) => ran.created,
                Err(e) => {
                    self.errors.push(e);
                    continue;
                }
            };
            for (kind, node) in created {
                match self.unit(script, kind, node, &units) {
                    Ok(Some(unit)) => out.push(unit),
                    Ok(None) => {}
                    Err(e) => self.errors.push(format!("{script}: {e}")),
                }
            }
        }
        for (name, registered) in &units {
            let made = |u: &Unit| u.name == *name && u.script == registered.script;
            if !out.iter().any(made) && !self.errors.iter().any(|e| e.contains(&registered.script))
            {
                self.errors
                    .push(format!("{} does not define '{name}'", registered.script));
            }
        }

        let tribes = self.tribes(&with_units, &mut out);
        let editor = "world/init.lua";
        let editor = match self.files.exists(editor) {
            true => self.run_table(editor).map_err(|e| self.errors.push(e)).ok(),
            false => None,
        };
        for addon in &with_units {
            let script = format!("{}/postload.lua", addon.folder());
            if !self.files.exists(&script) {
                continue;
            }
            match self.run(&script) {
                Ok(ran) => changes.extend(ran.changes.into_iter().map(|values| Change {
                    values,
                    script: script.clone(),
                })),
                Err(e) => self.errors.push(e),
            }
        }
        Collected {
            units: out,
            tribes,
            editor,
            changes,
        }
    }

    fn unit(
        &mut self,
        script: &str,
        kind: String,
        node: Node,
        units: &BTreeMap<String, Registered>,
    ) -> Res<Option<Unit>> {
        let Node::Table(table) = node else {
            return Err(format!("new_{kind}_type needs a table"));
        };
        let name = table.str("name")?;
        let Some(registered) = units.get(&name) else {
            return Err(format!("'{name}' is missing in register.lua"));
        };
        // Another add-on took the unit's place.
        if registered.script != script {
            return Ok(None);
        }
        let category = registered.addon.map(|a| a.1);
        let of_world = ["critter", "terrain", "resource"].contains(&&*kind);
        if category == Some(Category::Tribes) && of_world
            || category == Some(Category::World) && !of_world && kind != "immovable"
        {
            return Err(format!(
                "'{name}': this kind of add-on cannot define a {kind}"
            ));
        }
        Ok(Some(Unit {
            kind,
            name,
            attributes: registered.attributes.clone(),
            table,
            addon: registered.addon.map_or(0, |a| a.0),
            script: script.into(),
        }))
    }

    /// The tribes' short descriptions; their long ones go to the units.
    fn tribes(
        &mut self,
        addons: &[&Addon],
        units: &mut Vec<Unit>,
    ) -> Vec<(Rc<Tree>, Option<String>)> {
        let mut folders = vec![("tribes/initialization".to_string(), None)];
        for addon in addons {
            if addon.category == Category::Tribes {
                folders.push((
                    format!("{}/tribes", addon.folder()),
                    Some(addon.name.clone()),
                ));
            }
        }
        let own = self.options.scenario.map(|s| format!("{s}/{OWN_UNITS}/init.lua")).filter(|s| self.files.exists(s));
        let own = own.and_then(|s| self.run_table(&s).map_err(|e| self.errors.push(e)).ok());
        let mut out = Vec::new();
        for (folder, addon) in folders {
            for entry in self.files.list(&folder) {
                let init = format!("{folder}/{}/init.lua", entry.name);
                let register = format!("{folder}/{}/register.lua", entry.name);
                // An add-on may also keep units there.
                if !entry.folder || !self.files.exists(&init) || self.files.exists(&register) {
                    continue;
                }
                match self.tribe(&init, own.as_deref(), units) {
                    Ok(info) => out.push((info, addon.clone())),
                    Err(e) => self.errors.push(e),
                }
            }
        }
        out
    }

    /// `own`: what a scenario adds to its tribes.
    fn tribe(&mut self, init: &str, own: Option<&Tree>, units: &mut Vec<Unit>) -> Res<Rc<Tree>> {
        let info = self.run_table(init)?;
        let name = info.str("name").within(init)?;
        let script = info.str("script").within(init)?;
        for (kind, node) in self.run(&script)?.created {
            let Node::Table(table) = node else {
                return Err(format!("{script}: a table is needed"));
            };
            if kind != "tribe" || table.str("name").within(&script)? != name {
                return Err(format!("{script}: only the tribe '{name}' is expected"));
            }
            let more = own.map(|t| t.opt_table(&name)).transpose()?.flatten();
            units.push(Unit {
                kind,
                name: name.clone(),
                attributes: Vec::new(),
                table: more.map_or_else(|| table.clone(), |m| Rc::new(table.joined(m, &OWN_LISTS))),
                addon: 0,
                script: script.clone(),
            });
        }
        Ok(info)
    }
}

/// Adds a unit or lets it replace an older one, as the add-on wants. A
/// warning is for the author of the add-on.
fn add_unit(
    name: &str,
    mut attributes: Vec<String>,
    file: &str,
    addon: Option<(u32, Category)>,
    units: &mut BTreeMap<String, Registered>,
) -> Res<Option<&'static str>> {
    let mut take = |word: &str| {
        let before = attributes.len();
        attributes.retain(|a| a != word);
        before != attributes.len()
    };
    let skip = take("__skip_if_exists");
    let replace = take("__replace_if_exists");
    let mut warning = None;
    if skip && replace {
        return Err(format!("'{name}': skip and replace at once"));
    }
    match addon {
        None if skip || replace => {
            return Err(format!("'{name}': only add-ons can skip or replace"));
        }
        None if units.contains_key(name) => return Err(format!("'{name}' exists twice")),
        Some(_) if !skip && !replace => {
            warning = Some("'__skip_if_exists' or '__replace_if_exists' is missing");
        }
        _ => {}
    }
    if skip && units.contains_key(name) {
        return Ok(None);
    }
    let registered = Registered {
        attributes,
        script: file.replace("register.lua", "init.lua"),
        addon,
    };
    units.insert(name.into(), registered);
    Ok(warning)
}

impl Host for UnitHost<'_, '_> {
    fn read(&mut self, path: &str) -> std::result::Result<String, String> {
        self.loader.source(path)
    }

    fn exists(&mut self, path: &str) -> bool {
        self.loader.files.exists(path)
    }

    fn list(&mut self, pattern: &str) -> Vec<String> {
        // The rules can be read without the pictures: then the name with its
        // question marks stays.
        match self.loader.files.numbered(pattern) {
            files if files.is_empty() => vec![pattern.into()],
            files => files,
        }
    }

    fn translate(&mut self, message: &Message) -> Option<String> {
        self.loader.options.translate.and_then(|t| t(message))
    }

    fn get(&mut self, _: &mut Lua, object: u32, key: &str) -> Res<Value> {
        match (object, key) {
            // A function that returns the descriptions; calling them again
            // gives the same.
            (WL, "Descriptions") => Ok(Value::Host(DESCRIPTIONS)),
            _ => Err(format!("'{key}' is not available here")),
        }
    }

    fn call(
        &mut self,
        lua: &mut Lua,
        object: u32,
        method: &str,
        args: Vec<Value>,
    ) -> Res<Vec<Value>> {
        if object == DESCRIPTIONS && method.is_empty() {
            return Ok(vec![Value::Host(DESCRIPTIONS)]);
        }
        let entries = &mut self.loader.entries;
        if method == "modify_unit" {
            let mut values = Vec::new();
            for arg in &args {
                let node = tree::copy(lua, arg, entries)?;
                // Nil stands for "no value".
                values.push(node.unwrap_or(Node::Bool(false)));
            }
            self.changes.push(values);
            return Ok(Vec::new());
        }
        let kind = match method {
            "new_tribe" => Some("tribe"),
            _ => method
                .strip_prefix("new_")
                .and_then(|m| m.strip_suffix("_type")),
        };
        let kind = kind.filter(|k| objects::KINDS.contains(k));
        let kind = kind.ok_or_else(|| format!("unknown function '{method}'"))?;
        let table = args.first().unwrap_or(&Value::Nil);
        match tree::copy(lua, table, entries)? {
            Some(node) if args.len() == 1 => self.created.push((kind.into(), node)),
            _ => return Err(format!("'{method}' needs one table")),
        }
        Ok(Vec::new())
    }
}

/// Reads all tribes and the world, changed by the add-ons in their order (see
/// [`crate::addon::load_order`]); they must be mounted in `files`.
///
/// Errors name every unit that is wrong, not only the first.
pub fn load(files: &Files, addons: &[Addon], options: &Options) -> Result<Data> {
    let mut loader = Loader::new(files, options);
    let collected = loader.collect(addons);
    let (mut data, scripts) = objects::build(&mut loader, collected);
    if loader.errors.is_empty() {
        for (i, mut scripts) in scripts.into_iter().enumerate() {
            let tribe = data.tribes[i].clone();
            scripts.extend(
                addons
                    .iter()
                    .filter_map(|a| a.starting_condition(files, &tribe.name)),
            );
            let mut conditions = Vec::new();
            for script in scripts {
                match start::read(&mut loader, &data, &tribe, &script) {
                    Ok(condition) => conditions.push(condition),
                    Err(e) => loader.errors.push(e),
                }
            }
            data.tribes[i].starting_conditions = conditions;
        }
    }
    if !loader.errors.is_empty() {
        return Err(Error::Units(loader.errors));
    }
    data.warnings = loader.warnings;
    data.fingerprint = loader.fingerprint;
    Ok(data)
}

/// The pictures of the units that one script defines, by their names. For whoever needs no more
/// than these: [`load`] runs all scripts.
pub fn animations(files: &Files, script: &str) -> Result<Vec<(String, Vec<Animation>)>> {
    let mut loader = Loader::new(files, &Options::default());
    let mut units = || -> Res<Vec<(String, Vec<Animation>)>> {
        let created = loader.run(script)?.created;
        let tables = created.iter().filter_map(|(_, node)| match node {
            Node::Table(table) => Some(table),
            _ => None,
        });
        tables.map(|t| Ok((t.str("name")?, objects::animations(t)?))).collect()
    };
    units().map_err(|e| Error::Invalid(format!("{script}: {e}")))
}
