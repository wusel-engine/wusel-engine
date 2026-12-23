// SPDX-License-Identifier: GPL-3.0-or-later

//! Pieces of music of all kinds, lists of them, and the jukebox that plays a list, changes
//! softly to another one and remembers where each one was.

use crate::decode::{self, Resampler};
use crate::desk::Desk;
use crate::midi::{Player, Song, Synth};
use crate::timbre::Library;
use crate::{Error, Game, Result, Rng, cd, fm, own, read_file};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::Receiver;
use wusel_formats_s2 as f2;
use wusel_formats_s3 as f3;

pub use wusel_formats_s3::contents::People;

/// Something to play.
#[derive(Debug, Clone, PartialEq)]
pub enum Piece {
    /// MP3 or Ogg Vorbis.
    File(PathBuf),
    /// A track of the game's CD.
    Cd(cd::Track),
    Midi {
        /// MIDI, XMIDI or an archive with one of them as first entry.
        path: PathBuf,
        /// With the sound of an old card, else with our own synthesizer.
        library: Option<Arc<Library>>,
        /// Repeat the marked part for ever.
        endless: bool,
    },
}

/// Reads a piece in one of the MIDI formats.
pub fn song(path: &Path) -> Result<Song> {
    use f2::sound::Sound;
    let archive;
    let file;
    let sound = if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("lst")) {
        archive = f2::archive::Archive::open(path)?;
        archive.sound(0)
    } else {
        file = Sound::parse(&read_file(path)?)?;
        Some(&file)
    };
    match sound {
        Some(Sound::Midi(m)) => Song::new(m),
        Some(Sound::XMidi(x)) => Song::new(&x.to_midi(0)?),
        _ => Err(Error::Invalid(format!("no music in {}", path.display()))),
    }
}

impl Piece {
    pub fn path(&self) -> &Path {
        match self {
            Self::File(path) | Self::Midi { path, .. } => path,
            Self::Cd(track) => &track.image,
        }
    }

    /// The synthesizers leave more room for loud moments than CDs do; this makes up for it.
    pub fn gain(&self) -> f32 {
        if matches!(self, Self::Midi { .. }) { 1.7 } else { 1.0 }
    }

    /// For people.
    pub fn name(&self) -> String {
        let file = self.path().file_name().unwrap_or_default().to_string_lossy();
        match self {
            Self::Cd(t) => format!("{file}, track {}", t.number),
            _ => file.into_owned(),
        }
    }

    /// From `start` seconds on, stereo frames at `rate`, until `sink` returns false.
    pub fn decode(
        &self,
        start: f64,
        rate: u32,
        sink: &mut dyn FnMut(&[f32]) -> bool,
    ) -> Result<()> {
        match self {
            Self::File(path) => decode::file(path, start, rate, sink).map(drop),
            Self::Cd(track) => track.decode(start, rate, sink),
            Self::Midi { path, library, endless } => {
                let song = song(path)?;
                let (synth, own_rate) = match library {
                    Some(l) => (Synth::Fm(Box::new(fm::Synth::new((**l).clone()))), fm::RATE),
                    None => (Synth::Own(Box::new(own::Synth::new(rate))), rate),
                };
                let mut player = Player::new(song, synth, own_rate, start, *endless);
                let mut resampler = Resampler::new(own_rate, rate);
                let (mut block, mut out) = (vec![0.0; 2 * 1024], Vec::new());
                let mut more = true;
                while more && player.render(&mut block) {
                    more = if own_rate == rate {
                        sink(&block)
                    } else {
                        out.clear();
                        resampler.process(&block, &mut out);
                        sink(&out)
                    };
                }
                Ok(())
            }
        }
    }

    /// The same on a thread, for [`Desk::stream`].
    pub fn stream(&self, start: f64, rate: u32) -> Receiver<Vec<f32>> {
        let piece = self.clone();
        decode::stream(self.name(), move |sink| piece.decode(start, rate, sink))
    }
}

/// Where the music of Settlers II comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Source {
    /// The CD if it is there, else MIDI.
    #[default]
    Auto,
    Cd,
    Midi,
}

/// How MIDI sounds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Instruments {
    /// Like an old sound card if the game has the settings for it, else our own.
    #[default]
    Auto,
    Card,
    Own,
}

