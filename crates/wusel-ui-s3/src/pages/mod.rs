//! What is on the pages. Each function describes one page of the original's
//! panel with its controls at their places there, in pixels of the middle size
//! (the page has 157 x 288 of them); [`crate::layout`] turns that into places
//! on the screen, also for small views.

pub mod end;
mod goods;
mod house;
mod people;
pub mod standing;
pub(crate) mod system;
mod units;

use crate::{
    game::{Action, Color, Game, Good, Hearers, Id, People, Setting, Settler, UNLIMITED},
    geom::{Rect, rect},
    guest::Guest,
    item::{Act, Item, button},
    kinds::{Arm, House, Miracle, ammunition, is_made_by, settler_icon},
    layout::Sheet,
    look::{Look, Pic, Size, Thing, fill},
    options::Options,
    words::{Word, good_name},
};
use wusel_formats_s3::contents::{PictureRef, ui};

/// Everything the panel, or a window in a small view, can show.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Page {
    /// The four building menus.
    Build(u8),
    Stock,
    Tools,
    Shares,
    Transport,
    Population,
    Jobs,
    Army,
    Output,
    /// What the player has selected on the map.
    Selected,
    /// Whether to pull the selected building down.
    Crush,
    Message,
    /// A question of the match.
    Asked,
    Players,
    System,
    Quit,
    Saves,
    Settings,
    /// Letters to choose without a keyboard.
    Letters,
    /// The small map, in small views.
    Map,
    /// How the match stands.
    Standing,
    /// The table after the match.
    End,
}

impl Page {
    /// The pages behind the main tabs and those below them.
    pub const TABS: [[Self; 4]; 3] = [
        [Self::Build(0), Self::Build(1), Self::Build(2), Self::Build(3)],
        [Self::Stock, Self::Tools, Self::Shares, Self::Transport],
        [Self::Population, Self::Jobs, Self::Army, Self::Output],
    ];

    /// Main tab and tab.
    pub fn tab(self) -> Option<(usize, usize)> {
        let at = |row: &[Self; 4]| row.iter().position(|p| *p == self);
        Self::TABS.iter().enumerate().find_map(|(main, row)| Some((main, at(row)?)))
    }
}

/// Texts for the tabs' hints.
pub(crate) const MAIN_TIPS: [u16; 3] = [74, 75, 76];
pub(crate) const TAB_TIPS: [[u16; 4]; 3] = [[77, 78, 79, 80], [81, 82, 129, 130], [90, 91, 92, 341]];

/// What the next click on the map is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Mode {
    /// The engine shows where the building can stand.
    Build(House),
    WorkArea(Id),
    Miracle(Miracle),
    Dock(Id),
    TradePlace { building: Id, number: u8 },
}

/// Something the player set and the game has not taken over yet.
#[derive(Debug, Clone, Copy)]
pub struct Pending {
    pub setting: Setting,
    pub value: u16,
    pub until: u64,
}

/// What the interface remembers between two pictures.
#[derive(Debug, Clone, Default)]
pub struct State {
    /// The good chosen on a page.
    goods: Vec<(Page, Good)>,
    /// In a list: the chosen row and the first that is shown.
    pub row: usize,
    pub first: usize,
    /// The page about soldiers shows those there are.
    pub ranks: bool,
    /// The line about how much shall lie in stock is open.
    pub targets: bool,
    /// Message on the page.
    pub message: Option<u32>,
    /// What is being written, and to whom.
    pub text: String,
    pub to: Hearers,
    pub mode: Option<Mode>,
    pub pending: Vec<Pending>,
    /// The second of the match that the player points at in the curves.
    pub moment: Option<u32>,
    /// New order of the goods, until this time.
    pub order: Option<(Vec<Good>, u64)>,
}

impl State {
    pub fn good(&self, page: Page) -> Option<Good> {
        self.goods.iter().find(|(p, _)| *p == page).map(|(_, g)| *g)
    }

