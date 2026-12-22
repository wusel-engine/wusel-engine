// Ported from JSettlers (https://github.com/paulwedeck/settlers-remake), commit 6ad8c4230a4a
// Copyright (c) 2015 - 2018
// The original is under the MIT License, see LICENSE-JSETTLERS.

//! Animations of the settlers, ships and donkeys. The tables are JSettlers'
//! own text files (`data/movables*.txt`), one for all peoples and one for each.

use super::{Action, Direction, Good, People, PictureRef, Settler};
use crate::{Error, Result, invalid};
use std::{collections::HashMap, sync::LazyLock};

const COMMON: &str = include_str!("../../data/movables.txt");
const PEOPLES: [(People, &str); 4] = [
    (People::Roman, include_str!("../../data/movables-roman.txt")),
    (
        People::Egyptian,
        include_str!("../../data/movables-egyptian.txt"),
    ),
    (People::Asian, include_str!("../../data/movables-asian.txt")),
    (
        People::Amazon,
        include_str!("../../data/movables-amazon.txt"),
    ),
];

/// Part of a settler sequence.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Animation {
    pub file: u8,
    pub sequence: u16,
    pub start: u16,
    /// Number of frames; negative: played backwards from `start`.
    pub frames: i16,
}

impl Animation {
    /// Picture at a progress of 0 to 1. While a settler walks one tile, only
    /// half of the walking animation plays, see [`walk_progress`].
    pub fn at(&self, progress: f32) -> PictureRef {
        let n = self.frames as i32;
        let step = (progress * n as f32) as i32;
        let step = if n >= 0 {
            step.clamp(0, (n - 1).max(0))
        } else {
            step.clamp(n + 1, 0)
        };
        let frame = (self.start as i32 + step).clamp(0, u16::MAX as i32);
        PictureRef::settler(self.file, self.sequence, frame as u16)
    }
}

/// Progress of the walking animation while going one tile; left and right
/// steps alternate.
pub fn walk_progress(progress: f32, right_step: bool) -> f32 {
    progress / 2.0 + if right_step { 0.5 } else { 0.0 }
}

type Key = (
    Option<People>,
    Option<Settler>,
    Option<Action>,
    Option<Good>,
    Option<Direction>,
);

/// File number, fixed or as last digit of the people's files.
#[derive(Debug, Clone, Copy)]
enum FileSpec {
    Fixed(u8),
    OfPeople(u8),
}

struct Template {
    parameters: Vec<String>,
    lines: Vec<String>,
}

#[derive(Default)]
struct Tables {
    rules: HashMap<Key, (FileSpec, Animation)>,
}

static TABLES: LazyLock<Tables> = LazyLock::new(|| {
    // the built-in tables are checked by a test
    Tables::built_in().unwrap_or_default()
});

/// The animation for a settler of a people doing something while carrying (or
/// working on) a good. Always gives something: rules left open in the
/// people's table fall back to the Romans, and those to a bearer.
///
/// A few animations do not exist in the people's graphics files; JSettlers
/// then shows the Romans' one. [`crate::graphics::Graphics::settler`] does this.
///
/// Ships use the good to choose a layer: iron = hull, trunk = sail, plank =
/// front, tree = ship under construction.
pub fn animation(
    people: People,
    settler: Settler,
    action: Action,
    good: Good,
    direction: Direction,
) -> Animation {
    TABLES
        .find(people, settler, action, good, direction)
        .or_else(|| TABLES.find(People::Roman, settler, action, good, direction))
        .unwrap_or(Animation {
            file: 10,
            sequence: 0,
            start: 0,
            frames: 1,
        })
}

/// Every animation in the tables, with the files' own people filled in.
pub fn all_animations() -> Vec<Animation> {
    let mut all = Vec::new();
    for (key, (file, animation)) in &TABLES.rules {
        for &people in People::ALL {
            if key.0.is_none_or(|p| p == people) {
                all.push(file.fill_in(people, *animation));
            }
        }
    }
    all.sort_by_key(|a| (a.file, a.sequence, a.start, a.frames));
    all.dedup();
    all
}

impl FileSpec {
    fn fill_in(self, people: People, animation: Animation) -> Animation {
        let file = match self {
            FileSpec::Fixed(file) => file,
            FileSpec::OfPeople(digit) => people.file(digit),
        };
        Animation { file, ..animation }
    }
}

