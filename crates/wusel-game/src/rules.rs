//! Static rule data the simulation needs, loaded from the game install:
//! GameData XML, animation frame counts, transport defaults. Identical on
//! all peers (multiplayer checks its hash).

use wusel_formats::cfg::Config;
use wusel_formats::gamedata::{GameData, Names};
use wusel_formats::gfx::GfxFile;
use std::path::Path;

/// The tribes of the game's files; those of [`crate::folk`] follow.
pub const TRIBES: usize = 5;
/// Settler animation job parts per tribe (SIV_MAX_JOB).
pub const JOB_PARTS: usize = 367;

#[derive(Clone)]
pub struct Rules {
    pub data: GameData,
    pub config: Config,
    /// [tribe][job part][direction] → frame count (0 = absent).
    pub frames: Vec<Vec<[u8; 6]>>,
    /// [tribe] → goods in transport priority order (rank 1 first).
    pub transport_order: Vec<Vec<u8>>,
    /// Hash of all inputs (multiplayer compatibility check).
    pub hash: u64,
    /// Game installation directory (external map scripts).
    pub game_dir: std::path::PathBuf,
    /// `Script/Internal/StartR` (part of the hash).
    pub start_resources_script: Option<Vec<u8>>,
    /// Loaded with the multiplayer settler values (network games; a
    /// co-op campaign mission plays with the single-player ones).
    pub multiplayer: bool,
    /// What the files do not have, originals or changed.
    pub numbers: crate::numbers::Numbers,
    /// The changes these rules were made with ([`Rules::with_changes`]).
    pub changes: wusel_stats::Changes,
    /// With the buildings of somebody who plays the Dark Tribe (`dark/set.rs`).
    pub(crate) dark_houses: bool,
    /// The rules without them, if they differ.
    pub(crate) original: Option<std::sync::Arc<Rules>>,
    /// What `config` says about animals, once somebody has asked.
    pub(crate) animals: std::sync::OnceLock<crate::animals::Known>,
}

pub(crate) fn fnv(h: &mut u64, bytes: &[u8]) {
    *h = wusel_threads::fnv::fnv(*h, bytes);
}

/// Default transport priority, by good name.
const TRANSPORT: [&[&str]; 5] = [
    &[
        "BOARD", "STONE", "LOG", "IRONBAR", "IRONORE", "COAL", "BREAD", "FISH", "MEAT", "FLOUR",
        "GRAIN", "SHEEP", "WATER", "SWORD", "BOW", "ARMOR", "AMMO", "SHOVEL", "HAMMER", "AXE",
        "PICKAXE", "SAW", "ROD", "SCYTHE", "GOLDBAR", "GOLDORE", "WINE", "SULFUR",
    ],
    &[
        "BOARD",
        "STONE",
        "LOG",
        "IRONBAR",
        "IRONORE",
        "COAL",
        "BREAD",
        "FISH",
        "MEAT",
        "FLOUR",
        "GRAIN",
        "PIG",
        "WATER",
        "SWORD",
        "BOW",
        "BATTLEAXE",
        "ARMOR",
        "SHOVEL",
        "HAMMER",
        "AXE",
        "PICKAXE",
        "SAW",
        "ROD",
        "SCYTHE",
        "GOLDBAR",
        "GOLDORE",
        "MEAD",
        "HONEY",
        "SULFUR",
    ],
    &[
        "BOARD",
        "STONE",
        "LOG",
        "IRONBAR",
        "IRONORE",
        "COAL",
        "BREAD",
        "FISH",
        "MEAT",
        "FLOUR",
        "GRAIN",
        "GOAT",
        "WATER",
        "SWORD",
        "BOW",
        "BLOWGUN",
        "ARMOR",
        "GUNPOWDER",
        "SULFUR",
        "SHOVEL",
        "HAMMER",
        "AXE",
        "PICKAXE",
        "SAW",
        "ROD",
        "SCYTHE",
        "GOLDBAR",
        "GOLDORE",
        "TEQUILA",
        "AGAVE",
    ],
    &[],
    &[
        "BOARD",
        "STONE",
        "LOG",
        "IRONBAR",
        "IRONORE",
        "COAL",
        "BREAD",
        "FISH",
        "MEAT",
        "FLOUR",
        "GRAIN",
        "GOOSE",
        "WATER",
        "SWORD",
        "BOW",
        "BACKPACKCATAPULT",
        "ARMOR",
        "EXPLOSIVEARROW",
        "SULFUR",
        "SHOVEL",
        "HAMMER",
        "AXE",
        "PICKAXE",
        "SAW",
        "ROD",
        "SCYTHE",
        "GOLDBAR",
        "GOLDORE",
        "SUNFLOWEROIL",
        "SUNFLOWER",
    ],
];

