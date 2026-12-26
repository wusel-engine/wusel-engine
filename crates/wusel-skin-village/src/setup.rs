// SPDX-License-Identifier: GPL-3.0-or-later
//! The pages with which the program puts itself on a computer (`setup`) and a newer version in its place
//! (`update`): above, the settlers put up
//! its name; below, on paper, what one can do, as cards with a picture each, the games that were
//! found, and one large button. While it is being done the name goes up letter by letter, and a
//! carrier lays plank after plank. The scene gets what the words leave, so in a small window or
//! with large letters there is little or nothing of it.

use crate::{
    measure::*,
    pieces::whole,
};
use wusel_ui::{
    draw::Pic,
    node::*,
    page::*,
    points::{Letters, Points},
    screen::Room,
    skin,
    theme::{Plate, Role, Theme},
};

/// The building site with the name, and before there was one.
const SITE: &str = "village.setup-site";
const PLACE: &str = "village.setup-place";
/// Behind the paper.
pub const GROUND: &str = "village.setup-ground";
const WALKER: &str = "village.setup-walk";
/// The heads of the games, below them the same in stone.
const HEADS: &str = "village.setup-games";

/// Width by height of the scene.
const SHAPE: f32 = 1920.0 / 800.0;
/// The middle of the letters, from top to bottom.
const NAME: f32 = 0.70;
/// How high the letters are with what stands on them.
const LETTERS: f32 = 0.34;
/// Where each letter ends, from left to right.
const ENDS: [f32; 11] = [0.176, 0.2437, 0.304, 0.3667, 0.4688, 0.540, 0.618, 0.6854, 0.728, 0.8125, 1.0];

/// What is on each card.
const WAYS: [(&str, &str); 4] = [
    ("setup-install", "village.setup-install"),
    ("setup-portable", "village.setup-portable"),
    ("setup-update", "village.setup-update"),
    ("setup-remove", "village.setup-remove"),
];
const GAMES: [&str; 5] = ["setup-game:s1", "setup-game:s2", "setup-game:s3", "setup-game:s4", "setup-game:wl"];

/// Beside the paper, and around what is on it.
const SIDE: f32 = 18.0;
const PAD: (f32, f32) = (34.0, 30.0);
/// The paper lies over the lower edge of the scene.
const OVER: f32 = 22.0;
const GAP: f32 = 14.0;
/// So much a bar beside something that can be moved takes of its width.
const BAR: f32 = 24.0;

/// The pictures of a page, to have them before it is shown.
pub fn first(page: &Page) -> Vec<String> {
    let under_way = page.part("main").is_none() && page.part("rules").is_none();
    let ways = WAYS.into_iter().filter(|w| items(page, "main").iter().any(|i| i.id == id(w.0))).map(|w| w.1);
    let heads = Some(HEADS).filter(|_| !page.aside.is_empty());
    [SITE, GROUND].into_iter().chain([PLACE, WALKER].into_iter().filter(|_| under_way)).chain(ways).chain(heads).map(String::from).collect()
}

fn items<'a>(page: &'a Page, slot: &str) -> &'a [Item] {
    if let Some(Body::Items(l)) = page.part(slot) { &l.items } else { &[] }
}

fn held(i: &Item, mut n: Node) -> Node {
    (n.key, n.hold, n.first, n.off) = (i.key, i.hold, i.first, i.locked);
    n.help(&i.help)
}

/// So much of the scene as there is room for. `built`: how much of the name stands.
fn scene(w: f32, h: f32, built: f32) -> Node {
    // (the picture fills its place: what is too much goes at the sides, or above and below)
    let (pw, ph) = ((w / h / SHAPE).min(1.0), (h / w * SHAPE).min(1.0));
    let (x, y) = ((1.0 - pw) / 2.0, (NAME - ph / 2.0).clamp(0.0, 1.0 - ph));
    let part = |pic: &str, share: f32| picture(pic, w * share, h).part(x, y, pw * share, ph).anchor(0.0, 0.0);
    // (the last letter is put up when everything is done)
    let letters = (built * ENDS.len() as f32) as usize;
    let mut all = Vec::new();
    if built < 1.0 {
        all.push(part(PLACE, 1.0));
    }
    if let Some(end) = letters.checked_sub(1).map(|n| ENDS[n.min(ENDS.len() - 1)]) {
        all.push(part(SITE, ((end - x) / pw).clamp(0.01, 1.0)));
    }
    stack(all).width(Len::Units(w)).height(Len::Units(h))
}

