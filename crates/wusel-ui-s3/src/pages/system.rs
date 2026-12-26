//! Pages behind the buttons at the edges of the panel: messages, players and
//! chat, the game menu, settings, letters and the small map of small views.

use super::{Ctx, Page, house::question};
use crate::{
    game::{Action, Color, Hearers, MapShow, Message, Setting, Words},
    geom::rect,
    item::{Act, Item, Kind, button, text, title, visible_rows, words},
    layout::{PAGE, Sheet},
    look::{Look, fill},
    paint::{GOLD, GREY},
    words::{Language, Word},
};
use wusel_formats_s3::contents::ui;

pub fn words_of(look: &Look, words: &Words) -> String {
    match words {
        Words::Game(n, values) => fill(look.texts.game(*n), values),
        Words::Plain(text) => text.clone(),
    }
}

pub fn message(cx: &Ctx) -> Sheet {
    let mut s = Sheet::new("");
    let all = cx.game.messages();
    let at = cx.state.message.and_then(|id| all.iter().position(|m| m.id == id));
    let Some(at) = at else {
        s.group(4, 40, 149, 60).add(title(rect(0, 0, 149, 60), cx.word(Word::NoMessages)).wrap());
        return s;
    };
    let m: &Message = &all[at];
    let place = if cx.small { rect(0, 0, 230, 108) } else { rect(0, 0, 151, 176) };
    s.group(3, 36, place.w, place.h).add(title(place, words_of(cx.look, &m.text)).wrap());
    if cx.options.old_messages && all.len() > 1 {
        let g = s.group(20, 216, 117, 24);
        for (x, pic, to, tip) in [(0, 225, at.checked_sub(1), 77), (93, 228, Some(at + 1), 78)] {
            let to = to.and_then(|i| all.get(i)).map(|m| m.id);
            let act = Act::Message(to.unwrap_or(m.id));
            g.add(button(rect(x, 0, 24, 24), cx.gui(pic), cx.look.texts.menu(tip), act).off_if(to.is_none()));
        }
        g.add(text(rect(26, 2, 65, 20), format!("{}/{}", at + 1, all.len())));
    }
    let g = s.group(66, 250, 24, 24);
    g.add(button(rect(0, 0, 24, 24), cx.gui(225), cx.look.texts.menu(252), Act::Return));
    s
}

/// What the match asks, and the answers below it.
pub fn asked(cx: &Ctx) -> Sheet {
    let Some(a) = cx.game.asked() else { return Sheet::new("") };
    let mut s = Sheet::new(&a.who);
    let (step, count) = (29, a.answers.len() as i32);
    let time = if a.left.is_some() { 20 } else { 0 };
    let high = PAGE.1 - 28 - step * count - time - 4;
    s.group(4, 28, 149, high).add(text(rect(0, 0, 149, high), a.text).wrap());
    if let Some(left) = a.left {
        s.group(4, 28 + high, 149, time).add(text(rect(0, 0, 149, time), crate::ui::time(left)).color(GOLD));
    }
    for (n, label) in a.answers.iter().enumerate() {
        let act = Act::Game(Action::Answer { question: a.id, choice: n as u8 });
        s.group(6, PAGE.1 - step * (count - n as i32), 144, 27).add(words(rect(0, 0, 144, 27), label, act));
    }
    s
}

