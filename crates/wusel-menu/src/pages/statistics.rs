// SPDX-License-Identifier: GPL-3.0-or-later

//! How everybody does or did in a match. All that is counted stands in groups, one number below the
//! other with a column for each player, and beside them is the course of the number somebody chose.
//! Whoever points at the curves reads in the table what everybody had then. Where there is no room
//! for both, one press leads from one to the other.

use crate::{
    menu::{Menu, color},
    out::Out,
    words::plain,
    world::*,
};
use std::{cell::Cell, ops::Range, rc::Rc};
use wusel_input::action::Action;
use wusel_ui::{
    draw::Color,
    node::{self, Align, Chart, Curve, Id, Len, Node, Sign, Tone, column, disc, hollow, icon_button, label, note, number, press, row, space},
    page::*,
    screen::Room,
    theme::Plate,
    ui::{Event, Grip, Ui, What},
};

/// More curves than this at once are a tangle: of a crowd the leading ones are shown.
const CURVES: usize = 8;
/// The curves and the table have room beside each other: so wide and so high, in units.
const BESIDE: (f32, f32) = (1080.0, 320.0);
/// The names of the numbers, in units …
const NAMES: f32 = 250.0;
/// … and one player: at least, and at most.
const PLAYER: (f32, f32) = (112.0, 150.0);
/// Curves narrower than this have no room for words at the moment when it was decided.
const WORDS: f32 = 600.0;
/// What a mission tells at its end is at most so high, where there is little room and else. The rest can be scrolled to.
pub(crate) const SAID: (f32, f32) = (64.0, 128.0);
/// Behind the line of the number whose curves are shown, on light paper and on dark wood.
const CHOSEN: Color = [160, 125, 45, 80];
/// A line of the table.
const LINE: f32 = 40.0;
/// What stands above the curves needs so much.
const TITLE: f32 = 650.0;
/// The part of the width that the curves keep.
const LEFT: f32 = 0.34;
/// Seconds of a point of a curve that tells how much came in a minute: so that a single good does
/// not make a peak.
const RATE: u32 = 180;

/// How long a time the chart shows, in minutes: the next of these, so that the curves grow to the right and are not
/// pushed together all the time.
const SPANS: [u32; 8] = [15, 30, 60, 120, 240, 480, 960, 1440];

/// The one for a match of so many seconds, in seconds.
fn span(seconds: u64) -> u32 {
    let minutes = seconds.div_ceil(60) as u32;
    60 * SPANS.into_iter().find(|s| *s >= minutes).unwrap_or(minutes.next_multiple_of(SPANS[SPANS.len() - 1]))
}

/// Where the small window is as long as nobody has moved it.
const BELOW: (f32, f32) = (0.99, 0.98);

/// How wide the names and numbers beside the curves of the small window are: "Computer 8" fits beside its number.
const LIST: f32 = 264.0;

/// What somebody looks at.
#[derive(Clone, Default)]
pub struct Shown {
    /// The group whose numbers are in the table.
    pub group: usize,
    /// The number whose curves are shown, by its key; empty: the first one.
    pub figure: String,
    /// How much came in a minute, where that can be told.
    pub rate: bool,
    /// The teams in place of their players.
    pub teams: bool,
    /// Without room for both: the curves.
    pub course: bool,
    /// Our own menus for a game: all numbers with their curves, in place of the short page after a match.
    pub all: bool,
    /// So many players had room when the table was arranged.
    columns: Rc<Cell<usize>>,
    /// The first player of the table, if not all have room.
    pub first: usize,
    /// The players whose curves are shown, if somebody chose them.
    pub curves: Option<Vec<u8>>,
    /// The moment somebody points at, in seconds of the match: what everybody had then stands beside it …
    pub look: Option<u32>,
    /// … and the one they have pressed: that is what the table tells, and from there the replay goes. `None`: now.
    pub pinned: Option<u32>,
}

/// The step for a scale up to `high` with about `parts` parts: 1, 2 or 5 with zeros, and nothing
/// smaller than `least`.
fn round_step(high: f32, parts: f32, least: f32) -> f32 {
    let rough = (high / parts).max(least);
    let ten = 10f32.powf(rough.log10().floor());
    [1.0, 2.0, 5.0, 10.0].into_iter().map(|n| n * ten).find(|s| *s >= rough * 0.999).unwrap_or(ten * 10.0)
}

/// Large ones in groups of three digits.
fn grouped(n: u32) -> String {
    let s = n.to_string();
    if s.len() < 5 {
        return s;
    }
    let digits = s.len();
    let one = |(i, c): (usize, char)| if i > 0 && (digits - i).is_multiple_of(3) { vec!['\u{a0}', c] } else { vec![c] };
    s.chars().enumerate().flat_map(one).collect()
}

/// A name where room is scarce: how strong a computer player is stands in brackets.
fn brief(name: &str) -> Rc<str> {
    let brackets = name.find(['(', '（']).and_then(|from| Some((from, from + name[from..].find([')', '）'])?)));
    let Some((from, to)) = brackets.filter(|b| !name[..b.0].trim().is_empty()) else { return name.into() };
    let rest = name[to..].trim_start_matches([')', '）']);
    format!("{}{rest}", name[..from].trim_end()).into()
}

/// How it was then: the last change until this second.
fn value_at(points: &[(u32, u32)], second: u32) -> Option<u32> {
    let n = points.partition_point(|p| p.0 <= second);
    Some(points[n.checked_sub(1)?].1)
}

/// The numbers of a group that stand in the table while this one is shown.
fn in_table<'a>(g: &'a Figures, chosen: &str) -> impl Iterator<Item = &'a Figure> {
    let whole = |n: usize| g.all[..=n].iter().rposition(|f| !f.part);
    let open = g.all.iter().position(|f| f.key == chosen).and_then(whole);
    g.all.iter().enumerate().filter(move |(n, f)| !g.folded || !f.part || whole(*n) == open).map(|x| x.1)
}

/// Somebody with a column of their own: a player, or a team.
#[derive(Clone)]
struct Who {
    /// Of the first player, for a team.
    number: u8,
    /// In the disc.
    text: u8,
    color: Color,
    name: Rc<str>,
    team: u8,
    players: Vec<u8>,
    /// Its players keep their numbers secret: only what they have together is known.
    whole: bool,
    here: bool,
    won: bool,
    /// When they were out of it.
    out: Option<u32>,
}

impl Who {
    /// The courses that its numbers are made of.
    fn lines<'a>(&self, f: &'a Figure) -> Vec<&'a [(u32, u32)]> {
        let find = |all: &'a [(u8, Vec<(u32, u32)>)], n: u8| all.iter().find(|l| l.0 == n).map(|l| &l.1[..]);
        if self.whole { find(&f.teams, self.team).into_iter().collect() } else { self.players.iter().filter_map(|p| find(&f.lines, *p)).collect() }
    }

    /// `None`: it is a secret, or was not counted yet.
    fn value(&self, f: &Figure, second: u32) -> Option<u32> {
        let all: Vec<u64> = self.lines(f).into_iter().filter_map(|l| value_at(l, second).map(u64::from)).collect();
        let sum: u64 = all.iter().sum();
        let n = if f.percent { all.len() as u64 } else { 1 };
        (!all.is_empty()).then(|| ((sum + n / 2) / n).min(u32::MAX.into()) as u32)
    }

    /// How much came in a minute then.
    fn rate(&self, f: &Figure, second: u32) -> Option<f32> {
        let now = self.value(f, second)?;
        let (from, before) = match second.checked_sub(RATE).and_then(|s| Some((s, self.value(f, s)?))) {
            Some(b) => b,
            None => {
                let first = self.lines(f).into_iter().filter_map(|l| Some(l.first()?.0)).min()?;
                (first, self.value(f, first)?)
            }
        };
        Some(now.saturating_sub(before) as f32 * 60.0 / second.saturating_sub(from).max(60) as f32)
    }
}

