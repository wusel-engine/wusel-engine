// Copyright (c) 2015 - 2017
//
// Ported from JSettlers (https://github.com/paulwedeck/settlers-remake), commit 6ad8c4230a4a
//
// SPDX-License-Identifier: GPL-3.0-or-later AND MIT

//! Whose turn is it? Everything that does something now and then has an
//! entry here. Entries of one slice are handled in the order they were made.

use crate::arena::{BuildingId, Key, MovableId, PartitionId};
use serde::{Deserialize, Serialize};

/// Length of one step of the simulation in milliseconds.
pub const SLICE: u32 = 25;
const SLOTS: usize = 1280;

/// Somebody who gets a turn.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename = "TimerTask")]
pub enum Task {
    /// The second number is the movable's `turn`. Entries with an older one
    /// are dropped.
    Movable(MovableId, u32),
    Building(BuildingId),
    Partition(PartitionId),
    /// Counting the professions in all partitions.
    Professions,
    Objects,
    Fog,
    /// Who has lost?
    Players,
    /// An arrow reaches its target.
    Arrow(Key),
    /// The same for the shot of a machine.
    Shot(Key),
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Timer {
    slots: Vec<Vec<Task>>,
    at: u32,
}

impl Default for Timer {
    fn default() -> Self {
        Timer { slots: vec![Vec::new(); SLOTS], at: 0 }
    }
}

impl Timer {
    /// Gives `task` a turn in `delay` milliseconds, but not in the current
    /// slice. Delays longer than half a minute are shortened to that: whoever
    /// waits longer looks at the clock.
    pub fn add(&mut self, task: Task, delay: u32) {
        let slices = (delay / SLICE).clamp(1, SLOTS as u32 - 1);
        self.slots[(self.at + slices) as usize % SLOTS].push(task);
    }

    /// Goes on by one slice and returns who gets a turn.
    pub fn next(&mut self) -> Vec<Task> {
        self.at = (self.at + 1) % SLOTS as u32;
        std::mem::take(&mut self.slots[self.at as usize])
    }

    /// Whether the task has a turn at some time.
    pub fn has(&self, task: Task) -> bool {
        self.slots.iter().any(|s| s.contains(&task))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn turns_come_in_time_and_in_order() {
        let mut t = Timer::default();
        t.add(Task::Objects, 100);
        t.add(Task::Fog, 100);
        t.add(Task::Professions, 1);
        assert_eq!(t.next(), [Task::Professions]);
        assert_eq!((t.next().len(), t.next().len()), (0, 0));
        assert_eq!(t.next(), [Task::Objects, Task::Fog]);
        t.add(Task::Fog, 40_000);
        assert_eq!((0..1278).map(|_| t.next().len()).sum::<usize>(), 0);
        assert_eq!(t.next(), [Task::Fog]);
    }
}
