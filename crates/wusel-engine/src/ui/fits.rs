//! Goes through every page of the side panel, everything of ours switched on, in all languages
//! and with every people: nothing of ours lies on something else, and no word is cut (with the
//! installed game only).

use super::modern::TRIED;
use super::panels::Bind;
use super::plate::{self, Look};
use super::sidebars::GROUPS;
use super::{Context, Extra, Local, Ui, label_right, tables};
use crate::text::{Align, TextRenderer};
use wusel_formats::guidat::{Container, Control};
use wusel_game::entity::Kind;
use wusel_game::game::{Command, Game};
use wusel_game::ids::settler;
use wusel_game::vehicle::vt;
use std::collections::BTreeMap;

type Rect = [f32; 4];

const AIR: f32 = 2.0;

fn meet(a: Rect, b: Rect) -> bool {
    // (a line of the frame may touch)
    let inside = |i: usize| a[i] + 1.0 < b[i] + b[i + 2] && b[i] + 1.0 < a[i] + a[i + 2];
    inside(0) && inside(1)
}

fn within(a: Rect, b: Rect) -> bool {
    a[0] >= b[0] && a[1] >= b[1] && a[0] + a[2] <= b[0] + b[2] && a[1] + a[3] <= b[1] + b[3]
}

/// Where the letters of a text in `r` are (a line has some air above and below them).
fn letters(r: Rect, wide: f32, high: f32, align: Align, middle: bool) -> Rect {
    let x = match align {
        Align::Left => r[0],
        Align::Center => r[0] + (r[2] - wide) / 2.0,
        Align::Right => r[0] + r[2] - wide,
    };
    let y = if middle { r[1] + (r[3] - high) / 2.0 } else { r[1] };
    [x, y + AIR, wide, high - 2.0 * AIR]
}

impl Ui {
    /// What a line or button of ours covers, and whether all its words can be read.
    fn covered(&mut self, e: &Extra) -> (Rect, bool) {
        let room = plate::room(e);
        let line = TextRenderer::line_height(e.font);
        if e.wrap {
            let lines = crate::painter::wrap(&e.text, room[2], |s| self.text.line_width(s, e.font));
            let wide = lines.iter().map(|l| self.text.line_width(l, e.font)).fold(0.0, f32::max);
            let high = line * lines.len() as f32;
            return (letters(room, wide, high, Align::Center, false), wide <= room[2] && high <= e.rect[3] + 2.0);
        }
        let (align, k) = self.set_words(e);
        let lines: Vec<&str> = e.text.split('\n').collect();
        let wide = lines.iter().map(|l| self.text.line_width(l, e.font)).fold(0.0, f32::max) * k;
        let high = line * lines.len() as f32;
        let whole = e.text.is_empty() || (wide <= room[2] + 0.5 && high <= e.rect[3] + 2.0);
        let rect = if !e.clear && (e.clickable() || e.on || e.look != Look::Plate) { e.rect } else { letters(room, wide, high, align, lines.len() == 1) };
        (rect, whole)
    }

    /// What a control of the game covers now.
    fn drawn(&mut self, page: &Container, k: &Control) -> Option<Rect> {
        let st = self.ctl_ref(page.index, k.id).cloned().unwrap_or_default();
        if st.hidden || k.state & 0x08 != 0 {
            return None;
        }
        let r = [f32::from(page.x + k.x), f32::from(page.y + k.y), f32::from(k.width), f32::from(k.height)];
        if matches!(k.kind, 4 | 14 | 15 | 19 | 20 | 21) {
            let text = st.text.filter(|t| !t.trim().is_empty())?;
            let font = st.font.unwrap_or(k.font);
            let format = k.text_format & 0x7f;
            let align = match format {
                1 | 4 | 7 => Align::Center,
                2 | 5 => Align::Right,
                _ => Align::Left,
            };
            let lines = match format {
                3..=5 => vec![text],
                _ => crate::painter::wrap(&text, r[2] - 4.0, |s| self.text.line_width(s, font)),
            };
            let wide = lines.iter().map(|l| self.text.line_width(l, font)).fold(0.0, f32::max);
            return Some(letters(r, wide.min(r[2]), TextRenderer::line_height(font) * lines.len() as f32, align, matches!(format, 3..=5)));
        }
        let shows = st.image.map_or(k.image, |i| i.0) > 0 || st.pic.is_some() || st.vehicle.is_some() || matches!(k.kind, 9 | 10);
        shows.then_some(r)
    }