    pub fn choose(&mut self, page: Page, good: Good) {
        self.goods.retain(|(p, _)| *p != page);
        self.goods.push((page, good));
    }
}

/// Everything a page is made from.
pub struct Ctx<'a> {
    pub game: &'a dyn Game,
    pub look: &'a Look,
    pub options: Options,
    pub state: &'a State,
    /// For a window in a small view: larger controls, no two of them closer
    /// than a finger is wide.
    pub small: bool,
    /// A finger is used here.
    pub touch: bool,
    pub size: Size,
}

/// Red frame around a chosen good.
const CHOSEN: u16 = 339;

impl Ctx<'_> {
    pub fn pic(&self, link: PictureRef) -> Pic {
        Pic::File(link.sized(self.size as u8))
    }

    /// One of the buttons all peoples have.
    pub fn gui(&self, n: u16) -> Pic {
        self.pic(PictureRef::gui(3, n))
    }

    pub fn good_pic(&self, good: Good) -> Pic {
        let usual = good.icon().map_or(Pic::White, |i| self.pic(i));
        // A tribe has one picture for all drinks: only its own looks like that.
        let is_own = is_made_by(good, self.game.people(), self.game.guest());
        if is_own { self.of_player(usual, Thing::Good(good)) } else { usual }
    }

    /// Of a building that somebody of the people, or a guest like them, has built.
    pub fn house_name(&self, house: House, people: People, guest: Option<Guest>) -> &str {
        use wusel_formats_s3::contents::Building::{BigTemple, Temple};
        if house == House::STONE_MINE {
            return self.word(Word::StoneMine);
        }
        let own = guest.and_then(|g| g.building_name(house.0, self.look.language));
        // Theirs are neither pyramids nor pagodas.
        let plain = guest.is_some() && matches!(house.0, Temple | BigTemple);
        own.unwrap_or_else(|| self.t(house.name(if plain { People::Roman } else { people })))
    }

    /// `usual`: number of the text for a people of the game itself.
    pub fn arm_tip(&self, arm: Arm, usual: u16) -> &str {
        let own = self.game.guest().and_then(|g| g.soldiers(arm, self.look.language));
        own.unwrap_or_else(|| self.t(usual))
    }

    /// The button in the building menus. For a building that the people of the game itself never
    /// had, it is made from what stands on the map, so that a new drawing has its button at once.
    pub fn house_pic(&self, house: House, people: People) -> Pic {
        let thing = Thing::HouseButton(house.0, people, self.color());
        match house.icon(people) {
            Some(icon) => self.of_player(self.pic(icon), thing),
            None => {
                let (w, h) = [(36, 34), (48, 44), (60, 54)][self.size as usize];
                Pic::Lent { look: self.game.lent(thing).unwrap_or(0), thing, w, h }
            }
        }
    }

    pub fn settler_pic(&self, kind: Settler, people: People) -> Pic {
        self.of_player(self.pic(settler_icon(people, kind)), Thing::Settler(kind, people, self.color()))
    }

    /// The machine of a people; that of a guest as it is on the map.
    pub fn machine_pic(&self, usual: PictureRef, people: People, guest: Option<Guest>) -> Pic {
        let kind = [Settler::Catapult, Settler::Ballista, Settler::Cannon, Settler::Gong][people as usize];
        let thing = Thing::Settler(kind, people, self.color());
        if guest.is_some() { self.of_player(self.pic(usual), thing) } else { self.pic(usual) }
    }

    /// The button of a miracle; one of a guest's own is drawn by us.
    pub fn miracle_pic(&self, miracle: Miracle) -> Pic {
        let Some(name) = miracle.own() else { return self.pic(miracle.icon()) };
        let (w, h) = [(36, 24), (48, 32), (60, 40)][self.size as usize];
        Pic::Lent { look: 0, thing: Thing::Miracle(name), w, h }
    }

    /// The ammunition of the machine of a people: normal, or as the button that is on.
    pub fn ammunition_pic(&self, button: ui::Button, people: People, guest: Option<Guest>, on: bool) -> Pic {
        let usual = self.pic(if on { button.active } else { button.normal });
        let good = match guest {
            Some(Guest::Mayan | Guest::Trojan) => ammunition(people),
            _ => None,
        };
        good.map_or(usual, |g| self.of_player(usual, Thing::Ammunition(g, on)))
    }

    /// The colour of the player whose interface this is.
    pub fn color(&self) -> Color {
        let me = self.game.me();
        self.game.players().iter().find(|p| p.number == me).map_or(ui::player_color(me), |p| p.color)
    }

    /// `usual`, or as large the picture of the look that the player has.
    fn of_player(&self, usual: Pic, thing: Thing) -> Pic {
        let Some(look) = self.game.lent(thing) else { return usual };
        let s = self.look.size(usual);
        Pic::Lent { look, thing, w: s.w.clamp(1, 512) as u16, h: s.h.clamp(1, 512) as u16 }
    }

    /// Green, or red.
    fn dot(&self, green: bool) -> Option<Pic> {
        Some(Pic::File(ui::DOTS[if green { 0 } else { 2 }]))
    }

    pub fn t(&self, n: u16) -> &str {
        self.look.texts.game(n)
    }

    pub fn filled(&self, n: u16, value: u32) -> String {
        fill(self.t(n), &[value.to_string()])
    }

    pub fn word(&self, w: Word) -> &'static str {
        w.get(self.look.language)
    }

    /// The original has no names for most goods.
    fn good_tip(&self, good: Good) -> &'static str {
        if self.options.goods_names { self.good_name(good) } else { "" }
    }

    pub fn good_name(&self, good: Good) -> &'static str {
        let own = self.game.guest().and_then(|g| g.good_name(good, self.look.language));
        own.unwrap_or(good_name(good, self.look.language))
    }

    /// A number as the player has set it, even if the game does not know yet.
    pub fn now(&self, setting: Setting, value: u16) -> u16 {
        let mine = self.state.pending.iter().find(|p| p.setting == setting);
        mine.map_or(value, |p| p.value)
    }

    /// Button that sets a number that is `now`, to `to`.
    fn set(&self, at: Rect, pic: u16, tip: u16, setting: Setting, now: u16, to: i32) -> Item {
        let to = if to == UNLIMITED as i32 { UNLIMITED } else { to.clamp(0, setting.max() as i32) as u16 };
        let act = Act::Game(Action::Set(setting, to));
        button(at, self.gui(pic), self.t(tip), act).off_if(to == now)
    }

    /// Two arrows, more over less, at (x, y): 16 x 24, in small views
    /// 50 x 24.
    fn arrows(&self, out: &mut Vec<Item>, (x, y): (i32, i32), tip: &str, setting: Setting, now: u16, step: i32) {
        let to = |by: i32| (now as i32 + by).clamp(0, setting.max() as i32) as u16;
        let act = |to: u16| Act::Game(Action::Set(setting, to));
        if self.small {
            for (i, (pic, to)) in [(228, to(-step)), (225, to(step))].into_iter().enumerate() {
                let at = rect(x + 26 * i as i32, y, 24, 24);
                out.push(button(at, self.gui(pic), tip, act(to)).off_if(to == now));
            }
            return;
        }
        // One picture for both.
        out.push(Item::new(rect(x, y, 16, 24), crate::item::Kind::Pic { pic: self.gui(231) }));
        for (i, to) in [to(step), to(-step)].into_iter().enumerate() {
            let half = crate::item::words(rect(x, y + 12 * i as i32, 16, 12), "", act(to));
            out.push(half.plain().tip(tip).off_if(to == now).number(setting, now));
        }
    }
}

