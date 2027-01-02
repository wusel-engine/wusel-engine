//! Selection panels besides the soldiers' (45): specialists (44), vehicles
//! (40), ferry cargo (42), cart / trade-ship load (41), the Dark Tribe's
//! manakopter (40) and the shamans' casts (side bar 56). The containers'
//! controls are found by tooltip and geometry; values the original draws
//! in code but the DAT has no control for (ammunition, states) are
//! owner-drawn lines (`Extra`).

use super::finder::is_of;
use super::plate::Look;
use super::sidebars::GROUPS;
use super::{Extra, Local, Ui, UiEvent, labels_below};
use wusel_formats::guidat::{Container, Control, GuiDat};
use wusel_game::entity::{Id, Kind};
use wusel_game::game::{Command, Game};
use wusel_game::vehicle::{is_armed, is_wheeler, vt};

/// Specialist settler types per picture tooltip of panels 42/44.
fn spec_of(name: &str) -> Option<&'static [u16]> {
    Some(match name {
        "GUI_JOB_GARD_TT" => &[50, 52],
        "GUI_JOB_GEOL_TT" => &[49],
        "GUI_JOB_SABO_TT" => &[46],
        "GUI_JOB_PION_TT" => &[47],
        "GUI_JOB_THIEF_TT" => &[48],
        _ => return None,
    })
}

/// The lines about what specialists do: so high, so wide, and so many have room.
const LINE: f32 = 15.0;
const WIDE: f32 = 176.0;
const LINES: usize = 9;
/// So many above the two buttons of dark gardeners, and where those begin.
const ABOVE: usize = 6;
const BUTTONS: f32 = 294.0;

/// Those with the same words are one line, sorted by trade, then by words: the lines keep their
/// places whatever order the people were chosen in.
fn alike(all: Vec<(u16, String, Id)>) -> Vec<(String, Vec<Id>)> {
    let mut lines: std::collections::BTreeMap<(u16, String), Vec<Id>> = Default::default();
    for (stype, text, id) in all {
        lines.entry((stype, text)).or_default().push(id);
    }
    lines.into_iter().map(|((_, text), ids)| (text, ids)).collect()
}

/// Passenger category of a settler type in the ferry panel (42).
fn cargo_of(stype: u16) -> &'static str {
    match stype {
        50 | 52 => "GUI_JOB_GARD_TT",
        49 => "GUI_JOB_GEOL_TT",
        46 => "GUI_JOB_SABO_TT",
        47 => "GUI_JOB_PION_TT",
        48 => "GUI_JOB_THIEF_TT",
        29..=31 => "GUI_JOB_SWORD_TT",
        32..=34 => "GUI_JOB_BOW_TT",
        35..=43 | 61..=63 => "GUI_JOB_HEALR_TT",
        44 => "GUI_JOB_SQLEAD_TT",
        45 => "GUI_JOB_PRIEST_TT",
        _ => "",
    }
}

/// Shaman casts offered in the magic side bar: (Dark spell, caption).
const SHAMAN_CASTS: [(u8, &str); 3] = [(0, "ui-cast-enslave"), (2, "ui-cast-rot"), (7, "ui-cast-teleport")];

/// The three pictures of the general page of vehicles, from the top.
const GENERAL: [u8; 3] = [vt::WARMACHINE, vt::WARSHIP, vt::FERRY];

/// The interface's own big picture of a cart, for each people.
const CARTS: [(u8, u16); 4] = [(0, 616), (1, 972), (2, 985), (4, 1008)];

/// The button "Foundation cart", crossed out, and pressed.
const NO_FOUNDATION: (u16, u16) = (274, 275);

/// Beside a picture of the general page, from the page's left edge and the picture's top:
/// health; ammunition, the number of shots, whether they fetch ammunition.
const HEALTH: [f32; 4] = [172.0, 4.0, 6.0, 41.0];
const AMMUNITION: [[f32; 4]; 3] = [[9.0, 4.0, 32.0, 32.0], [7.0, 36.0, 36.0, 18.0], [15.0, 56.0, 20.0, 20.0]];
/// Health left of the picture on the page of a single vehicle, from the page's corner.
const HEALTH_OF_ONE: [f32; 4] = [17.0, 50.0, 6.0, 41.0];

/// Where controls of the pages 40 to 45 are that stand crooked, on the frame or beside the page in the
/// game's files: page, control, left, top, width, height. The buttons at the foot are on one line, as
/// high as each other and with the same gap between them.
const PLACES: [(usize, u16, [u16; 4]); 36] = [
    // soldiers: at the foot, and strength and mana with the signs before them
    (45, 1439, [15, 346, 30, 30]),
    (45, 1438, [48, 346, 30, 30]),
    (45, 1437, [81, 346, 30, 30]),
    (45, 1444, [114, 346, 41, 29]),
    (45, 1440, [158, 346, 30, 30]),
    (45, 1447, [121, 264, 20, 20]),
    (45, 1446, [121, 285, 20, 20]),
    (45, 1449, [121, 306, 20, 20]),
    (45, 1445, [143, 264, 45, 20]),
    (45, 1422, [143, 285, 45, 20]),
    (45, 1448, [143, 306, 45, 20]),
    // specialists
    (44, 1467, [15, 346, 30, 30]),
    (44, 1465, [125, 346, 30, 30]),
    (44, 1466, [158, 346, 30, 30]),
    // vehicles: numbers beside the pictures, the button for the scrap, the foot
    (40, 1757, [160, 100, 30, 20]),
    (40, 1758, [160, 217, 30, 20]),
    (40, 1759, [160, 314, 30, 20]),
    (40, 1765, [144, 126, 45, 24]),
    (40, 1764, [15, 346, 30, 30]),
    (40, 1763, [52, 346, 30, 30]),
    (40, 1762, [88, 346, 63, 30]),
    (40, 1761, [158, 346, 30, 30]),
    // carts and trade ships
    (41, 1716, [24, 45, 120, 82]),
    (41, 1752, [144, 48, 45, 24]),
    (41, 1713, [144, 100, 45, 24]),
    (41, 1740, [53, 200, 32, 32]),
    (41, 1750, [15, 346, 30, 30]),
    (41, 1751, [125, 346, 30, 30]),
    (41, 1717, [158, 346, 30, 30]),
    // ferries
    (42, 717, [24, 45, 120, 82]),
    (42, 714, [144, 100, 45, 24]),
    (42, 720, [18, 140, 30, 47]),
    (42, 735, [158, 187, 30, 20]),
    (42, 744, [158, 210, 30, 47]),
    (42, 742, [15, 349, 45, 24]),
    (42, 730, [158, 346, 30, 30]),
];

