// SPDX-License-Identifier: GPL-3.0-or-later

//! Everything the games can play, from installations named by `WUSEL_DATA_S1`, `_S2`,
//! `_S3` and `WUSEL_DATA` (each may be a list like `PATH`). Without them the tests say so and pass.
//! Of the music a part is played from its beginning to its end, with `WUSEL_DEEP=1` all of it.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use wusel_sound::bank::Bank;
use wusel_sound::ear::{Nature, View};
use wusel_sound::midi::{DRUMS, Event};
use wusel_sound::music::{self, Instruments, People, Piece, Source};
use wusel_sound::speaker::{Heard, Settings, Speaker, What, World};
use wusel_sound::spectrum::{Meter, level_at, rms};
use wusel_sound::{Game, Notice, Rng, Sound, s1, s2, s3};

fn deep() -> bool {
    let deep = std::env::var_os("WUSEL_DEEP").is_some();
    if !deep {
        eprintln!("the rest only with WUSEL_DEEP=1");
    }
    deep
}

fn folders(game: Game) -> Vec<PathBuf> {
    let variable = match game {
        Game::S1 => "WUSEL_DATA_S1",
        Game::S2 => "WUSEL_DATA_S2",
        Game::S3 => "WUSEL_DATA_S3",
        Game::S4 => "WUSEL_DATA",
    };
    let list = std::env::var_os(variable).unwrap_or_default();
    let list: Vec<PathBuf> = std::env::split_paths(&list).filter(|p| p.is_dir()).collect();
    if list.is_empty() {
        eprintln!("{variable} is not set, skipping");
    }
    list
}

/// Everything is decoded; the `used` sounds can be heard and are not only noise at full
/// level. (Settlers III has some empty ones.)
fn check_bank(game: Game, folder: &Path, used: &[u16]) -> BTreeSet<u16> {
    let bank = Bank::open(game, folder).unwrap();
    for (number, variants) in bank.sounds() {
        for s in variants {
            let name = format!("sound {number} in {}", folder.display());
            assert!((3000..=48000).contains(&s.rate), "{name}: {} Hz", s.rate);
            if !used.contains(&number) {
                continue;
            }
            assert!(s.seconds() > 0.02 && s.seconds() < 60.0, "{name}: {} s", s.seconds());
            assert!((0.001..0.7).contains(&rms(&s.data)), "{name}: {}", rms(&s.data));
            let mean = s.data.iter().sum::<f32>() / s.data.len() as f32;
            assert!(mean.abs() < 0.1, "{name}: mean value {mean}");
        }
    }
    bank.sounds().map(|s| s.0).collect()
}

#[test]
fn sounds_of_s1() {
    for folder in folders(Game::S1) {
        let have = check_bank(Game::S1, &folder, &wusel_formats_s1::game::SOUNDS.map(|n| n as u16));
        assert_eq!(have.len(), 39);
        let mut rng = Rng::new(1);
        let used =
            s2::numbers().into_iter().filter_map(|n| s1::translate(Sound::full(n), &mut rng));
        used.for_each(|s| assert!(have.contains(&s.number), "{}", s.number));
    }
}

#[test]
fn sounds_of_s2() {
    for folder in folders(Game::S2) {
        let have = check_bank(Game::S2, &folder, &s2::numbers());
        let mut missing: Vec<u16> =
            s2::numbers().into_iter().filter(|n| !have.contains(n)).collect();
        // nobody dies aloud in the History Edition
        missing.retain(|&n| n != 104 || folder.join("DATA/SOUNDDAT/SOUND.LST").exists());
        assert!(missing.is_empty(), "{}: {missing:?}", folder.display());
        println!("{}: {} sounds", folder.display(), have.len());
    }
}

#[test]
fn sounds_of_s3() {
    for folder in folders(Game::S3) {
        let have = check_bank(Game::S3, &folder, &s3::numbers());
        s3::numbers().iter().for_each(|n| assert!(have.contains(n), "{n}"));
        println!("{}: {} sounds", folder.display(), have.len());
    }
}