    /// What is wrong with the pages of the panel with fewer pages: something lies on something else
    /// (and did not in the game's files), is beside its page, or has no room for its words.
    fn faults_of_places(&mut self) -> Vec<String> {
        let mut out = Vec::new();
        let mut all: Vec<(usize, Control, Rect)> = Vec::new();
        let laid: Vec<usize> = self.open.iter().map(|d| d.container).filter(|c| self.is_laid(*c)).collect();
        for c in laid {
            let page = self.page(c).cloned().unwrap();
            for k in &page.controls {
                let Some(r) = self.drawn(&page, k) else { continue };
                if k.x + k.width > page.width || k.y + k.height > page.height {
                    out.push(format!("control {} of page {c} is beside it", k.id));
                }
                let st = self.ctl_ref(c, k.id).cloned().unwrap_or_default();
                if let Some(text) = st.text.filter(|_| k.kind == 4 && self.file_size(c, k)[0] != k.width && (3..=5).contains(&(k.text_format & 0x7f))) {
                    let wide = self.text.line_width(&text, st.font.unwrap_or(k.font));
                    if wide > f32::from(k.width) {
                        out.push(format!("control {} of page {c}: no room for \"{text}\"", k.id));
                    }
                }
                all.push((c, k.clone(), r));
            }
        }
        let in_file = |ui: &Self, c: usize, id: u16| ui.container(c).and_then(|p| p.controls.iter().find(|k| k.id == id)).map(|k| [k.x, k.y, k.width, k.height].map(f32::from));
        for (i, (c, k, r)) in all.iter().enumerate() {
            for (d, l, s) in all[i + 1..].iter().filter(|(_, _, s)| meet(*r, *s)) {
                let slider = |a: u8, b: u8| a == 16 && matches!(b, 7 | 8);
                let before = c == d && in_file(self, *c, k.id).zip(in_file(self, *d, l.id)).is_some_and(|(a, b)| meet(a, b));
                if !before && !slider(k.kind, l.kind) {
                    out.push(format!("control {} of page {c} {r:?} lies on {} of page {d} {s:?}", k.id, l.id));
                }
            }
        }
        out
    }

    /// What is wrong with the pages that are open.
    fn faults(&mut self) -> Vec<String> {
        let mut out = self.faults_of_places();
        let pages: Vec<Container> = self.open.iter().filter_map(|d| self.page(d.container).cloned()).collect();
        let ours: Vec<Extra> = self.extras.iter().filter(|e| !e.clear || !e.text.is_empty()).cloned().collect();
        let covered: Vec<(Rect, bool)> = ours.iter().map(|e| self.covered(e)).collect();
        for (i, (e, &(rect, whole))) in ours.iter().zip(&covered).enumerate() {
            let name = if e.text.is_empty() { format!("{:?}", e.look) } else { format!("\"{}\"", e.text) };
            if !whole {
                out.push(format!("{name} is cut"));
            }
            for (other, &(there, _)) in ours[i + 1..].iter().zip(&covered[i + 1..]) {
                if meet(rect, there) {
                    out.push(format!("{name} {rect:?} lies on \"{}\" {:?} {there:?}", other.text, other.look));
                }
            }
            // (the box beside the page about a good has no controls)
            if self.wares.beside.is_some_and(|area| within(rect, area)) {
                continue;
            }
            // (a bar at the side lies over the page's edge)
            let on = pages.iter().rev().find(|p| within(rect, [p.x.into(), p.y.into(), p.width.into(), p.height.into()]));
            let Some(page) = on else {
                // (the pages with statistics are full: the button on their upper edge must leave the others free)
                let above = |p: &Container| matches!(p.index, 28 | 75 | 76) && within(rect, [p.x.into(), f32::from(p.y) - 30.0, p.width.into(), 30.0]);
                if pages.iter().any(above) {
                    let on = pages.iter().flat_map(|p| p.controls.iter().map(move |k| (p, k))).find(|(p, k)| self.drawn(p, k).is_some_and(|there| meet(rect, there)));
                    out.extend(on.map(|(p, k)| format!("{name} {rect:?} lies on control {} ({}) of page {}", k.id, self.tname(k.tooltip), p.index)));
                } else {
                    out.push(format!("{name} {rect:?} is beside every page"));
                }
                continue;
            };
            for k in &page.controls {
                let there = self.drawn(page, k).filter(|&there| meet(rect, there));
                // (the words about its curves stand in the chart)
                if there.is_some_and(|there| k.kind != 9 || e.look != Look::Plate || !within(rect, there)) {
                    out.push(format!("{name} {rect:?} lies on control {} ({}) of page {}", k.id, self.tname(k.tooltip), page.index));
                }
            }
        }
        out
    }
}

const DARK: u8 = wusel_game::military::DARK_TRIBE;

/// Player 1 plays the Dark Tribe.
fn dark_game(dir: &std::path::Path, rules: &std::sync::Arc<wusel_game::rules::Rules>) -> Option<Game> {
    let map = wusel_game::randmap::open_map(&dir.join("Map/Multiplayer/Rush Me.map")).ok()?;
    let mut setup = wusel_game::script::GameSetup::from_map(&map);
    setup.tribes = vec![0; setup.slots.len()];
    setup.tribes[0] = DARK;
    let g = Game::from_map_with(&map, rules.clone(), setup).ok()?;
    g.dark_playable(1).then_some(g)
}

