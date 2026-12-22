// SPDX-License-Identifier: GPL-3.0-or-later

//! Trying a computer player inside the editor: what to try, the match that runs
//! ([`wusel_mind::preview`]), and the pictures made of it.

use std::time::{Duration, Instant};
use wusel_input::draw::Image;
use wusel_match::{GameId, Rulebook, files};
use wusel_mind::mind::Event;
use wusel_mind::preview::{COLORS, Numbers, Opponent, Preview, Report, Settings};
use wusel_mind::recipe::Recipe;
use wusel_mind::{play, styles};
use wusel_ui::draw::Pic;
use wusel_ui::node::id;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Against {
    Nobody,
    /// The computer player of the game itself.
    Own,
    /// Itself, as it was when the editor was opened.
    Before,
    /// One of the engine's styles, by its place among those of the game.
    Style(usize),
}

impl Against {
    /// By its place in the choice.
    pub fn of(n: usize) -> Against {
        match n {
            0 => Against::Nobody,
            1 => Against::Own,
            2 => Against::Before,
            n => Against::Style(n - 3),
        }
    }

    pub fn at(self) -> usize {
        match self {
            Against::Nobody => 0,
            Against::Own => 1,
            Against::Before => 2,
            Against::Style(n) => n + 3,
        }
    }
}

/// Which older version plays the same match.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Beside {
    Nothing,
    LastTry,
    /// As it was when the editor was opened.
    First,
}

impl Beside {
    pub const ALL: [Beside; 3] = [Beside::Nothing, Beside::LastTry, Beside::First];
}

/// Colours of the curves: this one and its opponent as on the map, and an older version.
pub const THIS: [u8; 3] = COLORS[0];
pub const OPPONENT: [u8; 3] = COLORS[1];
pub const BEFORE: [u8; 3] = COLORS[2];

/// Pixels of a curve and of a line that shows when something was.
const CURVE: (u32, u32) = (600, 200);
pub const CURVE_RATIO: f32 = CURVE.0 as f32 / CURVE.1 as f32;
const STRIP: (u32, u32) = (600, 20);
/// Pictures are not made more often than this while it plays.
const OFTEN: Duration = Duration::from_millis(100);

pub struct Trial {
    pub against: Against,
    /// 1 to 3.
    pub level: u8,
    pub minutes: u32,
    pub map: u32,
    pub beside: Beside,
    /// For a recipe with several games: in which it is tried.
    pub game: Option<GameId>,
    first: Recipe,
    last: Option<Recipe>,
    /// What plays or has played, and beside it an older version.
    runs: Vec<Preview>,
    /// The recipe that the first of them plays.
    pub(crate) played: Recipe,
    /// Minutes of that match in all, and whether somebody was against it.
    pub(crate) length: u32,
    pub(crate) alone: bool,
    /// Which minute is to be seen; `None`: the last there is.
    minute: Option<f32>,
    drawn: Option<Instant>,
    seen: Vec<(usize, bool)>,
    fresh: Vec<(Pic, Image)>,
}

impl Trial {
    pub fn new(first: Recipe) -> Trial {
        Trial {
            against: Against::Nobody,
            level: 2,
            minutes: 20,
            map: 1,
            beside: Beside::Nothing,
            game: None,
            played: first.clone(),
            first,
            last: None,
            runs: Vec::new(),
            length: 0,
            alone: true,
            minute: None,
            drawn: None,
            seen: Vec::new(),
            fresh: Vec::new(),
        }
    }

    /// `false`: the rules of the game are not there.
    pub fn begin(&mut self, recipe: &Recipe, book: Option<&Rulebook>) -> bool {
        let Some(game) = self.game(recipe, book) else { return false };
        let book = book.cloned().unwrap_or_default();
        let opponent = match self.against {
            Against::Nobody => Opponent::Nobody,
            Against::Own => Opponent::Computer(play::usual(game, self.level)),
            Against::Before => Opponent::Mind(Box::new(self.first.clone()), self.level),
            Against::Style(n) => match styles::of(game).into_iter().nth(n) {
                Some(s) => Opponent::Mind(Box::new(s.recipe()), self.level),
                // (it was chosen for another game)
                None => Opponent::Computer(play::usual(game, self.level)),
            },
        };
        let settings = Settings { game, level: self.level, opponent, minutes: self.minutes, seed: self.map, ..Settings::default() };
        let older = match self.beside {
            Beside::Nothing => None,
            Beside::LastTry => self.last.clone(),
            Beside::First => Some(self.first.clone()),
        };
        // (dropping the old ones stops them)
        self.runs = std::iter::once(recipe.clone()).chain(older).map(|r| Preview::start(r, settings.clone(), book.clone())).collect();
        (self.played, self.last) = (recipe.clone(), Some(recipe.clone()));
        (self.length, self.alone) = (self.minutes, self.against == Against::Nobody);
        (self.minute, self.drawn, self.seen) = (None, None, Vec::new());
        true
    }

