// SPDX-License-Identifier: GPL-3.0-or-later

//! Other graphics come softly (the key that switches them): the last picture with the old ones is kept and lies over
//! the first ones with the new ones, less and less of it.

use crate::upscale::Upscale;
use crate::pictures::Look;
use crate::{Running, eyes, pictures};

/// How long it takes, in seconds.
const TIME: f32 = 0.5;
/// No picture takes more of it than this, however long it was: the new graphics are read then.
const MOST: f32 = 0.04;
/// So long everybody waits for the HD graphics; the others come with the picture before.
const WAIT: f32 = 0.4;

/// Whose graphics somebody wants to switch.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Who {
    /// The match of another game.
    Table,
    /// The part of another game in a match of Settlers IV.
    Beside,
    Scene,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Asked {
    pub who: Who,
    /// The graphics they want.
    pub look: Look,
}

#[derive(Default)]
pub(crate) struct Fade {
    step: Step,
    /// The last picture.
    old: Option<Upscale>,
    /// How often the match had changed its graphics before.
    seen: u32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Step {
    #[default]
    Nothing,
    /// The next picture is the last one before the switch.
    Asked(Asked),
    /// That is kept: now they are switched.
    Kept(Asked),
    /// The match shows the old graphics until it has read the new ones.
    Changing(Asked),
    /// So many seconds are left, and the time that may be waited for more.
    Over { left: f32, wait: f32 },
}

impl Step {
    /// What follows when a picture was drawn: how much of the old one lies over it, whether it is kept, and what is next.
    /// `changing`: the old graphics are still shown.
    fn after(self, seconds: f32, changing: bool) -> (Option<f32>, bool, Step) {
        match self {
            Step::Asked(who) => (None, true, Step::Kept(who)),
            Step::Changing(_) if changing => (None, true, self),
            Step::Nothing | Step::Kept(_) => (None, false, self),
            Step::Changing(who) => (Some(1.0), false, Step::Over { left: TIME, wait: if who.who == Who::Scene { WAIT } else { 0.0 } }),
            Step::Over { left, wait } if changing && wait > 0.0 => (Some(share(left)), false, Step::Over { left, wait: wait - seconds }),
            Step::Over { left, .. } => {
                let left = left - seconds.min(MOST);
                let next = if left > 0.0 { Step::Over { left, wait: 0.0 } } else { Step::Nothing };
                (Some(share(left)).filter(|_| left > 0.0), false, next)
            }
        }
    }
}

/// How much of the old picture is seen: it goes slowly at first and at the end.
fn share(left: f32) -> f32 {
    let t = (left / TIME).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

impl Fade {
    pub fn ask(&mut self, asked: Asked) {
        self.step = Step::Asked(asked);
    }

    /// The picture has to be one that can be kept.
    pub fn keeps(&self) -> bool {
        matches!(self.step, Step::Asked(_) | Step::Changing(_))
    }
}

/// How often the match has changed its graphics, and whether it is about to.
fn looks(r: &Running, who: Who) -> (u32, bool) {
    match who {
        Who::Table => r.table.as_ref().map(|t| t.looks()),
        Who::Beside => r.beside.as_ref().map(|b| b.play.looks()),
        Who::Scene => None,
    }
    .unwrap_or_default()
}

/// The match shows other graphics than it should, because the new ones are still being read.
fn is_changing(r: &Running) -> bool {
    match r.fade.step {
        // (whoever is quick has asked for the next ones when those before come)
        Step::Changing(asked) => looks(r, asked.who) == (r.fade.seen, true),
        Step::Over { .. } => r.scene.as_ref().is_some_and(|s| s.loading()),
        _ => false,
    }
}

/// Everything of the match is drawn, only the pointer is not.
pub(crate) fn over(r: &mut Running, frame: &eyes::Frame) {
    if r.fade.step == Step::Nothing {
        return;
    }
    // (asked for while this picture was drawn: the next one is kept)
    let asked = matches!(r.fade.step, Step::Asked(_));
    let picture = frame.picture(&r.filter);
    if asked && picture.is_none() {
        return;
    }
    let (share, keeps, next) = r.fade.step.after(r.shown.elapsed().as_secs_f32(), is_changing(r));
    if let (Some(share), Some(old)) = (share, &r.fade.old) {
        old.present_over(&r.gpu, &frame.view, share);
    }
    if let (true, Some(picture)) = (keeps, picture) {
        r.fade.old.get_or_insert_with(|| Upscale::over(&r.gpu, r.format)).keep(&r.gpu, picture);
    }
    r.fade.step = next;
    if next == Step::Nothing {
        r.fade.old = None;
    }
}

/// The picture is at the screen: now is the time to switch.
pub(crate) fn switch(r: &mut Running) {
    let Step::Kept(asked @ Asked { who, look }) = r.fade.step else { return };
    r.fade.seen = looks(r, who).0;
    r.fade.step = Step::Nothing;
    let Some(all) = pictures::of(r, who) else { return };
    if all.all.get(all.now).is_some_and(|l| l.0 == look) {
        return;
    }
    pictures::show(&all, look);
    r.fade.step = Step::Changing(asked);
    // (the choice says itself what is taken)
    if !r.choice.is_open() {
        say(r, who, &tr!("look-now-other", game = &all.name(look)));
    }
}

/// A line for the people there.
pub(crate) fn say(r: &mut Running, who: Who, text: &str) {
    match who {
        Who::Table => r.table.iter_mut().for_each(|t| t.message(text)),
        Who::Beside => r.beside.iter_mut().for_each(|b| b.play.message(text)),
        Who::Scene => r.scene.iter_mut().for_each(|s| s.ui.push_state(text.into())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_old_picture_goes_away() {
        let frame = 1.0 / 60.0;
        let mut step = Step::Asked(Asked { who: Who::Table, look: Look::Solid });
        let mut next = |changing| {
            let (share, keeps, then) = step.after(frame, changing);
            step = if let Step::Kept(who) = then { Step::Changing(who) } else { then };
            (share, keeps)
        };
        assert_eq!(next(false), (None, true));
        // the new graphics are being read
        assert_eq!((next(true), next(true)), ((None, true), (None, true)));
        // the first picture with them is hidden, and then seen more and more
        assert_eq!(next(false), (Some(1.0), false));
        let shares: Vec<f32> = std::iter::from_fn(|| next(false).0).collect();
        assert!((28..=30).contains(&shares.len()), "{}", shares.len());
        assert!(shares.windows(2).all(|s| s[0] > s[1]), "{shares:?}");
        assert_eq!(step, Step::Nothing);
    }

    #[test]
    fn a_long_picture_does_not_end_it() {
        let step = Step::Over { left: TIME, wait: 0.0 };
        let (share, _, next) = step.after(3.0, false);
        assert!(share.unwrap() > 0.9);
        assert_eq!(next, Step::Over { left: TIME - MOST, wait: 0.0 });
        // HD graphics may take a moment longer, but not for ever
        let mut step = Step::Over { left: TIME, wait: WAIT };
        let all = std::iter::from_fn(|| {
            let (share, _, next) = step.after(0.02, true);
            step = next;
            share
        });
        assert!((40..50).contains(&all.count()));
    }
}