impl Tables {
    fn built_in() -> Result<Self> {
        let mut tables = Self::default();
        let mut templates = HashMap::new();
        tables.read(None, COMMON, &mut templates)?;
        for (people, text) in PEOPLES {
            tables.read(Some(people), text, &mut templates)?;
        }
        Ok(tables)
    }

    /// The most special rule wins; direction counts most, then good, action,
    /// settler and people.
    fn find(
        &self,
        people: People,
        settler: Settler,
        action: Action,
        good: Good,
        direction: Direction,
    ) -> Option<Animation> {
        (0..32).rev().find_map(|given: u32| {
            let on = |bit: u32| given & (1 << bit) != 0;
            let key = (
                on(0).then_some(people),
                on(1).then_some(settler),
                on(2).then_some(action),
                on(3).then_some(good),
                on(4).then_some(direction),
            );
            let (file, animation) = self.rules.get(&key)?;
            Some(file.fill_in(people, *animation))
        })
    }

    fn read(
        &mut self,
        people: Option<People>,
        text: &str,
        templates: &mut HashMap<String, Template>,
    ) -> Result<()> {
        let mut open: Option<(String, Template)> = None;
        for (n, line) in text.lines().enumerate() {
            let result = if line.is_empty() || line.starts_with('#') {
                Ok(())
            } else if line.starts_with('}') {
                match open.take() {
                    Some((name, template)) => {
                        templates.insert(name, template);
                        Ok(())
                    }
                    None => invalid("} without a template"),
                }
            } else if let Some(head) = line.strip_prefix('!') {
                let mut words = head.trim_end().trim_end_matches('{').split_whitespace();
                let name = words.next().unwrap_or_default().to_owned();
                let parameters = words.map(str::to_owned).collect();
                let lines = Vec::new();
                open = Some((name, Template { parameters, lines }));
                Ok(())
            } else {
                expand(line, templates).and_then(|lines| {
                    for line in lines {
                        match &mut open {
                            Some((_, template)) => template.lines.push(line),
                            None => self.rule(people, &line)?,
                        }
                    }
                    Ok(())
                })
            };
            result.map_err(|e| Error::Invalid(format!("settler table, line {}: {e}", n + 1)))?;
        }
        Ok(())
    }

    /// `settler, action, good, direction = file, sequence, start, frames`
    fn rule(&mut self, people: Option<People>, line: &str) -> Result<()> {
        let bad = || Error::Invalid(format!("not a rule: {line}"));
        fn kind<T>(word: &str, find: impl Fn(&str) -> Option<T>) -> Result<Option<T>> {
            if word == "*" {
                return Ok(None);
            }
            let unknown = || Error::Invalid(format!("unknown name {word}"));
            find(word).map(Some).ok_or_else(unknown)
        }
        let (left, right) = line.split_once('=').ok_or_else(bad)?;
        let left: Vec<_> = left.split(',').map(str::trim).collect();
        let right: Vec<_> = right.split(',').map(str::trim).collect();
        let [settler, action, good, direction] = left[..] else {
            return Err(bad());
        };
        let [file, sequence, start, frames] = right[..] else {
            return Err(bad());
        };
        let file = match file.strip_prefix('c') {
            Some(digit) => FileSpec::OfPeople(digit.parse().map_err(|_| bad())?),
            None => FileSpec::Fixed(file.parse().map_err(|_| bad())?),
        };
        let animation = Animation {
            file: 0,
            sequence: sequence.parse().map_err(|_| bad())?,
            start: start.parse().map_err(|_| bad())?,
            frames: frames.parse().map_err(|_| bad())?,
        };
        let key = (
            people,
            kind(settler, Settler::from_name)?,
            kind(action, Action::from_name)?,
            kind(good, Good::from_name)?,
            kind(direction, Direction::from_name)?,
        );
        // of equal rules the first one counts
        self.rules.entry(key).or_insert((file, animation));
        Ok(())
    }
}

