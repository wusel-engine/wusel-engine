//! In-game mouse cursors: the cursor resources of the user's own
//! `S4_Main.exe`, chosen from the mode and the selection, and the pointers of
//! the other games over the pages that look like them. The system shows them,
//! or we paint them into the window (option `own_pointer`). The option `pointer` has our own
//! drawings in their place, for all games, or those of the HD graphics.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

use wusel_drawings::pointers::{self, Sign};
use wusel_game::entity::Kind;
use wusel_gpu::gpu::Gpu;
use wusel_gpu::pointer::{Picture, Pointer};
use wusel_match::GameId;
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
    /// The next one of several places to go to.
    pub const WAY: u16 = 114;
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
        ARROW, SCROLL, BUILD, BUSY, TRADE_DEST, WAY, WORK_AREA, MOVE, GARDENER, GEOLOGIST, PRIEST,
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

/// The same for pointers that are drawn in the screen's pixels: as large as the system's are on
/// this screen.
fn percent_here() -> u32 {
    percent() * SCREEN.load(Relaxed) / 100
}

/// The same for the pointer that the screen of a game paints itself; 0 if it is painted here
/// ([`Cursors::paint_all`]). The Settlers III has the system's arrow, the others pictures.
pub fn percent_of(game: GameId) -> u32 {
    match (Whose::now(), game) {
        (Whose::Original | Whose::Hd, GameId::S3) => percent_here(),
        (Whose::Original | Whose::Hd, _) => percent(),
        (Whose::Ours | Whose::Best, _) => 0,
    }
}

/// Whose pointers the player wants.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Whose {
    /// Those of the game that is shown.
    Original,
    /// Our drawings.
    Ours,
    /// Those of the HD graphics; what they do not have is ours.
    Best,
    /// Those of the HD graphics; what they do not have is the original's, also all of the other
    /// games: they are made for Settlers IV.
    Hd,
}

impl Whose {
    pub fn now() -> Self {
        Self::wanted(crate::options::value("pointer"), crate::hd::folder().is_some())
    }

    /// What the option comes to, with and without the HD graphics.
    fn wanted(value: i32, hd: bool) -> Self {
        match value {
            2 if hd => Self::Best,
            1 | 2 => Self::Ours,
            3 if hd => Self::Hd,
            _ => Self::Original,
        }
    }

    /// The pointer with this meaning; `original` is that of the game.
    fn of(self, sign: Sign, original: Option<Shown>) -> Option<Shown> {
        let theirs = hd_name(sign).map(|_| Shown::Hd(sign));
        match self {
            Self::Original => original,
            Self::Ours => Some(Shown::Ours(sign)),
            Self::Best => theirs.or(Some(Shown::Ours(sign))),
            Self::Hd => theirs.filter(|_| matches!(original, Some(Shown::Four(_)))).or(original),
        }
    }
}

/// What one of the pointers in [`res`] says.
fn sign(id: u16) -> Sign {
    match id {
        res::SCROLL => Sign::Scroll,
        res::BUILD => Sign::Build,
        res::TRADE_DEST => Sign::Trade,
        res::WAY => Sign::Way,
        res::WORK_AREA => Sign::Area,
        res::MOVE => Sign::Move,
        res::GARDENER => Sign::Gardener,
        res::GEOLOGIST => Sign::Geologist,
        res::PRIEST => Sign::Magic,
        res::SWORD => Sign::Attack,
        res::PATROL => Sign::Patrol,
        res::PIONEER => Sign::Dig,
        res::SABOTEUR => Sign::Sabotage,
        res::THIEF => Sign::Steal,
        res::PAUSED => Sign::Paused,
        res::CART => Sign::Cart,
        res::WINDOW => Sign::Look,
        res::BUSY => Sign::Wait,
        _ => Sign::Arrow,
    }
}

