// SPDX-License-Identifier: GPL-3.0-or-later

//! What is to be done, one after the other. A job that cannot go on yet waits, and the others
//! have their turn.

use std::collections::VecDeque;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Job<T> {
    pub what: T,
    /// Not before this tick.
    pub due: u32,
    /// How often it has been put off.
    pub tries: u32,
}

#[derive(Clone, Debug)]
pub struct Jobs<T> {
    list: VecDeque<Job<T>>,
    limit: usize,
}

impl<T> Jobs<T> {
    /// At most `limit` jobs; what comes after that is forgotten. Nobody has so much to do
    /// that the brain would not think of it again.
    pub fn new(limit: usize) -> Self {
        Self { list: VecDeque::new(), limit }
    }

    pub fn len(&self) -> usize {
        self.list.len()
    }

    pub fn is_empty(&self) -> bool {
        self.list.is_empty()
    }

    pub fn iter(&self) -> impl Iterator<Item = &T> {
        self.list.iter().map(|job| &job.what)
    }

    pub fn push(&mut self, what: T) {
        if self.list.len() < self.limit {
            self.list.push_back(Job { what, due: 0, tries: 0 });
        }
    }

    /// Before all others.
    pub fn push_first(&mut self, what: T) {
        self.list.push_front(Job { what, due: 0, tries: 0 });
        self.list.truncate(self.limit);
    }

    /// Takes out the first job whose time has come.
    pub fn next(&mut self, now: u32) -> Option<Job<T>> {
        let i = self.list.iter().position(|job| job.due <= now)?;
        self.list.remove(i)
    }

    /// Puts a job back that can go on at `due` at the earliest.
    pub fn later(&mut self, job: Job<T>, due: u32) {
        if self.list.len() < self.limit {
            self.list.push_back(Job { due, tries: job.tries + 1, ..job });
        }
    }

    pub fn clear(&mut self) {
        self.list.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn waiting_jobs_let_others_pass() {
        let mut jobs = Jobs::new(3);
        jobs.push('a');
        jobs.push('b');
        jobs.push_first('c');
        jobs.push('d');
        assert_eq!(jobs.iter().collect::<String>(), "cab");
        let c = jobs.next(5).unwrap();
        jobs.later(c, 8);
        assert_eq!(jobs.next(5).map(|j| j.what), Some('a'));
        assert_eq!(jobs.next(5).map(|j| j.what), Some('b'));
        assert_eq!(jobs.next(7), None);
        assert_eq!(jobs.next(8), Some(Job { what: 'c', due: 8, tries: 1 }));
        assert!(jobs.is_empty());
    }
}
