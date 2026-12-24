// SPDX-License-Identifier: GPL-3.0-or-later
//! The pictures of this skin, in the program. How they are made:
//! `art/menu/village/README.md`.

/// Name and WebP file.
pub type File = (&'static str, &'static [u8]);

macro_rules! files {
    ($($name:literal)*) => {
        &[$(($name, include_bytes!(concat!("../assets/", $name, ".webp")))),*]
    };
}

/// Boards and other small things, read when the skin is put on.
pub static FRAMES: &[File] = files![
    "panel" "sheet" "slip" "slip-gold" "slip-red" "big" "big-red" "big-gold" "big-gold-red" "small" "small-red" "small-dark"
    "card" "card-gold" "card-red" "plank0" "plank1" "plank2" "plank3" "plank-gold" "plank-red" "groove" "frame" "bubble"
    "seal" "plain" "knob" "post" "puff"
];

/// The rooms, read when a page shows them. `.tiny`: shown until then.
pub static LARGE: &[File] = files![
    "start-tall" "start-tall.tiny" "start-wide" "start-wide.tiny" "start-phone" "start-phone.tiny"
    "harbour" "harbour.tiny" "hall" "hall.tiny" "armoury" "armoury.tiny" "inn" "inn.tiny" "store" "store.tiny"
    "tower" "tower.tiny" "terrace" "terrace.tiny" "stall" "stall.tiny" "lab" "lab.tiny" "toolmaker" "toolmaker.tiny"
    "treasury" "treasury.tiny" "garden" "garden.tiny" "beach" "beach.tiny" "gate" "gate.tiny" "road" "road.tiny"
];