impl Rules {
    pub fn load(game_dir: &Path, multiplayer: bool) -> anyhow::Result<Rules> {
        let data = GameData::load(&game_dir.join("GameData"), multiplayer)?;
        let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
        for f in [
            "buildingInfo.xml",
            "jobInfo.xml",
            "objectInfo.xml",
            "SettlerValues.xml",
            "SettlerValuesMp.xml",
            "VehicleInfo.xml",
        ] {
            if let Ok(b) = std::fs::read(wusel_formats::install::resolve(&game_dir.join("GameData").join(f))) {
                fnv(&mut hash, &b);
            }
        }
        let mut config = Config::default();
        for f in ["Animals", "Balancing", "Magic", "Transport"] {
            if let Ok(b) = std::fs::read(wusel_formats::install::resolve(&game_dir.join("Config").join(format!("{f}.cfg")))) {
                fnv(&mut hash, &b);
                config.load_str(&String::from_utf8_lossy(&b), &data.names, None);
            }
        }
        let mut frames = Vec::new();
        for tribe in 0..TRIBES {
            let mut t = vec![[0u8; 6]; JOB_PARTS];
            if let Ok(g) = GfxFile::open(&game_dir.join("Gfx"), 20 + tribe as u32) {
                for (job, slot) in t.iter_mut().enumerate().take(g.job_count().min(JOB_PARTS)) {
                    for (d, f) in slot.iter_mut().enumerate() {
                        *f = g.frame_count(job, d).min(255) as u8;
                    }
                }
                for d in ["jil", "dil", "gil"] {
                    if let Ok(b) =
                        std::fs::read(wusel_formats::install::resolve(&game_dir.join("Gfx").join(format!("{}.{d}", 20 + tribe))))
                    {
                        fnv(&mut hash, &b);
                    }
                }
            }
            frames.push(t);
        }
        let names = &data.names;
        let transport_order = TRANSPORT
            .iter()
            .map(|list| {
                list.iter()
                    .map(|g| names.g(&format!("GOOD_{g}")).max(0) as u8)
                    .collect()
            })
            .collect();
        let start_resources_script =
            crate::script::read_script_file(game_dir, "Internal/StartResources.txt");
        if let Some(b) = &start_resources_script {
            fnv(&mut hash, b);
        }
        let mut rules = Rules {
            multiplayer,
            data,
            config,
            frames,
            transport_order,
            hash,
            game_dir: game_dir.to_path_buf(),
            start_resources_script,
            numbers: Default::default(),
            changes: Default::default(),
            dark_houses: false,
            original: None,
            animals: Default::default(),
        };
        // (the game reads these from its files, too, and takes what is written in its program)
        for b in rules.data.buildings.iter_mut().flat_map(|t| t.values_mut()) {
            b.armor = 5;
        }
        let leader = i32::from(crate::military::SQUAD_LEADER);
        for s in rules.data.settlers.iter_mut().flat_map(|t| t.values_mut()).filter(|s| s.id != leader) {
            s.armor = 0;
        }
        // (tables of ours, not part of the hash of the game's files)
        crate::folk::extend(&mut rules);
        Ok(rules)
    }

    pub fn names(&self) -> &Names {
        &self.data.names
    }

    /// Frame count F of a settler animation (direction −1 → 0).
    pub fn frames(&self, tribe: u8, job_part: i32, dir: i32) -> u32 {
        let d = if (0..6).contains(&dir) {
            dir as usize
        } else {
            0
        };
        self.frames
            .get(tribe as usize)
            .and_then(|t| t.get(job_part.max(0) as usize))
            .map_or(1, |f| (f[d].max(f[0])).max(1) as u32)
    }
}
