// SPDX-License-Identifier: GPL-3.0-or-later

//! TEMPORARY.

use crate::Numbers;

/// TEMPORARY: the ideas to compare, `WUSEL_HAUL="first=4,patience=30,…"`.
#[derive(Clone, Copy, Debug)]
pub struct Ideas {
    pub n: Numbers,
    /// Sites: what is needed next counts most.
    pub next: bool,
    /// A piece for a site is needed `least + little / (pieces it lacks + 2)`.
    pub least: u32,
    pub little: u32,
    /// The way to a storage waits with all others.
    pub store: bool,
}

pub fn ideas() -> &'static Ideas {
    static IDEAS: std::sync::OnceLock<Ideas> = std::sync::OnceLock::new();
    IDEAS.get_or_init(|| {
        let mut i = Ideas { n: Numbers::default(), next: true, least: 8, little: 64, store: true };
        for part in std::env::var("WUSEL_HAUL").unwrap_or_default().split(',').filter(|p| !p.is_empty()) {
            let (k, v) = part.split_once('=').expect("key=value");
            let v: i32 = v.parse().expect("a number");
            match k {
                "first" => i.n.first = v as u32,
                "half" => i.n.half = v as u32,
                "patience" => i.n.patience = v as u32,
                "hands" => i.n.hands = v as u32,
                "age" => i.n.age = v as u32,
                "sites" => i.n.sites = v as u32,
                "way" => i.n.no_way = v == 0,
                "next" => i.next = v != 0,
                "least" => i.least = v as u32,
                "little" => i.little = v as u32,
                "store" => i.store = v != 0,
                _ => panic!("{k}?"),
            }
        }
        i
    })
}
