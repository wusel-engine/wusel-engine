//! (Only while trying things out.) `WUSEL_TRIAL3="boards=250,think=40"`: other numbers for the
//! computer players of level 3.
use super::PlayerAi;
use std::sync::OnceLock;

pub(super) fn trial(pa: &PlayerAi, key: &str, usual: i32) -> i32 {
    static TABLE: OnceLock<Vec<(u8, String, i32)>> = OnceLock::new();
    let table = TABLE.get_or_init(|| {
        let mut v = Vec::new();
        for level in 1..=3u8 {
            let Ok(text) = std::env::var(format!("WUSEL_TRIAL{level}")) else { continue };
            for (k, n) in text.split(',').filter_map(|x| x.split_once('=')) {
                v.push((level, k.trim().to_owned(), n.trim().parse().expect("a number")));
            }
        }
        v
    });
    if table.is_empty() {
        return usual;
    }
    table.iter().find(|x| x.0 == pa.level && x.1 == key).map_or(usual, |x| x.2)
}
