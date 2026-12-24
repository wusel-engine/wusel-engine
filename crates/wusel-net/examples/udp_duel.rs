//! Two-process multiplayer test over plain UDP, headless.
//!   udp_duel host <map> [ticks] [port] [option=choice ...]      # prints PORT <n>
//!   udp_duel join <addr:port> [ticks] [war]
//! Both sides run the game to tick `ticks` (default 400) and print the
//! state hash every 32 ticks and at the end; the hashes must match. Each side gives a signal
//! now and then, and both print all of them.
//! With options of the match (as `peace_time=1 peace_axis=1`) both send their
//! soldiers to each other's start every half minute; the guest does with the
//! word `war`, and gives up 200 ticks before the end.

use std::time::{Duration, Instant};
use wusel_formats::map::MapFile;
use wusel_game::entity::{Entity, Kind};
use wusel_game::game::{Command, Game, MS_PER_TICK};
use wusel_game::military::warrior_type;
use wusel_match::signals::Signal;
use wusel_match::{Match, Order};
use wusel_net::lockstep::{GuestSession, HASH_INTERVAL, Host};
use wusel_net::transport::Link;
use wusel_net::udp::{Advert, UdpGuest, UdpHost};

fn rules() -> anyhow::Result<std::sync::Arc<wusel_game::rules::Rules>> {
    let dir = wusel_formats::install::find().ok_or_else(|| anyhow::anyhow!("no game data found"))?;
    Ok(std::sync::Arc::new(wusel_game::rules::Rules::load(&dir, true)?))
}

/// All soldiers of the player go to where the next one began.
fn to_war(g: &Game, player: u8) -> Command {
    let soldier = |e: &&Entity| {
        e.alive && e.owner == player && matches!(&e.kind, Kind::Settler(s) if warrior_type(s.stype) != 0)
    };
    let ids = g.entities.iter().filter(soldier).map(|e| e.id).collect();
    let other = g.players.get(usize::from(player)).unwrap_or(&g.players[0]);
    Command::MoveUnits { player, ids, to: other.start, flags: 0 }
}

/// What a player shows in this tick.
fn shows(player: u8, tick: u32) -> Option<Order> {
    let signal = Signal::ALL[(tick / 50 % 3) as usize];
    (tick % 50 == 10 * u32::from(player)).then_some(Order::Signal { signal, at: [100 + tick as u16 % 50, 100] })
}

/// The signals that came with the last tick.
fn print_signals(m: &Match) {
    for s in m.signals(m.tick() - 1) {
        println!("signal of player {} at tick {}: {:?} {:?}", s.player, s.tick, s.signal, s.at);
    }
}