pub fn players(cx: &Ctx) -> Sheet {
    let mut s = Sheet::new(cx.t(255));
    let hears = cx.game.settings().hears;
    let on = |on: bool| cx.pic(if on { ui::CHAT.normal } else { ui::CHAT.active });
    let choices = [(Hearers::All, 256), (Hearers::Allies, 257), (Hearers::Marked, 258)];
    for (i, (who, label)) in choices.into_iter().enumerate() {
        let g = s.group(4, 24 + 27 * i as i32, 149, 24);
        let act = Act::Game(Action::SetHearers(who));
        g.add(button(rect(0, 0, 24, 24), on(hears == who), cx.t(145), act));
        g.add(text(rect(28, 0, 121, 24), cx.t(label)).left());
    }
    s.group(6, 106, 144, 26).add(words(rect(0, 0, 144, 26), cx.look.texts.menu(247), Act::Write));
    let me = cx.game.me();
    let others: Vec<_> = cx.game.players().into_iter().filter(|p| p.number != me).collect();
    let rows = if others.len() > 6 { 5 } else { 6 };
    let first = cx.state.first.min(others.len().saturating_sub(1) / rows * rows);
    for (i, p) in others.iter().skip(first).take(rows).enumerate() {
        let g = s.group(4, 136 + 25 * i as i32, 149, 24);
        let hears = match hears {
            Hearers::All => true,
            Hearers::Allies => p.ally,
            Hearers::Marked => p.hears,
        };
        let act = Act::Game(Action::SetHears { player: p.number, on: !hears });
        // Computers do not read.
        g.add(button(rect(0, 0, 24, 24), on(hears && p.human && !p.gone), cx.t(146), act).off_if(!p.human || p.gone));
        let name = text(rect(28, 3, 94, 18), &p.name).left();
        g.add(if p.gone { name.color(GREY) } else { name.color(readable(p.color)) });
        if cx.options.diplomacy && !p.gone {
            let act = Act::Game(Action::SetAlly { player: p.number, on: !p.ally });
            // Swords for enemies, a hand for allies.
            let tip = cx.word(if p.ally { Word::EndAlliance } else { Word::OfferAlliance });
            let pic = if p.ally { cx.gui(216) } else { cx.good_pic(crate::game::Good::Sword) };
            g.add(button(rect(125, 0, 24, 24), pic, tip, act).dot(if p.offers { cx.dot(true) } else { None }));
        }
    }
    if others.len() > rows {
        let g = s.group(20, 263, 117, 24);
        let pages = others.len().div_ceil(rows);
        let page = first / rows;
        let menu = |n| cx.look.texts.menu(n);
        let back = Act::First(first.saturating_sub(rows));
        g.add(button(rect(0, 0, 24, 24), cx.gui(225), menu(77), back).off_if(page == 0));
        g.add(text(rect(26, 2, 65, 20), format!("{}/{pages}", page + 1)));
        let next = Act::First(first + rows);
        g.add(button(rect(93, 0, 24, 24), cx.gui(228), menu(78), next).off_if(page + 1 == pages));
    }
    s
}

/// Players' colours that are too dark for the dark cloth are drawn lighter: blue needs more of it
/// than red, which looks brighter to people.
pub fn readable(c: Color) -> Color {
    lighter(c, 0.22)
}

/// The colour, mixed with white until it is as light as `least` (0 to 1).
pub fn lighter(c: Color, least: f32) -> Color {
    let light = |c: Color| {
        let part = |v: u8| (v as f32 / 255.0).powf(2.2);
        0.2126 * part(c[0]) + 0.7152 * part(c[1]) + 0.0722 * part(c[2])
    };
    let mixed = (0..=20u32).map(|white| c.map(|v| (v as u32 + (255 - v as u32) * white / 20) as u8));
    mixed.into_iter().find(|c| light(*c) >= least).unwrap_or(c)
}