/// A game in which player 1 has one of everything, and where.
fn everything(g: &mut Game) -> (Vec<u32>, Vec<Vec<u32>>) {
    let start = g.players[0].start;
    let mut houses = Vec::new();
    for btype in 1..=120u16 {
        let n = i32::from(btype);
        let at = start.offset(-30 + n % 10 * 6, -30 + n / 10 * 6);
        if g.world.inside(at) {
            houses.extend(g.place_finished_building(1, btype, at));
        }
    }
    let mut groups = Vec::new();
    let man = |g: &mut Game, stype: u16, unit: bool| {
        let id = g.spawn_settler(1, stype, start.offset(3, 3))?;
        if unit {
            g.make_unit(id);
        }
        Some(id)
    };
    let soldiers: Vec<u32> = (29..=44).filter_map(|t| man(g, t, true)).collect();
    let others: Vec<u32> = (46..=50).filter_map(|t| man(g, t, false)).collect();
    groups.extend([soldiers.clone(), others.clone(), [&soldiers[..1], &others[..1]].concat()]);
    groups.extend(man(g, settler::PRIEST, true).map(|id| vec![id]));
    let mut all = Vec::new();
    for vtype in 0..wusel_game::vehicle::vt::COUNT as u8 {
        if let Some(id) = g.add_vehicle(1, vtype, start.offset(8 + i32::from(vtype), 4), -1) {
            groups.push(vec![id]);
            all.push(id);
        }
    }
    groups.push(all);
    groups.extend(g.create_kopter(1, start, 0).map(|id| vec![id]));
    (houses, groups)
}

/// Looks at every page once.
fn walk(ui: &mut Ui, g: &Game, houses: &[u32], groups: &[Vec<u32>], mut look: impl FnMut(&mut Ui, String)) {
    let sound = crate::audio::Settings::default();
    let mut look = |ui: &mut Ui, name: String| {
        // (some of it stands there from the second time on)
        for _ in 0..2 {
            ui.update(g, 1, &sound);
        }
        look(ui, name);
    };
    for tab in 0..tables::MAIN_TABS.len() {
        for page in 0..5 {
            if ui.open_tab(tab, page).is_some() {
                look(ui, format!("tab {tab}, page {page}"));
            }
        }
    }
    for (good, open) in [(wusel_game::ids::good::BOARD, false), (wusel_game::ids::good::BOARD, true), (wusel_game::ids::good::WATER, true)] {
        ui.open_ware(good);
        ui.wares.target = open;
        look(ui, format!("good {good}, {open}"));
    }
    ui.wares.target = false;
    ui.ask_to_quit();
    ui.open_page(33);
    look(ui, "savegames".into());
    ui.ask_to_quit();
    for (minutes, save) in [(0, true), (88, true), (0, false), (88, false)] {
        let note = if minutes > 0 { tr!("save-last", minutes = minutes) } else { tr!("save-never") };
        ui.leaving = crate::home::saving::Question { note, save };
        look(ui, format!("leaving, {minutes}, {save}"));
    }
    ui.leaving = Default::default();
    ui.open_tab(4, 0);
    ui.open_page(super::settings_pages::OWN);
    look(ui, "our settings".into());
    for &id in houses {
        ui.show_building(id);
        let kind = g.entities.building(id).map_or(0, |b| b.btype);
        look(ui, format!("building {kind}"));
        for bar in [51, 53, 54] {
            // (the bars at the side of a workshop, a market)
            if ui.container(bar).is_some() && matches!((ui.snap.ctx.container, bar), (24, 51) | (17, 53 | 54)) {
                ui.toggle_sidebar(bar);
                look(ui, format!("building {kind}, bar {bar}"));
                ui.toggle_sidebar(bar);
            }
        }
    }
    for (i, units) in groups.iter().enumerate() {
        ui.close_context();
        for some in [&units[..units.len().min(1)], &units[..]] {
            ui.units = some.to_vec();
            ui.show_units();
            look(ui, format!("units {i}, {} of them", some.len()));
            ui.general_page = true;
            look(ui, format!("units {i}, {} of them on the page of all", some.len()));
            ui.general_page = false;
        }
        if !ui.is_open(GROUPS) && ui.selection_panel(g) == 45 {
            ui.toggle_sidebar(GROUPS);
            look(ui, format!("units {i}, groups"));
            ui.toggle_sidebar(GROUPS);
        }
        ui.units.clear();
        ui.context = Context::None;
    }
}

#[test]
fn nothing_of_ours_lies_on_something_else() {
    look_at_all(false);
}

/// The same with fewer pages (option `modern_panel`).
#[test]
fn fewer_pages_have_room_for_everything() {
    look_at_all(true);
}

