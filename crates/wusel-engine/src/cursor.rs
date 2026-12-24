//! In-game mouse cursors: the cursor resources of the user's own
//! `S4_Main.exe`, chosen from the mode and the selection; and the pointers
//! of the other games over their menus.

use std::collections::HashMap;

use wusel_game::entity::Kind;
use wusel_match::GameId;
use winit::event_loop::ActiveEventLoop;
use winit::window::{CustomCursor, Window};

use crate::scene::Scene;

/// Group-cursor resource ids.
pub mod res {
    pub const ARROW: u16 = 101;
    pub const SCROLL: u16 = 102;
    pub const BUILD: u16 = 110;
    pub const TRADE_DEST: u16 = 113;
    pub const SPLIT: u16 = 114;
    pub const WORK_AREA: u16 = 120;
    pub const MOVE: u16 = 121;
    pub const GARDENER: u16 = 122;
    pub const GEOLOGIST: u16 = 124;
    pub const PRIEST: u16 = 126;
    pub const SWORD: u16 = 128;
    pub const PATROL: u16 = 130;
    pub const PIONEER: u16 = 132;
    pub const SABOTEUR: u16 = 135;
    pub const THIEF: u16 = 139;
    pub const PAUSED: u16 = 143;
    pub const CART: u16 = 144;
    pub const WINDOW: u16 = 146;
    pub const ALL: [u16; 18] = [
        ARROW, SCROLL, BUILD, TRADE_DEST, SPLIT, WORK_AREA, MOVE, GARDENER, GEOLOGIST, PRIEST,
        SWORD, PATROL, PIONEER, SABOTEUR, THIEF, PAUSED, CART, WINDOW,
    ];
}

/// Modifier keys and pointer state for the choice.
#[derive(Default, Clone, Copy)]
pub struct Input {
    pub shift: bool,
    pub ctrl: bool,
    pub alt: bool,
    pub scrolling: bool,
}

#[derive(Default)]
pub struct Cursors {
    loaded: HashMap<u16, CustomCursor>,
    /// The one each of the other games has, once it was asked for.
    of_games: HashMap<GameId, Option<CustomCursor>>,
    shown: Option<Shown>,
}

/// What the pointer looks like.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Shown {
    /// One of Settlers IV, by its number in [`res`].
    Four(u16),
    /// That of another game.
    Of(GameId),
}

impl Cursors {
    /// Load the cursors from the game's exe (none if it has none).
    pub fn load(el: &ActiveEventLoop) -> Self {
        let mut c = Cursors::default();
        if cfg!(target_os = "android") {
            return c;
        }
        let Some(exe) = wusel_formats::install::find().and_then(|d| wusel_formats::install::exe_path(&d))
        else {
            return c;
        };
        // the History Edition keeps them in the exe, the Gold Edition in
        // GfxEngine.dll beside it (same resource ids)
        let files: Vec<Vec<u8>> = [Some(exe.clone()), exe.parent().and_then(|d| wusel_formats::text::find_ci(d, "GfxEngine.dll"))]
            .into_iter()
            .flatten()
            .filter_map(|p| std::fs::read(p).ok())
            .collect();
        let Some(pe) = files
            .iter()
            .filter_map(|b| wusel_formats::exe::Pe::parse(b).ok())
            .find(|pe| pe.cursor(res::ARROW as u32).is_some())
        else {
            return c;
        };
        for id in res::ALL {
            let Some(cur) = pe.cursor(id as u32) else { continue };
            match CustomCursor::from_rgba(
                cur.rgba,
                cur.width,
                cur.height,
                cur.hotspot.0.min(cur.width - 1),
                cur.hotspot.1.min(cur.height - 1),
            ) {
                Ok(src) => {
                    c.loaded.insert(id, el.create_custom_cursor(src));
                }
                Err(e) => log::warn!("cursor {id}: {e}"),
            }
        }
        log::info!("{} cursors from the game's exe", c.loaded.len());
        c
    }

    /// Reads the pointer of this game, if nobody has yet. It is drawn twice as large on screens
    /// with very small pixels.
    fn read(&mut self, el: &ActiveEventLoop, game: GameId, fine: bool) {
        self.of_games.entry(game).or_insert_with(|| {
            let p = wusel_skin_original::pointer(game, &wusel_match::files::folder(game)?)?;
            let by = if fine { 2 } else { 1 };
            let image = if fine { wusel_skin_original::art::twice(&p.image) } else { p.image };
            let small = |n: u32| n.try_into().unwrap_or(u16::MAX);
            CustomCursor::from_rgba(image.rgba, small(image.w), small(image.h), small(p.at.0 * by), small(p.at.1 * by))
                .inspect_err(|e| log::warn!("the pointer of {game:?}: {e}"))
                .ok()
                .map(|source| el.create_custom_cursor(source))
        });
    }

    /// Show this one (the system's arrow when it is missing).
    pub fn show(&mut self, window: &Window, el: &ActiveEventLoop, wanted: Option<Shown>) {
        if self.shown == wanted {
            return;
        }
        self.shown = wanted;
        if let Some(Shown::Of(game)) = wanted {
            self.read(el, game, window.inner_size().height >= 1600);
        }
        let there = wanted.and_then(|w| match w {
            Shown::Four(id) => self.loaded.get(&id),
            Shown::Of(game) => self.of_games.get(&game)?.as_ref(),
        });
        match there {
            Some(c) => window.set_cursor(c.clone()),
            None => window.set_cursor(winit::window::CursorIcon::Default),
        }
    }
}

/// The cursor for the scene's state.
pub fn choose(scene: &Scene, input: Input) -> u16 {
    use res::*;
    let ui = &scene.ui;
    if scene.paused() {
        return PAUSED;
    }
    if input.scrolling {
        return SCROLL;
    }
    if ui.selected_building.is_some() {
        return BUILD;
    }
    if ui.work_area.is_some() {
        return WORK_AREA;
    }
    if ui.window.choosing {
        return WINDOW;
    }
    if ui.trade_pick.is_some() {
        return TRADE_DEST;
    }
    if ui.patrol_pending() {
        return PATROL;
    }
    // Ctrl+Shift counts as Alt
    let alt = input.alt || (input.ctrl && input.shift);
    let g = scene.game();
    let Some(first) = scene.mil.selected.first().and_then(|&id| g.entities.get(id)) else {
        return ARROW;
    };
    match &first.kind {
        Kind::Vehicle(v) => {
            if alt {
                MOVE
            } else if v.vtype == wusel_game::vehicle::vt::CART {
                CART
            } else {
                SWORD
            }
        }
        Kind::Settler(s) => {
            let special = match s.stype {
                47 => Some(PIONEER),
                49 => Some(GEOLOGIST),
                48 => Some(THIEF),
                45 => Some(PRIEST),
                46 => Some(SABOTEUR),
                50 => Some(GARDENER),
                1 | 60 => return ARROW,
                _ => None,
            };
            match special {
                _ if alt => MOVE,
                Some(c) => c,
                None if input.shift => SPLIT,
                None if input.ctrl => PATROL,
                None => SWORD,
            }
        }
        _ => ARROW,
    }
}
