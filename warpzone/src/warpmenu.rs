//! The warp menu (warpzone-game.md §8): Esc / START in warp mode. The same
//! layout and bindings as in every Warpzone game (`warpzone_kit::warp`),
//! drawn in this game's style over the dimmed game: the game-mode summary
//! on top, a tile per settlement (the player, other humans, computers,
//! idle ones), and the actions with their controller glyphs or keys
//! (`warpzone_kit::input`); Quit is held, with a ring filling up. Its pages
//! stay inside the menu, so nothing leaves the running game by accident:
//! M the mode page (map, mode, tribes, opponents → a new game), G the games
//! to switch to, P the players page (computer control per settlement).
//! A single-player game stands still while it is open.

use wusel_engine::launch::{Launch, QuickMap, quick_tribes};
use wusel_engine::sprite::{Atlas, Batch, SpriteRef};
use wusel_engine::text::{Align, TextRenderer};
use wusel_game::script::Slot;
use wusel_match::setup::{GOODS, MINIMAL, MINIMAL_PLUS, known_goods};
use std::collections::HashMap;
use std::sync::mpsc::Receiver;
use std::time::Instant;
use warpzone_kit::input::{rasterize, Glyph, GlyphStyle, Hints, Key, PadButton, PadFamily};
use warpzone_kit::warp::{self as kw, MenuAction, MenuInput, WarpMenu};

/// What the game does when the menu closes (or a page asks for).
#[derive(Clone, Debug, PartialEq)]
pub enum Outcome {
    Resume,
    /// The game's own single-player set-up (leaves this game).
    FullSetup,
    /// A new single-player game with these settings (the mode page).
    NewGame(Launch),
    /// Start another Warpzone game (catalog id).
    Switch(String),
    /// Back to the game's own main menu.
    Quit,
    /// A line for the player (a guest cannot switch the match's game).
    Notice(String),
    /// Players page: computer control of a settlement (0 = nobody, 1..3).
    /// The menu stays open.
    SetAi { player: u8, level: u8 },
}

/// Who plays a settlement.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Seat {
    /// The player at this machine.
    Me,
    /// Another human (online).
    Human,
    /// A computer player, level 1..3.
    Computer(u8),
    /// Nobody.
    Idle,
}

/// A tile: one settlement.
pub struct Tile {
    pub player: u8,
    pub name: String,
    pub lines: Vec<String>,
    pub seat: Seat,
}

/// AI levels 1..3: the game itself gives computers 1 (easy) or 2 (hard);
/// 3 exists only in its tables (ai.md §1.7).

/// An AI level's name in the player's language.
pub fn level_name(l: u8) -> String {
    tr!(["warp-level-easy", "warp-level-hard", "warp-level-very-hard"][(l.clamp(1, 3) - 1) as usize])
}

#[derive(PartialEq, Eq, Clone, Copy)]
enum Page {
    Main,
    Players,
    Mode,
    /// The games everyone here can play; None while the scan runs.
    Switch,
}

/// A tribe's name (0 Romans, 1 Vikings, 2 Mayans, 3 Dark Tribe, 4 Trojans, then those of Settlers III).
pub(crate) fn tribe_name(t: u8) -> String {
    const NAMES: [&str; 9] = [
        "warp-tribe-romans",
        "warp-tribe-vikings",
        "warp-tribe-mayans",
        "warp-tribe-dark",
        "warp-tribe-trojans",
        "warp-tribe-egyptians",
        "warp-tribe-asians",
        "warp-tribe-amazons",
        "warp-tribe-romans-iii",
    ];
    tr!(NAMES[usize::from(t) % NAMES.len()])
}

fn mode_name(m: u8) -> String {
    tr!(match m {
        1 => "warp-mode-conflict",
        2 => "warp-mode-cooperation",
        3 => "warp-mode-economy",
        5 => "warp-mode-free-settle",
        _ => "warp-mode-custom",
    })
}

/// The mode page: a new free game's settings.
#[derive(Clone, Debug)]
pub struct ModePage {
    maps: Vec<QuickMap>,
    map: usize,
    mode: u8,
    /// Those to choose from, and which one it is.
    tribes: Vec<u8>,
    tribe: usize,
    opponents: usize,
    /// Computer difficulty: false easy, true hard (map slot kinds 2/3).
    hard: bool,
    resources: u8,
    row: usize,
}

/// The mode page's rows: settings, then actions.
const MODE_ROWS: usize = 8;
const ROW_START: usize = 6;
const ROW_SETUP: usize = 7;

/// The place `d` further on among `n`: `round` and round, or no further than the ends.
fn stepped(at: usize, d: i32, n: usize, round: bool) -> usize {
    let (to, n) = (at as i32 + d, n.max(1) as i32);
    (if round { to.rem_euclid(n) } else { to.clamp(0, n - 1) }) as usize
}

impl ModePage {
    /// The page for these maps, starting from the last game's settings.
    pub fn new(maps: Vec<QuickMap>, last: Option<&Launch>) -> ModePage {
        let mut p = ModePage { maps, map: 0, mode: 1, tribes: quick_tribes(), tribe: 0, opponents: 1, hard: true, resources: 2, row: 0 };
        if let Some(l) = last {
            if let Some(i) = p.maps.iter().position(|m| m.path == l.map) {
                p.map = i;
                p.mode = l.mode.unwrap_or(1);
                if let Some(t) = l.tribes.first().and_then(|t| p.tribes.iter().position(|x| x == t)) {
                    p.tribe = t;
                }
                if let Some(s) = &l.slots {
                    p.opponents = s.iter().skip(1).filter(|s| s.kind >= 2).count();
                    p.hard = !s.iter().skip(1).any(|s| s.kind == 2);
                }
                if let Some(r) = l.start_resources {
                    p.resources = r;
                }
            }
        }
        if p.maps.is_empty() {
            return p;
        }
        if p.map == 0 && last.is_none_or(|l| p.maps.first().is_none_or(|m| m.path != l.map)) {
            p.resources = p.maps[0].resources;
        }
        p.fix();
        p
    }

