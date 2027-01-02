//! The windows by name, and what they are built from.

use crate::{
    first,
    game::{Action, BuildOrder, Building, Cargo, Extra, Game, Good, Nation, Point, Road, Setting, Sought},
    geom::rect,
    item::{Act, Item, State, icon},
    layout::Layout,
    look::{Font, Look, Pic, Texts},
    options::Options,
    windows::*,
    words::Word,
};
use wusel_formats_s2::content::io::{self, ButtonColor};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Window {
    MainMenu,
    Distribution,
    Transport,
    Tools,
    Stock,
    Buildings,
    Productivity,
    Military,
    /// Opened at the ship with this number.
    Ships(usize),
    Statistics,
    Merchandise,
    Post,
    Map,
    GameMenu,
    Save,
    Load,
    EndGame,
    Keyboard,
    ReadMe,
    Music,
    Help(Topic),
    /// What can be done at a point of the map.
    Node(Point),
    /// While a road is built.
    Road,
    /// A building's own window.
    House(Point),
    Demolish(Point),
    /// Shows another part of the world.
    World(u32),
    Mission,
    Diplomacy,
    /// The order in which building sites are served. This and the next ones belong to addons.
    BuildOrder,
    /// Goods and people for an ally's store.
    Trade(Point),
    /// How much of what counts everybody has.
    Economy,
    /// A question of the match.
    Asked,
    /// What the computer players think.
    Thoughts,
    /// The tasks of a lesson.
    Lesson,
    /// Keys on the screen for a text field, for controllers.
    Letters,
    /// What only the match knows.
    Extra(Extra),
    /// What only the first game has.
    First(Leaf),
}

/// The windows that only the first game has.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Leaf {
    /// The menu with the statistics.
    Statistics,
    /// Everybody by profession; those in the stores only.
    Settlers,
    Idle,
    FoodChain,
    MaterialChain,
    /// Who gets how much of the food, of boards and steel, of coal and grain.
    Food,
    Boards,
    Coal,
    Knights,
    /// The order in which goods leave a store that is emptied.
    Evacuation,
    /// The players' faces and colours.
    Faces,
    /// Which buildings the map shows.
    Seek,
    /// What the ground around a place holds, before the castle stands.
    Ground(Point),
}

/// What "What is this?" explains.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Topic {
    Building(Building),
    /// Number of the game's help text.
    Number(u16),
    /// Matches about collecting goods.
    Economy,
}

impl Window {
    /// Windows of the same kind take each other's place on the screen, so
    /// that a new one opens where the player put the last one.
    pub fn kind(self) -> u8 {
        use Window::*;
        match self {
            MainMenu => 0,
            Distribution => 1,
            Transport => 2,
            Tools => 3,
            Stock => 4,
            Buildings => 5,
            Productivity => 6,
            Military => 7,
            Ships(_) => 8,
            Statistics => 9,
            Merchandise => 10,
            Post => 11,
            Map => 12,
            GameMenu => 13,
            Save => 14,
            Load => 15,
            EndGame => 16,
            Keyboard => 17,
            Music => 18,
            Help(_) => 19,
            Node(_) => 20,
            Road => 21,
            House(_) => 22,
            Demolish(_) => 23,
            World(_) => 24,
            Mission => 25,
            Diplomacy => 26,
            First(_) => 40,
            Letters => 27,
            ReadMe => 28,
            BuildOrder => 29,
            Trade(_) => 30,
            Economy => 31,
            Thoughts => 32,
            Asked => 33,
            Extra(e) if e.is_question() => 35,
            Extra(_) => 34,
            Lesson => 35,
        }
    }

    /// Whether several can be open at a time.
    pub fn many(self) -> bool {
        matches!(self, Self::House(_) | Self::World(_))
    }

    /// Opens beside the pointer instead of in the middle.
    pub fn at_pointer(self) -> bool {
        matches!(self, Self::Node(_) | Self::Road | Self::House(_) | Self::Demolish(_) | Self::Trade(_))
    }

    /// The state a new window begins with.
    pub fn first_state(self, cx: &Ctx) -> State {
        let mut s = State::default();
        match self {
            Self::Ships(n) => s.page = n,
            Self::Node(at) => node::first_state(cx, at, &mut s),
            // The newest letter.
            Self::Post => s.page = usize::MAX,
            Self::Save => {
                s.text = cx.game.save_name();
                if s.text.is_empty() {
                    s.text = cx.game.saves().first().map_or(String::new(), |g| g.name.clone());
                }
            }
            // The first game shows the land and the buildings on it.
            Self::Map if cx.look.first.is_some() => s.flags = 1 << 1,
            Self::Map => s.flags = 7,
            Self::Statistics if cx.look.first.is_some() => {}
            // What can be written over.
            Self::Extra(e) if e.is_question() => {
                let line = cx.game.extra(e).and_then(|p| p.lines.into_iter().find(|l| l.write.is_some()));
                s.text = line.map_or(String::new(), |l| l.words);
            }
            // An hour.
            Self::Statistics | Self::Merchandise => s.sub = 1,
            _ => {}
        }
        s
    }
}

