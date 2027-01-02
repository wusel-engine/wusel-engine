// SPDX-License-Identifier: GPL-3.0-or-later

//! What somebody in a match can look up, for the page `help`: what the view of their game says
//! of itself ([`Asked`]) and what the match plays by. What the match has to tell is asked at
//! once; names and texts are read in a thread.

use super::gather;
use crate::session::Session;
use crate::{goal, options, outside, table, ui};
use std::collections::HashMap;
use wusel_formats::{defines, own};
use wusel_game::{game::Game, game::BEAT, military, specialists};
use wusel_input::draw::Image;
use wusel_input::lookup::Asked;
use wusel_match::{Changes, GameId, Match, Rulebook, files, stats};
use wusel_menu::words::decimal;
use wusel_menu::world::{Lookup, Numbers, Sight, Table, tag};

/// All that is known without reading files.
pub struct Question {
    asked: Asked,
    /// What the map or the mission is called.
    map: String,
    game: GameId,
    /// Of every game in the match the numbers of the tribes that play, the own one first.
    numbers: Vec<(GameId, Vec<u8>, Changes)>,
    book: Rulebook,
    rules: Vec<(String, i32)>,
    soldiers: Option<Soldiers>,
}

/// How places were chosen before the match: nothing of it matters while it runs. (Whether it is a secret one is
/// no rule to play by either, and stands elsewhere.)
const CHOOSING: [&str; 5] = ["start_choose", "start_time", "start_apart", "start_secret", "secret_match"];

impl Question {
    pub fn of(session: &Session, mut asked: Asked, map: &str, words: &str) -> Self {
        let m = session.running();
        let tribes = wusel_chains::tribes_in(m, asked.player.unwrap_or(0));
        let games = m.games();
        let game = tribes.first().map(|t| t.game).or(games.first().copied()).unwrap_or(GameId::S4);
        // (a mission may say what is asked for only in its story)
        asked.own_goal |= m.race().is_some() || options::campaign();
        let mut said = std::mem::take(&mut asked.goal);
        // (who began on such a map wants to know what it is about before all else)
        asked.own_goal |= about_the_map(&mut said, map, words);
        asked.goal = goals(session, said, asked.player, map);
        let of_game = |g: GameId| (g, tribes.iter().filter(|t| t.game == g).map(|t| t.number).collect(), m.changes(g).clone());
        let differs = |(key, v): (String, i32)| {
            if CHOOSING.contains(&&*key) {
                return None;
            }
            let o = options::find(&key).filter(|o| o.presets[options::VANILLA] != v)?;
            Some((key, gather::shown(o, v)))
        };
        Self {
            map: map.into(),
            game,
            numbers: games.into_iter().map(of_game).collect(),
            book: Rulebook { s4: m.s4().map(Game::rules), ..Rulebook::default() },
            rules: options::session_rules(m).into_iter().filter_map(differs).collect(),
            soldiers: m.s4().and_then(|g| Soldiers::of(g, asked.player?, tribes.iter().filter(|t| t.game == GameId::S4).map(|t| t.number).collect())),
            asked,
        }
    }

    /// In any thread.
    pub fn read(self) -> Lookup {
        let language = gather::language();
        let numbers: Vec<(Numbers, Changes)> = self
            .numbers
            .into_iter()
            .filter_map(|(game, tribes, changes)| {
                let mut stats = stats::stats(game, &self.book);
                // (options that have other numbers are rules of the match, no changes of somebody's own)
                for (_, base) in stats::bases(game).iter().filter(|(option, _)| self.rules.iter().any(|(key, on)| key == option && *on != 0)) {
                    stats.iter_mut().for_each(|s| s.original = base.value(s));
                }
                (!stats.is_empty()).then(|| (Numbers { tribes, ..gather::with_words(game, stats, &files::folders(game), language) }, changes))
            })
            .collect();
        let of_four = numbers.iter().find(|n| n.0.tag == tag(GameId::S4));
        let mut tables = Vec::new();
        if let (Some((n, _)), Some(s)) = (of_four, &self.soldiers) {
            tables.extend(s.tables(&n.titles, &|number: &str| decimal(language, number)));
            tables.push(signs());
        }
        let seen = self.asked.seen.into_iter().map(|s| Sight { name: s.name, note: s.note, pictured: false });
        Lookup {
            game: tag(self.game).into(),
            open: self.asked.open,
            seen: seen.collect(),
            pointed: self.asked.pointed,
            house: self.asked.house,
            goal: self.asked.goal,
            own_goal: self.asked.own_goal,
            map: self.map,
            rules: self.rules,
            numbers,
            tables,
            manual: outside::has_manual(self.game),
        }
    }
}