/// The name of the file that the HD graphics have for it.
fn hd_name(sign: Sign) -> Option<&'static str> {
    Some(match sign {
        Sign::Arrow | Sign::Hand => "NORMAL",
        Sign::Attack => "ATTACK2",
        Sign::Build => "BUILD",
        // (what they call `MOVE` is the cross for moving the land)
        Sign::Scroll => "MOVE",
        Sign::Move => "ONLY_MOVE",
        Sign::Magic => "MAGIC",
        Sign::Steal => "STEAL",
        Sign::Area => "SELECT_ZONE",
        Sign::Look => "MINIVIEW",
        Sign::Paused => "SLEEP",
        Sign::Wait => "LOADING",
        _ => return None,
    })
}

/// Which pointer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Shown {
    /// One of Settlers IV, by its number in [`res`].
    Four(u16),
    /// The one another game has.
    Of(GameId),
    Ours(Sign),
    Hd(Sign),
}

impl Shown {
    /// The game whose files it is from.
    fn game(self) -> Option<GameId> {
        match self {
            Shown::Four(_) => Some(GameId::S4),
            Shown::Of(game) => Some(game),
            Shown::Ours(_) | Shown::Hd(_) => None,
        }
    }

    /// How large it is now, in percent.
    fn percent(self) -> u32 {
        let for_the_screen = match self {
            Shown::Ours(_) | Shown::Hd(_) => true,
            // (beside those of the HD graphics it is as large as they are)
            Shown::Four(_) => Whose::now() == Whose::Hd,
            Shown::Of(_) => false,
        };
        // (macOS enlarges it itself)
        if for_the_screen && !cfg!(target_os = "macos") { percent_here().min(600) } else { percent() }
    }
}

/// The pointer for the scene of Settlers IV, by its number in [`res`].
pub fn in_scene(id: u16) -> Option<Shown> {
    Whose::now().of(sign(id), Some(Shown::Four(id)))
}

/// The hourglass.
fn busy() -> Option<Shown> {
    in_scene(res::BUSY)
}

/// The pointer over pages; `of`: the game whose look they have, if it is one. That of Settlers III
/// is the system's arrow.
pub fn on_pages(of: Option<GameId>) -> Option<Shown> {
    let original = match of {
        Some(GameId::S4) => Some(Shown::Four(res::ARROW)),
        Some(GameId::S3) | None => None,
        Some(g) => Some(Shown::Of(g)),
    };
    Whose::now().of(Sign::Arrow, original)
}

/// What is to be seen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Look {
    /// `None`: the system's arrow.
    pub shown: Option<Shown>,
    /// Its size.
    pub percent: u32,
    /// We paint it ourselves.
    pub painted: bool,
}

impl Look {
    pub fn new(shown: Option<Shown>, painted: bool) -> Self {
        Self { shown, percent: shown.map_or_else(percent, Shown::percent), painted }
    }
}

/// Bitmap resource: stands where the hand began while the map is dragged, and which of its
/// pixels is there.
const DRAGGED: (u32, (u32, u32)) = (115, (8, 8));

#[derive(Default)]
pub struct Cursors {
    /// The installations whose pointers these are.
    folders: HashMap<GameId, PathBuf>,
    /// The same for the HD graphics.
    hd: Option<PathBuf>,
    pictures: HashMap<Shown, Picture>,
    /// Those that the system has, by their size.
    system: HashMap<(Shown, u32), CustomCursor>,
    shown: Option<Look>,
    /// To paint: the picture in its size.
    drawn: Option<Picture>,
    painter: Option<Pointer>,
    /// The same for each person at a screen that leaves the pointers to us.
    people: Vec<(Shown, u32, Picture, Pointer)>,
    /// [`DRAGGED`], and in the size it was last painted.
    mark: Option<Picture>,
    marked: Option<(Option<Shown>, u32, Picture)>,
    /// The system's pointer as a picture, for while it is held where the hand began.
    held: Option<(Look, Picture)>,
}

