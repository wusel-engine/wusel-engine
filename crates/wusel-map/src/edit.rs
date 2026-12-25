// SPDX-License-Identifier: GPL-3.0-or-later

//! The document being edited, with undo and redo.
//!
//! Every change goes through [`Editor`] and is written down as old and new
//! values, so undo needs to know nothing about tools: it puts the old values
//! back. A stroke is one step from [`Editor::begin`] to [`Editor::commit`];
//! a change made without them is a step of its own.

use crate::doc::{Document, Info, Layer, Thing};
use crate::grid::{Grid, Images, Symmetry, WhyNot};
use crate::{Error, Result, file};
use std::collections::VecDeque;

/// The change of one value at one point.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Cell {
    layer: Layer,
    at: u32,
    old: u16,
    new: u16,
}

#[derive(Debug, Clone, PartialEq)]
enum Change {
    /// Something added (`old` is `None`), removed or changed. The last thing
    /// takes the place of a removed one.
    Thing { at: usize, old: Option<Thing>, new: Option<Thing> },
    Info { old: Box<Info>, new: Box<Info> },
    /// A name added to the table.
    Name(String),
    /// The whole map: the packed one that is not shown.
    Whole(Vec<u8>),
}

#[derive(Debug, Clone, PartialEq)]
struct Step {
    /// What was done, for the undo button.
    label: String,
    id: u64,
    cells: Vec<Cell>,
    changes: Vec<Change>,
}

impl Step {
    /// About how much memory the step takes.
    fn bytes(&self) -> usize {
        let text = |i: &Info| -> usize {
            i.texts.iter().map(|t| t.text.len()).sum::<usize>()
                + i.script.as_ref().map_or(0, |s| s.source.len())
                + i.players.len() * 96
                + 256
        };
        let change = |c: &Change| match c {
            Change::Thing { .. } => 128,
            Change::Info { old, new } => text(old) + text(new),
            Change::Name(n) => n.len() + 32,
            Change::Whole(data) => data.len(),
        };
        self.cells.len() * size_of::<Cell>() + self.changes.iter().map(change).sum::<usize>() + 64
    }

    /// One entry for every value changed: the first old one and the last new
    /// one, and none if they are the same.
    fn merge(&mut self) {
        self.cells.sort_by_key(|c| (c.layer, c.at));
        self.cells.dedup_by(|next, first| {
            let same = (next.layer, next.at) == (first.layer, first.at);
            if same {
                first.new = next.new;
            }
            same
        });
        self.cells.retain(|c| c.old != c.new);
    }
}

/// What has changed since the engine last asked, so that it draws only that
/// again.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Changed {
    /// Everything has to be drawn again (another map or size).
    pub whole: bool,
    /// Points with other values, sorted.
    pub cells: Vec<u32>,
    /// Bits by [`Layer`]: the layers changed.
    pub layers: u32,
    pub things: bool,
    pub info: bool,
}

impl Changed {
    pub fn has(&self, layer: Layer) -> bool {
        self.whole || self.layers & 1 << layer as u32 != 0
    }

    pub fn is_empty(&self) -> bool {
        *self == Changed::default()
    }

    /// `tidied`: how many were left when that was last done. The list may grow to twice as many
    /// before it is done again: else a map with more points would be sorted for each of them.
    fn cell(&mut self, layer: Layer, at: u32, tidied: &mut usize) {
        self.layers |= 1 << layer as u32;
        self.cells.push(at);
        if self.cells.len() >= 2 * *tidied + (1 << 20) {
            self.tidy();
            *tidied = self.cells.len();
        }
    }

    fn tidy(&mut self) {
        self.cells.sort_unstable();
        self.cells.dedup();
    }
}

/// Undo keeps this much by default.
pub const UNDO_BYTES: usize = 64 << 20;

