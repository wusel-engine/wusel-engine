// Ported from JSettlers (https://github.com/paulwedeck/settlers-remake), commit 6ad8c4230a4a
// Copyright (c) 2015 - 2018
// The original is under the MIT License, see NOTICE.md.

//! Pages about settlers: how many there are, what they work, and soldiers.

use super::Ctx;
use crate::{
    game::{Action, Army, Good, People, Reach, Setting, Settler},
    geom::rect,
    item::{Act, Item, Kind, button, text, title, words},
    kinds::Arm,
    layout::Sheet,
    look::Font,
    words::Word,
};
use wusel_formats_s3::contents::ui;

/// For soldiers that do not exist.
const DIM: crate::game::Color = [140, 140, 140];

pub fn population(cx: &Ctx) -> Sheet {
    let mut s = Sheet::new(cx.t(251));
    let beds = cx.game.beds();
    let g = s.group(5, 23, 146, 38);
    let pic = |x, pic, tip: &str| Item::new(rect(x, 0, 24, 24), Kind::Pic { pic }).tip(tip);
    let number = |x, y, n: u32| text(rect(x, y, 34, 13), n.to_string());
    let names = cx.options.goods_names;
    g.add(pic(10, cx.gui(393), if names { cx.word(Word::Beds) } else { "" }));
    g.add(number(5, 22, beds.beds));
    g.add(pic(42, cx.gui(126), if names { cx.word(Word::Civilians) } else { "" }));
    g.add(number(36, 22, beds.civilians));
    // The sum, with an arrow to both of its parts.
    g.add(number(72, 2, beds.civilians + beds.soldiers));
    g.add(Item::new(rect(78, 18, 24, 14), Kind::Pic { pic: cx.gui(3) }));
    g.add(pic(114, cx.good_pic(Good::Sword), if names { cx.t(242) } else { "" }));
    g.add(number(109, 22, beds.soldiers));
    use Settler::*;
    let rows = [[Bearer, Digger, Bricklayer, Smith], [SwordsmanL1, BowmanL1, PikemanL1, Mage], [Geologist, Thief, Pioneer, Donkey]];
    for (r, row) in rows.into_iter().enumerate() {
        let g = s.group(3, 75 + 72 * r as i32, 153, 64);
        for (i, kind) in row.into_iter().enumerate() {
            let x = 40 * i as i32;
            let count = match Arm::of(kind) {
                Some((arm, _)) => (0..3).map(|l| cx.game.settlers(arm.soldier(l))).sum(),
                // Everybody with another occupation.
                None if kind == Smith => {
                    let known = [Bearer, Digger, Bricklayer, Mage, Geologist, Thief, Pioneer];
                    beds.civilians.saturating_sub(known.iter().map(|k| cx.game.settlers(*k)).sum())
                }
                None => cx.game.settlers(kind),
            };
            let tip = if names && kind == Smith { cx.word(Word::OtherJobs) } else { "" };
            let pic = cx.settler_pic(kind, cx.game.people());
            g.add(Item::new(rect(x, 0, 32, 48), Kind::Pic { pic }).tip(tip));
            g.add(text(rect(x - 3, 50, 36, 14), count.to_string()));
        }
    }
    s
}