/// Of those the ones that are larger in the file: their pictures are drawn smaller.
const LARGER: [(usize, u16, [u16; 2]); 4] = [(45, 1440, [33, 33]), (45, 1444, [50, 35]), (44, 1466, [33, 33]), (40, 1761, [33, 33])];

/// A health bar beside the picture of a soldier or a specialist, from that one's corner.
const BAR: [u16; 4] = [32, 2, 6, 43];

/// The pages of chosen units stand in even rows, and nothing of them lies on the frame.
pub(super) fn tidy(dat: &mut GuiDat) {
    for page in dat.containers.iter_mut().flatten().filter(|c| (40..=45).contains(&c.index)) {
        for (_, id, [x, y, width, height]) in PLACES.into_iter().filter(|p| p.0 == page.index) {
            for k in page.controls.iter_mut().filter(|k| k.id == id) {
                (k.x, k.y, k.width, k.height) = (x, y, width, height);
            }
        }
        let figures: Vec<Control> = page.controls.iter().filter(|k| k.kind == 6 && k.width == 30 && k.height == 47).cloned().collect();
        for figure in figures {
            let bar = Ui::bar_right(page, &figure);
            for k in page.controls.iter_mut().filter(|k| Some(k.id) == bar) {
                (k.x, k.y, k.width, k.height) = (figure.x + BAR[0], figure.y + BAR[1], BAR[2], BAR[3]);
            }
        }
    }
}

/// How large a control of these pages is in the game's file.
pub(super) fn size_in_file(c: usize, k: &Control) -> [u16; 2] {
    LARGER.iter().find(|l| l.0 == c && l.1 == k.id).map_or([k.width, k.height], |l| l.2)
}

/// A picture that is no button: it looks the same while it is held.
fn alone(image: u16) -> Look {
    Look::Picture(image, image)
}

/// The selected of one kind of vehicle.
#[derive(Default)]
struct Chosen {
    ids: Vec<Id>,
    hp: i64,
    max: i64,
    shots: u32,
    /// Those that fetch ammunition themselves.
    fetching: usize,
}

impl Chosen {
    fn add(&mut self, g: &Game, id: Id) {
        let (Some(e), Some(v)) = (g.entities.get(id), g.entities.vehicle(id)) else { return };
        self.ids.push(id);
        self.hp += i64::from(e.health.max(0));
        self.max += i64::from(g.vehicle_max_hp(e.tribe, v.vtype).max(1));
        if is_armed(v.vtype) {
            self.shots += g.shots_left(id);
            self.fetching += usize::from(v.auto_ammo);
        }
    }

    /// Their health as the soldiers' page shows it.
    fn health(&self, [x, y]: [f32; 2], at: [f32; 4]) -> Extra {
        let percent = (self.hp * 100 / self.max.max(1)) as i32;
        Extra { bar: Some(percent), tip: Some(tr!("ui-health", percent = percent)), ..Extra::label([x + at[0], y + at[1], at[2], at[3]], "") }
    }
}

/// Which selection panel the selected entities need.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Sel {
    Soldiers,
    Specialists,
    Vehicles,
    Kopter,
    Donkey,
}

impl Ui {
    fn sel_of(&self, g: &Game) -> Sel {
        let mut sel = Sel::Soldiers;
        for &id in &self.units {
            match g.entities.get(id).map(|e| &e.kind) {
                Some(Kind::Vehicle(_)) => return Sel::Vehicles,
                Some(Kind::Settler(s)) if s.stype == wusel_game::dark::MANAKOPTER => {
                    return Sel::Kopter;
                }
                Some(Kind::Settler(s)) if s.stype == wusel_game::ids::settler::DONKEY => return Sel::Donkey,
                Some(Kind::Settler(s))
                    if wusel_game::specialists::is_specialist(s.stype)
                        || s.stype == wusel_game::dark::DARK_GARDENER =>
                {
                    sel = Sel::Specialists;
                }
                _ => return Sel::Soldiers,
            }
        }
        sel
    }

    /// Container for the current selection (45 = soldiers, handled by
    /// military.rs).
    pub(super) fn selection_panel(&self, g: &Game) -> usize {
        match self.sel_of(g) {
            Sel::Soldiers => 45,
            Sel::Specialists => 44,
            Sel::Kopter => 40,
            Sel::Donkey => 41,
            // one ferry, cart or trade ship has a page of its own
            Sel::Vehicles => match self.only_vehicle(g).filter(|_| !self.general_page) {
                Some(vt::FERRY) => 42,
                Some(vt::TRANSPORT | vt::CART) => 41,
                _ => 40,
            },
        }
    }

    /// Fill a selection panel other than 45; `c` is open.
    pub(super) fn update_selection(&mut self, g: &Game, c: usize) {
        let Some(cont) = self.container(c).cloned() else {
            return;
        };
        self.snap.kopter = self.sel_of(g) == Sel::Kopter;
        match c {
            44 => self.fill_specialist_panel(g, &cont),
            42 => self.fill_ferry(g, &cont),
            41 if self.sel_of(g) == Sel::Donkey => self.fill_donkey(g, &cont),
            41 => self.fill_load(g, &cont),
            _ if self.sel_of(g) == Sel::Kopter => self.fill_kopter(g, &cont),
            _ => self.fill_vehicles(g, &cont),
        }
    }

    fn title(&mut self, c: usize, cont: &Container, s: String) {
        if let Some(k) = cont
            .controls
            .iter()
            .find(|k| k.kind == 4 && k.font == 4 && k.width >= 150 && k.y < 20)
        {
            self.set_text(c, k.id, s);
        }
    }

    fn text_or(&self, name: &str, fallback: &str) -> String {
        let t = self.text_by_name(name);
        if t.is_empty() {
            fallback.to_string()
        } else {
            t
        }
    }

