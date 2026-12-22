//! Two-process multiplayer test over warpzone, headless.
//!   WARPZONE_SERVER=http://127.0.0.1:2998 WARPZONE_HOME=out/a duel host <map> <seconds>
//!   WARPZONE_SERVER=…                     WARPZONE_HOME=out/b duel join <CODE> <seconds>
//! Both sides print the state hash every 32 ticks; they must match.

use wusel_formats::map::MapFile;
use wusel_game::game::{Command, Game, MS_PER_TICK};
use wusel_net::lockstep::{GuestSession, HASH_INTERVAL, Host};
use wusel_net::transport::{NetEvent, Transport};
use wusel_warpzone::wz::WzTransport;
use std::time::{Duration, Instant};
use warpzone_core::client::{Event, HostOptions};
use warpzone_protocol::api::{Entry, Visibility};

fn login(t: &mut WzTransport, name: &str) {
    loop {
        t.poll();
        for e in t.lobby_events.drain(..) {
            match e {
                Event::LoggedIn {
                    account: Some(a), ..
                } => {
                    eprintln!("logged in as {}", a.username);
                    return;
                }
                Event::LoggedIn { account: None, .. } => t
                    .client
                    .register(&format!("{name}{}", std::process::id() % 10000)),
                Event::Registered(a) => {
                    eprintln!("registered {}", a.username);
                    return;
                }
                Event::Error { message, .. } => {
                    eprintln!("error: {message}");
                    t.client.register(&format!(
                        "{name}{}",
                        Instant::now().elapsed().as_nanos() % 100000
                    ));
                }
                _ => {}
            }
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn main() -> anyhow::Result<()> {
    env_logger::init();
    let args: Vec<String> = std::env::args().collect();
    let secs: u64 = args.get(3).map(|s| s.parse()).transpose()?.unwrap_or(30);
    let mut t = WzTransport::new("0.1.0")?;
    let deadline = Instant::now() + Duration::from_secs(secs);
    match args.get(1).map(String::as_str) {
        Some("host") => {
            login(&mut t, "hostplayer");
            t.client.host(HostOptions {
                max_players: 4,
                visibility: Visibility::Unlisted,
                entry: Entry::Code,
                ..Default::default()
            });
            let map = MapFile::open(std::path::Path::new(&args[2]))?;
            let game = Game::from_map(
                &map,
                std::sync::Arc::new(wusel_game::rules::Rules::load(
                    &wusel_formats::install::find().unwrap(),
                    true,
                )?),
            )?;
            let mut host = Host::new(t, game, 1, vec![2, 3, 4]);
            let mut acc = 0u32;
            let mut last = Instant::now();
            let mut started = false;
            while Instant::now() < deadline {
                host.poll();
                for e in host.transport.lobby_events.drain(..) {
                    if let Event::RoomHosted { code, .. } = e {
                        println!("CODE {}", code.unwrap_or_default());
                    }
                }
                if host.guest_players().is_empty() {
                    std::thread::sleep(Duration::from_millis(10));
                    last = Instant::now();
                    continue;
                }
                if !started {
                    host.command(Command::Wander {
                        player: 1,
                        on: true,
                    });
                    started = true;
                }
                acc += last.elapsed().as_millis() as u32;
                last = Instant::now();
                while acc >= MS_PER_TICK && host.can_tick() {
                    acc -= MS_PER_TICK;
                    host.tick();
                    if host.game.tick() % HASH_INTERVAL == 0 {
                        println!(
                            "tick {} hash {:016x} delay {} desyncs {}",
                            host.game.tick(),
                            host.game.state_hash(),
                            host.delay,
                            host.desyncs
                        );
                    }
                }
                std::thread::sleep(Duration::from_millis(5));
            }
        }
        Some("join") => {
            login(&mut t, "guestplayer");
            t.client.join_code(&args[2]);
            // wait for the host to appear as a peer
            let host_peer = loop {
                let evs = t.poll();
                if let Some(p) = evs.iter().find_map(|e| {
                    if let NetEvent::PeerJoined(p) = e {
                        Some(p.clone())
                    } else {
                        None
                    }
                }) {
                    break p;
                }
                for e in t.lobby_events.drain(..) {
                    eprintln!("lobby: {e:?}");
                }
                std::thread::sleep(Duration::from_millis(10));
            };
            let rules = std::sync::Arc::new(wusel_game::rules::Rules::load(
                &wusel_formats::install::find().unwrap(),
                true,
            )?);
            let mut g = GuestSession::new(t, host_peer, "0.1.0", rules);
            let mut asked = false;
            while Instant::now() < deadline {
                g.poll();
                if g.game.is_some() && !asked {
                    let p = g.player;
                    g.command(Command::Wander {
                        player: p,
                        on: true,
                    });
                    asked = true;
                }
                while g.try_tick() {
                    let gm = g.game.as_ref().unwrap();
                    if gm.tick() % HASH_INTERVAL == 0 {
                        println!(
                            "tick {} hash {:016x} (player {})",
                            gm.tick(),
                            gm.state_hash(),
                            g.player
                        );
                    }
                }
                std::thread::sleep(Duration::from_millis(5));
            }
        }
        _ => anyhow::bail!("usage: duel host <map> [secs] | duel join <code> [secs]"),
    }
    Ok(())
}
