// SPDX-License-Identifier: GPL-3.0-or-later

//! Makes chains of houses: strands from left to right, each house in full once.
//!
//! The houses of a topic are those that make something whose home it is. Among them, whoever
//! makes what another one needs stands left of it. The longest way through houses that nobody
//! has seen yet is the first strand, then the longest of the rest, until none is left. A strand
//! may end at a house that was shown before, and may begin with one: with the maker of what its
//! first house needs, even if that belongs to another chain. Those are shown short.

use crate::model::{Chain, Fact, House, Item, Step, Strand};
use crate::topics::{self, Topic};

/// The best house for a guest comes first: one that everybody can build before one that is made
/// of another, and then one with many needs, as it stands for a whole chain of its own.
fn rank(house: &House) -> (bool, usize) {
    let improved = house.facts.iter().any(|f| matches!(f, Fact::From(_)));
    (improved, usize::MAX - house.needs().into_iter().filter(|i| i.is_made()).count())
}

struct Edge {
    to: usize,
    item: Item,
    rank: usize,
}

struct Net<'a> {
    houses: &'a [House],
    home: &'a dyn Fn(&Item) -> Topic,
    topic: Topic,
    /// The houses of this topic, in the order of the rules.
    members: Vec<usize>,
    /// By member: the members after it, with what they get and how early that is among their needs.
    next: Vec<Vec<Edge>>,
}

/// What `to` needs that `from` makes: the first of its needs, better one of this topic.
fn handed(net: &Net, from: &House, to: &House) -> Option<(usize, Item)> {
    let needs = to.needs();
    let given = |i: &&(usize, &Item)| from.makes_item(i.1);
    let all: Vec<(usize, &Item)> = needs.into_iter().enumerate().collect();
    let own = all.iter().filter(given).find(|i| (net.home)(i.1) == net.topic);
    own.or_else(|| all.iter().find(|i| given(i))).map(|(rank, i)| (*rank, (*i).clone()))
}

impl<'a> Net<'a> {
    fn new(houses: &'a [House], home: &'a dyn Fn(&Item) -> Topic, topic: Topic) -> Net<'a> {
        let members: Vec<usize> = (0..houses.len()).filter(|&i| topics_of(&houses[i], home).contains(&topic)).collect();
        let mut net = Net { houses, home, topic, next: Vec::new(), members };
        let mut next = Vec::new();
        for (a, &from) in net.members.iter().enumerate() {
            let others = net.members.iter().enumerate().filter(|(b, _)| a != *b);
            let edge = |(to, &house): (usize, &usize)| {
                handed(&net, &houses[from], &houses[house]).map(|(rank, item)| Edge { to, item, rank })
            };
            let mut after: Vec<Edge> = others.filter_map(edge).collect();
            // first those to whom it matters most
            after.sort_by_key(|e| (e.rank, e.to));
            next.push(after);
        }
        net.next = next;
        net.cut_circles();
        net
    }

    /// Goods can go round in a circle (a tool makes the house that makes the tool): the edge
    /// that closes one is dropped.
    fn cut_circles(&mut self) {
        // 0 unseen, 1 on the way, 2 done
        fn visit(net: &mut Net, state: &mut [u8], at: usize) {
            state[at] = 1;
            let mut i = 0;
            while i < net.next[at].len() {
                let to = net.next[at][i].to;
                match state[to] {
                    1 => drop(net.next[at].remove(i)),
                    s => {
                        if s == 0 {
                            visit(net, state, to);
                        }
                        i += 1;
                    }
                }
            }
            state[at] = 2;
        }
        let mut state = vec![0; self.members.len()];
        for i in 0..state.len() {
            if state[i] == 0 {
                visit(self, &mut state, i);
            }
        }
    }

    /// For every member the length of the longest way through houses that are not `done`.
    fn lengths(&self, done: &[bool]) -> Vec<usize> {
        fn length(net: &Net, done: &[bool], known: &mut [Option<usize>], at: usize) -> usize {
            if done[at] {
                return 0;
            }
            if let Some(n) = known[at] {
                return n;
            }
            let n = 1 + net.next[at].iter().map(|e| length(net, done, known, e.to)).max().unwrap_or(0);
            known[at] = Some(n);
            n
        }
        let mut known = vec![None; self.members.len()];
        (0..self.members.len()).map(|i| length(self, done, &mut known, i)).collect()
    }

    fn strands(&self, shown: &mut [bool]) -> Vec<Strand> {
        let mut done = vec![false; self.members.len()];
        let mut strands = Vec::new();
        loop {
            let lengths = self.lengths(&done);
            // the longest; of equal ones the ore before the coal
            let rank = |i: usize| self.next[i].iter().filter(|e| lengths[e.to] + 1 == lengths[i]).map(|e| e.rank).min().unwrap_or(0);
            let open = (0..lengths.len()).filter(|&i| lengths[i] > 0);
            let Some(start) = open.min_by_key(|&i| (usize::MAX - lengths[i], rank(i), i)) else {
                return strands;
            };
            let mut strand = Strand::new();
            let mut at = start;
            loop {
                done[at] = true;
                let house = self.members[at];
                strand.push(Step { house, short: std::mem::replace(&mut shown[house], true), hands: None });
                let after = self.next[at].iter().filter(|e| !done[e.to]);
                let Some(best) = after.min_by_key(|e| (usize::MAX - lengths[e.to], e.rank)) else { break };
                strand.last_mut().unwrap().hands = Some(best.item.clone());
                at = best.to;
            }
            // where it goes on, if that was shown in this chain
            let there = |e: &&Edge| !strand.iter().any(|s| s.house == self.members[e.to]);
            if let Some(end) = self.next[at].iter().find(there) {
                strand.last_mut().unwrap().hands = Some(end.item.clone());
                strand.push(Step { house: self.members[end.to], short: true, hands: None });
            }
            // (a tower that has shown elsewhere what it makes stands here as a tower)
            let first = &self.houses[strand[0].house];
            let again = strand[0].short && !first.makes().into_iter().any(|i| (self.home)(i) == self.topic);
            if let Some(guest) = self.guest(&strand).filter(|_| !again) {
                strand.insert(0, guest);
            }
            strands.push(strand);
        }
    }

    /// Who brings what the first house of a strand needs first.
    fn guest(&self, strand: &Strand) -> Option<Step> {
        let first = &self.houses[strand[0].house];
        let there = |i: &usize| strand.iter().any(|s| s.house == *i);
        first.needs().into_iter().find_map(|item| {
            let makers = (0..self.houses.len()).filter(|i| !there(i) && self.houses[*i].makes_item(item));
            let best = makers.min_by_key(|&i| (rank(&self.houses[i]), i))?;
            Some(Step { house: best, short: true, hands: Some(item.clone()) })
        })
    }
}

