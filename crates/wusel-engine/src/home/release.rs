// SPDX-License-Identifier: GPL-3.0-or-later

//! The way to a match or a replay of another release: it is fetched while the page says how far it
//! is, then this window closes and the other release starts (`crate::releases`).

use super::{Act, Home};
use crate::online::Target;
use crate::releases::{self, Errand, Fetching};
use crate::{outside, platform};
use wusel_menu::{Question, world::Way};
use wusel_net::release::Other;

/// The question that says what to do in a release which cannot be invited.
pub const BY_HAND: &str = "release-by-hand";

#[derive(Default)]
pub struct Coming {
    /// Where somebody wanted to go last: a code, an address, a room.
    to: Option<String>,
    /// The protocol of a release that has refused us.
    protocol: Option<(String, u32)>,
    fetching: Option<Fetching>,
    /// What comes after it, with the version.
    next: Option<(String, Errand)>,
}

impl Coming {
    pub fn going(&mut self, target: &Target) {
        self.to = Some(target.to_string());
    }
}

impl Home {
    /// The host's release does not play with ours: say so, and offer the way.
    pub(super) fn other_release(&mut self, other: &Other) {
        let version = &other.release.version;
        self.release.protocol = Some((version.clone(), other.release.protocol));
        let to = self.release.to.clone().unwrap_or_default();
        self.menu.other_release(&mut self.ui, &releases::needs(version, false), wusel_menu::Errand::Code(to));
    }

    pub(super) fn to_release(&mut self, version: String, errand: wusel_menu::Errand) {
        use wusel_menu::Errand as E;
        let errand = match errand {
            E::Replay(file) => Errand::Replay(std::path::absolute(&file).unwrap_or(file.into())),
            E::Room(at) | E::Code(at) => self.invitation(&version, at),
            E::Lobby => {
                let at = self.release.to.clone().unwrap_or_default();
                self.invitation(&version, at)
            }
        };
        self.close_room();
        match platform::get().start_release(&version, &errand) {
            Ok(true) => return self.acts.push(Act::Quit),
            Ok(false) => {}
            Err(e) => return self.release_failed(&version, &e),
        }
        match releases::way(&version, false) {
            Way::Update => return self.update_for(&errand),
            Way::Here => {
                self.release.next = Some((version, errand));
                return self.release_here();
            }
            _ => self.release.next = Some((version.clone(), errand)),
        }
        match Fetching::start(&version) {
            Ok(f) => {
                self.release.fetching = Some(f);
                self.loading(tr!("release-fetching", version = version.as_str()), None, true);
            }
            Err(e) => self.release_failed(&version, &e),
        }
    }

    /// Releases before protocol 19 cannot be invited into a room.
    fn invitation(&self, version: &str, at: String) -> Errand {
        let told = self.release.protocol.as_ref().filter(|p| p.0 == version).map(|p| p.1);
        let listed = || {
            let rooms = self.browser.as_ref()?.rooms.iter().find(|r| r.id == at)?;
            Some(rooms.release.as_ref()?.protocol)
        };
        match told.or_else(listed) {
            Some(p) if p < releases::INVITES => Errand::Menu,
            _ => Errand::Join(at),
        }
    }

    /// Every frame: how far it is.
    pub(super) fn look_release(&mut self) {
        let Some(f) = &self.release.fetching else { return };
        if let Some(done) = f.done() {
            let version = f.version.clone();
            self.release.fetching = None;
            return match done {
                Ok(()) => self.release_here(),
                Err(e) => self.release_failed(&version, &e),
            };
        }
        // (whole steps: the page is not drawn anew for less)
        let part = (f.part() * 100.0).floor() / 100.0;
        if self.menu.world.loading.part != Some(part) {
            self.menu.world.loading.part = Some(part);
            self.menu.refresh(&mut self.ui);
        }
    }

    fn release_failed(&mut self, version: &str, e: &anyhow::Error) {
        self.release.next = None;
        self.loaded();
        let why = format!("{e:#}");
        log::warn!("release {version}: {why}");
        self.error(&tr!("release-failed", version = version, error = why.as_str()));
    }

    fn release_here(&mut self) {
        self.loaded();
        let Some((version, errand)) = &self.release.next else { return };
        if *errand == Errand::Menu {
            let to = self.release.to.clone().unwrap_or_default();
            outside::copy(&to);
            let text = tr!("release-by-hand", version = version.as_str(), address = to.as_str());
            let q = Question { id: BY_HAND.into(), title: tr!("release-starting", version = version.as_str()), text, answers: vec![tr!("page-ok")], ..Question::default() };
            return self.menu.ask(&mut self.ui, q);
        }
        self.release_starts();
    }

    pub(super) fn release_starts(&mut self) {
        let Some((version, errand)) = self.release.next.take() else { return };
        match releases::start_next(&version, errand) {
            Ok(()) => {
                self.loading(tr!("release-starting", version = version.as_str()), None, false);
                self.acts.push(Act::Quit);
            }
            Err(e) => self.release_failed(&version, &e),
        }
    }

    /// This release is back because the other one did not work.
    pub(super) fn release_came_back(&mut self) {
        if let Some(version) = releases::failed() {
            self.error(&tr!("release-did-not-start", version = version.as_str()));
        }
    }
}
