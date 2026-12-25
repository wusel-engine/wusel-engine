// SPDX-License-Identifier: GPL-3.0-or-later

//! Another ground in place of the game's own. (In a file of its own: which
//! folder is used counts for the whole program.) `WUSEL_DATA_S2` names one or
//! more installations; without it this does nothing.

use std::path::PathBuf;
use wusel_formats_s2::{
    resolve,
    terrain::{Landscape, Textures, use_pack},
};

#[test]
fn another_ground() {
    let roots: Vec<PathBuf> = std::env::var_os("WUSEL_DATA_S2").map(|v| std::env::split_paths(&v).filter(|p| p.is_dir()).collect()).unwrap_or_default();
    let pack = std::env::temp_dir().join(format!("wusel-ground-{}", std::process::id()));
    for root in roots {
        _ = std::fs::remove_dir_all(&pack);
        std::fs::create_dir_all(&pack).unwrap();
        use_pack(None);
        let open = |l| Textures::open(&root, l).unwrap().file.picture.pixels;
        let own = Landscape::ALL.map(open);
        assert!(own[0] != own[2]);
        // the last one drawn as the first, a file that is none, and nothing for the third
        let from = resolve(&root, Landscape::ALL[2].texture_file());
        std::fs::copy(from, pack.join("tex5.lbm")).unwrap();
        std::fs::write(pack.join("TEX6.LBM"), b"FORM of nothing").unwrap();
        use_pack(Some(pack.clone()));
        assert!(open(Landscape::ALL[0]) == own[2], "from the pack");
        assert!(open(Landscape::ALL[1]) == own[1], "a broken file changes nothing");
        assert!(open(Landscape::ALL[2]) == own[2]);
        // a pack that is gone meanwhile
        std::fs::remove_dir_all(&pack).unwrap();
        assert!(open(Landscape::ALL[0]) == own[0]);
        use_pack(None);
    }
}
