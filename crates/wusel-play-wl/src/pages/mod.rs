// SPDX-License-Identifier: GPL-3.0-or-later

//! What is in each window: from the state of the match to a tree of nodes.

mod book;
mod house;
mod land;
mod market;
mod menus;
mod news;
mod numbers;
mod rich;
mod sea;
mod stock;
mod story;

use crate::act::{Act, Subject, Sure, Topic};
use crate::art::Image;
use crate::ask::Ask;
use crate::node::*;
use wusel_wl::Order;

pub use news::{Paper, Sort, goals, key, paper};

pub struct Page {
    pub title: String,
    pub node: Node,
    /// Shown faintly behind everything.
    pub behind: Option<Image>,
}

impl Page {
    fn new(title: String, node: Node) -> Page {
        Page { title, node, behind: None }
    }
}

/// Nothing: what the window is about is gone.
pub fn page(ask: &Ask) -> Option<Page> {
    match &ask.window.topic {
        Topic::Place(p) => land::place(ask, *p),
        Topic::RoadPlace { flag, from, water } => Some(land::road(ask, *flag, *from, *water)),
        Topic::Building(id) => house::building(ask, *id),
        Topic::Economy(flag) => stock::economy(ask, *flag),
        Topic::Attack(id) => land::attack(ask, *id),
        Topic::Ship(id) => sea::ship(ask, *id),
        Topic::Ships => Some(sea::ships(ask)),
        Topic::Luggage(port) => sea::luggage(ask, *port),
        Topic::Sure(sure) => question(ask, sure),
        Topic::MainMenu => Some(menus::main(ask)),
        Topic::HelpMenu => Some(menus::help(ask)),
        Topic::MapMenu => Some(menus::map(ask)),
        Topic::ShowMenu => Some(menus::show(ask)),
        Topic::SpeedMenu => Some(menus::speed(ask)),
        Topic::StatisticsMenu => Some(menus::statistics(ask)),
        Topic::SmallMap => Some(menus::small_map(ask)),
        Topic::Messages => Some(news::messages(ask)),
        Topic::Objectives => Some(news::objectives(ask)),
        Topic::Players => Some(news::players(ask)),
        Topic::Stock => Some(stock::stock(ask)),
        Topic::WareStatistics => Some(stock::flow(ask)),
        Topic::BuildingStatistics => Some(numbers::buildings(ask)),
        Topic::SoldierStatistics => Some(numbers::soldiers(ask)),
        Topic::Statistics => Some(numbers::general(ask)),
        Topic::Encyclopedia => Some(book::book(ask)),
        Topic::World(n) => Some(land::world(ask, *n)),
        Topic::Story(n) => story::story(ask, *n),
        Topic::Extend(n) => market::extend(ask, *n),
        Topic::Asked => crate::asked::page(ask),
    }
}

pub use land::first_tab;
pub(crate) use market::trades_here;
pub use menus::toolbar;
pub use rich::rich;

/// What an entry of the encyclopedia says, for a player's tribe.
pub fn is_known(ask: &Ask, subject: Subject) -> bool {
    book::help(ask, subject).is_some()
}

/// Texts of the data have tags for paragraphs and breaks.
pub fn plain(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(at) = rest.find('<') {
        let Some(end) = rest[at..].find('>') else { break };
        out.push_str(&rest[..at]);
        let tag = rest[at + 1..at + end].split([' ', '=']).next().unwrap_or("");
        if matches!(tag, "br" | "/p") {
            out.push('\n');
        }
        rest = &rest[at + end + 1..];
    }
    out.push_str(rest);
    out.trim().to_owned()
}

fn question(ask: &Ask, sure: &Sure) -> Option<Page> {
    let gone = |id: &wusel_wl::Id| ask.state.as_building(*id).is_none_or(|_| !ask.rules(ask.state.owner(*id)));
    let ship = |id: &wusel_wl::Id| ask.state.as_ship(*id).filter(|_| ask.rules(ask.state.owner(*id)));
    let named;
    let keep = ask.window.value != 0;
    let mut extra = None;
    let (title, body, act) = match sure {
        Sure::Destroy(id) => {
            if gone(id) {
                return None;
            }
            ("Destroy building?", "Do you really want to destroy this building?", Act::Order(Order::Remove { id: *id, all: false }))
        }
        Sure::Dismantle(id) => {
            if gone(id) || !ask.state.may_dismantle(*id) {
                return None;
            }
            extra = Some("Any wares left in the building will be dropped out by the builder, increasing the dismantling time");
            ("Dismantle building?", "Do you really want to dismantle this building?", Act::Order(Order::Dismantle { building: *id, keep }))
        }
        Sure::Enhance(id, into) => {
            let b = ask.state.as_building(*id).filter(|_| !gone(id))?;
            if b.site().is_none() {
                extra = Some("Any wares left in the building will be dropped out by the builder, increasing the enhancing time");
            }
            ("Enhance building?", "Do you really want to enhance this building?", Act::Order(Order::Enhance { building: *id, into: *into, keep }))
        }
        Sure::Sink(id) => {
            named = ask.f("Do you really want to sink %s?", &[&ship(id)?.name]);
            ("Sink the ship?", named.as_str(), Act::Order(Order::Sink(*id)))
        }
        Sure::EndExpedition(id) => {
            ship(id)?;
            ("Cancel expedition?", "Do you really want to cancel the active expedition?", Act::Order(Order::Return(*id)))
        }
        Sure::CancelTrade(id) => {
            ask.state.trade(*id)?;
            ("Cancel?", "Do you really want to cancel this trade agreement?", Act::Order(Order::Deal { trade: *id, deal: wusel_wl::market::Deal::Cancel }))
        }
        Sure::Resign => ("Resign?", "Do you really want to give up and become a spectator?", Act::Order(Order::GiveUp)),
        Sure::Leave => ("Exit Game", "Are you sure you wish to exit this game?", Act::Leave),
        Sure::Load([title, about, keys]) => {
            named = format!("{about}\n\n{keys}");
            (title.as_str(), named.as_str(), Act::LoadNow)
        }
    };
    let mut lines = vec![wrapped(ask.t(body), 260.0).wide()];
    if let Some(tip) = extra {
        let mark = Node::new(Kind::Picture { image: Image::file(if keep { "images/ui_basic/checkbox_checked.png" } else { "images/ui_basic/checkbox_empty.png" }), alpha: 255 });
        lines.push(row(6.0, vec![mark, text(ask.t("Preserve wares")).center()]).act(Act::Value(i32::from(!keep))).tip(ask.t(tip)));
    }
    let yes = press("images/wui/menu_okay.png").least(90.0, 34.0).act(Act::Then(Box::new(act)));
    let no = press("images/wui/menu_abort.png").least(90.0, 34.0).act(Act::Close);
    lines.push(row(8.0, vec![spring(), no, yes, spring()]).wide());
    Some(Page::new(ask.t(title), column(12.0, lines)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tags_go() {
        assert_eq!(plain("one<br>two <b>three</b>"), "one\ntwo three");
        assert_eq!(plain("<rt><p font=x>one</p><p>two</p></rt>"), "one\ntwo");
        assert_eq!(plain("a < b"), "a < b");
    }
}
