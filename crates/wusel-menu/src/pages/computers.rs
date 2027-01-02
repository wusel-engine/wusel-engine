// SPDX-License-Identifier: GPL-3.0-or-later

//! Whom one can play against: first the usual computer player of the game, one line for each of
//! its levels, then the original's, and all others behind one line.

use crate::menu::Menu;
use wusel_match::{
    ai::{self, Cheat, Computer},
    setup::{Setup, Tribe},
    GameId,
};
use wusel_ui::{node::Sign, page::*};

/// Between who it is and the level.
const AT: char = '@';

/// How strong it is among its own, as a sign: one, two or three marks.
pub(crate) fn strength(c: &Computer) -> Sign {
    if c.ai == ai::S4_CLASSIC {
        return Sign::Classic;
    }
    c.step().map_or(Sign::Computer, |step| [Sign::Easy, Sign::Fair, Sign::Hard][usize::from(step) - 1])
}

/// Who is behind a line of the list, and the level if the line has one.
pub(crate) fn behind(line: &str) -> (&str, Option<u8>) {
    match line.rsplit_once(AT).map(|(ai, level)| (ai, level.parse())) {
        Some((ai, Ok(level))) => (ai, Some(level)),
        _ => (line, None),
    }
}

/// One of the three that everybody is offered for Settlers IV.
pub(crate) fn is_usual(c: &Computer) -> bool {
    ai::S4_USUAL.contains(&(&*c.ai, c.level))
}

/// The only tribe so far for which there is a hard one.
pub(crate) const ROMANS: Tribe = Tribe { game: GameId::S4, number: 0 };

/// The hard one of Settlers IV.
pub(crate) fn is_hard(c: &Computer) -> bool {
    c.ai == ai::S4_OWN && c.level == 3
}

/// Whether it begins with more only if the host wants it (the switch "Bonus").
pub(crate) fn can_have_bonus(c: &Computer) -> bool {
    c.ai == ai::S4_OWN && !is_hard(c)
}

/// What it is said to have in a word or two. With Settlers IV "bonus" is what the host gives at the start, so what belongs to
/// a level is not called that.
pub(crate) fn in_a_word(c: &Computer) -> impl Iterator<Item = Cheat> + Clone {
    let own = c.ai == ai::S4_OWN;
    c.cheats.iter().copied().filter(move |x| !own || *x != Cheat::Strength)
}

/// `new` instead of `old`: what people allowed that one stays allowed.
pub(crate) fn as_allowed(mut new: Computer, old: &Computer) -> Computer {
    let before = ai::find(old).map(|a| a.about().cheats_at(old.level)).unwrap_or_default();
    old.cheats.iter().filter(|c| !before.contains(c)).for_each(|c| _ = new.set_cheat(*c, true));
    new
}

/// It is the usual one but for what it builds.
pub(crate) fn is_a_plan(c: &Computer) -> bool {
    ai::find(c).is_some_and(|a| a.is_like_the_usual())
}

/// The tribe of a computer player that plays no other.
pub(crate) fn only_tribe(c: &Computer) -> Option<Tribe> {
    ai::find(c).and_then(|a| if let [one] = a.about().tribes[..] { Some(one) } else { None })
}

/// Whose way of building one can choose besides the level: that of the original's, the usual one, and those that keep to
/// a plan. Nobody, if there is only one for this place. `offered` as in `Setup::computers`.
pub(crate) fn builds(offered: &[Computer]) -> Vec<Computer> {
    if offered.first().is_none_or(|c| c.ai != ai::S4_OWN) {
        return Vec::new();
    }
    let mut all: Vec<Computer> = offered.iter().filter(|c| c.ai == ai::S4_CLASSIC || c.ai == ai::S4_OWN || is_a_plan(c)).cloned().collect();
    all.sort_by_key(|c| c.ai != ai::S4_CLASSIC);
    all.dedup_by(|a, b| a.ai == b.ai);
    if all.len() < 2 { Vec::new() } else { all }
}

impl Menu {
    /// Only [`is_usual`] ones are offered: this is Settlers IV, and nobody has asked for experimental things. (Whoever watches the
    /// plans has them all.)
    pub(crate) fn only_usual(&self, s: &Setup) -> bool {
        s.rules() == GameId::S4 && !self.experiments() && !self.at.free.showing
    }

