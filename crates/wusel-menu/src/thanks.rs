// SPDX-License-Identifier: GPL-3.0-or-later

//! Whom this engine thanks, and where the games can be bought. The same as in
//! the README; keep them alike.

/// Who made the finer pictures of Settlers IV, and where they are.
pub(crate) const HD_PATCH: &str = "https://settlers4-hd.com/";

/// Name, text key, page. Fonts and projects whose code or work is in here.
pub const ALL: [(&str, &str, &str); 15] = [
    ("Return to the Roots", "credit-rttr", "https://www.siedler25.org/"),
    ("JSettlers", "credit-jsettlers", "https://github.com/jsettlers/settlers-remake"),
    ("JSettlers (Paul Wedeck)", "credit-jsettlers-fork", "https://github.com/paulwedeck/settlers-remake"),
    ("Widelands", "credit-widelands", "https://www.widelands.org/"),
    ("monoSettlers", "credit-monosettlers", "https://github.com/meue/monogameSettlers"),
    ("Settlers.ts", "credit-settlers-ts", "https://github.com/tomsoftware/Settlers.ts"),
    ("Settlers United", "credit-settlers-united", "https://settlers-united.com/en/"),
    ("Settlers 4 HD Patch", "credit-hd-patch", HD_PATCH),
    ("Settlers IV Wiki", "credit-players-wiki", "https://docs.settlers-united.com/siedler-iv-wiki-de"),
    ("Freeserf", "credit-freeserf", "https://github.com/freeserf/freeserf"),
    ("PortMaster", "credit-portmaster", "https://portmaster.games/"),
    ("Liberation", "credit-font", "https://github.com/liberationfonts/liberation-fonts"),
    ("Noto Sans SC", "credit-font", "https://github.com/notofonts/noto-cjk"),
    ("Bitter", "credit-font", "https://github.com/solmatas/BitterPro"),
    ("Rust, wgpu, winit, cpal …", "credit-tools", "https://www.rust-lang.org/"),
];

/// Game (`s2`), shop, page. Plain links: nobody pays for them.
pub const SHOPS: [(&str, &str, &str); 9] = [
    ("s1", "Ubisoft", "https://www.ubisoft.com/en-gb/games/the-settlers-history-edition"),
    ("s2", "GOG", "https://www.gog.com/en/game/the_settlers_2_gold_edition"),
    ("s2", "Ubisoft", "https://www.ubisoft.com/en-gb/games/the-settlers-ii-veni-vidi-vici-history-edition"),
    ("s3", "GOG", "https://www.gog.com/en/game/the_settlers_3_ultimate_collection"),
    ("s3", "Ubisoft", "https://www.ubisoft.com/en-gb/games/the-settlers-iii-history-edition"),
    ("s4", "GOG", "https://www.gog.com/en/game/the_settlers_4_gold_edition"),
    ("s4", "Ubisoft", "https://www.ubisoft.com/en-gb/games/the-settlers-iv-history-edition"),
    ("wl", "widelands.org", "https://www.widelands.org/"),
    // (it is played in no other way than in 3D: its people and houses)
    ("s2-10th", "GOG", "https://www.gog.com/en/game/the_settlers_2_10th_anniversary"),
];