/// A number as it is written in a table; `None`: nobody knows it.
fn written(f: &Figure, v: Option<u32>) -> Rc<str> {
    v.map_or_else(|| "–".into(), |v| format!("{}{}", grouped(v), if f.percent { "%" } else { "" }).into())
}

/// The table of the short page after a match: a line for everybody, and a few numbers in it.
struct Short {
    /// Over the names, and over the teams.
    heads: [Rc<str>; 2],
    numbers: Vec<Rc<str>>,
    /// With the name of the team, if there are any.
    rows: Vec<(Who, Rc<str>, Vec<Rc<str>>)>,
    won: Rc<str>,
    id: Id,
}

impl Short {
    fn arrange(&self, room: &Room) -> Node {
        const TEAM: f32 = 120.0;
        const NUMBER: f32 = 150.0;
        let teams = self.rows.iter().any(|r| !r.1.is_empty());
        let free = room.w - 340.0 - if teams { TEAM } else { 0.0 };
        let n = ((free / NUMBER) as usize).clamp(1, 4).min(self.numbers.len());
        let line = |first: Node, name: Node, team: &str, numbers: Vec<Node>| {
            let mut kids = vec![row(vec![first]).width(Len::Units(44.0)), name.wide()];
            if teams {
                kids.push(note(team).lines(1).width(Len::Units(TEAM)));
            }
            kids.extend(numbers.into_iter().map(|v| v.right().width(Len::Units(NUMBER))));
            row(kids).gap(14.0).plate(Plate::Row).least(0.0, 54.0).wide()
        };
        let heads = self.numbers.iter().take(n).map(|h| note(h).lines(2)).collect();
        let mut all = vec![line(space().height(Len::Fit), note(&self.heads[0]).lines(1), &self.heads[1], heads)];
        for (who, team, values) in &self.rows {
            let mut name = vec![label(&who.name).lines(1).brief().wide()];
            if who.won {
                name.push(note(&self.won).lines(1).tone(Tone::Accent).width(Len::Fit));
            }
            let values = values.iter().take(n).map(|v| if who.out.is_some() { number(v).tone(Tone::Note) } else { number(v) }).collect();
            all.push(line(disc(who.color, who.text.into()), row(name).gap(10.0), team, values).chosen(who.here));
        }
        node::scroll(self.id, column(all).gap(4.0)).fill()
    }
}

/// The numbers of one moment in a line.
struct Entry {
    id: Id,
    name: Rc<str>,
    part: bool,
    chosen: bool,
    values: Vec<Rc<str>>,
}

/// All that is drawn, for a room that is known only then.
struct Board {
    groups: Pick,
    /// Players or teams, where there are teams.
    sides: Option<Pick>,
    /// The table or the curves, where there is room for only one of them.
    views: Pick,
    /// All of it, or what came in a minute.
    rates: Option<Pick>,
    title: Rc<str>,
    moment: Rc<str>,
    /// Back from a moment somebody has pressed to how it is now.
    now: Option<(Id, String)>,
    /// With the id of what is above their column, and whether their curve is shown.
    who: Vec<(Who, Id, bool)>,
    /// What stands above those of a team.
    teams: Vec<(u8, Rc<str>)>,
    first: usize,
    /// See [`Shown::columns`].
    columns: Rc<Cell<usize>>,
    back: Id,
    on: Id,
    pages: [String; 2],
    entries: Vec<Entry>,
    lines: Id,
    chart: Option<(Id, Chart)>,
    /// What everybody whose curve is shown had then.
    says: Vec<(Who, Rc<str>)>,
    /// The moment somebody points at, and the same for it.
    looks: Option<(Rc<str>, Vec<(Who, Rc<str>)>)>,
    course: bool,
    help: Rc<str>,
}

fn tabs(p: &Pick) -> Node {
    node::tabs(p.id, &p.names.iter().map(|n| &**n).collect::<Vec<_>>(), p.at)
}

/// The same with an arrow on both sides, which needs less room.
fn arrows(p: &Pick) -> Node {
    node::choice(&p.names.iter().map(|n| &**n).collect::<Vec<_>>(), p.at).id(p.id)
}

fn cell(n: Node, w: f32) -> Node {
    n.width(Len::Units(w))
}

/// How a table is arranged.
#[derive(Clone, Copy)]
struct Way {
    /// So many columns, each so wide.
    columns: (usize, f32),
    touch: bool,
    /// There is so little room, or nobody knows how much, that who is above the numbers moves with them.
    tiny: bool,
    /// Without the boards that some looks have below everything that can be pressed: a line is too low for them.
    flat: bool,
}

impl Way {
    /// Something in a column of the table, or over so many of them.
    fn cell(&self, n: Node, over: usize) -> Node {
        // (with everything in one window all lines are equally wide: what there is is shared)
        if self.tiny { n.width(Len::Fill(over as f32)) } else { cell(n, self.columns.1 * over as f32) }
    }

    fn lies(&self, n: Node, x: f32) -> Node {
        if self.flat { n.pad(12.0 + x, 2.0) } else { n.plate(Plate::Quiet).pad(x, -4.0) }
    }
}

impl Board {
    /// So many columns have room, and each is so wide.
    fn columns(&self, w: f32, finger: f32) -> (usize, f32) {
        // (who is above a column can be pressed)
        let one = PLAYER.0.max(finger);
        let free = w - NAMES - 40.0;
        let n = ((free / one) as usize).clamp(1, self.who.len().max(1));
        (n, (free / n as f32).clamp(one.min(free), PLAYER.1.max(one)))
    }

    fn arrange(&self, room: &Room, told: bool, flat: bool) -> Node {
        let beside = room.w >= BESIDE.0 && room.h >= BESIDE.1;
        // (with little height, as on a phone, every line that is not one of the table counts)
        let low = room.h < (6.0 * room.finger).max(560.0);
        let pick = if low { arrows } else { tabs };
        // (then who is above the numbers moves with them)
        let tiny = told || room.h < 380.0;
        // (the bar of a window needs some of it, too)
        let bar = if flat { 18.0 } else { 0.0 };
        let way = |columns| Way { columns, touch: room.finger > 0.0, tiny, flat };
        let mut head = vec![pick(&self.groups).wide()];
        head.extend(self.sides.as_ref().map(pick));
        if !beside && self.chart.is_some() {
            head.push(pick(&self.views));
        }
        let head = if low { row(head) } else { node::turning(head) }.gap(14.0).wide();
        let body = match &self.chart {
            Some((id, chart)) if beside => {
                let most = (room.w * (1.0 - LEFT)).min(room.w - TITLE) - 28.0;
                let (n, w) = self.columns(most - bar, room.finger);
                let table = NAMES + 40.0 + bar + n as f32 * w;
                row(vec![self.course(*id, chart, false, room.w - table - 28.0).fill(), self.table(&way((n, w))).width(Len::Units(table)).tall()]).align(Align::Stretch, Align::Start).gap(28.0)
            }
            Some((id, chart)) if self.course => self.course(*id, chart, true, room.w - 290.0),
            _ => {
                self.table(&way(self.columns(room.w - bar, room.finger)))
            }
        };
        column(vec![head, body.fill().least(0.0, 80.0)]).gap(12.0).fill()
    }