pub struct Editor {
    doc: Document,
    grid: Grid,
    /// The mirror images every tool paints as well.
    images: Images,
    undo: VecDeque<Step>,
    redo: Vec<Step>,
    open: Option<Step>,
    /// Memory of all steps in `undo` and `redo`.
    bytes: usize,
    limit: usize,
    changed: Changed,
    /// Points in `changed` when it was last tidied.
    tidied: usize,
    next_id: u64,
    /// The last step forgotten, 0 = none: the state before the first in `undo`.
    base: u64,
    /// Step after which the map was last saved.
    saved: u64,
    /// Size of the open step when it was last merged.
    merged: usize,
}

impl Editor {
    pub fn new(doc: Document) -> Self {
        let grid = doc.grid();
        Editor {
            doc,
            grid,
            images: Images::none(),
            undo: VecDeque::new(),
            redo: Vec::new(),
            open: None,
            bytes: 0,
            limit: UNDO_BYTES,
            changed: Changed { whole: true, ..Changed::default() },
            tidied: 0,
            next_id: 1,
            base: 0,
            saved: 0,
            merged: 0,
        }
    }

    pub fn doc(&self) -> &Document {
        &self.doc
    }

    /// Past undo, for making a new document out of this one.
    pub(crate) fn doc_mut(&mut self) -> &mut Document {
        &mut self.doc
    }

    pub fn into_doc(self) -> Document {
        self.doc
    }

    pub fn grid(&self) -> &Grid {
        &self.grid
    }

    pub fn images(&self) -> &Images {
        &self.images
    }

    /// Mirrors everything painted from now on.
    pub fn set_symmetry(&mut self, s: Symmetry) -> Result<(), WhyNot> {
        self.images = self.grid.symmetry(s)?;
        Ok(())
    }

    /// How much memory undo may take. The last step is always kept.
    pub fn set_undo_limit(&mut self, bytes: usize) {
        self.limit = bytes;
        self.forget();
    }

    /// Starts a step; everything until [`Editor::commit`] is undone at once.
    pub fn begin(&mut self, label: &str) {
        self.commit();
        self.open = Some(Step {
            label: label.to_owned(),
            id: 0,
            cells: Vec::new(),
            changes: Vec::new(),
        });
        self.merged = 0;
    }

    /// Whether a step is open, that is, a stroke is being painted.
    pub fn is_open(&self) -> bool {
        self.open.is_some()
    }

    /// Ends the step. Returns whether it changed anything.
    pub fn commit(&mut self) -> bool {
        let Some(mut step) = self.open.take() else { return false };
        step.merge();
        if step.cells.is_empty() && step.changes.is_empty() {
            return false;
        }
        step.cells.shrink_to_fit();
        step.id = self.next_id;
        self.next_id += 1;
        for old in self.redo.drain(..) {
            self.bytes -= old.bytes();
        }
        self.bytes += step.bytes();
        self.undo.push_back(step);
        self.forget();
        true
    }

    /// Takes back the open step as if it had never been.
    pub fn abort(&mut self) {
        if let Some(mut step) = self.open.take() {
            step.merge();
            self.apply(&mut step, false);
        }
    }

    fn forget(&mut self) {
        while self.bytes > self.limit && self.undo.len() + self.redo.len() > 1 {
            // the oldest one; what can be done again goes last
            let old = if self.undo.len() > 1 || self.redo.is_empty() {
                self.base = self.undo.front().map_or(0, |s| s.id);
                self.undo.pop_front()
            } else {
                Some(self.redo.remove(0))
            };
            self.bytes -= old.map_or(0, |s| s.bytes());
        }
    }

    /// Label of the step [`Editor::undo`] would take back.
    pub fn undo_label(&self) -> Option<&str> {
        self.undo.back().map(|s| s.label.as_str())
    }

    pub fn redo_label(&self) -> Option<&str> {
        self.redo.last().map(|s| s.label.as_str())
    }

    /// Takes back the last step (an open one is ended first).
    pub fn undo(&mut self) -> bool {
        self.commit();
        let Some(mut step) = self.undo.pop_back() else { return false };
        self.bytes -= step.bytes();
        self.apply(&mut step, false);
        self.bytes += step.bytes();
        self.redo.push(step);
        true
    }