fn look_at_all(modern: bool) {
    TRIED.set(modern);
    let Some(dir) = wusel_formats::install::find() else { return };
    let Ok(map) = wusel_formats::map::MapFile::open(&dir.join("Map/Campaign/roman01.map")) else { return };
    let rules = std::sync::Arc::new(wusel_game::rules::Rules::load(&dir, false).unwrap());
    // fault -> where first, how often
    let mut faults: BTreeMap<String, (String, usize)> = BTreeMap::new();
    let (mut pages, mut lines) = (0, 0);
    for tribe in [0, 1, 2, 4, DARK] {
        let mut g = Game::from_map(&map, rules.clone()).unwrap();
        g.players[0].tribe = tribe;
        if tribe == DARK {
            // (its own pages and orders, on a map made for one's own choice)
            let Some(dark) = dark_game(&dir, &rules) else { continue };
            g = dark;
        }
        g.tweaks.stock_targets = true;
        let (houses, groups) = everything(&mut g);
        g.mil.players[0].groups.resize(10, Vec::new());
        for (n, units) in groups.iter().take(9).enumerate() {
            // (more than a hundred in one of them)
            let many = units.iter().cycle().take(if n == 0 { 120 } else { units.len() });
            g.mil.players[0].groups[n + 1] = many.copied().collect();
        }
        let least = if tribe == DARK { wusel_game::dark::set::HOUSES.len() } else { 40 };
        assert!(houses.len() >= least, "{} houses", houses.len());
        let at = g.players[0].start.offset(12, -4);
        g.step(&[(1, Command::Build { player: 1, btype: wusel_game::ids::building::TOOLSMITH, at })]);
        // (in stock, and with a target)
        g.step(&[(1, Command::SetTarget { player: 1, good: wusel_game::ids::good::BOARD, amount: 25 })]);
        let sites = g.entities.iter().filter(|e| matches!(&e.kind, Kind::Building(b) if b.site.is_some()) && e.owner == 1).map(|e| e.id);
        let houses: Vec<u32> = houses.iter().copied().chain(sites).collect();
        let mut ui = Ui::new(&dir, tribe, g.rules().names()).unwrap();
        ui.wares.shown = Some(true);
        for (lang, _) in crate::tr::CATALOGS {
            crate::tr::SPOKEN.set(Some(lang));
            for every in 1..=3 {
                crate::options::EVERY.set(Some(every));
                for (screen, touch) in [((1920, 1080), false), ((960, 540), false), ((1280, 720), true)] {
                    // (what the size of the window changes is the same in all languages)
                    if every > 1 && (screen.0 != 1920 || tribe != 0) {
                        continue;
                    }
                    (ui.screen, ui.touch) = (screen, touch);
                    walk(&mut ui, &g, &houses, &groups, |ui, name| {
                        pages += 1;
                        lines += ui.extras.len();
                        for fault in ui.faults() {
                            let place = format!("{lang}, tribe {tribe}, {screen:?}, options {every}: {name}");
                            faults.entry(format!("{name}: {fault}")).or_insert((place, 0)).1 += 1;
                        }
                    });
                }
            }
        }
    }
    crate::options::EVERY.set(None);
    crate::tr::SPOKEN.set(None);
    println!("{pages} pages with {lines} lines and buttons of ours");
    for (fault, (place, n)) in &faults {
        println!("{fault}\n    {n} times, first {place}");
    }
    TRIED.set(false);
    assert!(faults.is_empty(), "{} faults", faults.len());
    assert!(lines > pages, "{lines} lines of ours on {pages} pages");
}

/// Which page a button of ours is on that leads somewhere or changes a setting. (`None`: it is about
/// what the page shows, a good, a unit, a spell.)
fn own_place(ui: &Ui, e: &Extra) -> Option<(&'static str, usize)> {
    let what = match e.local? {
        Local::SwitchLook => "other pictures",
        Local::Settings => "all settings",
        Local::Report => "report",
        Local::GiveUp => "give up",
        Local::Stay => "stay",
        Local::Leave => "leave",
        Local::SaveAndLeave => "save and leave",
        Local::Autosave => "autosave",
        Local::Fine => "HD",
        Local::Sharper => "sharpness",
        Local::Help => "help",
        Local::TryThings => "simulation",
        // (above each of the pages with statistics)
        Local::Standing => return None,
        Local::WorkArea(_) | Local::SetUp(_) | Local::ToolSooner(_) => return None,
        Local::ShamanCast(_) | Local::TradePick(_) | Local::Target { .. } | Local::Targets | Local::Ware(_) | Local::Free | Local::Take(_) | Local::Many { .. } | Local::Chains(_) => return None,
        Local::Good(_) | Local::Page(_) | Local::Fold | Local::Below(..) | Local::Reset { .. } | Local::Turn { .. } | Local::Corner { .. } | Local::CloseView => return None,
    };
    let inside = |c: &&Container| within(e.rect, [c.x, c.y, c.width, c.height].map(f32::from));
    let page = ui.open.iter().rev().filter_map(|d| ui.page(d.container)).find(inside);
    Some((what, page.map_or(usize::MAX, |c| c.index)))
}

/// Whoever looks for something finds it at one place, and only there: no button is on two pages.
#[test]
fn every_button_has_one_place() {
    one_place(false);
}

