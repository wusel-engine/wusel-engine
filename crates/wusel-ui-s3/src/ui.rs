//! One player's interface: the panel or, in small views, a strip and windows;
//! the page that is open, the choice made with keys or a controller, and what
//! clicks on the map mean.

use crate::{
    curves,
    fingers,
    game::{Action, Asked, Click, Dots, Game, Go, Good, Hearers, Inside, Land, MapShow, Pick, Point, Selection, Setting, Spot, Topic},
    geom::{Rect, rect},
    input::{Button, Event, Key, Mods, Way, tab_for_letter},
    item::{self, Act, Item, Kind, Touch, button, words},
    layout::{self, Placed, SMALL},
    look::{Font, Look, Pic, Size, fill, panel},
    options::Options,
    pages::{self, Ctx, MAIN_TIPS, Mode, Page, Pending, State, end, standing, system, tab_button, tab_tip},
    paint::{Align, Draw, GOLD, Painter, WHITE},
};
use std::sync::Arc;
use wusel_formats_s3::contents::{PictureRef, ui as pics};

mod glance;
pub(crate) use glance::time;

/// Views smaller than this get the layout for small views.
pub const LARGE: (u32, u32) = (640, 480);
/// The smallest view everything fits into.
pub const SMALLEST: (u32, u32) = (480, 270);
/// How long a value the player set is shown before the game has it.
const PENDING_MS: u64 = 3000;
const DOUBLE_CLICK_MS: u64 = 400;
/// A question is not answered sooner: the click was meant for something else.
const ANSWER_MS: u64 = 500;
/// Buttons of unread messages change this often.
const BLINK_MS: u64 = 500;
/// A press that moves further is not a click any more, in screen pixels.
const CLICK: i32 = 4;
const TEXT_LENGTH: usize = 80;
/// The strip at the bottom of small views.
const STRIP: i32 = 40;
const STRIP_BUTTON: i32 = 42;
/// Cloth around the large map.
const MAP_RIM: i32 = 5;
/// Fingers that go so many steps of the zoom apart on a map change its size.
const PINCH: f32 = 3.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Seat {
    /// One player in front of the screen: the panel as in the original.
    #[default]
    Desk,
    /// Several players on one screen, or one far away: the whole view for the
    /// map, pages in a window with everything as large as the view allows.
    Couch,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Reply {
    pub actions: Vec<Action>,
    /// The interface used the event; otherwise the engine may use it for
    /// something of its own.
    pub taken: bool,
}

/// What a pointer button is held on. Places on the map are in pixels of the
/// screen.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Held {
    Item(Rect),
    /// One of the numbers of the bar over the land.
    Number(usize),
    Map(Rect),
    /// Selecting: where it began.
    Select { from: (i32, i32), moved: bool },
    /// Ordering, or scrolling.
    Order { last: (i32, i32), far: i32 },
    /// In the panel, but on nothing.
    Panel,
}

pub struct Ui {
    pub look: Arc<Look>,
    pub options: Options,
    /// Paints the pointer; off where the system's own is shown.
    pub show_pointer: bool,
    /// A finger is used here.
    pub touch: bool,
    /// The system has a keyboard on the screen, and whoever plays here can use it: no letters of ours.
    pub system_keyboard: bool,
    /// Buttons for fingers over the land, with their places in the interface's own pixels.
    pub fingers: Vec<wusel_players::fingers::Button>,
    /// Where the "?" is for them, over the land, too; none: at the panel, as large as its buttons.
    pub question: Option<Rect>,
    /// How large the panel is to be, in percent of what fits; to be told before [`Self::resize`].
    pub percent: u32,
    scale: u32,
    usual: u32,
    size: (i32, i32),
    small: bool,
    /// The panel's size, and how much higher than the original's it is.
    panel: Size,
    extra: i32,
    /// What F1 to F3 chose.
    preferred: Option<Size>,
    view: (u32, u32, Seat, Option<u32>),

    show: MapShow,
    /// The large map is open.
    large: bool,
    pinched: f32,
    page: Option<Page>,
    /// Pages to return to.
    before: Vec<Page>,
    /// The last page of each main tab, and the last main tab.
    last: [Page; 3],
    main: usize,
    /// One of them has been open. At first the panel is empty, as in the original.
    opened: bool,
    fold: usize,
    state: State,
    /// Something is being written in the line at the bottom.
    typing: bool,
    /// How often that has begun, and whether what was written then waits for the next time.
    turns: u32,
    kept: bool,
    /// After the match: watching on.
    watching: bool,
    /// The list of what the bar can count is open.
    counting: bool,

    /// In pixels of the screen.
    pointer: Option<(i32, i32)>,
    held: Option<Held>,
    mods: Mods,
    last_click: Option<((i32, i32), u64)>,
    last_group: Option<(u8, u64)>,
    selection: Option<u32>,
    newest: Option<u32>,
    /// The question that is open, and since when; and the one that was answered last.
    asked: Option<(u64, u64)>,
    answered: Option<u64>,
    now: u64,

    /// Keys or a controller were used last, and are in the interface.
    keys: bool,
    in_panel: bool,
    /// Item chosen with keys: its place.
    chosen: Option<Rect>,
    /// The keys change the chosen bar, list or map.
    adjust: bool,
}

/// What is on the screen at the moment, in the interface's own pixels.
pub struct Shown {
    pub page: Option<Page>,
    /// The page's window in a small view, the one beside the panel, or the table at the end.
    pub window: Option<Rect>,
    /// The large map over the land.
    pub large: Option<Rect>,
    /// Everything that can be seen or pressed, first what is below.
    pub items: Vec<Item>,
    /// So many of them, the first ones, are the strip of a small view.
    pub strip: usize,
    /// Size of its letters and pictures.
    pub size: Size,
    pub fold: usize,
    pub folds: usize,
}

impl Ui {
    /// `width` and `height`: the player's view in pixels of the screen.
    pub fn new(look: Arc<Look>, options: Options, width: u32, height: u32, seat: Seat) -> Self {
        let mut ui = Self {
            look,
            options,
            show_pointer: true,
            touch: false,
            system_keyboard: false,
            fingers: Vec::new(),
            question: None,
            scale: 1,
            usual: 1,
            size: (0, 0),
            small: false,
            panel: Size::Small,
            extra: 0,
            preferred: None,
            percent: 100,
            view: (width, height, seat, None),
            show: MapShow::default(),
            large: false,
            pinched: 0.0,
            page: None,
            before: Vec::new(),
            last: [Page::Build(0), Page::Stock, Page::Population],
            main: 0,
            opened: false,
            fold: 0,
            state: State::default(),
            typing: false,
            turns: 0,
            kept: false,
            watching: false,
            counting: false,
            pointer: None,
            held: None,
            mods: Mods::default(),
            last_click: None,
            last_group: None,
            selection: None,
            newest: None,
            asked: None,
            answered: None,
            now: 0,
            keys: false,
            in_panel: false,
            chosen: None,
            adjust: false,
        };
        ui.resize(width, height, seat, None);
        ui
    }

    /// The size of the panel that fills the height best, and how many pixels
    /// of the screen one of its pixels is. Only whole numbers: the pictures
    /// look bad otherwise.
    pub fn best_panel(width: u32, height: u32, scale: Option<u32>, preferred: Option<Size>) -> (Size, u32) {
        let most = |s: Size| (height / s.screen() as u32).min(width / (3 * panel(s).width as u32));
        let sizes = Size::ALL.into_iter().filter(|s| preferred.is_none_or(|p| p == *s));
        let found = match scale {
            Some(k) => sizes.clone().filter(|s| most(*s) >= k).max().map(|s| (s, k)),
            None => sizes.clone().filter(|s| most(*s) > 0).map(|s| (s, most(s))).max_by_key(|(s, k)| (s.screen() * *k as i32, *s)),
        };
        // Too large a size was asked for: the best of all.
        found.unwrap_or_else(|| match (scale, preferred) {
            (None, None) => (Size::Small, 1),
            _ => Self::best_panel(width, height, None, None),
        })
    }

    /// The panel whose height is nearest to so many percent of the `best` one's.
    fn smaller_panel(best: (Size, u32), percent: u32, preferred: Option<Size>) -> (Size, u32) {
        let high = |(s, k): (Size, u32)| s.screen() as u32 * k;
        let wanted = high(best) * percent / 100;
        let sizes = Size::ALL.into_iter().filter(|s| preferred.is_none_or(|p| p == *s));
        let all = sizes.flat_map(|s| (1..=best.1.max(high(best) / high((s, 1)))).map(move |k| (s, k)));
        all.filter(|p| high(*p) <= high(best)).min_by_key(|p| (high(*p).abs_diff(wanted), p.1)).unwrap_or(best)
    }

    /// Enlargement for a small view.
    pub fn best_scale(width: u32, height: u32) -> u32 {
        (width / SMALLEST.0).min(height / SMALLEST.1).max(1)
    }