/// Who carries, digs and builds, and specialists.
pub fn jobs(cx: &Ctx) -> Sheet {
    let mut s = Sheet::new(cx.t(238));
    let women = cx.game.people() == People::Amazon && cx.game.guest().is_none();
    let p = cx.game.professions();
    let rows = [
        (Setting::Carriers, p.carriers, 239, 103),
        (Setting::Diggers, p.diggers, 240, 104),
        (Setting::Builders, p.builders, 241, 105),
    ];
    for (i, (setting, value, line, tip)) in rows.into_iter().enumerate() {
        let g = s.group(6, 31 + 32 * i as i32, if cx.small { 178 } else { 150 }, 24);
        let value = cx.now(setting, value as u16);
        cx.arrows(&mut g.items, (0, 0), cx.t(if women { tip + 280 } else { tip }), setting, value, 5);
        let at = if cx.small { rect(54, 2, 124, 20) } else { rect(25, 0, 125, 20) };
        g.add(title(at, cx.filled(line, value as u32)).left().number(setting, value));
    }
    s.group(0, 127, 157, 20).add(title(rect(0, 0, 157, 20), cx.t(248)));
    // Kind, texts for selecting, texts for more of them.
    let kinds = [
        (Settler::Geologist, Some(0), 121),
        (Settler::Pioneer, Some(2), 125),
        (Settler::Thief, Some(1), 123),
        (Settler::Bearer, None, 127),
    ];
    for (i, (kind, select, more)) in kinds.into_iter().enumerate() {
        let (column, row) = (i as i32 % 2, i as i32 / 2);
        let g = s.group(3 + 80 * column, 159 + 56 * row, if cx.small { 170 } else { 66 }, 48);
        let icon = if cx.small { rect(0, 0, 32, 48) } else { rect(16, 0, 32, 48) };
        g.add(Item::new(icon, Kind::Pic { pic: cx.settler_pic(kind, cx.game.people()) }));
        for (n, reach) in [Reach::All, Reach::Visible, Reach::One].into_iter().enumerate() {
            let Some(select) = select else { continue };
            let y = n as i32;
            let at = if cx.small { rect(36 + 26 * y, 12, 24, 24) } else { rect(0, 16 * y, 16, 16) };
            let tip = [178, 184, 187][n] + select;
            let tip = if women { tip + if n == 0 { 211 } else { 208 } } else { tip };
            let act = Act::Game(Action::SelectKind { kind, reach });
            g.add(button(at, cx.gui(432 + 3 * n as u16), cx.t(tip), act));
        }
        let (from, to) = match kind {
            Settler::Bearer => (Settler::Pioneer, Settler::Bearer),
            kind => (Settler::Bearer, kind),
        };
        let more = if women { more + 254 } else { more };
        for (n, (count, pic, tip)) in [(5, 219, more), (1, 225, more + 1)].into_iter().enumerate() {
            let n = n as i32;
            let at = if cx.small { rect(118 + 26 * n, 12, 24, 24) } else { rect(48, 24 * n, 24, 24) };
            let act = Act::Game(Action::Convert { from, to, count });
            g.add(button(at, cx.gui(pic), cx.t(tip), act));
        }
    }
    s
}

/// Promotion and recruitment.
pub fn army(cx: &Ctx) -> Sheet {
    let mut s = Sheet::new(cx.t(242));
    let a = cx.game.army();
    let women = cx.game.people() == People::Amazon && cx.game.guest().is_none();
    let g = s.group(0, 27, 157, 52);
    let offensive = cx.filled(271, a.offensive as u32);
    g.add(match cx.options.ranks {
        true => words(rect(4, 0, 149, 24), &offensive, Act::Ranks).tip(cx.word(Word::Ranks)),
        false => title(rect(0, 0, 157, 20), offensive),
    });
    let wide = if a.promoting.is_some() { 117 } else { 148 };
    g.add(text(rect(6, 28, wide, 24), cx.filled(272, a.promotion as u32)).left());
    if a.promoting.is_some() {
        let act = Act::Game(Action::CancelPromotion);
        g.add(button(rect(125, 28, 24, 24), cx.gui(366), cx.t(172), act));
    }
    let g = s.group(7, 83, 144, 32);
    for (i, arm) in Arm::ALL.into_iter().enumerate() {
        let level = a.levels[i] as usize;
        // in the original there is nothing left of an arm that cannot get better
        let Some(pics) = [ui::PROMOTE_SWORDSMEN, ui::PROMOTE_BOWMEN, ui::PROMOTE_PIKEMEN][i].get(level) else { continue };
        let can = a.can_promote[i] && a.promoting.is_none();
        let pic = cx.pic(if can || a.promoting == Some(arm) { pics.active } else { pics.normal });
        let tip = cx.arm_tip(arm, [169, 170, 171][i] + if women { 217 } else { 0 });
        let act = if can { Act::Game(Action::Promote(arm)) } else { Act::Nothing };
        g.add(button(rect(48 * i as i32, 0, 48, 32), pic, tip, act));
    }
    if cx.options.ranks && cx.state.ranks {
        ranks(cx, &a, &mut s);
        return s;
    }
    s.group(0, 127, 157, 20).column().add(title(rect(0, 0, 157, 20), cx.t(247)));
    for (i, arm) in Arm::ALL.into_iter().enumerate() {
        let g = s.group(7, 159 + 32 * i as i32, if cx.small { 178 } else { 146 }, 24);
        let setting = Setting::Recruit(arm);
        let now = cx.now(setting, a.ordered[i] as u16);
        g.add(Item::new(rect(0, 0, 24, 24), Kind::Pic { pic: cx.good_pic(arm.weapon()) }).tip(cx.good_tip(arm.weapon())));
        g.add(text(rect(if cx.small { 25 } else { 21 }, 4, 28, 16), a.weapons[i].to_string()));
        let steps = [(5, 6, 219), (1, 12, 225), (-1, 15, 228), (-5, 9, 222)];
        for (n, (by, narrow, wide)) in steps.into_iter().enumerate() {
            let tip = if by > 0 { 106 } else { 109 } + i as u16;
            let (at, pic) = if cx.small {
                (rect([54, 80, 128, 154][n], 0, 24, 24), wide)
            } else {
                (rect([55, 72, 112, 128][n], 0, 16, 24), narrow)
            };
            // (bright also where there is nothing to take away)
            g.add(cx.set(at, pic, tip, setting, now, now as i32 + by).tip(cx.arm_tip(arm, tip)).off_if(false));
        }
        let at = if cx.small { rect(105, 4, 22, 16) } else { rect(89, 4, 22, 16) };
        g.add(text(at, now.to_string()).number(setting, now));
    }
    let g = s.group(7, 239, 150, 48);
    g.add(Item::new(rect(0, 0, 32, 48), Kind::Pic { pic: cx.settler_pic(Settler::Bearer, cx.game.people()) }));
    g.add(text(rect(23, 18, 26, 16), a.free.to_string()));
    let act = Act::Game(Action::RecruitAutomatically(!a.automatic));
    g.add(words(rect(50, 14, 88, 24), cx.t(if a.automatic { 243 } else { 244 }), act).plain());
    s
}