    /// The game it is tried in: the chosen one, or the first whose files are there.
    pub fn game(&self, recipe: &Recipe, book: Option<&Rulebook>) -> Option<GameId> {
        let games = games_here(recipe, book);
        self.game.filter(|g| games.contains(g)).or(games.first().copied())
    }

    pub fn stop(&mut self) {
        self.runs.iter().for_each(Preview::cancel);
    }

    pub fn is_running(&self) -> bool {
        self.runs.iter().any(|r| r.report().end.is_none())
    }

    pub fn reports(&self) -> Vec<&Report> {
        self.runs.iter().map(Preview::report).collect()
    }

    /// The minute that is to be seen, and the last there is.
    pub fn minute(&self) -> (f32, f32) {
        let last = self.runs.first().map_or(0, |r| r.report().seconds) as f32 / 60.0;
        (self.minute.map_or(last, |m| m.min(last)), last)
    }

    pub fn show_minute(&mut self, m: f32) {
        let last = self.minute().1;
        // at the end it follows a match that goes on
        self.minute = (m < last - 0.25).then_some(m);
        self.draw();
    }

    /// `true`: there is something new to be seen.
    pub fn tick(&mut self) -> bool {
        let now: Vec<(usize, bool)> = self.runs.iter_mut().map(|r| r.look()).map(|r| (r.points.len(), r.end.is_some())).collect();
        let ended = now.iter().all(|n| n.1);
        if now == self.seen || (!ended && self.drawn.is_some_and(|d| d.elapsed() < OFTEN)) {
            return false;
        }
        self.seen = now;
        self.drawn = Some(Instant::now());
        self.draw();
        true
    }

    /// A picture under a name that is there already takes the place of the old one.
    pub fn take_pictures(&mut self) -> Vec<(Pic, Image)> {
        std::mem::take(&mut self.fresh)
    }

    /// Make all pictures anew.
    fn draw(&mut self) {
        let (minute, _) = self.minute();
        let second = (minute * 60.0) as u32;
        let mut fresh = Vec::new();
        for (i, r) in self.runs.iter().enumerate() {
            let pictures = &r.report().pictures;
            if let Some(p) = pictures.iter().rev().find(|p| p.second <= second).or(pictures.first()) {
                fresh.push((map_pic(i), Image { w: p.width as u32, h: p.height as u32, rgba: p.pixels.clone() }));
            }
        }
        let Some(report) = self.runs.first().map(Preview::report) else { return };
        let end = self.length.max(1) * 60;
        for c in 0..4 {
            let of = |r: &Report, player: usize| -> Vec<(u32, u32)> {
                r.points.iter().filter_map(|p| Some((p.second, value(p.players.get(player)?, c)))).collect()
            };
            let mut lines = Vec::new();
            if let Some(b) = self.runs.get(1) {
                lines.push((of(b.report(), 0), BEFORE));
            }
            if !self.alone {
                lines.push((of(report, 1), OPPONENT));
            }
            // on top: this is what it is about
            lines.push((of(report, 0), THIS));
            fresh.push((curve_pic(c), curve(&lines, end, second)));
        }
        let mut spans = vec![Vec::new(); self.played.plan.len()];
        for (s, from, to) in report.stages() {
            if let Some(s) = spans.get_mut(s) {
                s.push((from, to));
            }
        }
        for (i, s) in spans.iter().enumerate() {
            fresh.push((stage_pic(i), strip(s, end, second)));
        }
        for i in 0..self.played.rules.len() {
            let when: Vec<(u32, u32)> = report.rule(i).into_iter().map(|t| (t, t)).collect();
            fresh.push((rule_pic(i), strip(&when, end, second)));
        }
        for (pic, image) in fresh {
            self.fresh.retain(|f| f.0 != pic);
            self.fresh.push((pic, image));
        }
    }

