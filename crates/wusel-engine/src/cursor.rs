//! In-game mouse cursors: the cursor resources of the user's own
//! `S4_Main.exe`, chosen from the mode and the selection. The system shows
//! them, or we paint them into the window (option `own_pointer`).

use std::collections::HashMap;
use std::collections::hash_map::Entry;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

use wusel_game::entity::Kind;
use wusel_gpu::gpu::Gpu;
use wusel_gpu::pointer::{Picture, Pointer};
use winit::event_loop::ActiveEventLoop;
use winit::window::{CursorIcon, CustomCursor, Window};

use crate::scene::Scene;

/// Group-cursor resource ids.
pub mod res {
    pub const ARROW: u16 = 101;
    pub const SCROLL: u16 = 102;
    pub const BUILD: u16 = 110;
    /// While the window waits for a save or a load.
    pub const BUSY: u16 = 111;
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
    pub const ALL: [u16; 19] = [
        ARROW, SCROLL, BUILD, BUSY, TRADE_DEST, SPLIT, WORK_AREA, MOVE, GARDENER, GEOLOGIST, PRIEST,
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

/// How large pointers are, in percent of the original's.
pub fn percent() -> u32 {
    match crate::options::value("pointer_size") {
        0 => 100,
        v => v.unsigned_abs(),
    }
}

/// Whether we paint the pointer. If the option leaves that to us: through a remote desktop, which
/// often shows nothing but the system's arrow.
pub fn painted() -> bool {
    match crate::options::value("own_pointer") {
        0 => from_afar(),
        v => v == 1,
    }
}

/// Somebody sees this screen through a remote desktop (as far as the system tells).
#[cfg(windows)]
fn from_afar() -> bool {
    #[link(name = "user32")]
    unsafe extern "system" {
        fn GetSystemMetrics(index: i32) -> i32;
    }
    const REMOTE_SESSION: i32 = 0x1000;
    // SAFETY: it only reads a number.
    unsafe { GetSystemMetrics(REMOTE_SESSION) != 0 }
}

#[cfg(not(windows))]
fn from_afar() -> bool {
    false
}

/// How large the system shows everything, in percent.
static SCREEN: AtomicU32 = AtomicU32::new(100);

/// Notes how large the system shows everything on this window's screen.
pub fn measure(window: &Window) {
    SCREEN.store((window.scale_factor() * 100.0).round().clamp(100.0, 400.0) as u32, Relaxed);
}

/// The same for pointers that we draw in the screen's pixels where the original has the
/// system's: as large as the system's are on this screen.
pub fn percent_here() -> u32 {
    percent() * SCREEN.load(Relaxed) / 100
}

/// What is to be seen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Look {
    /// A pointer of the game; `None`: the system's arrow.
    pub id: Option<u16>,
    /// Its size.
    pub percent: u32,
    /// We paint it ourselves.
    pub painted: bool,
}

/// Bitmap resource: stands where the hand began while the map is dragged, and which of its
/// pixels is there.
const DRAGGED: (u32, (u32, u32)) = (115, (8, 8));

#[derive(Default)]
pub struct Cursors {
    /// The installation whose pointers these are.
    folder: Option<PathBuf>,
    pictures: HashMap<u16, Picture>,
    /// Those that the system has, by their size.
    system: HashMap<(u16, u32), CustomCursor>,
    shown: Option<Look>,
    /// To paint: the picture in its size.
    drawn: Option<Picture>,
    painter: Option<Pointer>,
    /// [`DRAGGED`], and in the size it was last painted.
    mark: Option<Picture>,
    marked: Option<(u32, Picture)>,
}

impl Cursors {
    /// Take the pointers of the game as it is installed now: the player may have told us only
    /// after the start where it is.
    fn load(&mut self) {
        let folder = wusel_formats::install::find();
        if cfg!(target_os = "android") || folder.is_none() || folder == self.folder {
            return;
        }
        (self.pictures, self.mark) = folder.as_deref().map(pictures).unwrap_or_default();
        self.marked = None;
        self.folder = folder;
        self.system.clear();
        match self.pictures.len() {
            0 => log::warn!("the game's exe has no pointers"),
            n => log::info!("{n} pointers from the game's exe"),
        }
    }

    /// What [`Self::paint`] shall paint, if anything. `false`: it is that already.
    pub fn choose(&mut self, look: Look) -> bool {
        if self.shown == Some(look) {
            return false;
        }
        if look.id.is_some() && self.shown.is_none_or(|s| s.id.is_none()) {
            self.load();
        }
        self.shown = Some(look);
        let picture = || look.id.and_then(|i| self.pictures.get(&i)).map_or_else(Picture::arrow, Picture::clone);
        self.drawn = look.painted.then(|| picture().sized(look.percent));
        true
    }

    pub fn show(&mut self, el: &ActiveEventLoop, window: &Window, look: Look) {
        if !self.choose(look) || look.painted {
            return;
        }
        let Some(id) = look.id else { return window.set_cursor(CursorIcon::Default) };
        // (whoever saves or loads has no time left to make this one)
        self.make(el, res::BUSY, look.percent);
        self.make(el, id, look.percent);
        self.set(window, id, look.percent);
    }