/// `view`: size of the whole view.
pub fn sheet(cx: &Ctx, page: Page, view: (i32, i32)) -> Sheet {
    let mut s = match page {
        Page::Build(tab) => build(cx, tab),
        Page::Stock => goods::stock(cx),
        Page::Tools => goods::tools(cx),
        Page::Shares => goods::shares(cx),
        Page::Transport => goods::transport(cx),
        Page::Population => people::population(cx),
        Page::Jobs => people::jobs(cx),
        Page::Army => people::army(cx),
        Page::Output => goods::output(cx),
        Page::Selected => units::selected(cx),
        Page::Crush => house::crush(cx),
        Page::Message => system::message(cx),
        Page::Asked => system::asked(cx),
        Page::Players => system::players(cx),
        Page::System => system::system(cx),
        Page::Quit => system::quit(cx),
        Page::Saves => system::saves(cx),
        Page::Settings => system::settings(cx),
        Page::Letters => system::letters(cx),
        Page::Map => system::map(cx),
        Page::Standing => standing::sheet(cx, view, cx.size),
        Page::End => end::sheet(cx),
    };
    if cx.small {
        if let Some((main, tab)) = page.tab() {
            for (i, p) in Page::TABS[main].into_iter().enumerate() {
                let link = tab_button(main, i, i == tab).sized(Size::Medium as u8);
                s.tabs.push((Pic::File(link), tab_tip(cx.look, cx.options, main, i), Act::Show(p)));
            }
        }
    }
    s
}