impl Cursors {
    /// Take the pointers of a game as it is installed now: the player may have told us only
    /// after the start where it is.
    fn load(&mut self, game: GameId) {
        let folder = match game {
            GameId::S4 => wusel_formats::install::find(),
            _ => wusel_match::files::folder(game),
        };
        let Some(folder) = folder.filter(|f| !cfg!(target_os = "android") && self.folders.get(&game) != Some(f)) else { return };
        let there: HashMap<Shown, Picture> = match game {
            GameId::S4 => {
                let (all, mark) = pictures(&folder);
                (self.mark, self.marked) = (mark, None);
                all.into_iter().map(|(id, p)| (Shown::Four(id), p)).collect()
            }
            _ => wusel_skin_glass::pointer(game, &folder).map(|p| (Shown::Of(game), Picture { size: (p.image.w, p.image.h), hot: p.at, rgba: p.image.rgba })).into_iter().collect(),
        };
        match there.len() {
            0 => log::warn!("no pointers in the files of {game:?}"),
            n => log::info!("{n} pointers from the files of {game:?}"),
        }
        self.pictures.retain(|s, _| s.game() != Some(game));
        self.system.retain(|(s, _), _| s.game() != Some(game));
        self.pictures.extend(there);
        self.held = None;
        self.folders.insert(game, folder);
    }

    /// The player has handed over other HD graphics: pointers they did not have before may be there.
    fn look_at_hd(&mut self) {
        let now = crate::hd::folder().map(|f| f.root.as_path());
        if now != self.hd.as_deref() {
            self.hd = now.map(Path::to_owned);
            let theirs = |s: &Shown| matches!(s, Shown::Hd(_));
            self.system.retain(|(s, _), _| !theirs(s));
            self.people.retain(|p| !theirs(&p.0));
            (self.shown, self.held, self.marked) = (None, None, None);
        }
    }

    /// What [`Self::paint`] shall paint, if anything. `false`: it is that already.
    pub fn choose(&mut self, look: Look) -> bool {
        self.look_at_hd();
        if self.shown == Some(look) {
            return false;
        }
        let game = |l: Look| l.shown.and_then(Shown::game);
        if let Some(g) = game(look).filter(|g| self.shown.and_then(game) != Some(*g)) {
            self.load(g);
        }
        self.shown = Some(look);
        self.drawn = look.painted.then(|| self.seen(look));
        true
    }

    /// What is to be seen, as a picture in its size.
    fn seen(&self, look: Look) -> Picture {
        look.shown.and_then(|s| self.picture(s, look.percent)).unwrap_or_else(|| Picture::arrow().sized(look.percent))
    }

    /// A pointer in the size it is to have.
    fn picture(&self, shown: Shown, percent: u32) -> Option<Picture> {
        match shown {
            Shown::Ours(sign) => Some(ours(sign, percent)),
            Shown::Hd(sign) => Some(hd(sign).map_or_else(|| ours(sign, percent), |p| p.sized(percent))),
            _ => self.pictures.get(&shown).map(|p| p.sized(percent)),
        }
    }

    pub fn show(&mut self, el: &ActiveEventLoop, window: &Window, look: Look) {
        if !self.choose(look) || look.painted {
            return;
        }
        let Some(shown) = look.shown else { return window.set_cursor(CursorIcon::Default) };
        // (whoever saves or loads has no time left to make this one)
        if let Some(busy) = busy() {
            self.make(el, busy, busy.percent());
        }
        self.make(el, shown, look.percent);
        self.set(window, shown, look.percent);
    }

    fn make(&mut self, el: &ActiveEventLoop, shown: Shown, percent: u32) {
        if self.system.contains_key(&(shown, percent)) {
            return;
        }
        let Some(Picture { size, hot, rgba }) = self.picture(shown, percent) else { return };
        let [w, h, x, y] = [size.0, size.1, hot.0, hot.1].map(|v| v as u16);
        match CustomCursor::from_rgba(rgba, w, h, x, y) {
            Ok(source) => drop(self.system.insert((shown, percent), el.create_custom_cursor(source))),
            Err(why) => log::warn!("pointer {shown:?}: {why}"),
        }
    }

    fn set(&self, window: &Window, shown: Shown, percent: u32) {
        match self.system.get(&(shown, percent)) {
            Some(cursor) => window.set_cursor(cursor.clone()),
            None => window.set_cursor(CursorIcon::Default),
        }
    }