    /// `scale`: `None` for the best one.
    pub fn resize(&mut self, width: u32, height: u32, seat: Seat, scale: Option<u32>) {
        self.view = (width, height, seat, scale);
        let was = self.small;
        self.small = seat == Seat::Couch || width < LARGE.0 || height < LARGE.1;
        self.extra = 0;
        if self.small {
            self.usual = scale.unwrap_or_else(|| Self::best_scale(width, height)).max(1);
            let smaller = || (self.usual * self.percent.min(100) + 49) / 100;
            self.scale = scale.unwrap_or_else(smaller).max(1);
        } else {
            (self.panel, self.scale) = Self::best_panel(width, height, scale, self.preferred);
            self.usual = self.scale;
            if self.percent < 100 && scale.is_none() {
                (self.panel, self.scale) = Self::smaller_panel((self.panel, self.scale), self.percent, self.preferred);
            }
        }
        self.size = ((width / self.scale) as i32, (height / self.scale) as i32);
        if !self.small {
            self.extra = (self.size.1 - self.panel.screen()).max(0);
        }
        self.held = None;
        self.chosen = None;
        if self.small != was || self.page.is_none() {
            self.before.clear();
            self.page = self.usual_page();
        }
    }

    /// What the panel shows if there is nothing else to show.
    fn usual_page(&self) -> Option<Page> {
        (self.opened && !self.small).then_some(self.last[self.main])
    }

    pub fn scale(&self) -> u32 {
        self.scale
    }

    /// The same without [`Self::percent`]: what has to do with the land goes by it.
    pub fn usual_scale(&self) -> u32 {
        self.usual
    }

    /// Size of the view in the interface's own pixels.
    pub fn size(&self) -> (i32, i32) {
        self.size
    }

    pub fn is_small(&self) -> bool {
        self.small
    }

    /// Width of the panel in pixels of the screen: the view's middle, where
    /// the economy is asked for, lies in the part beside it.
    pub fn panel_width(&self) -> u32 {
        if self.small { 0 } else { panel(self.panel).width as u32 * self.scale }
    }

    pub fn page(&self) -> Option<Page> {
        self.page
    }

    /// What the next click on the map is for; the engine marks where that is
    /// possible.
    pub fn mode(&self) -> Option<Mode> {
        self.state.mode
    }

    /// What the small map shows.
    pub fn map_show(&self) -> MapShow {
        self.show
    }

    /// While this is true, arrow keys and a controller's stick belong to the
    /// interface and not to the map.
    pub fn wants_keys(&self) -> bool {
        self.typing || self.in_panel || self.small && self.page.is_some() || self.page == Some(Page::End)
    }

    /// Letters are text and not keys.
    pub fn is_typing(&self) -> bool {
        self.typing || self.page == Some(Page::Letters)
    }

    /// Of the pictures and the letters of its controls.
    pub fn picture_size(&self) -> Size {
        if self.small { SMALL } else { self.panel }
    }

    fn ctx<'a>(&'a self, game: &'a dyn Game) -> Ctx<'a> {
        Ctx {
            game,
            look: &self.look,
            options: self.options,
            state: &self.state,
            small: self.small,
            touch: self.touch,
            size: self.picture_size(),
        }
    }

    /// The picture of a good, as the pages show it.
    pub fn good_picture(&self, game: &dyn Game, good: crate::game::Good) -> Pic {
        self.ctx(game).good_pic(good)
    }

    /// The message a button at the bottom stands for.
    fn topic(&self, game: &dyn Game, topic: Option<Topic>) -> (Option<u32>, bool) {
        let all = game.messages();
        let mine = || all.iter().rev().filter(|m| topic.is_none_or(|t| m.topic == t));
        let new = mine().find(|m| !m.read).map(|m| m.id);
        let old = mine().next().filter(|_| self.options.old_messages).map(|m| m.id);
        (new.or(old), new.is_some())
    }

    /// Whether the "?" is one of the buttons at the panel or in the strip.
    fn has_help(&self) -> bool {
        self.options.help && self.question.is_none()
    }

    /// Whether the numbers of the match have their place at the small map. The "?" takes it.
    fn numbers_at_map(&self) -> bool {
        !self.small && !self.has_help()
    }

    /// The panel's own buttons.
    fn panel_items(&self, game: &dyn Game) -> Vec<Item> {
        let s = self.panel;
        let p = panel(s);
        let cx = self.ctx(game);
        let sized = |(x, y): (i32, i32), pic: Pic| {
            let size = self.look.size(pic);
            rect(x, y, size.w, size.h)
        };
        let mut out = vec![Item::new(p.map, Kind::Map)];
        let chat = cx.pic(pics::CHAT.normal);
        out.push(button(sized(p.chat, chat), chat, cx.t(144), Act::Show(Page::Players)));
        let places = [p.land, p.settlers, p.buildings];
        for ((link, word, act), at) in system::map_buttons(self.show).into_iter().zip(places) {
            // (the original does not name them)
            let tip = if self.options.help { cx.word(word) } else { "" };
            out.push(button(rect(at.0, at.1, p.map_button.0, p.map_button.1), cx.pic(link), tip, act));
        }
        if self.has_help() {
            let at = rect(p.help.0, p.help.1, p.map_button.0, p.map_button.1);
            out.push(words(at, "?", Act::Game(Action::Help)).tip(cx.word(crate::words::Word::Help)));
        }
        if self.room_for_map(game).is_some() {
            use crate::words::Word;
            let word = if self.large { Word::CloseMap } else { Word::EnlargeMap };
            let at = rect(p.chat.0, p.settlers.1, p.map_button.0, p.map_button.1);
            out.push(button(at, Pic::Magnifier(s), cx.word(word), Act::Enlarge));
        }
        let top = p.map_height;
        let tab = self.page.and_then(Page::tab);
        for (i, b) in pics::MAIN_TABS.into_iter().enumerate() {
            let at = p.main.moved(p.main_step * i as i32, top);
            let open = tab.is_some_and(|t| t.0 == i);
            out.push(button(at, cx.pic(if open { b.active } else { b.normal }), cx.t(MAIN_TIPS[i]), Act::Show(self.last[i])));
        }
        if let Some((main, open)) = tab {
            for (i, page) in Page::TABS[main].into_iter().enumerate() {
                let at = p.tab.moved(p.tab_step * i as i32, top);
                let pic = cx.pic(tab_button(main, i, i == open));
                out.push(button(at, pic, &tab_tip(&self.look, self.options, main, i), Act::Show(page)));
            }
        }
        let bottom = top + p.main_height + self.extra;
        let menu = pics::GAME_MENU;
        let open = matches!(self.page, Some(Page::System | Page::Quit | Page::Saves | Page::Settings));
        let pic = cx.pic(if open { menu.active } else { menu.normal });
        out.push(button(p.menu.moved(0, bottom), pic, cx.t(143), Act::Show(Page::System)));
        for (i, topic) in Topic::ALL.into_iter().enumerate() {
            let (id, new) = self.topic(game, Some(topic));
            let lit = new && (self.now / BLINK_MS) % 2 == 0;
            // In the order of the pictures: scroll, swords, signpost, pots.
            let b = pics::MESSAGE_BUTTONS[[1, 0, 2, 3][i]];
            let at = p.message.moved(p.message.w * i as i32, bottom);
            let act = id.map_or(Act::Nothing, Act::Message);
            out.push(button(at, cx.pic(if lit { b.normal } else { b.active }), cx.t(173 + i as u16), act));
        }
        out
    }

    /// Where the small map can be shown as large as there is room.
    fn room_for_map(&self, game: &dyn Game) -> Option<Rect> {
        if self.small || !self.options.large_map || self.page == Some(Page::End) {
            return None;
        }
        let free = self.free();
        let top = self.glance(game).map_or(0, |g| g.bar.bottom());
        let room = rect(free.x, top, free.w, free.h - top).inset(MAP_RIM + 4);
        // It is always half as wide again as it is high.
        let map = panel(self.panel).map;
        let most = (room.w / 3).min(room.h / 2);
        let whole = rect(room.x + (room.w - 3 * most) / 2, room.y + (room.h - 2 * most) / 2, 3 * most, 2 * most);
        // Only if one sees more than on the small one.
        (2 * most > map.h * 5 / 4).then_some(whole)
    }

    /// The one that is open.
    fn large_map(&self, game: &dyn Game) -> Option<Rect> {
        self.large.then(|| self.room_for_map(game))?
    }

    pub fn is_map_large(&self) -> bool {
        self.large && !self.small
    }

    /// Opens the large map, or closes it. A small view has a window for the map.
    pub fn enlarge_map(&mut self, game: &dyn Game) {
        if self.small {
            self.show(Page::Map);
        } else {
            self.large = !self.large && self.room_for_map(game).is_some();
        }
    }

    /// Two fingers on one of the maps open the large one or close it, and leave the land as it is.
    /// False: they are not on one.
    pub fn pinch_map(&mut self, game: &dyn Game, by: f32) -> bool {
        let room = self.room_for_map(game).is_some();
        let items = self.shown(game).items;
        let on = self.item_at(game, &items, self.pointer).is_some_and(|i| matches!(items[i].kind, Kind::Map));
        if !room || !on {
            return false;
        }
        self.pinched += by;
        if self.pinched.abs() >= PINCH {
            self.large = std::mem::take(&mut self.pinched) > 0.0;
        }
        true
    }

    /// (The list of what can be counted needs all of a small view.)
    fn strip_shown(&self) -> bool {
        self.small && self.page.is_none() && !self.counting
    }

    fn strip_area(&self, count: i32) -> Rect {
        let w = count * STRIP_BUTTON + 6;
        rect((self.size.0 - w) / 2, self.size.1 - STRIP, w, STRIP)
    }

