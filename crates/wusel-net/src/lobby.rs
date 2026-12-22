//! Pre-game lobby: the host waits for players, everybody picks a tribe,
//! then the host starts and all peers begin at tick 0.

use crate::lockstep::Host;
use crate::msg::{LobbySlot, LobbyState, Msg, PROTOCOL, decode, encode};
use crate::transport::{NetEvent, PeerId, Transport};
use wusel_formats::map::MapFile;
use wusel_game::game::Game;
use wusel_game::rules::Rules;
use wusel_game::script::{GameSetup, Slot};
use std::collections::BTreeMap;
use std::sync::Arc;

pub struct HostLobby<T: Transport> {
    pub transport: T,
    pub state: LobbyState,
    /// Peer → (player number, name).
    guests: BTreeMap<PeerId, (u8, String)>,
    pub chat: Vec<(String, String)>,
    pub host_name: String,
    /// A campaign mission (`set_campaign`): its path, for the mission script.
    campaign_map: Option<std::path::PathBuf>,
    /// Rule changes the game starts with (the host's options).
    pub tweaks: wusel_game::game::Tweaks,
}

impl<T: Transport> HostLobby<T> {
    pub fn new(
        transport: T,
        map: &MapFile,
        map_name: &str,
        host_name: &str,
    ) -> wusel_formats::Result<Self> {
        let setup = GameSetup::from_map(map);
        let slots = map
            .players()?
            .iter()
            .enumerate()
            .map(|(i, p)| LobbySlot {
                team: setup.slots.get(i).map_or(0, |s| s.team).max(1),
                ai: 0,
                player: i as u8 + 1,
                name: if i == 0 {
                    host_name.to_string()
                } else {
                    String::new()
                },
                tribe: if p.tribe <= 4 { p.tribe as u8 } else { 0 },
                fixed: p.tribe <= 4,
                partners: Vec::new(),
            })
            .collect();
        Ok(HostLobby {
            transport,
            state: LobbyState {
                map: map_name.to_string(),
                slots,
                resources: setup.start_resources.clamp(1, 3),
                archon: false,
                campaign: false,
                difficulty: 0,
            },
            guests: BTreeMap::new(),
            chat: Vec::new(),
            host_name: host_name.to_string(),
            campaign_map: None,
            tweaks: Default::default(),
        })
    }

    /// Co-op campaign: the mission at `path` with its own script and
    /// computer players; every player shares seat 1 (the player's tribe).
    pub fn set_campaign(&mut self, map: &MapFile, path: &std::path::Path) {
        let setup = GameSetup::from_map(map);
        self.campaign_map = Some(path.to_path_buf());
        self.state.campaign = true;
        self.state.archon = true;
        for (i, s) in self.state.slots.iter_mut().enumerate() {
            s.fixed = true;
            if i == 0 {
                continue;
            }
            match setup.slots.get(i).map_or(0, |s| s.kind) {
                0 => {
                    s.ai = 0;
                    s.name = "—".into();
                }
                _ => {
                    s.ai = 2;
                    s.name = "Computer".into();
                }
            }
        }
        self.refresh();
    }

    /// Whether `path` is a campaign mission (in `Map/Campaign`).
    pub fn is_campaign_map(path: &std::path::Path) -> bool {
        path.parent()
            .and_then(|p| p.file_name())
            .is_some_and(|n| n.eq_ignore_ascii_case("campaign"))
    }

    /// Names on the human seats from the host and the guests (first one
    /// = the seat's name, the rest its partners).
    fn refresh(&mut self) {
        for s in self.state.slots.iter_mut() {
            if s.ai > 0 || (self.state.campaign && s.player != 1) {
                continue;
            }
            let mut names: Vec<String> = Vec::new();
            if s.player == 1 {
                names.push(self.host_name.clone());
            }
            names.extend(
                self.guests
                    .values()
                    .filter(|g| g.0 == s.player)
                    .map(|g| g.1.clone()),
            );
            let mut it = names.into_iter();
            s.name = it.next().unwrap_or_default();
            s.partners = it.collect();
        }
    }

    fn occupants(&self, player: u8) -> usize {
        (player == 1) as usize + self.guests.values().filter(|g| g.0 == player).count()
    }