/// Where a house is shown: at home of everything it makes and does.
fn topics_of(house: &House, home: &dyn Fn(&Item) -> Topic) -> Vec<Topic> {
    let mut topics: Vec<Topic> = house.makes().into_iter().map(home).collect();
    let own = topics::of_house(house);
    if topics.is_empty() || own != Topic::Rest {
        topics.push(own);
    }
    topics.sort();
    topics.dedup();
    topics
}

/// All chains, in the order of [`Topic::ALL`], without empty ones.
pub(crate) fn chains(houses: &[House], home: &dyn Fn(&Item) -> Topic) -> Vec<Chain> {
    let mut shown = vec![false; houses.len()];
    let mut chains = Vec::new();
    for topic in Topic::ALL {
        let strands = Net::new(houses, home, topic).strands(&mut shown);
        if !strands.is_empty() {
            chains.push(Chain { topic, strands });
        }
    }
    chains
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Fact, Need, Recipe, Yield};

    fn house(name: &str, needs: &[&str], makes: &[&str]) -> House {
        let recipe = Recipe {
            needs: needs.iter().map(|n| Need::one(Item::good(*n))).collect(),
            makes: makes.iter().map(|n| Yield::of(Item::good(*n), 1)).collect(),
            ..Recipe::default()
        };
        House { name: name.into(), recipes: vec![recipe], ..House::default() }
    }

    fn home(item: &Item) -> Topic {
        match item.as_good() {
            Some("log" | "board" | "stone") => Topic::Building,
            Some("coal" | "ore" | "iron") => Topic::Mines,
            Some("axe" | "saw") => Topic::Tools,
            _ => Topic::Food,
        }
    }

    fn written(houses: &[House]) -> Vec<String> {
        let strand = |s: &Strand| {
            let step = |s: &Step| {
                let name = &houses[s.house].name;
                let name = if s.short { format!("({name})") } else { name.clone() };
                match &s.hands {
                    Some(Item::Good(g)) => format!("{name} -{g}> "),
                    _ => name,
                }
            };
            s.iter().map(step).collect::<String>()
        };
        let chains = chains(houses, &home);
        chains.iter().flat_map(|c| c.strands.iter().map(move |s| format!("{:?}: {}", c.topic, strand(s)))).collect()
    }

    #[test]
    fn the_longest_way_comes_first_and_everybody_once_in_full() {
        let houses = [
            house("sawmill", &["log"], &["board"]),
            house("baker", &["flour", "water"], &["bread"]),
            house("well", &[], &["water"]),
            house("mill", &["grain"], &["flour"]),
            house("farm", &[], &["grain"]),
            house("cutter", &[], &["log"]),
            house("coal mine", &["bread"], &["coal"]),
            house("iron mine", &["bread"], &["ore"]),
            house("smelter", &["ore", "coal"], &["iron"]),
            house("smith", &["iron", "coal"], &["axe", "saw"]),
        ];
        assert_eq!(
            written(&houses),
            [
                "Building: cutter -log> sawmill",
                "Food: farm -grain> mill -flour> baker",
                "Food: well -water> (baker)",
                "Mines: (baker) -bread> iron mine -ore> smelter",
                "Mines: (baker) -bread> coal mine -coal> (smelter)",
                "Tools: (smelter) -iron> smith",
            ]
        );
    }

    #[test]
    fn circles_do_no_harm_and_houses_that_make_nothing_are_shown() {
        let mut tower = house("tower", &[], &[]);
        tower.recipes.clear();
        tower.facts = vec![Fact::Territory(9)];
        let mut castle = house("castle", &["x"], &["w"]);
        castle.facts = vec![Fact::Territory(9)];
        let houses = [house("a", &["y"], &["x"]), house("b", &["x"], &["y"]), tower, castle, house("c", &["z"], &["z"])];
        assert_eq!(written(&houses), ["Food: a -x> b", "Food: (a) -x> castle", "Food: c", "Land: tower", "Land: (castle)"]);
    }
}
