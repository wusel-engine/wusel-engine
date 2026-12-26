// SPDX-License-Identifier: GPL-3.0-or-later

//! What is drawn on the land for one player only: places where a building
//! fits, the building below the pointer, a work area.

use crate::names;
use std::collections::{BTreeMap, BTreeSet};
use wusel_s3::geo::Pos;
use wusel_s3::kinds::BuildingKind;
use wusel_s3::state::State;
use wusel_view_s3::grid::Visible;

/// Milliseconds of the game until a row of places is looked at again,
const AGE: u32 = 800;
/// and so many of them with a picture: a large view has thousands of places,
/// and each is compared with all points of a building.
const ROWS: usize = 6;

struct Row {
    columns: (i32, i32),
    looked: u32,
    marks: Vec<(u16, u16, f32)>,
}

/// Places for one kind of building, kept from picture to picture.
#[derive(Default)]
pub struct SiteMarks {
    about: Option<(u8, BuildingKind)>,
    rows: BTreeMap<i32, Row>,
    /// Dark houses of the last picture.
    houses: Vec<(u16, u16)>,
    /// The last question of [`Self::nearest`].
    asked: Option<((u16, u16), u32, Option<Pos>)>,
}

impl SiteMarks {
    pub fn forget(&mut self) {
        *self = Self::default();
    }

    fn begin(&mut self, player: u8, kind: BuildingKind) {
        if self.about != Some((player, kind)) {
            *self = Self { about: Some((player, kind)), ..Self::default() };
        }
    }

    /// The places in a view, and how much there is to dig: 0 nothing, 1 very
    /// much.
    pub fn update(
        &mut self,
        state: &State,
        player: u8,
        kind: BuildingKind,
        visible: &Visible,
    ) -> Vec<(u16, u16, f32)> {
        self.begin(player, kind);
        let Some(reader) = state.read() else { return Vec::new() };
        let (width, height) = state.size();
        let rows = (*visible.rows().start()).max(0)..=(*visible.rows().end()).min(height - 1);
        self.rows.retain(|y, _| rows.contains(y));
        let mut left = ROWS;
        let mut result = Vec::new();
        for y in rows {
            let columns = visible.columns(y);
            let columns = ((*columns.start()).max(0), (*columns.end()).min(width - 1));
            let known = self.rows.get(&y);
            let covers = known.is_some_and(|r| r.columns.0 <= columns.0 && r.columns.1 >= columns.1);
            let is_old = known.is_some_and(|r| !(r.looked..r.looked.saturating_add(AGE)).contains(&state.now));
            if !covers || is_old && left > 0 {
                left -= (covers && left > 0) as usize;
                // A little more, so that not every step to the side counts.
                let (from, to) = ((columns.0 - 8).max(0), (columns.1 + 8).min(width - 1));
                let effort = |x| Some((x as u16, y as u16, reader.site_effort(player, kind, Pos::new(x, y))?));
                let marks = (from..=to).filter_map(effort).map(|(x, y, e)| (x, y, e as f32 / 128.0)).collect();
                self.rows.insert(y, Row { columns: (from, to), looked: state.now, marks });
            }
            result.extend(self.rows.get(&y).into_iter().flat_map(|r| &r.marks));
        }
        result
    }

    /// The best of these places, see [`good`].
    pub fn houses(&mut self, places: &[(u16, u16, f32)]) -> &[(u16, u16)] {
        self.houses = good(places, &self.houses);
        &self.houses
    }

    /// Where the building would stand if the player clicked here.
    pub fn nearest(&mut self, state: &State, player: u8, kind: BuildingKind, at: (u16, u16)) -> Option<Pos> {
        self.begin(player, kind);
        if let Some((asked, now, answer)) = self.asked
            && (asked, now) == (at, state.now)
        {
            return answer;
        }
        let p = names::pos(wusel_ui_s3::game::Point { x: at.0, y: at.1 });
        let answer = state.read().and_then(|r| r.nearest_site(player, kind, p));
        self.asked = Some((at, state.now, answer));
        answer
    }
}

/// Suggested places are at least so far from each other.
pub const APART: i32 = 6;

/// Steps from one point to another.
pub fn distance(a: (u16, u16), b: (u16, u16)) -> i32 {
    names::pos(wusel_ui_s3::game::Point { x: a.0, y: a.1 }).distance(names::pos(wusel_ui_s3::game::Point { x: b.0, y: b.1 }))
}