pub(crate) fn tab_button(main: usize, tab: usize, open: bool) -> PictureRef {
    let b = [ui::BUILDING_TABS, ui::GOODS_TABS, ui::SETTLER_TABS][main.min(2)][tab.min(3)];
    if open { b.active } else { b.normal }
}

pub(crate) fn tab_tip(look: &Look, options: Options, main: usize, tab: usize) -> String {
    let name = look.texts.game(TAB_TIPS[main.min(2)][tab.min(3)]);
    match crate::input::letter_for_tab(main, tab) {
        Some(key) if options.show_keys => format!("{name} ({key})"),
        _ => name.to_string(),
    }
}

/// Buildings of one kind, two in a row.
fn build(cx: &Ctx, tab: u8) -> Sheet {
    let title = if cx.small { cx.t(TAB_TIPS[0][tab.min(3) as usize]) } else { "" };
    let mut s = Sheet::new(title);
    let (people, guest) = (cx.game.people(), cx.game.guest());
    let mut all = House::menu(tab as usize, people, guest);
    if tab == 0 && cx.game.can_build(House::STONE_MINE) {
        all.push(House::STONE_MINE);
    }
    // (there is room for six rows: three in the last one, if they are too many)
    let (pairs, last) = all.split_at(if all.len() > 12 { 10 } else { all.len() });
    for (r, row) in pairs.chunks(2).chain(last.chunks(3)).enumerate() {
        let g = s.group(0, 48 * r as i32 - 1, 157, 48);
        let wide = if row.len() > 2 { 52 } else { 79 };
        for (i, &house) in row.iter().enumerate() {
            let mode = Mode::Build(house);
            let chosen = cx.state.mode == Some(mode);
            let act = if chosen { Act::NoMode } else { Act::Mode(mode) };
            let whose = house.whose(people, guest).unwrap_or(people);
            let name = cx.house_name(house, whose, guest);
            let pic = cx.house_pic(house, whose);
            let own = matches!(pic, Pic::File(_));
            let mut b = button(rect(wide * i as i32, 0, wide - 1, 48), pic, name, act);
            if own {
                b = b.off_middle(house.off_middle(whose));
            }
            if cx.options.building_counts {
                let (done, sites) = cx.game.count(house);
                b = match (done, sites) {
                    // (a name takes that place)
                    _ if !cx.options.menu_names && wide == 79 => b.counts(done, sites),
                    (0, 0) => b,
                    (n, 0) => b.note(n.to_string()),
                    (n, more) => b.note(format!("{n}+{more}")),
                };
            }
            if cx.options.menu_names {
                b = b.name(name.replace('\n', " "));
            }
            g.add(b.mark_if(chosen, cx.pic(ui::SELECTED_BUILDING)).off_if(!cx.game.can_build(house)));
        }
    }
    s
}
