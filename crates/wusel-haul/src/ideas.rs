// SPDX-License-Identifier: GPL-3.0-or-later

//! TEMPORARY.

use crate::Numbers;

/// TEMPORARY: the ideas to compare, `WUSEL_HAUL="first=4,patience=30,…"`.
#[derive(Clone, Copy, Debug)]
pub struct Ideas {
    pub n: Numbers,
    /// Sites: what is needed next counts most.
    pub next: bool,
    /// Sites that lack little are finished first.
    pub finish: bool,
    /// The way to a storage waits with all others.
    pub store: bool,
}

pub fn ideas() -> &'static Ideas {
    static IDEAS: std::sync::OnceLock<Ideas> = std::sync::OnceLock::new();
    IDEAS.get_or_init(|| {
        let mut i = Ideas { n: Numbers::default(), next: true, finish: true, store: true };
        for part in std::env::var("WUSEL_HAUL").unwrap_or_default().split(',').filter(|p| !p.is_empty()) {
            let (k, v) = part.split_once('=').expect("key=value");
            let v: i32 = v.parse().expect("a number");
            match k {
                "first" => i.n.first = v as u32,
                "half" => i.n.half = v as u32,
                "patience" => i.n.patience = v as u32,
                "hands" => i.n.hands = v as u32,
                "shares" => i.n.shares = v != 0,
                "way" => i.n.no_way = v == 0,
                "farthest" => i.n.farthest = v,
                "next" => i.next = v != 0,
                "finish" => i.finish = v != 0,
                "store" => i.store = v != 0,
                _ => panic!("{k}?"),
            }
        }
        i
    })
}