pub fn system(cx: &Ctx) -> Sheet {
    let mut s = Sheet::new("");
    let status = cx.game.status();
    let theirs = |load| Act::Game(Action::Saves { load });
    let saved = match cx.options.client_saves {
        true => theirs(false),
        false => Act::All(vec![Act::Game(Action::Save(None)), Act::Close]),
    };
    let mut all = vec![(cx.t(259), saved, !status.can_save)];
    if cx.options.full_menu {
        let load = if cx.options.client_saves { theirs(true) } else { Act::Show(Page::Saves) };
        all.push((cx.look.texts.menu(213), load, false));
        all.push((cx.word(Word::Settings), Act::Show(Page::Settings), false));
    }
    if cx.options.statistics {
        all.push((cx.word(Word::Statistics), Act::Show(Page::Standing), false));
    }
    if cx.options.look_switch {
        all.push((cx.word(Word::OtherPictures), Act::Game(Action::SwitchLook), false));
    }
    if cx.options.all_settings || cx.touch && cx.options.touch_settings {
        all.push((cx.word(Word::AllSettings), Act::Game(Action::AllSettings), false));
    }
    // (on a small screen everything is on one page only without it, and the help leads there)
    if cx.options.chains && !(cx.small && cx.options.help) {
        all.push((cx.word(Word::Chains), Act::Game(Action::Chains(None)), false));
    }
    // (its own window tells the same)
    if cx.options.standing && !cx.options.statistics {
        all.push((cx.word(Word::Standing), Act::Game(Action::Standing), false));
    }
    if status.tries {
        all.push((cx.word(Word::Simulation), Act::All(vec![Act::Game(Action::TryThings), Act::Close]), false));
    }
    if cx.options.report {
        // (without this page in the picture)
        all.push((cx.word(Word::Report), Act::All(vec![Act::Close, Act::Game(Action::Report)]), false));
    }
    // (there is a key for it, too)
    if cx.touch && cx.options.touch_settings && status.alone {
        all.push((cx.word(Word::SkipMinute), Act::All(vec![Act::Game(Action::SkipMinute), Act::Close]), false));
    }
    if cx.small {
        all.push((cx.t(144), Act::Show(Page::Players), false));
    }
    let leave = if cx.options.client_asks { Act::Game(Action::AskToLeave) } else { Act::Show(Page::Quit) };
    all.push((cx.t(260), leave, false));
    if all.len() == 2 && !cx.small {
        // The original's page: two lines, the first where other pages have their title.
        for ((label, act, off), y) in all.into_iter().zip([0, 260]) {
            s.group(0, y, 157, 18).add(words(rect(0, 0, 157, 18), label, act).plain().off_if(off));
        }
        return s;
    }
    // (closer together if they would not fit)
    let step = ((PAGE.1 - 4 - 32 - 30) / (all.len() as i32 - 1)).min(40);
    // (on a small screen the groups find their places themselves)
    let high = if cx.small { 32 } else { 32.min(step - 1) };
    for (i, (label, act, off)) in all.into_iter().enumerate() {
        let g = s.group(6, 30 + step * i as i32, 144, high);
        g.add(words(rect(0, 0, 144, high), label, act).off_if(off));
    }
    s
}

pub fn quit(cx: &Ctx) -> Sheet {
    let mut s = Sheet::new("");
    question(cx, &mut s, [99, 260], cx.t(262), Act::Game(Action::Quit));
    s
}

pub fn saves(cx: &Ctx) -> Sheet {
    let mut s = Sheet::new(cx.look.texts.menu(213));
    let saves = cx.game.saves();
    let picked = cx.state.row.min(saves.len().saturating_sub(1));
    let wide = if cx.small { 260 } else { 151 };
    let at = rect(0, 0, wide, if cx.small { 130 } else { 216 });
    let rows: Vec<_> = saves.iter().map(|s| (s.name.clone(), format!("{} {}", s.date, s.map))).collect();
    let seen = visible_rows(cx.look, cx.size, cx.size.rect(at));
    // The chosen row is always seen.
    let first = cx.state.first.min(rows.len().saturating_sub(seen)).max((picked + 1).saturating_sub(seen)).min(picked);
    let empty = rows.is_empty();
    s.group(3, 24, at.w, at.h).add(Item::new(at, Kind::List { rows, first, picked }));
    let load = saves.get(picked).map_or(Act::Nothing, |s| Act::Game(Action::Load(s.name.clone())));
    let g = s.group(6, 250, 144, 32);
    g.add(words(rect(0, 0, 144, 32), cx.look.texts.menu(213), load).off_if(empty));
    s
}