    fn make(&mut self, el: &ActiveEventLoop, id: u16, percent: u32) {
        let (Entry::Vacant(e), Some(picture)) = (self.system.entry((id, percent)), self.pictures.get(&id)) else { return };
        let Picture { size, hot, rgba } = picture.sized(percent);
        let [w, h, x, y] = [size.0, size.1, hot.0, hot.1].map(|v| v as u16);
        match CustomCursor::from_rgba(rgba, w, h, x, y) {
            Ok(source) => drop(e.insert(el.create_custom_cursor(source))),
            Err(why) => log::warn!("pointer {id}: {why}"),
        }
    }

    fn set(&self, window: &Window, id: u16, percent: u32) {
        match self.system.get(&(id, percent)) {
            Some(cursor) => window.set_cursor(cursor.clone()),
            None => window.set_cursor(CursorIcon::Default),
        }
    }

    /// The hourglass, for work that lets the window wait. The next [`Self::show`] takes it away.
    pub fn busy(&mut self, window: &Window) {
        if let Some(look) = self.shown.filter(|l| !l.painted && self.system.contains_key(&(res::BUSY, l.percent))) {
            self.set(window, res::BUSY, look.percent);
            self.shown = Some(Look { id: Some(res::BUSY), ..look });
        }
    }

    /// The original's mark where the hand began to drag the map.
    pub fn paint_mark(&mut self, gpu: &Gpu, format: wgpu::TextureFormat, frame: &wgpu::TextureView, screen: (u32, u32), at: (f32, f32)) {
        let percent = percent();
        if self.marked.as_ref().is_none_or(|m| m.0 != percent) {
            let Some(mark) = self.mark.as_ref().or_else(|| self.pictures.get(&res::SCROLL)) else { return };
            self.marked = Some((percent, mark.sized(percent)));
        }
        if let Some((_, picture)) = &self.marked {
            self.painter.get_or_insert_with(|| Pointer::new(gpu, format)).draw(gpu, frame, screen, picture, at);
        }
    }

    /// Over the finished picture of the window, if the pointer is painted by us.
    pub fn paint(&mut self, gpu: &Gpu, format: wgpu::TextureFormat, frame: &wgpu::TextureView, screen: (u32, u32), at: (f32, f32)) {
        if let Some(picture) = &self.drawn {
            self.painter.get_or_insert_with(|| Pointer::new(gpu, format)).draw(gpu, frame, screen, picture, at);
        }
    }
}

/// The pointers in the files of an installation. The History Edition keeps them in the exe, the
/// Gold Edition in `GfxEngine.dll` beside it (same resource ids). With the mark for dragging.
fn pictures(folder: &Path) -> (HashMap<u16, Picture>, Option<Picture>) {
    let places = [Some(folder.to_owned()), wusel_formats::text::find_ci(folder, "Exe")];
    let within = |name: &'static str| places.iter().flatten().filter_map(move |p| wusel_formats::text::find_ci(p, name));
    let files = ["S4_Main.exe", "GfxEngine.dll"].into_iter().flat_map(within);
    for file in files {
        let Ok(bytes) = std::fs::read(&file) else { continue };
        let Ok(pe) = wusel_formats::exe::Pe::parse(&bytes) else { continue };
        if pe.cursor(res::ARROW.into()).is_none() {
            continue;
        }
        let picture = |id: u16| {
            let c = pe.cursor(id.into())?;
            let size = (u32::from(c.width), u32::from(c.height));
            let hot = (u32::from(c.hotspot.0).min(size.0 - 1), u32::from(c.hotspot.1).min(size.1 - 1));
            Some((id, Picture { size, hot, rgba: c.rgba }))
        };
        let mark = pe.mark(DRAGGED.0).map(|m| Picture { size: (m.width.into(), m.height.into()), hot: DRAGGED.1, rgba: m.rgba });
        return (res::ALL.into_iter().filter_map(picture).collect(), mark);
    }
    Default::default()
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

#[cfg(test)]
mod tests {
    use super::*;

    /// All of them are in the files of the game, and point with a pixel of their own.
    #[test]
    fn the_games_pointers() {
        let Some(folder) = wusel_formats::install::find() else {
            eprintln!("no game data: skipped");
            return;
        };
        let (all, mark) = pictures(&folder);
        let mark = mark.expect("no mark for dragging");
        assert_eq!(mark.rgba[..4], [0, 0, 0, 255], "its frame begins in the corner");
        assert_eq!(mark.rgba[mark.rgba.len() - 1], 0, "and below it nothing is drawn");
        for id in res::ALL {
            let p = all.get(&id).unwrap_or_else(|| panic!("no pointer {id}"));
            assert_eq!(p.rgba.len() as u32, p.size.0 * p.size.1 * 4);
            assert!(p.hot.0 < p.size.0 && p.hot.1 < p.size.1, "{id}");
            assert!(p.rgba.chunks_exact(4).any(|c| c[3] != 0), "{id}");
        }
    }

    #[test]
    fn a_folder_without_a_game_has_none() {
        assert!(pictures(Path::new("/nowhere")).0.is_empty());
    }
}
