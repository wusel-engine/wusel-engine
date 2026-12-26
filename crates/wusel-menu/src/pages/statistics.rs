// SPDX-License-Identifier: GPL-3.0-or-later

//! How everybody does or did in a match: a table of all players, their teams with sums, and below
//! one number in the course of the match, chosen with a tab. Whoever points at the curves reads
//! what everybody had then. Some numbers have a second view, one press away: shares of the whole,
//! how many in a minute, or what they are made of.

use crate::{
    menu::{Menu, color},
    out::Out,
    words::plain,
    world::*,
};
use std::{collections::BTreeSet, rc::Rc};
use wusel_input::action::Action;
use wusel_ui::{
    draw::Color,
    node::{self, Align, Chart, Column, Curve, Id, Kind, Len, Node, Sign, column, disc, hollow, label, note, number, press, row, sign, space, stack, turning},
    page::*,
    parts::disc_size,
    screen::Room,
    theme::Plate,
    ui::{Event, Grip, Ui, What},
};

/// More curves than this at once are a tangle: of a crowd the leading ones are shown.
const CURVES: usize = 8;
/// Height, in units, of the tabs above the curves with their gaps …
const TABS: f32 = 84.0;
/// … and of curves that can be read.
const LOWEST: f32 = 290.0;
/// Tabs and the button of a crowd have room beside each other from about this width on.
const TURNS: f32 = 760.0;
/// Where the table and the curves have room beside each other: so wide and so high.
const BESIDE: (f32, f32) = (1150.0, 390.0);
/// Least height of a line of the table, in units …
const ROW: f32 = 48.0;
/// Least height of the table or of the curves where only one of them has room.
const LEAST: f32 = 140.0;
/// … and what it takes with its edge and the gap below it: most looks draw it a little higher.
const LINE: f32 = 70.0;
/// Whoever is not among the shares that are shown, all together.
const OTHERS: Color = [128, 128, 128, 255];
/// So many lines the numbers of one moment take below each other at most.
const READ: usize = 8;

/// What somebody looks at.
#[derive(Clone, Default)]
pub struct Shown {
    /// The number whose curves are shown, from 1; 0: the table, where there is no room for both.
    pub subject: usize,
    /// The second view of that number, where it has one.
    pub more: bool,
    /// The players whose curves are shown, if somebody chose them.
    pub curves: Option<Vec<u8>>,
    /// The moment somebody points at, in seconds of the match …
    pub look: Option<u32>,
    /// … and the one they have pressed: from there the replay goes.
    pub pinned: Option<u32>,
}

/// Which numbers have a second view, and how it is called.
fn seconds(r: &Outcome) -> Vec<(usize, &str)> {
    r.courses.iter().enumerate().filter_map(|(n, c)| Some((n, c.more.name()?))).collect()
}