/// Those of work, that others borrow: an axe, a saw, a hammer.
#[test]
fn sounds_of_s4() {
    for folder in folders(Game::S4) {
        let have = check_bank(Game::S4, &folder, &[]);
        assert!(have.len() > 100, "{}: {}", folder.display(), have.len());
        println!("{}: {} sounds", folder.display(), have.len());
    }
}

fn measure(piece: &Piece, rate: u32) -> (Meter, Vec<f32>) {
    let mut m = Meter::new(rate);
    let mut left = Vec::new();
    piece
        .decode(0.0, rate, &mut |x| {
            m.add(x);
            left.extend(x.iter().step_by(2));
            true
        })
        .unwrap();
    (m, left)
}

/// Not silent, no clipping, the right length, and at the time of each long note its tone.
fn check_song(piece: &Piece) {
    let Piece::Midi { path, .. } = piece else { panic!("MIDI expected") };
    const RATE: u32 = 22050;
    let song = music::song(path).unwrap();
    let (m, left) = measure(piece, RATE);
    let name = piece.name();
    assert!(
        (song.seconds - 0.01..song.seconds + 6.2).contains(&m.seconds()),
        "{name}: {}",
        m.seconds()
    );
    assert_eq!(m.clipped, 0, "{name}: peak {}", m.peak());
    assert!((0.02..0.2).contains(&m.rms()), "{name}: {}", m.rms());
    assert!(m.offset().abs() < 0.005 && m.gap() < 3.0, "{name}: {} {}", m.offset(), m.gap());
    let mut notes = Vec::new();
    for (i, &(at, e)) in song.events.iter().enumerate() {
        let Event::On { channel, note, .. } = e else { continue };
        let mut later = song.events[i + 1..].iter();
        let same = Event::Off { channel, note };
        let end = later.find(|e| e.1 == same).map_or(at, |e| e.0);
        if channel != DRUMS && end - at > 0.35 && (40..90).contains(&note) {
            notes.push((at, note));
        }
    }
    let few = notes.iter().step_by(notes.len() / 60 + 1);
    let (mut right, mut all) = (0, 0);
    for &(at, note) in few {
        let from = ((at + 0.05) * RATE as f64) as usize;
        let Some(x) = left.get(from..from + 6000) else { continue };
        let tone = |shift: f32| -> f32 {
            let hz = |octave: f32| 440.0 * 2f32.powf((note as f32 + shift - 69.0) / 12.0 + octave);
            [-1.0, 0.0, 1.0].iter().map(|&o| level_at(x, RATE as f32, hz(o))).sum()
        };
        all += 1;
        // against the gaps between the keys
        right += (tone(0.0) > 1.3 * tone(0.5).min(tone(-0.5))) as u32;
    }
    assert!(all > 5 && right * 10 >= all * 8, "{name}: {right} of {all} notes found");
}

fn songs(own: bool, part: usize) {
    let mut seen = Vec::new();
    for folder in folders(Game::S2) {
        let instruments = if own { Instruments::Own } else { Instruments::Card };
        let list = music::s2(&folder, Source::Midi, instruments);
        assert!(!list.is_empty(), "{}", folder.display());
        assert!(list.len() == 14 || !folder.join("DATA/SOUNDDAT/SNG").exists());
        for (i, piece) in list.iter().enumerate() {
            let card = matches!(piece, Piece::Midi { library: Some(_), .. });
            assert!(!own || !card);
            let data = std::fs::read(piece.path()).unwrap();
            // the same files in several editions
            if i % 4 == part && (own || card) && !seen.contains(&data) {
                check_song(piece);
                seen.push(data);
            }
        }
        // not reading all the archives' sounds into memory again and again
        seen.retain(|d| d.len() < 1 << 20);
    }
}

#[test]
fn songs_of_s2_own_1() {
    songs(true, 0);
}

#[test]
fn songs_of_s2_own_2() {
    if deep() {
        songs(true, 1);
    }
}

#[test]
fn songs_of_s2_own_3() {
    if deep() {
        songs(true, 2);
    }
}