/// How much a text needs.
fn high(text: &str, w: f32) -> f32 {
    if text.is_empty() {
        return 0.0;
    }
    // (measured are thick letters: those of a plain text need 7 % less)
    text.split('\n').map(|l| f32::from(lines_of(l, 30.0, if l.contains('*') { w * 0.94 } else { w * 1.06 }).max(1)) * 37.5).sum()
}

/// A way to go: its picture above its name, or beside it, or none.
#[derive(Clone, Copy, PartialEq)]
enum Shows {
    Above(f32),
    Beside,
    Nothing,
}

/// A card that is narrower has no room for its words.
const NARROW: f32 = 250.0;

fn way_words(w: f32, shows: Shows) -> f32 {
    w - 30.0 - if shows == Shows::Beside { 118.0 + 22.0 } else { 0.0 }
}

fn way_h(i: &Item, w: f32, shows: Shows) -> f32 {
    let w = way_words(w, shows);
    let words = f32::from(lines_of(&i.name, 30.0, w).min(2)) * 34.0 + f32::from(lines_of(&i.note, 27.0, w).min(2)) * 33.0;
    words + 26.0 + match shows {
        Shows::Above(h) => h + 6.0,
        Shows::Beside => (84.0 - words).max(0.0),
        Shows::Nothing => 0.0,
    }
}

fn way(i: &Item, chosen: bool, shows: Shows, w: f32) -> Node {
    let mut words = vec![label(&i.name).lines(2), note(&i.note).lines(2)];
    if shows != Shows::Beside {
        words = words.into_iter().map(Node::centered).collect();
    }
    let words = column(words).gap(0.0).wide();
    let pic = WAYS.iter().find(|w| id(w.0) == i.id).map(|w| w.1);
    let inside = match (shows, pic) {
        (Shows::Above(h), Some(p)) => column(vec![whole(p, 1.0, h).wide(), words]).gap(6.0).align(Align::Stretch, Align::Center),
        (Shows::Beside, Some(p)) => row(vec![whole(p, 108.0, 72.0), words, space().width(Len::Units(12.0))]).gap(10.0).align(Align::Center, Align::Start),
        _ => column(vec![words]).align(Align::Stretch, Align::Center),
    };
    held(i, press(i.id, inside.fill()).plate(Plate::Card).pad(-4.0, -3.0).chosen(chosen).width(Len::Units(w)).tall())
}

/// What stands for a game where its whole name has no room.
const SHORT: [&str; 5] = ["I", "II", "III", "IV", "Widelands"];
/// A game's button without its words.
const GAME: f32 = 68.0 + 30.0 + 2.0 * 8.0 + 2.0 * 14.0;
/// Where not even the head and its mark have room side by side.
const TINY: f32 = 134.0;
/// Between two games.
const BESIDE: f32 = 10.0;

/// How much is said about the games: for all of them the same.
#[derive(Clone, Copy, PartialEq)]
enum Says {
    /// The name, and below it what is known about it.
    All,
    Name,
    Short,
}

/// The games side by side.
fn games_row(games: &[Item], w: f32, high: f32) -> Node {
    let many = games.len() as f32;
    let each = (w - BESIDE * (many - 1.0)) / many;
    let fit = |s: &str, size: f32| wide(s, size) * 1.05 < each - GAME;
    let says = match () {
        _ if !games.iter().all(|i| fit(&i.name, 30.0)) => Says::Short,
        _ if !games.iter().all(|i| fit(&i.note, 27.0)) => Says::Name,
        _ => Says::All,
    };
    // (the last one has a longer name than a number)
    let last = each.max(wide(SHORT[4], 30.0) * 1.05 + GAME + 10.0);
    let first = (w - last) / (many - 1.0) - BESIDE;
    let (first, last) = if says == Says::Short && first - GAME > wide(SHORT[2], 40.0) * 1.05 { (first, last) } else { (each, each) };
    // (every tile and every gap is a whole number of pixels: the last one takes what they leave)
    let tile = |i: &Item| if i.id == id(GAMES[4]) { game(i, last, says).wide() } else { game(i, first, says) };
    let all = games.iter().map(tile).collect();
    row(all).gap(BESIDE).align(Align::Stretch, Align::Start).wide().height(Len::Units(high)).group()
}