#[test]
fn every_button_has_one_place_on_fewer_pages() {
    one_place(true);
}

fn one_place(modern: bool) {
    TRIED.set(modern);
    let Some(dir) = wusel_formats::install::find() else { return };
    let Ok(map) = wusel_formats::map::MapFile::open(&dir.join("Map/Campaign/roman01.map")) else { return };
    let rules = std::sync::Arc::new(wusel_game::rules::Rules::load(&dir, false).unwrap());
    let g = Game::from_map(&map, rules).unwrap();
    let mut ui = Ui::new(&dir, 0, g.rules().names()).unwrap();
    crate::options::EVERY.set(Some(1));
    for (screen, touch) in [((1920, 1080), false), ((1280, 720), true)] {
        (ui.screen, ui.touch) = (screen, touch);
        let mut places: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
        walk(&mut ui, &g, &[], &[], |ui, name| {
            let mut here: Vec<_> = ui.extras.iter().filter_map(|e| own_place(ui, e)).collect();
            // (the row of the messages, whatever its size, begins beside the page)
            for rows in [60.0, 300.0] {
                let (left, top) = (ui.beside_pages(rows), screen.1 as f32 - rows);
                assert!((200.0..=screen.0 as f32 - 200.0).contains(&left), "{name}: {left}");
                let covered = ui.open.iter().filter_map(|d| ui.page(d.container)).filter(|c| matches!(c.slot, 0 | 2 | 6));
                let mut covered = covered.filter(|c| f32::from(c.y + c.height) > top && f32::from(c.x + c.width) > left);
                assert!(covered.next().is_none(), "{name}: the messages lie on a page");
            }
            let all = here.len();
            here.sort_unstable();
            here.dedup();
            assert_eq!(here.len(), all, "{name}: one of them is there twice: {here:?}");
            for (what, page) in here {
                let known = places.entry(what).or_default();
                if !known.contains(&page) {
                    known.push(page);
                }
            }
        });
        println!("{places:?}");
        assert!(places.values().all(|pages| pages.len() == 1), "{places:?}");
        // where they are looked for: leaving, the game, its pictures
        let on = |what: &str| places.get(what).map(|p| p[0]);
        let (settings, saving) = if modern { (36, 34) } else { (38, 38) };
        for (what, page) in [("leave", 34), ("save and leave", 34), ("give up", 34), ("all settings", settings), ("report", settings), ("autosave", saving), ("HD", 36), ("sharpness", 36), ("other pictures", 36)] {
            assert_eq!(on(what), Some(page), "{what}");
        }
    }
    crate::options::EVERY.set(None);
    TRIED.set(false);
}

/// Whatever can be clicked on the pages of the original can be clicked on fewer of them, too, in
/// one place each, by every people.
#[test]
fn fewer_pages_have_all_buttons() {
    let Some(dir) = wusel_formats::install::find() else { return };
    let Ok(map) = wusel_formats::map::MapFile::open(&dir.join("Map/Campaign/roman01.map")) else { return };
    let rules = std::sync::Arc::new(wusel_game::rules::Rules::load(&dir, false).unwrap());
    crate::options::EVERY.set(Some(1));
    for tribe in [0, 1, 2, 4] {
        let mut g = Game::from_map(&map, rules.clone()).unwrap();
        g.players[0].tribe = tribe;
        // page and button of the original -> the places where it is
        let mut seen: [BTreeMap<(usize, u16), Vec<[u16; 4]>>; 2] = Default::default();
        let mut pages = [0, 0];
        for modern in [false, true] {
            TRIED.set(modern);
            let mut ui = Ui::new(&dir, tribe, g.rules().names()).unwrap();
            let mut known: Vec<Vec<usize>> = Vec::new();
            let here = &mut seen[usize::from(modern)];
            walk(&mut ui, &g, &[], &[], |ui, name| {
                let open: Vec<usize> = ui.open.iter().map(|d| d.container).filter(|c| ui.container(*c).is_some_and(|c| c.slot == 2)).collect();
                if !known.contains(&open) {
                    known.push(open.clone());
                }
                for c in open {
                    let page = ui.page(c).unwrap();
                    for k in page.controls.iter().filter(|k| matches!(k.kind, 0..=3 | 16..=20)) {
                        if ui.ctl_ref(c, k.id).is_some_and(|s| s.hidden || s.disabled) || k.state & 0x08 != 0 {
                            continue;
                        }
                        let (x, y) = (f32::from(page.x + k.x) + f32::from(k.width) / 2.0, f32::from(page.y + k.y) + f32::from(k.height) / 2.0);
                        let covered = ui.extras.iter().any(|e| e.clickable() && e.contains(x, y));
                        let hit = ui.control_at(x, y).filter(|_| !covered);
                        // (a slider has its knob in the middle)
                        assert!(hit.is_some_and(|(p, h)| p == c && (h.id == k.id || matches!(h.kind, 7 | 8 | 16))), "tribe {tribe}, {name}: {} of page {c} is under something", k.id);
                        let place = [page.x + k.x, page.y + k.y, k.width, k.height];
                        let all = here.entry((c, k.id)).or_default();
                        if !all.contains(&place) {
                            all.push(place);
                        }
                    }
                }
            });
            pages[usize::from(modern)] = known.len();
        }
        let [before, now] = &seen;
        // (the goods are buttons of ours there, and so is what is on our page; the rest of that is among
        // all settings)
        let missing: Vec<_> = before.keys().filter(|(c, id)| !now.contains_key(&(*c, *id)) && !(*c == 26 && (776..=782).contains(id)) && *c != super::settings_pages::OWN).collect();
        assert!(missing.is_empty(), "tribe {tribe}: cannot be reached any more: {missing:?}");
        let twice: Vec<_> = now.iter().filter(|(k, places)| places.len() > 1 && before.get(k).is_none_or(|b| b.len() == 1)).collect();
        assert!(twice.is_empty(), "tribe {tribe}: at several places: {twice:?}");
        println!("tribe {tribe}: {pages:?} pages, {} and {} buttons", before.len(), now.len());
        assert!(pages[1] + 7 <= pages[0], "tribe {tribe}: {pages:?} pages");
    }
    TRIED.set(false);
    crate::options::EVERY.set(None);
}

