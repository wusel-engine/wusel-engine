// SPDX-License-Identifier: GPL-3.0-or-later

//! What the buttons do. Whatever the panel of the computer can do is done by the same functions: as a
//! press on its button ([`Deed::Press`]), a command, or an order of the map view.

use super::{Phone, Wish};
use crate::keys::Own;
use crate::ui::{Context, Local, Ui, UiEvent, tables};
use wusel_game::entity::Id;
use wusel_game::game::{Command, PriorityMove};
use wusel_game::grid::Pos;
use wusel_game::ids::settler;
use wusel_input::action::Action;
use wusel_match::signals::Signal;

/// The page "Ornaments" comes after the five others with houses.
pub(super) const ORNAMENTS: u8 = 5;
pub(super) const HOUSES: [usize; 6] = [9, 10, 11, 12, 13, tables::ORNAMENTS];

/// Pages of the panel whose things are shown in a window, or that count for what a window does.
pub(super) const ORDER: usize = 25;
pub(super) const SHARES: usize = 26;
pub(super) const FIND: usize = 29;
pub(super) const CROWD: usize = 31;
pub(super) const LEAVING: usize = 34;
pub(super) const WEAPONS: usize = 46;
pub(super) const TOOLS: usize = 47;
pub(super) const SPELLS: usize = 56;
pub(super) const PLAYERS: usize = 58;

/// What a window shows.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Screen {
    /// Which houses, see [`HOUSES`].
    Build(u8),
    Stock,
    Share,
    Order,
    People,
    /// Which curves, from 0.
    Numbers(u8),
    Menu,
    Messages,
    Task,
    Signals,
    View,
    /// To a certain house at once.
    Jump,
    Groups,
    /// Who stays selected, or comes along.
    Choose,
    Spells,
    /// All about the selected ones, as the panel has it.
    Units,
    /// All about the building.
    House,
    /// Everything a page of the panel has.
    Page(usize),
    /// How many there are to be.
    Amount(What),
    /// The question of a script.
    Asked,
    Sure,
}

/// Something one can have more or less of.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum What {
    Target(u8),
    Trade(u16),
    Carriers,
}

/// What a tap on the land means for those who are selected.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub(super) enum Mode {
    /// Go there and fight on the way, or work there.
    #[default]
    Do,
    Walk,
    Patrol,
}

/// Something the map view does and not the interface.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Order {
    Act(Action),
    Own(Own),
    /// The house is built where it is shown.
    Tick,
    /// Put away what is in hand.
    Cross,
    Halt,
    /// All of the kind of those who are selected, near or also farther away.
    Alike(bool),
    /// The next specialist without work.
    Idle,
}

#[derive(Clone, PartialEq, Debug)]
pub(super) enum Deed {
    /// A window after another one: there is a way back.
    Open(Screen),
    /// From one of the buttons that are always there.
    Thumb(Screen),
    /// Instead of the one that is open.
    Tab(Screen),
    Back,
    Close,
    Order(Order),
    /// A button on a page of the panel.
    Press(usize, u16),
    /// A slider there goes by so much. (Not to what: whoever holds the button goes on.)
    Slide(usize, u16, i32),
    Local(Local),
    Send(Vec<Command>),
    Go(Pos),
    Message(usize),
    House(u16),
    Mode(Mode),
    /// After what they do now; pioneers the land of the whole way.
    Append,
    /// Taps add to those who are selected.
    Adding,
    Want(What, i32, Option<i32>),
    RankGood(u8),
    Rank(PriorityMove),
    Group(u8),
    MakeGroup(u8),
    AddGroup(u8),
    Signal(Signal),
    Unselect,
    Crush,
    Crushed(bool),
    /// Asks first.
    Sure(String, Vec<Command>),
    Yes,
    Write,
    Hearers,
    Answer(u8),
    End,
    /// Of the page that finds somebody: one, one that is seen, one in this part of the land.
    Find(u8),
    /// Only this part of the land is counted, or all of it.
    Here,
    /// What the small map shows, by bit.
    Marks(u8),
    NextHouse(Id, Pos),
}

#[derive(Default)]
pub(super) struct State {
    pub window: Option<Screen>,
    /// The windows before this one.
    pub back: Vec<Screen>,
    pub mode: Mode,
    pub append: bool,
    pub adding: bool,
    pub signal: Option<Signal>,
    pub sure: Option<(String, Vec<Command>)>,
    /// The building whose card was there before a window needed another page of the panel.
    pub house: Option<Id>,
    /// The page with houses that was open last.
    pub tab: u8,
    /// Who was selected a moment ago.
    pub chosen: Vec<Id>,
}