    /// Why a rule did not work, the last time that it did not.
    pub fn trouble(&self, rule: usize) -> Option<wusel_mind::words::Why> {
        let events = &self.runs.first()?.report().events;
        events.iter().rev().find_map(|e| match e.1 {
            Event::Not(r, _, why) if r == rule => Some(why),
            _ => None,
        })
    }

    /// Buildings that found no place, each once.
    pub fn without_place(&self) -> Vec<&'static str> {
        let mut out = Vec::new();
        for e in self.runs.first().map_or(&[][..], |r| &r.report().events) {
            if let Event::NoPlace(b) = e.1
                && !out.contains(&b)
            {
                out.push(b);
            }
        }
        out
    }
}

/// Can matches of this game be played here?
pub fn is_here(game: GameId, book: Option<&Rulebook>) -> bool {
    match game {
        GameId::S4 => book.is_some_and(|b| b.s4.is_some()),
        g => files::folder(g).is_some(),
    }
}

/// Games of a recipe in which it can be tried.
pub fn games_here(recipe: &Recipe, book: Option<&Rulebook>) -> Vec<GameId> {
    recipe.game_ids().into_iter().filter(|g| play::GAMES.contains(g) && is_here(*g, book)).collect()
}

pub fn map_pic(run: usize) -> Pic {
    id("mind map").at(run)
}
pub fn curve_pic(n: usize) -> Pic {
    id("mind curve").at(n)
}
pub fn stage_pic(n: usize) -> Pic {
    id("mind stage").at(n)
}
pub fn rule_pic(n: usize) -> Pic {
    id("mind rule").at(n)
}

/// Land, buildings, soldiers, goods.
pub fn value(n: &Numbers, curve: usize) -> u32 {
    [n.land, n.buildings, n.soldiers, n.goods][curve]
}

/// The top of a curve's scale: a round number that is not less than `most`.
pub fn top(most: u32) -> u32 {
    let most = most.max(4);
    let ten = 10u32.pow(most.ilog10());
    [1, 2, 4, 5, 8].into_iter().filter_map(|n| ten.checked_mul(n)).find(|t| *t >= most).unwrap_or_else(|| ten.saturating_mul(10))
}

/// The highest number of a curve, over all that it shows.
pub fn most(reports: &[&Report], alone: bool, c: usize) -> u32 {
    let of = |r: &Report, players: usize| r.points.iter().flat_map(|p| p.players.iter().take(players).map(|n| value(n, c)).collect::<Vec<_>>()).max();
    let first = reports.first().and_then(|r| of(r, if alone { 1 } else { 2 }));
    let older = reports.get(1).and_then(|r| of(r, 1));
    first.max(older).unwrap_or(0)
}

// ------------------------------------------------------------------ drawing

/// Lines of the scale and of the time: seen on light and on dark paper.
const GREY: [u8; 3] = [128, 128, 128];

fn blank((w, h): (u32, u32)) -> Image {
    Image { w, h, rgba: vec![0; (w * h * 4) as usize] }
}

/// One pixel, `a` 0 to 1, over what is there.
fn dot(m: &mut Image, x: i32, y: i32, c: [u8; 3], a: f32) {
    if x < 0 || y < 0 || x >= m.w as i32 || y >= m.h as i32 || a <= 0.0 {
        return;
    }
    let p = &mut m.rgba[(y as usize * m.w as usize + x as usize) * 4..][..4];
    let (a, under) = (a.min(1.0), f32::from(p[3]) / 255.0);
    let all = a + under * (1.0 - a);
    for k in 0..3 {
        p[k] = ((f32::from(c[k]) * a + f32::from(p[k]) * under * (1.0 - a)) / all).round() as u8;
    }
    p[3] = (all * 255.0).round() as u8;
}

fn block(m: &mut Image, x: (i32, i32), y: (i32, i32), c: [u8; 3], a: f32) {
    for py in y.0..y.1 {
        for px in x.0..x.1 {
            dot(m, px, py, c, a);
        }
    }
}