/// With fewer pages, what was a page of its own opens the one that has it now; the option can
/// change in the match, and lessons keep what their texts name.
#[test]
fn the_panel_changes_during_a_match() {
    let Some(dir) = wusel_formats::install::find() else { return };
    let Ok(map) = wusel_formats::map::MapFile::open(&dir.join("Map/Campaign/roman01.map")) else { return };
    let rules = std::sync::Arc::new(wusel_game::rules::Rules::load(&dir, false).unwrap());
    let g = Game::from_map(&map, rules).unwrap();
    let mut ui = Ui::new(&dir, 0, g.rules().names()).unwrap();
    let sound = crate::audio::Settings::default();
    ui.open_page(26);
    for (modern, both) in [(false, false), (true, true), (true, true), (false, false)] {
        TRIED.set(modern);
        ui.bar = 5;
        ui.pages.insert(5, 26);
        ui.open_page(26);
        ui.update(&g, 1, &sound);
        assert!(ui.is_open(26) && ui.is_open(27) == both, "{modern}");
    }
    TRIED.set(true);
    ui.update(&g, 1, &sound);
    // its arrows go with the chosen trade
    for (page, other, up) in [(30, 32, 1271), (32, 30, 758)] {
        ui.open_page(page);
        ui.update(&g, 1, &sound);
        assert!(ui.awake(page) && !ui.awake(other));
        let there = |ui: &Ui, c: usize, id: u16| ui.page(c).unwrap().controls.iter().any(|k| k.id == id);
        assert!(there(&ui, page, up) && !(there(&ui, 30, 1271) && there(&ui, 32, 758)));
    }
    // a click on a specialist brings them to it
    let k = ui.page(30).unwrap().controls.iter().find(|k| k.id == 1252).unwrap().clone();
    let p = ui.page(30).unwrap();
    let (x, y) = (f32::from(p.x + k.x) + 3.0, f32::from(p.y + k.y) + 3.0);
    ui.click(x, y);
    ui.mouse_up(x, y);
    ui.update(&g, 1, &sound);
    assert!(ui.awake(30) && ui.pressed(30, 1252) && !ui.pressed(32, 760) && !ui.pressed(32, 761) && !ui.pressed(32, 765));
    // (a finger beside it means it as well)
    ui.touch = true;
    assert_eq!(ui.control_at(x - 6.0, y + 8.0).map(|(c, k)| (c, k.id)), Some((30, 1252)));
    ui.script.tutorial_game = true;
    ui.update(&g, 1, &sound);
    assert!(!ui.is_modern() && ui.lead(30) == 30);
    TRIED.set(false);
}

