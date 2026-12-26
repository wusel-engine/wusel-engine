//! The page of what is selected on the map. That of soldiers is arranged as in
//! the running original; JSettlers' pages for settlers and ships are its own
//! invention, and these follow the original's other pages.

use super::{Ctx, goods::counted, house, people};
use crate::{
    game::{Action, Picked, Selection, Settler, ShipInfo, Task},
    geom::rect,
    item::{Act, Item, Kind, text, words},
    kinds::{Arm, machine},
    layout::Sheet,
};
use wusel_formats_s3::contents::ui;

pub fn selected(cx: &Ctx) -> Sheet {
    match cx.game.selection() {
        Selection::Nothing => Sheet::new(""),
        Selection::House(h) => house::page(cx, &h),
        Selection::Settlers(all) if !all.is_empty() && all.iter().all(|p| p.kind == Settler::Mage) => people::priest(cx),
        Selection::Settlers(all) => settlers(cx, &all),
        Selection::Machines { count, ammo } => machines(cx, count, ammo),
        Selection::Ship(ship) => self::ship(cx, &ship),
    }
}

/// Four icons in a row with numbers below.
fn icons(cx: &Ctx, s: &mut Sheet, y: i32, all: &[(Settler, u32)]) {
    for (r, row) in all.chunks(4).enumerate() {
        let g = s.group(4, y + 63 * r as i32, 150, 63);
        for (i, &(kind, count)) in row.iter().enumerate() {
            let x = 39 * i as i32;
            let pic = cx.settler_pic(kind, cx.game.people());
            g.add(Item::new(rect(x, 0, 32, 48), Kind::Pic { pic }));
            g.add(text(rect(x - 2, 49, 36, 14), count.to_string()));
        }
    }
}

/// The original's page for soldiers and specialists, as long as all soldiers of an arm have the
/// same rank: three arms above, below them the specialists, and the machine. Who is not among the
/// selected is dark there.
fn army(cx: &Ctx, all: &[Picked]) -> Option<Sheet> {
    // Where the lines are, from the last one upwards.
    const ROWS: [i32; 3] = [260, 240, 222];
    let count = |kind| all.iter().filter(|p| p.kind == kind).map(|p| p.count).sum::<u32>();
    let mut s = Sheet::new(cx.filled(246, cx.game.army().offensive.into()));
    let mut icon = |x, y, kind: Settler, n: u32| {
        let g = s.group(x, y, 32, 63);
        let pic = cx.settler_pic(kind, cx.game.people());
        if n == 0 {
            g.add(crate::item::button(rect(0, 0, 32, 48), pic, "", Act::Nothing).off_if(true));
        } else {
            g.add(Item::new(rect(0, 0, 32, 48), Kind::Pic { pic }));
            g.add(text(rect(-2, 49, 36, 14), n.to_string()));
        }
    };
    for (i, arm) in Arm::ALL.into_iter().enumerate() {
        let mut levels = [2, 1, 0].into_iter().map(|l| arm.soldier(l)).filter(|k| count(*k) > 0);
        let kind = levels.next().unwrap_or(arm.soldier(cx.game.army().levels[i].into()));
        if levels.next().is_some() {
            return None;
        }
        icon(2 + 52 * i as i32, 31, kind, count(kind));
    }
    for (i, kind) in [Settler::Geologist, Settler::Pioneer, Settler::Thief, Settler::Mage].into_iter().enumerate() {
        icon(2 + 40 * i as i32, 103, kind, count(kind));
    }
    let ([machine, _], _) = machine(cx.game.people());
    let pic = cx.machine_pic(machine.normal, cx.game.people(), cx.game.guest());
    s.group(6, 174, 48, 48).add(crate::item::button(rect(0, 0, 48, 48), pic, "", Act::Nothing).off_if(true));
    // Only words, the last ones at the bottom.
    let lines: Vec<_> = work(all).0.into_iter().filter(|w| !w.2).rev().collect();
    if lines.len() > ROWS.len() {
        return None;
    }
    for (y, (label, action, _)) in ROWS.into_iter().zip(lines) {
        let line = words(rect(0, 0, 157, 18), cx.t(label), Act::Game(action)).plain();
        s.group(0, y, 157, 18).add(line);
    }
    Some(s)
}