pub fn settings(cx: &Ctx) -> Sheet {
    let mut s = Sheet::new(cx.word(Word::Settings));
    let now = cx.game.settings();
    let bars = [
        (cx.word(Word::Effects), Setting::Effects, now.effects),
        (cx.word(Word::Music), Setting::Music, now.music),
        (cx.look.texts.setting(18), Setting::ScrollSpeed, now.scroll_speed),
    ];
    for (i, (label, setting, value)) in bars.into_iter().enumerate() {
        let g = s.group(6, 28 + 46 * i as i32, 144, 40);
        g.add(text(rect(-4, 0, 152, 18), label));
        let value = cx.now(setting, value as u16);
        g.add(Item::new(rect(20, 21, 72, 16), Kind::Bar { value: value as u8, setting }).tip(label));
        g.add(text(rect(96, 20, 44, 18), format!("{value}%")).left());
    }
    let g = s.group(6, 166, 144, 44);
    g.add(text(rect(0, 0, 144, 18), cx.look.texts.setting(41)));
    let level = cx.now(Setting::Messages, now.messages as u16);
    for (x, pic, by) in [(24, 228, -1), (96, 225, 1)] {
        let tip = cx.look.texts.setting(41);
        g.add(cx.set(rect(x, 19, 24, 24), pic, 0, Setting::Messages, level, level as i32 + by).tip(tip));
    }
    g.add(text(rect(52, 22, 40, 18), level.to_string()).number(Setting::Messages, level));
    let g = s.group(6, 216, 144, 56);
    g.add(text(rect(0, 0, 144, 18), cx.word(Word::EdgeScroll)));
    let label = cx.word(if now.edge_scroll { Word::On } else { Word::Off });
    let act = Act::Game(Action::SetEdgeScroll(!now.edge_scroll));
    g.add(words(rect(36, 21, 72, 32), label, act).tip(cx.word(Word::EdgeScroll)));
    s
}

/// Letters for those who have no keyboard, with what they need in their
/// language.
pub fn letters(cx: &Ctx) -> Sheet {
    let mut s = Sheet::new(cx.word(Word::Letters));
    let (wide, count, step, high) = if cx.small { (172, 7, 25, 24) } else { (157, 6, 26, 22) };
    s.group(0, 24, wide, 24).add(Item::new(rect(0, 0, wide, 24), Kind::Edit { text: cx.state.text.clone() }));
    let more = match cx.look.language {
        Language::German => "ÄÖÜß",
        Language::French => "ÉÈÀÇ",
        Language::Italian => "ÀÈÌÒ",
        Language::Spanish => "ÑÁÉÍ",
        Language::Polish => "ĄĆĘŁŃÓŚŹŻ",
        _ => "",
    };
    let all: Vec<char> = "ABCDEFGHIJKLMNOPQRSTUVWXYZ".chars().chain(more.chars()).chain("0123456789.,!?-:".chars()).collect();
    // A sentence begins with a large letter.
    let text = cx.state.text.trim_end();
    let large = text.is_empty() || text.ends_with(['.', '!', '?']);
    for (r, row) in all.chunks(count).enumerate() {
        let g = s.group(0, 50 + high * r as i32, wide, high);
        for (i, &c) in row.iter().enumerate() {
            let typed = if large { c } else { c.to_lowercase().next().unwrap_or(c) };
            let at = rect(step * i as i32, 0, step - 2, high);
            g.add(words(at, &typed.to_string(), Act::Letter(typed)).plain());
        }
    }
    let g = s.group(0, 252, wide, 28);
    g.add(words(rect(0, 0, 56, 28), "_", Act::Letter(' ')));
    g.add(button(rect(62, 2, 24, 24), cx.gui(366), cx.look.texts.menu(80), Act::Erase).off_if(cx.state.text.is_empty()));
    let send = words(rect(92, 0, wide - 92, 28), cx.look.texts.menu(81), Act::Send);
    g.add(send.off_if(cx.state.text.trim().is_empty()));
    s
}

/// The small map in a window of its own.
pub fn map(cx: &Ctx) -> Sheet {
    let mut s = Sheet::new(cx.word(Word::Map));
    s.group(0, 0, 240, 160).add(Item::new(rect(0, 0, 240, 160), Kind::Map));
    s
}

/// The buttons beside the small map: picture, what it is for, act.
pub fn map_buttons(show: MapShow) -> [(wusel_formats_s3::contents::PictureRef, Word, Act); 3] {
    use crate::game::{Dots, Land};
    let land = ui::MINIMAP_LAND[match show.land {
        Land::Landscape => 2,
        Land::Players => 1,
        Land::Simple => 0,
    }];
    let settlers = ui::MINIMAP_SETTLERS[match show.settlers {
        Dots::None => 0,
        Dots::Soldiers => 2,
        Dots::All => 1,
    }];
    let b = ui::MINIMAP_BUILDINGS;
    let buildings = if show.buildings { b.active } else { b.normal };
    [
        (land, Word::MapLand, Act::MapLand),
        (settlers, Word::MapSettlers, Act::MapSettlers),
        (buildings, Word::MapBuildings, Act::MapBuildings),
    ]
}