    /// The strip of small views.
    fn strip_items(&self, game: &dyn Game) -> Vec<Item> {
        let cx = self.ctx(game);
        let t = |n| cx.t(n).to_string();
        let sized = |link: PictureRef, s: Size| Pic::File(link.sized(s as u8));
        let map = cx.word(crate::words::Word::Map).to_string();
        let mut all = vec![(sized(pics::MINIMAP_LAND[2], Size::Large), map, Act::Show(Page::Map))];
        for (i, b) in pics::MAIN_TABS.into_iter().enumerate() {
            all.push((sized(b.normal, Size::Small), t(MAIN_TIPS[i]), Act::Show(self.last[i])));
        }
        let (id, new) = self.topic(game, None);
        let topic = game.messages().iter().find(|m| Some(m.id) == id).map_or(Topic::General, |m| m.topic);
        let b = pics::MESSAGE_BUTTONS[[1, 0, 2, 3][topic as usize]];
        let lit = new && (self.now / BLINK_MS) % 2 == 0;
        let act = id.map_or(Act::Nothing, Act::Message);
        all.push((sized(if lit { b.normal } else { b.active }, Size::Medium), t(173 + topic as u16), act));
        all.push((sized(pics::CHAT.normal, Size::Large), t(144), Act::Show(Page::Players)));
        all.push((sized(pics::GAME_MENU.normal, Size::Medium), t(143), Act::Show(Page::System)));
        if game.selection() != Selection::Nothing {
            let bearer = crate::kinds::settler_icon(game.people(), crate::game::Settler::Bearer);
            let selected = cx.word(crate::words::Word::Selected).to_string();
            all.push((sized(bearer, Size::Small), selected, Act::Show(Page::Selected)));
        }
        let count = all.len() as i32;
        let has_help = self.has_help();
        let area = self.strip_area(count + i32::from(has_help));
        let place = |i: i32| rect(area.x + 3 + STRIP_BUTTON * i, area.y + 3, STRIP_BUTTON, STRIP - 3);
        let help = words(place(count), "?", Act::Game(Action::Help)).tip(cx.word(crate::words::Word::Help));
        let all = all.into_iter().enumerate().map(|(i, (pic, tip, act))| button(place(i as i32), pic, &tip, act));
        all.chain(has_help.then_some(help)).collect()
    }

    fn placed(&self, game: &dyn Game) -> Option<Placed> {
        self.placed_with_size(game).map(|p| p.0)
    }

    fn placed_with_size(&self, game: &dyn Game) -> Option<(Placed, Size)> {
        let page = self.page?;
        if page == Page::End
            && let Some(placed) = game.end().and_then(|e| end::placed(&self.look, &e, self.size, self.state.first))
        {
            return Some((placed, Size::Medium));
        }
        let mut cx = self.ctx(game);
        let window = self.small || page == Page::End;
        if window {
            (cx.small, cx.size) = (true, SMALL);
        }
        if page == Page::Standing && self.small {
            let area = standing::window(self.size, None);
            return Some((Placed { area, items: standing::placed(&cx, self.size, None), fold: 0, folds: 1 }, SMALL));
        }
        let sheet = pages::sheet(&cx, page, self.size);
        if window {
            let mut placed = layout::in_window(&self.look, sheet, self.size, self.fold);
            if page == Page::Map {
                self.add_map_buttons(&cx, &mut placed);
            }
            return Some((placed, SMALL));
        }
        let p = panel(self.panel);
        let mut placed = layout::in_panel(sheet, self.panel, p.page.moved(0, p.map_height));
        if page == Page::Standing {
            placed.items.extend(standing::placed(&cx, self.size, Some(self.panel)));
        }
        Some((placed, self.panel))
    }

    /// The window beside the panel in a large view, if there is one.
    fn beside(&self) -> Option<Rect> {
        (!self.small && self.page == Some(Page::Standing)).then(|| standing::window(self.size, Some(self.panel)))
    }

    /// Beside the slanted edges of the small map there is room for its
    /// buttons.
    fn add_map_buttons(&self, cx: &Ctx, placed: &mut Placed) {
        let Some(map) = placed.items.iter().find(|i| matches!(i.kind, Kind::Map)).map(|i| i.at) else { return };
        for (i, (link, word, act)) in system::map_buttons(self.show).into_iter().enumerate() {
            let at = rect(map.x, map.y + 34 * i as i32, 32, 30);
            let tip = if self.options.help { cx.word(word) } else { "" };
            placed.items.push(button(at, cx.pic(link), tip, act));
        }
    }

    /// The panel or the strip and the large small map, without the page that is open.
    fn edge_items(&self, game: &dyn Game) -> Vec<Item> {
        let mut items = match () {
            _ if self.page == Some(Page::End) => Vec::new(),
            _ if self.strip_shown() => self.strip_items(game),
            _ if self.small => Vec::new(),
            _ => self.panel_items(game),
        };
        items.extend(self.large_map(game).map(|at| Item::new(at, Kind::Map)));
        items
    }

    /// The "?" for fingers.
    fn question_item(&self, game: &dyn Game) -> Option<Item> {
        let hidden = self.page == Some(Page::End) || self.small && !self.strip_shown();
        let at = self.question.filter(|_| self.options.help && !hidden)?;
        Some(words(at, "?", Act::Game(Action::Help)).tip(self.ctx(game).word(crate::words::Word::Help)))
    }

    /// How many of [`Self::shown`] belong to no page: they come first.
    pub(crate) fn lasting(&self, game: &dyn Game) -> usize {
        self.edge_items(game).len() + usize::from(self.question_item(game).is_some()) + self.glance(game).into_iter().map(|g| g.items.len()).sum::<usize>()
    }

    pub fn shown(&self, game: &dyn Game) -> Shown {
        let modal = self.page == Some(Page::End);
        let mut items = self.edge_items(game);
        let large = self.large_map(game);
        let (placed, size) = self.placed_with_size(game).map_or((None, self.picture_size()), |(p, s)| (Some(p), s));
        let window = placed.as_ref().filter(|_| self.small || modal).map(|p| p.area).or(self.beside());
        let (fold, folds) = placed.as_ref().map_or((0, 1), |p| (p.fold, p.folds));
        let strip = if self.strip_shown() { items.len() } else { 0 };
        items.extend(self.question_item(game));
        items.extend(self.glance(game).into_iter().flat_map(|g| g.items));
        items.extend(self.reminder(game));
        items.extend(placed.into_iter().flat_map(|p| p.items));
        Shown { page: self.page, window, large, items, strip, size, fold, folds }
    }

    /// What the player is asked and has not answered yet.
    fn question(&self, game: &dyn Game) -> Option<Asked> {
        game.asked().filter(|a| self.answered != Some(a.id))
    }

    /// Leads to the question while its page is closed.
    fn reminder(&self, game: &dyn Game) -> Option<Item> {
        let hidden = matches!(self.page, Some(Page::Asked | Page::End)) || self.small && self.page.is_some();
        let a = self.question(game).filter(|_| !hidden)?;
        let (free, size) = (self.free(), self.picture_size());
        let text = a.text.lines().next().unwrap_or_default();
        let text = self.look.shorten(Font::Text, size, text, (free.w - 40).min(360));
        let width = self.look.width(Font::Text, size, &text) + 24;
        let at = rect(free.center().0 - width / 2, free.bottom() - 38, width, 28);
        Some(crate::item::words(at, &text, Act::Show(Page::Asked)).tip(a.text))
    }

    // --- Opening and closing ---

    /// Opens a page, or closes it when it is open already.
    pub fn show(&mut self, page: Page) {
        if self.page == Some(page) && page.tab().is_none() {
            self.close();
            return;
        }
        if let Some((main, _)) = page.tab() {
            self.last[main] = page;
            self.main = main;
            self.opened = true;
            self.before.clear();
        } else if let Some(now) = self.page
            && page != Page::Selected
        {
            self.before.retain(|p| *p != page);
            self.before.push(now);
        } else {
            self.before.clear();
        }
        self.enter(Some(page));
    }

    fn enter(&mut self, page: Option<Page>) {
        self.page = page.or(self.usual_page());
        self.fold = 0;
        self.state.first = 0;
        self.state.row = 0;
        self.state.moment = None;
        self.chosen = None;
        self.adjust = false;
        if self.small && page.is_some() {
            self.counting = false;
            self.state.mode = None;
        }
    }

    /// Back to the page before.
    pub fn close(&mut self) {
        let before = self.before.pop();
        self.enter(before);
    }

    /// Opens the page a message is on.
    pub fn show_message(&mut self, id: u32) {
        self.state.message = Some(id);
        if self.page != Some(Page::Message) {
            self.show(Page::Message);
        }
    }

    /// Nothing but the map, or the building menu, and no mode.
    pub fn close_all(&mut self) {
        self.before.clear();
        self.state.mode = None;
        self.typing = false;
        self.in_panel = false;
        self.enter(None);
    }

    // --- Time ---