#[test]
fn songs_of_s2_own_4() {
    if deep() {
        songs(true, 3);
    }
}

#[test]
fn songs_of_s2_card_1() {
    if deep() {
        songs(false, 0);
    }
}

#[test]
fn songs_of_s2_card_2() {
    songs(false, 1);
}

#[test]
fn songs_of_s2_card_3() {
    if deep() {
        songs(false, 2);
    }
}

#[test]
fn songs_of_s2_card_4() {
    if deep() {
        songs(false, 3);
    }
}

#[test]
fn cd_of_s2() {
    for folder in folders(Game::S2) {
        let tracks = wusel_sound::cd::tracks(&folder);
        println!("{}: {} audio tracks", folder.display(), tracks.len());
        let list = music::s2(&folder, Source::Auto, Instruments::Auto);
        assert_eq!(tracks.is_empty(), !matches!(list[0], Piece::Cd(_)));
        let some = if deep() { tracks.len() } else { 1 };
        for t in tracks.into_iter().take(some) {
            let (m, _) = measure(&Piece::Cd(t.clone()), wusel_sound::cd::RATE);
            assert!((m.seconds() - t.seconds()).abs() < 0.01 && m.seconds() > 60.0);
            assert!((0.02..0.3).contains(&m.rms()) && m.offset().abs() < 0.005);
            assert_eq!(m.clipped, 0);
            // the next track is not part of it: silence at both ends
            assert!(m.gap() < 3.0, "track {}: {}", t.number, m.gap());
        }
    }
}

#[test]
fn songs_of_s1() {
    for folder in folders(Game::S1) {
        let list = music::s1(&folder);
        let Piece::Midi { path, library, .. } = list[0].clone() else { panic!() };
        check_song(&Piece::Midi { path: path.clone(), library: library.clone(), endless: false });
        let end = path.with_file_name("music_2.midi");
        check_song(&Piece::Midi { path: end, library, endless: false });
        // endless: still there after the end
        let song = music::song(&path).unwrap();
        assert!(song.repeat.is_some());
        let (mut frames, start) = (0, song.seconds - 5.0);
        list[0]
            .decode(start, 8000, &mut |x| {
                frames += x.len() / 2;
                frames < 60 * 8000
            })
            .unwrap();
        assert!(frames >= 60 * 8000);
    }
}

fn tracks(part: usize) {
    let people = [
        Some(People::Roman),
        Some(People::Egyptian),
        Some(People::Asian),
        Some(People::Amazon),
        None,
    ];
    for folder in folders(Game::S3) {
        let all: Vec<Piece> = people.iter().flat_map(|&p| music::s3(&folder, p)).collect();
        assert_eq!(all.len(), 14);
        for piece in all.iter().skip(part).step_by(3) {
            let (m, _) = measure(piece, 44100);
            let bytes = std::fs::metadata(piece.path()).unwrap().len() as f64;
            // 64 to 320 kbit/s
            let seconds = bytes / 40_000.0..bytes / 8_000.0;
            assert!(seconds.contains(&m.seconds()), "{}: {} s", piece.name(), m.seconds());
            assert!((0.02..0.4).contains(&m.rms()) && m.offset().abs() < 0.005);
        }
    }
}

#[test]
fn tracks_of_s3_1() {
    tracks(0);
}

#[test]
fn tracks_of_s3_2() {
    if deep() {
        tracks(1);
    }
}

#[test]
fn tracks_of_s3_3() {
    if deep() {
        tracks(2);
    }
}