    /// The hard one is offered to Romans alone: it is made for them, and for the other tribes there will be one later.
    /// Whoever asks for experimental things may choose it for all.
    pub(crate) fn hard_is_roman(&self, s: &Setup) -> bool {
        s.rules() == GameId::S4 && !s.campaign && s.show.is_none() && !self.experiments()
    }

    /// Whether the hard one can play here: with a tribe left to chance it can, and plays Romans then ([`Menu::hard_ones_are_roman`]),
    /// unless the host has excluded them.
    pub(crate) fn can_be_hard(&self, s: &Setup, n: u8) -> bool {
        let drawn = || !s.chooses_tribes() || s.offered().contains(&ROMANS);
        let fits = |p: &wusel_match::setup::Place| p.tribe.map_or_else(|| drawn() && p.guise.is_none_or(|g| ROMANS.can_look_like(g)), |t| t == ROMANS);
        !self.hard_is_roman(s) || s.place(n).is_none_or(fits)
    }

    /// The same for the match: at any of the places that computer players have or may get.
    pub(crate) fn any_can_be_hard(&self, s: &Setup) -> bool {
        !self.hard_is_roman(s) || s.computer_places().into_iter().chain(s.free_places()).any(|n| self.can_be_hard(s, n))
    }

    /// After each change of the match: a hard one whose place has another tribe now is a normal one, and those of Settlers IV
    /// begin like a person until the host gives them the bonus; the hard one always does. (Only what is chosen here: a match
    /// that has begun, a replay and a mission are as they are.)
    pub(crate) fn mend_computers(&mut self, before: &Setup) {
        let Some(s) = self.world.setup.as_ref().filter(|s| s.rules() == GameId::S4 && !s.campaign && s.show.is_none()) else { return };
        let extra = self.experiments();
        let mut new = Vec::new();
        for n in s.computer_places() {
            let Some(p) = s.place(n) else { continue };
            let Some(now) = p.computer.as_ref().filter(|c| c.ai == ai::S4_OWN) else { continue };
            let mut c = now.clone();
            if is_hard(&c) && !self.can_be_hard(s, n) {
                c = as_allowed(Computer::new(ai::S4_OWN, 2), now);
            }
            if is_hard(&c) && !extra {
                c.set_cheat(Cheat::Start, false);
            }
            let was = before.place(n).filter(|p| p.computer.as_ref().is_some_and(can_have_bonus)).map(|p| p.plain_start);
            let plain = match was {
                _ if is_hard(&c) => true,
                None => true,
                Some(was) if c.level != now.level => was,
                Some(_) => p.plain_start,
            };
            if c != *now || plain != p.plain_start {
                new.push((n, c, plain));
            }
        }
        let Some(s) = &mut self.world.setup else { return };
        // (nothing is left of whoever was there)
        s.places.iter_mut().filter(|p| p.computer.is_none()).for_each(|p| p.plain_start = false);
        for (n, c, plain) in new {
            s.set_computer(n, Some(c));
            s.place_mut(n).into_iter().for_each(|p| p.plain_start = plain);
        }
    }

    /// The match begins: a hard one whose tribe is left to chance plays Romans. `here`: who plays where people of this machine sit.
    pub(crate) fn hard_ones_are_roman(&self, s: &mut Setup, here: Option<&Computer>) {
        if !self.hard_is_roman(s) {
            return;
        }
        let mine = s.players_of(self.world.machine);
        for n in s.players() {
            let Some(p) = s.place(n).filter(|p| p.tribe.is_none()) else { continue };
            let who = p.computer.as_ref().or(here.filter(|_| mine.contains(&n)));
            if who.is_some_and(is_hard) && self.can_be_hard(s, n) {
                s.place_mut(n).into_iter().for_each(|p| p.tribe = Some(ROMANS));
            }
        }
    }

    /// How each of Settlers IV is called in the lists, its level included.
    pub(crate) fn own_name_of(&self, c: &Computer) -> Option<String> {
        self.known(&format!("ai-{}-{}-called", c.ai, c.level), &[])
    }