    /// Time passes: `now` in milliseconds from any beginning. Follows what the
    /// player selects.
    pub fn tick(&mut self, game: &dyn Game, now: u64) -> Vec<Action> {
        self.now = now;
        self.state.pending.retain(|p| p.until > now && value_of(game, p.setting) != Some(p.value));
        if self.state.order.as_ref().is_some_and(|(o, until)| *until <= now || *o == game.transport()) {
            self.state.order = None;
        }
        if game.end().is_some() && !self.watching {
            if self.page != Some(Page::End) {
                self.close_all();
                self.enter(Some(Page::End));
            }
            return Vec::new();
        } else if self.page == Some(Page::End) {
            self.close_all();
        }
        let number = game.selection_number();
        if self.selection != Some(number) {
            self.selection = Some(number);
            self.selected(&game.selection());
        }
        // The building may be gone, or be another one's by now.
        let selection = game.selection();
        let house = match &selection {
            Selection::House(h) => Some(h.id),
            _ => None,
        };
        let mode = match self.state.mode {
            Some(Mode::WorkArea(id) | Mode::Dock(id) | Mode::TradePlace { building: id, .. }) => Some(id) == house,
            _ => true,
        };
        if !mode {
            self.state.mode = None;
        }
        let gone = match self.page {
            Some(Page::Crush) => house.is_none(),
            Some(Page::Selected) => selection == Selection::Nothing,
            _ => false,
        };
        if gone {
            self.before.clear();
            self.enter(None);
        }
        let asked = self.question(game).map(|a| a.id);
        let is_new = asked.is_some() && asked != self.asked.map(|a| a.0);
        if asked != self.asked.map(|a| a.0) {
            self.asked = asked.map(|id| (id, now));
            if asked.is_none() && self.page == Some(Page::Asked) {
                self.close();
            }
            // (somebody who writes or is about to place something finds it over the map)
            if is_new && self.page != Some(Page::Asked) && !self.is_typing() && self.state.mode.is_none() && self.held.is_none() {
                self.show(Page::Asked);
            }
        }
        let newest = game.messages().last().map(|m| m.id);
        // Not for those that were there at the beginning.
        let came = is_new || newest > self.newest && self.newest.is_some();
        self.newest = newest.max(self.newest).or(Some(0));
        if came { vec![Action::Play(Click::Message)] } else { Vec::new() }
    }

    fn selected(&mut self, selection: &Selection) {
        let busy = matches!(self.state.mode, Some(Mode::Build(_)));
        match selection {
            Selection::Nothing => {
                if matches!(self.page, Some(Page::Selected | Page::Crush)) {
                    self.before.clear();
                    self.enter(None);
                }
            }
            _ if busy => {}
            // In a small view the page would hide the soldiers one wants to
            // lead.
            Selection::House(_) | Selection::Ship(_) => self.open_selected(),
            _ if self.small => {
                if matches!(self.page, Some(Page::Selected | Page::Crush)) {
                    self.close();
                }
            }
            _ => self.open_selected(),
        }
    }

    fn open_selected(&mut self) {
        if matches!(self.page, Some(Page::Letters | Page::Quit)) {
            return;
        }
        self.state.mode = None;
        self.before.clear();
        self.enter(Some(Page::Selected));
    }

    // --- Pointer ---

    pub fn event(&mut self, game: &dyn Game, event: Event) -> Reply {
        let mut out = Vec::new();
        let taken = match event {
            Event::Moved { x, y } => self.moved(game, (x.floor() as i32, y.floor() as i32), &mut out),
            Event::Pressed(b) => {
                self.keys = false;
                match b {
                    Button::Left => self.pressed(game, &mut out),
                    Button::Right => self.pressed_right(game, &mut out),
                    Button::Middle => self.covers(game, self.pointer),
                }
            }
            Event::Released(b) => self.released(game, b, &mut out),
            Event::Held(mods) => {
                self.mods = mods;
                false
            }
            Event::Wheel(by) => self.wheel(game, by, &mut out),
            Event::Letter(c) => self.letter(game, c, &mut out),
            Event::Key(k) => self.key(game, k, &mut out),
            Event::Focus(way) => self.focus(game, way, &mut out),
        };
        Reply { actions: out, taken }
    }

    fn own(&self, (x, y): (i32, i32)) -> (i32, i32) {
        (x.div_euclid(self.scale as i32), y.div_euclid(self.scale as i32))
    }

    /// Whether the interface lies over the map there.
    fn covers(&self, game: &dyn Game, at: Option<(i32, i32)>) -> bool {
        let Some((x, y)) = at.map(|p| self.own(p)) else { return false };
        let on_question = || [self.question_item(game), self.reminder(game)].iter().flatten().any(|i| i.at.contains(x, y));
        if self.page == Some(Page::End) || self.glance(game).is_some_and(|g| g.covers(x, y)) || on_question() {
            return true;
        }
        if !self.small {
            let p = panel(self.panel);
            // The upper part ends in a slanted edge.
            let slant = p.wedge * (p.map_height - y).max(0) / p.map_height;
            let beside = [self.beside(), self.large_map(game).map(|l| l.inset(-MAP_RIM))];
            return x < p.width + slant || beside.into_iter().flatten().any(|w| w.contains(x, y));
        }
        match self.placed(game) {
            Some(p) => p.area.contains(x, y),
            None => self.strip_area(self.strip_items(game).len() as i32).contains(x, y),
        }
    }

    /// The point of the map for a place on the small map at `at`.
    /// `strict`: only if the pointer is on it.
    fn map_point(game: &dyn Game, at: Rect, (x, y): (i32, i32), strict: bool) -> Option<Point> {
        let (w, h) = game.map_size();
        let down = (y - at.y) as f32 / at.h.max(1) as f32;
        let along = (x - at.x) as f32 / at.w.max(1) as f32 * 1.5 - 0.5 * (1.0 - down);
        let inside = |v: f32| (0.0..1.0).contains(&v);
        if strict && !(inside(down) && inside(along)) {
            return None;
        }
        let point = |v: f32, size: u16| ((v * size as f32).max(0.0) as u16).min(size.saturating_sub(1));
        Some(Point { x: point(along, w), y: point(down, h) })
    }

    /// The item below the pointer.
    fn item_at(&self, game: &dyn Game, items: &[Item], at: Option<(i32, i32)>) -> Option<usize> {
        let (x, y) = self.own(at?);
        let on = |i: &Item| {
            i.at.contains(x, y) && (!matches!(i.kind, Kind::Map) || Self::map_point(game, i.at, (x, y), true).is_some())
        };
        let live = items.iter().rposition(|i| on(i) && (i.is_live() || i.off || i.kind.is_button()));
        live.or_else(|| items.iter().rposition(|i| on(i) && (!i.tip.is_empty() || i.number.is_some())))
    }

    fn moved(&mut self, game: &dyn Game, to: (i32, i32), out: &mut Vec<Action>) -> bool {
        if self.pointer != Some(to) {
            self.keys = false;
        }
        self.pointer = Some(to);
        if self.page == Some(Page::Standing) {
            self.point_at_curves(game);
        }
        match self.held {
            Some(Held::Select { from, moved }) => {
                let far = (to.0 - from.0).abs().max((to.1 - from.1).abs());
                self.held = Some(Held::Select { from, moved: moved || far > CLICK });
            }
            Some(Held::Order { last, far }) => {
                let (dx, dy) = (to.0 - last.0, to.1 - last.1);
                let far = far + dx.abs() + dy.abs();
                if far <= CLICK {
                    self.held = Some(Held::Order { last, far: far.min(CLICK) });
                } else {
                    self.held = Some(Held::Order { last: to, far });
                    out.push(Action::Scroll { dx, dy });
                }
            }
            Some(Held::Map(map)) => self.press_map(game, map, false, out),
            Some(Held::Item(at)) if self.options.quick_bars => {
                // A bar follows the pointer.
                let shown = self.shown(game);
                if let Some(Item { kind: Kind::Bar { value, setting }, .. }) = shown.items.iter().find(|i| i.at == at) {
                    let new = item::bar_value(at, self.own(to).0);
                    if new != *value {
                        self.set(*setting, new as u16, out);
                    }
                }
            }
            Some(_) => {}
            None => return self.covers(game, self.pointer),
        }
        true
    }

    /// The mark in the curves goes with the pointer, and stays where it left them.
    fn point_at_curves(&mut self, game: &dyn Game) {
        let shown = self.shown(game);
        let Some((x, y)) = self.pointer.map(|p| self.own(p)) else { return };
        let found = shown.items.iter().find_map(|i| match &i.kind {
            Kind::Curves { of, course, .. } if i.at.contains(x, y) => Some((i.at, of.courses.get(*course)?)),
            _ => None,
        });
        if let Some((at, course)) = found {
            self.state.moment = Some(curves::moment(&self.look, shown.size, at, course, x));
        }
    }

    fn press_map(&mut self, game: &dyn Game, map: Rect, strict: bool, out: &mut Vec<Action>) {
        if let Some(at) = self.pointer
            && let Some(point) = Self::map_point(game, map, self.own(at), strict)
        {
            out.push(Action::GoTo(Spot::Map(point)));
        }
    }

    fn pressed(&mut self, game: &dyn Game, out: &mut Vec<Action>) -> bool {
        let Some(at) = self.pointer else { return false };
        self.in_panel = false;
        self.adjust = false;
        let (x, y) = self.own(at);
        if self.counting && !self.glance(game).is_some_and(|g| g.covers(x, y)) {
            // Beside the list: away with it.
            self.counting = false;
            if !self.covers(game, self.pointer) {
                self.held = Some(Held::Panel);
                return true;
            }
        }
        if !self.covers(game, self.pointer) {
            if self.small && self.page.is_some() {
                // Beside the window: away with it.
                self.close_all();
                self.held = Some(Held::Panel);
                return true;
            }
            self.held = Some(Held::Select { from: at, moved: false });
            return true;
        }
        if let Some(number) = self.glance(game).and_then(|g| g.number(x, y)) {
            self.held = Some(Held::Number(number));
            return true;
        }
        self.held = Some(Held::Panel);
        let items = self.shown(game).items;
        let Some(item) = self.item_at(game, &items, self.pointer).map(|i| &items[i]).filter(|i| i.is_live()) else {
            return true;
        };
        self.held = Some(Held::Item(item.at));
        match &item.kind {
            Kind::Bar { setting, .. } => self.set(*setting, item::bar_value(item.at, x) as u16, out),
            Kind::Map => {
                self.held = Some(Held::Map(item.at));
                self.press_map(game, item.at, true, out);
            }
            Kind::List { rows, first, .. } => {
                let row = (y - item.at.y - 2) / item::row_height(&self.look, self.picture_size());
                let row = row.max(0) as usize + first;
                if row < rows.len() {
                    (self.state.row, self.state.first) = (row, *first);
                    out.push(Action::Play(Click::Button));
                }
            }
            _ => {}
        }
        true
    }