/// A minute of each game as a client would show it.
#[test]
fn a_minute_of_play() {
    const RATE: u32 = 22050;
    for game in [Game::S1, Game::S2, Game::S3] {
        // (the sounds of all editions are looked at above)
        let some = if deep() { usize::MAX } else { 1 };
        for folder in folders(game).into_iter().take(some) {
            let mut s = Speaker::without_device(RATE, 5, Settings::default());
            s.open(game, &folder);
            s.world(1, World { sounds: game, size: [6000.0; 2], volume: 1.0, paused: false });
            s.finish_loading();
            s.music(game, Some(People::Roman));
            assert!(s.title().is_some());
            let nature =
                Nature { points: 1500, trees: 60, water: 0.2, mountain: 0.2, ..Nature::default() };
            let views = [View { nature, ..View::new(1, [1000.0; 2], [1600.0, 900.0]) }];
            let mut m = Meter::new(RATE);
            for frame in 0..60 * 30u32 {
                let round = |seconds: f32| (frame as f32 / 30.0 / seconds).fract();
                let mut heard = Vec::new();
                let mut add = |i: usize, what, seconds| {
                    let at = [300.0 + 70.0 * (i % 20) as f32, 800.0 + 20.0 * (i / 20) as f32];
                    heard.push(Heard {
                        world: 1,
                        who: i as u64,
                        at,
                        what,
                        progress: round(seconds),
                    });
                };
                if game == Game::S3 {
                    use wusel_formats_s3::contents::{Action, Settler};
                    let all = Settler::ALL.iter().map(|&s| s3::Doing::Settler(s, Action::Action1));
                    all.enumerate().for_each(|(i, d)| add(i, What::S3(d), 1.5));
                } else {
                    s2::ALL.iter().enumerate().for_each(|(i, &d)| add(i, What::S2(d), 9.0));
                }
                s.update(&views, &heard);
                if frame % 90 == 0 {
                    s.notice(game, Notice::Click, 0.5);
                }
                // the decoder of the music is a thread of its own
                std::thread::sleep(std::time::Duration::from_micros(500));
                m.add(s.render(RATE as usize / 30));
            }
            println!("{}: mean {:.3}, peak {:.3}", folder.display(), m.rms(), m.peak());
            assert_eq!(m.clipped, 0);
            assert!((0.02..0.35).contains(&m.rms()) && m.gap() < 0.5);
        }
    }
}

/// Two people at one screen, one in Settlers II, the other in Settlers III.
#[test]
fn two_games_at_once() {
    let (Some(two), Some(three)) =
        (folders(Game::S2).into_iter().next(), folders(Game::S3).into_iter().next())
    else {
        return;
    };
    let mut s = Speaker::without_device(22050, 5, Settings::default());
    s.open(Game::S2, &two);
    s.open(Game::S3, &three);
    let world = World { sounds: Game::S2, size: [0.0; 2], volume: 1.0, paused: false };
    s.world(1, world);
    s.world(2, World { sounds: Game::S3, ..world });
    s.finish_loading();
    let left = View { screen: [0.0, 0.5], ..View::new(1, [0.0; 2], [800.0, 900.0]) };
    let right = View { screen: [0.5, 1.0], ..View::new(2, [0.0; 2], [800.0, 900.0]) };
    let at = |world, what, progress| Heard { world, who: 1, at: [0.0; 2], what, progress };
    let heard = [
        at(1, What::S2(s2::Doing::Chop), 13.0 / 118.0),
        at(2, What::S3Event(s3::Event::TreeFalls), 0.0),
    ];
    s.update(&[left, right], &heard);
    assert_eq!(s.voices(), 2);
    let out = s.render(4000);
    assert!(rms(out) > 0.01);
}

/// The music alone, through the whole way to the output.
#[test]
fn music_is_heard() {
    const RATE: u32 = 22050;
    for game in [Game::S1, Game::S2, Game::S3] {
        for folder in folders(game) {
            let mut s = Speaker::without_device(RATE, 5, Settings::default());
            s.open(game, &folder);
            s.music(game, Some(People::Egyptian));
            let mut m = Meter::new(RATE);
            for _ in 0..200 {
                s.update(&[], &[]);
                std::thread::sleep(std::time::Duration::from_millis(3));
                m.add(s.render(RATE as usize / 10));
            }
            println!("{}: {:?} mean {:.3}", folder.display(), s.title(), m.rms());
            assert!((0.005..0.2).contains(&m.rms()) && m.clipped == 0);
            s.stop_music(0);
            s.render(100);
            assert!(rms(s.render(1000)) == 0.0);
        }
    }
}