/// A game: its head in colours if it is here, in stone if not. `w`: how wide it is.
fn game(i: &Item, w: f32, says: Says) -> Node {
    let there = matches!(i.sign, Some(Sign::Check | Sign::Cross));
    let n = GAMES.iter().position(|g| id(g) == i.id).unwrap_or(0);
    let head = whole(HEADS, 68.0, 68.0).part(n as f32 / 5.0, if there { 0.0 } else { 0.5 }, 0.2, 0.5);
    let mark = i.sign.map(|s| if s == Sign::Check { sign(s, 30.0).tone(Tone::Good) } else { sign(s, 26.0) });
    let name = match says {
        Says::Short if n < 4 => label(SHORT[n]).role(Role::Head),
        Says::Short => label(SHORT[n]),
        _ => label(&i.name),
    };
    let words = says != Says::Short || wide(SHORT[n], if n < 4 { 40.0 } else { 30.0 }) * 1.05 < w - GAME;
    let inside = if words {
        let mut names = vec![name.brief()];
        if says == Says::All {
            let said = note(&i.note).whole();
            names.push(if i.sign == Some(Sign::Cross) { said.tone(Tone::Warn) } else { said });
        }
        row([head, column(names).gap(0.0).wide()].into_iter().chain(mark).collect()).gap(8.0)
    } else if w < TINY {
        stack([head].into_iter().chain(mark.map(|m| m.anchor(1.0, 1.0))).collect()).width(Len::Units(76.0))
    } else {
        row([head].into_iter().chain(mark).collect()).gap(4.0)
    };
    let help = if says == Says::All { i.help.to_string() } else { format!("{}: {}. {}", i.name, i.note, i.help) };
    let n = press(i.id, inside.align(Align::Center, if words { Align::Start } else { Align::Center })).plate(Plate::Button).pad(-10.0, 0.0);
    held(i, n).help(&help).width(Len::Units(w)).tall()
}

/// The buttons at the lower edge: what can be done besides, a word about what somebody is at, and
/// the one that everybody is looking for.
fn foot(page: &Page, room: &Room, w: f32, high: f32) -> Node {
    let mut kids = Vec::new();
    // (on a phone held upright there is room for their words, but not for their signs, too)
    let all = || items(page, "act").iter().chain(items(page, "more"));
    let need = |i: &Item| if i.rank == Rank::Main { wide(&i.name, 40.0) + 48.0 + 58.0 } else { wide(&i.name, 30.0) + 48.0 + 38.0 } + 18.0;
    let signs = all().map(need).sum::<f32>() < w;
    let small = |i: &Item| {
        let mut all: Vec<Node> = i.sign.filter(|_| signs).map(|s| sign(s, 28.0)).into_iter().collect();
        all.push(label(&i.name));
        held(i, press(i.id, row(all).gap(10.0)).plate(Plate::Button).height(Len::Units(room.finger.max(72.0))))
    };
    let (first, more): (Vec<&Item>, Vec<&Item>) = items(page, "act").iter().partition(|i| i.rank == Rank::Main);
    kids.extend(items(page, "more").iter().chain(more).map(small));
    let told = matches!(page.part("help"), Some(Body::Explain(_))) && w > 1000.0;
    kids.push(if told { explain(3).wide() } else { space().wide() });
    for i in first {
        let mut all: Vec<Node> = i.sign.filter(|_| signs).map(|s| sign(s, 44.0)).into_iter().collect();
        all.push(label(&i.name).role(Role::Head));
        let inside = row(all).gap(14.0).align(Align::Center, Align::Center);
        kids.push(held(i, press(i.id, inside).plate(Plate::Main).least((w * 0.32).clamp(230.0, 400.0), high)));
    }
    row(kids).gap(18.0).align(Align::Center, Align::Start).height(Len::Units(high))
}