    fn pressed_right(&mut self, game: &dyn Game, out: &mut Vec<Action>) -> bool {
        let Some(at) = self.pointer else { return false };
        if !self.covers(game, self.pointer) {
            self.held = Some(Held::Order { last: at, far: 0 });
            return true;
        }
        let (x, y) = self.own(at);
        if let Some(what) = self.glance(game).and_then(|g| g.at(x, y)) {
            out.push(Action::Find(what));
            return true;
        }
        // On the small map: go there.
        let items = self.shown(game).items;
        let item = self.item_at(game, &items, self.pointer).map(|i| &items[i]);
        if let Some(Item { kind: Kind::Map, at: map, .. }) = item
            && self.state.mode.is_none()
            && let Some(point) = Self::map_point(game, *map, self.own(at), true)
        {
            out.push(Action::Go { at: Spot::Map(point), how: self.go() });
        }
        self.state.mode = None;
        true
    }

    fn go(&self) -> Go {
        match self.mods {
            Mods { ctrl: true, .. } => Go::Straight,
            Mods { shift: true, .. } => Go::Then,
            Mods { alt: true, .. } => Go::Patrol,
            _ => Go::Normal,
        }
    }

    fn released(&mut self, game: &dyn Game, button: Button, out: &mut Vec<Action>) -> bool {
        let Some(held) = self.held else { return false };
        let right = matches!(held, Held::Order { .. });
        if button == Button::Middle || right != (button == Button::Right) {
            return false;
        }
        self.held = None;
        let Some(at) = self.pointer else { return true };
        let spot = |(x, y)| Spot::View { x, y };
        match held {
            Held::Item(place) => {
                let items = self.shown(game).items;
                let item = self.item_at(game, &items, self.pointer).map(|i| &items[i]);
                if let Some(item) = item.filter(|i| i.at == place && i.is_live() && i.kind.is_button()) {
                    self.press(game, item.act.clone(), out);
                }
            }
            Held::Number(from) => {
                let (x, y) = self.own(at);
                let glance = self.glance(game);
                match glance.as_ref().and_then(|g| g.number(x, y)) {
                    Some(to) if to == from => self.press(game, Act::Counting, out),
                    // (pulled to another place)
                    Some(to) => {
                        let mut all = glance.map(|g| g.shown).unwrap_or_default();
                        wusel_gpu::rows::put(&mut all, from, to);
                        out.push(Action::CountAll(all));
                    }
                    None => {}
                }
            }
            Held::Order { far, .. } if far <= CLICK => {
                if self.state.mode.take().is_none() {
                    out.push(Action::Go { at: spot(at), how: self.go() });
                }
            }
            Held::Select { from, moved } => {
                if let Some(mode) = self.state.mode {
                    self.use_mode(mode, spot(at), out);
                    return true;
                }
                let near = |p: (i32, i32)| (p.0 - at.0).abs().max((p.1 - at.1).abs()) <= CLICK;
                let double = self.options.double_click
                    && !moved
                    && self.last_click.is_some_and(|(p, t)| near(p) && self.now.saturating_sub(t) < DOUBLE_CLICK_MS);
                self.last_click = (!moved && !double).then_some((at, self.now));
                let how = match self.mods {
                    Mods { alt: true, .. } => Pick::SameKind,
                    Mods { ctrl: true, .. } => Pick::AllNear,
                    Mods { shift: true, .. } => Pick::Add,
                    _ if double => Pick::SameKind,
                    _ => Pick::Only,
                };
                let from = if moved { from } else { at };
                out.push(Action::Select { from: spot(from), to: spot(at), how });
            }
            _ => {}
        }
        true
    }

    /// A click on the map while it has a special meaning.
    fn use_mode(&mut self, mode: Mode, at: Spot, out: &mut Vec<Action>) {
        let stay = match mode {
            Mode::Build(house) => {
                out.push(Action::Build { house, at });
                self.options.keep_placing || self.mods.shift
            }
            // Until a right click, says the manual.
            Mode::WorkArea(building) => {
                out.push(Action::SetWorkArea { building, at });
                true
            }
            Mode::Miracle(miracle) => {
                out.push(Action::Miracle { miracle, at });
                false
            }
            Mode::Dock(building) => {
                out.push(Action::PlaceDock { building, at });
                false
            }
            Mode::TradePlace { building, number } => {
                out.push(Action::SetTradePlace { building, number, at });
                false
            }
        };
        if !stay {
            self.state.mode = None;
        }
    }

    fn wheel(&mut self, game: &dyn Game, by: i32, out: &mut Vec<Action>) -> bool {
        if !self.covers(game, self.pointer) {
            return false;
        }
        let shown = self.shown(game);
        let Some(item) = self.item_at(game, &shown.items, self.pointer).map(|i| &shown.items[i]) else { return true };
        match (&item.kind, item.number) {
            (Kind::List { rows, first, .. }, _) => {
                let last = rows.len().saturating_sub(1);
                self.state.first = first.saturating_add_signed(-by as isize).min(last);
                // The chosen row stays among those that are seen.
                let seen = item::visible_rows(&self.look, self.picture_size(), item.at);
                let first = self.state.first;
                self.state.row = self.state.row.clamp(first, (first + seen - 1).min(last).max(first));
            }
            (Kind::Bar { value, setting }, _) if self.options.quick_bars => self.step(*setting, *value as u16, 5 * by, out),
            (_, Some((setting, value))) if self.options.quick_bars => self.step(setting, value, by, out),
            _ => {}
        }
        true
    }

    // --- Doing ---

    fn step(&mut self, setting: Setting, now: u16, by: i32, out: &mut Vec<Action>) {
        let to = (now as i32 + by).clamp(0, setting.max() as i32) as u16;
        if to != now && now != crate::game::UNLIMITED {
            self.set(setting, to, out);
        }
    }

    fn set(&mut self, setting: Setting, value: u16, out: &mut Vec<Action>) {
        self.state.pending.retain(|p| p.setting != setting);
        self.state.pending.push(Pending { setting, value, until: self.now + PENDING_MS });
        out.push(Action::Set(setting, value));
    }

    /// Presses a button, with its sound.
    fn press(&mut self, game: &dyn Game, act: Act, out: &mut Vec<Action>) {
        out.push(Action::Play(Click::Button));
        self.run(game, act, out);
    }

    fn run(&mut self, game: &dyn Game, act: Act, out: &mut Vec<Action>) {
        match act {
            Act::Nothing => {}
            Act::Game(Action::Set(setting, value)) => self.set(setting, value, out),
            Act::Game(Action::KeepWatching) => {
                self.watching = true;
                out.push(Action::KeepWatching);
                self.close_all();
            }
            Act::Game(a @ Action::Load(_)) => {
                out.push(a);
                self.close_all();
            }
            Act::Game(Action::Answer { question, choice }) => {
                // (nobody means what lies there since a moment ago)
                if self.now >= self.asked.map_or(0, |a| a.1) + ANSWER_MS {
                    out.push(Action::Answer { question, choice });
                    self.answered = Some(question);
                    self.close();
                }
            }
            Act::Game(a) => out.push(a),
            Act::All(all) => all.into_iter().for_each(|a| self.run(game, a, out)),
            Act::Show(page) => {
                if page == Page::Letters {
                    self.state.text.clear();
                }
                self.show(page);
            }
            // The table is only left to watch on.
            Act::Close if self.page == Some(Page::End) => self.run(game, Act::Game(Action::KeepWatching), out),
            Act::Close => {
                self.close();
                if self.small && self.page.is_none() {
                    self.in_panel = false;
                }
            }
            Act::Fold(n) => {
                self.fold = n;
                self.chosen = None;
            }
            Act::Good(good) => self.choose(good),
            Act::First(n) => {
                self.state.first = n;
                // (its buttons stay where they are)
                if self.page != Some(Page::Standing) {
                    self.chosen = None;
                }
            }
            Act::Order(order) => {
                self.state.order = Some((order.clone(), self.now + PENDING_MS));
                out.push(Action::SetTransport(order));
            }
            Act::Mode(mode) => {
                self.state.mode = Some(mode);
                if self.small {
                    // The map has to be seen.
                    self.before.clear();
                    self.enter(None);
                }
                self.in_panel = false;
            }
            Act::NoMode => self.state.mode = None,
            Act::Message(id) => {
                let at = game.messages().iter().find(|m| m.id == id).and_then(|m| m.at);
                out.push(Action::ReadMessage(id));
                out.extend(at.map(|p| Action::GoTo(Spot::Map(p))));
                self.show_message(id);
            }
            Act::Return => {
                out.push(Action::GoBack);
                self.close();
            }
            Act::MapLand => {
                self.show.land = match self.show.land {
                    Land::Landscape => Land::Players,
                    Land::Players => Land::Simple,
                    Land::Simple => Land::Landscape,
                }
            }
            Act::MapSettlers => {
                self.show.settlers = match self.show.settlers {
                    Dots::Soldiers => Dots::All,
                    Dots::All => Dots::None,
                    Dots::None => Dots::Soldiers,
                }
            }
            Act::MapBuildings => self.show.buildings = !self.show.buildings,
            Act::Enlarge => self.enlarge_map(game),
            Act::Counting => self.counting = !self.counting,
            Act::Targets => self.state.targets = !self.state.targets,
            Act::Ranks => (self.state.ranks, self.fold) = (!self.state.ranks, 0),
            Act::Write => self.write(game.settings().hears),
            Act::Letter(c) => self.typed(c),
            Act::Erase => {
                self.state.text.pop();
            }
            Act::Send => self.send(out),
        }
    }

