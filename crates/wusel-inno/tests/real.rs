// SPDX-License-Identifier: GPL-3.0-or-later

//! Setups of the player's: `WUSEL_SETUPS=<folder>`. Without it there is nothing to test.

use wusel_inno::Setup;

#[test]
fn setups_of_games() {
    let Some(folder) = std::env::var_os("WUSEL_SETUPS") else { return };
    let mut setups = 0;
    for path in std::fs::read_dir(folder).unwrap().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("exe"))) {
        let s = Setup::open(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        assert_eq!(s.missing(), None);
        let mut unpack = s.unpack();
        for f in s.files() {
            let n = std::io::copy(&mut unpack.file(f), &mut std::io::sink()).unwrap_or_else(|e| panic!("{}: {e}", f.name));
            assert_eq!(n, f.bytes, "{}", f.name);
        }
        setups += 1;
        println!("{} {}: {} files", s.name, s.version, s.files().len());
    }
    assert!(setups > 0);
}