    fn cur(&self) -> Option<&QuickMap> {
        self.maps.get(self.map)
    }

    /// Keep the values valid for the map.
    fn fix(&mut self) {
        let Some(m) = self.cur() else { return };
        let (players, modes) = (m.players, m.modes.clone());
        if !modes.contains(&self.mode) {
            self.mode = modes.first().copied().unwrap_or(1);
        }
        let min = if self.mode == 1 { 1 } else { 0 };
        self.opponents = self.opponents.clamp(min, players.saturating_sub(1).max(min));
        self.resources = known_goods(self.resources);
    }

    /// Left (−1) / right (+1) on the selected row. A press or a click goes `round` and round, left and
    /// right stop at the ends.
    fn change(&mut self, d: i32, round: bool) {
        let Some(m) = self.cur() else { return };
        let step = |v: usize, n: usize| stepped(v, d, n, round);
        match self.row {
            0 => {
                self.map = step(self.map, self.maps.len());
                self.resources = self.maps[self.map].resources;
            }
            1 => {
                let modes = &m.modes;
                let i = modes.iter().position(|x| *x == self.mode).unwrap_or(0);
                self.mode = modes.get(step(i, modes.len())).copied().unwrap_or(1);
            }
            2 if m.fixed_tribe.is_none() => self.tribe = step(self.tribe, self.tribes.len()),
            3 => {
                let min = if self.mode == 1 { 1 } else { 0 };
                let max = m.players.saturating_sub(1).max(min);
                self.opponents = min + step(self.opponents - min, max - min + 1);
            }
            4 => self.hard = stepped(self.hard.into(), d, 2, round) == 1,
            5 => {
                let at = GOODS.iter().position(|n| *n == self.resources).unwrap_or(0);
                self.resources = GOODS[step(at, GOODS.len())];
            }
            _ => {}
        }
        self.fix();
    }

    fn rows(&self) -> Vec<(String, String)> {
        let Some(m) = self.cur() else { return Vec::new() };
        vec![
            (tr!("warp-row-map"), tr!("warp-map-players", name = m.name.as_str(), count = m.players)),
            (tr!("warp-row-mode"), mode_name(self.mode)),
            (
                tr!("warp-row-tribe"),
                match m.fixed_tribe {
                    Some(t) => tr!("warp-tribe-fixed", tribe = &tribe_name(t)),
                    None => tribe_name(self.tribes[self.tribe]),
                },
            ),
            (tr!("warp-row-opponents"), self.opponents.to_string()),
            (tr!("warp-row-computers"), level_name(if self.hard { 2 } else { 1 })),
            (
                tr!("warp-row-resources"),
                tr!(match self.resources {
                    MINIMAL => "warp-resources-minimal",
                    MINIMAL_PLUS => "warp-resources-minimal-plus",
                    0 | 1 => "warp-resources-few",
                    2 => "warp-resources-medium",
                    _ => "warp-resources-many",
                }),
            ),
        ]
    }

    /// The new game: the player in slot 1, the computers after it (each
    /// its own team, all with the player in cooperation), the rest unused.
    pub fn launch(&self, seed: usize) -> Option<Launch> {
        let m = self.cur()?;
        let slots = (0..m.players)
            .map(|i| match i {
                0 => Slot { team: 1, kind: 1 },
                i if i <= self.opponents => Slot {
                    team: if self.mode == 2 { 1 } else { i as u8 + 1 },
                    kind: if self.hard { 3 } else { 2 },
                },
                _ => Slot { team: 0, kind: 0 },
            })
            .collect();
        // (chance gives nobody a tribe of another game)
        let own = wusel_match::GameId::S4.tribes();
        let tribes = (0..m.players)
            .map(|i| if i == 0 { self.tribes[self.tribe] } else { own[(seed / 7 + i * 3) % own.len()] })
            .collect();
        Some(Launch {
            map: m.path.clone(),
            difficulty: 0,
            slots: Some(slots),
            tribes,
            start_resources: Some(self.resources),
            mode: Some(self.mode),
            views: Vec::new(),
            changes: wusel_engine::options::numbers(wusel_match::GameId::S4),
        })
    }
}

pub struct WarpUi {
    menu: WarpMenu,
    tiles: Vec<Tile>,
    page: Page,
    games: Option<Vec<kw::SwitchableGame>>,
    scan: Option<Receiver<(Vec<kw::SwitchableGame>, Vec<bool>)>>,
    /// Per game of `games`: true when an online host cannot take the match
    /// along (the target has no standby on this machine; kit.md: the host's
    /// switch list greys such targets out).
    blocked: Vec<bool>,
    mode: Option<ModePage>,
    mode_scan: Option<Receiver<ModePage>>,
    sel: usize,
    /// Switch page: the first game row shown (the list scrolls).
    scroll: usize,
    /// Online: the other machines' playable lists (host); None offline.
    remote: Option<Vec<Vec<String>>>,
    /// An online match (the mode is chosen in the lobby).
    online: bool,
    /// A guest of an online match: only the host switches.
    guest: bool,
    last_tick: Instant,
    /// Clickable rows of the last frame (window pixels).
    rows: Vec<([f32; 4], Row)>,
    glyphs: HashMap<(String, PadFamily, bool), Option<SpriteRef>>,
    white: Option<SpriteRef>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Row {
    Action(MenuAction),
    Game(usize),
    Tile(usize),
    Mode(usize),
    /// The arrows of a mode row.
    ModeStep(usize, i32),
    Back,
}

impl WarpUi {
    pub fn new(summary: String, tiles: Vec<Tile>) -> WarpUi {
        WarpUi::online(summary, tiles, None, false)
    }

