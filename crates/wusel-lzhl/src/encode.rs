// SPDX-License-Identifier: GPL-3.0-or-later
//! The writer. It keeps to what the original game writes itself wherever its reader could
//! depend on it: blocks of 4,000,000 bytes, a rebuild every 4096 symbols, no match that
//! starts before the data and none farther back than the original goes.

use crate::tables::*;

/// Input bytes per block.
const BLOCK: usize = 4_000_000;
/// Symbols from one table rebuild to the next, including the rebuild symbol. Rebuilds must not
/// be left out where they gain nothing: they keep the counts small enough for 16 bits.
const SEGMENT: usize = 4096;

/// Candidates to try per position, and fewer when a match of `GOOD` bytes is there already.
/// Four times as many make real maps 1.5 % smaller and take twice as long.
const DEPTH: usize = 128;
const DEPTH_IF_GOOD: usize = 16;
const GOOD: usize = 32;
/// A match of this length is taken without looking further.
const NICE: usize = 128;
/// What a single byte costs on average, in bits.
const BYTE_BITS: usize = 5;
/// Bits that a match from the next byte on must save to be preferred.
const WAIT: usize = 4;

/// Compress a chunk. Empty data gives a block without content. The game reads the unpacked
/// size as a signed 32-bit number, so larger data has no use.
pub fn compress(data: &[u8]) -> Vec<u8> {
    let mut writer = Writer::new();
    let mut parser = Parser::new(data);
    let mut tokens = Vec::with_capacity(SEGMENT);
    loop {
        // Matches may reach back into earlier blocks but not over the end of this one.
        let end = data.len().min(parser.at + BLOCK);
        let mut first = true;
        loop {
            tokens.clear();
            parser.read(end, SEGMENT - 1, &mut tokens);
            let last = parser.at == end;
            writer.segment(&tokens, if last { END } else { REBUILD }, first);
            first = false;
            if last {
                break;
            }
        }
        writer.end_byte();
        if end == data.len() {
            return writer.out;
        }
    }
}

/// A match or, with distance 0, the single byte in `length`.
#[derive(Clone, Copy)]
struct Token {
    length: u16,
    distance: u16,
}

impl Token {
    fn byte(byte: u8) -> Self {
        Token { length: byte as u16, distance: 0 }
    }

    /// The symbol, and for a match the number and value of the bits that complete the length.
    #[inline]
    fn symbol(self) -> (usize, u32, usize) {
        let length = self.length as usize;
        if self.distance == 0 {
            return (length, 0, 0);
        }
        let i = LENGTHS.iter().rposition(|&(_, shortest)| shortest <= length).unwrap_or(0);
        (MATCH + i, LENGTHS[i].0, length - LENGTHS[i].1)
    }
}

/// Number of the range that `distance` lies in.
#[inline]
fn distance_range(distance: usize) -> usize {
    DISTANCES.iter().rposition(|&(_, nearest)| nearest <= distance).unwrap_or(0)
}

/// Turns symbols into bits.
struct Writer {
    tables: Tables,
    /// Code and number of bits per symbol under the current tables.
    codes: [(u16, u8); SYMBOLS],
    out: Vec<u8>,
    /// The lowest `waiting` bits are not in `out` yet.
    buffer: u64,
    waiting: u32,
}

impl Writer {
    fn new() -> Self {
        let mut writer = Writer {
            tables: Tables::new(),
            codes: [(0, 0); SYMBOLS],
            out: Vec::new(),
            buffer: 0,
            waiting: 0,
        };
        writer.make_codes();
        writer
    }

    /// Write `tokens` and then `last`, a control symbol. All but the first segment of a block
    /// follow a rebuild symbol, so the new group widths are due.
    fn segment(&mut self, tokens: &[Token], last: usize, first: bool) {
        if !first {
            self.rebuild(tokens, last);
        }
        for token in tokens {
            let (symbol, extra, value) = token.symbol();
            self.symbol(symbol);
            if token.distance > 0 {
                self.bits(value, extra);
                let distance = token.distance as usize;
                let range = distance_range(distance);
                let (extra, nearest) = DISTANCES[range];
                self.bits(range, 3);
                self.bits(distance - nearest, extra);
            }
        }
        self.symbol(last);
    }

