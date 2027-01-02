// SPDX-License-Identifier: GPL-3.0-or-later

//! What the menu sounds like: the music and the clicks of the game whose menu it is, those of
//! Settlers IV in our own looks.

use super::look::Which;
use crate::{audio, options, records, settings};
use std::path::{Path, PathBuf};
use wusel_match::{GameId, files};
use wusel_sound::{
    Game, Notice, decode,
    mixer::Event,
    speaker::{Settings as Levels, Speaker},
    wl,
};

pub(super) struct Noise {
    game: GameId,
    folder: PathBuf,
    /// Where the music is.
    music: Option<PathBuf>,
    /// Of the options that say which music it is.
    options: u32,
    from: Source,
    /// Somebody who reads aloud, where that is not Settlers IV's.
    reader: Option<u64>,
    /// No music yet: somebody is still asked how loud it shall be.
    quiet: bool,
}

enum Source {
    Four(Box<audio::Audio>),
    Other(Box<Speaker>, Game),
    Widelands(Box<wl::Speaker>),
}

/// Whether this look is one in which somebody can read aloud.
pub(super) fn speaks(which: Which) -> bool {
    heard(which) != GameId::Wl
}

/// Whose sounds the pages have.
fn heard(which: Which) -> GameId {
    match which {
        Which::Original(g, ..) | Which::Drawn(g, ..) => g,
        Which::Ours(_) | Which::Stone(_) => GameId::S4,
    }
}

impl Noise {
    /// `None`: the game is not here. `quiet`: without music until [`Noise::begin_music`].
    pub fn of(which: Which, quiet: bool) -> Option<Noise> {
        let game = heard(which);
        let folder = files::folder(game)?;
        let from = match game {
            GameId::S4 => Source::Four(Box::new(four(&folder))),
            GameId::S3 => other(game, Game::S3, &folder),
            GameId::S2 => other(game, Game::S2, &folder),
            GameId::S1 => other(game, Game::S1, &folder),
            GameId::Wl => widelands(&folder),
        };
        let mut noise = Noise { game, folder, music: records::place(game), options: options::version(), from, reader: None, quiet: true };
        if !quiet {
            noise.begin_music();
        }
        Some(noise)
    }

    /// The music of its menu, if it does not play already.
    pub fn begin_music(&mut self) {
        // (after somebody who reads it comes by itself)
        if !std::mem::replace(&mut self.quiet, false) || self.is_speaking() {
            return;
        }
        match &mut self.from {
            Source::Four(a) => a.menu_music(),
            Source::Other(s, game) => s.music(*game, None),
            Source::Widelands(s) => s.music(wl::menu_pieces(&self.folder)),
        }
    }

    /// It is what this look sounds like.
    pub fn fits(&self, which: Which) -> bool {
        self.game == heard(which) && files::folder(self.game).as_ref() == Some(&self.folder) && records::place(self.game) == self.music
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
        let now = options::version();
        if std::mem::replace(&mut self.options, now) != now {
            self.set_levels();
        }
        match &mut self.from {
            Source::Four(a) => {
                let read = a.is_speaking();
                a.keep_up();
                // (after somebody who reads the music comes)
                if self.quiet && read && !a.is_speaking() {
                    a.stop_music();
                }
            }
            Source::Other(s, game) => {
                s.update(&[], &[]);
                let over = s.others().iter().any(|e| matches!(e, Event::StreamEnded(id) if self.reader == Some(*id)));
                if over {
                    self.reader = None;
                    if !self.quiet {
                        s.music(*game, None);
                    }
                }
            }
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
            Source::Other(s, game) => _ = records::adjust(s, self.game, *game, levels()),
            Source::Widelands(s) => s.set_settings(levels()),
        }
    }

    /// Read this aloud, or be silent. (Widelands has nobody who does.)
    pub fn speak(&mut self, file: Option<&Path>) {
        match (&mut self.from, file) {
            (Source::Four(a), Some(f)) => a.speak(f),
            (Source::Four(a), None) => {
                a.hush();
                if self.quiet {
                    a.stop_music();
                }
            }
            (Source::Other(s, game), file) => {
                let was = self.reader.take();
                was.iter().for_each(|id| s.desk().stop_stream(*id, 100));
                let gain = f32::from(levels().effects.min(100)) / 100.0;
                match file.filter(|_| gain > 0.0).map(Path::to_path_buf) {
                    Some(f) => {
                        s.stop_music(300);
                        let rate = s.desk().rate();
                        let sound = decode::stream(f.display().to_string(), move |sink| decode::file(&f, 0.0, rate, sink).map(|_| ()));
                        self.reader = Some(s.desk().stream(sound, gain));
                    }
                    None if was.is_some() && !self.quiet => s.music(*game, None),
                    None => {}
                }
            }
            (Source::Widelands(_), _) => {}
        }
    }

    pub fn is_speaking(&self) -> bool {
        match &self.from {
            Source::Four(a) => a.is_speaking(),
            Source::Other(..) => self.reader.is_some(),
            Source::Widelands(_) => false,
        }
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
    a
}

fn other(id: GameId, game: Game, folder: &Path) -> Source {
    let mut s = Speaker::new(levels());
    s.open(game, folder);
    s.load(game);
    // (another copy may have the CD)
    records::give(&mut s, id, game, folder);
    Source::Other(Box::new(s), game)
}

/// The only sound its pages have.
const CLICK: &str = "sound/click";

fn widelands(folder: &Path) -> Source {
    let from = folder.to_path_buf();
    let read = move |name: &str| std::fs::read(from.join(format!("{name}.ogg"))).into_iter().collect();
    let mut s = wl::Speaker::new(levels(), Box::new(read));
    s.load(CLICK);
    Source::Widelands(Box::new(s))
}

fn levels() -> Levels {
    let now = settings::get().audio(Default::default());
    records::levels(Levels { master: now.master, effects: now.fx, music: now.music, work: now.work, stereo: options::on("stereo_effects"), ..Default::default() })
}