/// What the map says of itself goes to the front of what the view has said, unless that is there
/// already. Returns whether it says anything.
fn about_the_map(said: &mut Vec<(String, String)>, map: &str, words: &str) -> bool {
    let words = words.trim();
    if !words.is_empty() && !map.is_empty() && !said.iter().any(|g| g.1.trim() == words) {
        said.insert(0, (map.to_owned(), words.to_owned()));
    }
    !map.is_empty() && said.iter().any(|g| g.0 == map && !g.1.trim().is_empty())
}

/// Whether this match, whose goal is none of the options, is won as usual. The words of a map may be a story, or only
/// the wish of whoever drew it: without a script the match itself knows only one way to win.
fn is_usual(m: &Match, said: &[(String, String)], map: &str) -> bool {
    let own = m.scripts().is_some() || m.s4().is_some_and(|g| g.script.setup.script.as_deref().is_some_and(|s| !s.trim_ascii().is_empty()));
    said.is_empty() || !own && !options::campaign() && said.iter().all(|g| !g.0.is_empty() && g.0 == map)
}

/// How this match is won, for a page with its task that has only what the map says (`said`, with its title). `None`:
/// that is all there is to say.
pub fn to_win(session: &Session, said: Option<&(String, String)>, map: &str) -> Option<String> {
    let m = session.running();
    match m.race() {
        Some(race) => Some(format!("{}\n{}", goal::title(race.goal), goal::about(race))),
        None => {
            let said: Vec<_> = said.filter(|g| !g.1.trim().is_empty()).cloned().into_iter().collect();
            is_usual(m, &said, map).then(|| tr!("ui-help-goal-usual"))
        }
    }
}

/// `said`: by the view, titles (or nothing) and texts. The rule of a goal comes first, then how
/// far everybody is.
fn goals(session: &Session, said: Vec<(String, String)>, player: Option<u8>, map: &str) -> Vec<(String, String)> {
    let m = session.running();
    // (a map may have no more than a name)
    let said: Vec<_> = said.into_iter().filter(|g| !g.1.trim().is_empty()).collect();
    let Some(race) = m.race() else {
        let usual = is_usual(m, &said, map).then(|| (String::new(), tr!("ui-help-goal-usual")));
        return said.into_iter().chain(usual).collect();
    };
    let (states, mut all): (Vec<_>, Vec<_>) = said.into_iter().partition(|g| g.0.is_empty());
    let states = match states.is_empty() {
        true => goal::lines(m, player, &table::names(session, &table::people(session)), !session.is_multiplayer()),
        false => states.into_iter().map(|g| g.1).collect(),
    };
    all.insert(0, (goal::title(race.goal), format!("{}\n\n{}", goal::about(race), states.join("\n"))));
    all
}

/// One kind of soldier of The Settlers IV on one level.
#[derive(Clone, Copy, PartialEq)]
struct Soldier {
    kind: u16,
    health: i32,
    /// What a blow takes: in the land of others, and at home.
    away: i32,
    home: i32,
    /// From one blow to the next, in milliseconds.
    pace: u32,
}

/// With the fighting strength their player has now.
struct Soldiers {
    /// In percent.
    away: i32,
    home: i32,
    own: Vec<Soldier>,
    /// Of the others who play, by the number of their tribe, with their own strength.
    others: Vec<(u8, Vec<Soldier>)>,
}

/// Swordsmen and archers, each on three levels.
const RANKS: std::ops::RangeInclusive<u16> = 29..=34;