    /// The order follows from the past, but the group widths can suit what comes next.
    fn rebuild(&mut self, tokens: &[Token], last: usize) {
        self.tables.sort();
        let mut frequency = [0; SYMBOLS];
        for token in tokens {
            frequency[token.symbol().0] += 1;
        }
        frequency[last] += 1;
        let widths = best_widths(&self.tables.order, &frequency);
        let mut width = 0;
        for next in widths {
            self.bits(1, (next - width) as u32 + 1);
            width = next;
        }
        self.tables.set_widths(&widths);
        self.make_codes();
    }

    fn make_codes(&mut self) {
        for (number, group) in self.tables.groups.iter().enumerate() {
            let places = self.tables.order.iter().skip(group.start).take(1 << group.width);
            for (i, &symbol) in places.enumerate() {
                let code = (number << group.width | i) as u16;
                self.codes[symbol as usize] = (code, 4 + group.width as u8);
            }
        }
    }

    #[inline]
    fn symbol(&mut self, symbol: usize) {
        let (code, count) = self.codes[symbol];
        self.bits(code as usize, count as u32);
        self.tables.count[symbol] += 1;
    }

    /// Append the lowest `count` bits of `value`, at most 32.
    #[inline]
    fn bits(&mut self, value: usize, count: u32) {
        self.buffer = self.buffer << count | value as u64;
        self.waiting += count;
        while self.waiting >= 8 {
            self.waiting -= 8;
            self.out.push((self.buffer >> self.waiting) as u8);
        }
    }

    /// Fill up the last byte with zeros.
    fn end_byte(&mut self) {
        if self.waiting > 0 {
            self.bits(0, 8 - self.waiting);
        }
    }
}

/// The group widths that take the fewest bits for symbols of this `frequency`, given the
/// order of the symbols. The widths never decrease and all symbols get a place.
fn best_widths(order: &[u16; SYMBOLS], frequency: &[u32; SYMBOLS]) -> [u8; GROUPS] {
    const WIDTHS: usize = MAX_WIDTH + 1;
    const IMPOSSIBLE: u32 = 1 << 30;
    // before[p]: how often the symbols in the places before p occur
    let mut before = [0; SYMBOLS + 1];
    for (place, &symbol) in order.iter().enumerate() {
        before[place + 1] = before[place] + frequency[symbol as usize];
    }
    // cost[w][p]: bits for the symbols from place p on, using the groups from the current one
    // on, when the group before is w wide. Filled from the last group to the first.
    let mut cost = [[IMPOSSIBLE; SYMBOLS + 1]; WIDTHS];
    for row in &mut cost {
        row[SYMBOLS] = 0;
    }
    let mut choice = [[[0u8; SYMBOLS + 1]; WIDTHS]; GROUPS];
    for choice in choice.iter_mut().rev() {
        let later = cost;
        for place in 0..=SYMBOLS {
            let mut best = (u32::MAX, 0);
            for width in (0..WIDTHS).rev() {
                let end = (place + (1 << width)).min(SYMBOLS);
                let symbols = (4 + width as u32) * (before[end] - before[place]);
                // The width itself costs a bit, and one more per step up from the last group.
                let total = symbols + width as u32 + 1 + later[width][end];
                best = best.min((total, width as u8));
                cost[width][place] = best.0 - width as u32;
                choice[width][place] = best.1;
            }
        }
    }
    let mut widths = [0; GROUPS];
    let (mut width, mut place) = (0, 0);
    for (entry, choice) in widths.iter_mut().zip(&choice) {
        width = choice[width as usize][place];
        *entry = width;
        place = (place + (1 << width)).min(SYMBOLS);
    }
    widths
}