/// Which of the places get a dark house: as many as fit with [`APART`] between them, chosen in the
/// order of the running original (all 22 of a picture of it come out right). Even rows come before
/// odd ones, there every fourth column before the ones beside it, and so row by row. Those in
/// `before` stay as long as they are places, so that nothing jumps when the view moves.
pub fn good(places: &[(u16, u16, f32)], before: &[(u16, u16)]) -> Vec<(u16, u16)> {
    let mut all: Vec<(u16, u16)> = places.iter().map(|p| (p.0, p.1)).collect();
    all.sort_unstable_by_key(|&(x, y)| (y % 2, x % 4, y, x));
    let there: BTreeSet<(u16, u16)> = all.iter().copied().collect();
    let part = |p: (u16, u16)| (p.0 as i32 / APART, p.1 as i32 / APART);
    let mut taken: BTreeMap<(i32, i32), Vec<(u16, u16)>> = BTreeMap::new();
    let mut good = Vec::new();
    for p in before.iter().copied().filter(|p| there.contains(p)).chain(all) {
        let (column, row) = part(p);
        let mut around = (-1..=1).flat_map(|x| (-1..=1).map(move |y| (column + x, row + y)));
        if around.all(|n| taken.get(&n).is_none_or(|near| near.iter().all(|&q| distance(p, q) >= APART))) {
            taken.entry((column, row)).or_default().push(p);
            good.push(p);
        }
    }
    good
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::trial;
    use wusel_s3::command::Command;
    use wusel_s3::kinds::People;
    use wusel_s3::state::Options;

    #[test]
    fn places_change_with_the_land() {
        let mut state = trial::meadow((96, 96), &[People::Roman], Options::default());
        let visible = Visible::new([-800.0, 0.0, 1600.0, 900.0], 60.0);
        let mut marks = SiteMarks::default();
        let kind = BuildingKind::Lumberjack;
        let before = marks.update(&state, 0, kind, &visible);
        let all = (0..96).flat_map(|y| (0..96).map(move |x| Pos::new(x, y)));
        let count = all.filter(|&p| state.read().unwrap().can_build(0, kind, p)).count();
        assert!(!before.is_empty() && before.len() == count, "{} {count}", before.len());
        // A house stands where there was a place; after a while the marks know.
        let (x, y, _) = before[0];
        let there = marks.nearest(&state, 0, kind, (x, y)).unwrap();
        state.apply(0, &Command::Build { kind, at: there }).unwrap();
        for _ in 0..200 {
            state.step();
            marks.update(&state, 0, kind, &visible);
        }
        let after = marks.update(&state, 0, kind, &visible);
        assert!(after.len() < before.len() && !after.contains(&before[0]));
    }

    #[test]
    fn good_places_are_apart() {
        let all: Vec<(u16, u16, f32)> = (0..60).flat_map(|y| (0..60).map(move |x| (x, y, 0.5))).collect();
        let found = good(&all, &[]);
        assert!(found.len() > 60, "{found:?}");
        for (i, &a) in found.iter().enumerate() {
            assert!(found[..i].iter().all(|&b| distance(a, b) >= APART));
        }
        assert!(all.iter().all(|p| found.iter().any(|&q| distance((p.0, p.1), q) < APART)), "there is room for more");
        // the view moves, or something stands on one of them: the others stay
        let right: Vec<_> = all.iter().copied().filter(|p| p.0 >= 9 && (p.0, p.1) != found[5]).collect();
        let after = good(&right, &found);
        assert!(found.iter().filter(|p| p.0 >= 9 && **p != found[5]).all(|p| after.contains(p)));
        assert_eq!(good(&[(5, 5, 0.9)], &[]), [(5, 5)]);
    }

    /// East of the start on "384-2-Artokia", for the Romans' stonecutter: rows of places (row, from
    /// and to column) and where the original showed its houses.
    #[test]
    fn houses_as_in_the_original() {
        const PLACES: [(u16, u16, u16); 41] = [
            (300, 281, 281), (301, 281, 282), (302, 281, 282), (303, 282, 282), (304, 283, 283), (305, 283, 283),
            (306, 283, 284), (307, 283, 284), (308, 283, 285), (309, 283, 286), (310, 282, 286), (311, 282, 286),
            (312, 283, 287), (313, 284, 288), (314, 285, 288), (315, 286, 288), (316, 286, 287), (317, 286, 288),
            (317, 290, 290), (317, 292, 292), (318, 286, 289), (318, 292, 292), (319, 286, 287), (319, 292, 292),
            (320, 286, 288), (320, 290, 290), (320, 292, 292), (321, 287, 288), (321, 290, 290), (321, 292, 292),
            (322, 289, 292), (323, 292, 292), (324, 292, 292), (325, 290, 292), (326, 290, 292), (327, 290, 291),
            (328, 291, 291), (329, 290, 291), (330, 290, 291), (331, 289, 289), (332, 289, 289),
        ];
        let places: Vec<_> = PLACES.iter().flat_map(|&(y, a, b)| (a..=b).map(move |x| (x, y, 0.0))).collect();
        assert_eq!(places.len(), 91);
        let mut found = good(&places, &[]);
        found.sort_unstable_by_key(|p| p.1);
        assert_eq!(found, [(281, 300), (284, 306), (284, 312), (288, 318), (292, 324), (289, 332)]);
    }
}