    fn choose(&mut self, good: Good) {
        if let Some(page) = self.page {
            self.state.choose(page, good);
        }
    }

    /// The line at the bottom: which one since the beginning, what is in it, how long it may
    /// be, and where it is in the interface's pixels.
    pub fn writing(&self) -> Option<(u32, &str, usize, Rect)> {
        self.typing.then(|| (self.turns, self.state.text.as_str(), TEXT_LENGTH, self.line()))
    }

    /// Somebody put the system's keyboard away. What they wrote waits.
    pub fn stop_writing(&mut self) {
        self.kept = std::mem::take(&mut self.typing);
    }

    /// Begins to write to `to`. Whoever uses a controller, or a finger in a
    /// small view, gets letters to choose.
    fn write(&mut self, to: Hearers) {
        self.state.to = to;
        self.turns += 1;
        if !std::mem::take(&mut self.kept) {
            self.state.text.clear();
        }
        if !self.system_keyboard && (self.small || self.keys && self.in_panel) {
            if self.page != Some(Page::Letters) {
                self.show(Page::Letters);
            }
        } else {
            self.typing = true;
        }
    }

    fn typed(&mut self, c: char) {
        if !c.is_control() && self.state.text.chars().count() < TEXT_LENGTH && !(c == ' ' && self.state.text.is_empty()) {
            self.state.text.push(c);
        }
    }

    fn send(&mut self, out: &mut Vec<Action>) {
        let text = std::mem::take(&mut self.state.text).trim().to_string();
        if !text.is_empty() {
            out.push(Action::Say { text, to: self.state.to });
        }
        self.typing = false;
        if self.page == Some(Page::Letters) {
            self.close();
        }
    }

    // --- Keys ---

    fn letter(&mut self, game: &dyn Game, c: char, out: &mut Vec<Action>) -> bool {
        if self.is_typing() {
            self.typed(c);
            return true;
        }
        if self.page == Some(Page::End) {
            return true;
        }
        if let Some((main, tab)) = tab_for_letter(c) {
            let page = Page::TABS[main][tab];
            if !(self.small && self.page == Some(page)) {
                self.press(game, Act::Show(page), out);
            } else {
                self.close_all();
            }
            return true;
        }
        match Key::for_letter(c) {
            Some(key) => self.key(game, key, out),
            None => false,
        }
    }

    fn key(&mut self, game: &dyn Game, key: Key, out: &mut Vec<Action>) -> bool {
        let over = self.page == Some(Page::End);
        match key {
            Key::Confirm => return self.confirm(game, out),
            Key::Back => self.back(out),
            Key::Next | Key::Previous => return self.turn(game, key == Key::Next, out),
            _ if over => {}
            Key::Bar => {
                self.in_panel = !self.wants_keys();
                self.keys = self.in_panel;
                self.adjust = false;
                if self.in_panel {
                    self.choose_first(game);
                } else if self.small {
                    self.close_all();
                }
            }
            Key::Erase => {
                if !self.is_typing() {
                    return false;
                }
                self.state.text.pop();
            }
            Key::PanelSize(n) => {
                let size = Size::ALL.get(n as usize).copied();
                self.preferred = size.filter(|_| self.preferred != size);
                let (w, h, seat, scale) = self.view;
                self.resize(w, h, seat, scale);
            }
            Key::ChatAll => self.write(Hearers::All),
            Key::ChatAllies => self.write(Hearers::Allies),
            Key::SkipMinute => {
                if game.status().alone {
                    out.push(Action::SkipMinute);
                }
            }
            Key::Louder | Key::Quieter => {
                let now = self.ctx(game).now(Setting::Effects, game.settings().effects as u16);
                self.step(Setting::Effects, now, if key == Key::Louder { 10 } else { -10 }, out);
            }
            Key::Pause => out.push(Action::TogglePause),
            Key::Wounded => out.push(Action::SelectWounded),
            Key::Group(n) if self.mods.alt => out.push(Action::SetGroup(n)),
            Key::Group(number) => {
                // The second press shows the group.
                let center = self.last_group.is_some_and(|(n, t)| n == number && self.now.saturating_sub(t) < 2 * DOUBLE_CLICK_MS);
                self.last_group = Some((number, self.now));
                out.push(Action::SelectGroup { number, center });
            }
        }
        true
    }

    fn back(&mut self, out: &mut Vec<Action>) {
        let menu = self.page.is_some_and(|p| p.tab().is_some());
        match () {
            _ if self.page == Some(Page::End) => {}
            _ if self.typing => {
                self.typing = false;
                self.state.text.clear();
            }
            _ if self.counting => self.counting = false,
            _ if self.adjust => self.adjust = false,
            _ if self.state.mode.is_some() => self.state.mode = None,
            _ if self.is_map_large() => self.large = false,
            _ if self.page == Some(Page::Selected) => {
                out.push(Action::Deselect);
                self.close_all();
            }
            _ if self.page.is_some() && (self.small || !menu) => self.close(),
            _ if self.in_panel => self.in_panel = false,
            _ if self.options.client_asks => out.push(Action::AskToLeave),
            _ => self.show(Page::Quit),
        }
    }

    /// The next or previous page: first the parts of this one, then the tabs.
    fn turn(&mut self, game: &dyn Game, next: bool, out: &mut Vec<Action>) -> bool {
        if self.page == Some(Page::Standing) {
            let large = (!self.small).then_some(self.panel);
            let count = game.standing().map_or(0, |s| standing::count(&self.look, self.size, large, &s));
            let now = self.state.first.min(count.saturating_sub(1));
            let to = if next { (now + 1).min(count.saturating_sub(1)) } else { now.saturating_sub(1) };
            if to != now {
                self.press(game, Act::First(to), out);
            }
            return true;
        }
        if self.page == Some(Page::End) || self.page == Some(Page::Letters) || self.small {
            let folds = self.placed(game).map_or(1, |p| p.folds);
            let to = if next { self.fold + 1 } else { self.fold.wrapping_sub(1) };
            if to < folds {
                self.press(game, Act::Fold(to), out);
                self.choose_first(game);
                return true;
            }
            if matches!(self.page, Some(Page::End | Page::Letters)) {
                return true;
            }
        }
        let tab = self.page.and_then(Page::tab);
        let (main, tab) = match tab {
            Some((main, tab)) => {
                let n = (main * 4 + tab + if next { 1 } else { 11 }) % 12;
                (n / 4, n % 4)
            }
            None => self.last[self.main].tab().unwrap_or((0, 0)),
        };
        self.press(game, Act::Show(Page::TABS[main][tab]), out);
        self.keys = true;
        self.in_panel = true;
        self.choose_first(game);
        true
    }

    /// The items keys can choose.
    fn choices(items: &[Item]) -> Vec<usize> {
        (0..items.len()).filter(|i| items[*i].is_live()).collect()
    }

    /// The first control of the page itself; the tabs are reached from there.
    fn choose_first(&mut self, game: &dyn Game) {
        let items = self.shown(game).items;
        let own = match self.placed(game) {
            Some(p) if p.items.iter().any(Item::is_live) => items.len() - p.items.len(),
            _ => 0,
        };
        // Below the tabs and buttons in a window's head.
        let head = if self.small && self.page.is_some() { self.placed(game).map_or(0, |p| p.area.y + layout::HEAD) } else { 0 };
        let live: Vec<usize> = Self::choices(&items).into_iter().filter(|i| *i >= own).collect();
        let first = live.iter().filter(|i| items[**i].at.y >= head).min_by_key(|i| (items[**i].at.y, items[**i].at.x));
        self.chosen = first.or(live.first()).map(|i| items[*i].at);
    }

    /// The chosen item; the nearest one if it is no longer there.
    fn choice(&self, items: &[Item]) -> Option<usize> {
        let at = self.chosen?;
        let live = Self::choices(items);
        let same = live.iter().find(|i| items[**i].at == at);
        let far = |r: Rect| (r.center().0 - at.center().0).pow(2) + (r.center().1 - at.center().1).pow(2);
        same.or_else(|| live.iter().min_by_key(|i| far(items[**i].at))).copied()
    }

