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
    "seal" "plain" "knob" "post" "puff" "token" "token.rim" "place"
    "folk0" "folk1" "folk2" "folk3" "folk4" "folk5" "folk6" "folk7" "folk8" "folk9" "folk10" "folk11" "folk12" "folk13"
    "folk14" "folk15" "folk16" "folk17" "folk18" "folk19" "tent0" "tent1" "tent2" "tent3" "tent4" "tent5" "tent6" "tent7" "tent8" "tent9"
];

/// The rooms, read when a page shows them. `.tiny`: shown until then.
pub static LARGE: &[File] = files![
    "start-tall" "start-tall.tiny" "start-wide" "start-wide.tiny" "start-phone" "start-phone.tiny"
    "start-lamps-tall" "start-lamps-wide" "start-lamps-phone"
    "harbour" "harbour.tiny" "harbour-lamps" "hall" "hall.tiny" "hall-lamps" "armoury" "armoury.tiny" "armoury-lamps" "inn" "inn.tiny" "inn-lamps" "store" "store.tiny" "store-lamps"
    "tower" "tower.tiny" "tower-lamps" "terrace" "terrace.tiny" "terrace-lamps" "stall" "stall.tiny" "stall-lamps" "lab" "lab.tiny" "lab-lamps" "toolmaker" "toolmaker.tiny" "toolmaker-lamps"
    "treasury" "treasury.tiny" "treasury-lamps" "garden" "garden.tiny" "garden-lamps" "beach" "beach.tiny" "beach-lamps" "gate" "gate.tiny" "gate-lamps" "road" "road.tiny" "road-lamps" "fire" "flames" "painting"
    "stool"
    "setup-site" "setup-place" "setup-ground" "setup-install" "setup-portable" "setup-start" "setup-update" "setup-remove" "setup-walk" "setup-games"
    "back0" "back1" "back2" "back3" "back4" "back5" "back6" "back7" "back8" "back9" "back10" "back11" "back12" "back13"
    "back14" "back15" "back16" "back17" "back18" "back19"
    "walker" "walker.seat" "near-tall" "near-wide" "near-phone"
    "desk-lit-arena" "desk-lit-easel" "desk-lit-harbour" "desk-lit-hq" "desk-lit-inn" "desk-lit-lab"
    "desk-lit-lookout" "desk-lit-map_stall" "desk-lit-monument" "desk-lit-store" "desk-lit-table_land"
    "desk-lit-toolmaker" "phone-lit-arena" "phone-lit-easel" "phone-lit-harbour" "phone-lit-hq" "phone-lit-inn"
    "phone-lit-signpost" "phone-lit-store" "phone-lit-toolmaker"
    "desk-ship" "mover0" "mover1" "mover10-11" "mover12-13" "mover14-15"
    "mover18-19" "mover2" "mover3" "mover4-5" "mover6-7" "mover8-9" "phone-ship"
];