    /// The warp menu of an online match: `remote` the guests' playable
    /// lists (host), `guest` for a guest.
    pub fn online(summary: String, tiles: Vec<Tile>, remote: Option<Vec<Vec<String>>>, guest: bool) -> WarpUi {
        WarpUi {
            online: remote.is_some() || guest,
            remote,
            guest,
            menu: WarpMenu::new(summary),
            tiles,
            page: Page::Main,
            games: None,
            scan: None,
            blocked: Vec::new(),
            mode: None,
            mode_scan: None,
            sel: 0,
            scroll: 0,
            last_tick: Instant::now(),
            rows: Vec::new(),
            glyphs: HashMap::new(),
            white: None,
        }
    }

    /// Who may change who plays a settlement: alone, or the host.
    fn seats_editable(&self) -> bool {
        !self.guest
    }

    fn tile_editable(&self, t: &Tile) -> bool {
        self.seats_editable()
            && match t.seat {
                Seat::Computer(_) => true,
                // online, a settlement without a computer waits for a human
                Seat::Idle => !self.online,
                Seat::Me | Seat::Human => false,
            }
    }

    fn act(&mut self, a: MenuAction) -> Option<Outcome> {
        match a {
            MenuAction::Resume => Some(Outcome::Resume),
            MenuAction::QuitToMenu => Some(Outcome::Quit),
            MenuAction::ChangeMode => {
                self.page = Page::Mode;
                if !self.online && self.mode.is_none() && self.mode_scan.is_none() {
                    // reading the maps' headers takes a moment: a thread
                    let (tx, rx) = std::sync::mpsc::channel();
                    std::thread::spawn(move || {
                        let maps = wusel_formats::install::find()
                            .map(|d| wusel_engine::launch::quick_maps(&d))
                            .unwrap_or_default();
                        let _ = tx.send(ModePage::new(maps, crate::warp::last_launch().as_ref()));
                    });
                    self.mode_scan = Some(rx);
                }
                None
            }
            MenuAction::Players => {
                self.page = Page::Players;
                self.sel = self.tiles.iter().position(|t| self.tile_editable(t)).unwrap_or(0);
                None
            }
            MenuAction::SwitchGame if self.guest => {
                Some(Outcome::Notice(tr!("warp-host-switches")))
            }
            MenuAction::SwitchGame => {
                self.page = Page::Switch;
                self.sel = 0;
                self.scroll = 0;
                if self.games.is_none() && self.scan.is_none() {
                    // the availability scan looks at the disk: a thread
                    let (tx, rx) = std::sync::mpsc::channel();
                    let remote = self.remote.clone();
                    let host = self.online && !self.guest;
                    std::thread::spawn(move || {
                        // libwarpzone knows the current catalog (warp_online)
                        let games = crate::wzlib::switchable(crate::wz::GAME_ID, remote.as_deref()).unwrap_or_else(|| {
                            let catalog = kw::catalog::load();
                            let here = kw::local_availability(&catalog);
                            kw::switchable_games(&here, remote.as_deref().unwrap_or(&[]), crate::wz::GAME_ID)
                        });
                        let blocked = standby_blocked(&games, host, |id| {
                            !cfg!(target_os = "android") && crate::wzlib::supported(id)
                        });
                        let _ = tx.send((games, blocked));
                    });
                    self.scan = Some(rx);
                }
                None
            }
        }
    }

    /// Back from a sub-page; false on the main page.
    fn back(&mut self) -> bool {
        if self.page == Page::Main {
            return false;
        }
        self.page = Page::Main;
        true
    }

    fn pick(&mut self) -> Option<Outcome> {
        let g = self.games.as_ref()?.get(self.sel)?;
        if self.blocked.get(self.sel).copied().unwrap_or(false) {
            return Some(Outcome::Notice(tr!("warp-switch-blocked", game = g.name.as_str())));
        }
        Some(Outcome::Switch(g.id.clone()))
    }

    /// Players page: the next (or previous) control of the selected tile.
    fn cycle_tile(&mut self, i: usize, d: i32, round: bool) -> Option<Outcome> {
        let t = self.tiles.get(i)?;
        if !self.tile_editable(t) {
            return None;
        }
        // alone: nobody → easy → hard → nobody; online the computers
        // only change their level
        let order: &[u8] = if self.online { &[1, 2] } else { &[0, 1, 2] };
        let now = match t.seat {
            Seat::Computer(l) => l,
            _ => 0,
        };
        let at = order.iter().position(|l| *l == now).unwrap_or(0);
        let to = stepped(at, d, order.len(), round);
        if to == at {
            return None;
        }
        let level = order[to];
        let t = &mut self.tiles[i];
        t.seat = if level == 0 { Seat::Idle } else { Seat::Computer(level) };
        t.name = if level == 0 { ktr!("wz-tile-idle") } else { tr!("warp-tile-computer") };
        t.lines.truncate(2);
        if level > 0 {
            t.lines.push(level_name(level));
        }
        Some(Outcome::SetAi { player: t.player, level })
    }

    fn mode_start(&mut self) -> Option<Outcome> {
        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.subsec_nanos() as usize);
        self.mode.as_ref()?.launch(seed).map(Outcome::NewGame)
    }