    /// The moment of the table, and the way back to now.
    fn when(&self) -> Node {
        let moment = note(&self.moment).lines(1);
        // (alone it gets smaller where a language has long words for it)
        let Some((id, name)) = &self.now else { return moment };
        row(vec![moment, press(*id, note(name).lines(1)).plate(Plate::Button).pad(-12.0, -8.0)]).gap(12.0)
    }

    /// What stands beside the moment somebody points at: with names, or for want of room without them and so many
    /// beside each other (0: nothing but when it was).
    fn bubble(&self, names: bool, across: usize) -> Option<Node> {
        let (when, all) = self.looks.as_ref()?;
        let one = |(w, v): &(Who, Rc<str>)| {
            let name = names.then(|| note(&w.name).lines(1).width(Len::Units(130.0)));
            let value = if across > 1 { number(v).right().width(Len::Units(92.0)) } else { number(v).right() };
            row([disc(w.color, w.text.into())].into_iter().chain(name).chain([value]).collect()).gap(10.0)
        };
        let lines = all.chunks(across.max(1)).filter(|_| across > 0).map(|some| match some {
            [w] => one(w),
            _ => row(some.iter().map(one).collect()).gap(18.0),
        });
        let kids = [note(when).lines(1).tone(Tone::Accent)].into_iter().chain(lines).collect();
        Some(column(kids).gap(2.0).pad(12.0, 8.0).plate(Plate::Bubble))
    }

    /// The curves, and what everybody had at the moment somebody points at.
    fn curves(&self, id: Id, chart: Chart) -> Node {
        let chart = node::chart(chart).id(id).fill().least(0.0, 60.0);
        // (the first that has room is there)
        let bubbles = [(true, 1), (false, 1), (false, 2), (false, 3), (false, 4), (false, 0)];
        let all: Vec<Node> = [chart].into_iter().chain(bubbles.into_iter().filter_map(|(names, across)| self.bubble(names, across))).collect();
        node::stack(all).fill().least(0.0, 60.0)
    }

    /// Beside curves that stand alone: what everybody had, so wide.
    fn told(&self, w: f32) -> Node {
        let one = |(w, v): &(Who, Rc<str>)| row(vec![disc(w.color, w.text.into()), note(&w.name).lines(1).wide().brief(), number(v).right()]).gap(10.0);
        node::scroll(self.lines, column(self.says.iter().map(one).collect()).gap(2.0)).width(Len::Units(w)).least(0.0, 60.0)
    }

    /// All there is in the small window: its line says which number and when.
    fn small(&self) -> Node {
        let Some((id, chart)) = &self.chart else { return space().fill() };
        let mut chart = chart.clone();
        chart.marks.clear();
        let mut beside = Vec::new();
        beside.extend(self.now.as_ref().map(|_| self.when()));
        beside.push(self.told(LIST));
        row(vec![self.curves(*id, chart), column(beside).gap(6.0).width(Len::Units(LIST)).tall()]).align(Align::Stretch, Align::Start).gap(20.0).fill()
    }

    /// `alone`: the table is not beside it, so what everybody had then stands there.
    fn course(&self, id: Id, chart: &Chart, alone: bool, w: f32) -> Node {
        // (the table beside it says when)
        let when = if alone { self.when().wide() } else { space().wide() };
        let mut line = vec![label(&self.title).lines(1).width(Len::Fit), when];
        line.extend(self.rates.as_ref().map(tabs));
        // (as high with and without the tabs: nothing moves when another number is chosen)
        let line = row(line).gap(16.0).least(0.0, 62.0);
        let mut chart = chart.clone();
        if w < WORDS {
            // (the time alone says enough where it stands)
            chart.marks.iter_mut().for_each(|m| m.1 = m.1.rsplit(": ").next().unwrap_or_default().into());
        }
        let chart = self.curves(id, chart);
        let body = match alone && !self.says.is_empty() {
            true => row(vec![chart, self.told(270.0)]).align(Align::Start, Align::Start).gap(20.0).fill(),
            false => chart,
        };
        column(vec![line, body]).gap(4.0).fill()
    }

    fn table(&self, way: &Way) -> Node {
        let n = way.columns.0;
        self.columns.set(n);
        let first = self.first.min(self.who.len().saturating_sub(n));
        let shown: Range<usize> = first..(first + n).min(self.who.len());
        let who = &self.who[shown.clone()];
        let mut kids = Vec::new();
        if !self.teams.is_empty() {
            let mut cells = vec![cell(space().height(Len::Fit), NAMES)];
            for some in who.chunk_by(|a, b| a.0.team == b.0.team) {
                let name = self.teams.iter().find(|t| t.0 == some[0].0.team).map_or("", |t| &*t.1);
                cells.push(way.cell(note(name).centered().lines(1).brief().tone(Tone::Accent), some.len()));
            }
            kids.push(way.lies(row(cells).gap(0.0), 0.0));
        }
        let mut head = vec![cell(self.pager(shown.clone(), way.touch), NAMES)];
        // (two lines for the names if one is too long for one and there is room)
        let two = !way.tiny && !way.touch && who.iter().any(|w| w.0.name.chars().count() > 10);
        for (p, id, curve) in who {
            let one = if *curve { disc(p.color, p.text.into()) } else { hollow(p.text.into()) };
            // (a long one moves past for whoever is at it)
            let name = note(&p.name).centered().wide();
            let name = if two { name.lines(2) } else { name.lines(1).brief() };
            let name = if p.here { name.tone(Tone::Accent) } else { name };
            let all = column(vec![one, name]).gap(0.0).align(Align::Center, Align::Start);
            head.push(way.cell(way.lies(press(*id, all), -10.0).help(&self.help), 1));
        }
        let head = row(head).gap(0.0);
        kids.push(way.lies(if two { head.align(Align::Start, Align::Start) } else { head }, 0.0));
        let line = |e: &Entry| {
            let name = if e.part { note(&e.name) } else { label(&e.name) };
            let name = row(vec![name.lines(1).wide()]).pad(if e.part { 11.0 } else { 0.0 }, 0.0);
            let mut cells = vec![cell(name, NAMES)];
            for ((p, ..), v) in who.iter().zip(&e.values[shown.clone()]) {
                let v = number(v).right();
                let v = if p.out.is_some() { v.tone(Tone::Note) } else { v };
                cells.push(way.cell(v, 1));
            }
            let line = way.lies(press(e.id, row(cells).gap(0.0)), 0.0).least(0.0, LINE).chosen(e.chosen);
            if way.flat && e.chosen { line.paint(CHOSEN) } else { line }
        };
        let lines = column(self.entries.iter().map(line).collect()).gap(0.0);
        if way.tiny {
            kids.push(lines);
            return node::scroll(self.lines, column(kids).gap(2.0)).least(0.0, 60.0);
        }
        kids.push(node::scroll(self.lines, lines).least(0.0, 110.0));
        column(kids).gap(2.0).fill()
    }