/// All pieces of Settlers II in a folder, in the order in which they are played.
pub fn s2(folder: &Path, source: Source, instruments: Instruments) -> Vec<Piece> {
    if source != Source::Midi {
        let tracks = cd::tracks(folder);
        if !tracks.is_empty() {
            return tracks.into_iter().map(Piece::Cd).collect();
        }
    }
    let library = (instruments != Instruments::Own).then(|| card(folder)).flatten();
    let numbered = |name: fn(u32) -> String| {
        let paths = (1..=14).map(move |n| f2::resolve(folder, &name(n)));
        paths.filter(|p| p.is_file()).collect::<Vec<_>>()
    };
    let mut paths = numbered(|n| format!("DATA/music/{n:02}.mid"));
    if paths.is_empty() {
        paths = numbered(|n| format!("DATA/SOUNDDAT/SNG/SNG_{n:04}.DAT"));
    }
    if paths.is_empty() {
        // copies without the music still have one piece among the sounds
        let archive = f2::resolve(folder, f2::content::SOUND_ARCHIVE);
        paths.extend(Some(archive).filter(|p| p.is_file()));
    }
    let piece = |path| Piece::Midi { path, library: library.clone(), endless: false };
    paths.into_iter().map(piece).collect()
}

/// The settings for the sound card in a folder of Settlers II.
pub fn card(folder: &Path) -> Option<Arc<Library>> {
    let files = ["DRIVERS/SETT_SND.OPL", "DRIVERS/SETT_SND.AD"];
    let mut paths = files.iter().map(|f| f2::resolve(folder, f)).filter(|p| p.is_file());
    match Library::open(&paths.next()?) {
        Ok(l) => Some(Arc::new(l)),
        Err(e) => {
            log::warn!("{e}");
            None
        }
    }
}

/// The music of a people in Settlers III; of the menu for `None`. JSettlers has no music
/// for the menu; there we play the two tracks that belong to no people.
pub fn s3(folder: &Path, people: Option<People>) -> Vec<Piece> {
    let tracks = match people {
        Some(p) => f3::contents::sounds::music(p).to_vec(),
        None => vec![11, 12],
    };
    let paths = tracks.iter().map(|n| f2::resolve(folder, &format!("Theme/Track{n:02}.mp3")));
    paths.filter(|p| p.is_file()).map(Piece::File).collect()
}

/// The piece Settlers I plays all the time.
pub fn s1(folder: &Path) -> Vec<Piece> {
    let path = f2::resolve(folder, wusel_formats_s1::sound::Music::Game.file());
    let piece = path.is_file().then_some(Piece::Midi { path, library: None, endless: true });
    piece.into_iter().collect()
}

/// The music of a game: in a match (of this people, Settlers III) or in the menu.
pub fn pieces(
    game: Game,
    folder: &Path,
    people: Option<People>,
    source: Source,
    instruments: Instruments,
) -> Vec<Piece> {
    match game {
        Game::S1 => s1(folder),
        Game::S2 => s2(folder, source, instruments),
        Game::S3 => s3(folder, people),
        Game::S4 => Vec::new(),
    }
}