    /// Mode page: activate a row (Enter / (A) / click).
    fn mode_row(&mut self, row: usize) -> Option<Outcome> {
        if self.online {
            return None;
        }
        match row {
            ROW_START => self.mode_start(),
            ROW_SETUP => Some(Outcome::FullSetup),
            r => {
                if let Some(m) = self.mode.as_mut() {
                    m.row = r;
                    m.change(1, true);
                }
                None
            }
        }
    }

    /// Up / down on a sub-page.
    fn vertical(&mut self, d: i32) {
        match self.page {
            Page::Switch => {
                let n = self.games.as_ref().map_or(0, |g| g.len());
                if n > 0 {
                    self.sel = (self.sel as i32 + d).rem_euclid(n as i32) as usize;
                }
            }
            Page::Players => {
                let n = self.tiles.len();
                if n > 0 {
                    self.sel = (self.sel as i32 + d).rem_euclid(n as i32) as usize;
                }
            }
            Page::Mode => {
                if let Some(m) = self.mode.as_mut() {
                    m.row = (m.row as i32 + d).rem_euclid(MODE_ROWS as i32) as usize;
                }
            }
            Page::Main => {}
        }
    }

    /// Left / right on a sub-page.
    fn horizontal(&mut self, d: i32) -> Option<Outcome> {
        match self.page {
            Page::Players => self.cycle_tile(self.sel, d, false),
            Page::Mode if !self.online => {
                if let Some(m) = self.mode.as_mut() {
                    m.change(d, false);
                }
                None
            }
            _ => None,
        }
    }

    /// Enter / (A) on a sub-page.
    fn confirm(&mut self) -> Option<Outcome> {
        match self.page {
            Page::Switch => self.pick(),
            Page::Players => self.cycle_tile(self.sel, 1, true),
            Page::Mode => {
                let row = self.mode.as_ref()?.row;
                self.mode_row(row)
            }
            Page::Main => None,
        }
    }

    /// A key went down or up.
    pub fn key(&mut self, key: Key, down: bool) -> Option<Outcome> {
        if self.page != Page::Main {
            if !down {
                return None;
            }
            return match key {
                Key::Esc | Key::Backspace => {
                    self.back();
                    None
                }
                Key::Up => {
                    self.vertical(-1);
                    None
                }
                Key::Down => {
                    self.vertical(1);
                    None
                }
                Key::Left => self.horizontal(-1),
                Key::Right => self.horizontal(1),
                Key::Enter | Key::Space => self.confirm(),
                // the mode page's own shortcut to the full set-up
                Key::Char('M') if self.page == Page::Mode && !self.online => Some(Outcome::FullSetup),
                // the main menu's keys switch between the pages
                Key::Char('P') => self.act(MenuAction::Players),
                Key::Char('G') => self.act(MenuAction::SwitchGame),
                Key::Char('M') => self.act(MenuAction::ChangeMode),
                _ => None,
            };
        }
        let a = self.menu.input(MenuInput::Key(key, down))?;
        self.act(a)
    }

    /// A controller button went down or up.
    pub fn button(&mut self, b: PadButton, down: bool) -> Option<Outcome> {
        if self.page != Page::Main {
            if !down {
                return None;
            }
            return match b {
                PadButton::East | PadButton::Menu => {
                    self.back();
                    None
                }
                PadButton::South => self.confirm(),
                PadButton::North if self.page == Page::Mode && !self.online => Some(Outcome::FullSetup),
                PadButton::LeftBumper => self.horizontal(-1),
                PadButton::RightBumper => self.horizontal(1),
                _ => None,
            };
        }
        if b == PadButton::Menu && down {
            return Some(Outcome::Resume);
        }
        let a = self.menu.input(MenuInput::Button(b, down))?;
        self.act(a)
    }

    /// The d-pad moved: up/down (−1/1) through a list.
    pub fn nav(&mut self, d: i32) {
        self.vertical(d);
    }

    /// The d-pad moved left/right (−1/1): change the selected value.
    pub fn nav_x(&mut self, d: i32) -> Option<Outcome> {
        self.horizontal(d)
    }

    /// A click or tap at window pixels.
    pub fn click(&mut self, x: f32, y: f32) -> Option<Outcome> {
        let row = self.rows.iter().rev().find(|(r, _)| wusel_engine::painter::inside(*r, x, y)).map(|r| r.1)?;
        match row {
            Row::Action(a) => self.act(a),
            Row::Game(i) => {
                self.sel = i;
                self.pick()
            }
            Row::Tile(i) => {
                self.sel = i;
                self.cycle_tile(i, 1, true)
            }
            Row::Mode(r) => self.mode_row(r),
            Row::ModeStep(r, d) => {
                if let Some(m) = self.mode.as_mut() {
                    m.row = r;
                    m.change(d, true);
                }
                None
            }
            Row::Back => {
                self.back();
                None
            }
        }
    }

    /// Time passes (held actions, the scans).
    pub fn tick(&mut self) -> Option<Outcome> {
        if let Some(rx) = &self.scan {
            if let Ok((g, b)) = rx.try_recv() {
                self.games = Some(g);
                self.blocked = b;
                self.scan = None;
            }
        }
        if let Some(rx) = &self.mode_scan {
            if let Ok(m) = rx.try_recv() {
                self.mode = Some(m);
                self.mode_scan = None;
            }
        }
        let ms = self.last_tick.elapsed().as_millis() as u32;
        self.last_tick = Instant::now();
        let a = self.menu.input(MenuInput::Tick { ms })?;
        self.act(a)
    }