    /// The seat a new player gets: a free one, else (archon) the human
    /// seat with the fewest players.
    fn seat_for_new(&self) -> Option<u8> {
        if self.state.campaign {
            return Some(1);
        }
        if let Some(s) = self
            .state
            .slots
            .iter()
            .find(|s| s.ai == 0 && s.name.is_empty())
        {
            return Some(s.player);
        }
        if !self.state.archon {
            return None;
        }
        self.state
            .slots
            .iter()
            .filter(|s| s.ai == 0 && !s.name.is_empty())
            .map(|s| s.player)
            .min_by_key(|&p| (self.occupants(p), p))
    }

    /// Tell a guest its seat (the lobby highlights it, tribe choice).
    fn tell_seat(&mut self, peer: PeerId, player: u8) {
        let m = encode(&Msg::Welcome {
            player,
            texture_set: 0,
            member: 0,
        });
        self.transport.send(peer, true, &m);
    }

    /// Move a guest to seat `player`: a free human seat, or in archon mode
    /// one somebody plays already.
    fn move_guest(&mut self, peer: PeerId, player: u8) {
        if self.state.campaign {
            return;
        }
        let Some(slot) = self.state.slots.iter().find(|s| s.player == player) else {
            return;
        };
        if slot.ai > 0 || (self.occupants(player) > 0 && !self.state.archon) {
            return;
        }
        if let Some(g) = self.guests.get_mut(&peer) {
            g.0 = player;
        }
        self.refresh();
        self.tell_seat(peer, player);
        self.publish();
    }

    /// Host: archon mode on or off (a campaign always shares seat 1).
    pub fn set_archon(&mut self, on: bool) {
        self.state.archon = on || self.state.campaign;
        self.publish();
    }

    /// Host: campaign difficulty 0 easy, 1 hard.
    pub fn set_difficulty(&mut self, d: u8) {
        self.state.difficulty = d.min(1);
        self.publish();
    }

    fn broadcast(&mut self, m: &Msg) {
        let bytes = encode(m);
        let peers: Vec<PeerId> = self.guests.keys().copied().collect();
        for p in peers {
            self.transport.send(p, true, &bytes);
        }
    }

    fn publish(&mut self) {
        let m = Msg::Lobby(self.state.clone());
        self.broadcast(&m);
    }

    pub fn set_tribe(&mut self, player: u8, tribe: u8) {
        if let Some(s) = self
            .state
            .slots
            .iter_mut()
            .find(|s| s.player == player && !s.fixed)
        {
            s.tribe = tribe.min(4);
        }
        self.publish();
    }

    /// Host: put `player` into team `team` (1..N).
    pub fn set_team(&mut self, player: u8, team: u8) {
        let n = self.state.slots.len() as u8;
        if let Some(s) = self.state.slots.iter_mut().find(|s| s.player == player) {
            s.team = team.clamp(1, n.max(1));
        }
        self.publish();
    }

    /// Host: cycle a seat nobody plays through open → computer easy →
    /// normal → hard → open.
    pub fn cycle_ai(&mut self, player: u8) {
        if self.state.campaign {
            return;
        }
        if let Some(s) = self.state.slots.iter_mut().find(|s| s.player == player) {
            if !s.name.is_empty() && s.ai == 0 {
                return; // a human sits here
            }
            s.ai = (s.ai + 1) % 4;
            s.name = match s.ai {
                0 => String::new(),
                l => format!("Computer ({})", ["easy", "normal", "hard"][l as usize - 1]),
            };
        }
        self.publish();
    }

    /// Host: start resources 1 few, 2 medium, 3 many.
    pub fn set_resources(&mut self, level: u8) {
        self.state.resources = level.clamp(1, 3);
        self.publish();
    }

    pub fn say(&mut self, text: &str) {
        if !self.transport.chat_allowed() {
            return;
        }
        let from = self.host_name.clone();
        self.chat.push((from.clone(), text.to_string()));
        self.broadcast(&Msg::Chat {
            from,
            text: text.to_string(),
        });
    }

