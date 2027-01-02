// SPDX-License-Identifier: GPL-3.0-or-later

//! The card at the lower edge: what the next tap on the land does, who is selected, or which building.

use super::deeds::{Deed, Mode, Order, SPELLS, Screen};
use super::make::{Make, leads};
use super::pages::TOWER;
use crate::keys::{Own, Which};
use crate::ui::sidebars::{Band, Member, spell_of};
use crate::ui::{Context, Local, sites};
use wusel_game::entity::{Id, Kind};
use wusel_game::game::Command;
use wusel_game::military::wt;
use wusel_input::action::Action;
use wusel_phone::icon::Icon;
use wusel_phone::page::{Block, Button, Card, Window, Words};

/// Pages of the panel for the selected ones.
const SOLDIERS: usize = 45;
const SPECIALISTS: usize = 44;
const GENERAL: usize = 40;
const LOAD: usize = 41;
/// The page of a building site.
const SITE: usize = sites::PAGE;

fn card(title: String, buttons: Vec<Button<Deed>>) -> Option<Card<Deed>> {
    Some(Card { title: title.into(), health: None, buttons })
}

fn act(order: Order, text: String, icon: Icon) -> Button<Deed> {
    Button::new(Deed::Order(order), text, icon)
}

impl Make<'_> {
    pub fn card(&mut self) -> Option<Card<Deed>> {
        if let Some(btype) = self.ui.selected_building {
            return self.placing(btype);
        }
        let done = || act(Order::Cross, tr!("phone-done"), Icon::Tick);
        if let Some(signal) = self.state.signal {
            let title = tr!("phone-signal-where", signal = &crate::signals::name(signal));
            return card(title, vec![Button::new(Deed::Unselect, tr!("phone-cancel"), Icon::Cross)]);
        }
        if self.ui.work_area.is_some() {
            return card(tr!("phone-area-where"), vec![done()]);
        }
        let where_to = match () {
            _ if self.ui.trade_pick.is_some() => Some(self.ui.trade_refused.and_then(crate::ui::vehicles::no_way).unwrap_or_else(|| tr!("phone-trade-where"))),
            _ if self.ui.unload => Some(tr!("phone-unload-where")),
            _ if self.ui.casting() => Some(tr!("phone-spell-where")),
            _ if self.ui.patrol => Some(tr!("phone-patrol-where")),
            _ => None,
        };
        if let Some(title) = where_to {
            return card(title, vec![act(Order::Cross, tr!("phone-cancel"), Icon::Cross)]);
        }
        match self.ui.context {
            Context::Building { id } if self.ui.is_open(self.ui.snap.ctx.container) && self.ui.snap.ctx.id == id => self.house_card(id),
            _ if !self.ui.units.is_empty() => self.units_card(),
            _ => None,
        }
    }

    /// The house in hand: where it is shown it is built by the tick.
    fn placing(&mut self, btype: u16) -> Option<Card<Deed>> {
        let name = self.ui.building_name(btype);
        let title = match (self.about.shown, self.about.fits) {
            (false, _) => tr!("phone-place-where", house = &name),
            (_, true) => tr!("phone-place-fits", house = &name),
            _ => tr!("phone-place-not", house = &name),
        };
        let again = crate::options::value("repeat_build") == 2;
        let turn = Deed::Local(Local::Turn { key: "repeat_build", to: if again { 0 } else { 2 } });
        let buttons = vec![
            act(Order::Cross, tr!("phone-cancel"), Icon::Cross),
            Button::new(turn, tr!("phone-place-again"), Icon::Again).on(again),
            act(Order::Tick, tr!("phone-place"), Icon::Tick).dim(!self.about.fits),
        ];
        card(title, buttons)
    }

    // ---- units ----

    fn units_card(&mut self) -> Option<Card<Deed>> {
        let page = self.ui.selection_panel(self.g);
        let units = self.ui.units.clone();
        let (band, kinds) = self.ui.band(self.g, 0, &units);
        let band: Band = band?;
        let kind = self.named(page, &kinds, band.count);
        if kinds.iter().all(|k| k.0 == Member::Settler(wusel_game::ids::settler::DONKEY)) {
            let more = leads(Screen::Units, tr!("phone-more"), Icon::More);
            return card(kind, vec![more, self.done()]);
        }
        if self.about.watches {
            return card(kind, vec![self.done()]);
        }
        let works = page == SPECIALISTS;
        let hint = match (self.state.adding, self.state.mode, works, self.state.append) {
            (true, ..) => tr!("phone-hint-add"),
            (_, _, _, true) => tr!("phone-hint-append"),
            (_, Mode::Patrol, ..) => tr!("phone-hint-patrol"),
            (_, Mode::Walk, ..) => tr!("phone-hint-walk"),
            (_, _, true, _) => tr!("phone-hint-work"),
            (_, _, _, _) if page == SOLDIERS => tr!("phone-hint-go"),
            _ => tr!("phone-hint-drive"),
        };
        let mode = self.state.mode;
        let button = |m: Mode, text: String, icon: Icon| Button::new(Deed::Mode(m), text, icon).on(m == mode);
        let first = match page {
            SPECIALISTS => button(Mode::Do, tr!("phone-work"), Icon::Tool),
            LOAD => button(Mode::Do, tr!("phone-drive"), Icon::Cart),
            _ => button(Mode::Do, tr!("phone-fight"), Icon::Fight),
        };
        let mut all = vec![first];
        if page != LOAD {
            all.push(button(Mode::Walk, tr!("phone-walk"), Icon::Walk));
        }
        match page {
            SOLDIERS if self.ui.snap.priest => all.push(leads(Screen::Spells, tr!("phone-cast"), Icon::Spell)),
            SOLDIERS => all.push(button(Mode::Patrol, tr!("phone-patrol"), Icon::Patrol)),
            SPECIALISTS => all.extend(self.pressing(page, "GUI_CT_MORPH_TT", tr!("phone-dismiss"), Icon::Door)),
            _ => all.extend(self.of_vehicles(page)),
        }
        all.push(act(Order::Halt, tr!("phone-halt"), Icon::Halt));
        all.push(leads(Screen::Choose, tr!("phone-choose"), Icon::Choose));
        all.push(self.done());
        let health = (band.percent < 100).then_some(band.percent as f32 / 100.0);
        Some(Card { title: format!("{kind}  ·  {hint}").into(), health, buttons: all })
    }

    fn done(&self) -> Button<Deed> {
        Button::new(Deed::Unselect, tr!("phone-done"), Icon::Tick)
    }

    /// Who is selected, and how many.
    fn named(&self, page: usize, kinds: &[(Member, usize)], count: usize) -> String {
        match kinds {
            [(who, _)] if page != SOLDIERS || self.ui.snap.priest => match self.name(*who) {
                name if count == 1 => name,
                name => tr!("phone-many", name = &name, count = count),
            },
            _ if page == SOLDIERS => tr!("phone-soldiers", count = count),
            _ if page == SPECIALISTS => tr!("phone-specialists", count = count),
            _ => tr!("phone-vehicles", count = count),
        }
    }

    /// The one button that depends on the kind of vehicle.
    fn of_vehicles(&self, page: usize) -> Option<Button<Deed>> {
        if page == LOAD {
            let found = self.pressing(page, "GUI_VEHICLE_NEWSETTLEMENT_TT", tr!("phone-found"), Icon::Flag);
            return found.or_else(|| self.pressing(page, "GUI_VEHICLE_FOUNDATION_TT", tr!("phone-founder"), Icon::Flag));
        }
        let unload = self.pressing(page, "GUI_CT_UNLOAD_TT", tr!("phone-unload"), Icon::Unload).filter(|b| !b.dim);
        let ammo = self.line(|c| matches!(c, Command::RequestAmmo { .. }));
        let ammo = ammo.map(|e| Button::new(Deed::Send(e.act.clone()), tr!("phone-ammo"), Icon::Ammo));
        let aboard = || self.pressing(page, "GUI_CT_LOAD_TT", tr!("phone-aboard"), Icon::Unload).filter(|b| page == GENERAL && !b.dim && self.ui.snap.ferry.is_some());
        unload.or(ammo).or_else(aboard)
    }

    /// Who of them stays selected, who comes along, and the next ones.
    pub fn choose(&mut self) -> Option<Window<Deed>> {
        if self.ui.units.is_empty() {
            return None;
        }
        let page = self.ui.selection_panel(self.g);
        let units = self.ui.units.clone();
        let mut w = self.window(Screen::Choose, tr!("phone-choose"));
        let own = |own: Own, text: String, icon: Icon| act(Order::Own(own), text, icon);
        let only = |which: Which, text: String, icon: Icon| own(Own::Only(which), text, icon);
        if page == SOLDIERS {
            let arm = |t: u8| {
                let is = |id: &Id| matches!(self.g.entities.get(*id).map(|e| &e.kind), Some(Kind::Settler(s)) if wusel_game::military::warrior_type(s.stype) == t);
                units.iter().filter(|id| is(id)).count()
            };
            let arms = [(wt::SWORD, tr!("phone-sword"), Icon::Sword), (wt::BOW, tr!("phone-bow"), Icon::Bow), (wt::SPECIAL, tr!("phone-special"), Icon::Fight)];
            let level = |n: u8| only(Which::Level(n), tr!("flow-stat-level", n = n), Icon::People).number(n.to_string());
            let mut stay: Vec<_> = (1..=3).map(level).collect();
            for (t, text, icon) in arms {
                let n = arm(t);
                stay.push(only(Which::Arm(t), text, icon).number(n.to_string()).dim(n == 0));
            }
            stay.push(own(Own::Healthy, tr!("phone-healthy"), Icon::Heart));
            stay.push(own(Own::Wounded, tr!("phone-wounded"), Icon::Heart).dim(self.ui.snap.wounded.is_empty()));
            stay.push(only(Which::Best, tr!("phone-best"), Icon::First));
            stay.push(only(Which::Lowest, tr!("phone-lowest"), Icon::People));
            w.blocks.push(Block::Title(tr!("phone-only").into()));
            w.blocks.push(Block::Tiles(stay));
        }
        if page == SPECIALISTS {
            let lines: Vec<(String, Local, bool)> =
                self.ui.extras.iter().filter_map(|e| Some((e.text.clone(), e.local.filter(|l| matches!(l, Local::Take(_)))?, e.off))).collect();
            if !lines.is_empty() {
                w.blocks.push(Block::Title(tr!("phone-only").into()));
                w.blocks.push(Block::Choices(lines.into_iter().map(|(text, local, off)| Button::plain(Deed::Local(local), text).dim(off)).collect()));
            }
        }
        w.blocks.push(Block::Title(tr!("phone-others").into()));
        w.blocks.push(Block::Tiles(vec![
            act(Order::Alike(false), tr!("phone-alike"), Icon::People),
            act(Order::Alike(true), tr!("phone-all-alike"), Icon::People),
            act(Order::Act(Action::SelectSoldiers), tr!("phone-all-soldiers"), Icon::Sword),
            act(Order::Act(Action::PreviousOfKind), tr!("phone-previous"), Icon::Previous),
            act(Order::Act(Action::NextOfKind), tr!("phone-next"), Icon::Next),
            act(Order::Idle, tr!("phone-idle"), Icon::Find).dim(!self.about.idle),
        ]));
        w.blocks.push(Block::Title(tr!("phone-tap").into()));
        w.blocks.push(Block::Choices(vec![
            Button::plain(Deed::Adding, tr!("phone-tap-adds")).on(self.state.adding),
            Button::plain(Deed::Append, if page == SPECIALISTS { tr!("phone-tap-way") } else { tr!("phone-tap-appends") }).on(self.state.append),
        ]));
        w.keys = vec![
            leads(Screen::Groups, tr!("ui-army-title"), Icon::Group),
            leads(Screen::Units, tr!("phone-more"), Icon::More),
        ];
        let wheels = self.ui.snap.wheelers.clone();
        if !wheels.is_empty() && matches!(page, GENERAL | LOAD) {
            let question = tr!("phone-destroy-sure", count = wheels.len());
            let all = wheels.into_iter().map(|id| Command::DestroyVehicle { id }).collect();
            w.keys.push(Button::new(Deed::Sure(question, all), tr!("phone-destroy"), Icon::Crush));
        }
        Some(w)
    }

    /// The spells of the priests, or of the shamans.
    pub fn spells(&mut self) -> Option<Window<Deed>> {
        if !self.ui.snap.priest {
            return None;
        }
        let there = self.ui.behind(self.state, SPELLS);
        let mut w = self.window(Screen::Spells, tr!("phone-spells"));
        if !there {
            return Some(w);
        }
        let Some(c) = self.ui.container(SPELLS).cloned() else { return Some(w) };
        let mut buttons: Vec<_> = c.controls.iter().filter(|k| spell_of(self.ui.tname(k.tooltip)).is_some()).collect();
        buttons.sort_by_key(|k| (k.y, k.x));
        let mut all = Vec::new();
        for k in buttons {
            let state = self.ui.ctl_ref(SPELLS, k.id);
            if k.state & 0x08 != 0 || state.is_some_and(|s| s.hidden) {
                continue;
            }
            let (on, dim) = state.map_or((false, false), |s| (s.pressed, s.disabled));
            // (what it costs stands right of it)
            let beside = |l: &&wusel_formats::guidat::Control| l.kind == 4 && l.x > k.x && (i32::from(l.y) - i32::from(k.y) - 10).abs() <= 8;
            let cost = c.controls.iter().find(beside).and_then(|l| self.ui.ctl_ref(SPELLS, l.id)?.text.clone()).unwrap_or_default();
            let name = self.ui.own_tip(SPELLS, k).unwrap_or_else(|| self.ui.text_id(k.tooltip));
            let picture = self.picture_of(SPELLS, k).unwrap_or(Icon::Spell.into());
            all.push(Button::new(Deed::Press(SPELLS, k.id), name, picture).number(cost).on(on).dim(dim));
        }
        let casts: Vec<_> = self.ui.extras.iter().filter(|e| matches!(e.local, Some(Local::ShamanCast(_)))).cloned().collect();
        for e in casts {
            if let Some(local) = e.local {
                all.push(Button::new(Deed::Local(local), e.text, Icon::Spell).on(e.on).dim(e.off));
            }
        }
        w.blocks.push(Block::Tiles(all));
        let mana = self.g.players.get(usize::from(self.ui.player.saturating_sub(1))).map_or(0, |p| p.mana);
        let mana = if self.ui.dark { self.ui.shamans(self.g).1.to_string() } else { mana.to_string() };
        w.foot = vec![wusel_phone::page::Bit::Words(tr!("phone-mana", mana = &mana).into())];
        Some(w)
    }

    // ---- buildings ----

    fn house_card(&mut self, id: Id) -> Option<Card<Deed>> {
        let (ctx, g) = (self.ui.snap.ctx.clone(), self.g);
        let page = ctx.container;
        let b = g.entities.building(id)?;
        let name = self.ui.building_name(ctx.btype);
        let state = match &b.site {
            Some(site) => Some(tr!("phone-site", percent = site.work_done * 100 / site.work_total.max(1))),
            None => g.why_idle(id).map(|why| self.ui.reason(&why)),
        };
        let many = if self.ui.houses > 1 { format!("  ×{}", self.ui.houses) } else { String::new() };
        let title: Words = [Some(format!("{name}{many}")), state].into_iter().flatten().collect::<Vec<_>>().join("  ·  ").into();
        let health = g.house_health(id).filter(|(now, all)| now < all && b.site.is_none()).map(|(now, all)| now as f32 / all.max(1) as f32);
        let mut all = Vec::new();
        if page == TOWER {
            all.extend(self.pressing(page, "GUI_CT_FULL_TT", tr!("phone-fill"), Icon::Full));
            all.extend(self.pressing(page, "GUI_CT_EMPTY_TT", tr!("phone-empty"), Icon::Empty));
        } else if page == SITE {
            all.extend(self.pressing(page, "GUI_CT_HIGHPRIORITY_TT", tr!("phone-first"), Icon::First));
        } else {
            let (text, icon) = if ctx.working { (tr!("phone-stop"), Icon::Pause) } else { (tr!("phone-go"), Icon::Play) };
            all.extend(self.pressing(page, "GUI_CT_STPWRK_TT", text, icon));
        }
        for name in ["GUI_CT_WRKAR_TT", "GUI_CTB_WORKAREA_TT"] {
            all.extend(self.pressing(page, name, tr!("phone-area"), Icon::Area));
        }
        if let Some(side) = ctx.sidebar {
            let (text, icon) = match side {
                sites::GOODS => (tr!("phone-takes"), Icon::Goods),
                sites::TRADE => (tr!("phone-trade"), Icon::Cart),
                _ => (tr!("phone-orders"), Icon::Tool),
            };
            all.push(leads(Screen::Page(side), text, icon));
        }
        if let Some((next, e)) = ctx.next.and_then(|next| Some((next, g.entities.get(next)?))) {
            all.push(Button::new(Deed::NextHouse(next, e.pos), tr!("phone-next"), Icon::Next));
        }
        // (the card has room for six)
        all.truncate(4);
        all.push(Button::new(Deed::Crush, tr!("phone-demolish"), Icon::Crush).dim(ctx.besieged));
        all.push(leads(Screen::House, tr!("phone-more"), Icon::More));
        if self.about.watches {
            all.retain(|b| matches!(b.deed, Some(Deed::NextHouse(..) | Deed::Open(Screen::House))));
        }
        Some(Card { title, health, buttons: all })
    }

    /// For the buildings of the same kind, and the way to others.
    pub fn of_kind(&mut self) -> Vec<Button<Deed>> {
        let own = |own: Own, text: String, icon: Icon| act(Order::Own(own), text, icon);
        let btype = self.ui.snap.ctx.btype;
        let house = self.house(btype).unwrap_or(Icon::Build.into());
        let site = self.ui.snap.ctx.container == SITE;
        let mut all = vec![Button::new(Deed::House(btype), tr!("phone-one-more"), house)];
        if site {
            all.push(own(Own::PriorityOfKind, tr!("phone-first-kind"), Icon::First));
            all.push(own(Own::NoPriority, tr!("phone-first-none"), Icon::First));
            all.push(own(Own::PriorityNext, tr!("phone-first-next"), Icon::Next));
            all.push(own(Own::Site { back: false }, tr!("phone-site-next"), Icon::Next));
        } else {
            all.push(act(Order::Act(Action::StopWorkOfKind), tr!("phone-stop-kind"), Icon::Pause));
        }
        all.push(act(Order::Act(Action::PreviousOfKind), tr!("phone-previous"), Icon::Previous));
        all.push(act(Order::Act(Action::NextOfKind), tr!("phone-next"), Icon::Next));
        all.push(own(Own::AskCrush, tr!("phone-ask-always"), Icon::Help).on(crate::options::value("ask_crush") == 0));
        all
    }
}
