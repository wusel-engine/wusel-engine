//! A running game started again by the Warpzone launcher (Android: the
//! activity is `singleTask`, so the launcher's new intent arrives in
//! `onNewIntent`, integration.md §4 "Android"). It restarts into the
//! launcher's arguments when they ask for something (a room, warp mode,
//! `--warpzone-players` after a player switch) or when the launcher's player
//! key is not ours: the client and the account list were made with the old
//! key. A plain "bring to front" with the same player keeps the game.
#![cfg_attr(not(target_os = "android"), allow(dead_code))]

/// `args`: the new `warpzone.args`; `identity`: the new `warpzone.identity`
/// (hex seed); `current`: the identity file's content.
pub fn needs_restart(args: &[String], identity: Option<&str>, current: Option<&str>) -> bool {
    // `--warpzone-vanilla` alone is the mode we run in: `MainActivity`
    // restarts by itself when the mode changes
    if args.iter().any(|a| a != "--warpzone-vanilla") {
        return true;
    }
    let Some(new) = identity.map(str::trim).filter(|h| h.len() == 64 && h.bytes().all(|b| b.is_ascii_hexdigit()))
    else {
        return false;
    };
    !current.is_some_and(|c| c.trim().eq_ignore_ascii_case(new))
}

#[cfg(test)]
mod tests {
    use super::needs_restart;

    #[test]
    fn rule() {
        let k1 = "ab".repeat(32);
        let k2 = "cd".repeat(32);
        let a = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        // brought to front, same player: keep the running game
        assert!(!needs_restart(&[], Some(&k1), Some(&k1)));
        assert!(!needs_restart(&[], Some(&k1.to_uppercase()), Some(&format!("{k1}\n"))));
        assert!(!needs_restart(&[], None, Some(&k1)));
        // another player picked in the launcher
        assert!(needs_restart(&[], Some(&k2), Some(&k1)));
        assert!(needs_restart(&[], Some(&k2), None));
        assert!(needs_restart(&a(&["--warpzone-players", "primary"]), Some(&k1), Some(&k1)));
        // a room or warp mode
        assert!(needs_restart(&a(&["--warpzone-join", "r1"]), None, Some(&k1)));
        assert!(needs_restart(&a(&["--warpzone-warp"]), None, None));
        // Vanilla again while in vanilla mode (a mode change restarts in Java)
        assert!(!needs_restart(&a(&["--warpzone-vanilla"]), Some(&k1), Some(&k1)));
        assert!(needs_restart(&a(&["--warpzone-vanilla", "--warpzone-join", "r1"]), None, Some(&k1)));
        // no usable key: nothing to adopt
        assert!(!needs_restart(&[], Some("xyz"), Some(&k1)));
    }
}