    /// Handle traffic; `name_of` gives a peer's display name.
    pub fn poll(&mut self, name_of: impl Fn(&T, PeerId) -> Option<String>) {
        for ev in self.transport.poll() {
            match ev {
                NetEvent::PeerJoined(peer) => {
                    let name =
                        name_of(&self.transport, peer).unwrap_or_else(|| format!("player {peer}"));
                    match self.seat_for_new() {
                        Some(player) => {
                            self.guests.insert(peer, (player, name));
                            self.refresh();
                            self.tell_seat(peer, player);
                        }
                        None => {
                            self.transport.send(
                                peer,
                                true,
                                &encode(&Msg::Kicked {
                                    reason: "the game is full".into(),
                                }),
                            );
                            continue;
                        }
                    }
                    self.publish();
                }
                NetEvent::PeerLeft(peer) => {
                    if self.guests.remove(&peer).is_some() {
                        self.refresh();
                        self.publish();
                    }
                }
                NetEvent::Data { peer, data } => {
                    let Some(player) = self.guests.get(&peer).map(|g| g.0) else {
                        continue;
                    };
                    match decode(&data) {
                        Some(Msg::Hello { protocol, .. }) if protocol != PROTOCOL => {
                            self.transport.send(
                                peer,
                                true,
                                &encode(&Msg::Kicked {
                                    reason: format!("protocol {protocol} != {PROTOCOL}"),
                                }),
                            );
                        }
                        Some(Msg::SetTribe { tribe }) => self.set_tribe(player, tribe),
                        Some(Msg::SetSeat { player }) => self.move_guest(peer, player),
                        Some(Msg::Chat { text, .. }) if self.transport.chat_allowed() => {
                            let from = self.guests.get(&peer).map(|g| g.1.clone()).unwrap_or_default();
                            self.chat.push((from.clone(), text.clone()));
                            self.broadcast(&Msg::Chat { from, text });
                        }
                        _ => {}
                    }
                }
            }
        }
    }

    /// Start the game: build it with the chosen tribes and hand every guest
    /// its player number and the initial state.
    pub fn start(
        self,
        map: &MapFile,
        rules: Arc<Rules>,
        texture_set: u8,
    ) -> wusel_formats::Result<Host<T>> {
        if let Some(path) = self.campaign_map.clone() {
            return self.start_campaign(map, &path, rules, texture_set);
        }
        let mut setup = GameSetup::from_map(map);
        setup.tribes = self.state.slots.iter().map(|s| s.tribe).collect();
        setup.start_resources = self.state.resources;
        // empty seats are closed: no settlement nobody plays
        setup.slots = self
            .state
            .slots
            .iter()
            .map(|s| match (s.name.is_empty(), s.ai) {
                (true, _) => Slot { team: 0, kind: 0 },
                (false, 0) => Slot {
                    team: s.team,
                    kind: 1,
                },
                (false, _) => Slot {
                    team: s.team,
                    kind: 2,
                },
            })
            .collect();
        let mut game = Game::from_map_with(map, rules, setup)?;
        game.tweaks = self.tweaks;
        for s in self.state.slots.iter().filter(|s| s.ai > 0) {
            game.set_ai(s.player, s.ai);
        }
        let free = Vec::new();
        let mut host = Host::new(self.transport, game, 1, free);
        host.texture_set = texture_set;
        host.archon = self.state.archon;
        for (peer, (player, _)) in self.guests {
            host.add_guest(peer, player);
        }
        Ok(host)
    }

    /// A campaign mission as in single player (its script, its computer
    /// players, the chosen difficulty), all players on seat 1.
    fn start_campaign(
        self,
        map: &MapFile,
        path: &std::path::Path,
        rules: Arc<Rules>,
        texture_set: u8,
    ) -> wusel_formats::Result<Host<T>> {
        let mut setup = GameSetup::for_map_path(map, path, &rules.game_dir);
        setup.campaign = true;
        setup.difficulty = self.state.difficulty;
        if self.state.difficulty > 0 {
            // hard computer players are type 3 (as in single player)
            for s in setup.slots.iter_mut().filter(|s| s.kind == 2) {
                s.kind = 3;
            }
        }
        let mut game = Game::from_map_with(map, rules, setup)?;
        game.tweaks = self.tweaks;
        let mut host = Host::new(self.transport, game, 1, Vec::new());
        host.texture_set = texture_set;
        host.archon = true;
        for (peer, _) in self.guests {
            host.add_guest(peer, 1);
        }
        Ok(host)
    }
}