    /// Health bar (type 10) right of a picture.
    fn bar_right(cont: &Container, k: &Control) -> Option<u16> {
        cont.controls
            .iter()
            .find(|b| {
                b.kind == 10 && b.x > k.x && b.x <= k.x + 45 && (b.y as i32 - k.y as i32).abs() <= 2
            })
            .map(|b| b.id)
    }

    // ---- specialists (44) ----

    fn fill_specialist_panel(&mut self, g: &Game, cont: &Container) {
        let c = 44;
        let mut per: std::collections::HashMap<u16, (u32, i64, i64)> = Default::default();
        self.snap.wounded.clear();
        self.snap.hurt.clear();
        let mut lines = Vec::new();
        for &id in &self.units {
            let Some(e) = g.entities.get(id) else {
                continue;
            };
            let Kind::Settler(s) = &e.kind else { continue };
            let (hp, max) = g.settler_hp(id).map_or((1, 1), |(hp, max)| (i64::from(hp), i64::from(max)));
            let x = per.entry(s.stype).or_default();
            x.0 += 1;
            x.1 += hp;
            x.2 += max;
            if hp < max / 2 {
                self.snap.wounded.push(id);
            }
            if hp < max {
                self.snap.hurt.push(id);
            }
            lines.push((s.stype, self.specialist_state(g, id, s.stype, s.carrying), id));
        }
        // (only what they are, as on the page of the soldiers: below each picture stands how many)
        let title = self.text_or("GUI_ACP_CTX_SPECIALISTS", "Specialists");
        self.title(c, cont, title);
        for k in &cont.controls {
            let n = self.tname(k.tooltip).to_string();
            if let Some(types) = spec_of(&n).filter(|_| k.kind == 6) {
                let (count, hp, max) = types
                    .iter()
                    .filter_map(|t| per.get(t))
                    .fold((0, 0, 0), |a, b| (a.0 + b.0, a.1 + b.1, a.2 + b.2));
                if let Some(l) = labels_below(cont, k).first() {
                    self.set_text(c, l.id, count.to_string());
                }
                if let Some(b) = Self::bar_right(cont, k) {
                    self.set_hidden(c, b, count == 0);
                    self.set_value(c, b, if max > 0 { (hp * 100 / max) as i32 } else { 0 });
                }
                self.units_with_picture(g, c, [k.x, k.y, k.width, k.height], |e| is_of(e, types));
            } else if n == "GUI_CT_SBGROUP_TT" {
                self.set_pressed(c, k.id, self.is_open(GROUPS));
            } else if n == "GUI_CT_SELBAD_TT" {
                self.set_disabled(c, k.id, self.nobody_to_heal());
            }
        }
        // what the selected ones do, between the separators: a line for all who do the same, and a
        // click takes only them
        let mut alike = alike(lines);
        let (x0, y0) = (cont.x as f32 + 16.0, cont.y as f32 + 192.0);
        let line = |i: usize| [x0 - 3.0, y0 + i as f32 * LINE, WIDE + 6.0, LINE];
        let gardens = |id: &Id| g.entities.settler(*id).is_some_and(|s| s.stype == wusel_game::dark::DARK_GARDENER);
        let gardeners: Vec<Id> = self.units.iter().copied().filter(|id| g.dark_full(self.player) && gardens(id)).collect();
        let lines = if gardeners.is_empty() { LINES } else { ABOVE };
        if !gardeners.is_empty() {
            self.gardeners_here(g, &gardeners, [x0 - 2.0, cont.y as f32 + BUTTONS]);
        }
        let all = alike.len();
        if all > lines {
            let more = format!("… +{}", all - lines + 1);
            self.extras.push(Extra::label(line(lines - 1), more));
            alike.truncate(lines - 1);
        }
        for (i, (text, ids)) in alike.iter().enumerate() {
            let number = if ids.len() > 1 { format!(" ×{}", ids.len()) } else { String::new() };
            let room = WIDE - self.text.line_width(&number, 9);
            let text = self.shortened(text, 9, room) + &number;
            self.extras.push(match all {
                1 => Extra::label(line(i), text),
                _ => Extra { clear: true, font: 9, ..Extra::local(line(i), text, Local::Take(i as u8)) },
            });
        }
        self.snap.alike = alike.into_iter().map(|a| a.1).collect();
    }

    /// Only those of this line stay chosen.
    pub(super) fn take_line(&mut self, line: u8) {
        if let Some(ids) = self.snap.alike.get(usize::from(line)) {
            self.units = ids.clone();
        }
    }

    /// One line: "Geologist: working" (+ disguise, carried good).
    fn specialist_state(&self, g: &Game, id: Id, stype: u16, carrying: u8) -> String {
        use wusel_game::specialists::Phase;
        let name = tr!(match stype {
            46 => "ui-spec-saboteur",
            47 => "ui-spec-pioneer",
            48 => "ui-spec-thief",
            49 => "ui-spec-geologist",
            50 => "ui-spec-gardener",
            52 => "ui-spec-dark-gardener",
            _ => "ui-spec-specialist",
        });
        let state = match g.specialist(id).map(|s| s.phase) {
            Some(Phase::GoOrder) => tr!("ui-spec-on-the-way"),
            Some(Phase::Decide | Phase::GoWork | Phase::Work { .. }) => tr!("ui-spec-working"),
            Some(Phase::GoHome) => tr!("ui-spec-carrying", good = &self.good_name(carrying)),
            Some(Phase::Drop) => tr!("ui-spec-unloading"),
            None if g.dark.workers.get(&id).is_some_and(|w| w.task == wusel_game::dark::Task::Boards) => tr!("ui-spec-on-the-way"),
            None if g.dark_circle(id).is_some() => tr!("ui-spec-circle"),
            None if g.dark_full(self.player) && g.dark.workers.contains_key(&id) => tr!("ui-spec-searches"),
            None if g.dark.workers.contains_key(&id) => tr!("ui-spec-working"),
            None => tr!("ui-spec-idle"),
        };
        let key = if g.is_disguised(id) {
            "ui-spec-line-disguised"
        } else {
            "ui-spec-line"
        };
        tr!(key, name = &name, state = &state)
    }

