//! What a map's script wants to know of the screen in front of a person: whether they see a place,
//! what they have chosen, which page is open. The lessons of the original wait for such things, and
//! some missions, too.
//!
//! Only the program at that screen knows it, but the answer decides what happens on every machine.
//! So a question is part of the state ([`Asked`]), and the answer comes as an order of that player
//! ([`Command::Screen`](crate::game::Command)) whenever it changes. Until then it is "no".
//! Somebody is enough: if several people play, it counts as soon as one of them sees it.

use crate::entity::{Id, Kind};
use crate::game::{Command, Game};
use crate::grid::Pos;
use crate::ids::building;
use crate::script::{ScriptOutput, ScriptState, event};
use serde::{Deserialize, Serialize};
use wusel_script::Value;

/// A script that wants to know more loses the oldest questions.
const MOST: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Question {
    /// Is this place in the view?
    Seen(Pos),
    /// Is a building of this kind chosen?
    Building(u16),
    /// At least so many settlers of this kind?
    Settlers { kind: u16, least: u16 },
    /// At least so many vehicles of this kind?
    Vehicles { kind: u8, least: u16 },
}

/// A question the script has put, and the players whose answer is "yes".
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Asked {
    pub what: Question,
    pub yes: Vec<u8>,
}

/// What a lesson has on the screen: a savegame of it begins with the same.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Lesson {
    /// The names of the two texts.
    pub texts: [String; 2],
    /// The arrow in the panel, and the cell it speaks of.
    pub arrow: Option<Pos>,
    pub place: Option<Pos>,
    /// Only these buttons can be used.
    pub controls: Option<Vec<i32>>,
    /// The whole map is seen.
    pub revealed: bool,
}

impl Lesson {
    fn hear(&mut self, out: &ScriptOutput) {
        let pos = |p: &Option<(i32, i32)>| p.map(|(x, y)| Pos { x, y });
        match out {
            ScriptOutput::TutorialText { name, line } => self.texts[usize::from(*line != 0)].clone_from(name),
            ScriptOutput::Marker(p) => self.arrow = pos(p),
            ScriptOutput::WorldCursor(p) => self.place = pos(p),
            ScriptOutput::EnableOnly(c) => self.controls.clone_from(c),
            ScriptOutput::EnableControls(c) => {
                if let Some(all) = &mut self.controls {
                    all.extend(c);
                    all.sort_unstable();
                    all.dedup();
                }
            }
            ScriptOutput::RevealMap(on) => self.revealed = *on,
            _ => {}
        }
    }

    /// Everything once more, for a screen that begins in the middle of the lesson.
    pub fn again(&self) -> Vec<ScriptOutput> {
        let at = |p: Option<Pos>| p.map(|p| (p.x, p.y));
        let texts = self.texts.iter().enumerate().filter(|(_, n)| !n.is_empty());
        let mut all: Vec<ScriptOutput> = texts.map(|(line, n)| ScriptOutput::TutorialText { name: n.clone(), line: line as i32 }).collect();
        all.extend([ScriptOutput::Marker(at(self.arrow)), ScriptOutput::WorldCursor(at(self.place)), ScriptOutput::EnableOnly(self.controls.clone())]);
        if self.revealed {
            all.push(ScriptOutput::RevealMap(true));
        }
        all
    }
}

impl ScriptState {
    /// Something for the screen that stays there.
    pub(crate) fn show(&mut self, out: ScriptOutput) {
        self.lesson.hear(&out);
        self.outbox.push(out);
    }
}

/// What a person's screen tells the script. All but the answers is only heard by lessons.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum News {
    Answer { to: Question, yes: bool },
    /// The space bar.
    Space,
    /// A kind of building was chosen to be placed.
    Picked(u16),
    /// A button (its number in the interface; 0: another page).
    Button(u16),
    /// A page or a column opened (its number in the scripts' table `Menu`).
    Page(u16),
}

/// The pages and columns with a number in the scripts' table `Menu`, by their number in the
/// interface.
pub fn page(container: usize) -> Option<u16> {
    Some(match container {
        9 => 3424,
        11 => 3425,
        10 => 3426,
        12 => 3427,
        13 => 3428,
        31 => 3432,
        32 => 3440,
        30 => 3448,
        27 => 3456,
        25 => 3464,
        26 => 3472,
        56 => 3592,
        55 => 3600,
        48 => 3608,
        47 => 3616,
        46 => 3624,
        49 => 3632,
        53 => 3640,
        54 => 3648,
        50 => 3656,
        52 => 3664,
        51 => 3672,
        _ => return None,
    })
}

impl Game {
    /// The script asks. What nobody has answered yet is "no".
    pub(crate) fn ask_screen(&mut self, what: Question) -> bool {
        let asked = &mut self.script.asked;
        if let Some(a) = asked.iter().find(|a| a.what == what) {
            return !a.yes.is_empty();
        }
        if asked.len() >= MOST {
            asked.remove(0);
        }
        asked.push(Asked { what, yes: Vec::new() });
        false
    }

    /// Whether this is chosen, if these things are. Of places it says nothing.
    pub fn is_chosen(&self, what: Question, chosen: &[Id]) -> bool {
        let count = |wanted: &dyn Fn(&Kind) -> bool| chosen.iter().filter(|id| self.entities.get(**id).is_some_and(|e| e.alive && wanted(&e.kind))).count();
        match what {
            Question::Seen(_) => false,
            Question::Building(kind) => count(&|k| matches!(k, Kind::Building(b) if building::plain(b.btype) == kind)) > 0,
            Question::Settlers { kind, least } => count(&|k| matches!(k, Kind::Settler(s) if s.stype == kind)) >= usize::from(least),
            Question::Vehicles { kind, least } => count(&|k| matches!(k, Kind::Vehicle(v) if v.vtype == kind)) >= usize::from(least),
        }
    }

    pub(crate) fn hear_screen(&mut self, player: u8, news: News) {
        if let News::Answer { to, yes } = news {
            // (a question that is not open any more is no matter)
            if let Some(a) = self.script.asked.iter_mut().find(|a| a.what == to) {
                a.yes.retain(|p| *p != player);
                if yes {
                    a.yes.push(player);
                }
            }
            return;
        }
        if !self.script.setup.tutorial {
            return;
        }
        match news {
            News::Space => self.script_event(event::SPACE, &[]),
            News::Picked(kind) => self.script_event(event::DRAG_BUILDING, &[i32::from(kind)]),
            News::Button(id) => self.script_event(event::COMMAND, &[i32::from(id)]),
            News::Page(number) => {
                if let Some(lua) = self.script.lua.as_mut() {
                    lua.set_global("gActiveMenu", Value::Num(f64::from(number)));
                }
                self.script_event(event::MENUCLICK, &[i32::from(number), 0, 0]);
            }
            News::Answer { .. } => {}
        }
    }

    /// Orders that the lessons wait for.
    pub(crate) fn tell_lesson(&mut self, issuer: u8, cmd: &Command) {
        if issuer == 0 || !self.script.setup.tutorial || self.script.is_computer(i32::from(issuer)) {
            return;
        }
        match cmd {
            Command::MoveUnits { ids, .. } | Command::MoveSpecialists { ids, .. } | Command::PioneerWay { ids, .. } if !ids.is_empty() => self.script_event(event::WARRIOR_SENT, &[]),
            Command::SetToolOrder { good, count, .. } | Command::SetWeaponOrder { good, count, .. } => self.script_event(event::PRODUCTION, &[i32::from(*good), i32::from(*count)]),
            _ => {}
        }
    }
}