impl Soldiers {
    /// `None`: this player has none that fight like that.
    fn of(g: &Game, player: u8, tribes: Vec<u8>) -> Option<Self> {
        let (away, home) = (g.offence(player), g.defence(player));
        let all = |tribe: u8| {
            let special = ui::guise::special_soldier_of(tribe);
            // (medics heal, but they fight, too)
            let kinds = RANKS.chain(special..special + 3);
            let one = |kind: u16| {
                let v = g.settler_values(tribe, kind).filter(|v| v.health > 0 && v.damage > 0)?;
                let hit = |strength: i32| ((strength * v.damage + 127) >> 8).max(1);
                let ticks = g.attack_frames(tribe, kind, military::fight_part(kind, false), 0).1;
                Some(Soldier { kind, health: v.health, away: hit(away), home: hit(home), pace: BEAT.ms(ticks) as u32 })
            };
            kinds.filter_map(one).collect::<Vec<_>>()
        };
        let mut armies = tribes.into_iter().filter(|t| *t != military::DARK_TRIBE).map(|t| (t, all(t))).filter(|a| !a.1.is_empty());
        let own = armies.next()?;
        let others = std::iter::once(own.clone()).chain(armies).collect();
        Some(Self { away: (away * 100) >> 8, home: (home * 100) >> 8, own: own.1, others })
    }

    fn tables(&self, titles: &HashMap<String, String>, number: &dyn Fn(&str) -> String) -> Vec<Table> {
        let kind = |s: &Soldier| {
            let key = own::name(defines::SETTLER_TYPES, own::SETTLER_TYPES, i32::from(s.kind)).unwrap_or_default();
            titles.get(key).cloned().unwrap_or_else(|| key.trim_start_matches("SETTLER_").to_lowercase())
        };
        let level = |n: usize| n % 3 + 1;
        let name = |n: usize, s: &Soldier| tr!("ui-help-soldier", name = kind(s).as_str(), level = level(n) as u32);
        let value = |s: &Soldier| {
            let pace = number(&format!("{:.1}", s.pace as f32 / 1000.0));
            tr!("ui-help-soldier-values", health = s.health, away = s.away, home = s.home, time = pace.as_str())
        };
        let mut all = vec![Table {
            title: tr!("ui-help-soldiers"),
            text: tr!("ui-help-soldiers-text", away = self.away, home = self.home),
            lines: self.own.iter().enumerate().map(|(n, s)| (name(n, s), value(s))).collect(),
        }];
        // tribes whose soldiers live equally long are one table
        let lives = |army: &[Soldier]| army.iter().take(6).map(|s| s.health).collect::<Vec<_>>();
        let mut known: Vec<Vec<i32>> = Vec::new();
        for (tribe, army) in &self.others {
            if known.contains(&lives(army)) {
                continue;
            }
            known.push(lives(army));
            let blows = |s: &Soldier| {
                let of_kind = |three: &[Soldier]| {
                    let count: Vec<String> = three.iter().map(|o| blows(o.health, s.away).to_string()).collect();
                    format!("{}: {}", three.first().map_or(String::new(), kind), count.join(" / "))
                };
                army.chunks(3).map(of_kind).collect::<Vec<_>>().join(" · ")
            };
            all.push(Table {
                title: tr!("ui-help-blows"),
                text: tr!("ui-help-blows-text"),
                lines: self.own.iter().enumerate().map(|(n, s)| (name(n, s), blows(s))).collect(),
            });
            if known.len() > 1 {
                let last = all.len() - 1;
                all[last].title = format!("{} ({})", tr!("ui-help-blows"), tr!(&format!("page-tribe-s4-{tribe}")));
            }
        }
        all
    }
}

fn blows(health: i32, damage: i32) -> i32 {
    (health + damage - 1) / damage.max(1)
}

/// What the signs of a geologist of The Settlers IV say about the ground.
fn signs() -> Table {
    // (coal; the others have signs of the same three sizes)
    let mut sizes: Vec<(u16, u8, u8)> = Vec::new();
    for amount in 1..=15 {
        let sign = specialists::sign_for(0x10 | amount);
        match sizes.last_mut().filter(|s| s.0 == sign) {
            Some(s) => s.2 = amount,
            None => sizes.push((sign, amount, amount)),
        }
    }
    let names = [tr!("ui-help-sign-small"), tr!("ui-help-sign-middle"), tr!("ui-help-sign-large")];
    Table {
        title: tr!("ui-help-signs"),
        text: tr!("ui-help-signs-text"),
        lines: names.into_iter().zip(sizes).map(|(name, (_, from, to))| (name, format!("{from}–{to}"))).collect(),
    }
}

