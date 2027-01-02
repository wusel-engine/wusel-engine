// SPDX-License-Identifier: GPL-3.0-or-later

//! A lesson of Settlers II at this screen: which task it is at, and its words. What is done is looked
//! up in the match and on the screen; the lesson itself changes nothing. The tasks are those of
//! [`wusel_match::setup::lessons`], their texts `s2-lesson-…`.

use crate::tr::text;
use crate::ui::lesson_window::Way;
use wusel_match::setup::lessons::{self, COUNT, Seen, Task};
use wusel_play_s2::lesson::{Looked, Outlook};
use wusel_play_s2::{names, table as play};
use wusel_s2::State;
use wusel_ui_s2::game;

/// Seconds between two looks at the match.
const PAUSE: f32 = 0.25;

pub(super) struct Lesson {
    /// From 1.
    number: usize,
    tasks: &'static [Task],
    done: usize,
    /// What the people here looked at when it began, by seat; empty: nobody has looked yet.
    first: Vec<Option<Outlook>>,
    /// Seconds until the next look.
    wait: f32,
    /// The client knows that it is over.
    told: bool,
}

impl Lesson {
    /// `None`: this mission is no lesson of Settlers II.
    pub fn new(campaign: &str, mission: &str) -> Option<Self> {
        let tasks = (campaign == lessons::CAMPAIGN).then(|| lessons::tasks(mission).ok()).flatten()?;
        Some(Self { number: mission.parse().ok()?, tasks, done: 0, first: Vec::new(), wait: 0.0, told: false })
    }

    /// Before each picture. True once: everything is done.
    pub fn follow(&mut self, table: &mut play::Table, state: &State, dt: f32) -> bool {
        self.wait -= dt;
        if self.wait > 0.0 && table.client().lesson.is_some() {
            return false;
        }
        self.wait = PAUSE;
        let seats = table.seats().count();
        if self.first.len() != seats {
            self.first = (0..seats).map(|n| table.outlook(n)).collect();
        }
        let looked: Vec<Looked> = (0..).zip(&self.first).filter_map(|(n, first)| Some(table.looked(state, n, (*first)?))).collect();
        self.go_on(state, &looked);
        table.client().lesson = Some(self.words(state));
        self.done == self.tasks.len() && !std::mem::replace(&mut self.told, true)
    }

    /// Passes over every task that is done by now, one after the other. In a savegame these can be many.
    fn go_on(&mut self, state: &State, looked: &[Looked]) {
        let seen = |what: Seen| {
            looked.iter().any(|l| match what {
                Seen::Moved => l.moved,
                Seen::Zoomed => l.zoomed,
                Seen::Map => l.map,
                Seen::Store => l.store,
                Seen::Aid => l.aid,
            })
        };
        while self.tasks.get(self.done).is_some_and(|t| t.need.is_met(state, seen)) {
            self.done += 1;
        }
    }

    fn words(&self, state: &State) -> game::Lesson {
        let now = self.tasks.get(self.done);
        let key = |n: usize| format!("s2-lesson-{}-{}", self.number, n + 1);
        let way = |way: &Way| match way {
            Way::Next => tr!("lesson-next-one"),
            Way::Again => tr!("lesson-again"),
            Way::Menu => tr!("lesson-menu"),
        };
        game::Lesson {
            id: (self.number * 100 + self.done) as u64,
            title: tr!("lesson-number", n = self.number, of = COUNT),
            tasks: (0..self.tasks.len()).map(|n| text(&key(n))).collect(),
            done: self.done,
            text: if now.is_some() { text(&format!("{}-how", key(self.done))) } else { tr!("s2-lesson-over") },
            at: now.and_then(|t| t.place(state)).map(names::point),
            show: tr!("lesson-show"),
            ways: if now.is_some() { Vec::new() } else { self.ways().iter().map(way).collect() },
        }
    }

    /// Where one can go from here once it is over.
    fn ways(&self) -> &'static [Way] {
        if self.number < COUNT { &[Way::Next, Way::Again, Way::Menu] } else { &[Way::Again, Way::Menu] }
    }

    /// The way behind a button of the window.
    pub fn way(&self, button: usize) -> Option<Way> {
        self.ways().get(button).copied()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wusel_match::GameId;
    use wusel_match::setup::lessons::{CAMPAIGN, LESSONS};
    use wusel_match::setup::{Device, MapData, Setup, Wish};

    #[test]
    fn every_task_has_its_words() {
        for (n, tasks) in (1..).zip(LESSONS) {
            for i in 1..=tasks.len() {
                for key in [format!("s2-lesson-{n}-{i}"), format!("s2-lesson-{n}-{i}-how")] {
                    assert!(crate::tr::has(&key), "{key}");
                }
            }
            assert!(!crate::tr::has(&format!("s2-lesson-{n}-{}", tasks.len() + 1)));
        }
    }

    #[test]
    fn only_lessons_of_settlers_ii() {
        assert!(Lesson::new(CAMPAIGN, "1").is_some());
        assert!(Lesson::new(CAMPAIGN, "9").is_none());
        assert!(Lesson::new("s2:roman", "1").is_none());
        // from the last one there is no next
        let all = |n: &str| Lesson::new(CAMPAIGN, n).unwrap().ways().to_vec();
        assert_eq!(all("1"), [Way::Next, Way::Again, Way::Menu]);
        assert_eq!(all("8"), [Way::Again, Way::Menu]);
    }

    /// The first lesson, which needs nothing but the screen.
    #[test]
    fn one_thing_after_the_other() {
        let data = MapData::open(GameId::S2, &lessons::path(1)).unwrap();
        let mut setup = Setup::for_map(&data, "a lesson", "Host", vec![GameId::S2]).unwrap();
        setup.apply(0, Wish::Join { local: 0, name: "Ann".into(), device: Device::Mouse });
        setup.set_mission(&data, CAMPAIGN, "1", 0).unwrap();
        let m = setup.begin(&data, Some(&lessons::path(1)), &Default::default(), 1).unwrap();
        let state = m.s2().unwrap();
        let mut lesson = Lesson::new(CAMPAIGN, "1").unwrap();
        lesson.go_on(state, &[Looked::default()]);
        assert_eq!(lesson.done, 0);
        // what comes later does not count yet
        lesson.go_on(state, &[Looked { map: true, ..Looked::default() }]);
        assert_eq!(lesson.done, 0);
        lesson.go_on(state, &[Looked { moved: true, zoomed: true, ..Looked::default() }]);
        assert_eq!(lesson.done, 2);
        let words = lesson.words(state);
        assert!(words.ways.is_empty() && !words.is_over() && words.tasks.len() == 5);
        // (somebody else at this screen does the rest)
        lesson.go_on(state, &[Looked::default(), Looked { map: true, store: true, aid: true, ..Looked::default() }]);
        let words = lesson.words(state);
        assert!(words.is_over() && words.at.is_none() && words.ways.len() == 3);
    }
}