impl State {
    /// The first window of those that were opened one after the other.
    pub fn root(&self) -> Option<Screen> {
        self.back.first().copied().or(self.window)
    }
}

/// The window stays open after these: one presses them again and again, or wants to see what comes of them.
fn stays(order: Order) -> bool {
    match order {
        Order::Act(a) => matches!(
            a,
            Action::Pause | Action::Faster | Action::Slower | Action::NormalSpeed | Action::ZoomIn | Action::ZoomOut | Action::ZoomReset
        ),
        Order::Own(o) => matches!(o, Own::AskCrush | Own::TakeBack | Own::GiveAgain | Own::Clock | Own::StopNext | Own::PriorityOfKind | Own::NoPriority),
        _ => false,
    }
}

impl Ui {
    /// The same as [`Ui::settlers_step`] of a trade, wherever its page is.
    fn want(&mut self, what: What, delta: i32, all: Option<i32>) -> Option<UiEvent> {
        let page = match what {
            What::Target(good) => {
                let to = all.map_or(i32::from(self.target_of(good)) + delta, |n| if n > 0 { 0 } else { n });
                self.set_target(good, to.clamp(0, wusel_game::targets::MAX.into()) as u8);
                return None;
            }
            What::Carriers => {
                self.sel.basic = 0;
                32
            }
            What::Trade(settler::DIGGER) => {
                self.sel.basic = 1;
                32
            }
            What::Trade(settler::BUILDER) => {
                self.sel.basic = 2;
                32
            }
            What::Trade(stype) => {
                self.sel.spec = stype;
                30
            }
        };
        self.settlers_step(page, delta, all)
    }

    /// A page of the panel is open behind the window: what its buttons do needs it. False: only now, and it has to be
    /// filled first.
    pub(super) fn behind(&mut self, state: &mut State, page: usize) -> bool {
        if self.is_open(page) {
            return true;
        }
        let bar = match page {
            9..=13 | tables::ORNAMENTS => 3,
            29..=32 => 4,
            25..=27 => 5,
            28 | 75 | 76 => 6,
            36..=39 => 7,
            33..=35 | PLAYERS | 77 | 91 => 8,
            // (a column beside the page of a building or of soldiers)
            _ => {
                self.open_container(page);
                return false;
            }
        };
        if let Context::Building { id } = self.context {
            state.house = Some(id);
        }
        self.context = Context::None;
        self.work_area = None;
        if let Some((name, ..)) = tables::MAIN_TABS.iter().find(|t| t.1 == bar) {
            self.press_tooltip(0, name);
        }
        let first = if page == tables::ORNAMENTS { tables::TOWN } else { page };
        self.close_slot(3);
        self.pages.insert(bar, first);
        self.open_bar(bar, first);
        if page == tables::ORNAMENTS {
            self.open_container(page);
        }
        false
    }

    /// The panel shows the selected ones or the building again.
    pub(super) fn ahead_again(&mut self, state: &mut State) {
        let house = state.house.take();
        if self.context != Context::None || self.selected_building.is_some() {
            return;
        }
        if !self.units.is_empty() {
            self.context = Context::Units;
            self.close_slot(3);
            self.close_slot(6);
            self.open_container(45);
        } else if let Some(id) = house {
            self.show_building(id);
        }
    }

    /// One of the questions that are a page of the panel is open.
    pub(super) fn asks(&self) -> bool {
        self.asks_to_leave() || self.asks_to_load()
    }

    /// … and the answer is no.
    fn asks_no_more(&mut self) -> Option<UiEvent> {
        if self.asks_to_load() { self.answer(false) } else { self.stay() }
    }
}

impl Phone {
    pub(super) fn open(&mut self, screen: Screen) {
        self.hand.from_top(super::name(screen));
        self.state.window = Some(screen);
    }

    /// No window any more.
    pub(super) fn close(&mut self, ui: &mut Ui) {
        (self.state.window, self.state.sure) = (None, None);
        self.state.back.clear();
        if ui.asks() {
            _ = ui.asks_no_more();
        }
        // (whoever goes on without an answer wants nothing demolished)
        if ui.question.is_some() {
            _ = ui.answer_crush(false);
        }
        ui.ahead_again(&mut self.state);
    }

    /// The window before this one, or none.
    pub(super) fn back(&mut self, ui: &mut Ui) {
        match self.state.back.pop() {
            Some(before) => self.state.window = Some(before),
            None => self.close(ui),
        }
    }

