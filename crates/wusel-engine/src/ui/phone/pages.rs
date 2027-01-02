// SPDX-License-Identifier: GPL-3.0-or-later

//! A page of the panel as a window: its buttons with their names and numbers, its bars, its lines. So whatever a
//! page has is there, too, where the phone has no window of its own for it.

use super::deeds::{Deed, LEAVING, Screen};
use super::make::Make;
use super::pictures::Art;
use crate::ui::plate::Look;
use crate::ui::{Extra, Ui, crush, labels_below, label_right, sidebars, sites};
use std::collections::HashSet;
use wusel_formats::guidat::{Container, Control};
use wusel_game::game::Command;
use wusel_game::military::TowerOp;
use wusel_phone::icon::Icon;
use wusel_phone::page::{Block, Button, Picture, Row, Window};

/// The page of towers and castles.
pub(super) const TOWER: usize = 16;
/// One step of a slider.
const STEP: i32 = 5;
/// Buttons of the panel that only open or close something beside it, or that the card has.
const ALONE: [&str; 6] =
    ["GUI_CTB_SIDEBAR_TT", "GUI_SV_SIDEBAR_TT", "GUI_CT_SBGROUP_TT", "GUI_CT_SBMAGIC_TT", "GUI_TRADESIDEBAR_TT", "GUI_CT_TRADE_TT"];
const STEPS: [(i32, Option<i32>); 6] = [(0, Some(0)), (-5, None), (-1, None), (1, None), (5, None), (0, Some(100))];

pub(super) fn is_seen(ui: &Ui, page: usize, k: &Control) -> bool {
    k.state & 0x08 == 0 && !ui.ctl_ref(page, k.id).is_some_and(|s| s.hidden)
}

/// What the lines of a page say that are longer than a number.
pub(super) fn words(ui: &Ui, page: usize) -> Vec<String> {
    let Some(c) = ui.container(page) else { return Vec::new() };
    let all = c.controls.iter().filter(|k| k.kind == 21 && is_seen(ui, page, k));
    all.filter_map(|k| ui.ctl_ref(page, k.id)?.text.clone()).filter(|t| !t.is_empty()).collect()
}

/// What a page has, read from top to bottom.
#[derive(Default)]
pub(super) struct Read {
    pub title: String,
    pub blocks: Vec<Block<Deed>>,
    pub keys: Vec<Button<Deed>>,
}

enum Item {
    Tile(Button<Deed>),
    Line(Row<Deed>),
    Words(String),
}

/// Neighbours of the same kind are one block.
fn together(items: Vec<Item>) -> Vec<Block<Deed>> {
    let mut all: Vec<Block<Deed>> = Vec::new();
    for item in items {
        match (item, all.last_mut()) {
            (Item::Tile(b), Some(Block::Tiles(tiles))) => tiles.push(b),
            (Item::Tile(b), _) => all.push(Block::Tiles(vec![b])),
            (Item::Line(r), Some(Block::Rows(rows))) => rows.push(r),
            (Item::Line(r), _) => all.push(Block::Rows(vec![r])),
            (Item::Words(t), _) => all.push(Block::Text(t.into())),
        }
    }
    all
}

