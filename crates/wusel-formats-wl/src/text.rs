// SPDX-License-Identifier: GPL-3.0-or-later

//! Parts of the data as text for people, with names instead of ids.

use std::fmt::Debug;

use crate::model::{Animation, Data};

/// The debug form of a value with names in the place of ids. `animations`
/// are those of the object that the value belongs to.
pub fn named(data: &Data, animations: &[Animation], value: &impl Debug) -> String {
    let text = format!("{value:?}");
    let mut out = String::with_capacity(text.len());
    let mut rest = &*text;
    while let Some(open) = rest.find("Id(") {
        let word = rest[..open]
            .rfind(|c: char| !c.is_ascii_alphanumeric())
            .map_or(0, |at| at + 1);
        let digits = &rest[open + 3..];
        let end = digits.find(')').unwrap_or(digits.len());
        let name = digits[..end]
            .parse()
            .ok()
            .and_then(|id| name(data, &rest[word..open], id));
        let Some(name) = name else {
            out.push_str(&rest[..open + 3]);
            rest = digits;
            continue;
        };
        out.push_str(&rest[..word]);
        out.push_str(name);
        rest = &digits[(end + 1).min(digits.len())..];
    }
    out.push_str(rest);
    let key = "animation: ";
    if let Some(at) = out.find(key) {
        let start = at + key.len();
        let digits = out[start..].bytes().take_while(u8::is_ascii_digit).count();
        let id: Option<usize> = out[start..start + digits].parse().ok();
        if let Some(animation) = id.and_then(|id| animations.get(id)) {
            out.replace_range(start..start + digits, &animation.name);
        }
    }
    out
}

fn name<'a>(data: &'a Data, kind: &str, id: usize) -> Option<&'a str> {
    Some(match kind {
        "Ware" => &data.wares.get(id)?.object.name,
        "Worker" => &data.workers.get(id)?.object.name,
        "Building" => &data.buildings.get(id)?.object.name,
        "Immovable" => &data.immovables.get(id)?.object.name,
        "Ship" => &data.ships.get(id)?.object.name,
        "Critter" => &data.critters.get(id)?.object.name,
        "Terrain" => &data.terrains.get(id)?.name,
        "Resource" => &data.resources.get(id)?.name,
        "Attribute" => data.attributes.get(id)?,
        _ => return None,
    })
}