    fn focus(&mut self, game: &dyn Game, way: Way, out: &mut Vec<Action>) -> bool {
        if self.typing || !self.wants_keys() {
            return false;
        }
        let was = self.keys;
        self.keys = true;
        if self.chosen.is_none() {
            self.choose_first(game);
            return true;
        }
        let items = self.shown(game).items;
        let Some(from) = self.choice(&items) else { return true };
        if !was {
            // The mouse was used in between: first show where we are.
            self.chosen = Some(items[from].at);
            return true;
        }
        if self.adjust {
            let by = match way {
                Way::Right | Way::Up => 1,
                Way::Left | Way::Down => -1,
            };
            match &items[from].kind {
                Kind::Bar { value, setting } => self.step(*setting, *value as u16, 5 * by, out),
                Kind::List { rows, picked, .. } => {
                    self.state.row = picked.saturating_add_signed(-by as isize).min(rows.len().saturating_sub(1));
                }
                Kind::Map => {
                    let (w, h) = (self.view.0 as i32 / 2, self.view.1 as i32 / 2);
                    let (dx, dy) = match way {
                        Way::Up => (0, -h),
                        Way::Down => (0, h),
                        Way::Left => (-w, 0),
                        Way::Right => (w, 0),
                    };
                    out.push(Action::Scroll { dx, dy });
                }
                Kind::Curves { of, course, moment } => {
                    let long = of.courses.get(*course).map_or(60, curves::length);
                    let by = by * (long / 40).max(10) as i32;
                    self.state.moment = Some(moment.unwrap_or(long).min(long).saturating_add_signed(by).min(long));
                }
                _ => self.adjust = false,
            }
            return true;
        }
        if let Some(to) = neighbour(&items, &Self::choices(&items), from, way) {
            self.chosen = Some(items[to].at);
        }
        true
    }

    fn confirm(&mut self, game: &dyn Game, out: &mut Vec<Action>) -> bool {
        if self.typing {
            self.send(out);
            return true;
        }
        if !(self.keys && self.wants_keys()) {
            // The return key without a choice.
            if self.page == Some(Page::Letters) {
                self.send(out);
            } else if self.page != Some(Page::End) {
                self.write(game.settings().hears);
            }
            return true;
        }
        let items = self.shown(game).items;
        let Some(i) = self.choice(&items) else { return true };
        self.chosen = Some(items[i].at);
        match &items[i].kind {
            kind if kind.is_button() => {
                let page = self.page;
                self.press(game, items[i].act.clone(), out);
                self.keys = true;
                if self.page != page && self.wants_keys() {
                    self.choose_first(game);
                }
            }
            _ => self.adjust = !self.adjust,
        }
        true
    }

    // --- Painting ---

    /// The pointer. The original has the computer's own arrow, also while a house is placed; only
    /// the place of a miracle is chosen with a picture.
    pub fn cursor(&self) -> Pic {
        match self.state.mode {
            Some(Mode::Miracle(_)) => Pic::File(PictureRef::settler(4, 16, 0)),
            _ => Pic::Arrow(self.options.pointer_size.clamp(10, 1000) as u16),
        }
    }

    /// Somebody's pointer is to be seen, and what clicks is not chosen with keys.
    pub fn has_pointer(&self) -> bool {
        self.show_pointer && !self.keys && self.pointer.is_some()
    }

    /// The pointer above everything else, in the pixels of the screen: it is not enlarged with the
    /// interface.
    pub fn paint_pointer(&self) -> Vec<Draw> {
        let Some(at) = self.pointer.filter(|_| self.has_pointer() && self.options.pointer_size > 0) else { return Vec::new() };
        let mut p = Painter::new(&self.look, Size::Small);
        match self.cursor() {
            arrow @ Pic::Arrow(_) => p.pic(arrow, at.0, at.1, [255; 4]),
            pic => {
                let s = self.look.size(pic);
                p.pointer(pic, (-s.ox, -s.oy), at, self.options.pointer_size);
            }
        }
        p.out
    }

    /// Everything of one frame but the pointer ([`Self::paint_pointer`]), in the interface's own
    /// pixels: enlarge it by [`Self::scale`].
    pub fn paint(&self, game: &dyn Game) -> Vec<Draw> {
        let shown = self.shown(game);
        let mut p = Painter::new(&self.look, shown.size);
        let view = rect(0, 0, self.size.0, self.size.1);
        if let Some(at) = shown.large {
            paint_window(&mut p, at.inset(-MAP_RIM));
            self.paint_map(game, &mut p, at);
        }
        self.paint_over_map(game, &mut p, shown.window);
        if self.page == Some(Page::End) {
            // The rest of the screen is dark.
            p.fill(view, [0, 0, 0, if self.small { 120 } else { 255 }]);
        } else if !self.small {
            self.paint_panel(game, &mut p);
        } else if self.strip_shown() {
            paint_window(&mut p, self.strip_area(shown.strip as i32));
        }
        if let Some(glance) = self.glance(game) {
            glance.paint(&mut p);
        }
        if self.page != Some(Page::End) {
            self.paint_fingers(&mut p);
        }
        if let Some(window) = shown.window {
            // The table has a picture of its own.
            let own = shown.items.first().is_some_and(|i| matches!(i.kind, Kind::Pic { .. }) && i.at == window);
            if !own {
                paint_window(&mut p, window);
            }
        }
        let keys = self.keys && self.wants_keys() && !self.typing;
        let chosen = if keys { self.choice(&shown.items) } else { None };
        let over = if self.keys { None } else { self.item_at(game, &shown.items, self.pointer) };
        for (i, item) in shown.items.iter().enumerate() {
            let down = matches!(self.held, Some(Held::Item(at)) if at == item.at);
            let touch = Touch { over: over == Some(i), down };
            if !matches!(item.kind, Kind::Map) {
                item::draw(&mut p, item, touch);
            } else if self.small {
                self.paint_map(game, &mut p, item.at);
            }
        }
        if let (Some(Held::Number(from)), Some(at), Some(glance)) = (self.held, self.pointer, self.glance(game)) {
            glance.paint_pull(&mut p, from, self.own(at));
        }
        if let Some(i) = chosen {
            item::draw_ring(&mut p, shown.items[i].at, self.adjust);
        }
        if self.typing {
            self.paint_typing(&mut p);
        }
        if self.held.is_none() || matches!(self.held, Some(Held::Item(_))) {
            let hint = match (chosen, over) {
                // Beside the panel, or at the lower edge: not over what is
                // chosen from.
                (Some(i), _) if self.small => Some((i, (shown.items[i].at.x, self.size.1))),
                (Some(i), _) => Some((i, (panel(self.panel).width + 12, shown.items[i].at.y.max(panel(self.panel).map_height)))),
                (_, Some(i)) => self.pointer.map(|p| self.own(p)).map(|(x, y)| (i, (x + 20, y + 4))),
                _ => None,
            };
            if let Some((i, at)) = hint {
                let item = &shown.items[i];
                let value = match (&item.kind, self.pointer) {
                    (Kind::Chart { values }, Some(p)) => item::chart_value(item.at, values, self.own(p).0),
                    _ => None,
                };
                match value {
                    Some((n, ago)) => self.paint_hint(&mut p, &fill(&item.tip, &[n.to_string(), ago.to_string()]), at),
                    None => self.paint_hint(&mut p, &item.tip, at),
                }
            }
        }
        p.out
    }

    fn paint_fingers(&self, p: &mut Painter) {
        for b in &self.fingers {
            fingers::draw(p, b);
        }
        // (over the others)
        if let Some(b) = self.fingers.iter().find(|b| b.held) {
            let wide = self.look.width(Font::Text, p.size, &b.name);
            self.paint_hint(p, &b.name, (b.at[0] - wide - 10, b.at[1] + 4));
        }
    }

    fn paint_hint(&self, p: &mut Painter, tip: &str, (x, y): (i32, i32)) {
        if tip.is_empty() {
            return;
        }
        let line = self.look.height(Font::Text, p.size);
        // In small views the hint has a place of its own, below everything.
        let y = match self.small {
            true if self.strip_shown() => self.size.1 - STRIP - line - 5,
            true => self.size.1,
            false => y,
        };
        // Long ones in several lines, within the view.
        let lines = self.look.wrap(Font::Text, p.size, tip, (self.size.0 / 2).max(150));
        let width = lines.iter().map(|l| self.look.width(Font::Text, p.size, l)).max().unwrap_or(0);
        let view = rect(0, 0, self.size.0, self.size.1).inset(2);
        let at = rect(x, y, width + 2, line * lines.len() as i32).kept_in(view);
        if self.small || self.keys {
            // Without a pointer it needs something to stand out from.
            p.fill(at.inset(-2), [0, 0, 0, 170]);
        }
        for (i, l) in lines.iter().enumerate() {
            p.text(Font::Text, l, at.x, at.y + line * i as i32, Align::Left, WHITE);
        }
    }

    fn paint_panel(&self, game: &dyn Game, p: &mut Painter) {
        let s = self.panel;
        let places = panel(s);
        let shade = [255; 4];
        // Black behind the slanted map.
        for y in 0..places.map_height {
            let slant = places.wedge * (places.map_height - y) / places.map_height;
            p.fill(rect(0, y, places.width + slant, 1), [0, 0, 0, 255]);
        }
        self.paint_map(game, p, places.map);
        let picture = |link: PictureRef| Pic::File(link.sized(s as u8));
        p.pic(picture(pics::PANEL_LEFT_OF_MINIMAP), 0, 0, shade);
        p.pic(picture(pics::PANEL_RIGHT_OF_MINIMAP), places.width, 0, shade);
        let extra = self.extra as u16;
        p.pic(Pic::Panel { size: s, extra }, 0, places.map_height, shade);
        p.pic(Pic::PanelEdge { size: s, extra }, places.width, places.map_height, shade);
        // The numbers of the match stand on the stone below the buttons, along the slanted edge
        // of the map, which goes one to the left with each two down.
        let line = self.look.height(Font::Small, p.size);
        let mut y = places.buildings.1 + places.map_button.1 + 4;
        for text in game.numbers().into_iter().filter(|_| self.numbers_at_map()) {
            let edge = places.map.x + (places.map.bottom() - y - line) / 2 - 5;
            let x = (edge - self.look.width(Font::Small, p.size, &text)).max(4);
            p.text(Font::Small, &text, x, y, Align::Left, WHITE);
            y += line;
        }
    }