/// What a window is built from.
pub struct Ctx<'a> {
    pub look: &'a Look,
    pub game: &'a dyn Game,
    pub opt: &'a Options,
    /// What the help for the keyboard says.
    pub key_help: &'a str,
    /// A finger is used here.
    pub touch: bool,
    /// Size of the view when it is a small one.
    pub small: Option<(i32, i32)>,
    pub road: Option<&'a Road>,
    /// What the player set and the game does not have yet.
    pub pending: &'a [(Setting, u8, u64)],
    pub pending_order: Option<&'a [Cargo]>,
    pub pending_sites: Option<&'a BuildOrder>,
    /// The first game's map shows only this.
    pub sought: Option<Sought>,
}

impl<'a> Ctx<'a> {
    pub fn texts(&self) -> &'a Texts {
        &self.look.texts
    }

    pub fn t(&self, n: usize) -> &'a str {
        self.look.texts.game(n)
    }

    pub fn own(&self, w: Word) -> &'static str {
        w.get(self.look.language)
    }

    /// The way to the panel for trying things: its name, and a sentence about it.
    pub fn simulation(&self) -> String {
        format!("{} {}", self.own(Word::Simulation), self.own(Word::SimulationNote))
    }

    /// Whether there is a way to the settings of the program.
    pub fn has_settings(&self) -> bool {
        self.opt.settings || self.touch && self.opt.touch_settings
    }

    /// The font for details: the small one, but not in small views, where it
    /// could not be read.
    pub fn fine(&self) -> Font {
        if self.small.is_some() { Font::Medium } else { Font::Small }
    }

    pub fn is_small(&self) -> bool {
        self.small.is_some()
    }

    /// The value to show for a setting that is `value` in the game.
    pub fn now(&self, setting: Setting, value: u8) -> u8 {
        self.pending.iter().find(|p| p.0 == setting).map_or(value, |p| p.1)
    }

    /// Picture of a good; shields are the nation's own.
    pub fn good(&self, good: Good) -> Pic {
        let shield = match self.game.nation() {
            Nation::Romans => Good::ShieldRomans,
            Nation::Vikings => Good::ShieldVikings,
            Nation::Japanese => Good::ShieldJapanese,
            Nation::Africans => Good::ShieldAfricans,
        };
        match good {
            Good::ShieldRomans => Pic::good(shield),
            _ => Pic::good(good),
        }
    }
}

/// The "?" button.
pub fn help(cx: &Ctx, x: i32, y: i32, w: i32, h: i32, topic: Topic) -> Item {
    icon(rect(x, y, w, h), ButtonColor::Grey, io::HELP, cx.t(554), Act::Open(Window::Help(topic)))
}

pub fn game(action: Action) -> Act {
    Act::Game(action)
}

/// Groups of the window at their original places.
pub fn build(window: Window, cx: &Ctx, state: &State) -> Layout {
    if cx.look.first.is_some() {
        return first::windows::build(window, cx, state);
    }
    // What the country has other settings for.
    let window = match (cx.game.kinds(), window) {
        (Some(k), Window::Distribution) => Window::Extra(k.adjust[0].page),
        (Some(k), Window::Transport) => Window::Extra(k.adjust[1].page),
        (Some(k), Window::Tools) => Window::Extra(k.adjust[2].page),
        (Some(k), Window::Military) => Window::Extra(k.adjust[3].page),
        _ => window,
    };
    match window {
        Window::MainMenu => menu::main(cx),
        Window::Distribution => settings::distribution(cx, state),
        Window::Transport => settings::transport(cx, state),
        Window::Tools => settings::tools(cx),
        Window::Military => settings::military(cx),
        Window::Stock => stock::stock(cx, state),
        Window::Buildings => stock::buildings(cx),
        Window::Productivity => stock::productivity(cx),
        Window::Ships(_) => post::ships(cx, state),
        Window::Statistics => statistics::general(cx, state),
        Window::Merchandise => statistics::merchandise(cx, state),
        Window::Post => post::post(cx, state),
        Window::Map => map::map(cx, state),
        Window::World(n) => map::world(cx, n, state),
        Window::GameMenu => system::game_menu(cx),
        Window::Save => system::save(cx, state),
        Window::Load => system::load(cx, state),
        Window::EndGame => system::end_game(cx),
        Window::Keyboard => system::keyboard(cx),
        Window::ReadMe => system::read_me(cx),
        Window::Music => system::music(cx, state),
        Window::Help(topic) => system::help_page(cx, topic),
        Window::Mission => system::mission(cx),
        Window::Asked => system::asked(cx),
        Window::Lesson => lesson::lesson(cx),
        Window::Letters => system::letters(cx, state),
        Window::Diplomacy => system::diplomacy(cx, state),
        Window::BuildOrder => extras::build_order(cx, state),
        Window::Trade(at) => extras::trade(cx, at, state),
        Window::Economy => extras::economy(cx),
        Window::Thoughts => extras::thoughts(cx, state),
        Window::Node(at) => node::node(cx, at, state),
        Window::Road => node::road(cx),
        Window::House(at) => house::house(cx, at, state),
        Window::Demolish(at) => house::demolish(cx, at),
        Window::Extra(page) => lines::window(cx, page, state),
        Window::First(_) => statistics::general(cx, state),
    }
}
