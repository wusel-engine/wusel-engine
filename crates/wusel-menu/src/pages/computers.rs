// SPDX-License-Identifier: GPL-3.0-or-later

//! Whom one can play against: first the usual computer player of the game, one line for each of
//! its levels, then the original's, and all others behind one line.

use crate::menu::Menu;
use wusel_match::ai::{self, Computer};
use wusel_ui::{node::Sign, page::*};

/// Between who it is and the level.
const AT: char = '@';

/// How strong it is among its own, as a sign: one, two or three marks.
pub(crate) fn strength(c: &Computer) -> Sign {
    match ai::find(c).map_or(1, |a| a.about().levels.len()) {
        _ if c.ai == ai::S4_CLASSIC => Sign::Classic,
        1 => Sign::Computer,
        levels => [Sign::Easy, Sign::Fair, Sign::Hard][(usize::from(c.level.max(1)) * 3).div_ceil(levels).clamp(1, 3) - 1],
    }
}

/// Who is behind a line of the list, and the level if the line has one.
pub(crate) fn behind(line: &str) -> (&str, Option<u8>) {
    match line.rsplit_once(AT).map(|(ai, level)| (ai, level.parse())) {
        Some((ai, Ok(level))) => (ai, Some(level)),
        _ => (line, None),
    }
}

impl Menu {
    /// The list for a place, or for all of them: `offered` as in `Setup::computers`, the usual one
    /// first; `now` is the one that is there. Says which line that is, too.
    pub(crate) fn computer_lines(&self, name: &str, offered: &[Computer], now: Option<&Computer>) -> (Vec<Item>, Option<usize>) {
        let Some(usual) = offered.first().map(|c| c.ai.as_str()) else { return (Vec::new(), None) };
        let line = |c: &Computer, id: String, title: String, sign: Sign| {
            let ai = ai::find(c)?;
            let about = ai.about();
            let by = if about.author.is_empty() || about.original { String::new() } else { self.tw("by", &[("name", &about.author)]) };
            // whoever cheats is marked in the list already
            let cheats = self.cheat_lines(&c.cheats);
            let old = if c.ai == ai::S4_CLASSIC { self.t("ai-as-original") } else { String::new() };
            let note = Menu::line(&[&old, &by, &if c.cheats.iter().any(|x| x.is_cheating()) { self.t("cheats") } else { String::new() }]);
            let help = Menu::line(&[&self.ai_text(about), &cheats.join(", ")]);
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
            lines.extend(line(c, format!("{}{AT}{}", c.ai, c.level), self.computer_name(&plain), strength(c)));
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