    pub(super) fn specialists_action(&mut self, k: &Control) -> Option<UiEvent> {
        let player = self.player;
        match self.tname(k.tooltip) {
            "GUI_CT_SELBAD_TT" => self.choose_wounded(),
            "GUI_CT_SBGROUP_TT" => self.toggle_sidebar(GROUPS),
            "GUI_CT_MORPH_TT" => {
                // back into carriers
                let ids = self.units.clone();
                self.commands
                    .push(Command::DismissSpecialists { player, ids });
            }
            _ => return None,
        }
        Some(UiEvent::Clicked)
    }

    // ---- vehicles (40) ----

    /// What is chosen if it is a single vehicle.
    fn only_vehicle(&self, g: &Game) -> Option<u8> {
        let [id] = self.units[..] else { return None };
        g.entities.vehicle(id).map(|v| v.vtype)
    }

    /// The general page. The original always calls it "Vehicles" and shows its three
    /// pictures with their numbers, 0 too; carts and trade ships are not among them. The
    /// option `vehicle_details` adds how many there are, those two, health and ammunition.
    fn fill_vehicles(&mut self, g: &Game, cont: &Container) {
        let c = 40;
        let details = crate::options::on("vehicle_details");
        let mut all: [Chosen; vt::COUNT] = Default::default();
        let mut tribe = 0u8;
        for &id in &self.units {
            let Some(e) = g.entities.get(id) else { continue };
            let Kind::Vehicle(v) = &e.kind else { continue };
            tribe = e.tribe;
            all[usize::from(v.vtype) % vt::COUNT].add(g, id);
        }
        let mut title = self.text_or("GUI_ACP_CTX_VEHICLES", "Vehicles");
        if details {
            title = format!("{title} ({})", self.units.len());
        }
        self.title(c, cont, title);
        let mut pics: Vec<&Control> = cont.controls.iter().filter(|k| k.kind == 6 && k.width == 120 && k.height == 82).collect();
        pics.sort_by_key(|k| k.y);
        let mut counts: Vec<&Control> = cont.controls.iter().filter(|k| k.kind == 4 && k.x > 150 && k.y > 40).collect();
        counts.sort_by_key(|k| k.y);
        let mut rows = GENERAL;
        if details {
            for t in [vt::CART, vt::TRANSPORT] {
                let free = rows.iter().position(|&r| all[usize::from(r)].ids.is_empty());
                if let (Some(i), false) = (free, all[usize::from(t)].ids.is_empty()) {
                    rows[i] = t;
                }
            }
        }
        let owner = self.player.saturating_sub(1);
        for (i, k) in pics.iter().enumerate().take(rows.len()) {
            let these = &all[usize::from(rows[i])];
            if let Some(s) = self.ctl(c, k.id) {
                s.hidden = false;
                s.vehicle = (rows[i] != GENERAL[i]).then_some((tribe, rows[i], owner));
            }
            if let Some(l) = counts.get(i) {
                self.set_text(c, l.id, these.ids.len().to_string());
            }
            let place = [cont.x + k.x, cont.y + k.y, k.width, k.height].map(f32::from);
            self.picture_of(g, place, these.ids.clone());
            if details && !these.ids.is_empty() {
                let (x, y) = (f32::from(cont.x), f32::from(cont.y) + f32::from(k.y));
                self.extras.push(these.health([x, y], HEALTH));
                if is_armed(rows[i]) {
                    self.ammunition(these, tribe, [x, y]);
                }
            }
        }
        let some = |t: u8| !all[usize::from(t)].ids.is_empty();
        // (the original has these buttons for machines only)
        let wheels = |t: &u8| *t == vt::WARMACHINE || details && is_wheeler(*t);
        self.snap.wheelers = (0..vt::COUNT as u8).filter(wheels).flat_map(|t| all[usize::from(t)].ids.clone()).collect();
        self.snap.ferry = self.nearest_ferry(g);
        for k in &cont.controls {
            match self.tname(k.tooltip) {
                // only for a single one: nobody sends all of them to the scrap by mistake
                "GUI_CT_DISLNK_TT" => self.set_hidden(c, k.id, self.snap.wheelers.len() != 1),
                "GUI_CT_UNLOAD_TT" => {
                    self.set_disabled(c, k.id, !some(vt::FERRY));
                    self.unload_button(g, c, k.id);
                }
                "GUI_CT_LOAD_TT" => self.set_disabled(c, k.id, self.snap.wheelers.is_empty()),
                // nobody is escorted in the original either: its button is lit and does nothing
                "GUI_CT_ESCORT_TT" => self.set_disabled(c, k.id, details || !some(vt::WARSHIP)),
                "GUI_CT_SBGROUP_TT" => self.set_pressed(c, k.id, self.is_open(GROUPS)),
                _ => {}
            }
        }
    }

    /// Beside the picture of what shoots: its ammunition (a click has more brought), the
    /// shots left and whether it fetches ammunition itself. The Vikings' take mana.
    fn ammunition(&mut self, these: &Chosen, tribe: u8, [x, y]: [f32; 2]) {
        let [ammo, number, tick] = AMMUNITION.map(|r| [x + r[0], y + r[1], r[2], r[3]]);
        let count = |tip: String| Extra { center: true, font: 3, tip: Some(tip), ..Extra::label(number, these.shots.to_string()) };
        if wusel_game::vehicle::shoots_with_mana(tribe) {
            let mana = tr!("ui-shots-mana", count = these.shots);
            self.extras.push(Extra { look: alone(super::dark::MANA_ICON), tip: Some(mana.clone()), ..Extra::label(ammo, "") });
            self.extras.push(count(mana));
            return;
        }
        let bring = these.ids.iter().map(|&id| Command::RequestAmmo { id }).collect();
        let image = Game::ammo_good(tribe).and_then(|good| self.good_icon.get(&good).copied());
        self.extras.push(Extra { look: image.map_or(Look::Plate, alone), tip: Some(tr!("ui-request-ammo")), ..Extra::button(ammo, "", bring) });
        self.extras.push(count(tr!("ui-ammo", count = these.shots)));
        let on = these.fetching * 2 >= these.ids.len();
        let caption = self.text_or("GUI_CAPTION_AMMO_PICKUP", "Collect Ammunition");
        let turn = these.ids.iter().map(|&id| Command::SetVehicleAutoAmmo { id, on: !on }).collect();
        self.extras.push(Extra {
            look: Look::Switch,
            on,
            tip: Some(tr!(if on { "ui-ammo-pickup-on" } else { "ui-ammo-pickup-off" }, caption = &caption)),
            ..Extra::button(tick, "", turn)
        });
    }