/// The step for a scale up to `high` with about `parts` parts: 1, 2 or 5 with zeros.
fn round_step(high: u32, parts: u32) -> u32 {
    let rough = high.div_ceil(parts).max(1);
    let ten = 10u32.pow(rough.ilog10());
    [1, 2, 5].into_iter().map(|n| n * ten).find(|s| *s >= rough).unwrap_or(ten * 10)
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

/// A name where room is scarce, beside the curves and in the line below the title: how strong a
/// computer player is stands in the table, in brackets.
fn brief(name: &str) -> Rc<str> {
    let brackets = name.find(['(', '（']).and_then(|from| Some((from, from + name[from..].find([')', '）'])?)));
    let Some((from, to)) = brackets.filter(|b| !name[..b.0].trim().is_empty()) else { return name.into() };
    let rest = name[to..].trim_start_matches([')', '）']);
    format!("{}{rest}", name[..from].trim_end()).into()
}

/// The last number written down until then.
fn value_at(l: &Line, second: u32) -> Option<u32> {
    let n = l.points.partition_point(|p| p.0 <= second);
    Some(l.points[n.checked_sub(1)?].1)
}

/// The moment with numbers that is nearest to this one.
fn nearest(c: &Course, second: u32) -> Option<u32> {
    c.lines.iter().flat_map(|l| &l.points).map(|p| p.0).min_by_key(|s| s.abs_diff(second))
}

/// Shares of the whole on top of each other, in the order of the players; whoever is not shown is
/// part of the last one. `across`: where a second is.
fn stacked(c: &Course, shown: &[u8], across: impl Fn(u32) -> f32) -> Vec<Curve> {
    let times: BTreeSet<u32> = c.lines.iter().flat_map(|l| &l.points).map(|p| p.0).collect();
    let sum = |lines: &[&Line], s: u32| lines.iter().map(|l| u64::from(value_at(l, s).unwrap_or(0))).sum::<u64>();
    let all: Vec<&Line> = c.lines.iter().collect();
    // (when it was, how much is below, how much there is)
    let mut below: Vec<(u32, u64, u64)> = times.into_iter().map(|s| (s, 0, sum(&all, s))).collect();
    let mut one = |lines: &[&Line], color: Color, text: String| {
        below.iter_mut().for_each(|b| b.1 += sum(lines, b.0));
        let points = below.iter().map(|b| (across(b.0), b.1 as f32 / b.2.max(1) as f32)).collect();
        Curve { color, text: text.into(), points, ..Curve::default() }
    };
    let (some, others): (Vec<&Line>, Vec<&Line>) = all.iter().copied().partition(|l| shown.contains(&l.who.0));
    let mut curves: Vec<Curve> = some.into_iter().map(|l| Curve { name: if shown.len() <= CURVES { brief(&l.who.1) } else { "".into() }, ..one(&[l], color(l.who.2), l.who.0.to_string()) }).collect();
    if !others.is_empty() {
        curves.push(one(&others, OTHERS, "…".into()));
    }
    curves
}

/// Everybody's part of the whole at a moment, in percent.
fn share(c: &Course, value: u32, second: u32) -> u32 {
    let whole: u64 = c.lines.iter().filter_map(|l| value_at(l, second)).map(u64::from).sum();
    (u64::from(value) * 100 + whole / 2).checked_div(whole).unwrap_or(0) as u32
}

/// A line of the table.
enum Entry {
    Team { name: Rc<str>, won: bool, values: Vec<Rc<str>> },
    Player { id: Id, number: u8, color: Color, name: Rc<str>, tribe: Rc<str>, fate: Rc<str>, won: bool, own: bool, curve: bool, values: Vec<Rc<str>> },
}

/// All that is drawn, for a room that is known only then.
struct Board {
    scores: Id,
    chart: Id,
    columns: Vec<Column>,
    /// Which of them there are besides disc, name and numbers.
    tribes: bool,
    fates: bool,
    entries: Vec<Entry>,
    /// Table and curves together: the names of the numbers.
    subjects: Pick,
    /// Without room for both: with the table as the first of them.
    pages: Pick,
    /// Shows all curves of a crowd, or the leading ones again.
    crowd: Option<(Id, String)>,
    /// Leads to the second view of a number and back.
    more: Option<(Id, String, bool)>,
    help: String,
    /// `None`: nobody has a number.
    view: Option<View>,
    /// Without room for both: this is the table.
    table: bool,
}

/// What is shown of a number.
enum View {
    Curves(Curves),
    Parts(Parts),
}

/// What a number is made of, for everybody.
struct Parts {
    id: Id,
    columns: Vec<Column>,
    /// Number, colour, name.
    rows: Vec<(u8, Color, Rc<str>, Vec<String>)>,
}

struct Curves {
    chart: Chart,
    /// The time, and what everybody had then.
    says: Option<(String, Vec<(u8, Color, Rc<str>, String)>)>,
}

fn aligned(mut n: Node, x: f32) -> Node {
    if let Kind::Text(t) = &mut n.kind {
        t.align = x;
    }
    n
}

impl View {
    /// `free`: about so much room there is, wide and high.
    fn arrange(&self, chart: Id, free: (f32, f32)) -> Node {
        match self {
            View::Curves(c) => c.arrange(chart, free),
            View::Parts(p) => p.arrange(),
        }
    }
}

impl Parts {
    fn arrange(&self) -> Node {
        let line = |(n, color, name, values): &(u8, Color, Rc<str>, Vec<String>)| {
            let who = [disc(*color, usize::from(*n)), label(name).lines(1)];
            row(who.into_iter().chain(values.iter().map(|v| aligned(number(v), 1.0))).collect()).plate(Plate::Row).pad(0.0, -6.0).least(0.0, ROW)
        };
        node::table(self.id, self.columns.clone(), self.rows.iter().map(line).collect()).fill().least(0.0, LEAST)
    }
}

impl Board {
    fn arrange(&self, room: &Room) -> Node {
        let Some(c) = &self.view else { return self.table() };
        let tabs = |k: &Pick| node::tabs(k.id, &k.names.iter().map(|n| &**n).collect::<Vec<_>>(), k.at);
        let whole = 46.0 + self.entries.len() as f32 * LINE.max(room.finger + 10.0);
        let below = whole + TABS + LOWEST <= room.h;
        // what is left for the curves, for so much with the tabs: these are as high as a finger needs, and in a
        // narrow place the button of a crowd stands below them
        let free = |wide: f32, high: f32| {
            let button = if (self.crowd.is_some() || self.more.is_some()) && wide < TURNS { room.finger.max(56.0) + 12.0 } else { 0.0 };
            (wide, high - TABS.max(room.finger + 28.0) - button)
        };
        let beside = !below && room.w >= BESIDE.0 && room.h >= BESIDE.1;
        if !beside && !below && room.h < 260.0 + TABS + LOWEST {
            // (with very large letters there is hardly more than two lines)
            let one = if self.table { self.table() } else { c.arrange(self.chart, free(room.w.max(TURNS), room.h)) };
            let one = one.fill().least(0.0, LEAST);
            return column(vec![tabs(&self.pages).wide(), one]).gap(if room.h < 420.0 { 4.0 } else { 10.0 }).fill();
        }
        let crowd = self.crowd.as_ref().map(|(id, name)| press(*id, row(vec![label(name)])).plate(Plate::Tab));
        let more = self.more.as_ref().map(|(id, name, on)| press(*id, row(vec![label(name)])).plate(Plate::Tab).chosen(*on));
        // (where the names of the numbers are long the button stands below them; there is one at most)
        let line = turning([tabs(&self.subjects).wide()].into_iter().chain(more).chain(crowd).collect()).late().gap(12.0).align(Align::Center, Align::Start);
        if beside {
            let curves = column(vec![line, c.arrange(self.chart, free(room.w * 0.42, room.h))]).gap(14.0);
            // (as many columns as have room there: the long names of a few do not push the curves aside)
            return row(vec![self.table().width(Len::Part(0.56)).tall(), curves.width(Len::Fill(1.0)).tall()]).align(Align::Stretch, Align::Start).gap(28.0).fill();
        }
        // (of a large crowd some of it: the rest can be moved there. The room is only about so high: with less
        // the curves get lower first, and then the table: these shares are how it is told)
        let most = (room.h - TABS - LOWEST).max(260.0).min(whole);
        let table = self.table().height(Len::Fill(most / LEAST)).most(0.0, most).least(0.0, LEAST.min(most));
        column(vec![table, line, c.arrange(self.chart, free(room.w, room.h - most))]).gap(14.0).fill()
    }

    fn table(&self) -> Node {
        let least = ROW;
        let mut all = Vec::new();
        for e in &self.entries {
            let mut cells = Vec::new();
            let named = |name: &str, won: bool| {
                let wreath = won.then(|| sign(Sign::Laurel, 30.0));
                row([label(name).lines(1)].into_iter().chain(wreath).collect()).gap(8.0).align(Align::Center, Align::Start)
            };
            match e {
                Entry::Team { name, won, values } => {
                    cells.extend([space().height(Len::Fit), named(name, *won)]);
                    cells.extend((0..usize::from(self.tribes) + usize::from(self.fates)).map(|_| space().height(Len::Fit)));
                    cells.extend(values.iter().map(|v| aligned(label(v), 1.0)));
                    all.push(row(cells).plate(Plate::Quiet).pad(0.0, -6.0).least(0.0, least));
                }
                Entry::Player { id, number: n, color, name, tribe, fate, won, own, curve, values } => {
                    // (a ring without its colour: the curve is not shown)
                    let one = if *curve { disc(*color, usize::from(*n)) } else { hollow(usize::from(*n)) };
                    cells.extend([one, named(name, *won)]);
                    if self.tribes {
                        cells.push(note(tribe).lines(1));
                    }
                    if self.fates {
                        cells.push(note(fate).lines(1));
                    }
                    cells.extend(values.iter().map(|v| aligned(number(v), 1.0)));
                    let line = row(cells).plate(Plate::Row).pad(0.0, -6.0).least(0.0, least).chosen(*own);
                    all.push(if self.view.is_some() { press(*id, line).help(&self.help) } else { line });
                }
            }
        }
        node::table(self.scores, self.columns.clone(), all)
    }
}

impl Curves {
    /// `wide`, `high`: about so much room there is.
    fn arrange(&self, id: Id, (wide, high): (f32, f32)) -> Node {
        let chart = node::chart(self.chart.clone()).id(id).fill().least(0.0, LEAST);
        let Some((time, all)) = &self.says else { return chart };
        const NAME: f32 = 220.0;
        const NUMBER: f32 = 92.0;
        let size = disc_size(if all.iter().any(|x| x.0 > 9) { 2 } else { 1 });
        let below = |spare: f32| (((high - spare) / (size + 2.0)) as usize).clamp(1, READ);
        let beside = |part: f32| ((wide * part / (size + NUMBER + 30.0)) as usize).max(1);
        // within one half of the curves, so that the names at their ends and the times stay free;
        // where that is too small over these as well
        let within = below(150.0);
        let most = if all.len().div_ceil(within) <= beside(0.4) { within } else { below(72.0) };
        let own = |n: u8| self.chart.curves.iter().any(|c| c.strong && *c.text == *n.to_string());
        let says = |lines: usize| {
            let mut shown: Vec<_> = all.iter().collect();
            while shown.len() > lines * beside(0.9) {
                let last = shown.iter().rposition(|x| !own(x.0)).unwrap_or(shown.len() - 1);
                shown.remove(last);
            }
            // (without the name everybody is still known by colour and number)
            let columns = shown.len().div_ceil(lines) as f32;
            let longest = shown.iter().map(|x| x.2.chars().count()).max().unwrap_or(0) as f32 * 13.0;
            let named = columns * (size + NUMBER + 38.0 + longest.min(NAME)) + 40.0 < (wide - 130.0) * 0.4;
            let line = |(n, color, name, value): &&(u8, Color, Rc<str>, String)| {
                let one = disc(*color, usize::from(*n)).width(Len::Units(size)).height(Len::Units(size));
                let name = named.then(|| note(name).lines(1).most(NAME, 0.0));
                row([one, aligned(number(value), 1.0).width(Len::Units(NUMBER))].into_iter().chain(name).collect()).gap(8.0).align(Align::Center, Align::Start)
            };
            let columns: Vec<Node> = shown.chunks(lines).map(|some| column(some.iter().map(line).collect()).gap(2.0)).collect();
            // (beside the place somebody looks at, a little below the word of a mark)
            column(vec![label(time), row(columns).gap(22.0).align(Align::Start, Align::Start)]).gap(6.0).plate(Plate::Bubble).anchor(0.0, 0.12)
        };
        // (how high the curves are is known only when all is in its place: the first of these with room is shown)
        stack([chart].into_iter().chain((1..=most).rev().map(says)).collect()).fill()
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
        self.at.statistics = Shown { subject: self.at.statistics.subject, ..Shown::default() };
        self.world.result = Some(r);
        self.open(ui, "result");
    }

    pub(crate) fn result(&self) -> Page {
        let Some(r) = &self.world.result else {
            let act = vec![self.main("start", "to-start", None)];
            return Page::new("result", "result", &self.t("result")).with("act", Body::Items(Items::new("result-act", act)));
        };
        let title = self.t(match r.won {
            Some(true) => "victory",
            Some(false) => "defeat",
            None if r.running => "statistics",
            None => "result",
        });
        let mut p = Page::new("result", "result", &title);
        let time = self.played(r);
        let told = [Some(r.title.clone()), Some(time.clone()), self.winners(r)].into_iter().flatten().filter(|t| !t.is_empty());
        if r.text.is_empty() && !r.players.is_empty() {
            // room for the numbers
            p = p.note(&told.collect::<Vec<_>>().join(" · "));
        } else {
            p = p.with("story", Body::Story { title: r.title.as_str().into(), text: plain(format!("{time}\n\n{}", r.text).trim()).into(), pic: None });
        }
        if !r.players.is_empty() {
            let board = Rc::new(self.board(r));
            // (beside what a mission tells at its end there is about half of the page)
            let told = p.part("story").is_some();
            let within = move |room: &Room| match told {
                true => Room { w: room.w * 0.6, h: room.h - 2.0 * room.finger.max(60.0) - 130.0, ..*room },
                false => *room,
            };
            p = p.with("people", Body::Own(Rc::new(move |room| board.arrange(&within(room)))));
        }
        let mut act = Vec::new();
        let mut add = |on: bool, name: &str, key: &str, sign: Option<Sign>| {
            if on {
                act.push(if act.is_empty() { self.main(name, key, sign) } else { self.small(name, key, sign) });
            }
        };
        if let Some(e) = &self.world.ended {
            // (over the match itself; the next mission is behind it)
            add(true, "away", if e.mission { "to-campaign" } else { "to-start" }, None);
            add(true, "stay", if r.won == Some(true) { "play-on" } else { "look-on" }, None);
        } else if !r.running {
            // (from a running match the way back is all there is)
            add(r.next, "next", "next-mission", Some(Sign::Right));
            add(r.again, "again", "again", None);
            add(true, "start", "to-start", None);
            add(r.replay.is_some(), "watch", "watch-replay", None);
        }
        if r.rewatch {
            let from = self.tw("replay-from", &[("time", &clock(self.moment(r).into()))]);
            act.push(Item { name: from.into(), ..self.small("rewatch", "watch-replay", Some(Sign::Play)) });
        }
        let first = act.first().map_or(Id::NONE, |i| i.id);
        if !act.is_empty() {
            p = p.with("act", Body::Items(Items::new("result-act", act)));
        }
        p.first(first).hint(Action::Confirm, &self.t("hint-choose"))
    }

    /// From when somebody wants to see the match again: a moment they chose, or a minute before it
    /// was decided.
    fn moment(&self, r: &Outcome) -> u32 {
        let usual = || r.decided.map_or(0, |d| d.saturating_sub(60));
        self.at.statistics.pinned.unwrap_or_else(usual).min(r.seconds as u32)
    }

    /// The players whose curves are shown: all, or of a crowd the leading ones and those here.
    fn curves_shown(&self, r: &Outcome, c: &Course) -> Vec<u8> {
        if let Some(chosen) = &self.at.statistics.curves {
            return chosen.clone();
        }
        let own = |n: u8| r.players.iter().any(|p| p.number == n && p.here);
        let mut all: Vec<(bool, u32, u8)> = c.lines.iter().map(|l| (own(l.who.0), l.points.last().map_or(0, |p| p.1), l.who.0)).collect();
        if all.len() > CURVES {
            all.sort_by_key(|(own, high, n)| (!own, std::cmp::Reverse(*high), *n));
            all.truncate(CURVES);
        }
        all.into_iter().map(|a| a.2).collect()
    }

    /// The number that is shown in the course of the match, and of whom.
    pub fn curves_now(&self) -> (&str, Vec<u8>) {
        let now = self.world.result.as_ref().and_then(|r| Some((r, self.course(r)?)));
        now.map_or_else(Default::default, |(r, c)| (self.parts(r).map_or(c.name.as_str(), |t| t.name.as_str()), self.curves_shown(r, c)))
    }

    /// The number that is chosen.
    fn subject<'a>(&self, r: &'a Outcome) -> Option<&'a Course> {
        r.courses.get(self.at.statistics.subject.saturating_sub(1)).or(r.courses.first())
    }

    /// Whose curves are shown: its own, or those of its second view.
    fn course<'a>(&self, r: &'a Outcome) -> Option<&'a Course> {
        let c = self.subject(r)?;
        match &c.more {
            More::Course(x) if self.at.statistics.more => Some(x),
            _ => Some(c),
        }
    }

    /// The second view, if it is a table.
    fn parts<'a>(&self, r: &'a Outcome) -> Option<&'a Score> {
        match &self.subject(r)?.more {
            More::Table(t) if self.at.statistics.more => Some(t),
            _ => None,
        }
    }

    fn board(&self, r: &Outcome) -> Board {
        let at = &self.at.statistics;
        let (subject, course, parts) = (self.subject(r), self.course(r), self.parts(r));
        let shown = course.map_or_else(Vec::new, |c| self.curves_shown(r, c));
        let now = |c: &Course, n: u8| c.lines.iter().find(|l| l.who.0 == n).and_then(|l| l.points.last()).map(|p| p.1);
        let written = |c: &Course, v: Option<u32>| -> Rc<str> { v.map_or_else(|| "–".into(), |v| format!("{}{}", grouped(v), c.unit).into()) };
        // of each team that has more than one: its name before its players, and their sums
        let several = |t: u8| t > 0 && r.players.iter().filter(|p| p.team == t).count() > 1;
        let mut entries = Vec::new();
        let mut last = 0;
        for p in &r.players {
            if several(p.team) && p.team != last {
                let theirs = || r.players.iter().filter(|x| x.team == p.team);
                let sum = |c: &Course| match c.sums {
                    true => written(c, theirs().filter_map(|x| now(c, x.number)).reduce(u32::saturating_add)),
                    false => "".into(),
                };
                let goal = r.goal.iter().map(|_| "".into());
                entries.push(Entry::Team {
                    name: self.tw("team", &[("n", &p.team.to_string())]).into(),
                    won: theirs().any(|x| x.won),
                    values: goal.chain(r.courses.iter().map(sum)).collect(),
                });
            }
            last = p.team;
            let fate = match p.out {
                _ if p.won => self.t("fate-won"),
                Some(0) => self.t("fate-out"),
                Some(s) => self.tw("fate-out-at", &[("time", &clock(s.into()))]),
                None => String::new(),
            };
            let goal = r.goal.iter().map(|g| g.1.iter().find(|v| v.0 == p.number).map_or_else(|| "–".into(), |v| v.1.as_str().into()));
            entries.push(Entry::Player {
                id: self.id(&format!("score:{}", p.number)),
                number: p.number,
                color: color(p.color),
                name: p.name.as_str().into(),
                tribe: p.tribe.map_or_else(String::new, |t| self.tribe_name(t)).into(),
                fate: fate.into(),
                won: p.won && !several(p.team),
                own: p.here && r.players.len() > 1,
                curve: shown.contains(&p.number),
                values: goal.chain(r.courses.iter().map(|c| written(c, now(c, p.number)))).collect(),
            });
        }
        let tribes = r.players.iter().any(|p| p.tribe.is_some());
        let fates = r.players.iter().any(|p| p.won || p.out.is_some());
        let one = |t: &str, w: Len, least: f32, align: f32, drop: u8| Column { title: t.into(), w, least, align, drop, above: false };
        let mut columns = vec![one("", Len::Units(44.0), 44.0, 0.5, 0), one(&self.t("col-who"), Len::Fill(2.0), 180.0, 0.0, 0)];
        if tribes {
            columns.push(one(&self.t("col-tribe"), Len::Fill(1.0), 110.0, 0.0, 100));
        }
        if fates {
            columns.push(one(&self.t("col-end"), Len::Fill(1.2), 130.0, 0.0, 90));
        }
        columns.extend(r.goal.iter().map(|g| one(&g.0, Len::Fill(1.0), 90.0, 1.0, 0)));
        // (the number whose curves are shown always has its column)
        let spare = |c: &Course| if subject.is_some_and(|now| std::ptr::eq(now, c)) { 0 } else { c.spare };
        columns.extend(r.courses.iter().map(|c| one(if c.short.is_empty() { &c.name } else { &c.short }, Len::Fill(1.0), 78.0, 1.0, spare(c))));
        let crowd = course.filter(|c| parts.is_none() && c.lines.len() > CURVES).map(|c| {
            let all = shown.len() >= c.lines.len();
            let name = if all { self.t("curves-best") } else { self.t("curves-all") };
            (self.id(if all { "curves:best" } else { "curves:all" }), name)
        });
        let names = || r.courses.iter().map(|c| c.name.clone());
        // (a crowd has its own button there, and room for one)
        let many = subject.is_some_and(|c| c.lines.len() > CURVES);
        let more = subject.filter(|_| !many).and_then(|c| Some((self.id("more"), c.more.name()?.to_string(), at.more)));
        // (where only one thing at a time has room, and for a crowd, the second views follow the numbers)
        let second = seconds(r);
        let page = second.iter().position(|x| at.more && x.0 + 1 == at.subject).map_or(at.subject, |n| r.courses.len() + 1 + n);
        let all = || names().chain(second.iter().map(|x| x.1.to_string()));
        let entries_of_pages = [self.t("numbers-of-all")].into_iter().chain(all()).collect();
        let (subjects, chosen) = if many { (all().collect(), page) } else { (names().collect(), at.subject) };
        let view = match parts {
            Some(t) => Some(View::Parts(self.table_of(t))),
            None => course.map(|c| View::Curves(self.curves(r, c, &shown))),
        };
        Board {
            scores: self.id("scores"),
            chart: self.id("moment"),
            columns,
            tribes,
            fates,
            entries,
            subjects: self.pick("subject", "", subjects, chosen.saturating_sub(1)),
            pages: self.pick("table", "", entries_of_pages, page),
            crowd,
            more,
            help: self.t("curves-help"),
            view,
            table: at.subject == 0,
        }
    }

    /// What a number is made of.
    fn table_of(&self, t: &Score) -> Parts {
        let one = |t: &str, w: Len, least: f32, align: f32, drop: u8| Column { title: t.into(), w, least, align, drop, above: false };
        let mut columns = vec![one("", Len::Units(44.0), 44.0, 0.5, 0), one(&self.t("col-who"), Len::Fill(2.0), 180.0, 0.0, 0)];
        // (the first ones are the last to go)
        columns.extend((0..).zip(&t.columns).map(|(n, c)| one(c, Len::Fill(1.0), 90.0, 1.0, n)));
        let row = |(n, name, c, values): &(u8, String, u8, Vec<u32>)| (*n, color(*c), Rc::from(name.as_str()), values.iter().map(|v| grouped(*v)).collect());
        Parts { id: self.id("parts"), columns, rows: t.rows.iter().map(row).collect() }
    }

    fn curves(&self, r: &Outcome, c: &Course, shown: &[u8]) -> Curves {
        let own = |n: u8| r.players.iter().any(|p| p.number == n && p.here);
        let lines = || c.lines.iter().filter(|l| shown.contains(&l.who.0));
        let points = || lines().flat_map(|l| &l.points);
        let long = (r.seconds as u32).max(points().map(|p| p.0).max().unwrap_or(0)).max(60);
        let high = if c.shares { 100 } else { points().map(|p| p.1).max().unwrap_or(0).max(4) };
        // even numbers with room above the highest curve
        let step = if c.shares { 25 } else { round_step(high, 4) };
        let top = high.div_ceil(step).saturating_mul(step);
        const TIMES: [u32; 10] = [1, 2, 5, 10, 15, 30, 60, 120, 300, 600];
        let time = TIMES.into_iter().find(|t| long / 60 / t <= 8).unwrap_or(long / 480);
        let when = |minutes: u32| match time < 30 {
            true => self.tw("axis-minutes", &[("n", &minutes.to_string())]),
            false => self.tw("axis-hours", &[("n", &format!("{}:{:02}", minutes / 60, minutes % 60))]),
        };
        let across = |second: u32| second as f32 / long as f32;
        let place = |p: &(u32, u32)| (across(p.0), p.1 as f32 / top as f32);
        let curve = |l: &Line| Curve {
            color: color(l.who.2),
            text: l.who.0.to_string().into(),
            name: if shown.len() <= CURVES { brief(&l.who.1) } else { "".into() },
            points: l.points.iter().map(place).collect(),
            strong: own(l.who.0),
        };
        // (their own lie over the others)
        let (mine, others): (Vec<&Line>, Vec<&Line>) = lines().partition(|l| own(l.who.0));
        let at = &self.at.statistics;
        let look = at.look.or(at.pinned).and_then(|s| nearest(c, s));
        let mut marks: Vec<(u32, String)> = at.pinned.map(|s| (s, clock(s.into()))).into_iter().collect();
        if let Some(d) = r.decided.filter(|d| at.pinned.is_none_or(|p| p.abs_diff(*d) > long / 6)) {
            marks.push((d, self.tw("decided", &[("time", &clock(d.into()))])));
        }
        let says = look.map(|s| {
            let mut all: Vec<(u32, &Line)> = lines().filter_map(|l| Some((value_at(l, s)?, l))).collect();
            all.sort_by_key(|(v, l)| (std::cmp::Reverse(*v), l.who.0));
            // (of a very large crowd those who lead then, and whoever is here)
            let most = 3 * READ;
            let kept = all.iter().enumerate().filter(|(n, (_, l))| *n < most || own(l.who.0)).map(|x| x.1);
            let line = |(v, l): &(u32, &Line)| {
                let v = if c.shares { share(c, *v, s) } else { *v };
                (l.who.0, color(l.who.2), brief(&l.who.1), format!("{}{}", grouped(v), c.unit))
            };
            (clock(s.into()), kept.map(line).collect())
        });
        let curves = match c.shares {
            true => stacked(c, shown, across),
            false => others.into_iter().rev().chain(mine).map(curve).collect(),
        };
        let chart = Chart {
            curves,
            up: (0..=top / step).map(|n| ((n * step) as f32 / top as f32, format!("{}{}", grouped(n * step), c.unit).into())).collect(),
            along: (0..=long / 60 / time).map(|n| (across(n * time * 60), when(n * time).into())).collect(),
            marks: marks.into_iter().map(|(s, t)| (across(s), t.into())).collect(),
            at: look.map(across),
            reads: true,
            filled: c.shares,
        };
        Curves { chart, says }
    }

    /// Whether the event was for this page.
    pub(crate) fn on_statistics(&mut self, e: &Event, name: &str) -> bool {
        let Some(r) = &self.world.result else { return false };
        match (&e.what, name) {
            (What::Choose(n), "table" | "subject") => {
                // (the first page is the table)
                let n = n + usize::from(name == "subject");
                let second = n.checked_sub(r.courses.len() + 1).and_then(|n| Some(seconds(r).get(n)?.0 + 1));
                let at = &mut self.at.statistics;
                (at.subject, at.more) = (second.unwrap_or(n), second.is_some());
            }
            (What::Press, "more") => {
                let at = &mut self.at.statistics;
                (at.subject, at.more) = (at.subject.max(1), !at.more);
            }
            (What::Point { at, grip }, "moment") => {
                let long = self.course(r).map_or(0, |c| c.lines.iter().flat_map(|l| &l.points).map(|p| p.0).max().unwrap_or(0)).max(r.seconds as u32).max(60);
                let second = self.course(r).and_then(|c| nearest(c, (at.0 * long as f32).round() as u32));
                self.at.statistics.look = second;
                if matches!(grip, Grip::Down | Grip::Move | Grip::Up) {
                    self.at.statistics.pinned = second;
                }
            }
            (What::Press, "curves:all") => self.at.statistics.curves = Some(r.players.iter().map(|p| p.number).collect()),
            (What::Press, "curves:best") => self.at.statistics.curves = None,
            (What::Press, "rewatch") => {
                let from = self.moment(r);
                match (&r.replay, &self.world.ended) {
                    (Some(id), None) => self.out(Out::WatchFrom(id.clone(), from)),
                    _ => self.out(Out::Rewatch(from)),
                }
            }
            (What::Press, "stay") => self.out(Out::Ended { leave: false }),
            (What::Press, n) => {
                let Some(n) = n.strip_prefix("score:").and_then(|n| n.parse::<u8>().ok()) else { return false };
                let Some(mut shown) = self.course(r).map(|c| self.curves_shown(r, c)) else { return true };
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
        for (high, step) in [(1, 1), (4, 1), (7, 2), (17, 5), (24, 10), (31, 10), (160, 50), (4999, 2000), (90_000, 50_000)] {
            assert_eq!(round_step(high, 4), step, "{high}");
        }
    }

    #[test]
    fn large_numbers_are_in_groups() {
        assert_eq!([0, 999, 9999, 12345, 1_234_567].map(grouped), ["0", "999", "9999", "12\u{a0}345", "1\u{a0}234\u{a0}567"]);
    }

    #[test]
    fn names_beside_curves_are_brief() {
        let all = ["Anna", "Computer (medium, cheats) 4", "Computer (easy)", "电脑（中等）3", "(Anna)", "Anna (", ""];
        assert_eq!(all.map(|n| brief(n).to_string()), ["Anna", "Computer 4", "Computer", "电脑3", "(Anna)", "Anna (", ""]);
    }

    /// Shares lie on each other up to the whole, also with some of them hidden and somebody who came later.
    #[test]
    fn shares_fill_the_whole() {
        let line = |n: u8, points: &[(u32, u32)]| Line { who: (n, format!("Player {n}"), n), points: points.to_vec() };
        let c = Course { shares: true, lines: vec![line(1, &[(0, 10), (60, 30)]), line(2, &[(0, 10), (60, 10)]), line(3, &[(60, 60)])], ..Course::default() };
        let heights = |shown: &[u8]| stacked(&c, shown, |s| s as f32 / 60.0).into_iter().map(|c| (c.text.to_string(), c.points)).collect::<Vec<_>>();
        let of = |t: &str, a: f32, b: f32| (t.to_string(), vec![(0.0, a), (1.0, b)]);
        assert_eq!(heights(&[1, 2, 3]), [of("1", 0.5, 0.3), of("2", 1.0, 0.4), of("3", 1.0, 1.0)]);
        assert_eq!(heights(&[2]), [of("2", 0.5, 0.1), of("…", 1.0, 1.0)]);
        assert_eq!([(30, 60), (60, 60), (10, 0)].map(|(v, s)| share(&c, v, s)), [30, 60, 50]);
        assert_eq!(share(&Course::default(), 0, 5), 0);
    }

    /// Nobody reads a number that was not there yet, or that of the next minute.
    #[test]
    fn a_moment_is_one_with_numbers() {
        let l = Line { who: (1, "Anna".into(), 0), points: vec![(60, 5), (120, 9), (150, 11)] };
        assert_eq!([0, 60, 119, 120, 500].map(|s| value_at(&l, s)), [None, Some(5), Some(5), Some(9), Some(11)]);
        let c = Course { lines: vec![l], ..Course::default() };
        assert_eq!([0, 85, 95, 140, 900].map(|s| nearest(&c, s)), [Some(60), Some(60), Some(120), Some(150), Some(150)]);
    }
}