    pub fn redo(&mut self) -> bool {
        self.commit();
        let Some(mut step) = self.redo.pop() else { return false };
        self.bytes -= step.bytes();
        self.apply(&mut step, true);
        self.bytes += step.bytes();
        self.undo.push_back(step);
        true
    }

    fn apply(&mut self, step: &mut Step, forward: bool) {
        for c in &step.cells {
            self.doc.put(c.layer, c.at as usize, if forward { c.new } else { c.old });
            self.changed.cell(c.layer, c.at, &mut self.tidied);
        }
        let n = step.changes.len();
        for i in 0..n {
            let change = &mut step.changes[if forward { i } else { n - 1 - i }];
            match change {
                Change::Thing { at, old, new } => {
                    let (from, to) = if forward { (old, new) } else { (new, old) };
                    self.swap_thing(*at, from.is_some(), to.clone());
                }
                Change::Info { old, new } => {
                    self.doc.info = if forward { new } else { old }.as_ref().clone();
                    self.changed.info = true;
                }
                Change::Name(name) => {
                    if forward {
                        self.doc.names.0.push(name.clone());
                    } else {
                        self.doc.names.0.pop();
                    }
                }
                Change::Whole(other) => {
                    // it was written by this program a moment ago
                    if let Ok(doc) = file::unpack(other) {
                        *other = file::pack(&self.doc);
                        self.show(doc);
                    }
                }
            }
        }
    }

    fn show(&mut self, doc: Document) {
        let size = doc.size();
        if (self.doc.size(), self.doc.ground()) != (size, doc.ground()) {
            self.grid = doc.grid();
            self.images =
                self.grid.symmetry(self.images.symmetry).unwrap_or_else(|_| Images::none());
        }
        self.doc = doc;
        self.changed = Changed { whole: true, info: true, things: true, ..Changed::default() };
        self.tidied = 0;
    }

    fn swap_thing(&mut self, at: usize, was_there: bool, new: Option<Thing>) {
        let things = &mut self.doc.things;
        match (was_there, new) {
            (true, Some(t)) => things[at] = t,
            (true, None) => {
                things.swap_remove(at);
            }
            (false, Some(t)) => {
                // the reverse of `swap_remove`
                things.push(t);
                let last = things.len() - 1;
                things.swap(at, last);
            }
            (false, None) => {}
        }
        self.changed.things = true;
    }

    /// Runs `f` as a step of its own unless one is open.
    pub(crate) fn step<T>(&mut self, label: &str, f: impl FnOnce(&mut Self) -> T) -> T {
        let own = self.open.is_none();
        if own {
            self.begin(label);
        }
        let out = f(self);
        if own {
            self.commit();
        }
        out
    }

    /// Changes one value. Tools do more, such as keeping terrains that touch
    /// each other allowed; this does not.
    pub fn set(&mut self, layer: Layer, at: usize, new: u16) {
        let old = self.doc.get(layer, at);
        if old == new || at >= self.doc.cells() {
            return;
        }
        self.step("change", |e| {
            e.doc.put(layer, at, new);
            e.changed.cell(layer, at as u32, &mut e.tidied);
            if let Some(step) = &mut e.open {
                step.cells.push(Cell { layer, at: at as u32, old, new });
            }
        });
    }

    /// Points and layers changed in the open step since [`Editor::mark`].
    pub(crate) fn since(&self, mark: usize) -> impl Iterator<Item = (Layer, usize)> {
        let cells = self.open.as_ref().map_or(&[][..], |s| &s.cells);
        cells.get(mark..).unwrap_or(&[]).iter().map(|c| (c.layer, c.at as usize))
    }

    /// A place in the open step. A long stroke passes over the same points
    /// again and again, so it is made smaller here from time to time.
    pub(crate) fn mark(&mut self) -> usize {
        let Some(step) = &mut self.open else { return 0 };
        if step.cells.len() > 2 * self.merged + (1 << 16) {
            step.merge();
            self.merged = step.cells.len();
        }
        step.cells.len()
    }

