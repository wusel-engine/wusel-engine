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
};

pub(super) struct Noise {
    game: GameId,
    folder: PathBuf,
    from: Source,
}

enum Source {
    Four(Box<audio::Audio>),
    Other(Box<Speaker>, Game),
}

/// Whose sounds the pages have.
fn heard(which: Which) -> GameId {
    match which {
        Which::Original(g, _) => g,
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
            _ => return None,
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
        }
    }

    /// Once per frame.
    pub fn keep_up(&mut self) {
        match &mut self.from {
            Source::Four(a) => a.keep_up(),
            Source::Other(s, _) => s.update(&[], &[]),
        }
    }

    pub fn mute(&mut self, on: bool) {
        match &mut self.from {
            Source::Four(a) => a.mute(on),
            Source::Other(s, _) => s.mute(on),
        }
    }

    /// As loud as the settings say now.
    pub fn set_levels(&mut self) {
        match &mut self.from {
            Source::Four(a) => a.set_settings(settings::get().audio(a.settings)),
            Source::Other(s, _) => s.set_settings(levels()),
        }
    }

    /// For the videos of Settlers IV, which play through it.
    pub fn four(&mut self) -> Option<&mut audio::Audio> {
        match &mut self.from {
            Source::Four(a) => Some(a),
            Source::Other(..) => None,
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

fn levels() -> Levels {
    let now = settings::get().audio(Default::default());
    Levels { master: now.master, effects: now.fx, music: now.music, stereo: options::on("stereo_effects"), ..Default::default() }
}