/// With fewer pages the player says what stands below them: boxes that come and go with a click, fold
/// up, and change places; each has its own room, and what has none is left out.
#[test]
fn boxes_below_fewer_pages() {
    use super::below::{Do, KEPT, Part};
    let Some(dir) = wusel_formats::install::find() else { return };
    let Ok(map) = wusel_formats::map::MapFile::open(&dir.join("Map/Campaign/roman01.map")) else { return };
    let rules = std::sync::Arc::new(wusel_game::rules::Rules::load(&dir, false).unwrap());
    let mut g = Game::from_map(&map, rules).unwrap();
    let (_, groups) = everything(&mut g);
    g.mil.players[0].groups.resize(10, Vec::new());
    g.mil.players[0].groups[1].clone_from(&groups[0]);
    let mut ui = Ui::new(&dir, 0, g.rules().names()).unwrap();
    let sound = crate::audio::Settings::default();
    TRIED.set(true);
    KEPT.take();
    // (nothing below the panel)
    crate::options::EVERY.set(Some(crate::glance::NOTHING));
    ui.screen = (1920, 1080);
    let frame = |ui: &mut Ui| (0..2).for_each(|_| ui.update(&g, 1, &sound));
    let order = |ui: &Ui| ui.modern.below.placed.iter().map(|p| (p.part, p.folded)).collect::<Vec<_>>();
    ui.open_tab(4, 0);
    ui.open_page(super::settings_pages::OWN);
    frame(&mut ui);
    assert!(order(&ui).is_empty() && !ui.is_open(tables::OVERVIEW) && ui.window_rect().is_none());
    let press = |ui: &mut Ui, what: Local| {
        let e = ui.extras.iter().find(|e| e.clickable() && e.local == Some(what)).unwrap_or_else(|| panic!("no such button")).rect;
        let at = (e[0] + e[2] / 2.0, e[1] + e[3] / 2.0);
        ui.click(at.0, at.1);
        ui.mouse_up(at.0, at.1);
        (0..2).for_each(|_| ui.update(&g, 1, &sound));
        at
    };
    for part in [Part::Numbers, Part::Groups, Part::Overview] {
        press(&mut ui, Local::Below(part, Do::Turn));
    }
    assert_eq!(order(&ui), [(Part::Numbers, false), (Part::Groups, false), (Part::Overview, false)]);
    assert!(ui.is_open(tables::OVERVIEW) && !ui.is_open(tables::WINDOW));
    // the game's own box is where it is clicked, below the others
    let page = ui.page(tables::OVERVIEW).unwrap();
    let k = page.controls.iter().find(|k| k.id == 621).unwrap();
    let (x, y) = (f32::from(page.x + k.x) + 5.0, f32::from(page.y + k.y) + 5.0);
    assert!(page.y > 600 && ui.control_at(x, y).is_some_and(|(c, k)| c == tables::OVERVIEW && k.id == 621));
    assert_eq!(ui.rest().map(|r| r[1] as i32), Some(i32::from(page.y + page.height)));
    // there is no room for the fourth until one is folded up
    press(&mut ui, Local::Below(Part::View, Do::Turn));
    assert!(ui.window_rect().is_none() && order(&ui).len() == 3, "{:?}", order(&ui));
    press(&mut ui, Local::Below(Part::Overview, Do::Fold));
    assert_eq!(order(&ui), [(Part::Numbers, false), (Part::Groups, false), (Part::Overview, true), (Part::View, false)]);
    let [_, y, _, high] = ui.window_rect().unwrap();
    assert!(!ui.is_open(tables::OVERVIEW) && y > 600 && y + high <= 1080);
    // a click on the grip moves it one down, and pulling moves it wherever one lets go
    press(&mut ui, Local::Below(Part::Numbers, Do::Take));
    assert_eq!(order(&ui)[..2], [(Part::Groups, false), (Part::Numbers, false)]);
    let grip = ui.extras.iter().find(|e| e.local == Some(Local::Below(Part::View, Do::Take))).unwrap().rect;
    ui.click(grip[0] + 5.0, grip[1] + 5.0);
    ui.mouse_move(grip[0] + 5.0, grip[1] - 60.0);
    ui.mouse_up(grip[0] + 5.0, grip[1] - 60.0);
    frame(&mut ui);
    assert_eq!(order(&ui)[0], (Part::View, false));
    // the line with the name opens it again
    let line = ui.extras.iter().find(|e| e.rect[1] >= 600.0 && e.local == Some(Local::Below(Part::Overview, Do::Fold))).unwrap().rect;
    ui.click(line[0] + 40.0, line[1] + 5.0);
    frame(&mut ui);
    assert!(ui.modern.below.placed.iter().all(|p| p.part != Part::Overview || !p.folded));
    // as in the original, on a high screen
    press(&mut ui, Local::Reset { original: true });
    assert_eq!(order(&ui), [(Part::Overview, false), (Part::View, false)]);
    assert_eq!([tables::OVERVIEW, tables::WINDOW].map(|c| ui.page(c).unwrap().y), [600, 768]);
    // and on a low one
    ui.screen = (1024, 640);
    frame(&mut ui);
    assert!(order(&ui).is_empty() && ui.window_rect().is_none());
    // the second view over the land: the eye of a message opens it, its cross closes it
    ui.screen = (1280, 800);
    press(&mut ui, Local::Reset { original: false });
    assert_eq!(order(&ui), [(Part::Overview, false)]);
    for part in [Part::Overview, Part::View] {
        press(&mut ui, Local::Below(part, Do::Turn));
    }
    assert!(order(&ui).is_empty() && ui.window_rect().is_none());
    let place = g.players[0].start;
    ui.look_at(place);
    frame(&mut ui);
    let land = ui.view_in_land().unwrap();
    let [x, y, w, h] = ui.window_rect().unwrap().map(|v| v as f32);
    assert!(ui.window.wish == Some(place) && within([x, y, w, h], land) && land[0] + land[2] == 1280.0);
    assert!(ui.covers(x + 5.0, y + 5.0) && !ui.covers(land[0] - 5.0, land[1] - 5.0));
    let page = ui.page(tables::WINDOW).unwrap().clone();
    let at = |k: &Control| [f32::from(page.x + k.x), f32::from(page.y + k.y), f32::from(k.width), f32::from(k.height)];
    let cross = ui.extras.iter().find(|e| e.local == Some(Local::CloseView)).unwrap().rect;
    let buttons: Vec<Rect> = page.controls.iter().map(at).chain([cross]).collect();
    assert!(buttons.len() == 5 && buttons.iter().enumerate().all(|(i, a)| within(*a, land) && !meet(*a, [x, y, w, h]) && buttons[i + 1..].iter().all(|b| !meet(*a, *b))), "{buttons:?}");
    ui.click(x + 9.0, y + 9.0);
    assert!(ui.window.jump);
    press(&mut ui, Local::CloseView);
    assert!(ui.window_rect().is_none() && !ui.is_open(tables::WINDOW));
    // the page keeps it open, and it is there only once
    press(&mut ui, Local::Corner { open: true });
    assert!(ui.view_in_land().is_some() && KEPT.with_borrow(|k| k.contains("corner")));
    ui.screen = (1280, 1080);
    press(&mut ui, Local::Below(Part::View, Do::Turn));
    assert!(ui.view_in_land().is_none() && order(&ui) == [(Part::View, false)]);
    press(&mut ui, Local::Corner { open: true });
    assert!(ui.view_in_land().is_some() && order(&ui).is_empty());
    // without the option it is what the other options say
    ui.screen = (1920, 1080);
    TRIED.set(false);
    frame(&mut ui);
    assert!(!ui.is_open(tables::OVERVIEW) && !ui.is_open(tables::WINDOW));
    KEPT.take();
    crate::options::EVERY.set(None);
}