/// Pieces of a picture, each in the middle of a ground of the shape that lists have for pictures.
/// `None`: nothing there, or something so long that it is a line of words.
pub(crate) fn cut(rgba: &[u8], (w, h): (u32, u32), places: &[[f32; 4]]) -> Vec<Option<Image>> {
    let one = |[x, y, width, height]: &[f32; 4]| {
        let within = |v: f32, all: u32| v.round().clamp(0.0, all as f32) as u32;
        let (left, top) = (within(*x, w), within(*y, h));
        let (cw, ch) = (within(x + width, w) - left, within(y + height, h) - top);
        if cw < 8 || ch < 8 || cw > ch * 4 || ch > cw * 4 {
            return None;
        }
        let (iw, ih) = (cw.max(ch * 3 / 2), ch.max(cw * 2 / 3));
        let (dx, dy) = ((iw - cw) / 2, (ih - ch) / 2);
        let mut out = vec![0; (iw * ih * 4) as usize];
        for line in 0..ch {
            let from = (((top + line) * w + left) * 4) as usize;
            let to = (((dy + line) * iw + dx) * 4) as usize;
            let len = (cw * 4) as usize;
            out[to..to + len].copy_from_slice(&rgba[from..from + len]);
        }
        // (a window's picture may have any alpha)
        for line in 0..ch {
            let to = (((dy + line) * iw + dx) * 4) as usize;
            out[to..to + (cw * 4) as usize].chunks_exact_mut(4).for_each(|p| p[3] = 255);
        }
        Some(Image { w: iw, h: ih, rgba: out })
    };
    places.iter().map(one).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pieces_of_a_picture() {
        let (w, h) = (60u32, 40u32);
        let rgba: Vec<u8> = (0..h).flat_map(|y| (0..w).flat_map(move |x| [x as u8, y as u8, 0, 0])).collect();
        let all = cut(&rgba, (w, h), &[[10.0, 5.0, 12.0, 24.0], [50.0, 30.0, 32.0, 32.0], [0.0; 4], [0.0, 0.0, 60.0, 10.0], [70.0, 0.0, 20.0, 20.0]]);
        let sizes: Vec<_> = all.iter().map(|i| i.as_ref().map(|i| (i.w, i.h))).collect();
        assert_eq!(sizes, [Some((36, 24)), Some((15, 10)), None, None, None]);
        let first = all[0].as_ref().unwrap();
        let at = |x: u32, y: u32| &first.rgba[((y * first.w + x) * 4) as usize..][..4];
        assert_eq!((at(0, 0), at(12, 0), at(23, 23), at(24, 0)), (&[0, 0, 0, 0][..], &[10, 5, 0, 255][..], &[21, 28, 0, 255][..], &[0, 0, 0, 0][..]));
    }

    #[test]
    fn the_words_of_the_map_come_first() {
        let pair = |a: &str, b: &str| (a.to_string(), b.to_string());
        let mut said = vec![pair("", "Three of five.")];
        assert!(!about_the_map(&mut said, "The Bay", " ") && said.len() == 1);
        assert!(about_the_map(&mut said, "The Bay", "Find gold. "));
        assert_eq!(said, [pair("The Bay", "Find gold."), pair("", "Three of five.")]);
        // the view may have told them by itself
        assert!(about_the_map(&mut said, "The Bay", "Find gold.") && about_the_map(&mut said, "The Bay", ""));
        assert_eq!(said.len(), 2);
        // a map may have no more than a name
        assert!(!about_the_map(&mut vec![pair("The Bay", "")], "The Bay", ""));
    }

    #[test]
    fn who_falls_when() {
        assert_eq!((blows(100, 10), blows(101, 10), blows(5, 10)), (10, 11, 1));
        let sizes = signs().lines.into_iter().map(|l| l.1).collect::<Vec<_>>();
        assert_eq!(sizes, ["1–5", "6–10", "11–15"]);
    }
}