/// Replaces `NAME(arguments)` by the lines of the template.
fn expand(line: &str, templates: &HashMap<String, Template>) -> Result<Vec<String>> {
    let Some((name, arguments)) = line.split_once('(') else {
        return Ok(vec![line.to_owned()]);
    };
    let template = templates
        .get(name.trim())
        .ok_or_else(|| Error::Invalid(format!("unknown template {name}")))?;
    let Some((arguments, _)) = arguments.split_once(')') else {
        return invalid("missing )");
    };
    let arguments: Vec<_> = arguments.split(',').collect();
    if arguments.len() != template.parameters.len() {
        return invalid(format!("wrong number of arguments for {name}"));
    }
    let mut variables: Vec<(&str, String)> = template
        .parameters
        .iter()
        .zip(arguments)
        .map(|(p, a)| (p.as_str(), a.trim().to_owned()))
        .collect();
    let mut out = Vec::new();
    for line in &template.lines {
        let mut line = line.clone();
        for (name, value) in &variables {
            line = line.replace(&format!("${name}"), value);
        }
        // `%variable = a + b` changes a variable for the following lines
        let Some(calculation) = line.strip_prefix('%') else {
            out.push(line);
            continue;
        };
        let (target, value) = calculation
            .split_once('=')
            .and_then(|(t, e)| Some((t.trim(), calculate(e)?.to_string())))
            .ok_or_else(|| Error::Invalid(format!("not a calculation: {line}")))?;
        match variables.iter_mut().find(|v| v.0 == target) {
            Some(v) => v.1 = value,
            None => return invalid(format!("unknown variable {target}")),
        }
    }
    Ok(out)
}

fn calculate(expression: &str) -> Option<i32> {
    let mut words = expression.split_whitespace();
    let a: i32 = words.next()?.parse().ok()?;
    let operator = words.next()?;
    let b: i32 = words.next()?.parse().ok()?;
    match operator {
        _ if words.next().is_some() => None,
        "+" => a.checked_add(b),
        "-" => a.checked_sub(b),
        "*" => a.checked_mul(b),
        "/" => a.checked_div(b),
        "%" => a.checked_rem(b),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn built_in_tables_are_valid() {
        let tables = Tables::built_in().unwrap();
        assert!(tables.rules.len() > 1000, "{}", tables.rules.len());
        assert!(all_animations().len() > 1000);
    }

    #[test]
    fn templates_and_priorities() {
        let text = "\
!T s seq {
$s, *, *, EAST = c1, $seq, 0, 4
%seq = $seq + 1
$s, *, *, WEST = 11, $seq, 7, -4
}
!U s {
T($s, 5)
}
U(BAKER)
BAKER, WALKING, *, * = 99, 0, 0, 1
BAKER, WALKING, *, * = 98, 0, 0, 1
";
        let mut t = Tables::default();
        t.read(None, text, &mut HashMap::new()).unwrap();
        let find = |action, direction| {
            t.find(
                People::Asian,
                Settler::Baker,
                action,
                Good::NoMaterial,
                direction,
            )
        };
        let east = find(Action::Walking, Direction::East).unwrap();
        assert_eq!((east.file, east.sequence), (31, 5));
        let west = find(Action::Walking, Direction::West).unwrap();
        assert_eq!((west.file, west.sequence, west.frames), (11, 6, -4));
        assert_eq!(
            find(Action::Walking, Direction::NorthEast).unwrap().file,
            99
        );
        assert_eq!(find(Action::Action1, Direction::NorthEast), None);
        for bad in [
            "}",
            "X(1)",
            "BAKER = 1",
            "A, *, *, * = 1, 1, 1, 1",
            "*, *, *, * = 1, 1, 1, x",
        ] {
            assert!(t.read(None, bad, &mut HashMap::new()).is_err(), "{bad}");
        }
    }

    #[test]
    fn frames() {
        let frame = |a: Animation, p| match a.at(p) {
            PictureRef::Settler { frame, .. } => frame,
            _ => unreachable!(),
        };
        let mut a = Animation {
            file: 1,
            sequence: 2,
            start: 10,
            frames: 4,
        };
        assert_eq!(
            [0.0, 0.3, 0.99, 1.0, 5.0].map(|p| frame(a, p)),
            [10, 11, 13, 13, 13]
        );
        a.frames = -4;
        assert_eq!(
            [0.0, 0.3, 0.99, 1.0, 5.0].map(|p| frame(a, p)),
            [10, 9, 7, 7, 7]
        );
        assert_eq!(frame(a, f32::NAN), 10);
        assert_eq!(walk_progress(0.5, true), 0.75);
    }

    #[test]
    fn known_animations() {
        let a = animation(
            People::Amazon,
            Settler::Bearer,
            Action::NoAction,
            Good::Plank,
            Direction::West,
        );
        assert_eq!((a.file, a.sequence, a.start, a.frames), (40, 1, 12, 1));
    }
}
