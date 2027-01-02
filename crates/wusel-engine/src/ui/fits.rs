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
        let ours: Vec<Extra> = self.extras.iter().filter(|e| (!e.clear || !e.text.is_empty()) && e.look != plate::Look::Box).cloned().collect();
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
                } else if !within(rect, [0.0, self.pages_end() as f32, super::edges::WIDTH, self.screen.1 as f32]) {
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

/// Player 1 plays the Dark Tribe. `full`: with a temple, and without towers.
fn dark_game(dir: &std::path::Path, rules: &std::sync::Arc<wusel_game::rules::Rules>, full: bool) -> Option<Game> {
    let map = wusel_game::randmap::open_map(&dir.join("Map/Multiplayer/Rush Me.map")).ok()?;
    let mut setup = wusel_game::script::GameSetup::from_map(&map);
    setup.tribes = vec![0; setup.slots.len()];
    setup.tribes[0] = DARK;
    setup.dark_full = full;
    let g = Game::from_map_with(&map, rules.clone(), setup).ok()?;
    (g.dark_playable(1) && g.dark_full(1) == full).then_some(g)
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
    if g.dark_full(1) {
        // gardeners, one of them in his circle, a manakopter with somebody aboard and others around it, and orders
        let gardeners: Vec<u32> = (0..3).filter_map(|_| man(g, 52, false)).collect();
        // (only who has a cell to himself can get in)
        let mut free = wusel_game::grid::Spiral::get().up_to(40).iter().map(|s| start.offset(s.dx.into(), s.dy.into()));
        let crew: Vec<u32> = [29, 29, 32, 52, 55, 55]
            .into_iter()
            .filter_map(|t| {
                let at = free.find(|&c| g.world.inside(c) && g.world.free(c))?;
                let id = g.spawn_settler(1, t, at)?;
                if t < 50 {
                    g.make_unit(id);
                }
                Some(id)
            })
            .collect();
        let kopter = g.create_kopter(1, g.entities.get(crew[0]).expect("somebody").pos, 0).expect("a manakopter");
        let order = |slot: u8, count: u8| (1, Command::DarkTempleOrder { player: 1, slot, count });
        g.players[0].mana = 5000;
        g.step(&[
            (1, Command::DarkWork { player: 1, ids: gardeners[..1].to_vec(), at: start }),
            (1, Command::DarkBoard { player: 1, kopter, ids: crew[..4].to_vec() }),
            order(0, wusel_game::dark::ENDLESS),
            order(3, 12),
        ]);
        for _ in 0..600 {
            if g.kopter_passengers(kopter).is_empty() {
                g.step(&[]);
            }
        }
        assert!(!g.kopter_passengers(kopter).is_empty());
        groups.extend([gardeners[..1].to_vec(), gardeners, vec![kopter]]);
    }
    (houses, groups)
}

/// Looks at every page once.
fn walk(ui: &mut Ui, g: &Game, houses: &[u32], groups: &[Vec<u32>], mut look: impl FnMut(&mut Ui, String)) {
    let sound = crate::audio::Settings::default();
    ui.ways = crate::home::saving::Ways { save: true, load: true, shared: true };
    let mut look = |ui: &mut Ui, name: String| {
        // (some of it stands there from the second time on)
        for _ in 0..2 {
            ui.update(g, 1, &sound);
        }
        look(ui, name);
    };
    for tab in 0..tables::MAIN_TABS.len() {
        for page in 0..5 {
            // (that tab may lead to the large window alone, but the pages are there)
            let of_statistics = [28, 75, 76].get(page).filter(|_| tables::MAIN_TABS[tab].1 == tables::STATISTICS);
            if let Some(&c) = of_statistics {
                ui.show_main_tab(tables::MAIN_TABS[tab]);
                ui.open_page(c);
            }
            if of_statistics.is_some() || tables::MAIN_TABS[tab].1 != tables::STATISTICS && ui.open_tab(tab, page).is_some() {
                look(ui, format!("tab {tab}, page {page}"));
            }
        }
    }
    for (good, open) in [(wusel_game::ids::good::BOARD, false), (wusel_game::ids::good::BOARD, true), (wusel_game::ids::good::WATER, true)] {
        ui.open_ware_page(good);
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
        ui.leaving.note = tr!("save-itself", minutes = minutes);
        look(ui, format!("leaving, saved by itself, {minutes}, {save}"));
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
    for (tribe, full) in [(0, false), (1, false), (2, false), (4, false), (DARK, false), (DARK, true)] {
        let mut g = Game::from_map(&map, rules.clone()).unwrap();
        g.players[0].tribe = tribe;
        if tribe == DARK {
            // (its own pages and orders, on a map made for one's own choice)
            let Some(dark) = dark_game(&dir, &rules, full) else { continue };
            g = dark;
        }
        g.tweaks.stock_targets = true;
        g.tweaks.level_first = true;
        let (houses, groups) = everything(&mut g);
        g.mil.players[0].groups.resize(10, Vec::new());
        for (n, units) in groups.iter().take(9).enumerate() {
            // (more than a hundred in one of them)
            let many = units.iter().cycle().take(if n == 0 { 120 } else { units.len() });
            g.mil.players[0].groups[n + 1] = many.copied().collect();
        }
        let least = match (tribe, full) {
            (DARK, true) => wusel_game::dark::set::FULL_MENU.len(),
            (DARK, false) => wusel_game::dark::set::HOUSES.len(),
            _ => 40,
        };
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

/// The page of a building site has the game's own buttons for what its house can be set to, those of
/// the finished house and no other, with room for each, and they open the same columns beside it. A
/// site with nothing but a working area has only the button for that. Without the option the page is
/// the game's.
#[test]
fn a_site_shows_what_can_be_set() {
    use super::sites::{BUTTONS, GOODS, PARTNERS, SOLDIERS, TOOLS, TRADE, VEHICLES, WEAPONS, Way};
    // (the last two of the first list need a shore: not every map has one near the start)
    const SET: [(&str, Way); 9] = [
        ("WEAPONSMITH", Way::Column(WEAPONS)),
        ("TOOLSMITH", Way::Column(TOOLS)),
        ("BARRACKS", Way::Column(SOLDIERS)),
        ("STORAGEAREA", Way::Column(GOODS)),
        ("VEHICLEHALL", Way::Column(VEHICLES)),
        ("MARKETPLACE", Way::Column(TRADE)),
        ("BIGTEMPLE", Way::Priests),
        ("SHIPYARD", Way::Column(VEHICLES)),
        ("PORT", Way::Column(TRADE)),
    ];
    const AREA: [&str; 8] = ["WOODCUTTERHUT", "FORESTERHUT", "STONECUTTERHUT", "HUNTERHUT", "FISHERHUT", "GRAINFARM", "HEALERHUT", "BARRACKS"];
    const NEITHER: [&str; 4] = ["SAWMILL", "SMALLTEMPLE", "RESIDENCESMALL", "GUARDTOWERSMALL"];
    let Some(dir) = wusel_formats::install::find() else { return };
    let Ok(map) = wusel_formats::map::MapFile::open(&dir.join("Map/Multiplayer/Arena.map")) else { return };
    let rules = std::sync::Arc::new(wusel_game::rules::Rules::load(&dir, false).unwrap());
    let sound = crate::audio::Settings::default();
    let kinds: std::collections::BTreeSet<&str> = SET.iter().map(|s| s.0).chain(AREA).chain(NEITHER).collect();
    let mut seen = BTreeMap::new();
    for tribe in [0, 1, 2, 4] {
        let mut land = Game::from_map(&map, rules.clone()).unwrap();
        land.players[0].tribe = tribe;
        land.tweaks.priests_place = true;
        land.tweaks.level_first = true;
        let start = land.players[0].start;
        let mut ui = Ui::new(&dir, tribe, rules.names()).unwrap();
        for &name in &kinds {
            let btype = rules.names().g(&format!("BUILDING_{name}")) as u16;
            let mut g = land.clone();
            let near = wusel_game::grid::Spiral::get().up_to(45).iter().map(|s| start.offset(s.dx.into(), s.dy.into()));
            let place = near.into_iter().find(|&p| g.world.inside(p) && g.check_build(1, btype, p).is_some());
            let Some(id) = place.and_then(|p| g.place_site(1, btype, p)) else {
                assert!(["SHIPYARD", "PORT"].contains(&name), "no place for {name}, tribe {tribe}");
                continue;
            };
            *seen.entry(name).or_insert(0) += 1;
            let way = SET.iter().find(|s| s.0 == name).map(|s| s.1);
            let look = |ui: &mut Ui, g: &Game| (0..2).for_each(|_| ui.update(g, 1, &sound));
            let area = ui.by_tip(14, "GUI_CT_WRKAR_TT").unwrap();
            for on in [false, true] {
                g.tweaks.site_settings = on;
                crate::options::EVERY.set(Some(2));
                ui.show_building(id);
                look(&mut ui, &g);
                assert!(ui.is_open(14), "{name}");
                if AREA.contains(&name) {
                    assert!(!ui.ctl_ref(14, area.id).unwrap().hidden, "{name}, tribe {tribe}, {on}: no button for the working area");
                    assert!(ui.press_on_panel(&["GUI_CT_WRKAR_TT"]).is_some() && ui.work_area == Some(id), "{name}, {on}");
                    ui.leave_modes();
                }
                let way = way.filter(|_| on);
                // of the game's buttons those that the finished house has, too
                let finished = ui.context_container(&g, tribe, btype, false);
                let seen_on = |ui: &Ui, page: usize| -> Vec<Control> { ui.container(page).unwrap().controls.iter().filter(|k| super::can_be_pointed_at(k.kind) && !ui.ctl_ref(page, k.id).is_some_and(|s| s.hidden)).cloned().collect() };
                let all = seen_on(&ui, 14);
                let own: Vec<Control> = all.iter().filter(|k| BUTTONS.iter().any(|b| b.1 == k.id)).cloned().collect();
                let want: Vec<u16> = BUTTONS.iter().filter(|b| b.0 == finished && matches!(way, Some(Way::Column(_)))).map(|b| b.1).collect();
                assert_eq!(own.iter().map(|k| k.id).collect::<Vec<_>>(), want, "{name}, tribe {tribe}, {on}");
                assert_eq!(want.is_empty(), !matches!(way, Some(Way::Column(_))), "{name}, tribe {tribe}, {on}");
                let place = |k: &Control| [k.x, k.y, k.width, k.height].map(f32::from);
                for k in &own {
                    for other in all.iter().filter(|o| o.id != k.id) {
                        assert!(!meet(place(k), place(other)), "{name}, tribe {tribe}: {} lies on {}", k.id, other.id);
                    }
                }
                let beside = |ui: &Ui| ui.open.iter().map(|d| d.container).find(|c| [WEAPONS, TOOLS, SOLDIERS, GOODS, VEHICLES, TRADE, PARTNERS].contains(c));
                let column = way.and_then(|w| if let Way::Column(c) = w { Some(c) } else { None });
                assert_eq!(beside(&ui), column, "{name}, tribe {tribe}, {on}");
                let Some(way) = way else { continue };
                for (lang, _) in crate::tr::CATALOGS {
                    crate::tr::SPOKEN.set(Some(lang));
                    look(&mut ui, &g);
                    assert_eq!(ui.faults(), Vec::<String>::new(), "{lang}, tribe {tribe}, {name}");
                }
                crate::tr::SPOKEN.set(None);
                let press_on = |ui: &mut Ui, g: &Game, page: usize, id: u16| {
                    let c = ui.container(page).unwrap();
                    let k = c.controls.iter().find(|k| k.id == id).unwrap();
                    let (x, y) = (f32::from(c.x + k.x + k.width / 2), f32::from(c.y + k.y + k.height / 2));
                    ui.click(x, y);
                    ui.mouse_up(x, y);
                    look(ui, g);
                };
                let book = own.iter().find(|k| k.kind == 3 && ui.tname(k.tooltip) != "GUI_CT_TRADE_TT").map(|k| k.id);
                let press = |ui: &mut Ui, g: &Game| press_on(ui, g, 14, book.unwrap());
                match way {
                    Way::Column(c) => {
                        // it shuts and opens, and what is set there is ordered
                        press(&mut ui, &g);
                        assert!(beside(&ui).is_none() && ui.is_open(14), "{name}");
                        press(&mut ui, &g);
                        assert!(beside(&ui) == Some(c) && ui.is_open(14), "{name}");
                        let more = |ui: &Ui, k: &Control| if c == GOODS { k.kind == 3 && ui.button_good.contains_key(&k.image) } else { ui.tname(k.tooltip).contains("_1MOR") };
                        let k = ui.container(c).unwrap().controls.iter().find(|k| more(&ui, k)).unwrap().clone();
                        assert!(!ui.ctl_ref(c, k.id).is_some_and(|s| s.disabled || s.hidden), "{name}");
                        ui.take_commands();
                        ui.action(c, &k);
                        assert_eq!(ui.take_commands().len(), 1, "{name}, tribe {tribe}");
                        // the house is finished: whoever had opened the column still has it
                        crate::options::EVERY.set(Some(1));
                        ui.show_building(id);
                        look(&mut ui, &g);
                        assert!(beside(&ui).is_none(), "{name}: only a click opens it");
                        press(&mut ui, &g);
                        let mut done = g.clone();
                        done.entities.building_mut(id).unwrap().site = None;
                        look(&mut ui, &done);
                        assert!(beside(&ui) == Some(c) && !ui.is_open(14), "{name}");
                        if c == TRADE {
                            // where the goods go: from the list, or with a click on the map
                            crate::options::EVERY.set(Some(2));
                            ui.show_building(id);
                            look(&mut ui, &g);
                            press_on(&mut ui, &g, 14, 1057);
                            assert_eq!(beside(&ui), Some(PARTNERS), "{name}");
                            press_on(&mut ui, &g, 14, 1061);
                            assert!(ui.trade_pick == Some(id) && ui.is_open(14), "{name}");
                            for (lang, _) in crate::tr::CATALOGS {
                                crate::tr::SPOKEN.set(Some(lang));
                                look(&mut ui, &g);
                                assert_eq!(ui.faults(), Vec::<String>::new(), "{lang}, tribe {tribe}, {name}: the destination");
                            }
                            crate::tr::SPOKEN.set(None);
                            ui.leave_modes();
                        }
                    }
                    Way::Priests => {
                        // (with the button for a working area, which this house does not have otherwise)
                        assert!(ui.ctl_ref(14, area.id).unwrap().tip.is_some(), "{name}");
                        press_on(&mut ui, &g, 14, area.id);
                        assert!(ui.work_area == Some(id) && ui.is_open(14), "{name}");
                        ui.leave_modes();
                        // the finished temple has the same one, unless its priests wait at the door
                        let page = super::hospital::PAGE;
                        let mut done = g.clone();
                        done.entities.building_mut(id).unwrap().site = None;
                        look(&mut ui, &done);
                        let area = ui.by_tip(page, "GUI_CT_WRKAR_TT").unwrap();
                        let button = ui.ctl_ref(page, area.id).unwrap();
                        assert!(ui.is_open(page) && !button.hidden && button.tip.is_some(), "{name}, tribe {tribe}");
                        press_on(&mut ui, &done, page, area.id);
                        assert!(ui.work_area == Some(id) && ui.is_open(page), "{name}, tribe {tribe}");
                        press_on(&mut ui, &done, page, area.id);
                        assert!(ui.work_area.is_none(), "{name}, tribe {tribe}: a second press ends it");
                        done.tweaks.priests_place = false;
                        look(&mut ui, &done);
                        assert!(ui.ctl_ref(page, area.id).unwrap().hidden, "{name}, tribe {tribe}");
                    }
                }
            }
        }
    }
    crate::options::EVERY.set(None);
    println!("{seen:?}");
    assert!(kinds.iter().filter(|k| !["SHIPYARD", "PORT"].contains(k)).all(|k| seen.get(k) == Some(&4)), "{seen:?}");
}

/// Where all carriers have to stay carriers, the arrows for more of a trade say so (option
/// `explain_refusals`), and only they, and only as long as it is so.
#[test]
fn who_stays_a_carrier_is_said() {
    let Some(dir) = wusel_formats::install::find() else { return };
    let Ok(map) = wusel_formats::map::MapFile::open(&dir.join("Map/Multiplayer/Arena.map")) else { return };
    let rules = std::sync::Arc::new(wusel_game::rules::Rules::load(&dir, false).unwrap());
    let sound = crate::audio::Settings::default();
    let mut g = Game::from_map(&map, rules.clone()).unwrap();
    g.step(&[]);
    let mut ui = Ui::new(&dir, g.players[0].tribe, rules.names()).unwrap();
    // the arrows of a page with an explanation: by how many they count
    let told = |ui: &mut Ui, g: &Game, page: usize| -> Vec<i32> {
        ui.view_center = Some(g.players[0].start);
        (0..2).for_each(|_| ui.update(g, 1, &sound));
        let said = |k: &Control| ui.ctl_ref(page, k.id).is_some_and(|s| s.tip.is_some());
        let mut all: Vec<i32> = ui.container(page).unwrap().controls.iter().filter(|k| said(k)).filter_map(|k| Some(Ui::step_of(ui.tname(k.tooltip))?.0)).collect();
        all.sort();
        all
    };
    for few in [false, true] {
        if few {
            g.step(&[(1, Command::SetMinCarriers { player: 1, count: u16::MAX })]);
        }
        for (page, on) in [(30, 1), (30, 0), (32, 1), (32, 0)] {
            crate::options::EVERY.set(Some(on));
            ui.open_container(page);
            ui.sel.basic = 1;
            let want: &[i32] = if few && on == 1 { &[1, 5] } else { &[] };
            assert_eq!(told(&mut ui, &g, page), want, "page {page}, option {on}, all kept: {few}");
        }
        // (the arrows for the carriers that are kept count something else)
        crate::options::EVERY.set(Some(1));
        ui.sel.basic = 0;
        assert!(told(&mut ui, &g, 32).is_empty());
    }
}

/// A site with something to level has a button for only that, which stays pressed until the house shall
/// be built after all; a site that is level has none.
#[test]
fn a_site_can_be_levelled_first() {
    let Some(dir) = wusel_formats::install::find() else { return };
    let Ok(map) = wusel_formats::map::MapFile::open(&dir.join("Map/Multiplayer/Arena.map")) else { return };
    let rules = std::sync::Arc::new(wusel_game::rules::Rules::load(&dir, false).unwrap());
    let sound = crate::audio::Settings::default();
    let btype = rules.names().g("BUILDING_MARKETPLACE") as u16;
    for tribe in [0, 1, 2, 4] {
        let mut g = Game::from_map(&map, rules.clone()).unwrap();
        g.players[0].tribe = tribe;
        let start = g.players[0].start;
        let near = wusel_game::grid::Spiral::get().up_to(45).iter().map(|s| start.offset(s.dx.into(), s.dy.into()));
        let place = near.into_iter().find(|&p| g.world.inside(p) && g.check_build(1, btype, p).is_some());
        let id = g.place_site(1, btype, place.expect("room for a market place")).unwrap();
        let mut ui = Ui::new(&dir, tribe, rules.names()).unwrap();
        // the button: pressed or not, and what it orders
        let button = |ui: &mut Ui, g: &Game| -> Option<(bool, Extra)> {
            (0..2).for_each(|_| ui.update(g, 1, &sound));
            let of = |c: &Command| matches!(c, Command::LevelOnly { .. });
            ui.extras.iter().find(|e| e.act.iter().any(of)).map(|e| (e.on, e.clone()))
        };
        ui.show_building(id);
        g.entities.building_mut(id).unwrap().site.as_mut().unwrap().level_left = 40;
        assert!(button(&mut ui, &g).is_none(), "tribe {tribe}: in a match without the rule");
        g.tweaks.level_first = true;
        for on in [false, true] {
            let site = g.entities.building_mut(id).unwrap().site.as_mut().unwrap();
            site.only_level = on;
            // (level by now)
            site.level_left = if on { 0 } else { 40 };
            for (lang, _) in crate::tr::CATALOGS {
                crate::tr::SPOKEN.set(Some(lang));
                let (pressed, e) = button(&mut ui, &g).expect("a button");
                assert_eq!(pressed, on, "{lang}, tribe {tribe}");
                assert_eq!(e.act, [Command::LevelOnly { id, on: !on }]);
                assert_eq!(ui.faults(), Vec::<String>::new(), "{lang}, tribe {tribe}, {on}");
            }
            crate::tr::SPOKEN.set(None);
        }
        g.entities.building_mut(id).unwrap().site.as_mut().unwrap().only_level = false;
        assert!(button(&mut ui, &g).is_none(), "tribe {tribe}: nothing left to level");
    }
}

/// What a site waits for and its land does not have is red, as in the original, and what has come
/// is not named any more; the costs on the pages for building are red with the option only, and so
/// is the mark beside the numbers. All of it has room.
#[test]
fn goods_that_are_short_are_red() {
    use super::short::{MATERIAL, waits_for};
    let Some(dir) = wusel_formats::install::find() else { return };
    let Ok(map) = wusel_formats::map::MapFile::open(&dir.join("Map/Multiplayer/Arena.map")) else { return };
    let rules = std::sync::Arc::new(wusel_game::rules::Rules::load(&dir, false).unwrap());
    let sound = crate::audio::Settings::default();
    for tribe in [0, 1, 2, 4] {
        let mut g = Game::from_map(&map, rules.clone()).unwrap();
        g.players[0].tribe = tribe;
        let start = g.players[0].start;
        // (it costs something of everything)
        let btype = rules.names().g("BUILDING_BIGTEMPLE") as u16;
        let near = wusel_game::grid::Spiral::get().up_to(45).iter().map(|s| start.offset(s.dx.into(), s.dy.into()));
        let place = near.into_iter().find(|&p| g.world.inside(p) && g.check_build(1, btype, p).is_some());
        let id = g.place_site(1, btype, place.expect("room for a temple")).unwrap();
        let cost = g.entities.building(id).unwrap().site.as_ref().unwrap().cost;
        assert!(cost.iter().all(|&c| c > 0), "{cost:?}");
        let have = |g: &mut Game, n: [u8; 3]| {
            let of = |e: &wusel_game::entity::Entity| matches!(&e.kind, Kind::Pile(p) if MATERIAL.contains(&p.good));
            let all: Vec<u32> = g.entities.iter().filter(|e| e.owner == 1 && of(e)).map(|e| e.id).collect();
            for pile in all {
                g.entities.pile_mut(pile).unwrap().amount = 0;
            }
            for (good, n) in MATERIAL.into_iter().zip(n) {
                g.drop_goods(start, good, n);
            }
        };
        let mut ui = Ui::new(&dir, tribe, rules.names()).unwrap();
        // text and letters of the labels; `None`: hidden
        let read = |ui: &Ui, page: usize, ids: [u16; 3]| ids.map(|id| ui.ctl_ref(page, id).filter(|s| !s.hidden).map(|s| (s.text.clone().unwrap_or_default(), s.font)));
        for on in [0, 1] {
            crate::options::EVERY.set(Some(on));
            let mark = if on == 0 { "" } else { "!" };
            let plain = |n: u8| Some((n.to_string(), None));
            let red = |n: u8, font: u8| Some((format!("{n}{mark}"), Some(font)));

            // the site: enough boards, one stone too few, no gold
            let mut land = g.clone();
            have(&mut land, [cost[0], cost[1] - 1, 0]);
            ui.show_building(id);
            (0..2).for_each(|_| ui.update(&land, 1, &sound));
            assert!(ui.is_open(14), "tribe {tribe}");
            let row = [416, 415, 414];
            assert_eq!(read(&ui, 14, row), [plain(cost[0]), red(cost[1], 18), red(cost[2], 18)], "tribe {tribe}, {on}");
            // the gold lies there already, a stone is on its way: nothing is short
            let piles = land.entities.building(id).unwrap().site.as_ref().unwrap().piles;
            land.entities.pile_mut(piles[2]).unwrap().amount = cost[2];
            land.entities.pile_mut(piles[1]).unwrap().coming = 1;
            let site = land.entities.building(id).unwrap().site.clone().unwrap();
            // (where the number above it says that one is coming, it is not named here once more)
            let left = cost[1] - on as u8;
            assert_eq!(waits_for(&land, id, &site), [(cost[0].into(), false), (left.into(), false), (0, false)], "tribe {tribe}");
            ui.update(&land, 1, &sound);
            assert_eq!(read(&ui, 14, row), [plain(cost[0]), plain(left), None], "tribe {tribe}, {on}");
            assert_eq!(read(&ui, 14, [425, 426, 427])[2], plain(cost[2]), "tribe {tribe}, {on}: what has come");
            // all of it is on its way: with the numbers above there is nothing left to say, and the line goes, too
            let line = ui.container(14).unwrap().controls.iter().find(|k| k.kind == 6 && k.width == 178 && k.height == 16 && k.y > 200).unwrap().id;
            assert!(!ui.ctl_ref(14, line).unwrap().hidden);
            for (pile, cost) in piles.into_iter().zip(cost).take(2) {
                land.entities.pile_mut(pile).unwrap().coming = cost;
            }
            ui.update(&land, 1, &sound);
            let all = if on == 1 { [None, None, None] } else { [plain(cost[0]), plain(cost[1]), None] };
            assert_eq!((read(&ui, 14, row), ui.ctl_ref(14, line).unwrap().hidden), (all, on == 1), "tribe {tribe}, {on}: all of it comes");

            // the costs of the house below the pointer, on each page
            let mut land = g.clone();
            for &(page, list, labels) in super::tables::BUILD_COUNTERS {
                ui.close_context();
                ui.open_container(page);
                let houses: Vec<(u16, u16)> = ui.container(page).unwrap().controls.iter().filter_map(|k| Some((k.id, *ui.build_buttons.get(&k.id)?))).collect();
                assert!(!houses.is_empty() && !list.is_empty());
                for (button, house) in houses {
                    let house = match house { 31 => 58, 32 => 52, b => b };
                    let Some(i) = g.building_info(tribe, house) else { continue };
                    let cost = [i.boards, i.stone, i.gold].map(|c| c.max(0) as u8);
                    for less in [0, 1] {
                        have(&mut land, cost.map(|c| c.saturating_sub(less)));
                        ui.hover = Some((page, button));
                        ui.update(&land, 1, &sound);
                        let want = cost.map(|c| if on == 1 && less == 1 && c > 0 { red(c, 13) } else { plain(c) });
                        assert_eq!(read(&ui, page, labels), want, "tribe {tribe}, {on}, page {page}, house {house}, {less} too few");
                        // (centred: as much over the one edge as over the other, up to the pictures)
                        for (id, label) in labels.into_iter().zip(&want) {
                            let (text, font) = label.clone().unwrap();
                            let wide = ui.text.line_width(&text, font.unwrap_or(9));
                            assert!(wide <= 24.0, "page {page}, {id}: \"{text}\" is {wide} wide");
                        }
                    }
                }
                // nothing chosen: nothing is short
                ui.hover = None;
                ui.update(&g, 1, &sound);
                assert_eq!(read(&ui, page, labels), [plain(0), plain(0), plain(0)]);
            }
        }
    }
    crate::options::EVERY.set(None);
}

/// Which page a button of ours is on that leads somewhere or changes a setting. (`None`: it is about
/// what the page shows, a good, a unit, a spell.)
fn own_place(ui: &Ui, e: &Extra) -> Option<(&'static str, usize)> {
    let what = match e.local? {
        Local::Settings => "all settings",
        Local::Report => "report",
        Local::GiveUp => "give up",
        Local::Customise => "customise",
        Local::CloseView => "close the second view",
        Local::Stay => "stay",
        Local::Leave => "leave",
        Local::SaveAndLeave => "save and leave",
        Local::Menu => "back to the menu",
        Local::SaveNow => "save",
        Local::Saves { .. } => "savegames",
        Local::Options => "settings in the panel",
        Local::HelpLine => "help in words",
        Local::Chains => "production chains",
        Local::AskToLeave => "ask to leave",
        Local::SwitchLook => "other graphics",
        Local::Fine => "HD",
        Local::Sharper => "sharpness",
        Local::Help => "help",
        Local::TryThings => "simulation",
        // (above each of the pages with statistics)
        Local::Standing => return None,
        Local::ToolSooner(_) => return None,
        Local::ShamanCast(_) | Local::TradePick(_) | Local::Area(_) | Local::Target { .. } | Local::Targets | Local::Ware(_) | Local::Free | Local::Take(_) | Local::Find(_) => return None,
        Local::Good(_) | Local::Page(_) | Local::Fold | Local::Below(_) | Local::Turn { .. } | Local::Corner { .. } | Local::Unfold(_) | Local::EditSlots | Local::Squad(_) => return None,
    };
    let inside = |c: &&Container| within(e.rect, [c.x, c.y, c.width, c.height].map(f32::from));
    let page = ui.open.iter().rev().filter_map(|d| ui.page(d.container)).find(inside);
    // (pages that are open together are one)
    Some((what, page.map_or(usize::MAX, |c| ui.lead(c.index))))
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
        let settings = if modern { 36 } else { 38 };
        for (what, page) in [("leave", 34), ("save and leave", 34), ("give up", 34), ("ask to leave", 91), ("savegames", 91), ("all settings", settings), ("report", settings), ("HD", 36), ("sharpness", 36)] {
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
            if modern {
                // whatever can be shared out has its button among the goods
                ui.open_page(27);
                ui.update(&g, 1, &crate::audio::Settings::default());
                let shared = ui.container(26).unwrap().controls.iter().filter(|k| k.kind == 2 && k.width == 32);
                for good in shared.map(|k| ui.button_good[&k.image]) {
                    assert!(ui.extras.iter().any(|e| e.local == Some(Local::Good(good))), "tribe {tribe}: no button for good {good}");
                }
            }
        }
        let [before, now] = &seen;
        // (the goods are buttons of ours there, and so is what is on our page; the rest of that is among
        // all settings)
        let missing: Vec<_> = before.keys().filter(|(c, id)| !now.contains_key(&(*c, *id)) && !(*c == 26 && matches!(id, 776..=782 | 2880)) && *c != super::settings_pages::OWN).collect();
        assert!(missing.is_empty(), "tribe {tribe}: cannot be reached any more: {missing:?}");
        let twice: Vec<_> = now.iter().filter(|(k, places)| places.len() > 1 && before.get(k).is_none_or(|b| b.len() == 1)).collect();
        assert!(twice.is_empty(), "tribe {tribe}: at several places: {twice:?}");
        println!("tribe {tribe}: {pages:?} pages, {} and {} buttons", before.len(), now.len());
        assert!(pages[1] + 7 <= pages[0], "tribe {tribe}: {pages:?} pages");
    }
    TRIED.set(false);
    crate::options::EVERY.set(None);
}

/// The tab with the statistics opens its page in the panel, in our own interface, too; the large window is there for
/// whoever asks for it.
#[test]
fn the_tab_with_the_statistics() {
    let Some(dir) = wusel_formats::install::find() else { return };
    let Ok(map) = wusel_formats::map::MapFile::open(&dir.join("Map/Campaign/roman01.map")) else { return };
    let rules = std::sync::Arc::new(wusel_game::rules::Rules::load(&dir, false).unwrap());
    let g = Game::from_map(&map, rules).unwrap();
    for every in [1, 0] {
        crate::options::EVERY.set(Some(every));
        let mut ui = Ui::new(&dir, 0, g.rules().names()).unwrap();
        ui.update(&g, 1, &crate::audio::Settings::default());
        let tab = ui.by_tip(0, "GUI_MAIN_STAT_TT").unwrap();
        ui.action(0, &tab);
        assert!(!ui.take_standing() && ui.is_open(28), "{every}");
        ui.update(&g, 1, &crate::audio::Settings::default());
        // (and above it is the button for the large one)
        assert_eq!(ui.extras.iter().any(|e| e.local == Some(Local::Standing)), every == 1);
        // (the same for more about a good)
        ui.open_ware(wusel_game::ids::good::BOARD);
        assert!(!ui.take_standing() && ui.take_asked_good().is_none() && ui.is_open(76), "{every}");
    }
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
    // (whoever goes back finds the page that was the first of the two)
    for (modern, there) in [(false, [true, false]), (true, [true; 2]), (true, [true; 2]), (false, [false, true])] {
        TRIED.set(modern);
        ui.bar = 5;
        ui.pages.insert(5, 26);
        ui.open_page(26);
        ui.update(&g, 1, &sound);
        assert_eq!([26, 27].map(|c| ui.is_open(c)), there, "{modern}");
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

/// In a lesson, too, whose pages are the original's, the three groups stand below the panel. Without this
/// panel there is what the original has. Nothing there changes them.
#[test]
fn boxes_below_in_a_lesson() {
    use super::below::{KEPT, Part};
    let Some(dir) = wusel_formats::install::find() else { return };
    let Ok(map) = wusel_formats::map::MapFile::open(&dir.join("Map/Campaign/roman01.map")) else { return };
    let rules = std::sync::Arc::new(wusel_game::rules::Rules::load(&dir, false).unwrap());
    let mut g = Game::from_map(&map, rules).unwrap();
    let (_, groups) = everything(&mut g);
    g.mil.players[0].groups.resize(10, Vec::new());
    g.mil.players[0].groups[1].clone_from(&groups[0]);
    let sound = crate::audio::Settings::default();
    crate::options::EVERY.set(Some(crate::glance::PANEL));
    for lesson in [false, true] {
        let mut ui = Ui::new(&dir, 0, g.rules().names()).unwrap();
        (ui.screen, ui.script.tutorial_game) = ((1280, 1024), lesson);
        // (a lesson allows only a few buttons, and those are not among them)
        ui.script.allowed = lesson.then(Vec::new);
        ui.open_tab(1, 0);
        for modern in [true, false, true] {
            TRIED.set(modern);
            KEPT.take();
            (0..2).for_each(|_| ui.update(&g, 1, &sound));
            let order: Vec<Part> = ui.modern.below.placed.iter().map(|p| p.part).collect();
            let about = format!("lesson {lesson}, modern {modern}");
            assert_eq!(ui.is_modern(), modern && !lesson, "{about}");
            assert!(ui.is_open(tables::OVERVIEW), "{about}");
            assert_eq!(order, if modern { &[Part::Overview, Part::Groups, Part::View][..] } else { &[] }, "{about}");
            assert!(!ui.extras.iter().any(|e| e.local == Some(Local::Customise)), "{about}");
        }
    }
    crate::options::EVERY.set(None);
    TRIED.set(false);
}

/// The very first frame of a match has the numbers of the overview already, and that of the tools' column
/// the mark around the one that is chosen: both came one frame later.
#[test]
fn the_first_frame_is_complete() {
    let Some(dir) = wusel_formats::install::find() else { return };
    let Ok(map) = wusel_formats::map::MapFile::open(&dir.join("Map/Campaign/roman01.map")) else { return };
    let rules = std::sync::Arc::new(wusel_game::rules::Rules::load(&dir, false).unwrap());
    let g = Game::from_map(&map, rules).unwrap();
    crate::options::EVERY.set(Some(crate::glance::PANEL));
    for modern in [false, true] {
        TRIED.set(modern);
        super::below::KEPT.take();
        let mut ui = Ui::new(&dir, 0, g.rules().names()).unwrap();
        ui.screen = (1280, 1024);
        // (as `Scene` does it)
        ui.fit_window();
        ui.update(&g, 1, &crate::audio::Settings::default());
        assert!(ui.is_open(tables::OVERVIEW), "modern {modern}");
        for id in [622, 623, 625, 624, 630, 631, 632, 633, 637, 638, 639] {
            let text = ui.ctl_ref(tables::OVERVIEW, id).and_then(|k| k.text.clone()).unwrap_or_default();
            assert!(text.starts_with(|c: char| c.is_ascii_digit()), "modern {modern}, number {id}: {text:?}");
        }
        // (opened afterwards, as in a match: the first frame of our own pages closes a column that is open)
        ui.open_container(47);
        ui.update(&g, 1, &crate::audio::Settings::default());
        assert!(ui.is_open(47), "modern {modern}");
        let tools = ui.container(47).unwrap().controls.iter().filter(|k| k.kind == 2);
        assert_eq!(tools.filter(|k| ui.pressed(47, k.id)).count(), 1, "modern {modern}");
    }
    crate::options::EVERY.set(None);
    TRIED.set(false);
}

/// With fewer pages three groups stand below them. A button on the page of the interface leaves only
/// their names: a click there takes one away or brings it back, and pulling changes the order.
#[test]
fn boxes_below_fewer_pages() {
    use super::below::{KEPT, Part};
    let Some(dir) = wusel_formats::install::find() else { return };
    let Ok(map) = wusel_formats::map::MapFile::open(&dir.join("Map/Campaign/roman01.map")) else { return };
    let rules = std::sync::Arc::new(wusel_game::rules::Rules::load(&dir, false).unwrap());
    let mut g = Game::from_map(&map, rules).unwrap();
    let (_, groups) = everything(&mut g);
    g.mil.players[0].groups.resize(10, Vec::new());
    let mut ui = Ui::new(&dir, 0, g.rules().names()).unwrap();
    let sound = crate::audio::Settings::default();
    TRIED.set(true);
    KEPT.take();
    // (as in the original: the overview and the second view)
    crate::options::EVERY.set(Some(crate::glance::PANEL));
    let order = |ui: &Ui| ui.modern.below.placed.iter().map(|p| p.part).collect::<Vec<_>>();
    let button = |ui: &Ui, what: Local| ui.extras.iter().find(|e| e.clickable() && e.local == Some(what)).map(|e| e.rect);
    let frame = |ui: &mut Ui, g: &Game| (0..2).for_each(|_| ui.update(g, 1, &sound));
    let press = |ui: &mut Ui, g: &Game, what: Local| {
        let e = button(ui, what).unwrap_or_else(|| panic!("no such button"));
        let at = (e[0] + e[2] / 2.0, e[1] + e[3] / 2.0);
        ui.click(at.0, at.1);
        ui.mouse_up(at.0, at.1);
        frame(ui, g);
    };
    let turn = |ui: &mut Ui, g: &Game, part: Part| {
        for what in [Local::Customise, Local::Below(part), Local::Customise] {
            press(ui, g, what);
        }
    };
    ui.open_tab(4, 0);
    ui.open_page(super::settings_pages::OWN);
    // 1024 pixels are enough for both of the game's own boxes, exactly where they are in the original
    ui.screen = (1280, 1024);
    frame(&mut ui, &g);
    assert_eq!(order(&ui), [Part::Overview, Part::View]);
    assert_eq!([tables::OVERVIEW, tables::WINDOW].map(|c| ui.page(c).unwrap().y), [600, 768]);
    // no squads, no room for them; then all of them in one line, and the second view has the rest
    for n in 1..=4 {
        g.mil.players[0].groups[n].clone_from(&groups[0]);
    }
    frame(&mut ui, &g);
    assert_eq!(order(&ui), [Part::Overview, Part::Groups, Part::View]);
    let squads = ui.modern.below.placed[1];
    assert!(squads.high == 46 && squads.y == 768, "{squads:?}");
    let [_, y, _, high] = ui.window_rect().unwrap();
    assert!(y > 768 + 46 && high > 100 && y + high < 1024);
    // the game's own box is where it is clicked
    let page = ui.page(tables::OVERVIEW).unwrap().clone();
    let k = page.controls.iter().find(|k| k.id == 621).unwrap();
    let (x, y) = (f32::from(page.x + k.x) + 5.0, f32::from(page.y + k.y) + 5.0);
    assert!(ui.control_at(x, y).is_some_and(|(c, k)| c == tables::OVERVIEW && k.id == 621));
    // only the names, in one line
    let high = ui.modern.below.placed[0].y;
    press(&mut ui, &g, Local::Customise);
    let names = [Part::Overview, Part::Groups, Part::View].map(|p| button(&ui, Local::Below(p)).unwrap());
    assert!(order(&ui).is_empty() && !ui.is_open(tables::OVERVIEW) && ui.window_rect().is_none());
    assert!(names.iter().all(|r| r[1] == names[0][1]) && ui.below_end() == high + 46, "{names:?}");
    // a click takes one away: it is struck through, and there again after another one
    press(&mut ui, &g, Local::Below(Part::Overview));
    let name = |ui: &Ui, part: Part| ui.extras.iter().find(|e| e.local == Some(Local::Below(part))).unwrap().clone();
    assert!(!name(&ui, Part::Overview).on && name(&ui, Part::View).on);
    press(&mut ui, &g, Local::Customise);
    assert_eq!(order(&ui), [Part::Groups, Part::View]);
    turn(&mut ui, &g, Part::Overview);
    assert_eq!(order(&ui), [Part::Overview, Part::Groups, Part::View]);
    // pulled to the front, and nothing is switched by that
    press(&mut ui, &g, Local::Customise);
    let [x, y, w, h] = button(&ui, Local::Below(Part::Groups)).unwrap();
    let first = button(&ui, Local::Below(Part::Overview)).unwrap();
    ui.click(x + w / 2.0, y + h / 2.0);
    ui.mouse_move(first[0] + 2.0, y + h / 2.0);
    ui.mouse_up(first[0] + 2.0, y + h / 2.0);
    frame(&mut ui, &g);
    press(&mut ui, &g, Local::Customise);
    assert_eq!(order(&ui), [Part::Groups, Part::Overview, Part::View]);
    assert_eq!(ui.modern.below.placed[0].high, 46);
    // 768 pixels have exactly the overview
    KEPT.take();
    ui.screen = (1366, 768);
    frame(&mut ui, &g);
    assert!(order(&ui) == [Part::Overview] && ui.modern.below.end == 768);
    // without any of them the page still has the button
    ui.screen = (1280, 1024);
    frame(&mut ui, &g);
    for part in [Part::Overview, Part::Groups, Part::View] {
        turn(&mut ui, &g, part);
    }
    assert!(order(&ui).is_empty() && button(&ui, Local::Customise).is_some() && ui.window_rect().is_none());
    // the second view over the land: the eye of a message opens it, its cross closes it
    let place = g.players[0].start;
    ui.look_at(place);
    frame(&mut ui, &g);
    let land = ui.view_in_land().unwrap();
    let [x, y, w, h] = ui.window_rect().unwrap().map(|v| v as f32);
    assert!(ui.window.wish == Some(place) && within([x, y, w, h], land) && land[0] + land[2] == 1280.0);
    assert!(ui.covers(x + 5.0, y + 5.0) && !ui.covers(land[0] - 5.0, land[1] - 5.0));
    let page = ui.page(tables::WINDOW).unwrap().clone();
    let at = |k: &Control| [f32::from(page.x + k.x), f32::from(page.y + k.y), f32::from(k.width), f32::from(k.height)];
    let cross = button(&ui, Local::CloseView).unwrap();
    let buttons: Vec<Rect> = page.controls.iter().map(at).chain([cross]).collect();
    assert!(buttons.len() == 5 && buttons.iter().enumerate().all(|(i, a)| within(*a, land) && !meet(*a, [x, y, w, h]) && buttons[i + 1..].iter().all(|b| !meet(*a, *b))), "{buttons:?}");
    ui.click(x + 9.0, y + 9.0);
    assert!(ui.window.jump);
    press(&mut ui, &g, Local::CloseView);
    assert!(ui.window_rect().is_none() && !ui.is_open(tables::WINDOW));
    // the page keeps it open, and it is there only once
    press(&mut ui, &g, Local::Corner { open: true });
    assert!(ui.view_in_land().is_some() && KEPT.with_borrow(|k| k.contains("corner")));
    turn(&mut ui, &g, Part::View);
    assert!(ui.view_in_land().is_none() && order(&ui) == [Part::View]);
    press(&mut ui, &g, Local::Corner { open: true });
    assert!(ui.view_in_land().is_some() && order(&ui).is_empty());
    press(&mut ui, &g, Local::Corner { open: false });
    // where the window ends with the panel there is nothing to change
    ui.screen = (1024, 640);
    frame(&mut ui, &g);
    assert!(!ui.modern.below.changes && button(&ui, Local::Customise).is_none() && order(&ui).is_empty());
    // without the option it is what the other options say
    ui.screen = (1920, 1080);
    TRIED.set(false);
    frame(&mut ui, &g);
    assert!(ui.is_open(tables::OVERVIEW) && button(&ui, Local::Customise).is_none());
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

/// While somebody pulls at a slider for the goods the others go with it, and nothing is ordered before it is let go. Every workshop
/// says how much was worked there, also one that stands still (with the installed game only).
#[test]
fn sliders_go_together_and_workshops_say_how_much_they_work() {
    let Some(dir) = wusel_formats::install::find() else { return };
    let Ok(map) = wusel_formats::map::MapFile::open(&dir.join("Map/Multiplayer/Arena.map")) else { return };
    let rules = std::sync::Arc::new(wusel_game::rules::Rules::load(&dir, false).unwrap());
    let sound = crate::audio::Settings::default();
    let mut g = Game::from_map(&map, rules.clone()).unwrap();
    g.step(&[]);
    crate::options::EVERY.set(Some(1));
    let mut ui = Ui::new(&dir, g.players[0].tribe, rules.names()).unwrap();
    ui.open_container(26);
    ui.update(&g, 1, &sound);
    let rows = ui.snap.dist_rows.clone();
    assert!(rows.len() > 1, "{rows:?}");
    let (track, now) = (rows[0].0, i32::from(rows[0].2));
    let pulled = if now > 50 { 10 } else { 90 };
    ui.held = Some(super::Held::Slider(26, track));
    ui.ctl(26, track).unwrap().value = Some(pulled);
    ui.update(&g, 1, &sound);
    let shown: Vec<i32> = rows.iter().map(|r| ui.value(26, r.0)).collect();
    assert_eq!((shown[0], shown.iter().sum::<i32>()), (pulled, 100), "{shown:?}");
    assert!(ui.take_commands().is_empty() && ui.snap.dist_rows == rows);
    ui.held = None;
    ui.update(&g, 1, &sound);
    assert_eq!(ui.value(26, track), now, "nobody has let it go there");
    // a sawmill without anything to saw, later stopped, too
    let start = g.players[0].start;
    let at = wusel_game::grid::Spiral::get().up_to(40).iter().map(|e| start.offset(e.dx.into(), e.dy.into())).find(|&c| g.check_build(1, 3, c).is_some()).unwrap();
    let mill = g.place_finished_building(1, 3, at).unwrap();
    ui.show_building(mill);
    for _ in 0..3 * 840 {
        g.step(&[]);
        ui.update(&g, 1, &sound);
    }
    let says = |ui: &Ui| ui.extras.iter().any(|e| e.text.contains('%'));
    assert!(says(&ui), "how much it works");
    crate::options::EVERY.set(None);
}
