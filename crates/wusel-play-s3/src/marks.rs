// SPDX-License-Identifier: GPL-3.0-or-later

//! What is drawn on the land for one player only: places where a building
//! fits, the building below the pointer, a work area.

use crate::names;
use std::collections::BTreeMap;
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
                let marks = (from..=to).filter_map(effort).map(|(x, y, e)| (x, y, e as f32 / 127.0)).collect();
                self.rows.insert(y, Row { columns: (from, to), looked: state.now, marks });
            }
            result.extend(self.rows.get(&y).into_iter().flat_map(|r| &r.marks));
        }
        result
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
}