const HASH_BITS: u32 = 16;
/// Positions that the chains remember; a power of two above the largest distance.
const WINDOW: usize = 65536;

#[derive(Clone, Copy)]
struct Match {
    /// 0 = none
    length: usize,
    distance: usize,
}

const NO_MATCH: Match = Match { length: 0, distance: 0 };

impl Match {
    /// How this match compares to others, in bits. Never negative: the shortest one replaces
    /// 20 bits and no distance takes more than 15.
    fn gain(self) -> usize {
        self.length * BYTE_BITS - DISTANCES[distance_range(self.distance)].0 as usize
    }
}

/// Divides the data into matches and single bytes.
struct Parser<'a> {
    data: &'a [u8],
    at: usize,
    /// The last position for each hash of four bytes, plus 1; 0 is none. Starting with zeros
    /// matters for small chunks: the system hands out zeroed memory for free.
    head: Vec<u32>,
    /// The same for each position: the one before with the same hash.
    previous: Vec<u32>,
}

impl<'a> Parser<'a> {
    fn new(data: &'a [u8]) -> Self {
        Parser {
            data,
            at: 0,
            head: vec![0; 1 << HASH_BITS],
            previous: vec![0; WINDOW],
        }
    }

    /// Append up to `most` tokens, stopping at `end`.
    fn read(&mut self, end: usize, most: usize, tokens: &mut Vec<Token>) {
        let mut found = self.find(self.at, end, MIN_MATCH);
        while self.at < end && tokens.len() < most {
            self.remember(self.at);
            // A better match may start at the next byte.
            let mut next = None;
            if found.length > 0 && found.length < NICE {
                let later = self.find(self.at + 1, end, found.length);
                if later.length > 0 && later.gain() > found.gain() + WAIT {
                    next = Some(later);
                }
            }
            if found.length == 0 || next.is_some() {
                tokens.push(Token::byte(self.data[self.at]));
                self.at += 1;
            } else {
                tokens.push(Token {
                    length: found.length as u16,
                    distance: found.distance as u16,
                });
                for i in 1..found.length {
                    self.remember(self.at + i);
                }
                self.at += found.length;
            }
            found = match next {
                Some(later) => later,
                None => self.find(self.at, end, MIN_MATCH),
            };
        }
    }

    #[inline]
    fn hash(&self, at: usize) -> Option<usize> {
        let word = u32::from_le_bytes(*self.data.get(at..)?.first_chunk()?);
        Some((word.wrapping_mul(0x9E37_79B1) >> (32 - HASH_BITS)) as usize)
    }

    #[inline]
    fn remember(&mut self, at: usize) {
        if let Some(hash) = self.hash(at) {
            self.previous[at % WINDOW] = self.head[hash];
            self.head[hash] = (at + 1) as u32;
        }
    }

    /// The longest match at `at` of at least `shortest` bytes, the nearest one if several are
    /// equally long.
    fn find(&self, at: usize, end: usize, shortest: usize) -> Match {
        let here = &self.data[at.min(end)..end.min(at + MAX_MATCH)];
        let mut best = NO_MATCH;
        if here.len() < shortest {
            return best;
        }
        let Some(hash) = self.hash(at) else { return best };
        let depth = if shortest >= GOOD { DEPTH_IF_GOOD } else { DEPTH };
        let mut wanted = shortest;
        let mut next = self.head[hash];
        for _ in 0..depth {
            if next == 0 || at + 1 - next as usize > MAX_DISTANCE {
                break;
            }
            let from = next as usize - 1;
            let there = &self.data[from..from + here.len()];
            // The last four of the wanted bytes rule out most candidates.
            if there[wanted - 4..wanted] == here[wanted - 4..wanted] {
                let length = common(there, here);
                if length >= wanted {
                    best = Match { length, distance: at - from };
                    wanted = length + 1;
                    if length >= NICE || wanted > here.len() {
                        break;
                    }
                }
            }
            next = self.previous[from % WINDOW];
        }
        best
    }
}