    /// Where the names of the numbers are: the moment, and the way to more players.
    fn pager(&self, shown: Range<usize>, touch: bool) -> Node {
        let moment = self.when().wide();
        if shown.len() >= self.who.len() {
            return row(vec![moment]);
        }
        let way = |id: Id, s: Sign, help: &str, off: bool| icon_button(id, s, help).pad(-14.0, -4.0).least(40.0, 40.0).off(off);
        let count = note(&format!("{}–{} / {}", shown.start + 1, shown.end, self.who.len())).lines(1).centered().spare();
        let ways = row(vec![
            way(self.back, Sign::Left, &self.pages[0], shown.start == 0),
            count.wide(),
            way(self.on, Sign::Right, &self.pages[1], shown.end >= self.who.len()),
        ]);
        // (for a finger they are so high that the moment has no room: it is beside the name of the curves, too)
        if touch { ways.gap(4.0) } else { column(vec![moment, ways.gap(4.0)]).gap(0.0) }
    }
}

impl Menu {
    /// How long the match was, and whether somebody cheated in it.
    pub(crate) fn played(&self, r: &Outcome) -> String {
        let cheated = if r.cheated { self.t("cheated") } else { String::new() };
        let all = [self.tw("played", &[("time", &clock(r.seconds))]), cheated];
        all.into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" · ")
    }

    /// Who has won, by the name of the team if there are many of them.
    fn winners(&self, r: &Outcome) -> Option<String> {
        let won: Vec<&Contender> = r.players.iter().filter(|p| p.won).collect();
        let team = won.first().map(|p| p.team).filter(|t| *t > 0 && won.iter().all(|p| p.team == *t));
        let names = match team {
            Some(t) if won.len() > 3 => self.tw("team", &[("n", &t.to_string())]),
            _ if won.len() > 3 => format!("{} …", won[..3].iter().map(|p| brief(&p.name)).collect::<Vec<_>>().join(", ")),
            _ => won.iter().map(|p| brief(&p.name)).collect::<Vec<_>>().join(", "),
        };
        (!won.is_empty()).then(|| self.tw("winners", &[("names", &names)]))
    }

    /// Another match: what somebody looked at before is not in it.
    pub fn show_result(&mut self, ui: &mut Ui, r: Outcome) {
        let at = &mut self.at.statistics;
        *at = Shown { group: at.group, figure: std::mem::take(&mut at.figure), rate: at.rate, ..Shown::default() };
        self.world.result = Some(r);
        self.open(ui, "result");
    }

    /// Somebody asks for the course of this number: it is shown, and stands in the table before them.
    pub fn show_figure(&mut self, ui: &mut Ui, key: &str) {
        let of = |r: &Outcome| r.groups.iter().position(|g| g.all.iter().any(|f| f.key == key));
        let Some(group) = self.world.result.as_ref().and_then(of) else { return };
        let at = &mut self.at.statistics;
        (at.group, at.figure, at.rate, at.course, at.pinned, at.all) = (group, key.into(), false, true, None, true);
        if self.page() == "result" {
            self.refresh(ui);
            ui.focus(0, self.id(&format!("figure:{key}")), 0);
        }
    }

    pub(crate) fn result(&self) -> Page {
        let Some(r) = &self.world.result else {
            let act = vec![self.main("start", "to-start", None)];
            return Page::new("result", "result", &self.t("result")).with("act", Body::Items(Items::new("result-act", act)));
        };
        if self.is_after() {
            return self.after(r);
        }
        let small = self.is_small();
        let title = self.t(match r.won {
            Some(true) => "victory",
            Some(false) => "defeat",
            None if r.running => "statistics",
            None => "result",
        });
        // (the small window tells of one number)
        let title = self.figure(r).filter(|_| small).map_or(title, |f| f.1.name.clone());
        let mut p = Page::new("result", "result", &title);
        let time = self.played(r);
        // (while the match goes on its time stands above the table, and that is all there is to say)
        let goes_on = self.is_window() && r.running && self.world.ended.is_none();
        let told = [Some(r.title.clone()), (!goes_on).then(|| time.clone()), self.winners(r)].into_iter().flatten().filter(|t| !t.is_empty());
        if self.is_window() || r.text.is_empty() && !r.players.is_empty() {
            // room for the numbers
            p = p.note(&told.collect::<Vec<_>>().join(" · "));
            if !r.text.trim().is_empty() {
                // (what a mission tells at its end is above the numbers)
                let (id, text) = (self.id("said"), r.text.trim().to_string());
                p = p.with("said", Body::Own(Rc::new(move |room: &Room| node::scroll(id, node::text(&text)).height(Len::Fit).most(0.0, if room.h < 560.0 { SAID.0 } else { SAID.1 }))));
            }
        } else {
            p = p.with("story", Body::Story { title: r.title.as_str().into(), text: plain(format!("{time}\n\n{}", r.text).trim()).into(), pic: None });
        }
        if !r.players.is_empty() && !r.groups.is_empty() {
            let board = Rc::new(self.board(r));
            // (beside what a mission tells at its end there is about half of the page, in some looks less)
            let (told, window) = (p.part("story").is_some(), self.is_window());
            let within = move |room: &Room| match told {
                true => Room { w: room.w * 0.45 - 40.0, h: room.h - 2.0 * room.finger.max(60.0) - 190.0, ..*room },
                false if window => *room,
                // (the frames of some looks are broad)
                false => Room { w: room.w - 60.0, ..*room },
            };
            p = p.with("people", Body::Own(Rc::new(move |room| if small { board.small() } else { board.arrange(&within(room), told, !window) })));
        }
        let mut act = Vec::new();
        let mut add = |on: bool, name: &str, key: &str, sign: Option<Sign>| {
            if on {
                act.push(if act.is_empty() { self.main(name, key, sign) } else { self.small(name, key, sign) });
            }
        };
        if let Some(e) = &self.world.ended {
            // (over the match itself; the next mission is behind it. The way back is at the left, and the way on, the
            // last one, at the right: `usual::standing`)
            act.push(self.small("away", if e.mission { "to-campaign" } else { "to-start" }, None));
        } else if !r.running {
            // (from a running match the way back is all there is)
            add(r.next, "next", "next-mission", Some(Sign::Right));
            add(r.again, "again", "again", None);
            add(true, "start", "to-start", None);
            add(r.replay.is_some(), "watch", "watch-replay", None);
        }
        if r.rewatch {
            act.push(self.from_there(r));
        }
        act.extend(r.later.map(|may| self.later(may)));
        if self.world.ended.is_some() {
            if self.world.to_replay {
                act.push(self.small("to-replay", "to-replay", None));
            }
            act.push(self.main("stay", if r.won == Some(true) { "play-on" } else { "look-on" }, None));
        }
        if self.world.ended.is_none() && r.running && !self.is_window() {
            // (the way back is the first one, at the left; a window has its cross)
            act.insert(0, self.small("close", "back", None));
        }
        if self.is_window() {
            let w = &self.world.window;
            p.spot = if small { w.small_spot.or(Some(BELOW)) } else { w.spot };
            p.clear = if small && w.small_spot.is_none() { w.clear } else { 0.0 };
            // (only for whoever has moved it)
            if if small { w.small_spot } else { w.spot }.is_some() {
                p = p.with("put-back", Body::Items(Items::new("window-backs", vec![self.small("window-back", "window-back", Some(Sign::Undo))])));
            }
            // (how a match has ended is told in full)
            if goes_on {
                let size = if small { ("window-larger", Sign::Larger) } else { ("window-smaller", Sign::Smaller) };
                p = p.with("size", Body::Items(Items::new("window-sizes", vec![self.small("window-size", size.0, Some(size.1))])));
            }
            if let Some(on) = w.always.filter(|_| !small) {
                let (id, name) = (self.id("window-always"), self.t("window-always"));
                let one = move |_: &Room| press(id, row(vec![node::sign(if on { Sign::Check } else { Sign::Area }, 30.0), label(&name).lines(1)]).gap(10.0)).plate(Plate::Quiet).chosen(on);
                p = p.with("always", Body::Own(Rc::new(one)));
            }
            if r.secret && !small {
                p = p.with("secret", Body::Own({
                    let whole = r.players.iter().any(|p| Self::is_whole(r, p.team));
                    let text = self.t(if whole { "numbers-of-each" } else { "numbers-secret" });
                    Rc::new(move |_: &Room| note(&text).lines(2).right().wide())
                }));
            }
        }
        let first = act.iter().find(|i| i.rank == Rank::Main).or(act.first()).map_or(Id::NONE, |i| i.id);
        if !act.is_empty() {
            p = p.with("act", Body::Items(Items::new("result-act", act)));
        }
        p.first(first).hint(Action::Confirm, &self.t("hint-choose"))
    }

    /// The replay from the moment that somebody is interested in.
    fn from_there(&self, r: &Outcome) -> Item {
        let from = self.tw("replay-from", &[("time", &clock(self.moment(r).into()))]);
        Item { name: from.into(), ..self.small("rewatch", "watch-replay", Some(Sign::Play)) }
    }

    /// What the beaten of a secret match can see ([`Outcome::later`]), and whether there is anything yet.
    fn later(&self, may: bool) -> Item {
        let watch = self.small("watch", "after-later", Some(Sign::Play));
        if may { watch } else { Item { locked: true, help: self.t("after-later-soon").into(), ..watch } }
    }

    /// Our own menus for a game tell of a match that is over on a page of their own: [`Self::after`].
    pub(crate) fn is_after(&self) -> bool {
        let over = |r: &Outcome| (!r.running || self.world.ended.is_some()) && !r.players.is_empty() && !r.groups.is_empty();
        self.is_ours() && !self.at.statistics.all && self.world.result.as_ref().is_some_and(over)
    }

    /// The way from all numbers back to that page. False: they are not there by themselves.
    pub(crate) fn leave_numbers(&mut self) -> bool {
        self.is_ours() && std::mem::take(&mut self.at.statistics.all) && self.is_after()
    }

    /// Everybody with a few numbers, the map beside them, and what comes next. It is the same as a window over the match.
    fn after(&self, r: &Outcome) -> Page {
        let title = self.t(match r.won {
            Some(true) => "victory",
            Some(false) => "defeat",
            None => "result",
        });
        let mut p = Page::new("result", "result", &title).note(&Menu::line(&[&r.title, &clock(r.seconds)]));
        let group = self.at.statistics.group.min(r.groups.len().saturating_sub(1));
        let groups = self.pick("group", "", r.groups.iter().map(|g| g.name.clone()).collect(), group);
        p = p.with("tabs", Body::Pick(Pick { tabs: true, ..groups }));
        let figures: Vec<&Figure> = r.groups[group].all.iter().filter(|f| !f.part).collect();
        // (a team has no column here: everybody has a line)
        let team = |w: &Who| if w.team > 0 && !w.whole && Self::has_teams(r) { self.tw("team", &[("n", &w.team.to_string())]) } else { String::new() };
        let end = r.seconds as u32;
        let everybody = self.players_of(r).into_iter().map(|w| {
            let values = figures.iter().map(|f| written(f, w.value(f, end))).collect();
            (w.clone(), team(&w).into(), values)
        });
        let table = Short {
            heads: [self.t("after-player").into(), self.t("after-team").into()],
            rows: everybody.collect(),
            numbers: figures.iter().map(|f| f.name.as_str().into()).collect(),
            won: self.t("fate-won").into(),
            id: self.id("figures"),
        };
        p = p.with("main", Body::Own(Rc::new(move |room: &Room| table.arrange(room))));
        // (who has won is the first thing to tell, and how long it took the last one)
        let told = [r.text.trim().to_string(), self.winners(r).unwrap_or_default(), self.played(r)];
        let told = told.into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join("\n\n");
        let pic = r.picture.clone().and_then(|p| self.pic(p));
        p = p.with("story", Body::Story { title: r.title.as_str().into(), text: plain(&told).into(), pic });

        let act = self.after_acts(r).0;
        let first = act[0].id;
        p = p.with("act", Body::Items(Items::new("result-act", act)));
        if self.is_window() {
            p.spot = self.world.window.spot;
            // (only for whoever has moved it)
            if p.spot.is_some() {
                p = p.with("put-back", Body::Items(Items::new("window-backs", vec![self.small("window-back", "window-back", Some(Sign::Undo))])));
            }
        }
        p.first(first).hint(Action::Confirm, &self.t("hint-choose"))
    }

    /// The buttons of that page, what it is about first, and what stands behind "More …".
    fn after_acts(&self, r: &Outcome) -> (Vec<Item>, Vec<Item>) {
        let (mut act, mut rest) = (Vec::new(), Vec::new());
        // (after a mission that is won nobody plays it once more: what follows is in its campaign)
        let over = self.world.ended.as_ref().map(|e| (if e.mission { "to-campaign" } else { "to-start" }, e.mission && r.won == Some(true)));
        let watch = Item { sign: Some(Sign::Play), ..self.small("watch", "after-watch", None) };
        match over {
            Some((away, goes_on)) => {
                let stay = if r.won == Some(true) { "play-on" } else { "look-on" };
                match () {
                    _ if goes_on => act.push(self.main("away", away, None)),
                    _ if r.again => act.push(self.main("again", "again", None)),
                    _ => act.push(self.main("stay", stay, None)),
                }
                if r.rewatch {
                    act.push(watch);
                }
                act.extend(r.later.map(|may| self.later(may)));
                if !goes_on {
                    act.push(self.small("away", away, None));
                }
                if goes_on || r.again {
                    rest.push(self.small("stay", stay, None));
                }
                if goes_on && r.again {
                    rest.push(self.small("again", "again", None));
                }
                if self.world.to_replay {
                    rest.push(self.small("to-replay", "to-replay", None));
                }
            }
            None => {
                match () {
                    _ if r.next => act.push(self.main("next", "next-mission", Some(Sign::Right))),
                    _ if r.again => act.push(self.main("again", "again", None)),
                    _ => act.push(self.main("start", "to-start", None)),
                }
                if r.replay.is_some() {
                    act.push(watch);
                }
                if r.next && r.again {
                    rest.push(self.small("again", "again", None));
                }
                if r.next || r.again {
                    rest.push(self.small("start", "to-start", None));
                }
            }
        }
        if r.rewatch {
            rest.push(self.from_there(r));
        }
        rest.push(self.small("after-all", "after-all", None));
        act.push(self.small("behind:after-rest", "presets-other", None));
        (act, rest)
    }

    /// The second of them, as a sheet.
    pub(crate) fn after_rest_sheet(&self) -> Option<Page> {
        let r = self.world.result.as_ref().filter(|_| self.is_after())?;
        let rest = self.after_acts(r).1;
        let first = rest.first()?.id;
        Some(Page::new("behind", "behind", &r.title).with("act", self.small_items("after-rest", rest)).first(first))
    }

    /// From when somebody wants to see the match again: a moment they chose, or a minute before it
    /// was decided.
    fn moment(&self, r: &Outcome) -> u32 {
        let usual = || r.decided.map_or(0, |d| d.saturating_sub(60));
        self.at.statistics.pinned.unwrap_or_else(usual).min(r.seconds as u32)
    }

    /// The page lies over a match as a window: while it goes on, and when it has ended.
    pub(crate) fn is_window(&self) -> bool {
        self.world.over.is_some() && (self.world.is_running() || self.world.ended.is_some())
    }

    /// Only its small form is there now.
    fn is_small(&self) -> bool {
        self.world.window.small && self.is_window() && self.world.ended.is_none() && self.world.result.as_ref().is_some_and(|r| r.running && !r.players.is_empty() && !r.groups.is_empty())
    }

    /// Where that window is, and the part of it by which it can be moved.
    pub fn statistics_window(&self, ui: &Ui) -> Option<(wusel_ui::geom::Rect, wusel_ui::geom::Rect)> {
        Some((ui.rect(node::id(crate::usual::WINDOW))?, ui.rect(node::id(crate::usual::HANDLE))?))
    }

    /// Somebody moves that window: its left upper corner shall be there, as far as all of it stays to be
    /// seen.
    pub fn move_statistics(&mut self, ui: &mut Ui, (x, y): (f32, f32)) {
        let Some((window, _)) = self.statistics_window(ui) else { return };
        let (all, top) = (ui.measures().area, ui.measures().px(crate::usual::CLOCK));
        let part = |at: f32, from: f32, free: f32| if free > 1.0 { ((at - from) / free).clamp(0.0, 1.0) } else { 0.5 };
        let spot = (part(x, all.x, all.w - window.w), part(y, all.y + top, all.h - top - window.h));
        let small = self.is_small();
        let window = &mut self.world.window;
        *(if small { &mut window.small_spot } else { &mut window.spot }) = Some(spot);
        self.refresh(ui);
    }

    /// It goes back to where it is as long as nobody has moved it: the small one and the large one each to its own place.
    pub fn put_statistics_back(&mut self, ui: &mut Ui) {
        let small = self.is_small();
        let window = &mut self.world.window;
        *(if small { &mut window.small_spot } else { &mut window.spot }) = None;
        self.refresh(ui);
    }

    /// The number whose curves are shown, and the group that is open.
    fn figure<'a>(&self, r: &'a Outcome) -> Option<(usize, &'a Figure)> {
        let at = &self.at.statistics;
        let group = at.group.min(r.groups.len().checked_sub(1)?);
        // (it may be in the group before this one, too: the curves stay until another one is chosen)
        let all = || r.groups[group].all.iter().chain(r.groups.iter().flat_map(|g| &g.all));
        // (what older savegames did not know has hardly a course: another number is better to begin with)
        let known = |f: &&Figure| f.lines.iter().any(|l| l.1.first().is_some_and(|p| u64::from(p.0) * 2 <= r.seconds));
        let first = r.groups[group].all.iter().find(known).or(r.groups[group].all.first());
        Some((group, all().find(|f| f.key == at.figure).or(first)?))
    }

    /// There are teams, and all of them may be seen.
    fn has_teams(r: &Outcome) -> bool {
        r.players.iter().any(|p| p.team > 0) && (!r.secret || r.players.iter().all(|p| Self::is_known(r, p) || Self::is_whole(r, p.team)))
    }

    /// The numbers of this player are known.
    fn is_known(r: &Outcome, p: &Contender) -> bool {
        r.groups.iter().flat_map(|g| &g.all).any(|f| f.lines.iter().any(|l| l.0 == p.number))
    }

    /// Only those of this team as a whole are.
    fn is_whole(r: &Outcome, team: u8) -> bool {
        r.groups.iter().flat_map(|g| &g.all).any(|f| f.teams.iter().any(|l| l.0 == team))
    }

    /// Everybody whose numbers are known, and in place of those who keep them secret their team, if that is.
    fn players_of(&self, r: &Outcome) -> Vec<Who> {
        let one = |p: &Contender| Who {
            number: p.number,
            text: p.number,
            color: color(p.color),
            name: brief(&p.name),
            team: p.team,
            players: vec![p.number],
            whole: false,
            here: p.here && r.players.len() > 1,
            won: p.won,
            out: p.out,
        };
        let mut all: Vec<Who> = Vec::new();
        for p in &r.players {
            if Self::is_known(r, p) {
                all.push(one(p));
            } else if Self::is_whole(r, p.team) {
                match all.iter_mut().find(|w| w.whole && w.team == p.team) {
                    Some(w) => w.players.push(p.number),
                    // (a team with a column still plays)
                    None => all.push(Who { text: p.team, name: self.tw("team", &[("n", &p.team.to_string())]).into(), whole: true, here: false, out: None, ..one(p) }),
                }
            }
        }
        all
    }

    /// Everybody with a column. (Who keeps all numbers secret has none.)
    fn columns_of(&self, r: &Outcome) -> Vec<Who> {
        let mut all = self.players_of(r);
        if self.at.statistics.teams && Self::has_teams(r) {
            let mut teams: Vec<Who> = Vec::new();
            for w in all {
                match teams.iter_mut().find(|t| w.team > 0 && t.team == w.team) {
                    Some(t) => {
                        (t.here, t.won) = (t.here || w.here, t.won || w.won);
                        // (a team is out with its last player)
                        t.out = t.out.zip(w.out).map(|(a, b)| a.max(b));
                        t.players.extend(w.players);
                    }
                    None if w.team > 0 => teams.push(Who { text: w.team, name: self.tw("team", &[("n", &w.team.to_string())]).into(), ..w }),
                    None => teams.push(w),
                }
            }
            all = teams;
        }
        all
    }

    /// The players whose curves are shown: all, or of a crowd the leading ones and those here.
    fn curves_shown(&self, r: &Outcome, f: &Figure, who: &[Who]) -> Vec<u8> {
        if let Some(chosen) = &self.at.statistics.curves {
            return chosen.clone();
        }
        let end = r.seconds as u32;
        // (whose number is a secret has no curve)
        let mut all: Vec<(bool, u32, u8)> = who.iter().filter_map(|w| Some((w.here, w.value(f, end)?, w.number))).collect();
        if all.len() > CURVES {
            all.sort_by_key(|(own, high, n)| (!own, std::cmp::Reverse(*high), *n));
            all.truncate(CURVES);
        }
        all.into_iter().map(|a| a.2).collect()
    }

    /// The number that is shown in the course of the match, and of whom.
    pub fn curves_now(&self) -> (&str, Vec<u8>) {
        let Some(r) = &self.world.result else { return Default::default() };
        let Some((_, f)) = self.figure(r) else { return Default::default() };
        let who = self.columns_of(r);
        let shown = self.curves_shown(r, f, &who);
        (&f.name, who.iter().map(|w| w.number).filter(|n| shown.contains(n)).collect())
    }

    fn board(&self, r: &Outcome) -> Board {
        let at = &self.at.statistics;
        let (end, who) = (r.seconds as u32, self.columns_of(r));
        let chosen = self.figure(r);
        let group = chosen.map_or(0, |c| c.0);
        let shown = chosen.map_or_else(Vec::new, |(_, f)| self.curves_shown(r, f, &who));
        // (the table tells of the moment they have pressed, else of now)
        let [look, pinned] = [at.look, at.pinned].map(|s| s.map(|s| s.min(end)));
        let second = pinned.unwrap_or(end);
        let entry = |f: &Figure| Entry {
            id: self.id(&format!("figure:{}", f.key)),
            name: f.name.as_str().into(),
            part: f.part,
            chosen: chosen.is_some_and(|c| c.1.key == f.key),
            values: who.iter().map(|w| written(f, w.value(f, second))).collect(),
        };
        let entries = r.groups.get(group).map_or_else(Vec::new, |g| in_table(g, chosen.map_or("", |c| c.1.key)).map(entry).collect());
        let rate = at.rate && chosen.is_some_and(|c| c.1.counts);
        let says = |second: u32| chosen.map_or_else(Vec::new, |(_, f)| {
            let say = |w: &Who| match rate {
                true => w.rate(f, second).map_or_else(|| "–".into(), |v| format!("{v:.1}").into()),
                false => written(f, w.value(f, second)),
            };
            who.iter().filter(|w| shown.contains(&w.number)).take(2 * CURVES).map(|w| (w.clone(), say(w))).collect()
        });
        let several = |t: u8| t > 0 && who.iter().filter(|w| w.team == t).count() > 1;
        let mut teams: Vec<(u8, Rc<str>)> = Vec::new();
        for w in who.iter().filter(|w| several(w.team)) {
            if teams.iter().all(|t| t.0 != w.team) {
                let name = self.tw("team", &[("n", &w.team.to_string())]);
                teams.push((w.team, if w.won { format!("{name} · {}", self.t("fate-won")).into() } else { name.into() }));
            }
        }
        for w in &who {
            // (without teams the word is above whoever has won)
            if w.won && !several(w.team) {
                teams.push((w.team, self.t("fate-won").into()));
            }
        }
        let chart = chosen.map(|(_, f)| (self.id("moment"), self.chart(r, f, &who, &shown, rate, look.or(pinned))));
        let id = |n: &str| self.id(n);
        Board {
            groups: self.pick("group", "", r.groups.iter().map(|g| g.name.clone()).collect(), group),
            sides: Self::has_teams(r).then(|| self.pick("sides", "", vec![self.t("side-players"), self.t("side-teams")], usize::from(at.teams))),
            views: self.pick("view", "", vec![self.t("numbers-of-all"), self.t("course")], usize::from(at.course)),
            rates: chosen.filter(|c| c.1.counts).map(|_| self.pick("rate", "", vec![self.t("rate-all"), self.t("rate-minute")], usize::from(at.rate))),
            title: chosen.map_or_else(|| "".into(), |c| c.1.name.as_str().into()),
            moment: match pinned {
                Some(s) => clock(s.into()).into(),
                None if r.running => self.t("moment-now").into(),
                None => self.t("moment-end").into(),
            },
            now: pinned.map(|_| (id("moment-now"), self.t(if r.running { "moment-now" } else { "moment-end" }))),
            looks: look.map(|s| (clock(s.into()).into(), says(s))),
            says: says(second),
            who: who.into_iter().map(|w| (self.id(&format!("score:{}", w.number)), shown.contains(&w.number), w)).map(|(id, on, w)| (w, id, on)).collect(),
            teams,
            first: at.first,
            columns: at.columns.clone(),
            back: id("players:back"),
            on: id("players:on"),
            pages: [self.t("players-back"), self.t("players-on")],
            entries,
            lines: id("figures"),
            chart,
            course: at.course,
            help: self.t("curves-help").into(),
        }
    }

    fn chart(&self, r: &Outcome, f: &Figure, who: &[Who], shown: &[u8], rate: bool, look: Option<u32>) -> Chart {
        let end = span(r.seconds);
        let who: Vec<&Who> = who.iter().filter(|w| shown.contains(&w.number)).collect();
        // (by the minute, and how it is now)
        let minutes = || (0..=(r.seconds as u32) / 60).map(|m| m * 60).chain([r.seconds as u32]);
        // (of a very long match not every minute has a pixel)
        let step = (end as usize / 60 / 600).max(1);
        let points = |w: &Who| -> Vec<(u32, f32)> {
            let one = |s: u32| Some((s, if rate { w.rate(f, s)? } else { w.value(f, s)? as f32 }));
            let last = r.seconds as u32;
            minutes().enumerate().filter(|(n, s)| n % step == 0 || *s == last).filter_map(|x| one(x.1)).collect()
        };
        let lines: Vec<(&Who, Vec<(u32, f32)>)> = who.into_iter().map(|w| (w, points(w))).collect();
        let high = lines.iter().flat_map(|l| &l.1).map(|p| p.1).fold(0.0, f32::max);
        // even numbers with room above the highest curve
        let step = if rate { round_step(high.max(0.4), 4.0, 0.1) } else { round_step(high.max(4.0), 4.0, 1.0) };
        let parts = (high / step - 1e-3).ceil().max(1.0) as u32;
        let top = parts as f32 * step;
        const TIMES: [u32; 10] = [1, 2, 5, 10, 15, 30, 60, 120, 300, 600];
        let time = TIMES.into_iter().find(|t| end / 60 / t <= 8).unwrap_or(end / 480);
        let when = |minutes: u32| match time < 30 {
            true => self.tw("axis-minutes", &[("n", &minutes.to_string())]),
            false => self.tw("axis-hours", &[("n", &format!("{}:{:02}", minutes / 60, minutes % 60))]),
        };
        let across = |second: u32| second as f32 / end as f32;
        let curve = |(w, points): &(&Who, Vec<(u32, f32)>)| Curve {
            color: w.color,
            text: w.text.to_string().into(),
            // (their names stand above the table)
            name: "".into(),
            points: points.iter().map(|p| (across(p.0), p.1 / top)).collect(),
            strong: w.here,
        };
        // (their own lie over the others)
        let (mine, others): (Vec<_>, Vec<_>) = lines.iter().partition(|l| l.0.here);
        let at = &self.at.statistics;
        let mut marks: Vec<(u32, String)> = at.pinned.map(|s| (s, clock(s.into()))).into_iter().collect();
        if let Some(d) = r.decided.filter(|d| at.pinned.is_none_or(|p| p.abs_diff(*d) > end / 6)) {
            marks.push((d, self.tw("decided", &[("time", &clock(d.into()))])));
        }
        let write = |n: u32| -> Rc<str> {
            let v = n as f32 * step;
            if step < 1.0 { format!("{v:.1}").into() } else { format!("{}{}", grouped(v.round() as u32), if f.percent { "%" } else { "" }).into() }
        };
        Chart {
            curves: others.into_iter().rev().chain(mine).map(curve).collect(),
            up: (0..=parts).map(|n| (n as f32 / parts as f32, write(n))).collect(),
            along: (0..=end / 60 / time).map(|n| (across(n * time * 60), when(n * time).into())).collect(),
            marks: marks.into_iter().map(|(s, t)| (across(s), t.into())).collect(),
            at: look.map(across),
            reads: true,
            filled: false,
        }
    }

    /// Whether the event was for this page.
    pub(crate) fn on_statistics(&mut self, e: &Event, name: &str) -> bool {
        let Some(r) = &self.world.result else { return false };
        match (&e.what, name) {
            (What::Choose(n), "group") => {
                let at = &mut self.at.statistics;
                (at.group, at.figure) = (*n, String::new());
            }
            (What::Choose(n), "sides") => {
                let at = &mut self.at.statistics;
                (at.teams, at.curves, at.first) = (*n == 1, None, 0);
            }
            (What::Choose(n), "view") => self.at.statistics.course = *n == 1,
            (What::Choose(n), "rate") => self.at.statistics.rate = *n == 1,
            (What::Point { at, grip }, "moment") => {
                let end = r.seconds as u32;
                // (the nearest minute: more is not known)
                let second = ((at.0.clamp(0.0, 1.0) * span(r.seconds) as f32 / 60.0).round() as u32 * 60).min(end);
                let gone = matches!(grip, Grip::Cancel);
                self.at.statistics.look = (!gone).then_some(second);
                if matches!(grip, Grip::Down | Grip::Move | Grip::Up) {
                    // (at the right end it is now, and stays so while the match goes on)
                    self.at.statistics.pinned = (second < end).then_some(second);
                }
            }
            (What::Press, "players:back") => self.at.statistics.first = self.at.statistics.first.saturating_sub(self.at.statistics.columns.get().max(1)),
            (What::Press, "players:on") => {
                let n = self.at.statistics.columns.get().max(1);
                let most = self.columns_of(r).len().saturating_sub(n);
                self.at.statistics.first = (self.at.statistics.first + n).min(most);
            }
            (What::Press, "rewatch") => {
                let from = self.moment(r);
                match (&r.replay, &self.world.ended) {
                    (Some(id), None) => self.out(Out::WatchFrom(id.clone(), from)),
                    _ => self.out(Out::Rewatch(from)),
                }
            }
            (What::Press, "moment-now") => self.at.statistics.pinned = None,
            (What::Press, "window-back") => self.out(Out::WindowBack),
            (What::Press, "window-size") => self.out(Out::WindowSmall(!self.world.window.small)),
            (What::Press, "window-always") => self.out(Out::WindowAlways(self.world.window.always == Some(false))),
            (What::Press, "away") if self.world.ended.is_some() => self.out(Out::Ended { leave: true }),
            (What::Press, "to-replay") => self.out(Out::ToReplay),
            (What::Press, "after-all") => self.at.statistics.all = true,
            // (over the match there is its own recording: all of it, or what the beaten may see)
            (What::Press, "watch") if self.world.ended.is_some() => self.out(Out::Rewatch(0)),
            (What::Press, "stay") => self.out(Out::Ended { leave: false }),
            (What::Press, n) => {
                if let Some(key) = n.strip_prefix("figure:") {
                    let at = &mut self.at.statistics;
                    (at.figure, at.course) = (key.into(), true);
                    return true;
                }
                let Some(n) = n.strip_prefix("score:").and_then(|n| n.parse::<u8>().ok()) else { return false };
                let Some((_, f)) = self.figure(r) else { return true };
                let mut shown = self.curves_shown(r, f, &self.columns_of(r));
                if shown.contains(&n) { shown.retain(|x| *x != n) } else { shown.push(n) }
                self.at.statistics.curves = Some(shown);
            }
            _ => return false,
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scales_are_even() {
        for (high, step) in [(1.0, 1.0), (4.0, 1.0), (7.0, 2.0), (17.0, 5.0), (24.0, 10.0), (31.0, 10.0), (160.0, 50.0), (4999.0, 2000.0), (90_000.0, 50_000.0)] {
            assert_eq!(round_step(high, 4.0, 1.0), step, "{high}");
        }
        assert!((round_step(0.4, 4.0, 0.1) - 0.1).abs() < 1e-6);
    }

    #[test]
    fn large_numbers_are_in_groups() {
        assert_eq!([0, 999, 9999, 12345, 1_234_567].map(grouped), ["0", "999", "9999", "12\u{a0}345", "1\u{a0}234\u{a0}567"]);
    }

    #[test]
    fn short_names_are_brief() {
        let all = ["Anna", "Computer (medium, cheats) 4", "Computer (easy)", "电脑（中等）3", "(Anna)", "Anna (", ""];
        assert_eq!(all.map(|n| brief(n).to_string()), ["Anna", "Computer 4", "Computer", "电脑3", "(Anna)", "Anna (", ""]);
    }

    /// Of many goods only the one that is shown has its parts below it, also while one of these is shown.
    #[test]
    fn the_parts_of_one_good() {
        let f = |key, part| Figure { key, part, ..Figure::default() };
        let mut g = Figures { all: vec![f("a", false), f("a1", true), f("b", false), f("b1", true), f("b2", true)], folded: true, ..Figures::default() };
        let shown = |g: &Figures, key: &str| in_table(g, key).map(|f| f.key).collect::<Vec<_>>();
        assert_eq!(shown(&g, "a"), ["a", "a1", "b"]);
        assert_eq!([shown(&g, "b"), shown(&g, "b2")], [["a", "b", "b1", "b2"], ["a", "b", "b1", "b2"]]);
        assert_eq!(shown(&g, "x"), ["a", "b"]);
        g.folded = false;
        assert_eq!(shown(&g, "a").len(), 5);
    }

    /// A team has what its players have together, in percent the average, and nobody has a number
    /// before it was known.
    #[test]
    fn what_somebody_had_then() {
        let lines = vec![(1, vec![(60, 5), (120, 9), (300, 11)]), (2, vec![(0, 1), (240, 20)])];
        let mut f = Figure { lines, ..Figure::default() };
        let who = |players: &[u8]| Who { number: 1, text: 1, color: [0; 4], name: "".into(), team: 0, players: players.to_vec(), whole: false, here: false, won: false, out: None };
        let (one, team) = (who(&[1]), who(&[1, 2]));
        assert_eq!([0, 60, 119, 120, 500].map(|s| one.value(&f, s)), [None, Some(5), Some(5), Some(9), Some(11)]);
        assert_eq!([0, 60, 240].map(|s| team.value(&f, s)), [Some(1), Some(6), Some(29)]);
        assert_eq!(who(&[3]).value(&f, 60), None);
        assert_eq!((one.rate(&f, 120), one.rate(&f, 300), one.rate(&f, 0)), (Some(4.0), Some(2.0 / 3.0), None));
        f.percent = true;
        assert_eq!(team.value(&f, 240), Some(15));
        // of this team only the whole is known
        f.teams = vec![(2, vec![(0, 30), (300, 42)])];
        let whole = Who { team: 2, whole: true, ..who(&[3, 4]) };
        assert_eq!([60, 300].map(|s| whole.value(&f, s)), [Some(30), Some(42)]);
        assert_eq!(whole.rate(&f, 300), Some(4.0));
        assert_eq!(Who { team: 3, ..whole }.value(&f, 60), None);
    }
}