    pub(super) fn take(&mut self, deed: Deed, ui: &mut Ui, out: &mut Vec<Wish>) {
        let was_in_mode = ui.in_mode();
        let mut event = None;
        match deed {
            Deed::Open(screen) => {
                let from = self.state.window;
                self.state.back.extend(from);
                self.open(screen);
            }
            Deed::Thumb(screen) => {
                let again = self.state.root().is_some_and(|s| super::same_thumb(s, screen));
                self.close(ui);
                if !again {
                    self.open(screen);
                }
            }
            Deed::Tab(screen) => self.open(screen),
            Deed::Back => self.back(ui),
            Deed::Close => self.close(ui),
            Deed::Order(order) => {
                if !stays(order) {
                    // (what is pressed on the panel of a building needs the panel)
                    self.close(ui);
                }
                out.push(Wish::Order(order));
            }
            Deed::Press(page, id) => {
                let button = ui.container(page).and_then(|c| c.controls.iter().find(|k| k.id == id).cloned());
                if let Some(k) = button.filter(|_| ui.is_open(page) && !ui.ctl_ref(page, id).is_some_and(|s| s.disabled || s.hidden)) {
                    event = ui.action(page, &k);
                }
            }
            Deed::Slide(page, id, by) => {
                let to = (ui.value(page, id) + by).clamp(0, 100);
                if let Some(k) = ui.ctl(page, id) {
                    k.value = Some(to);
                }
                ui.slider_released(page, id, to);
            }
            Deed::Local(local) => event = ui.local(local),
            Deed::Send(all) => ui.commands.extend(all),
            Deed::Go(at) => {
                self.close(ui);
                event = Some(UiEvent::GoTo(at));
            }
            Deed::Message(n) => {
                self.close(ui);
                if n < ui.script.messages.len() {
                    event = Some(ui.follow_message(n));
                }
            }
            Deed::House(btype) => {
                event = ui.choose_house(btype);
                self.state.house = None;
            }
            Deed::Mode(mode) => {
                ui.leave_modes();
                self.state.mode = mode;
            }
            Deed::Append => self.state.append = !self.state.append,
            Deed::Adding => self.state.adding = !self.state.adding,
            Deed::Want(what, delta, all) => event = ui.want(what, delta, all),
            Deed::RankGood(good) => ui.sel.trp_good = good,
            Deed::Rank(to) if ui.sel.trp_good != 0 => {
                ui.commands.push(Command::MoveTransportPriority { player: ui.player, good: ui.sel.trp_good, to });
            }
            Deed::Rank(_) => {}
            Deed::Group(n) => {
                self.close(ui);
                event = Some(UiEvent::SelectGroup(n));
            }
            Deed::MakeGroup(n) => {
                self.close(ui);
                out.push(Wish::Order(Order::Act(Action::MakeGroup(n))));
            }
            Deed::AddGroup(n) => {
                self.close(ui);
                out.push(Wish::Order(Order::Own(Own::AddGroup(n))));
            }
            Deed::Signal(signal) => {
                self.close(ui);
                self.state.signal = Some(signal);
            }
            // (only the signal is taken back, whoever is selected)
            Deed::Unselect if self.state.signal.take().is_some() => {}
            Deed::Unselect => {
                self.state.adding = false;
                ui.leave_modes();
                out.push(Wish::Unselect);
            }
            Deed::Crush => event = Some(ui.crush()),
            Deed::Crushed(yes) => {
                event = ui.answer_crush(yes);
                // (the last tower is asked about twice)
                if ui.question.is_none() {
                    self.close(ui);
                }
            }
            Deed::Sure(question, commands) => {
                self.state.sure = Some((question, commands));
                let from = self.state.window;
                self.state.back.extend(from);
                self.open(Screen::Sure);
            }
            Deed::Yes => {
                if let Some((_, commands)) = self.state.sure.take() {
                    ui.commands.extend(commands);
                }
                self.close(ui);
            }
            Deed::Write => event = Some(UiEvent::Write),
            Deed::Hearers => event = Some(UiEvent::Hearers),
            Deed::Answer(n) => {
                event = ui.answer_asked(n.into());
                if event.is_some() {
                    self.close(ui);
                }
            }
            Deed::End => event = Some(UiEvent::EndGame),
            Deed::Find(how) => {
                event = Some(UiEvent::FindSettler(ui.sel.find, how));
                self.close(ui);
            }
            Deed::Here => ui.sel.local = !ui.sel.local,
            Deed::Marks(bit) => ui.minimap_mask ^= bit,
            Deed::NextHouse(id, at) => event = Some(UiEvent::Visit(at, Some(id))),
        }
        // the next tap is for the land now, and the card says for what
        if ui.in_mode() && !was_in_mode {
            (self.state.window, self.state.signal) = (None, None);
            self.state.back.clear();
        }
        out.extend(event.map(Wish::Event));
    }
}