    fn note(&mut self, change: Change) {
        if let Some(step) = &mut self.open {
            step.changes.push(change);
        }
    }

    /// The number of a name, added to the map if it is new.
    pub fn name(&mut self, name: &str) -> Result<u16> {
        if let Some(id) = self.doc.names.find(name) {
            return Ok(id);
        }
        if name.len() > 200 {
            return Err(Error::Invalid("the name is too long".into()));
        }
        self.step("change", |e| {
            let id = e.doc.names.add(name)?;
            e.note(Change::Name(name.to_owned()));
            Ok(id)
        })
    }

    pub fn add_thing(&mut self, thing: Thing) -> Result<usize> {
        if self.doc.things.len() >= crate::doc::MAX_THINGS {
            return Err(Error::TooMany("things on the map"));
        }
        let (w, h) = self.doc.size();
        if thing.x >= w || thing.y >= h || thing.name as usize >= self.doc.names.len() {
            return Err(Error::Invalid("outside of the map or without a name".into()));
        }
        let at = self.doc.things.len();
        self.step("place", |e| e.change_thing(at, None, Some(thing)));
        Ok(at)
    }

    /// The last thing takes the number of the removed one.
    pub fn remove_thing(&mut self, at: usize) {
        if let Some(old) = self.doc.things.get(at).cloned() {
            self.step("remove", |e| e.change_thing(at, Some(old), None));
        }
    }

    pub fn set_thing(&mut self, at: usize, new: Thing) {
        let (w, h) = self.doc.size();
        let fine = new.x < w && new.y < h && (new.name as usize) < self.doc.names.len();
        if let Some(old) = self.doc.things.get(at).filter(|t| **t != new && fine).cloned() {
            self.step("change", |e| e.change_thing(at, Some(old), Some(new)));
        }
    }

    fn change_thing(&mut self, at: usize, old: Option<Thing>, new: Option<Thing>) {
        self.swap_thing(at, old.is_some(), new.clone());
        self.note(Change::Thing { at, old, new });
    }

    /// Changes players, texts, script and the like.
    pub fn edit_info(&mut self, label: &str, f: impl FnOnce(&mut Info)) {
        let mut new = self.doc.info.clone();
        f(&mut new);
        if new == self.doc.info {
            return;
        }
        self.step(label, |e| {
            let old = Box::new(std::mem::replace(&mut e.doc.info, new.clone()));
            e.changed.info = true;
            // typing a text is one change, not one per letter
            if let Some(Change::Info { new: last, .. }) =
                e.open.as_mut().and_then(|s| s.changes.last_mut())
            {
                **last = new;
            } else {
                e.note(Change::Info { old, new: Box::new(new) });
            }
        });
    }

    /// Puts another map in the place of this one, as one step (resizing,
    /// turning, loading an autosave).
    pub fn replace(&mut self, label: &str, doc: Document) {
        if doc == self.doc {
            return;
        }
        self.begin(label);
        self.note(Change::Whole(file::pack(&self.doc)));
        self.show(doc);
        self.commit();
    }

    /// What has to be drawn again.
    pub fn take_changes(&mut self) -> Changed {
        let mut out = std::mem::take(&mut self.changed);
        self.tidied = 0;
        out.tidy();
        out
    }

    /// A number that is different for every state of the map; for "is the
    /// autosave still up to date".
    pub fn state(&self) -> u64 {
        self.undo.back().map_or(self.base, |s| s.id)
    }

    /// It is in no file yet, though nobody has changed anything.
    pub fn set_unsaved(&mut self) {
        self.saved = u64::MAX;
    }

    pub fn is_saved(&self) -> bool {
        self.open.is_none() && self.state() == self.saved
    }

    /// Call when the map has been written to its file, with the
    /// [`Editor::state`] of the copy that was written: there may be newer
    /// changes by then.
    pub fn mark_saved(&mut self, state: u64) {
        self.saved = state;
    }

    /// Memory taken by undo and redo.
    pub fn undo_bytes(&self) -> usize {
        self.bytes
    }
}