    /// The own ferry nearest to the first of the selected.
    fn nearest_ferry(&self, g: &Game) -> Option<Id> {
        let at = g.entities.get(*self.units.first()?)?.pos;
        let ferries = g.veh.ids.keys().filter_map(|&id| {
            let e = g.entities.get(id).filter(|e| e.alive && g.takes_aboard(id, self.player))?;
            let ready = matches!(&e.kind, Kind::Vehicle(v) if v.vtype == vt::FERRY && v.ready());
            ready.then(|| (e.pos.dist(at), id))
        });
        ferries.min().map(|f| f.1)
    }

    /// The next of the player's own of the same kind, or the first again.
    fn next_vehicle(&self, g: &Game, id: Id, vtype: u8) -> Option<(Id, wusel_game::grid::Pos)> {
        let same = |id: &Id| crate::mil_view::selectable_vehicle(g, self.player, *id) && g.entities.vehicle(*id).is_some_and(|v| v.vtype == vtype);
        let mut ids: Vec<Id> = g.veh.ids.keys().copied().filter(same).collect();
        ids.sort_unstable();
        let next = ids.iter().find(|&&i| i > id).or(ids.first()).copied()?;
        g.entities.get(next).map(|e| (next, e.pos))
    }

    pub(super) fn vehicles_action(&mut self, k: &Control) -> Option<UiEvent> {
        let g_kopter = self.snap.kopter;
        let (player, ids) = (self.player, self.units.clone());
        match self.tname(k.tooltip) {
            "GUI_CT_UNLOAD_TT" if g_kopter && !self.snap.unload_there => {
                for kopter in ids {
                    self.commands.push(Command::DarkUnload { kopter });
                }
            }
            // (the next click on the map says where)
            "GUI_CT_UNLOAD_TT" if self.snap.unload_there => {
                let on = !self.unload;
                self.leave_modes();
                self.unload = on;
            }
            "GUI_CT_UNLOAD_TT" => {
                for id in ids {
                    self.commands.push(Command::UnloadFerry { id });
                }
            }
            // aboard the nearest ferry (a right click on a ferry says which one)
            "GUI_CT_LOAD_TT" => {
                let ids = self.snap.wheelers.clone();
                self.commands.extend(self.snap.ferry.map(|ferry| Command::BoardFerry { player, ferry, ids }));
            }
            "GUI_CT_ESCORT_TT" => {}
            "GUI_CT_DISLNK_TT" | "GUI_CT_DSTROY_TT" => {
                for id in self.snap.wheelers.clone() {
                    self.commands.push(Command::DestroyVehicle { id });
                }
            }
            // from the ferry's page to the general one
            "GUI_CT_GOTOVECT_TT" => self.general_page = true,
            "GUI_CT_NEXT_TT" => return self.snap.next_vehicle.map(|(id, at)| UiEvent::Unit(id, at)),
            "GUI_VEHICLE_FOUNDATION_TT" => {
                for id in ids {
                    self.commands.push(Command::MorphFoundationCart { id });
                }
            }
            "GUI_VEHICLE_NEWSETTLEMENT_TT" => {
                for id in ids {
                    self.commands.push(Command::FoundSettlement { id });
                }
            }
            "GUI_CT_SBGROUP_TT" => self.toggle_sidebar(GROUPS),
            _ => return None,
        }
        Some(UiEvent::Clicked)
    }

    /// The button that lets people out of ferries: where the match has the rule `unload_there` it asks for
    /// a place, and is lit until somebody has said one.
    fn unload_button(&mut self, g: &Game, c: usize, button: u16) {
        let rule = g.tweaks.unload_there;
        self.snap.unload_there = rule && self.units.iter().any(|&id| g.ferry_load(id) > 0);
        self.unload &= self.snap.unload_there;
        let lit = self.unload;
        if let Some(k) = self.ctl(c, button) {
            k.pressed = lit;
            k.tip = rule.then(|| tr!("ui-unload-there"));
        }
    }

    /// Health beside the picture of a page for a single vehicle.
    fn health_of_one(&mut self, g: &Game, cont: &Container, id: Id) {
        if crate::options::on("vehicle_details") {
            let mut one = Chosen::default();
            one.add(g, id);
            self.extras.push(one.health([f32::from(cont.x), f32::from(cont.y)], HEALTH_OF_ONE));
        }
    }

    // ---- ferry cargo (42) ----

    fn fill_ferry(&mut self, g: &Game, cont: &Container) {
        let c = 42;
        let Some(&id) = self.units.first() else {
            return;
        };
        let Some(v) = g.entities.vehicle(id) else {
            return;
        };
        let mut per: std::collections::HashMap<&str, u32> = Default::default();
        let (mut carts, mut machines) = (0, 0);
        for &(p, uid) in &v.passengers {
            let Some(e) = g.entities.get(p).filter(|e| e.alive && e.uid == uid) else {
                continue;
            };
            match &e.kind {
                Kind::Vehicle(w) if w.vtype == vt::CART => carts += 1,
                Kind::Vehicle(_) => machines += 1,
                Kind::Settler(s) => *per.entry(cargo_of(s.stype)).or_default() += 1,
                _ => {}
            }
        }
        let mut title = self.text_or("GUI_CAPTION_SHIP_FERRY", "Ferry");
        if crate::options::on("vehicle_details") {
            title = format!("{title} ({}/{})", g.ferry_load(id), g.numbers().ferry_load);
        }
        self.title(c, cont, title);
        let mut vlabels: Vec<Control> = cont
            .controls
            .iter()
            .filter(|l| l.kind == 4 && l.y > 300 && l.y < 340)
            .cloned()
            .collect();
        vlabels.sort_by_key(|l| l.x);
        for k in &cont.controls {
            let n = self.tname(k.tooltip).to_string();
            if k.kind == 6 && k.width == 30 && k.height == 47 {
                let v = per.get(n.as_str()).copied().unwrap_or(0);
                if let Some(l) = labels_below(cont, k).first() {
                    self.set_text(c, l.id, v.to_string());
                }
            } else if n == "GUI_CT_UNLOAD_TT" {
                self.unload_button(g, c, k.id);
            }
        }
        // vehicle counts: left label = catapult (left picture), right = cart
        if let Some(l) = vlabels.first() {
            self.set_text(c, l.id, machines.to_string());
        }
        if let Some(l) = vlabels.get(1) {
            self.set_text(c, l.id, carts.to_string());
        }
        self.snap.next_vehicle = self.next_vehicle(g, id, vt::FERRY);
        self.health_of_one(g, cont, id);
    }

