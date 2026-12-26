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

/// What somebody did there, and where their pointer was, in pixels of the window.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Done {
    pub what: What,
    pub at: (f32, f32),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum What {
    /// The pointer has moved; also when it has just left.
    Moved,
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
        let was = self.is_on();
        if let Out::Pointer { x, y, .. } = out {
            self.pointer = Some((*x, *y));
        }
        let (what, goes_on) = self.means(out, was, left);
        (what.map(|what| Done { what, at: self.pointer.unwrap_or_default() }), goes_on)
    }

    /// `was`: the pointer was on it before.
    fn means(&mut self, out: &Out, was: bool, left: impl Fn(Action) -> Option<bool>) -> (Option<What>, bool) {
        let act = match out {
            Out::Pointer { .. } => return ((was || self.is_on()).then_some(What::Moved), true),
            Out::Act(act) => act,
            _ => return (None, true),
        };
        let left = left(act.action);
        let click = |down| (left == Some(true)).then_some(What::Click { down });
        if act.phase == Phase::Up && self.held == Some(act.action) {
            self.held = None;
            return (click(false), false);
        }
        if self.at.is_none() || act.context == Context::Text {
            return (None, true);
        }
        match act.action {
            Action::Cancel | Action::Back if act.phase == Phase::Down => {
                self.held = Some(act.action);
                (Some(What::Back), false)
            }
            _ if !self.is_on() => (None, true),
            Action::DragMap if act.phase == Phase::Down => {
                self.held = Some(act.action);
                (None, false)
            }
            _ if left.is_some() && act.phase == Phase::Down => {
                self.held = Some(act.action);
                (click(true), false)
            }
            Action::ZoomIn | Action::ListUp if act.phase == Phase::Step => (Some(What::Wheel(act.amount.abs())), false),
            Action::ZoomOut | Action::ListDown if act.phase == Phase::Step => (Some(What::Wheel(-act.amount.abs())), false),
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

    fn takes(c: &mut Cover, out: Out) -> (Option<What>, bool) {
        let (done, goes_on) = c.takes(&out, |a| match a {
            Action::Select => Some(true),
            Action::Order => Some(false),
            _ => None,
        });
        // (it says where the pointer is, too: the window may have come there under it)
        assert!(done.is_none_or(|d| Some(d.at) == c.pointer));
        (done.map(|d| d.what), goes_on)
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
        assert_eq!(takes(c, act(Action::Select, Phase::Down)), (Some(What::Click { down: true }), false));
        // (the match sees the pointer, and the button goes up elsewhere)
        assert_eq!(takes(c, to(300.0)), (Some(What::Moved), true));
        assert_eq!(takes(c, act(Action::Select, Phase::Up)), (Some(What::Click { down: false }), false));
        // beside it nothing is taken, except what leads back
        assert_eq!(takes(c, to(310.0)), (None, true));
        for a in [Action::Select, Action::Order, Action::ZoomIn, Action::Pause] {
            assert_eq!(takes(c, act(a, Phase::Down)), (None, true));
        }
        assert_eq!(takes(c, act(Action::Select, Phase::Up)), (None, true));
        assert_eq!(takes(c, act(Action::Cancel, Phase::Down)), (Some(What::Back), false));
        assert_eq!(takes(c, act(Action::Cancel, Phase::Up)), (None, false));
        // on it: the wheel turns its page, no order is given, keys go on
        takes(c, to(120.0));
        assert_eq!(takes(c, act(Action::ZoomOut, Phase::Step)), (Some(What::Wheel(-1.0)), false));
        assert_eq!(takes(c, act(Action::Order, Phase::Down)), (None, false));
        assert_eq!(takes(c, act(Action::Order, Phase::Up)), (None, false));
        assert_eq!(takes(c, act(Action::Pause, Phase::Down)), (None, true));
        // whoever writes keeps the key that leads back
        let text = Out::Act(Act { context: Context::Text, action: Action::Cancel, phase: Phase::Down, amount: 1.0 });
        assert_eq!(takes(c, text), (None, true));
        // what was held when it closed is not for the match
        takes(c, act(Action::Select, Phase::Down));
        c.lay(None);
        assert_eq!(takes(c, act(Action::Select, Phase::Up)), (Some(What::Click { down: false }), false));
        assert_eq!(takes(c, act(Action::Select, Phase::Down)), (None, true));
    }
}