/// Coal and sulfur of the Trojans are named in another way than the other goods.
#[test]
fn every_good_has_its_number() {
    let Some(dir) = wusel_formats::install::find() else { return };
    let rules = wusel_game::rules::Rules::load(&dir, false).unwrap();
    for tribe in [0, 1, 2, 4] {
        let ui = Ui::new(&dir, tribe, rules.names()).unwrap();
        let page = &ui.container(27).unwrap().controls;
        let goods: Vec<u8> = page.iter().filter(|k| k.kind == 6).filter_map(|k| ui.tip_good.get(&k.tooltip).copied()).collect();
        let counted = |good: u8| ui.compute_bindings().iter().any(|(page, _, b)| *page == 27 && matches!(b, Bind::Good(g) if *g == good));
        let missing: Vec<u8> = goods.iter().copied().filter(|&g| !counted(g)).collect();
        assert!(goods.len() > 20 && missing.is_empty(), "tribe {tribe}: no number of {missing:?}");
    }
}

/// The pages have some of the pictures of vehicles: they are the ones that ours takes for them.
#[test]
fn vehicles_have_the_games_pictures() {
    let Some(dir) = wusel_formats::install::find() else { return };
    let rules = wusel_game::rules::Rules::load(&dir, false).unwrap();
    for tribe in [0, 1, 2, 4] {
        let ui = Ui::new(&dir, tribe, rules.names()).unwrap();
        let of = |page: usize, kind: u8, high: u16| {
            let mut all: Vec<Control> = ui.container(page).unwrap().controls.iter().filter(|k| k.kind == kind && k.width == 120 && k.height == high).cloned().collect();
            all.sort_by_key(|k| k.y);
            all
        };
        let ours = |vtype: u8| ui.vehicle_pictures(tribe, vtype).unwrap();
        let large: Vec<u16> = of(40, 6, 82).iter().map(|k| k.image).collect();
        assert_eq!(large, [vt::WARMACHINE, vt::WARSHIP, vt::FERRY].map(|t| ours(t)[0]), "tribe {tribe}");
        let ships: Vec<[u16; 2]> = of(51, 2, 60).iter().map(|k| [k.image, k.pressed_image]).collect();
        assert_eq!(ships, super::vehicles::SHIPYARD_ROWS.map(|t| [ours(t)[1], ours(t)[2]]), "tribe {tribe}");
    }
}

/// The words beside a mark begin where those of the game's own options do.
#[test]
fn a_switch_looks_like_the_games() {
    let Some(dir) = wusel_formats::install::find() else { return };
    let rules = wusel_game::rules::Rules::load(&dir, false).unwrap();
    let ui = Ui::new(&dir, 0, rules.names()).unwrap();
    let page = ui.container(38).unwrap();
    let tick = page.controls.iter().find(|k| ui.tname(k.tooltip) == "GUI_ETT_TT").unwrap();
    let words = label_right(page, tick).unwrap();
    let ours = Extra { look: Look::Switch, ..Extra::label([f32::from(tick.x), 0.0, 176.0, 20.0], "") };
    // (the game's texts begin two further in)
    assert!((plate::room(&ours)[0] - f32::from(words.x) - 2.0).abs() <= 1.0);
}