    /// The hourglass, for work of Settlers IV that lets the window wait. The next [`Self::show`]
    /// takes it away.
    pub fn busy(&mut self, window: &Window) {
        let in_match = |l: &Look| !l.painted && matches!(l.shown, Some(Shown::Four(_) | Shown::Ours(_) | Shown::Hd(_)));
        let Some(busy) = busy().filter(|b| self.system.contains_key(&(*b, b.percent()))) else { return };
        if self.shown.as_ref().is_some_and(in_match) {
            self.set(window, busy, busy.percent());
            self.shown = Some(Look::new(Some(busy), false));
        }
    }

    /// The mark where the hand began to drag the map.
    pub fn paint_mark(&mut self, gpu: &Gpu, format: wgpu::TextureFormat, frame: &wgpu::TextureView, screen: (u32, u32), at: (f32, f32)) {
        // (the original has a picture of its own for this, the others the pointer for moving the land)
        let shown = in_scene(res::SCROLL).filter(|s| !matches!(s, Shown::Four(_)));
        let percent = shown.map_or_else(percent, Shown::percent);
        if self.marked.as_ref().is_none_or(|m| (m.0, m.1) != (shown, percent)) {
            let picture = match shown {
                Some(s) => self.picture(s, percent),
                None => self.mark.as_ref().or_else(|| self.pictures.get(&Shown::Four(res::SCROLL))).map(|m| m.sized(percent)),
            };
            let Some(picture) = picture else { return };
            self.marked = Some((shown, percent, picture));
        }
        if let Some((_, _, picture)) = &self.marked {
            self.painter.get_or_insert_with(|| Pointer::new(gpu, format)).draw(gpu, frame, screen, picture, at);
        }
    }