    // ---- cart / trade ship load (41) ----

    fn fill_load(&mut self, g: &Game, cont: &Container) {
        let c = 41;
        let Some(&id) = self.units.first() else {
            return;
        };
        let Some(e) = g.entities.get(id) else { return };
        let Some(v) = g.entities.vehicle(id) else {
            return;
        };
        let cart = v.vtype == vt::CART;
        let title = if v.foundation {
            self.text_or("GUI_ACP_CTX_FOUNDCART", "Foundation Cart")
        } else if cart {
            self.text_or("GUI_SV_CART_TT", "Cart")
        } else {
            self.text_or("GUI_CAPTION_SHIP_TRADE", "Trade Ship")
        };
        self.title(c, cont, title);
        // a foundation cart shows what it has of what it needs
        let goods: Vec<(u8, String)> = if v.foundation {
            let there = |good: u8| v.cargo.iter().filter(|c| c.0 == good).map(|c| u32::from(c.1)).sum::<u32>();
            g.numbers().founding_goods().iter().filter(|n| n.1 > 0).map(|&(good, n)| (good, format!("{}/{n}", there(good)))).collect()
        } else {
            v.goods.iter().filter(|g| g.1 > 0).map(|&(good, n)| (good, n.to_string())).collect()
        };
        self.fill_slots(cont, &goods);
        let aboard = v.passengers.iter().filter(|&&(p, uid)| g.entities.get(p).is_some_and(|e| e.alive && e.uid == uid)).count();
        for k in &cont.controls {
            let n = self.tname(k.tooltip).to_string();
            if k.kind == 6 && k.width == 120 && k.height == 82 {
                let drawn = CARTS.iter().find(|p| p.0 == self.tribe && self.guise.is_none()).map(|p| p.1);
                let seen = (e.tribe, v.vtype, e.owner.saturating_sub(1));
                if let Some(s) = self.ctl(c, k.id) {
                    s.image = drawn.filter(|_| cart).map(|image| (image, 0));
                    s.vehicle = (cart && drawn.is_none()).then_some(seen);
                }
            } else if n == "GUI_VEHICLE_FOUNDATION_TT" {
                // morph into a foundation cart: crossed out on foreign land and while goods
                // are missing; a click then says which
                let possible = g.foundation_morph_check(id).is_ok();
                if let Some(s) = self.ctl(c, k.id) {
                    s.hidden = !cart;
                    s.image = (!possible).then_some(NO_FOUNDATION);
                }
            } else if n == "GUI_VEHICLE_NEWSETTLEMENT_TT" {
                // shown while the land test succeeds
                self.set_hidden(c, k.id, !(v.foundation && g.can_found(id)));
            } else if n == "GUI_JOB_PION_TT" {
                // (the original has the settler on the page of every cart)
                self.set_hidden(c, k.id, !cart);
                for l in labels_below(cont, k) {
                    self.set_hidden(c, l.id, !cart);
                    self.set_text(c, l.id, if v.foundation { format!("{aboard}/{}", g.founding_people()) } else { aboard.to_string() });
                }
            } else if n == "GUI_CT_UNLOAD_TT" {
                self.set_hidden(c, k.id, true);
            } else if n == "GUI_CT_DSTROY_TT" {
                self.set_hidden(c, k.id, !cart);
            }
        }
        self.snap.wheelers = if cart { vec![id] } else { Vec::new() };
        self.snap.next_vehicle = self.next_vehicle(g, id, v.vtype);
        self.health_of_one(g, cont, id);
    }

    /// The goods on the page of a load, each with its number.
    fn fill_slots(&mut self, cont: &Container, goods: &[(u8, String)]) {
        let c = 41;
        let mut slots: Vec<Control> = cont.controls.iter().filter(|k| k.kind == 6 && k.width == 32 && k.height == 32).cloned().collect();
        slots.sort_by_key(|k| (k.y, k.x));
        for (i, k) in slots.iter().enumerate() {
            let labels = labels_below(cont, k);
            match goods.get(i) {
                Some((good, n)) => {
                    let img = self
                        .good_icon
                        .get(good)
                        .copied()
                        .or_else(|| self.good_button.get(good).map(|p| p.0))
                        .unwrap_or(k.image);
                    let tip = self.good_name(*good);
                    if let Some(s) = self.ctl(c, k.id) {
                        s.hidden = false;
                        s.image = Some((img, 0));
                        s.tip = Some(tip);
                    }
                    for l in &labels {
                        self.set_hidden(c, l.id, false);
                        self.set_text(c, l.id, n.clone());
                    }
                }
                None => {
                    self.set_hidden(c, k.id, true);
                    for l in &labels {
                        self.set_hidden(c, l.id, true);
                    }
                }
            }
        }
    }