impl Make<'_> {
    fn text_of(&self, page: usize, k: &Control) -> String {
        self.ui.ctl_ref(page, k.id).filter(|s| !s.hidden).and_then(|s| s.text.clone()).unwrap_or_default().trim().to_string()
    }

    /// The name of a button.
    pub fn called(&self, page: usize, k: &Control) -> String {
        let usual = self.ui.own_tip(page, k).unwrap_or_else(|| self.ui.text_id(k.tooltip));
        let state = self.ui.ctl_ref(page, k.id);
        // (one that is not possible says why in the place of its name)
        let other = state.filter(|s| !s.disabled || usual.is_empty()).and_then(|s| s.tip.clone());
        other.unwrap_or(usual)
    }

    /// The picture of a button.
    pub fn picture_of(&mut self, page: usize, k: &Control) -> Option<Picture> {
        let state = self.ui.ctl_ref(page, k.id);
        let (house, vehicle, image) = state.map_or((None, None, None), |s| (s.pic, s.vehicle, s.image));
        if let Some(btype) = house {
            return self.house(btype);
        }
        if let Some((tribe, vtype, _)) = vehicle {
            return Some(self.vehicle(tribe, vtype));
        }
        match self.ui.spell_buttons.get(&k.id).filter(|_| page == super::deeds::SPELLS) {
            Some(sidebars::Button::Drawn(_)) => return Some(Icon::Spell.into()),
            Some(&sidebars::Button::Of(set, image, _)) if self.sets.get(set).is_some() => {
                return self.pictures.get(self.sets, Art::Of { set, image, player: 0 });
            }
            _ => {}
        }
        let image = image.map_or(k.image, |i| i.0);
        if image > 0 { self.gui(image) } else { None }
    }

    /// A page of the panel; `skip`: the names of buttons that are not needed.
    pub fn read(&mut self, page: usize, skip: &[&str]) -> Read {
        let Some(c) = self.ui.container(page).cloned() else { return Read::default() };
        let mut out = Read::default();
        let mut items: Vec<(i32, i32, Item)> = Vec::new();
        let mut used = HashSet::new();
        let mut steps: Vec<(usize, Button<Deed>)> = Vec::new();
        for k in &c.controls {
            if k.kind == 4 && k.font == 4 && k.width >= 150 && k.y < 20 {
                out.title = self.text_of(page, k);
                used.insert(k.id);
            }
        }
        let seen: Vec<&Control> = c.controls.iter().filter(|k| is_seen(self.ui, page, k)).collect();
        for k in &seen {
            let name = self.ui.tname(k.tooltip).to_string();
            if skip.contains(&name.as_str()) || ALONE.contains(&name.as_str()) || name.contains("SDBAR") || name.contains("SBAR") {
                continue;
            }
            let state = self.ui.ctl_ref(page, k.id);
            let (on, off) = state.map_or((false, false), |s| (s.pressed, s.disabled));
            let off = off || !self.ui.control_allowed(page, k.kind, k.id);
            let at = (i32::from(k.y), i32::from(k.x));
            let called = self.called(page, k);
            match k.kind {
                0..=3 | 13 | 17..=19 => {
                    if let Some(step) = Ui::step_of(&name) {
                        let n = STEPS.iter().position(|s| *s == step).unwrap_or(0);
                        let text = ["0", "-5", "-1", "+1", "+5", "∞"][n];
                        steps.push((n, Button::plain(Deed::Press(page, k.id), text).dim(off).repeats()));
                        continue;
                    }
                    if name.ends_with("LOCGLO_TT") {
                        let here = Button::plain(Deed::Here, tr!("phone-here")).on(self.ui.sel.local);
                        out.keys.push(here);
                        continue;
                    }
                    let picture = self.picture_of(page, k);
                    if called.is_empty() && picture.is_none() {
                        continue;
                    }
                    let number = self.numbers_at(page, &c, k, &mut used);
                    let button = Button { picture, ..Button::plain(Deed::Press(page, k.id), called) };
                    items.push((at.0, at.1, Item::Tile(button.on(on).dim(off).number(number))));
                }
                5 | 6 if k.width <= 60 && k.height > 10 => {
                    let number = self.numbers_at(page, &c, k, &mut used);
                    if number.is_empty() {
                        continue;
                    }
                    let mut row = Row::new(called);
                    (row.picture, row.value) = (self.picture_of(page, k), number.into());
                    items.push((at.0, at.1, Item::Line(row)));
                }
                16 => {
                    let value = self.ui.value(page, k.id);
                    let mut row = Row::new(called);
                    row.wanted = format!("{value} %").into();
                    row.less = (!off).then_some(Deed::Slide(page, k.id, value - STEP));
                    row.more = (!off).then_some(Deed::Slide(page, k.id, value + STEP));
                    items.push((at.0, at.1, Item::Line(row)));
                }
                10 if !called.is_empty() => {
                    let value = self.ui.value(page, k.id);
                    items.push((at.0, at.1, Item::Words(format!("{called}: {value} %"))));
                }
                9 => {
                    let rows = self.ui.ctl_ref(page, k.id).and_then(|s| s.chart.clone()).unwrap_or_default();
                    for (i, (name, value, ..)) in (0i32..).zip(rows) {
                        items.push((at.0, at.1 + i, Item::Line(Row { value: value.into(), ..Row::new(name) })));
                    }
                }
                _ => {}
            }
        }
        for k in &seen {
            if matches!(k.kind, 4 | 21) && !used.contains(&k.id) {
                let text = self.text_of(page, k);
                // (a number by itself would say nothing)
                if text.chars().any(char::is_alphabetic) {
                    items.push((k.y.into(), k.x.into(), Item::Words(text)));
                }
            }
        }
        self.lines_of(&c, &mut items);
        items.sort_by_key(|i| (i.0 / 12, i.1));
        out.blocks = together(items.into_iter().map(|i| i.2).collect());
        steps.sort_by_key(|s| s.0);
        out.keys.splice(0..0, steps.into_iter().map(|s| s.1));
        out
    }

    /// The numbers that belong to a button or a picture: below it, or else beside it.
    fn numbers_at(&self, page: usize, c: &Container, k: &Control, used: &mut HashSet<u16>) -> String {
        let mut all = labels_below(c, k);
        all.retain(|l| is_seen(self.ui, page, l) && !used.contains(&l.id) && !self.text_of(page, l).is_empty());
        if all.is_empty() {
            all.extend(label_right(c, k).filter(|l| is_seen(self.ui, page, l) && !used.contains(&l.id)));
        }
        used.extend(all.iter().map(|l| l.id));
        all.iter().map(|l| self.text_of(page, l)).filter(|t| !t.is_empty()).collect::<Vec<_>>().join("  ")
    }

    /// Our own lines on this page.
    fn lines_of(&mut self, c: &Container, items: &mut Vec<(i32, i32, Item)>) {
        let (x, y) = (f32::from(c.x), f32::from(c.y));
        let inside = |r: [f32; 4]| {
            let (mx, my) = (r[0] + r[2] / 2.0, r[1] + r[3] / 2.0);
            mx >= x && my >= y && mx < x + f32::from(c.width) && my < y + f32::from(c.height)
        };
        let mine: Vec<Extra> = self.ui.extras.iter().filter(|e| inside(e.rect)).cloned().collect();
        for e in mine {
            let name = if e.text.is_empty() { e.tip.clone().unwrap_or_default() } else { e.text.clone() };
            let name = if let Some(percent) = e.bar.filter(|_| e.tip.is_none()) { tr!("ui-health", percent = percent) } else { name };
            if name.is_empty() {
                continue;
            }
            let deed = match (&e.local, e.goto) {
                (Some(local), _) => Some(Deed::Local(*local)),
                (_, Some(at)) => Some(Deed::Go(at)),
                _ if !e.act.is_empty() => Some(Deed::Send(e.act.clone())),
                _ => None,
            };
            let item = match deed {
                Some(deed) => {
                    let picture = match e.look {
                        Look::Picture(image, _) => self.gui(image),
                        Look::Good(good) => Some(self.good(good)),
                        Look::Who(who) => Some(self.member(who)),
                        _ => None,
                    };
                    Item::Tile(Button { picture, ..Button::plain(deed, name) }.on(e.on).dim(e.off))
                }
                None => Item::Words(name),
            };
            items.push(((e.rect[1] - y) as i32, (e.rect[0] - x) as i32, item));
        }
    }

    /// Everything a page of the panel has, as a window.
    pub fn panel_page(&mut self, page: usize) -> Window<Deed> {
        let there = self.ui.behind(self.state, page);
        let mut w = self.window(Screen::Page(page), "");
        if !there {
            return w;
        }
        let read = self.read(page, &[]);
        let house = self.ui.snap.ctx.sidebar == Some(page);
        w.title = match read.title {
            t if !t.is_empty() => t.into(),
            _ if house => self.ui.building_name(self.ui.snap.ctx.btype).into(),
            _ => match page {
                LEAVING => tr!("phone-leave").into(),
                super::deeds::SPELLS => tr!("phone-spells").into(),
                super::deeds::WEAPONS => self.ui.building_name(wusel_game::ids::building::WEAPONSMITH).into(),
                super::deeds::TOOLS => self.ui.building_name(wusel_game::ids::building::TOOLSMITH).into(),
                _ => "".into(),
            },
        };
        (w.blocks, w.keys) = (read.blocks, read.keys);
        if page == sites::TRADE {
            w.keys.push(super::make::leads(Screen::Page(sites::PARTNERS), tr!("phone-partners"), Icon::Flag));
        }
        if page == LEAVING {
            w.back = Some(Deed::Close);
        }
        w
    }

    /// How many of each kind of soldier a tower wants.
    fn garrison(&mut self) -> Block<Deed> {
        let id = self.ui.snap.ctx.id;
        let wish = self.ui.snap.tower_wish;
        let kinds = [(0u8, tr!("phone-sword"), Icon::Sword), (1, tr!("phone-bow"), Icon::Bow)];
        let row = |(kind, name, icon): (u8, String, Icon)| {
            let order = |op: TowerOp| Some(Deed::Send(vec![Command::TowerCommand { id, op }]));
            let mut row = Row::new(name);
            (row.picture, row.wanted) = (Some(icon.into()), wish[usize::from(kind)].to_string().into());
            (row.less, row.more) = (order(TowerOp::Less { kind }), order(TowerOp::More { kind }));
            row
        };
        Block::Rows(kinds.map(row).into())
    }

    /// The page of the building or of those who are selected, without what its card has.
    pub fn selected_page(&mut self) -> Option<Window<Deed>> {
        let units = self.state.window == Some(Screen::Units);
        let page = if units { self.ui.selection_panel(self.g) } else { self.ui.snap.ctx.container };
        let gone = if units { self.ui.units.is_empty() } else { self.ui.building_shown().is_none() };
        if gone || page == crush::PAGE || !self.ui.is_open(page) {
            return None;
        }
        let read = self.read(page, &["GUI_CT_DSTROY_TT", "GUI_CT_NEXT_TT"]);
        let mut w = self.window(if units { Screen::Units } else { Screen::House }, read.title);
        (w.blocks, w.keys) = (read.blocks, read.keys);
        if page == TOWER && !self.about.watches {
            w.blocks.insert(0, self.garrison());
        }
        if !units {
            w.blocks.push(Block::Title(tr!("phone-of-kind").into()));
            w.blocks.push(Block::Tiles(self.of_kind()));
            if self.ui.snap.ctx.sidebar == Some(sites::TRADE) {
                w.keys.push(super::make::leads(Screen::Page(sites::PARTNERS), tr!("phone-partners"), Icon::Flag));
            }
        }
        Some(w)
    }
}
