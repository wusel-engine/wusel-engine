//! The Warpzone launcher's arguments: what to join or host at start.

use wusel_engine::menu::LaunchIntent;

/// The launcher's request from the arguments (`--warpzone-join <room>`,
/// `--warpzone-host`, `--warpzone-code <CODE>`, invite links, and the
/// `WARPZONE_JOIN`/`WARPZONE_HOST` variables).
pub fn launch_intent(args: &[String]) -> Option<LaunchIntent> {
    let code = args
        .iter()
        .position(|a| a == "--warpzone-code")
        .and_then(|i| args.get(i + 1).cloned())
        .or_else(|| {
            args.iter()
                .find_map(|a| a.strip_prefix("--warpzone-code=").map(str::to_string))
        });
    // the kit adds a hand-off's room (a switch from another game): host a
    // new room (`"host": true`) or join the host's (`false`); an empty room
    // id is a seamless switch, whose room comes later (online_warp.rs)
    let w = warpzone_kit::warp::WarpLaunch::from_args(args);
    let handoff_room = w.handoff.as_ref().and_then(|h| h.room.clone());
    let handoff_host = handoff_room.as_ref().is_some_and(|r| r.host);
    let code = code.or_else(|| {
        let path = w.handoff_path.as_ref()?;
        let v: serde_json::Value = serde_json::from_slice(&std::fs::read(path).ok()?).ok()?;
        v["room"]["code"].as_str().filter(|c| !c.is_empty()).map(str::to_string)
    });
    let i = w.intent;
    let spectate = i.spectate;
    let join = |t| Some(if spectate { LaunchIntent::Watch(t) } else { LaunchIntent::Join(t) });
    if let Some(room) = i.join.filter(|r| !r.is_empty()) {
        // a code room: the launcher passes its code with the room
        if let Some(c) = code {
            return join(wusel_engine::online::Target::Code(c.to_ascii_uppercase()));
        }
        return join(wusel_engine::online::Target::Room {
            id: room,
            secret: i.secret,
        });
    }
    if let Some(c) = code {
        return join(wusel_engine::online::Target::Code(c.to_ascii_uppercase()));
    }
    (i.host || handoff_host).then_some(LaunchIntent::Host)
}


#[cfg(test)]
mod tests {
    use super::*;
    use wusel_engine::online::Target;

    fn a(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn launcher_arguments() {
        crate::test_platform();
        assert!(matches!(
            launch_intent(&a(&["--warpzone-join", "k3x9q2m7ab"])),
            Some(LaunchIntent::Join(Target::Room { id, secret: None })) if id == "k3x9q2m7ab"
        ));
        assert!(matches!(
            launch_intent(&a(&["warpzone://join/ab12cd#s3"])),
            Some(LaunchIntent::Join(Target::Room { id, secret: Some(s) })) if id == "ab12cd" && s == "s3"
        ));
        assert!(matches!(
            launch_intent(&a(&["--warpzone-join", "ab12cd", "--warpzone-code", "k7qm3x"])),
            Some(LaunchIntent::Join(Target::Code(c))) if c == "K7QM3X"
        ));
        assert!(matches!(launch_intent(&a(&["--warpzone-host"])), Some(LaunchIntent::Host)));
        assert!(launch_intent(&a(&["some.map"])).is_none());
    }

    /// A switch from another game: the hand-off's room says host or join.
    #[test]
    fn handoff_room_intent() {
        crate::test_platform();
        let dir = std::env::temp_dir().join(format!("s4-handoff-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let intent = |room: &str| {
            let f = dir.join("h.json");
            let h = format!(r#"{{"from":"jk2","to":"wusel-engine","players":[{{"account":"primary","device":"keyboard","seat":0}}],"room":{room},"created":1}}"#);
            std::fs::write(&f, h).unwrap();
            let args = vec!["--warpzone-warp".to_string(), "--warpzone-handoff".into(), f.display().to_string()];
            launch_intent(&args)
        };
        assert!(matches!(intent(r#"{"id":"","host":true}"#), Some(LaunchIntent::Host)));
        assert!(matches!(
            intent(r#"{"id":"r00m","host":false}"#),
            Some(LaunchIntent::Join(wusel_engine::online::Target::Room { id, .. })) if id == "r00m"
        ));
        assert!(matches!(
            intent(r#"{"id":"r00m","host":false,"code":"ab12cd"}"#),
            Some(LaunchIntent::Join(wusel_engine::online::Target::Code(c))) if c == "AB12CD"
        ));
        // a seamless switch's guest: the room comes later
        assert!(intent(r#"{"id":"","host":false}"#).is_none());
        assert!(intent("null").is_none());
        std::fs::remove_dir_all(&dir).ok();
    }
}