/// So much has room on the paper where there is no scene.
fn most(room: &Room) -> f32 {
    room.h - 2.0 * PAD.1 - 22.0
}

/// Everything on the paper, below as much of the scene as is left.
fn on_paper(room: &Room, inside: Node, high: f32, built: f32, centred: bool) -> Node {
    let (left, screen) = (room.h - high - 2.0 * PAD.1 - 12.0, room.screen);
    // (letters that are cut off are worse than none)
    let whole_name = screen.w / SHAPE * LETTERS;
    let scene_h = if left < whole_name.max(110.0) { 0.0 } else { left.min(screen.w / SHAPE).min(room.h * 0.62) };
    let paper = column(vec![inside.fill()]).plate(Plate::Bar);
    let paper = if centred && scene_h == 0.0 { paper.wide().height(Len::Units((high + 2.0 * PAD.1).min(room.h - 20.0))) } else { paper.fill() };
    let below = column(vec![paper]).fill().pad(0.0, 0.0).align(Align::Center, Align::Center);
    let top = if scene_h > 0.0 { scene_h - OVER } else { 6.0 };
    let below = Node { pad: wusel_ui::geom::Sides { left: SIDE, right: SIDE, top, bottom: 8.0 }, ..below };
    let mut all = Vec::new();
    if scene_h > 0.0 {
        let scene = scene(screen.w, scene_h, built);
        all.push(column(vec![scene]).align(Align::Center, Align::Start).fill());
    }
    all.push(below);
    stack(all).fill()
}

/// The plank that is being laid moves with the carrier. `away`: he takes them up instead.
fn planks(part: f32, w: f32, away: bool) -> Node {
    const PLANKS: usize = 14;
    const MAN: f32 = 96.0;
    let part = part.clamp(0.0, 1.0);
    let each = (w - 46.0) / PLANKS as f32;
    let done = part * PLANKS as f32;
    let plank = |n: usize| {
        let done = (done - n as f32).clamp(0.0, 1.0);
        let much = if away { 1.0 - done } else { done };
        let pic: Pic = format!("village.plank{}", n % 4).as_str().into();
        picture(pic, (each - 3.0) * much, 30.0).part(0.0, 0.0, 0.12 * much.max(0.02), 1.0)
    };
    let gone = space().width(Len::Units(if away { (part * (w - 46.0) - 3.0).max(0.0) } else { 0.0 }));
    let there = (0..PLANKS).filter(|n| if away { done < *n as f32 + 0.98 } else { done > *n as f32 }).map(plank);
    let all = [gone].into_iter().filter(|_| away).chain(there).collect();
    let bar = row(all).gap(3.0).align(Align::Center, Align::Start).plate(Plate::Field).width(Len::Units(w)).height(Len::Units(72.0));
    // (his feet stand where he is: a step is as wide as in the picture)
    let x = part * (w - MAN);
    let step = (x / 7.0) as usize % 12;
    let man = whole(WALKER, MAN, MAN).part(step as f32 / 12.0, 0.0, 1.0 / 12.0, 1.0);
    let man = row(vec![space().width(Len::Units(x)), man]).gap(0.0).align(Align::End, Align::Start).width(Len::Units(w)).height(Len::Units(MAN));
    stack(vec![man.anchor(0.0, 0.0), bar.anchor(0.0, 1.0)]).width(Len::Units(w)).height(Len::Units(MAN + 58.0))
}

