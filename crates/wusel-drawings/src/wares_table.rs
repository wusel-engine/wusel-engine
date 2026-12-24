// SPDX-License-Identifier: GPL-3.0-or-later

//! Written by `art/people/pack_folk.py`.

use crate::sheet::Sheet;

/// Widelands' names, in the order of the rows and of the alphabet.
#[rustfmt::skip]
pub static NAMES: [&str; 88] = [
    "armor_chain", "armor_gilded", "armor_helmet", "armor_wooden", "ax", "ax_battle",
    "ax_broad", "ax_bronze", "ax_sharp", "ax_warriors", "balsa", "basket",
    "beer_strong", "blackroot", "blackroot_flour", "boots_hero", "boots_sturdy", "boots_swift",
    "brick", "buckets", "cassavaroot", "chisel", "chocolate", "clay",
    "cloth", "cocoa_beans", "diamond", "firestones", "fruit", "fur_garment",
    "fur_garment_golden", "fur_garment_old", "fur_garment_studded", "gold_dust", "gold_thread", "grout",
    "helmet", "helmet_golden", "helmet_mask", "helmet_warhelm", "helmet_wooden", "honey",
    "honey_bread", "hook_pole", "ironwood", "liana", "machete", "marble",
    "marble_column", "mead", "meal", "milking_tongs", "needles", "protector_padded",
    "quartz", "ration", "reed", "rope", "rubber", "scrap_iron",
    "scrap_metal_mixed", "shield_advanced", "smoked_fish", "snack", "spear", "spear_advanced",
    "spear_hardened", "spear_heavy", "spear_stone_tipped", "spear_war", "spear_wooden", "spider_silk",
    "spidercloth", "stone_bowl", "sword_broad", "sword_double", "sword_long", "tabard",
    "tabard_golden", "trident_double", "trident_heavy_double", "trident_light", "trident_long", "trident_steel",
    "tunic", "vest_padded", "warriors_coat", "wool",
];

pub static WARES: Sheet = Sheet::new(include_bytes!("../folk/wares.png"), [88, 3], [12, 12]);