/// How many bytes are equal from the start on.
#[inline]
fn common(a: &[u8], b: &[u8]) -> usize {
    let mut length = 0;
    for (a, b) in a.chunks_exact(8).zip(b.chunks_exact(8)) {
        let a = u64::from_le_bytes(a.try_into().unwrap());
        let b = u64::from_le_bytes(b.try_into().unwrap());
        if a != b {
            return length + ((a ^ b).trailing_zeros() / 8) as usize;
        }
        length += 8;
    }
    length + a[length..].iter().zip(&b[length..]).take_while(|(a, b)| a == b).count()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Reads packed data bit by bit and checks what the original game may depend on, which is
    /// stricter than what `decompress` accepts.
    fn check_limits(data: &[u8]) {
        let packed = compress(data);
        let mut at = 0;
        let mut read = |count: u32| {
            (0..count).fold(0, |value, _| {
                let bit = packed[at / 8] >> (7 - at % 8) & 1;
                at += 1;
                value << 1 | bit as usize
            })
        };
        let mut tables = Tables::new();
        let (mut len, mut block, mut symbols, mut used) = (0, 0, 0, 0);
        while len < data.len() || used == 0 {
            loop {
                let mut take = |count| {
                    used += count as usize;
                    read(count)
                };
                let group = tables.groups[take(4)];
                let symbol = tables.order[group.start + take(group.width)] as usize;
                tables.count[symbol] += 1;
                assert!(tables.count[symbol] <= u16::MAX as u32);
                symbols += 1;
                match symbol {
                    REBUILD => {
                        assert_eq!(symbols % SEGMENT, 0);
                        tables.sort();
                        let mut widths = [0; GROUPS];
                        let mut width = 0;
                        for entry in &mut widths {
                            while take(1) == 0 {
                                width += 1;
                            }
                            *entry = width;
                        }
                        assert!(width <= 8);
                        assert!(widths.iter().map(|w| 1 << w).sum::<usize>() >= SYMBOLS);
                        tables.set_widths(&widths);
                    }
                    END => break,
                    0..MATCH => len += 1,
                    _ => {
                        let (extra, shortest) = LENGTHS[symbol - MATCH];
                        let length = shortest + take(extra);
                        let (extra, nearest) = DISTANCES[take(3)];
                        let distance = nearest + take(extra);
                        assert!((MIN_MATCH..=MAX_MATCH).contains(&length));
                        assert!((1..=65534.min(len)).contains(&distance));
                        len += length;
                    }
                }
            }
            // Only the last block may be shorter, and the rest of its last byte is zero.
            assert_eq!(len, data.len().min(block + BLOCK));
            block = len;
            symbols = 0;
            let rest = used.next_multiple_of(8) - used;
            used += rest;
            assert_eq!(read(rest as u32), 0);
        }
        assert_eq!(used, packed.len() * 8);
    }

    #[test]
    fn output_keeps_the_limits() {
        let mut state = 1u32;
        let mut noise = |len: usize| -> Vec<u8> {
            (0..len)
                .map(|_| {
                    state = state.wrapping_mul(0x915F_77F5).wrapping_add(12345);
                    (state >> 24) as u8
                })
                .collect()
        };
        for len in [0, 1, 4094, 4095, 4096, 8190, 8191, 200_000] {
            check_limits(&noise(len));
        }
        // more than 65536 equal symbols, in several blocks
        check_limits(&vec![5; 40_000_000]);
        // two and a half blocks of repeats from everywhere in the window
        let part = noise(65536);
        let mut data = Vec::new();
        while data.len() < 2 * BLOCK + BLOCK / 2 {
            let pick = noise(3);
            let from = pick[0] as usize * 256 + pick[1] as usize;
            data.extend(&part[from..(from + pick[2] as usize).min(65536)]);
        }
        check_limits(&data);
    }
}
