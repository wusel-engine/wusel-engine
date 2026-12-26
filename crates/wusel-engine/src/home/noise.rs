// SPDX-License-Identifier: GPL-3.0-or-later

//! What the menu sounds like: the music and the clicks of the game whose menu it is, those of
//! Settlers IV in our own looks.

use super::look::Which;
use crate::{audio, options, settings};
use std::path::{Path, PathBuf};
use wusel_match::{GameId, files};
use wusel_sound::{
    Game, Notice,
    speaker::{Settings as Levels, Speaker},
    wl,
};

pub(super) struct Noise {
    game: GameId,
    folder: PathBuf,
    from: Source,
}

enum Source {
    Four(Box<audio::Audio>),
    Other(Box<Speaker>, Game),
    Widelands(Box<wl::Speaker>),
}

/// Whether this look is one in which somebody can read aloud.
pub(super) fn speaks(which: Which) -> bool {
    heard(which) == GameId::S4
}

/// Whose sounds the pages have.
fn heard(which: Which) -> GameId {
    match which {
        Which::Original(g, ..) | Which::Drawn(g, _) => g,
        Which::Ours(_) | Which::Stone(_) => GameId::S4,
    }
}

impl Noise {
    /// `None`: the game is not here.
    pub fn of(which: Which) -> Option<Noise> {
        let game = heard(which);
        let folder = files::folder(game)?;
        let from = match game {
            GameId::S4 => Source::Four(Box::new(four(&folder))),
            GameId::S3 => other(Game::S3, &folder),
            GameId::S2 => other(Game::S2, &folder),
            GameId::S1 => other(Game::S1, &folder),
            GameId::Wl => widelands(&folder),
        };
        Some(Noise { game, folder, from })
    }

    /// It is what this look sounds like.
    pub fn fits(&self, which: Which) -> bool {
        self.game == heard(which) && files::folder(self.game).as_ref() == Some(&self.folder)
    }

    pub fn click(&mut self) {
        match &mut self.from {
            Source::Four(a) => a.gui_click(),
            Source::Other(s, game) => s.notice(*game, Notice::Click, 0.5),
            Source::Widelands(s) => s.play(wl::Wanted { name: CLICK, priority: wl::FULL, several: true, interface: true, gain: 1.0, pan: 0.5 }),
        }
    }

    /// Once per frame.
    pub fn keep_up(&mut self) {
        match &mut self.from {
            Source::Four(a) => a.keep_up(),
            Source::Other(s, _) => s.update(&[], &[]),
            Source::Widelands(s) => s.update(),
        }
    }

    pub fn mute(&mut self, on: bool) {
        match &mut self.from {
            Source::Four(a) => a.mute(on),
            Source::Other(s, _) => s.mute(on),
            Source::Widelands(s) => s.mute(on),
        }
    }

    /// As loud as the settings say now.
    pub fn set_levels(&mut self) {
        match &mut self.from {
            Source::Four(a) => a.set_settings(settings::get().audio(a.settings)),
            Source::Other(s, _) => s.set_settings(levels()),
            Source::Widelands(s) => s.set_settings(levels()),
        }
    }

    /// Read this aloud, or be silent. (Only Settlers IV has anybody who does.)
    pub fn speak(&mut self, file: Option<&Path>) {
        match (&mut self.from, file) {
            (Source::Four(a), Some(f)) => a.speak(f),
            (Source::Four(a), None) => a.hush(),
            _ => {}
        }
    }

    pub fn is_speaking(&self) -> bool {
        matches!(&self.from, Source::Four(a) if a.is_speaking())
    }

    /// For the videos of Settlers IV, which play through it.
    pub fn four(&mut self) -> Option<&mut audio::Audio> {
        match &mut self.from {
            Source::Four(a) => Some(a),
            Source::Other(..) | Source::Widelands(_) => None,
        }
    }
}

fn four(folder: &Path) -> audio::Audio {
    let mut a = audio::Audio::new(folder, 0);
    a.set_settings(settings::get().audio(a.settings));
    a.start();
    a.menu_music();
    a
}

fn other(game: Game, folder: &Path) -> Source {
    let mut s = Speaker::new(levels());
    s.open(game, folder);
    s.load(game);
    s.music(game, None);
    Source::Other(Box::new(s), game)
}

/// The only sound its pages have.
const CLICK: &str = "sound/click";

fn widelands(folder: &Path) -> Source {
    let from = folder.to_path_buf();
    let read = move |name: &str| std::fs::read(from.join(format!("{name}.ogg"))).into_iter().collect();
    let mut s = wl::Speaker::new(levels(), Box::new(read));
    s.load(CLICK);
    s.music(wl::menu_pieces(folder));
    Source::Widelands(Box::new(s))
}

fn levels() -> Levels {
    let now = settings::get().audio(Default::default());
    Levels { master: now.master, effects: now.fx, music: now.music, work: now.work, stereo: options::on("stereo_effects"), ..Default::default() }
}
