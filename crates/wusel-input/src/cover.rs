// SPDX-License-Identifier: GPL-3.0-or-later

//! Something of the client lies over a part of somebody's view while their match goes on below it,
//! such as the small window that tells what a house needs: what they do there is for it, everything
//! else is for the match.

use crate::{
    action::{Action, Context},
    feel::Rect,
    input::Out,
    mapper::Phase,
};

/// What somebody did there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Done {
    /// Their pointer is here now, in pixels of the window; also when it has just left.
    Moved(f32, f32),
    /// The button they click with.
    Click { down: bool },
    /// Steps of the wheel, up is positive.
    Wheel(f32),
    /// What leads back everywhere (Escape, a button of the controller), wherever the pointer is.
    Back,
}

#[derive(Debug, Default)]
pub struct Cover {
    at: Option<Rect>,
    pointer: Option<(f32, f32)>,
    /// What went down there: where it goes up again does not matter.
    held: Option<Action>,
}

impl Cover {
    /// Where it is now, in pixels of the window; `None`: it is gone.
    pub fn lay(&mut self, at: Option<Rect>) {
        self.at = at;
    }

    fn is_on(&self) -> bool {
        self.at.zip(self.pointer).is_some_and(|(r, (x, y))| r.contains(x, y))
    }

    /// What this means there, and whether the match hears of it. `left`: with the left button, if
    /// it is a click at all.
    pub fn takes(&mut self, out: &Out, left: impl Fn(Action) -> Option<bool>) -> (Option<Done>, bool) {
        let act = match out {
            Out::Pointer { x, y, .. } => {
                let was = self.is_on();
                self.pointer = Some((*x, *y));
                return ((was || self.is_on()).then_some(Done::Moved(*x, *y)), true);
            }
            Out::Act(act) => act,
            _ => return (None, true),
        };
        let left = left(act.action);
        if act.phase == Phase::Up && self.held == Some(act.action) {
            self.held = None;
            return ((left == Some(true)).then_some(Done::Click { down: false }), false);
        }
        if self.at.is_none() || act.context == Context::Text {
            return (None, true);
        }
        match act.action {
            Action::Cancel | Action::Back if act.phase == Phase::Down => {
                self.held = Some(act.action);
                (Some(Done::Back), false)
            }
            _ if !self.is_on() => (None, true),
            Action::DragMap if act.phase == Phase::Down => {
                self.held = Some(act.action);
                (None, false)
            }
            _ if left.is_some() && act.phase == Phase::Down => {
                self.held = Some(act.action);
                ((left == Some(true)).then_some(Done::Click { down: true }), false)
            }
            Action::ZoomIn | Action::ListUp if act.phase == Phase::Step => (Some(Done::Wheel(act.amount.abs())), false),
            Action::ZoomOut | Action::ListDown if act.phase == Phase::Step => (Some(Done::Wheel(-act.amount.abs())), false),
            _ => (None, true),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mapper::Act;

    fn act(action: Action, phase: Phase) -> Out {
        Out::Act(Act { context: Context::Match, action, phase, amount: 1.0 })
    }

    fn to(x: f32) -> Out {
        Out::Pointer { x, y: 50.0, warp: false }
    }

    fn takes(c: &mut Cover, out: Out) -> (Option<Done>, bool) {
        c.takes(&out, |a| match a {
            Action::Select => Some(true),
            Action::Order => Some(false),
            _ => None,
        })
    }

    #[test]
    fn only_what_happens_on_it() {
        let c = &mut Cover::default();
        // nothing there: everything is for the match
        for out in [to(150.0), act(Action::Select, Phase::Down), act(Action::Select, Phase::Up), act(Action::Cancel, Phase::Down)] {
            assert_eq!(takes(c, out), (None, true));
        }
        // it opens under the pointer
        c.lay(Some(Rect::new(100.0, 0.0, 100.0, 100.0)));
        assert_eq!(takes(c, act(Action::Select, Phase::Down)), (Some(Done::Click { down: true }), false));
        // (the match sees the pointer, and the button goes up elsewhere)
        assert_eq!(takes(c, to(300.0)), (Some(Done::Moved(300.0, 50.0)), true));
        assert_eq!(takes(c, act(Action::Select, Phase::Up)), (Some(Done::Click { down: false }), false));
        // beside it nothing is taken, except what leads back
        assert_eq!(takes(c, to(310.0)), (None, true));
        for a in [Action::Select, Action::Order, Action::ZoomIn, Action::Pause] {
            assert_eq!(takes(c, act(a, Phase::Down)), (None, true));
        }
        assert_eq!(takes(c, act(Action::Select, Phase::Up)), (None, true));
        assert_eq!(takes(c, act(Action::Cancel, Phase::Down)), (Some(Done::Back), false));
        assert_eq!(takes(c, act(Action::Cancel, Phase::Up)), (None, false));
        // on it: the wheel turns its page, no order is given, keys go on
        takes(c, to(120.0));
        assert_eq!(takes(c, act(Action::ZoomOut, Phase::Step)), (Some(Done::Wheel(-1.0)), false));
        assert_eq!(takes(c, act(Action::Order, Phase::Down)), (None, false));
        assert_eq!(takes(c, act(Action::Order, Phase::Up)), (None, false));
        assert_eq!(takes(c, act(Action::Pause, Phase::Down)), (None, true));
        // whoever writes keeps the key that leads back
        let text = Out::Act(Act { context: Context::Text, action: Action::Cancel, phase: Phase::Down, amount: 1.0 });
        assert_eq!(takes(c, text), (None, true));
        // what was held when it closed is not for the match
        takes(c, act(Action::Select, Phase::Down));
        c.lay(None);
        assert_eq!(takes(c, act(Action::Select, Phase::Up)), (Some(Done::Click { down: false }), false));
        assert_eq!(takes(c, act(Action::Select, Phase::Down)), (None, true));
    }
}