    fn glyph(
        &mut self,
        dev: &wgpu::Device,
        q: &wgpu::Queue,
        atlas: &mut Atlas,
        g: &Glyph,
        family: PadFamily,
        pressed: bool,
    ) -> Option<SpriteRef> {
        let key = (g.name(), family, pressed);
        *self.glyphs.entry(key).or_insert_with(|| {
            let mut style = GlyphStyle::family(family);
            style.pressed = pressed;
            let img = rasterize(g, 26, &style);
            (img.width > 0 && img.height > 0)
                .then(|| atlas.add(dev, q, img.width, img.height, &img.rgba, [0.0, 0.0]))
        })
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw(
        &mut self,
        hints: Hints,
        text: &mut TextRenderer,
        dev: &wgpu::Device,
        q: &wgpu::Queue,
        atlas: &mut Atlas,
        batch: &mut Batch,
        w: u32,
        h: u32,
    ) {
        let white = *self.white.get_or_insert_with(|| {
            let mut s = atlas.add(dev, q, 3, 3, &[255; 36], [0.0, 0.0]);
            let (cu, cv) = ((s.uv[0] + s.uv[2]) / 2.0, (s.uv[1] + s.uv[3]) / 2.0);
            s.uv = [cu, cv, cu, cv];
            s
        });
        let (w, h) = (w as f32, h as f32);
        let rect = |b: &mut Batch, r: [f32; 4], c: [u8; 4]| b.push_rect(&white, r, c);
        // the game stays visible behind, dimmed
        rect(batch, [0.0, 0.0, w, h], [0, 0, 0, 150]);
        let pw = (w - 40.0).min(820.0);
        let ph = (h - 40.0).min(540.0);
        let (px, py) = ((w - pw) / 2.0, (h - ph) / 2.0);
        rect(batch, [px, py, pw, ph], [20, 16, 10, 235]);
        rect(batch, [px, py, pw, 3.0], [200, 160, 80, 255]);
        rect(batch, [px, py + ph - 3.0, pw, 3.0], [200, 160, 80, 255]);
        self.rows.clear();
        // the game-mode summary: a click opens the mode page
        let sr = [px + 20.0, py + 14.0, pw - 40.0, 34.0];
        let summary = self.menu.summary.clone();
        text.draw(dev, q, atlas, batch, &summary, 0, sr, Align::Center, true, false);
        self.rows.push((sr, Row::Action(MenuAction::ChangeMode)));
        let mut y = py + 60.0;
        let x0 = px + 20.0;
        let iw = pw - 40.0;
        match self.page {
            Page::Main | Page::Players => {
                // a tile per settlement: the player, other humans, computers, idle
                let tw = 180.0;
                let cols = ((iw) / (tw + 10.0)).floor().max(1.0) as usize;
                let th = 74.0;
                let n = self.tiles.len();
                let players_page = self.page == Page::Players;
                for i in 0..n {
                    let (c, r) = (i % cols, i / cols);
                    let x = x0 + c as f32 * (tw + 10.0);
                    let ty = y + r as f32 * (th + 8.0);
                    let editable = players_page && self.tile_editable(&self.tiles[i]);
                    let t = &self.tiles[i];
                    let col = match t.seat {
                        Seat::Me => [80, 66, 30, 235],
                        Seat::Human => [60, 52, 30, 230],
                        Seat::Computer(_) => [40, 44, 52, 230],
                        Seat::Idle => [34, 34, 34, 210],
                    };
                    rect(batch, [x, ty, tw, th], col);
                    if players_page && i == self.sel {
                        let gold = [230, 190, 90, 255];
                        rect(batch, [x - 2.0, ty - 2.0, tw + 4.0, 2.0], gold);
                        rect(batch, [x - 2.0, ty + th, tw + 4.0, 2.0], gold);
                        rect(batch, [x - 2.0, ty, 2.0, th], gold);
                        rect(batch, [x + tw, ty, 2.0, th], gold);
                    }
                    let (name, lines) = (t.name.clone(), t.lines.clone());
                    text.draw(dev, q, atlas, batch, &name, 3, [x + 8.0, ty + 4.0, tw - 16.0, 22.0], Align::Left, true, false);
                    for (j, l) in lines.iter().take(3).enumerate() {
                        let r = [x + 8.0, ty + 26.0 + j as f32 * 15.0, tw - 16.0, 15.0];
                        text.draw(dev, q, atlas, batch, l, 9, r, Align::Left, true, false);
                    }
                    if editable {
                        text.draw(dev, q, atlas, batch, "< >", 9, [x + 8.0, ty + 4.0, tw - 16.0, 22.0], Align::Right, true, false);
                    }
                    if players_page {
                        self.rows.push(([x, ty, tw, th], Row::Tile(i)));
                    }
                }
                let rows_used = n.div_ceil(cols).max(1);
                y += rows_used as f32 * (th + 8.0) + 10.0;
                if players_page {
                    let note = tr!(if self.guest {
                        "warp-players-guest"
                    } else if self.online {
                        "warp-players-online"
                    } else {
                        "warp-players-local"
                    });
                    text.draw(dev, q, atlas, batch, &note, 9, [x0, y, iw, 20.0], Align::Left, true, false);
                    y += 30.0;
                    if self.seats_editable() {
                        let r = [x0, y, 360.0, 30.0];
                        let gx = self.hint_glyph(hints, Glyph::Button(PadButton::South), Key::Enter, dev, q, atlas, batch, r);
                        text.draw(dev, q, atlas, batch, &tr!("warp-change"), 3, [gx, y, 300.0, 30.0], Align::Left, true, false);
                        y += 36.0;
                    }
                    let r = [x0, y, 200.0, 30.0];
                    self.back_row(hints, text, dev, q, atlas, batch, r);
                    return;
                }
                // the actions, in the kit's order and bindings
                let hold = self.menu.hold_progress();
                for b in kw::bindings() {
                    let r = [x0, y, 320.0, 30.0];
                    let held = hold.filter(|h| h.0 == b.action).map(|h| h.1);
                    let gx = self.hint(hints, &b.button, &b.key, held.is_some(), dev, q, atlas, batch, r);
                    if b.hold && gx > r[0] {
                        // the ring around the glyph fills while it is held
                        let c = [r[0] + (gx - 10.0 - r[0]) / 2.0, y + 15.0];
                        ring(batch, &white, c, 19.0, held.unwrap_or(0.0));
                    }
                    let label = if b.hold { tr!("warp-hold", label = &b.text()) } else { b.text() };
                    text.draw(dev, q, atlas, batch, &label, 3, [gx, y, 260.0, 30.0], Align::Left, true, false);
                    self.rows.push((r, Row::Action(b.action)));
                    y += 38.0;
                }
            }
            Page::Mode => {
                text.draw(dev, q, atlas, batch, &tr!("warp-mode-title"), 3, [x0, y, iw, 24.0], Align::Left, true, false);
                y += 32.0;
                if self.online {
                    let note = tr!(if self.guest { "warp-mode-guest" } else { "warp-mode-online" });
                    text.draw(dev, q, atlas, batch, &note, 9, [x0, y, iw, 20.0], Align::Left, true, false);
                    y += 40.0;
                    let r = [x0, y, 200.0, 30.0];
                    self.back_row(hints, text, dev, q, atlas, batch, r);
                    return;
                }
                let Some(m) = self.mode.clone() else {
                    text.draw(dev, q, atlas, batch, &tr!("warp-reading-maps"), 9, [x0, y, iw, 20.0], Align::Left, true, false);
                    return;
                };
                if m.maps.is_empty() {
                    text.draw(dev, q, atlas, batch, &tr!("warp-no-maps"), 9, [x0, y, iw, 20.0], Align::Left, true, false);
                    y += 30.0;
                }
                let fixed_tribe = m.cur().is_some_and(|x| x.fixed_tribe.is_some());
                for (i, (label, value)) in m.rows().into_iter().enumerate() {
                    let arrows = !(i == 2 && fixed_tribe);
                    let r = [x0, y, iw, 30.0];
                    if m.row == i {
                        rect(batch, r, [90, 70, 30, 230]);
                    }
                    text.draw(dev, q, atlas, batch, &label, 4, [x0 + 10.0, y, 240.0, 30.0], Align::Left, true, false);
                    let vx = x0 + 260.0;
                    text.draw(dev, q, atlas, batch, &value, 3, [vx + 24.0, y, iw - 320.0, 30.0], Align::Center, true, false);
                    self.rows.push((r, Row::Mode(i)));
                    if arrows {
                        text.draw(dev, q, atlas, batch, "<", 3, [vx, y, 24.0, 30.0], Align::Center, true, false);
                        text.draw(dev, q, atlas, batch, ">", 3, [x0 + iw - 34.0, y, 24.0, 30.0], Align::Center, true, false);
                        self.rows.push(([vx - 6.0, y, 36.0, 30.0], Row::ModeStep(i, -1)));
                        self.rows.push(([x0 + iw - 46.0, y, 46.0, 30.0], Row::ModeStep(i, 1)));
                    }
                    y += 32.0;
                }
                y += 12.0;
                // actions: start, the full set-up, back
                let r = [x0, y, 380.0, 30.0];
                if m.row == ROW_START {
                    rect(batch, r, [90, 70, 30, 230]);
                }
                let gx = self.hint_glyph(hints, Glyph::Button(PadButton::South), Key::Enter, dev, q, atlas, batch, r);
                text.draw(dev, q, atlas, batch, &tr!("warp-start-new"), 3, [gx, y, 300.0, 30.0], Align::Left, true, false);
                self.rows.push((r, Row::Mode(ROW_START)));
                y += 36.0;
                let r = [x0, y, 380.0, 30.0];
                if m.row == ROW_SETUP {
                    rect(batch, r, [90, 70, 30, 230]);
                }
                let gx = self.hint_glyph(hints, Glyph::Button(PadButton::North), Key::Char('M'), dev, q, atlas, batch, r);
                text.draw(dev, q, atlas, batch, &tr!("warp-full-setup"), 3, [gx, y, 330.0, 30.0], Align::Left, true, false);
                self.rows.push((r, Row::Mode(ROW_SETUP)));
                y += 36.0;
                let r = [x0, y.max(py + ph - 50.0), 200.0, 30.0];
                self.back_row(hints, text, dev, q, atlas, batch, r);
            }
            Page::Switch => {
                text.draw(dev, q, atlas, batch, &ktr!("wz-switch-title"), 3, [x0, y, iw, 24.0], Align::Left, true, false);
                y += 32.0;
                let status = match &self.games {
                    None => Some(tr!("warp-looking")),
                    Some(g) if g.is_empty() => Some(tr!("warp-no-games")),
                    Some(_) => None,
                };
                if let Some(s) = status {
                    text.draw(dev, q, atlas, batch, &s, 9, [x0, y, iw, 20.0], Align::Left, true, false);
                }
                let games = self.games.clone().unwrap_or_default();
                // as many rows as fit above the Back row; the window follows the selection
                let fit = (((py + ph - 60.0 - y) / 30.0).floor() as usize).max(1);
                self.scroll = scroll_window(self.scroll, self.sel, fit, games.len());
                let more_above = self.scroll > 0;
                let more_below = self.scroll + fit < games.len();
                if more_above || more_below {
                    let s = tr!("warp-range", from = self.scroll + 1, to = (self.scroll + fit).min(games.len()), count = games.len());
                    text.draw(dev, q, atlas, batch, &s, 9, [x0, y - 30.0, iw, 24.0], Align::Right, true, false);
                }
                for (i, g) in games.iter().enumerate().skip(self.scroll).take(fit) {
                    let r = [x0, y, iw, 28.0];
                    if i == self.sel {
                        rect(batch, r, [90, 70, 30, 230]);
                    }
                    let blocked = self.blocked.get(i).copied().unwrap_or(false);
                    let mut name = if blocked {
                        tr!("warp-game-blocked", game = g.name.as_str())
                    } else if g.installed {
                        g.name.clone()
                    } else {
                        tr!("warp-game-install", game = g.name.as_str())
                    };
                    if (i == self.scroll && more_above) || (i + 1 == self.scroll + fit && more_below) {
                        name = format!("{name}  …");
                    }
                    let font = if blocked { 9 } else { 4 };
                    text.draw(dev, q, atlas, batch, &name, font, [r[0] + 10.0, r[1], r[2] - 20.0, r[3]], Align::Left, true, false);
                    self.rows.push((r, Row::Game(i)));
                    y += 30.0;
                }
                y += 10.0;
                let r = [x0, y.max(py + ph - 50.0), 200.0, 30.0];
                self.back_row(hints, text, dev, q, atlas, batch, r);
            }
        }
    }

    /// Scroll the switch page's list (mouse wheel): moves the selection along.
    pub fn wheel(&mut self, d: i32) {
        let n = self.games.as_ref().map_or(0, |g| g.len());
        if self.page == Page::Switch && n > 0 {
            // the wheel stops at the ends (the arrows wrap around)
            self.sel = (self.sel as i32 + d).clamp(0, n as i32 - 1) as usize;
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn back_row(
        &mut self,
        hints: Hints,
        text: &mut TextRenderer,
        dev: &wgpu::Device,
        q: &wgpu::Queue,
        atlas: &mut Atlas,
        batch: &mut Batch,
        r: [f32; 4],
    ) {
        let gx = self.hint(hints, &PadButton::East, &Key::Esc, false, dev, q, atlas, batch, r);
        text.draw(dev, q, atlas, batch, &ktr!("wz-ui-hint-back"), 3, [gx, r[1], 160.0, r[3]], Align::Left, true, false);
        self.rows.push((r, Row::Back));
    }

    #[allow(clippy::too_many_arguments)]
    fn hint_glyph(
        &mut self,
        hints: Hints,
        pad: Glyph,
        key: Key,
        dev: &wgpu::Device,
        q: &wgpu::Queue,
        atlas: &mut Atlas,
        batch: &mut Batch,
        r: [f32; 4],
    ) -> f32 {
        let button = match pad {
            Glyph::Button(b) => b,
            _ => PadButton::South,
        };
        self.hint(hints, &button, &key, false, dev, q, atlas, batch, r)
    }

    /// The button's glyph (controller) or keycap (keyboard) at the row's
    /// left; nothing for mouse and touch. Returns where the label starts.
    #[allow(clippy::too_many_arguments)]
    fn hint(
        &mut self,
        hints: Hints,
        button: &PadButton,
        key: &Key,
        pressed: bool,
        dev: &wgpu::Device,
        q: &wgpu::Queue,
        atlas: &mut Atlas,
        batch: &mut Batch,
        r: [f32; 4],
    ) -> f32 {
        let g = match hints {
            Hints::Pad(f) => self.glyph(dev, q, atlas, &Glyph::Button(*button), f, pressed),
            Hints::Keys => self.glyph(dev, q, atlas, &Glyph::Key(key.clone()), PadFamily::default(), pressed),
            Hints::None => None,
        };
        match g {
            Some(s) => {
                let gw = s.size[0];
                let slot = gw.max(26.0);
                batch.push(&s, [r[0] + (slot - gw) / 2.0, r[1] + (r[3] - s.size[1]) / 2.0], [255; 4]);
                r[0] + slot + 12.0
            }
            None => r[0],
        }
    }
}

/// A progress ring of small squares around `c`: the track dim, the part
/// done (0..1, clockwise from the top) bright.
fn ring(batch: &mut Batch, white: &SpriteRef, c: [f32; 2], radius: f32, done: f32) {
    const N: usize = 40;
    let lit = (done.clamp(0.0, 1.0) * N as f32).round() as usize;
    for i in 0..N {
        let a = i as f32 / N as f32 * std::f32::consts::TAU;
        let (x, y) = (c[0] + radius * a.sin(), c[1] - radius * a.cos());
        let col = if i < lit { [240, 200, 90, 255] } else { [120, 110, 90, 120] };
        batch.push_rect(white, [x - 1.6, y - 1.6, 3.2, 3.2], col);
    }
}

/// The first row of a list window of `fit` rows over `n` that shows `sel`,
/// moving as little as possible from `first`.
/// Which switch targets an online host cannot take: those whose game cannot
/// start in standby on this machine (`seamless`). Offline and for guests
/// every target works (a guest that is not seamless switches the classic way
/// into the host's room).
fn standby_blocked(games: &[kw::SwitchableGame], online_host: bool, seamless: impl Fn(&str) -> bool) -> Vec<bool> {
    games.iter().map(|g| online_host && !seamless(&g.id)).collect()
}

fn scroll_window(first: usize, sel: usize, fit: usize, n: usize) -> usize {
    let fit = fit.max(1);
    let mut first = first.min(n.saturating_sub(fit));
    if sel < first {
        first = sel;
    } else if sel >= first + fit {
        first = sel + 1 - fit;
    }
    first
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn map(name: &str, players: usize, modes: &[u8]) -> QuickMap {
        QuickMap { path: PathBuf::from(format!("/m/{name}.map")), name: name.into(), players, modes: modes.to_vec(), resources: 2, fixed_tribe: None }
    }

    #[test]
    fn online_host_refuses_targets_without_standby() {
        crate::test_platform();
        let g = |id: &str| kw::SwitchableGame { id: id.into(), name: id.to_uppercase(), installed: true };
        let games = vec![g("game-a"), g("game-b")];
        let seamless = |id: &str| id == "game-b";
        assert_eq!(standby_blocked(&games, false, seamless), vec![false, false]);
        assert_eq!(standby_blocked(&games, true, seamless), vec![true, false]);

        let mut ui = WarpUi::online(String::new(), Vec::new(), Some(Vec::new()), false);
        ui.games = Some(games.clone());
        ui.blocked = standby_blocked(&games, true, seamless);
        ui.sel = 0;
        assert!(matches!(ui.pick(), Some(Outcome::Notice(_))));
        ui.sel = 1;
        assert!(matches!(ui.pick(), Some(Outcome::Switch(id)) if id == "game-b"));
    }

    #[test]
    fn switch_list_scrolls_to_the_selection() {
        crate::test_platform();
        // 12 games, 8 rows: the window follows the selection both ways
        assert_eq!(scroll_window(0, 7, 8, 12), 0);
        assert_eq!(scroll_window(0, 8, 8, 12), 1);
        assert_eq!(scroll_window(1, 11, 8, 12), 4);
        assert_eq!(scroll_window(4, 5, 8, 12), 4);
        assert_eq!(scroll_window(4, 2, 8, 12), 2);
        // wrapping from the last to the first game
        assert_eq!(scroll_window(4, 0, 8, 12), 0);
        // the list got shorter: no empty rows at the end
        assert_eq!(scroll_window(4, 3, 8, 6), 0);
        assert_eq!(scroll_window(0, 0, 8, 3), 0);
    }

    #[test]
    fn mode_page_builds_a_free_game() {
        crate::test_platform();
        let maps = vec![map("A", 2, &[1]), map("B", 4, &[1, 3])];
        let last = Launch {
            map: PathBuf::from("/m/B.map"),
            difficulty: 0,
            slots: Some(vec![Slot { team: 1, kind: 1 }, Slot { team: 2, kind: 2 }, Slot { team: 3, kind: 2 }, Slot { team: 0, kind: 0 }]),
            tribes: vec![1, 0, 2, 4],
            start_resources: Some(3),
            mode: Some(1),
            views: Vec::new(),
            changes: Default::default(),
        };
        let mut p = ModePage::new(maps, Some(&last));
        assert_eq!((p.map, p.opponents, p.hard, p.tribe, p.resources), (1, 2, false, 1, 3));
        // left and right stop at the ends, a press goes round
        p.row = 3;
        p.change(1, false);
        p.change(1, false);
        assert_eq!(p.opponents, 3);
        p.opponents = 2;
        p.change(1, true);
        assert_eq!(p.opponents, 3);
        p.change(1, true);
        assert_eq!(p.opponents, 1);
        p.row = 4;
        p.change(1, true);
        let l = p.launch(0).unwrap();
        let s = l.slots.unwrap();
        assert_eq!(s[0], Slot { team: 1, kind: 1 });
        assert_eq!(s[1], Slot { team: 2, kind: 3 });
        assert_eq!(s[2], Slot { team: 0, kind: 0 });
        assert_eq!(l.tribes[0], 1);
        // a map with fewer seats keeps the values valid
        p.row = 0;
        p.change(1, true);
        assert_eq!((p.map, p.opponents, p.mode), (0, 1, 1));
    }

    #[test]
    fn players_page_cycles_computers() {
        crate::test_platform();
        let tiles = vec![
            Tile { player: 1, name: "Me".into(), lines: vec!["Romans".into(), "Player 1".into()], seat: Seat::Me },
            Tile { player: 2, name: "Computer".into(), lines: vec!["Vikings".into(), "Player 2".into(), "Hard".into()], seat: Seat::Computer(2) },
            Tile { player: 3, name: "Idle".into(), lines: vec!["Mayans".into(), "Player 3".into()], seat: Seat::Idle },
        ];
        let mut ui = WarpUi::new("x".into(), tiles);
        assert_eq!(ui.key(Key::Char('P'), true), None);
        assert_eq!(ui.sel, 1, "the first changeable settlement is selected");
        assert_eq!(ui.key(Key::Right, true), None, "the last level stays");
        assert_eq!(ui.key(Key::Enter, true), Some(Outcome::SetAi { player: 2, level: 0 }));
        assert_eq!(ui.key(Key::Left, true), None);
        assert_eq!(ui.key(Key::Right, true), Some(Outcome::SetAi { player: 2, level: 1 }));
        assert_eq!(ui.tiles[1].lines.last().map(String::as_str), Some(level_name(1).as_str()));
        ui.sel = 0;
        assert_eq!(ui.key(Key::Enter, true), None, "the player's own settlement stays theirs");
        // Esc goes back to the main page, it does not close the menu
        assert_eq!(ui.key(Key::Esc, true), None);
        assert!(ui.page == Page::Main);
    }

    #[test]
    fn m_opens_the_mode_page_not_the_set_up() {
        crate::test_platform();
        let mut ui = WarpUi::online("Online match".into(), Vec::new(), None, true);
        assert_eq!(ui.key(Key::Char('M'), true), None);
        assert!(ui.page == Page::Mode);
        assert_eq!(ui.key(Key::Enter, true), None, "a guest cannot start anything");
        assert_eq!(ui.key(Key::Esc, true), None);
        assert!(ui.page == Page::Main);
        assert_eq!(ui.key(Key::Esc, true), Some(Outcome::Resume));
    }
}
