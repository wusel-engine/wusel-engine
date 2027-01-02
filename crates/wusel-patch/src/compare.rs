// SPDX-License-Identifier: GPL-3.0-or-later

//! Where the new text is in the old one. Two versions of a program are the same code at other
//! addresses: long stretches that differ in a few bytes here and there, so what is nearly the same
//! counts, too.

/// So many bytes have to be the same somewhere before the place is looked at.
const SEED: usize = 16;
/// The places in the old text that are remembered lie this far apart.
const APART: usize = 4;
/// So many places that begin the same are compared.
const TRIES: usize = 16;
/// While at least so many bytes go on being the same, nothing better is looked for.
const FINE: usize = 48;
/// Another place has to have so many more bytes in common: a step costs a few.
const WORTH: usize = 8;

/// What becomes the three streams of a patch.
#[derive(Default)]
pub struct Steps {
    pub list: Vec<u8>,
    pub differences: Vec<u8>,
    pub fresh: Vec<u8>,
}

/// Where the seeds of the old text are: the last place for each hash, and the one before each.
/// (Places are counted from 1, in steps of [`APART`].)
struct Index<'a> {
    old: &'a [u8],
    last: Vec<u32>,
    before: Vec<u32>,
    bits: u32,
}

impl<'a> Index<'a> {
    fn of(old: &'a [u8]) -> Self {
        let places = old.len().saturating_sub(SEED - 1).div_ceil(APART);
        let bits = places.next_power_of_two().ilog2().clamp(8, 24);
        let mut index = Index { old, last: vec![0; 1 << bits], before: vec![0; places], bits };
        for place in 0..places {
            let slot = index.slot(&old[place * APART..]);
            index.before[place] = std::mem::replace(&mut index.last[slot], place as u32 + 1);
        }
        index
    }

    /// `text` has at least [`SEED`] bytes.
    fn slot(&self, text: &[u8]) -> usize {
        let word = |at: usize| u64::from_le_bytes(text[at..at + 8].try_into().unwrap_or_default());
        let mixed = word(0).wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ word(8).wrapping_mul(0xc2b2_ae3d_27d4_eb4f);
        let mixed = (mixed ^ mixed >> 32).wrapping_mul(0xd6e8_feb8_6659_fd93);
        (mixed >> (64 - self.bits)) as usize
    }

    /// The place that goes on the longest like `text`, and for how long.
    fn longest(&self, text: &[u8]) -> Option<(usize, usize)> {
        if text.len() < SEED {
            return None;
        }
        let mut place = self.last[self.slot(text)];
        let mut best = (0, SEED - 1);
        for _ in 0..TRIES {
            let Some(at) = (place as usize).checked_sub(1) else { break };
            let long = common(&self.old[at * APART..], text);
            if long > best.1 {
                best = (at * APART, long);
            }
            place = self.before[at];
        }
        (best.1 >= SEED).then_some(best)
    }
}

/// How many bytes are the same at the beginning.
fn common(a: &[u8], b: &[u8]) -> usize {
    let words = a.chunks_exact(8).zip(b.chunks_exact(8)).take_while(|(a, b)| a == b).count() * 8;
    words + a[words..].iter().zip(&b[words..]).take_while(|(a, b)| a == b).count()
}

/// How far two texts are to be taken for the same one: until more of it differs than not.
fn alike<'a>(pairs: impl Iterator<Item = (&'a u8, &'a u8)>) -> usize {
    let (mut best, mut score, mut far) = (0_i64, 0_i64, 0);
    for (n, (a, b)) in pairs.enumerate() {
        score += if a == b { 1 } else { -1 };
        if score > best {
            (best, far) = (score, n + 1);
        }
    }
    far
}

pub fn compare(old: &[u8], new: &[u8]) -> Steps {
    let index = Index::of(old);
    let mut writer = Writer { old, new, steps: Steps::default(), from: 0, base: 0 };
    let mut at = 0;
    while at < new.len() {
        // (where we would be in the old text if nothing had been put in or taken out)
        let here = old.get(writer.base + at - writer.from..).unwrap_or_default();
        let run = common(here, &new[at..]);
        // (never at the very first byte: a step is not without any, see below)
        if run < FINE && at > writer.from && let Some((place, long)) = index.longest(&new[at..]) {
            let same = here.iter().zip(&new[at..at + long]).filter(|(a, b)| a == b).count();
            if long > same + WORTH {
                writer.go_on_from(at, place);
                at += long;
                continue;
            }
        }
        at += run + 1;
    }
    writer.finish()
}

struct Writer<'a> {
    old: &'a [u8],
    new: &'a [u8],
    steps: Steps,
    /// What is not written yet begins here in the new text, and there in the old one.
    from: usize,
    base: usize,
}

impl Writer<'_> {
    /// From `at` on the new text is like the old one from `place` on. What lies in between goes with what
    /// was before, as far as it is like that, and with what comes now.
    fn go_on_from(&mut self, at: usize, place: usize) {
        let gap = &self.new[self.from..at];
        let mut ahead = alike(self.old[self.base..].iter().zip(gap));
        let mut back = alike(self.old[..place].iter().rev().zip(gap.iter().rev()));
        if let Some(over @ 1..) = (ahead + back).checked_sub(gap.len()) {
            // both want the same bytes: they part where most of them are right
            let first = &self.old[self.base + ahead - over..];
            let then = &self.old[place - back..];
            let (mut best, mut score, mut part) = (0_i32, 0_i32, 0);
            for (n, byte) in self.new[at - back..][..over].iter().enumerate() {
                score += i32::from(first[n] == *byte) - i32::from(then[n] == *byte);
                if score > best {
                    (best, part) = (score, n + 1);
                }
            }
            ahead -= over - part;
            back -= part;
        }
        if back == gap.len() {
            // (all of it goes with what comes now: one byte stays, as no step is without any)
            back -= 1;
        }
        self.step(ahead, at - back, place - back);
    }

    /// `ahead` bytes like the old ones, all that is left up to `to` as it is, and then on from `place`.
    fn step(&mut self, ahead: usize, to: usize, place: usize) {
        let (old, new) = (&self.old[self.base..][..ahead], &self.new[self.from..to]);
        let (like, fresh) = new.split_at(ahead);
        let now = self.base + ahead;
        number(&mut self.steps.list, ahead as u64);
        number(&mut self.steps.list, fresh.len() as u64);
        number(&mut self.steps.list, (place.abs_diff(now) as u64) << 1 | u64::from(place < now));
        self.steps.differences.extend(like.iter().zip(old).map(|(n, o)| n.wrapping_sub(*o)));
        self.steps.fresh.extend(fresh);
        (self.from, self.base) = (to, place);
    }

    fn finish(mut self) -> Steps {
        let ahead = alike(self.old[self.base..].iter().zip(&self.new[self.from..]));
        self.step(ahead, self.new.len(), self.base + ahead);
        self.steps
    }
}

fn number(to: &mut Vec<u8>, mut n: u64) {
    while n > 0x7f {
        to.push(n as u8 | 0x80);
        n >>= 7;
    }
    to.push(n as u8);
}