/// What comes after a title.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Order {
    #[default]
    Next,
    /// Any other one (Settlers IV).
    Random,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Title {
    pub piece: Piece,
    /// How long the change to it takes when it is not simply the next one.
    pub fade_ms: u32,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Playlist {
    pub titles: Vec<Title>,
    pub order: Order,
    pub current: usize,
    /// Position (s) when this list was last left.
    pub saved: f64,
}

impl Playlist {
    pub fn new(pieces: Vec<Piece>, fade_ms: u32) -> Self {
        let titles = pieces.into_iter().map(|piece| Title { piece, fade_ms }).collect();
        Self { titles, ..Self::default() }
    }

    /// In another order each time.
    pub fn shuffled(mut self, rng: &mut Rng) -> Self {
        for i in (1..self.titles.len()).rev() {
            self.titles.swap(i, rng.below(i as u32 + 1) as usize);
        }
        self
    }
}

struct Playing {
    stream: u64,
    list: usize,
    started: f64,
    offset: f64,
}

/// Plays one of several lists.
#[derive(Default)]
pub struct Jukebox {
    lists: Vec<Playlist>,
    current: Option<Playing>,
    gain: f32,
    /// Titles in a row that ended at once: damaged or missing files.
    failed: usize,
}

/// A title that ends sooner than this was none.
const SHORTEST: f64 = 0.5;

impl Jukebox {
    pub fn new(gain: f32) -> Self {
        Self { gain, ..Self::default() }
    }

    pub fn lists(&self) -> &[Playlist] {
        &self.lists
    }

    /// The list and the title that are playing.
    pub fn playing(&self) -> Option<(usize, &Title)> {
        let list = self.current.as_ref()?.list;
        Some((list, self.lists[list].titles.get(self.lists[list].current)?))
    }

    /// Stops and takes other lists.
    pub fn set_lists(&mut self, desk: &mut Desk, lists: Vec<Playlist>) {
        self.stop(desk, 0);
        self.lists = lists;
    }

    /// Plays a list from its first title on.
    pub fn start(&mut self, desk: &mut Desk, list: usize) {
        self.stop(desk, 0);
        self.failed = 0;
        if let Some(l) = self.lists.get_mut(list) {
            (l.current, l.saved) = (0, 0.0);
            self.title(desk, list, 0.0, true);
        }
    }

    /// Fades over to another list: the title with the same place in the list, from where
    /// that list was last left.
    pub fn change(&mut self, desk: &mut Desk, list: usize) {
        if self.current.as_ref().is_some_and(|p| p.list == list) {
            return;
        }
        let index = self.current.as_ref().map_or(0, |p| self.lists[p.list].current);
        let Some(l) = self.lists.get_mut(list).filter(|l| !l.titles.is_empty()) else {
            return self.stop(desk, 2500);
        };
        l.current = if index < l.titles.len() { index } else { 0 };
        let (fade, at) = (l.titles[l.current].fade_ms, l.saved);
        self.stop(desk, fade);
        self.failed = 0;
        if let Some(stream) = self.title(desk, list, at, false) {
            desk.stream_gain(stream, self.level(), fade);
        }
    }

    /// Fades over to other lists and plays the first one from its beginning.
    pub fn switch(&mut self, desk: &mut Desk, lists: Vec<Playlist>, ms: u32) {
        let silent = self.current.is_none();
        self.stop(desk, ms);
        self.lists = lists;
        self.failed = 0;
        if self.lists.is_empty() {
            return;
        }
        if let Some(stream) = self.title(desk, 0, 0.0, silent).filter(|_| !silent) {
            desk.stream_gain(stream, self.level(), ms);
        }
    }

    /// Fades over to another title of the first list.
    pub fn jump(&mut self, desk: &mut Desk, title: usize, ms: u32) {
        let silent = self.current.is_none();
        if self.lists.first().is_none_or(|l| title >= l.titles.len()) {
            return;
        }
        self.stop(desk, ms);
        self.failed = 0;
        self.lists[0].current = title;
        if let Some(stream) = self.title(desk, 0, 0.0, silent).filter(|_| !silent) {
            desk.stream_gain(stream, self.level(), ms);
        }
    }

    /// Fades out and remembers the position.
    pub fn stop(&mut self, desk: &mut Desk, ms: u32) {
        if let Some(p) = self.current.take() {
            self.lists[p.list].saved = p.offset + desk.now() - p.started;
            desk.stop_stream(p.stream, ms);
        }
    }

    pub fn set_gain(&mut self, desk: &mut Desk, gain: f32) {
        self.gain = gain;
        if let Some(p) = &self.current {
            desk.stream_gain(p.stream, self.level(), 0);
        }
    }

    /// Loudness of the current title.
    fn level(&self) -> f32 {
        self.gain * self.playing().map_or(1.0, |(_, t)| t.piece.gain())
    }

    /// Starts the current title of a list, `loud` or silent for a fade.
    fn title(&mut self, desk: &mut Desk, list: usize, at: f64, loud: bool) -> Option<u64> {
        let l = &self.lists[list];
        let piece = &l.titles.get(l.current)?.piece;
        let gain = if loud { self.gain * piece.gain() } else { 0.0 };
        let stream = desk.stream(piece.stream(at, desk.rate()), gain);
        self.current = Some(Playing { stream, list, started: desk.now(), offset: at });
        Some(stream)
    }

    /// Hand on every [`Event::StreamEnded`](crate::mixer::Event): the next title starts.
    /// False if the stream was not the jukebox's.
    pub fn ended(&mut self, desk: &mut Desk, stream: u64, rng: &mut Rng) -> bool {
        let Some(p) = self.current.take_if(|p| p.stream == stream) else {
            return false;
        };
        let l = &mut self.lists[p.list];
        let n = l.titles.len();
        self.failed = if desk.now() - p.started < SHORTEST { self.failed + 1 } else { 0 };
        if self.failed >= n {
            log::warn!("no title of the list can be played");
            return true;
        }
        l.current = match l.order {
            Order::Random if n > 1 => (l.current + 1 + rng.below(n as u32 - 1) as usize) % n,
            _ => (l.current + 1) % n,
        };
        l.saved = 0.0;
        self.title(desk, p.list, 0.0, true);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mixer::Event;

    fn nothing(name: &str) -> Piece {
        Piece::File(PathBuf::from(name))
    }

    fn run(desk: &mut Desk, box_: &mut Jukebox, rng: &mut Rng, seconds: f32) {
        for _ in 0..(seconds * 100.0) as u32 {
            std::thread::sleep(std::time::Duration::from_micros(200));
            desk.render(desk.rate() as usize / 100);
            for e in desk.events() {
                if let Event::StreamEnded(id) = e {
                    box_.ended(desk, id, rng);
                }
            }
        }
    }

    #[test]
    fn gives_up_when_nothing_can_be_played() {
        let mut desk = Desk::without_device(8000);
        let mut jukebox = Jukebox::new(1.0);
        let list = Playlist::new(vec![nothing("a.mp3"), nothing("b.mp3")], 0);
        jukebox.set_lists(&mut desk, vec![list]);
        jukebox.start(&mut desk, 0);
        assert!(jukebox.playing().is_some());
        run(&mut desk, &mut jukebox, &mut Rng::new(3), 1.0);
        assert!(jukebox.playing().is_none());
        jukebox.start(&mut desk, 5);
        jukebox.change(&mut desk, 7);
        assert!(jukebox.playing().is_none());
    }

    #[test]
    fn lists_follow_one_another() {
        // a MIDI file with a note of a second
        let folder = std::env::temp_dir().join(format!("wusel-sound-music-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let midi = f2::midi::Midi {
            ticks_per_quarter: 100,
            tracks: vec![vec![0, 0x90, 60, 100, 0x81, 0x48, 0x80, 60, 0, 0, 0xFF, 0x2F, 0]],
        };
        let paths = ["1.mid", "2.mid", "3.mid"].map(|n| folder.join(n));
        paths.iter().for_each(|p| std::fs::write(p, midi.to_bytes()).unwrap());
        let pieces = |of: &[PathBuf]| {
            let midi = |p: &PathBuf| Piece::Midi { path: p.clone(), library: None, endless: false };
            of.iter().map(midi).collect::<Vec<_>>()
        };
        let mut desk = Desk::without_device(8000);
        let mut rng = Rng::new(5);
        let mut jukebox = Jukebox::new(0.8);
        let lists =
            vec![Playlist::new(pieces(&paths[..2]), 500), Playlist::new(pieces(&paths[2..]), 500)];
        jukebox.set_lists(&mut desk, lists);
        jukebox.start(&mut desk, 0);
        let name = |j: &Jukebox| j.playing().unwrap().1.piece.name();
        assert_eq!(name(&jukebox), "1.mid");
        let mut seconds = 0;
        while name(&jukebox) == "1.mid" {
            run(&mut desk, &mut jukebox, &mut rng, 1.0);
            seconds += 1;
            assert!(seconds < 100);
        }
        assert_eq!(name(&jukebox), "2.mid");
        assert!(seconds > 1);
        run(&mut desk, &mut jukebox, &mut rng, 0.3);
        jukebox.change(&mut desk, 1);
        assert_eq!(name(&jukebox), "3.mid");
        assert!(jukebox.lists()[0].saved > 0.1);
        jukebox.stop(&mut desk, 0);
        let mut seen = Playlist::new(pieces(&paths), 0).shuffled(&mut rng).titles;
        seen.sort_by_key(|t| t.piece.name());
        assert_eq!(seen, Playlist::new(pieces(&paths), 0).titles);
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