    /// A donkey: what it carries, and nothing to be ordered.
    fn fill_donkey(&mut self, g: &Game, cont: &Container) {
        let c = 41;
        let Some(&id) = self.units.first() else { return };
        self.title(c, cont, tr!("ui-donkeys"));
        let goods: Vec<(u8, String)> = g.donkey_load(id).iter().filter(|g| g.1 > 0).map(|&(good, n)| (good, n.to_string())).collect();
        self.fill_slots(cont, &goods);
        for k in &cont.controls {
            let n = self.tname(k.tooltip).to_string();
            if k.kind == 6 && k.width == 120 && k.height == 82 {
                self.set_hidden(c, k.id, true);
                let place = [f32::from(cont.x + k.x) + 40.0, f32::from(cont.y + k.y) + 20.0, 40.0, 40.0];
                self.extras.push(Extra { look: Look::Who(super::sidebars::Member::Settler(wusel_game::ids::settler::DONKEY)), ..Extra::label(place, "") });
            } else if ["GUI_VEHICLE_FOUNDATION_TT", "GUI_VEHICLE_NEWSETTLEMENT_TT", "GUI_JOB_PION_TT", "GUI_CT_UNLOAD_TT", "GUI_CT_DSTROY_TT"].contains(&n.as_str()) {
                self.set_hidden(c, k.id, true);
                for l in labels_below(cont, k) {
                    self.set_hidden(c, l.id, true);
                }
            }
        }
        self.snap.wheelers.clear();
        self.snap.next_vehicle = None;
    }

    // ---- manakopter (40) ----

    fn fill_kopter(&mut self, g: &Game, cont: &Container) {
        let c = 40;
        let Some(&id) = self.units.first() else {
            return;
        };
        let Some(e) = g.entities.get(id) else { return };
        self.title(c, cont, tr!("ui-manakopter"));
        let full = g.dark_full(self.player);
        let docked = |id: &Id| g.dark.kopters.get(id).is_some_and(|k| k.landed && k.dest.is_none());
        self.snap.unload_there = full && self.units.iter().any(|id| docked(id) && !g.kopter_passengers(*id).is_empty());
        self.unload &= self.snap.unload_there;
        for k in &cont.controls {
            let n = self.tname(k.tooltip).to_string();
            if k.kind == 6 && k.width == 120 && k.height == 82 {
                self.set_hidden(c, k.id, true);
            } else if k.kind == 4 && k.x > 150 {
                self.set_text(c, k.id, String::new());
            } else if n == "GUI_CT_UNLOAD_TT" {
                let landed = g.dark.kopters.get(&id).is_some_and(|k| k.landed);
                let (there, lit) = (self.snap.unload_there, self.unload);
                self.set_disabled(c, k.id, if full { !there } else { !landed });
                if let Some(k) = self.ctl(c, k.id).filter(|_| full) {
                    k.pressed = lit;
                    k.tip = Some(tr!("ui-unload-there"));
                }
            } else if n == "GUI_CT_DISLNK_TT" {
                self.set_hidden(c, k.id, true);
            } else if matches!(n.as_str(), "GUI_CT_LOAD_TT" | "GUI_CT_ESCORT_TT") {
                self.set_disabled(c, k.id, true);
            }
        }
        if full {
            return self.kopter_here(g, id, [cont.x as f32 + 16.0, cont.y as f32 + 46.0]);
        }
        let max = g.kopter_max_hp().max(1);
        let pass = g.kopter_passengers(id).len();
        let k = g.dark.kopters.get(&id);
        let state = tr!(match k {
            Some(k) if k.dest.is_some() && !k.landed => "ui-kopter-flying",
            Some(k) if k.landed => "ui-kopter-landed",
            _ => "ui-kopter-hovering",
        });
        let (x, y) = (cont.x as f32 + 16.0, cont.y as f32 + 50.0);
        for (i, t) in [
            tr!("ui-health", percent = e.health.max(0) * 100 / max),
            tr!(
                "ui-kopter-passengers",
                count = pass,
                max = g.numbers().kopter_load
            ),
            tr!("ui-kopter-state", state = &state),
            tr!("ui-kopter-fly"),
        ]
        .into_iter()
        .enumerate()
        {
            self.extras
                .push(Extra::label([x, y + i as f32 * 17.0, 176.0, 16.0], t));
        }
    }

    // ---- shamans (side bar 56) ----

    /// Selected shamans: (ids, summed mana).
    pub(super) fn shamans(&self, g: &Game) -> (Vec<Id>, i32) {
        let ids: Vec<Id> = self
            .units
            .iter()
            .copied()
            .filter(|&id| {
                g.entities
                    .settler(id)
                    .is_some_and(|s| s.stype == wusel_game::dark::SHAMAN)
            })
            .collect();
        let mana = ids.iter().filter_map(|&id| g.shaman_mana(id)).sum();
        (ids, mana)
    }