fn main() -> anyhow::Result<()> {
    env_logger::init();
    let args: Vec<String> = std::env::args().collect();
    let ticks: u32 = args.get(3).map(|s| s.parse()).transpose()?.unwrap_or(400);
    match args.get(1).map(String::as_str) {
        Some("host") => {
            let port: u16 = args.get(4).map(|s| s.parse()).transpose()?.unwrap_or(0);
            let mut t = UdpHost::bind(port, "duel-host", "duel-host-id")?;
            t.set_advert(Some(Advert {
                name: "udp duel".into(),
                map: args[2].clone(),
                game: wusel_match::GameId::S4,
                players: 1,
                max_players: 2,
            }));
            println!("PORT {}", t.local_port());
            for e in t.take_events() {
                eprintln!("{e:?}");
            }
            let map = MapFile::open(std::path::Path::new(&args[2]))?;
            let mut game = Game::from_map(&map, rules()?)?;
            let mut values = Vec::new();
            for option in args.iter().skip(5) {
                let (name, choice) = option.split_once('=').ok_or_else(|| anyhow::anyhow!("{option}?"))?;
                values.push((name.to_owned(), choice.parse()?));
            }
            let war = !values.is_empty();
            if war {
                game.tweaks = wusel_match::options::s4(&values);
                println!("{:?}", game.tweaks.agreed);
            }
            let mut host = Host::new(t, game, 1, vec![2, 3, 4]);
            let mut acc = 0u32;
            let mut last = Instant::now();
            let mut started = false;
            loop {
                host.poll();
                if !started && host.guest_players().is_empty() {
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
                while acc >= MS_PER_TICK && host.can_tick() && host.game.tick() < ticks {
                    acc -= MS_PER_TICK;
                    if war && host.game.tick() % 420 == 100 {
                        let order = to_war(host.game.s4().expect("this game"), 1);
                        host.command(order);
                    }
                    host.tick();
                    print_signals(&host.game);
                    if let Some(order) = shows(1, host.game.tick()) {
                        host.command(order);
                    }
                    if host.game.tick() % HASH_INTERVAL == 0 {
                        println!(
                            "tick {} hash {:016x} delay {} rtt {:?}",
                            host.game.tick(),
                            host.game.state_hash(),
                            host.delay,
                            host.guest_players()
                                .first()
                                .and_then(|(p, _)| wusel_net::transport::Transport::rtt_ms(&host.transport, *p))
                        );
                    }
                }
                if host.game.tick() >= ticks {
                    break;
                }
                std::thread::sleep(Duration::from_millis(5));
            }
            // the guest needs the last bundles; keep the link up a moment
            let end = Instant::now() + Duration::from_secs(3);
            while Instant::now() < end {
                host.poll();
                std::thread::sleep(Duration::from_millis(5));
            }
            println!(
                "final tick {} hash {:016x} desyncs {} resyncs {}",
                host.game.tick(),
                host.game.state_hash(),
                host.desyncs,
                host.resyncs
            );
        }
        Some("join") => {
            let addr: std::net::SocketAddr = args[2].parse()?;
            let identity = format!("duel-guest-{}", std::process::id());
            let t = UdpGuest::connect(addr, "duel-guest", &identity, Duration::from_secs(10))?;
            let host_peer = t.host_peer().expect("connected");
            let mut g = GuestSession::new(t, host_peer, "udp_duel", rules()?);
            let (mut asked, mut gave_up) = (false, false);
            let war = args.get(4).is_some_and(|a| a == "war");
            let deadline = Instant::now() + Duration::from_secs(ticks as u64 * MS_PER_TICK as u64 / 1000 + 60);
            while g.game.as_ref().is_none_or(|gm| gm.tick() < ticks) && Instant::now() < deadline {
                g.poll();
                if let Some(r) = &g.kicked {
                    anyhow::bail!("kicked: {r}");
                }
                if g.game.is_some() && !asked {
                    let p = g.player;
                    g.command(Command::Wander {
                        player: p,
                        on: true,
                    });
                    asked = true;
                }
                while g.game.as_ref().is_some_and(|gm| gm.tick() < ticks) && g.try_tick() {
                    let gm = g.game.as_ref().unwrap();
                    print_signals(gm);
                    if let Some(order) = shows(g.player, gm.tick()) {
                        g.command(order);
                    }
                    let gm = g.game.as_ref().unwrap();
                    let (tick, player) = (gm.tick(), g.player);
                    if war && !gave_up && tick + 200 >= ticks {
                        gave_up = true;
                        println!("gives up at tick {tick}");
                        g.command(Command::GiveUp { player });
                    } else if war && tick % 420 == 100 {
                        let order = to_war(gm.s4().expect("this game"), player);
                        g.command(order);
                    }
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
            let gm = g.game.as_ref().expect("got a game");
            println!(
                "final tick {} hash {:016x} resyncs {} lost {}",
                gm.tick(),
                gm.state_hash(),
                g.resyncs,
                gm.defeated(g.player)
            );
        }
        _ => anyhow::bail!("usage: udp_duel host <map> [ticks] [port] [option=choice ...] | udp_duel join <addr:port> [ticks] [war]"),
    }
    Ok(())
}
