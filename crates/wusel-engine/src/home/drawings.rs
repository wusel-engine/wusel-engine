// SPDX-License-Identifier: GPL-3.0-or-later

//! Our own pictures that are only seen when games are mixed ([`wusel_drawings::pack`]). A program that has them
//! not inside loads them once, as soon as a match would show one of them. The match goes on meanwhile with other
//! pictures, and everybody can play in it without them.

use super::into_3d::{Fetch, Step, tell};
use super::sources;
use crate::Running;
use wusel_drawings::pack;
use wusel_library::recognise::Graphics;
use wusel_library::{Library, Versions};

/// Whose they are among the sources.
const SOURCE: &str = "mixed-drawings";

/// The entry with the pictures of this program. (An older program finds its own in the same list.)
fn entry() -> String {
    format!("s3/{SOURCE}/pictures-{}", pack::NUMBER)
}

#[derive(Default)]
pub(crate) struct Drawings {
    fetch: Option<Fetch>,
    /// It is loaded at most once in a match: without a connection one message is enough.
    tried: bool,
    /// The messages of the match say that it is being loaded.
    said: bool,
}

/// The library knows where they are.
pub(super) fn know(library: &Library) {
    pack::use_folders(&library.graphics(Graphics::Drawings));
}

/// Those of older programs, once ours are here.
pub(super) fn tidy(library: &Library) {
    let (ours, installed) = (entry(), library.installed());
    if installed.iter().any(|i| i.entry.id == ours) {
        for old in installed.iter().filter(|i| i.entry.source == SOURCE && i.entry.id != ours) {
            library.remove(&old.entry.id, Versions::All);
        }
    }
}

/// Before each frame.
pub(super) fn look(r: &mut Running) {
    let wanted = pack::wanted();
    if r.table.is_none() && r.scene.is_none() {
        r.drawings = Drawings::default(); // (what has arrived stays, and the next match goes on with it)
        return;
    }
    // (one after the other: both say how far they are in the same place)
    if wanted && !r.drawings.tried && r.fetch.is_none() {
        log::info!("the match shows drawings that are not here yet");
        r.drawings = Drawings { fetch: Some(Fetch::new(entry(), None)), tried: true, said: false };
    }
    let Some(fetch) = &mut r.drawings.fetch else { return };
    match fetch.step() {
        None => return,
        Some(Step::Loads(percent)) => {
            let text = tr!("look-drawings-loads");
            if r.table.is_some() {
                tell(r, Some(format!("{text} {percent} %")), None);
            } else if !std::mem::replace(&mut r.drawings.said, true) {
                tell(r, Some(text), None); // (every message rings there: once is enough)
            }
            return;
        }
        Some(Step::Done) => {
            sources::know_packs(&fetch.library);
            tidy(&fetch.library);
            tell(r, None, None);
            if let Some(s) = &mut r.scene {
                s.ui.take_state(&tr!("look-drawings-loads"));
            }
        }
        Some(Step::Failed(why)) => tell(r, None, Some(&tr!("look-drawings-not-loaded", why = why.as_str()))),
    }
    r.drawings.fetch = None;
}