/// A line between two points with soft edges.
fn line(m: &mut Image, a: (f32, f32), b: (f32, f32), wide: f32, c: [u8; 3]) {
    let r = wide / 2.0 + 1.0;
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let long = (dx * dx + dy * dy).max(1e-6);
    for y in (a.1.min(b.1) - r).floor() as i32..=(a.1.max(b.1) + r).ceil() as i32 {
        for x in (a.0.min(b.0) - r).floor() as i32..=(a.0.max(b.0) + r).ceil() as i32 {
            let (px, py) = (x as f32 - a.0, y as f32 - a.1);
            let t = ((px * dx + py * dy) / long).clamp(0.0, 1.0);
            // what belongs to the next piece is drawn by that one
            if t >= 1.0 && long > 1.0 {
                continue;
            }
            let away = ((px - t * dx).powi(2) + (py - t * dy).powi(2)).sqrt();
            dot(m, x, y, c, wide / 2.0 + 0.5 - away);
        }
    }
}

/// Curves over the time of the match up to `end`, with a mark at `now`. The last is on top.
fn curve(lines: &[(Vec<(u32, u32)>, [u8; 3])], end: u32, now: u32) -> Image {
    let mut m = blank(CURVE);
    let (w, h) = (CURVE.0 as f32 - 6.0, CURVE.1 as f32 - 8.0);
    let high = top(lines.iter().flat_map(|l| l.0.iter().map(|p| p.1)).max().unwrap_or(0)) as f32;
    let at = |(t, v): (u32, u32)| (3.0 + t as f32 / end as f32 * w, 4.0 + h - v as f32 / high * h);
    for part in 0..=4 {
        let y = (4.0 + h * part as f32 / 4.0) as i32;
        block(&mut m, (0, CURVE.0 as i32), (y, y + 1), GREY, if part == 4 { 0.7 } else { 0.25 });
    }
    let x = at((now, 0)).0 as i32;
    block(&mut m, (x, x + 2), (0, CURVE.1 as i32), GREY, 0.6);
    for (points, c) in lines {
        for p in points.windows(2) {
            line(&mut m, at(p[0]), at(p[1]), 4.0, *c);
        }
    }
    m
}

/// When something was: a bar from … to, or a mark for a moment.
fn strip(spans: &[(u32, u32)], end: u32, now: u32) -> Image {
    let mut m = blank(STRIP);
    let (w, h) = (STRIP.0 as i32, STRIP.1 as i32);
    let at = |t: u32| (t.min(end) as f32 / end as f32 * (w - 6) as f32) as i32;
    block(&mut m, (0, w), (h / 2 - 1, h / 2 + 1), GREY, 0.35);
    for (from, to) in spans {
        block(&mut m, (at(*from), at(*to) + 6), (2, h - 2), THIS, 1.0);
    }
    let x = at(now) + 2;
    block(&mut m, (x, x + 2), (0, h), GREY, 0.8);
    m
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scales_are_round() {
        assert_eq!([0, 4, 5, 9, 10, 11, 39, 41, 81, 3500].map(top), [4, 4, 5, 10, 10, 20, 40, 50, 100, 4000]);
    }

    #[test]
    fn a_curve_goes_up() {
        let m = curve(&[(vec![(0, 0), (300, 50), (600, 100)], THIS)], 600, 300);
        let blue = |x: u32, y: u32| m.rgba[((y * m.w + x) * 4) as usize..][..3] == THIS;
        let row = |x: u32| (0..m.h).find(|y| blue(x, *y));
        let (left, middle, right) = (row(6), row(240), row(470));
        assert!(left > middle && middle > right && right.is_some(), "{left:?} {middle:?} {right:?}");
        // it ends on the edge without leaving the picture
        assert_eq!(m.rgba.len(), (m.w * m.h * 4) as usize);
    }

    #[test]
    fn a_strip_shows_moments() {
        let m = strip(&[(60, 60), (300, 600)], 600, 0);
        let on = |x: u32| m.rgba[((10 * m.w + x) * 4) as usize..][..3] == THIS;
        assert!(on(62) && !on(200) && on(400) && on(598));
    }

    #[test]
    fn choices_go_both_ways() {
        for n in 0..12 {
            assert_eq!(Against::of(n).at(), n);
        }
    }
}