/// Wide buttons from the bottom of the page upwards.
fn tasks(cx: &Ctx, s: &mut Sheet, all: Vec<(u16, Action, bool)>) {
    let step = if all.len() > 2 { 27 } else { 36 };
    let count = all.len() as i32;
    let high = step - 4;
    // One group, so that they stay together in small views.
    let g = s.group(6, 286 - step * count, 144, step * count - 4);
    for (i, (label, action, off)) in all.into_iter().enumerate() {
        g.add(words(rect(0, step * i as i32, 144, high), cx.t(label), Act::Game(action)).off_if(off));
    }
}

/// What the selected can be told to do, and whether there are soldiers among them.
fn work(all: &[Picked]) -> (Vec<(u16, Action, bool)>, bool) {
    let has = |f: &dyn Fn(Settler) -> bool| all.iter().any(|p| f(p.kind));
    let soldiers = has(&|k| Arm::of(k).is_some());
    let special = SPECIAL;
    let mut work = Vec::new();
    for (kind, label, task) in [(special[0], 281, Task::TakeLand), (special[1], 282, Task::FindResources), (special[2], 369, Task::StealGoods)] {
        if has(&|k| k == kind) {
            work.push((label, Action::Do(task), false));
        }
    }
    if soldiers {
        let wounded = all.iter().any(|p| p.wounded > 0);
        let whole = all.iter().any(|p| p.wounded < p.count);
        work.push((182, Action::SelectWounded, !(wounded && whole)));
        work.push((283, Action::Do(Task::HoldPosition), false));
    }
    (work, soldiers)
}

const SPECIAL: [Settler; 3] = [Settler::Pioneer, Settler::Geologist, Settler::Thief];

fn settlers(cx: &Ctx, all: &[Picked]) -> Sheet {
    let (mut work, soldiers) = work(all);
    if soldiers && !cx.small
        && let Some(s) = army(cx, all)
    {
        return s;
    }
    let special = all.iter().any(|p| SPECIAL.contains(&p.kind));
    let mut s = Sheet::new(cx.t(if soldiers { 242 } else if special { 248 } else { 238 }));
    let counts: Vec<_> = all.iter().map(|p| (p.kind, p.count)).collect();
    // Twelve kinds fit; there are nine kinds of soldiers.
    icons(cx, &mut s, 24, &counts[..counts.len().min(12)]);
    // With all kinds of icons there is room for three.
    work.truncate(if counts.len() > 8 { 2 } else { 5 });
    tasks(cx, &mut s, work);
    s
}

fn machines(cx: &Ctx, count: u32, ammo: u32) -> Sheet {
    let mut s = Sheet::new(cx.t(242));
    let (people, guest) = (cx.game.people(), cx.game.guest());
    let ([machine, ammunition], _) = machine(people);
    let g = s.group(20, 40, 117, 60);
    let loads = guest.is_none_or(|g| g.has_ammunition());
    let mut one = |x, pic, n: u32| {
        g.add(Item::new(rect(x, 0, 48, 32), Kind::Pic { pic }));
        g.add(text(rect(x, 34, 48, 16), n.to_string()));
    };
    one(if loads { 0 } else { 34 }, cx.machine_pic(machine.normal, people, guest), count);
    let mut all = vec![(283, Action::Do(Task::HoldPosition), false)];
    if loads {
        one(65, cx.ammunition_pic(ammunition, people, guest, false), ammo);
        all.insert(0, (280, Action::Do(Task::CollectAmmunition), false));
    }
    tasks(cx, &mut s, all);
    s
}

fn ship(cx: &Ctx, ship: &ShipInfo) -> Sheet {
    let mut s = Sheet::new(cx.t(if ship.trade { 273 } else { 269 }));
    let kind = if ship.trade { Settler::CargoShip } else { Settler::Ferry };
    if let Some(pics) = ui::ship_icon(cx.game.people(), kind) {
        let g = s.group(0, 24, 157, 32);
        g.add(Item::new(rect(54, 0, 48, 32), Kind::Pic { pic: cx.pic(pics.normal) }));
    }
    icons(cx, &mut s, 62, &ship.people[..ship.people.len().min(8)]);
    if ship.people.is_empty() {
        for (r, row) in ship.goods.chunks(4).take(4).enumerate() {
            let g = s.group(8, 62 + 44 * r as i32, 141, 40);
            for (i, &(good, amount)) in row.iter().enumerate() {
                counted(cx, good, amount, 3 + 36 * i as i32).into_iter().for_each(|item| {
                    g.add(item);
                });
            }
        }
    }
    let label = if ship.trade { 274 } else { 270 };
    let empty = ship.people.is_empty() && ship.goods.is_empty();
    tasks(cx, &mut s, vec![(label, Action::Unload(ship.id), empty || !ship.can_unload)]);
    s
}