    /// Those that `c` is one of, for a choice of how strong they are: the levels it has, or the usual ones and itself.
    pub(crate) fn strengths(&self, s: &Setup, c: &Computer) -> Vec<Computer> {
        let mut all = self.all_strengths(s, c);
        if !self.any_can_be_hard(s) {
            all.retain(|c| !is_hard(c));
        }
        all
    }

    fn all_strengths(&self, s: &Setup, c: &Computer) -> Vec<Computer> {
        if self.only_usual(s) && [ai::S4_OWN, ai::S4_CLASSIC].contains(&&*c.ai) {
            let mut all: Vec<Computer> = ai::S4_USUAL.iter().map(|&(ai, level)| Computer::new(ai, level)).collect();
            if !is_usual(c) {
                all.push(Computer::new(&c.ai, c.level));
            }
            return all;
        }
        let levels = ai::find(c).map_or(0, |a| a.about().levels.len() as u8);
        (1..=levels).map(|level| Computer::new(&c.ai, level)).collect()
    }

    pub(crate) fn build_names(&self, all: &[Computer]) -> Vec<String> {
        let name = |c: &Computer| self.known(&format!("build-{}", c.ai), &[]).unwrap_or_else(|| ai::find(c).map_or_else(|| c.name.clone(), |a| self.ai_title(a.about())));
        all.iter().map(name).collect()
    }

    /// The list for a place, or for all of them: `offered` as in `Setup::computers`, the usual one
    /// first; `now` is the one that is there. Says which line that is, too.
    pub(crate) fn computer_lines(&self, name: &str, offered: &[Computer], now: Option<&Computer>) -> (Vec<Item>, Option<usize>) {
        let Some(usual) = offered.first().map(|c| c.ai.as_str()) else { return (Vec::new(), None) };
        let line = |c: &Computer, id: String, title: String, sign: Sign| {
            let ai = ai::find(c)?;
            let about = ai.about();
            let by = if about.author.is_empty() || about.original { String::new() } else { self.tw("by", &[("name", &about.author)]) };
            // whoever cheats is marked in the list already, and so is a bonus
            let [cheats, bonus] = self.cheat_words(in_a_word(c));
            let old = if c.ai == ai::S4_CLASSIC && self.own_name_of(c).is_none() { self.t("ai-as-original") } else { String::new() };
            let note = Menu::line(&[&old, &by, &cheats, &bonus]);
            let help = Menu::line(&[&self.about_computer(c, about), &self.cheat_line(c)]);
            Some(Item { sign: Some(sign), note: note.into(), help: help.into(), rank: Rank::Small, ..Item::new(self.id(&format!("{name}:{id}")), &title) })
        };
        let mut lines = Vec::new();
        let mut chosen = None;
        // (where the game has none like that the list does not know it, either)
        let first = |c: &&Computer| c.ai == usual || c.ai == ai::S4_CLASSIC && usual == ai::S4_OWN;
        let (levels, mut others): (Vec<&Computer>, Vec<&Computer>) = offered.iter().partition(first);
        for c in levels {
            if now.is_some_and(|x| (&x.ai, x.level) == (&c.ai, c.level)) {
                chosen = Some(lines.len());
            }
            let plain = Computer { cheats: Vec::new(), ..c.clone() };
            lines.extend(line(c, format!("{}{AT}{}", c.ai, c.level), self.own_name_of(c).unwrap_or_else(|| self.computer_name(&plain)), strength(c)));
        }
        let open = self.at.free.others || now.is_some_and(|x| others.iter().any(|o| o.ai == x.ai));
        // (one line for each of them, whatever its level)
        others.dedup_by_key(|c| &c.ai);
        if others.is_empty() {
            return (lines, chosen);
        }
        lines.push(self.small("others", "others", Some(if open { Sign::Up } else { Sign::Down })));
        for c in others.into_iter().filter(|_| open) {
            let there = now.filter(|x| x.ai == c.ai);
            if there.is_some() {
                chosen = Some(lines.len());
            }
            let title = ai::find(c).map(|a| self.ai_title(a.about())).unwrap_or_default();
            lines.extend(line(c, c.ai.clone(), title, there.map_or(Sign::Computer, strength)));
        }
        (lines, chosen)
    }
}