    /// The magic side bar for shamans: own mana and the three casts; a
    /// chosen cast is sent with the next map click.
    pub(super) fn fill_shaman_bar(&mut self, g: &Game) -> bool {
        let (ids, mana) = self.shamans(g);
        if ids.is_empty() {
            return false;
        }
        let Some(cont) = self.container(56).cloned() else {
            return true;
        };
        for k in &cont.controls {
            self.set_hidden(56, k.id, true);
        }
        let (x, y) = (cont.x as f32 + 10.0, cont.y as f32 + 12.0);
        let w = cont.width as f32 - 20.0;
        let pool = g.ai_cfg("DTShamanManaPool", 10).max(1);
        self.extras.push(Extra::label(
            [x, y, w, 16.0],
            tr!("ui-shaman-mana", mana = mana, count = ids.len(), pool = pool),
        ));
        for (i, &(spell, key)) in SHAMAN_CASTS.iter().enumerate() {
            let name = tr!(key);
            let cost = g.ai_cfg(
                match spell {
                    0 => "DTManaCostEnslave",
                    2 => "DTManaCostRot",
                    _ => "DTManaCostTeleport",
                },
                5,
            );
            let mut b = Extra::local(
                [x, y + 24.0 + i as f32 * 26.0, w, 22.0],
                format!("{name} ({cost})"),
                super::Local::ShamanCast(spell),
            );
            b.on = self.shaman_cast == Some(spell);
            self.extras.push(b);
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What the option adds to the pages of vehicles covers nothing of the original, there is
    /// a picture of the ammunition and one of the cart (with the installed game only).
    #[test]
    fn details_of_vehicles_have_room() {
        let Some(dir) = wusel_formats::install::find() else { return };
        let rules = wusel_game::rules::Rules::load(&dir, false).unwrap();
        for (tribe, cart) in CARTS {
            let ui = Ui::new(&dir, tribe, rules.names()).unwrap();
            let picture = |k: &&Control| k.kind == 6 && k.width == 120 && k.height == 82;
            let free = |c: usize, r: [f32; 4]| {
                let under = |k: &&Control| {
                    let k = [k.x, k.y, k.width, k.height].map(f32::from);
                    r[0] < k[0] + k[2] && k[0] < r[0] + r[2] && r[1] < k[1] + k[3] && k[1] < r[1] + r[3]
                };
                let hit = ui.container(c).unwrap().controls.iter().find(under);
                assert!(hit.is_none(), "tribe {tribe}, page {c}: {r:?} lies on {:?}", hit.map(|k| (k.id, k.x, k.y)));
            };
            let page = ui.container(40).unwrap();
            assert_eq!(page.controls.iter().filter(picture).count(), GENERAL.len());
            for k in page.controls.iter().filter(picture) {
                for r in [HEALTH].iter().chain(&AMMUNITION) {
                    free(40, [r[0], f32::from(k.y) + r[1], r[2], r[3]]);
                }
            }
            for c in [41, 42] {
                assert_eq!(ui.container(c).unwrap().controls.iter().filter(picture).count(), 1);
                free(c, HEALTH_OF_ONE);
            }
            if let Some(good) = Game::ammo_good(tribe) {
                assert!(ui.good_icon.contains_key(&good), "tribe {tribe}: no picture of its ammunition");
            }
            let pictures = wusel_formats::gfx::GfxFile::open(&dir.join("Gfx"), ui.set).unwrap();
            let size = pictures.image(usize::from(cart)).map(|i| (i.width, i.height)).unwrap();
            assert!((60..=120).contains(&size.0) && (60..=82).contains(&size.1), "tribe {tribe}: a cart of {size:?}");
        }
    }

    /// With the installed game: nothing on the pages of chosen units lies on the frame or beside the
    /// page, the buttons at the foot stand on one line, and every health bar beside its own picture.
    #[test]
    fn pages_of_units_are_tidy() {
        let Some(dir) = wusel_formats::install::find() else { return };
        let rules = wusel_game::rules::Rules::load(&dir, false).unwrap();
        for tribe in [0, 1, 2, 4] {
            let ui = Ui::new(&dir, tribe, rules.names()).unwrap();
            for (c, id, _) in PLACES {
                let there = ui.container(c).unwrap().controls.iter().filter(|k| k.id == id).count();
                assert_eq!(there, 1, "tribe {tribe}, page {c}: control {id}");
            }
            for c in [40, 41, 42, 44, 45] {
                let page = ui.container(c).unwrap();
                for k in &page.controls {
                    let about = format!("tribe {tribe}, page {c}: {k:?}");
                    // (a line between two parts goes from frame to frame)
                    let right = if k.kind == 6 && k.height == 5 { 191 } else { 190 };
                    assert!(k.x >= 11 && k.x + k.width <= right && k.y + k.height <= page.height - 8, "{about}");
                }
                let mut foot: Vec<&Control> = page.controls.iter().filter(|k| matches!(k.kind, 0 | 3) && k.y >= 340).collect();
                foot.sort_by_key(|k| k.x);
                assert!(!foot.is_empty() && foot.windows(2).all(|two| two[0].x + two[0].width + 3 <= two[1].x), "tribe {tribe}, page {c}");
                let middle = |k: &Control| k.y * 2 + k.height;
                assert!(foot.iter().all(|k| middle(k).abs_diff(middle(foot[0])) <= 1), "tribe {tribe}, page {c}");
                let bars = page.controls.iter().filter(|k| k.kind == 10).count();
                let figures: Vec<&Control> = page.controls.iter().filter(|k| k.kind == 6 && k.width == 30 && k.height == 47).collect();
                let beside: std::collections::HashSet<u16> = figures.iter().filter_map(|k| Ui::bar_right(page, k)).collect();
                assert_eq!(beside.len(), bars, "tribe {tribe}, page {c}");
            }
        }
    }

    /// With the installed game: strength and mana have room whatever they are, all in the same letters,
    /// and small numbers keep those of the game.
    #[test]
    fn strength_has_room() {
        let Some(dir) = wusel_formats::install::find() else { return };
        let rules = wusel_game::rules::Rules::load(&dir, false).unwrap();
        let mut ui = Ui::new(&dir, 0, rules.names()).unwrap();
        ui.open_container(45);
        for (words, large) in [(["125%", "112%", "0"], true), (["1125%", "1000%", "9731"], false), (["100%", "100%", "88888"], false)] {
            let ids = [1445, 1422, 1448];
            ui.write_strength(ids.into_iter().zip(words).map(|(id, words)| (id, words.to_string())).collect());
            let fonts = ids.map(|id| ui.ctl_ref(45, id).and_then(|k| k.font).unwrap());
            assert!(fonts[0] == fonts[1] && fonts[1] == fonts[2], "{words:?}: {fonts:?}");
            assert!(!large || fonts[0] == 3, "{words:?}: {fonts:?}");
            for (id, words) in ids.into_iter().zip(words) {
                let wide = f32::from(ui.container(45).unwrap().controls.iter().find(|k| k.id == id).unwrap().width);
                assert!(ui.text.line_width(words, fonts[0]) <= wide - 2.0, "{words}");
            }
        }
    }

    #[test]
    fn who_does_the_same_is_one_line() {
        let who = |stype, text: &str, id| (stype, text.to_string(), id);
        let mut all: Vec<_> = (0..11).map(|i| who(49, "Geologist: idle", i)).collect();
        all.insert(4, who(47, "Pioneer: idle", 20));
        all.insert(8, who(49, "Geologist: on the way", 21));
        let lines = alike(all.clone());
        let seen: Vec<_> = lines.iter().map(|(t, ids)| (t.as_str(), ids.len())).collect();
        assert_eq!(seen, [("Pioneer: idle", 1), ("Geologist: idle", 11), ("Geologist: on the way", 1)]);
        all.reverse();
        assert_eq!(alike(all).iter().map(|l| &l.0).collect::<Vec<_>>(), lines.iter().map(|l| &l.0).collect::<Vec<_>>());
    }
}
