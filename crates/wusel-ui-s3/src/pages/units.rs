//! The page of what is selected on the map. JSettlers' pages for settlers and
//! ships are its own invention; the original's arrangement is not known, so
//! these follow its other pages.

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

fn settlers(cx: &Ctx, all: &[Picked]) -> Sheet {
    let has = |f: &dyn Fn(Settler) -> bool| all.iter().any(|p| f(p.kind));
    let soldiers = has(&|k| Arm::of(k).is_some());
    let special = [Settler::Pioneer, Settler::Geologist, Settler::Thief];
    let name = if soldiers { 242 } else if has(&|k| special.contains(&k)) { 248 } else { 238 };
    let mut s = Sheet::new(cx.t(name));
    let counts: Vec<_> = all.iter().map(|p| (p.kind, p.count)).collect();
    // Twelve kinds fit; there are nine kinds of soldiers.
    icons(cx, &mut s, 24, &counts[..counts.len().min(12)]);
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