/// How many soldiers of each arm and level there are, and how strong they are.
fn ranks(cx: &Ctx, a: &Army, s: &mut Sheet) {
    s.group(0, 125, 157, 20).column().add(title(rect(0, 0, 157, 20), cx.word(Word::Ranks)));
    let help = cx.word(Word::RanksHelp);
    let at = |level: usize| 31 + 41 * level as i32;
    let g = s.group(0, 146, 157, 14);
    for (level, name) in ["I", "II", "III"].into_iter().enumerate() {
        g.add(text(rect(at(level), 0, 41, 14), name));
    }
    for (i, arm) in Arm::ALL.into_iter().enumerate() {
        let g = s.group(0, 161 + 30 * i as i32, 157, 28);
        g.add(Item::new(rect(6, 2, 24, 24), Kind::Pic { pic: cx.good_pic(arm.weapon()) }).tip(cx.good_tip(arm.weapon())));
        for (level, troop) in a.troops[i].iter().enumerate() {
            let dim = |item: Item| if troop.count == 0 { item.color(DIM) } else { item };
            g.add(dim(text(rect(at(level), 0, 41, 14), troop.count.to_string())).tip(help));
            let strength = format!("{}/{}", troop.hit, troop.health);
            g.add(dim(text(rect(at(level), 15, 41, 13), strength).font(Font::Small)).tip(help));
        }
    }
    s.group(6, 251, 146, 36).add(text(rect(0, 0, 146, 36), cx.word(Word::RanksBelow)).font(Font::Small).wrap());
}

/// The miracles a priest can do, and how far the manna goes for each.
pub fn priest(cx: &Ctx) -> Sheet {
    use super::Mode;
    use crate::kinds::Miracle;
    let mut s = Sheet::new(cx.t(267));
    for (i, miracle) in Miracle::all(cx.game.people(), cx.game.guest()).enumerate() {
        let g = s.group(8, 24 + 32 * i as i32, 146, 32);
        let percent = cx.game.manna(miracle).min(100);
        let mode = Mode::Miracle(miracle);
        let chosen = cx.state.mode == Some(mode);
        let act = match () {
            _ if chosen => Act::NoMode,
            _ if percent == 100 => Act::Mode(mode),
            _ => Act::Nothing,
        };
        let name = miracle.own_name(cx.look.language).unwrap_or(cx.t(miracle.text()));
        g.add(button(rect(7, 0, 48, 32), cx.miracle_pic(miracle), name, act).dark_if(chosen));
        g.add(Item::new(rect(59, 7, 85, 17), Kind::Meter { percent }).tip(name));
    }
    s
}