    fn paint_map(&self, game: &dyn Game, p: &mut Painter, at: Rect) {
        let k = self.scale;
        let Some(map) = game.minimap(self.show, at.w as u32 * k, at.h as u32 * k) else { return };
        let picture = |v: f32, from: i32, size: i32| from + (v.clamp(0.0, 1.0) * size as f32).round() as i32;
        let [l, t, r, b] = map.view;
        let frame = rect(picture(l, at.x, at.w), picture(t, at.y, at.h), 0, 0);
        let (right, bottom) = (picture(r, at.x, at.w), picture(b, at.y, at.h));
        p.picture(map.image, at);
        p.clip(at);
        p.frame(rect(frame.x, frame.y, (right - frame.x).max(3), (bottom - frame.y).max(3)), 1, [255; 3]);
        p.unclip();
    }

    /// Where the map is seen beside the interface.
    fn free(&self) -> Rect {
        if self.small {
            let below = if self.strip_shown() { STRIP } else { 0 };
            return rect(0, 0, self.size.0, self.size.1 - below);
        }
        let p = panel(self.panel);
        let x = p.width + p.wedge;
        rect(x, 0, self.size.0 - x, self.size.1)
    }

    /// What is written over the map: chat, what to click, the clock.
    fn paint_over_map(&self, game: &dyn Game, p: &mut Painter, window: Option<Rect>) {
        if let (Some(Held::Select { from, moved: true }), None, Some(to)) = (self.held, self.state.mode, self.pointer) {
            let (a, b) = (self.own(from), self.own(to));
            let area = rect(a.0.min(b.0), a.1.min(b.1), (a.0 - b.0).abs() + 1, (a.1 - b.1).abs() + 1);
            p.frame(area, 1, [255; 3]);
        }
        let free = self.free();
        let cx = self.ctx(game);
        let line = self.look.height(Font::Text, p.size);
        let glance = self.glance(game);
        let mut y = glance.as_ref().map_or(0, |g| g.bar.bottom()) + 6;
        let mut below = y;
        for (n, text) in game.goal().iter().enumerate() {
            let text = self.look.shorten(Font::Text, p.size, text, free.w - 16);
            let width = self.look.width(Font::Text, p.size, &text);
            let at = rect(free.right() - 8 - width, below, width, line);
            below += line;
            if window.is_none_or(|w| !w.inset(-3).overlaps(at)) {
                p.fill(at.inset(-2), [0, 0, 0, 110]);
                p.text(Font::Text, &text, at.x, at.y, Align::Left, if n == 0 { GOLD } else { WHITE });
            }
        }
        if self.small {
            // (no room beside it)
            y = below;
        }
        let mode = self.state.mode.map(|m| match m {
            Mode::Build(house) => cx.house_name(house, game.people(), game.guest()),
            Mode::WorkArea(_) => cx.t(234),
            Mode::Miracle(_) => cx.t(266),
            Mode::Dock(_) => cx.t(149),
            Mode::TradePlace { number, .. } => cx.t(286 + number.min(3) as u16),
        });
        // The panel shows which building it is.
        let mode = mode.filter(|_| self.small || !matches!(self.state.mode, Some(Mode::Build(_))));
        let status = game.status();
        let paused = status.paused.then(|| cx.t(290));
        for text in mode.into_iter().chain(paused) {
            let text = self.look.shorten(Font::Title, p.size, text, free.w - 12);
            p.text(Font::Title, &text, free.center().0, y, Align::Center, WHITE);
            y += self.look.height(Font::Title, p.size) + 2;
        }
        if self.page != Some(Page::End) {
            let players = game.players();
            let lines = game.chat();
            for l in lines.iter().skip(lines.len().saturating_sub(6)) {
                let from = players.iter().find(|p| Some(p.number) == l.from);
                let mut x = free.x + 8;
                if let Some(from) = from {
                    let name = format!("{}: ", from.name);
                    p.text(Font::Text, &name, x, y, Align::Left, system::readable(from.color));
                    x += self.look.width(Font::Text, p.size, &name);
                }
                for part in self.look.wrap(Font::Text, p.size, &system::words_of(&self.look, &l.text), free.right() - x - 8) {
                    p.text(Font::Text, &part, x, y, Align::Left, WHITE);
                    y += line;
                }
            }
        }
        // The time that is left, and the numbers that have no place at the small map.
        let mut corner: Vec<String> = status.left.map(glance::time).into_iter().collect();
        if !self.numbers_at_map() {
            corner.extend(game.numbers());
        }
        if !corner.is_empty() {
            let text = corner.join("  ");
            let width = self.look.width(Font::Text, p.size, &text);
            let at = rect(free.right() - 8 - width, self.size.1 - line - 6, width, line);
            // Not half behind a window.
            if window.is_none_or(|w| !w.inset(-3).overlaps(at)) {
                p.text(Font::Text, &text, at.x, at.y, Align::Left, WHITE);
            }
        }
    }

    fn line(&self) -> Rect {
        let free = self.free();
        let line = self.look.height(Font::Text, self.picture_size());
        rect(free.x + 6, self.size.1 - 2 * line - 14, free.w - 12, line + 6)
    }

    fn paint_typing(&self, p: &mut Painter) {
        let edit = Item::new(self.line(), Kind::Edit { text: self.state.text.clone() });
        item::draw(p, &edit, Touch::default());
    }
}

/// Cloth with a line of gold around it, as in the panel.
fn paint_window(p: &mut Painter, at: Rect) {
    p.fill(at.inset(-3), [0, 0, 0, 130]);
    p.tiled(Pic::Cloth, at, [255; 4]);
    p.frame(at, 1, [70, 55, 10]);
    p.frame(at.inset(1), 1, GOLD);
    p.frame(at.inset(2), 1, [70, 55, 10]);
}

/// The value the game has for a setting.
fn value_of(game: &dyn Game, setting: Setting) -> Option<u16> {
    let army = game.army();
    let settings = game.settings();
    let house = || match game.selection() {
        Selection::House(h) => Some(h),
        _ => None,
    };
    Some(match setting {
        Setting::Share(good, house) => return game.shares(good).iter().find(|s| s.0 == house).map(|s| s.1 as u16),
        Setting::Production(good) => game.production(good).1 as u16,
        Setting::Ordered(good) => game.production(good).0 as u16,
        Setting::Target(building, good) => return game.target(building, good),
        Setting::Recruit(arm) => army.ordered[arm as usize] as u16,
        Setting::Carriers => game.professions().carriers as u16,
        Setting::Diggers => game.professions().diggers as u16,
        Setting::Builders => game.professions().builders as u16,
        Setting::Trade(id, good) => match house().filter(|h| h.id == id)?.inside {
            Inside::Trade(t) => t.goods.iter().find(|g| g.0 == good).map_or(0, |g| g.1),
            _ => return None,
        },
        Setting::Garrison(id, arm) => match house().filter(|h| h.id == id)?.inside {
            Inside::Soldiers(g) => g.count[arm as usize] as u16,
            _ => return None,
        },
        Setting::Effects => settings.effects as u16,
        Setting::Music => settings.music as u16,
        Setting::Messages => settings.messages as u16,
        Setting::ScrollSpeed => settings.scroll_speed as u16,
    })
}

/// The control the choice goes to from `from`. If there is none in this
/// direction, left and right go on in the order of reading.
fn neighbour(items: &[Item], live: &[usize], from: usize, way: Way) -> Option<usize> {
    let a = items[from].at;
    let (ax, ay) = a.center();
    // Distance of two spans; 0 when they overlap.
    let apart = |a0: i32, a1: i32, b0: i32, b1: i32| (b0 - a1).max(a0 - b1).max(0);
    let best = live
        .iter()
        .filter(|i| **i != from)
        .filter_map(|i| {
            let b = items[*i].at;
            let (bx, by) = b.center();
            let (ahead, aside, off) = match way {
                Way::Right => (b.x - a.x, apart(a.y, a.bottom(), b.y, b.bottom()), (by - ay).abs()),
                Way::Left => (a.right() - b.right(), apart(a.y, a.bottom(), b.y, b.bottom()), (by - ay).abs()),
                Way::Down => (b.y - a.y, apart(a.x, a.right(), b.x, b.right()), (bx - ax).abs()),
                Way::Up => (a.bottom() - b.bottom(), apart(a.x, a.right(), b.x, b.right()), (bx - ax).abs()),
            };
            let side = matches!(way, Way::Left | Way::Right);
            // Left and right stay in the row.
            (ahead > 0 && (!side || aside == 0)).then_some((ahead * 4 + aside * 8 + off, *i))
        })
        .min();
    if let Some((_, i)) = best {
        return Some(i);
    }
    let key = |i: usize| (items[i].at.y, items[i].at.x, i);
    match way {
        Way::Right => live.iter().copied().filter(|i| key(*i) > key(from)).min_by_key(|i| key(*i)),
        Way::Left => live.iter().copied().filter(|i| key(*i) < key(from)).max_by_key(|i| key(*i)),
        _ => None,
    }
}

#[cfg(test)]
#[path = "ui_tests.rs"]
mod tests;