/// The ways to go and the games below them, and how high everything is. `need`: what the rest needs.
fn choices(page: &Page, room: &Room, w: f32, mut need: f32) -> (Vec<Node>, f32) {
    let (games, ways) = (&page.aside, items(page, "main"));
    let mut kids = Vec::new();
    let games_h = if games.is_empty() { 0.0 } else { room.finger.max(86.0) };
    need += games_h + if games.is_empty() { 0.0 } else { GAP };
    let chosen = if let Some(Body::Items(l)) = page.part("main") { l.chosen } else { None };
    if !ways.is_empty() {
        let one = (w - GAP * (ways.len() - 1) as f32) / ways.len() as f32;
        // (where their names have no room side by side they stand one below the other)
        let list = ways.iter().any(|i| one < NARROW.max(word(&i.name, 30.0).max(word(&i.note, 27.0)) + 30.0));
        let one = if list { w } else { one };
        let high = |i: &Item, shows| way_h(i, one, shows).max(room.finger);
        let all = |shows| if list { ways.iter().map(|i| high(i, shows) + GAP).sum::<f32>() - GAP } else { ways.iter().map(|i| high(i, shows)).fold(0.0, f32::max) };
        // the scene is wanted, too: at least a third of the window
        let fits = |shows: &Shows| need + GAP + all(*shows) + 2.0 * PAD.1 + room.h * 0.30 < room.h;
        let beside = if one > 330.0 { Shows::Beside } else { Shows::Nothing };
        let above = [200.0, 180.0, 160.0, 140.0, 120.0, 100.0].map(Shows::Above).into_iter().filter(|_| !list);
        let shows = above.chain([beside]).find(fits).unwrap_or(beside);
        let ways_h = all(shows);
        need += ways_h + GAP;
        // (the last one takes what is left: every card and every gap is a whole number of pixels)
        let card = |n: usize, i| if n + 1 == ways.len() { way(i, chosen == Some(n), shows, one).wide() } else { way(i, chosen == Some(n), shows, one) };
        let cards = ways.iter().enumerate().map(|(n, i)| (i, card(n, i)));
        kids.push(if list {
            column(cards.map(|(i, c)| c.height(Len::Units(high(i, shows)))).collect()).gap(GAP).wide().group()
        } else {
            row(cards.map(|c| c.1).collect()).gap(GAP).align(Align::Stretch, Align::Start).wide().height(Len::Units(ways_h)).group()
        });
    }
    if !games.is_empty() {
        kids.push(games_row(games, w, games_h));
    }
    (kids, need)
}

pub fn arrange(page: &Page, room: &Room, theme: &Theme) -> Node {
    let w = room.w - 2.0 * SIDE - 2.0 * PAD.0;
    let (title, text) = match page.part("story") {
        Some(Body::Story { title, text, .. }) => (title.clone(), text.clone()),
        _ => (page.title.clone(), "".into()),
    };
    let act = items(page, "act");
    if page.id == id("update")
        && let Some((i, part)) = act.iter().find_map(|i| Some((i, i.progress?)))
    {
        return newest(page, room, theme, (i, part), (&title, &text));
    }
    if let Some((i, part)) = act.iter().find_map(|i| Some((i, i.progress?))) {
        let (bar, away) = (w.min(1100.0), i.sign == Some(Sign::Cross));
        let mut kids = vec![head(&title).centered().wide(), planks(part, bar, away).id(i.id)];
        let mut high = 46.0 + 154.0 + high(&text, w) + 2.0 * GAP;
        // (what is being done, where the title says something else)
        if i.name != title {
            let line = format!("{} · {}", i.name, i.note);
            high += self::high(&line, w) + GAP;
            kids.push(text_line(&line));
        }
        if !text.is_empty() {
            kids.push(text_line(&text));
        }
        // (the way past it, where there is one)
        if let Some(i) = act.iter().find(|i| i.progress.is_none()) {
            kids.push(past(i, room));
            high += room.finger.max(72.0) + GAP;
        }
        // (after the setup's there is another page, on which the last letter goes up)
        let built = if away { 0.95 - 0.95 * part } else { part * 0.95 };
        return on_paper(room, column(kids).gap(GAP).align(Align::Center, Align::Center), high, built, true);
    }

    let button = room.finger.max(if room.h < 620.0 { 80.0 } else { 96.0 });
    let most = most(room);
    // the title goes on two lines where it has to
    let title_h = f32::from(lines_of(&title, 40.0, w).min(2)) * 45.0;
    let mut story = vec![head(&title).lines(2)];
    story.extend((!text.is_empty()).then(|| rich(&text)));
    let mut kids = vec![column(story).gap(2.0).wide()];
    let mut need = title_h + high(&text, w) + 2.0 + button + GAP;
    let games = &page.aside;
    let ways = items(page, "main");

    if let Some(Body::Options(rules)) = page.part("rules") {
        kids = vec![scroll("setup-rules", column(kids.into_iter().chain(skin::entries(rules, room, w)).collect()).gap(6.0)).fill(), foot(page, room, w, button)];
        need += rules.len() as f32 * (room.finger.max(68.0) + 6.0) + 12.0;
        return on_paper(room, column(kids).gap(GAP), need.min(most), 1.0, false);
    }
    if ways.is_empty() && games.is_empty() {
        kids.push(foot(page, room, w, button));
        return on_paper(room, column(kids).gap(GAP).align(Align::Stretch, Align::Between), need, 0.0, true);
    }

    let (all, high) = choices(page, room, w, need);
    let foot = foot(page, room, w, button);
    // (whatever happens, the large button is to be seen)
    let kids = if high > most {
        // (what counts with the whole width would stick out beside the bar)
        kids.extend(choices(page, room, w - BAR, need).0);
        vec![scroll("setup-all", column(kids).gap(GAP)).fill(), foot]
    } else {
        kids.into_iter().chain(all).chain([foot]).collect()
    };
    let all = column(kids).gap(GAP).align(Align::Stretch, Align::Between);
    on_paper(room, all, high.min(most), 1.0, ways.is_empty())
}