    /// The pointer itself where the hand began to drag the map: the system's is hidden meanwhile.
    pub fn paint_held(&mut self, gpu: &Gpu, format: wgpu::TextureFormat, frame: &wgpu::TextureView, screen: (u32, u32), at: (f32, f32)) {
        let Some(look) = self.shown else { return };
        if self.held.as_ref().is_none_or(|h| h.0 != look) {
            self.held = Some((look, self.seen(look)));
        }
        if let Some((_, picture)) = &self.held {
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

impl Cursors {
    /// Over the finished picture of the window: the pointers of the people at a screen that does
    /// not paint them itself, see [`percent_of`].
    pub fn paint_all(&mut self, gpu: &Gpu, format: wgpu::TextureFormat, frame: &wgpu::TextureView, screen: (u32, u32), all: &[(Sign, (f32, f32))]) {
        for (i, &(sign, at)) in all.iter().enumerate() {
            let Some(shown) = Whose::now().of(sign, None) else { return };
            // (in the picture nobody else enlarges it)
            let percent = percent_here().min(600);
            if self.people.get(i).is_none_or(|p| (p.0, p.1) != (shown, percent)) {
                let Some(picture) = self.picture(shown, percent) else { continue };
                match self.people.get_mut(i) {
                    Some(p) => (p.0, p.1, p.2) = (shown, percent, picture),
                    None => self.people.push((shown, percent, picture, Pointer::new(gpu, format))),
                }
            }
            if let Some((_, _, picture, pointer)) = self.people.get_mut(i) {
                pointer.draw(gpu, frame, screen, picture, at);
            }
        }
    }
}

/// One of our drawings. There is one for every usual size, others are made from the next larger one.
fn ours(sign: Sign, percent: u32) -> Picture {
    let p = pointers::pointer(sign, percent);
    let picture = Picture { size: (p.pixels.width, p.pixels.height), hot: p.point, rgba: p.pixels.rgba };
    picture.of_size(percent, p.percent)
}

/// One of the HD graphics' in the folder of the game.
fn hd(sign: Sign) -> Option<Picture> {
    let c = crate::hd::pointer(hd_name(sign)?)?;
    Some(Picture { size: (c.width.into(), c.height.into()), hot: (c.hotspot.0.into(), c.hotspot.1.into()), rgba: c.rgba })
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

/// Who the first of the selected is: the pointer is theirs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum First {
    /// By their type.
    Settler(u16),
    Vehicle(u8),
    Other,
}

/// What the next click on the land is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mode {
    /// It selects or gives an order.
    Usual,
    Placing,
    Area,
    Window,
    Trade,
    Patrol,
    Unload,
}

/// The cursor for the scene's state.
pub fn choose(scene: &Scene, input: Input) -> u16 {
    let ui = &scene.ui;
    if scene.paused() {
        return res::PAUSED;
    }
    let mode = match () {
        _ if ui.selected_building.is_some() => Mode::Placing,
        _ if ui.work_area.is_some() => Mode::Area,
        _ if ui.window.choosing => Mode::Window,
        _ if ui.trade_pick.is_some() => Mode::Trade,
        _ if ui.patrol_pending() => Mode::Patrol,
        _ if ui.unload_pending() => Mode::Unload,
        _ => Mode::Usual,
    };
    let g = scene.game();
    // (somebody who has just died may still be among them, or a trading ship among others)
    let there = || scene.mil.selected.iter().filter_map(|&id| g.entities.get(id).filter(|e| e.alive));
    let first = there().find(|e| crate::mil_view::steered(g, e.id)).or_else(|| there().next()).map(|e| match &e.kind {
        Kind::Settler(s) => First::Settler(s.stype),
        Kind::Vehicle(v) => First::Vehicle(v.vtype),
        _ => First::Other,
    });
    meant(mode, first, input)
}

/// The rule of the original: whoever is selected has their pointer wherever it is and whatever
/// the panel shows, unless the next click is for something else.
fn meant(mode: Mode, first: Option<First>, input: Input) -> u16 {
    use res::*;
    match mode {
        _ if input.scrolling => return SCROLL,
        Mode::Placing => return BUILD,
        Mode::Area => return WORK_AREA,
        Mode::Window => return WINDOW,
        Mode::Trade => return TRADE_DEST,
        Mode::Patrol => return PATROL,
        Mode::Unload => return MOVE,
        Mode::Usual => {}
    }
    // Ctrl+Shift counts as Alt
    let alt = input.alt || (input.ctrl && input.shift);
    match first {
        None | Some(First::Other | First::Settler(1 | 60) | First::Vehicle(wusel_game::vehicle::vt::TRANSPORT)) => return ARROW,
        _ if alt => return MOVE,
        Some(First::Vehicle(wusel_game::vehicle::vt::CART)) => CART,
        Some(First::Vehicle(_)) => SWORD,
        Some(First::Settler(47)) => PIONEER,
        Some(First::Settler(49)) => GEOLOGIST,
        Some(First::Settler(48)) => THIEF,
        Some(First::Settler(45)) => PRIEST,
        Some(First::Settler(46)) => SABOTEUR,
        Some(First::Settler(50)) => GARDENER,
        Some(First::Settler(_)) if input.shift => WAY,
        Some(First::Settler(_)) if input.ctrl => PATROL,
        Some(First::Settler(_)) => SWORD,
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

    /// Ours are there for every state of Settlers IV, and as large as they are asked for.
    #[test]
    fn our_own() {
        let signs: std::collections::HashSet<Sign> = res::ALL.map(sign).into();
        assert_eq!(signs.len(), res::ALL.len(), "two states have the same one");
        for sign in Sign::ALL {
            for percent in [100, 125, 150, 250, 400, 600] {
                let p = ours(sign, percent);
                assert_eq!(p.size, (40 * percent / 100, 40 * percent / 100), "{sign:?} {percent}");
                // (the four heads for moving the land leave their middle free, but for the trace of a shadow)
                let there = p.rgba[((p.hot.1 * p.size.0 + p.hot.0) * 4 + 3) as usize] > 60;
                assert_eq!(there, sign != Sign::Scroll, "{sign:?} {percent}: nothing where it clicks");
            }
        }
    }

    /// What each choice shows: a sign that the HD graphics have, one that they lack, and another game.
    #[test]
    fn whose_they_are() {
        let (attack, dig) = (Some(Shown::Four(res::SWORD)), Some(Shown::Four(res::PIONEER)));
        let seen = |value, hd| {
            let whose = Whose::wanted(value, hd);
            [whose.of(Sign::Attack, attack), whose.of(Sign::Dig, dig), whose.of(Sign::Arrow, Some(Shown::Of(GameId::S2))), whose.of(Sign::Arrow, None)]
        };
        let original = [attack, dig, Some(Shown::Of(GameId::S2)), None];
        let ours = [Sign::Attack, Sign::Dig, Sign::Arrow, Sign::Arrow].map(|s| Some(Shown::Ours(s)));
        let hd = |s| Some(Shown::Hd(s));
        assert_eq!([0, 1, 2, 3].map(|v| seen(v, false)), [original, ours, ours, original]);
        assert_eq!([0, 1].map(|v| seen(v, true)), [original, ours]);
        assert_eq!(seen(2, true), [hd(Sign::Attack), ours[1], hd(Sign::Arrow), hd(Sign::Arrow)]);
        assert_eq!(seen(3, true), [hd(Sign::Attack), dig, original[2], None]);
    }

    /// The keys as they are held, and the mode, for each of those who can be selected.
    #[test]
    fn whoever_is_selected_has_a_pointer() {
        use res::*;
        let none = Input::default();
        let (shift, ctrl, alt) = (Input { shift: true, ..none }, Input { ctrl: true, ..none }, Input { alt: true, ..none });
        let of = |first, input| meant(Mode::Usual, first, input);
        // a swordsman, a bowman
        for soldier in [29, 32].map(|t| Some(First::Settler(t))) {
            assert_eq!([none, shift, ctrl, alt].map(|i| of(soldier, i)), [SWORD, WAY, PATROL, MOVE]);
            assert_eq!(of(soldier, Input { shift: true, ctrl: true, ..none }), MOVE);
        }
        for (kind, own) in [(47, PIONEER), (49, GEOLOGIST), (48, THIEF), (45, PRIEST), (46, SABOTEUR), (50, GARDENER)] {
            assert_eq!([none, shift, ctrl, alt].map(|i| of(Some(First::Settler(kind)), i)), [own, own, own, MOVE], "{kind}");
        }
        let cart = Some(First::Vehicle(wusel_game::vehicle::vt::CART));
        assert_eq!((of(cart, none), of(cart, alt), of(Some(First::Vehicle(wusel_game::vehicle::vt::FERRY)), none)), (CART, MOVE, SWORD));
        for nobody in [None, Some(First::Other), Some(First::Settler(1)), Some(First::Settler(60)), Some(First::Vehicle(wusel_game::vehicle::vt::TRANSPORT))] {
            assert_eq!([none, alt].map(|i| of(nobody, i)), [ARROW; 2]);
        }
        // what the next click is for, and the land while it is dragged
        for (mode, own) in [(Mode::Placing, BUILD), (Mode::Area, WORK_AREA), (Mode::Window, WINDOW), (Mode::Trade, TRADE_DEST), (Mode::Patrol, PATROL), (Mode::Unload, MOVE)] {
            assert_eq!(meant(mode, Some(First::Settler(29)), none), own);
        }
        // whatever is chosen and whoever is selected
        for mode in [Mode::Usual, Mode::Placing, Mode::Area, Mode::Window, Mode::Trade, Mode::Patrol, Mode::Unload] {
            for first in [None, Some(First::Settler(29)), Some(First::Settler(47)), cart] {
                assert_eq!(meant(mode, first, Input { scrolling: true, ..none }), SCROLL, "{mode:?} {first:?}");
            }
        }
    }

    /// Those of the HD graphics, where they are installed.
    #[test]
    fn of_the_hd_graphics() {
        if crate::hd::folder().is_none() {
            eprintln!("no HD graphics: skipped");
            return;
        }
        for sign in Sign::ALL.into_iter().filter(|s| hd_name(*s).is_some()) {
            let p = hd(sign).unwrap_or_else(|| panic!("no pointer {sign:?}"));
            assert!(p.hot.0 < p.size.0 && p.hot.1 < p.size.1 && p.rgba.chunks_exact(4).any(|c| c[3] != 0), "{sign:?}");
        }
    }

    #[test]
    fn a_folder_without_a_game_has_none() {
        assert!(pictures(Path::new("/nowhere")).0.is_empty());
    }
}