/// The way past what is being done.
fn past(i: &Item, room: &Room) -> Node {
    let all = i.sign.map(|s| sign(s, 28.0)).into_iter().chain([label(&i.name)]).collect();
    held(i, press(i.id, row(all).gap(10.0)).plate(Plate::Button).height(Len::Units(room.finger.max(72.0))))
}

/// While a newer version is loaded: what it brings, as much of it as there is room for. Where the
/// building site would leave less than a few points of it there is none.
fn newest(page: &Page, room: &Room, theme: &Theme, (bar, part): (&Item, f32), (title, text): (&str, &str)) -> Node {
    /// About three points.
    const FEW: f32 = 250.0;
    let w = room.w - 2.0 * SIDE - 2.0 * PAD.0;
    let low = room.h < 760.0;
    let line = format!("{} · {}", bar.name, bar.note);
    let planks_h = if low { 24.0 } else { 154.0 };
    let line_h = f32::from(lines_of(&line, 30.0, w)) * 37.5;
    let taken = f32::from(lines_of(title, 40.0, w).min(2)) * 46.0 + line_h + planks_h + room.finger.max(72.0) + 4.0 * GAP;
    let whole_name = room.screen.w / SHAPE * LETTERS;
    let with_scene = room.h - 2.0 * PAD.1 - 12.0 - whole_name.max(110.0) - taken;
    let free = if with_scene >= FEW { with_scene } else { most(room) - taken };
    let points = Points::of(text, (w, free), &Letters::new(theme));
    let mut kids = vec![head(title).lines(2).centered().wide()];
    if !points.is_empty() {
        kids.push(points.node().width(Len::Units(points.wide)));
    }
    kids.push(label(&line).lines(2).centered().wide());
    let planks_w = w.min(1100.0);
    // (on a phone the words need the room of the carrier)
    kids.push(if low { progress(part).width(Len::Units(planks_w)).height(Len::Units(planks_h)).id(bar.id) } else { planks(part, planks_w, false).id(bar.id) });
    kids.extend(items(page, "act").iter().filter(|i| i.progress.is_none()).map(|i| past(i, room)));
    on_paper(room, column(kids).gap(GAP).align(Align::Center, Align::Center), taken + points.high, part, true)
}

fn text_line(s: &str) -> Node {
    rich(s).centered().wide()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_name_goes_up_letter_by_letter() {
        assert!(ENDS.windows(2).all(|e| e[0] < e[1]));
        let layers = |built| scene(1400.0, 330.0, built).kids.len();
        assert_eq!((layers(0.0), layers(0.05), layers(0.1), layers(0.9), layers(1.0)), (1, 1, 2, 2, 1));
    }
}
