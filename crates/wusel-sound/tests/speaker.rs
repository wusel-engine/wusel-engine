// SPDX-License-Identifier: GPL-3.0-or-later

//! The speaker with a small game of its own: every sound is a tone, so that the output
//! tells which ones are playing.

use std::path::PathBuf;
use wusel_sound::ear::{Nature, View};
use wusel_sound::mixer::Event;
use wusel_sound::speaker::{Heard, Settings, Speaker, What, World};
use wusel_sound::spectrum::{level_at, rms};
use wusel_sound::{Game, Notice, s2, s3};

const RATE: u32 = 8000;
/// A frame of the program: 20 ms.
const FRAME: usize = 160;

struct Folder(PathBuf);

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Settlers II with a short tone (50 ms) for every sound: 1000 Hz + 20 Hz per number above
/// 50; the waves last a second.
fn game(name: &str) -> Folder {
    tones(name, RATE / 20)
}

fn tones(name: &str, length: u32) -> Folder {
    let root = std::env::temp_dir().join(format!("wusel-sound-{name}-{}", std::process::id()));
    let sounds = root.join("DATA/sound");
    std::fs::create_dir_all(&sounds).unwrap();
    for number in s2::numbers() {
        let frames = if (98..=100).contains(&number) { RATE } else { length };
        let step = std::f32::consts::TAU * pitch(number) / RATE as f32;
        let tone: Vec<f32> = (0..frames).map(|i| (step * i as f32).sin()).collect();
        let file = sounds.join(s2::file(number).unwrap());
        std::fs::write(file, wusel_sound::wav::wav(RATE, 1, &tone)).unwrap();
    }
    Folder(root)
}

fn pitch(number: u16) -> f32 {
    1000.0 + 20.0 * (number - 50) as f32
}

const WORLD: World = World { sounds: Game::S2, size: [0.0; 2], volume: 1.0, paused: false };

fn speaker(folder: &Folder, settings: Settings) -> Speaker {
    let mut s = Speaker::without_device(RATE, 11, settings);
    s.open(Game::S2, &folder.0);
    s.world(1, WORLD);
    s.finish_loading();
    s
}

fn view(world: u32, x: f32) -> View {
    View::new(world, [x, 0.0], [800.0, 600.0])
}

fn chop(who: u64, x: f32, step: u32) -> Heard {
    let what = What::S2(s2::Doing::Chop);
    Heard { world: 1, who, at: [x, 0.0], what, progress: step as f32 / 118.0 }
}

/// One frame of the program; the sound of the left and the right side.
fn frame(s: &mut Speaker, views: &[View], heard: &[Heard]) -> [Vec<f32>; 2] {
    s.update(views, heard);
    let out = s.render(FRAME);
    [0, 1].map(|side| out.iter().skip(side).step_by(2).copied().collect())
}

fn quiet() -> Settings {
    Settings { ambience: false, ..Settings::default() }
}

#[test]
fn an_axe_is_heard_once_per_blow() {
    let folder = game("axe");
    let mut s = speaker(&folder, quiet());
    let views = [view(1, 0.0)];
    let mut blows = 0;
    let mut loud = false;
    for step in 0..118 {
        // two frames per step, and a pause between the blows
        for _ in 0..2 {
            let [x, _] = frame(&mut s, &views, &[chop(1, 0.0, step)]);
            let now = rms(&x) > 0.02;
            blows += (now && !loud) as u32;
            loud = now;
        }
    }
    assert_eq!(blows, 10, "nine blows and the falling tree");
}

#[test]
fn only_what_begins_is_heard() {
    let folder = game("begin");
    let mut s = speaker(&folder, quiet());
    let views = [view(1, 0.0)];
    // comes into view between two blows: nothing; exactly at one: heard
    assert_eq!(rms(&frame(&mut s, &views, &[chop(1, 0.0, 16)])[0]), 0.0);
    assert!(rms(&frame(&mut s, &views, &[chop(1, 0.0, 16), chop(2, 0.0, 21)])[0]) > 0.02);
    // far away: nothing
    let mut s = speaker(&folder, quiet());
    assert_eq!(rms(&frame(&mut s, &views, &[chop(1, 2000.0, 13)])[0]), 0.0);
    // not in the world of the view
    let other = [view(2, 0.0)];
    assert_eq!(rms(&frame(&mut s, &other, &[chop(2, 0.0, 13)])[0]), 0.0);
    // a step that no frame showed is made up for, in a new round, too
    let mut s = speaker(&folder, quiet());
    frame(&mut s, &views, &[chop(1, 0.0, 12)]);
    assert!(rms(&frame(&mut s, &views, &[chop(1, 0.0, 14)])[0]) > 0.02);
    for _ in 0..5 {
        frame(&mut s, &views, &[chop(1, 0.0, 100)]);
    }
    assert!(rms(&frame(&mut s, &views, &[chop(1, 0.0, 15)])[0]) > 0.02);
}

#[test]
fn equal_sounds_are_limited() {
    let folder = game("limit");
    let level = |count: u64| {
        let mut s = speaker(&folder, quiet());
        let all: Vec<Heard> = (0..count).map(|i| chop(i, 0.0, 13)).collect();
        rms(&frame(&mut s, &[view(1, 0.0)], &all)[0])
    };
    assert!((level(1) - level(20)).abs() < 1e-6, "together they are one sound");
    // one after the other: at most three
    let folder = tones("limit-long", RATE);
    let mut s = speaker(&folder, quiet());
    let mut all = Vec::new();
    for i in 0..10 {
        all.push(chop(i, 0.0, 13));
        frame(&mut s, &[view(1, 0.0)], &all);
        assert_eq!(s.voices(), all.len().min(3));
    }
    // another sound is not concerned
    let pick =
        Heard { what: What::S2(s2::Doing::Quarry), progress: 5.0 / 64.0, ..chop(99, 0.0, 0) };
    frame(&mut s, &[view(1, 0.0)], &[pick]);
    assert_eq!(s.voices(), 4);
    (0..60).for_each(|_| drop(frame(&mut s, &[], &[])));
    assert_eq!((s.voices(), s.others().len()), (0, 0));
}

#[test]
fn work_has_a_volume_of_its_own() {
    let folder = game("work");
    let level = |work: u8, what: s2::Doing, step: u32| {
        let mut s = speaker(&folder, Settings { work, ..quiet() });
        let progress = (step as f32 + 0.5) / what.steps() as f32;
        rms(&frame(&mut s, &[view(1, 0.0)], &[Heard { what: What::S2(what), progress, ..chop(1, 0.0, 0) }])[0])
    };
    let axe = [100, 50, 0].map(|work| level(work, s2::Doing::Chop, 13));
    assert!((axe[0] / 2.0 - axe[1]).abs() < 0.002 && axe[0] > 0.02 && axe[2] == 0.0, "{axe:?}");
    // a fight is not work
    let sword = s2::Doing::Attack;
    let step = (0..sword.steps()).find(|&n| sword.sound(n).is_some()).unwrap();
    assert!(level(100, sword, step) > 0.02);
    assert_eq!(level(100, sword, step), level(0, sword, step));
}

#[test]
fn several_views_hear_once_at_the_loudest_place() {
    let folder = game("views");
    let stereo = Settings { stereo: true, ..quiet() };
    let mut s = speaker(&folder, stereo);
    let left = View { screen: [0.0, 0.5], ..view(1, 0.0) };
    let right = View { screen: [0.5, 1.0], ..view(1, 5000.0) };
    let [a, b] = frame(&mut s, &[left, right], &[chop(1, 0.0, 13)]);
    assert!(rms(&a) > 1.3 * rms(&b));
    let one = rms(&a);
    // both look at the same place: not louder
    let mut s = speaker(&folder, quiet());
    let same = View { screen: [0.5, 1.0], ..view(1, 0.0) };
    let [a, b] = frame(&mut s, &[left, same], &[chop(1, 0.0, 13)]);
    assert!((rms(&a) - one).abs() < 0.01 && a == b);
}

#[test]
fn a_muted_world_behind_the_menu() {
    let folder = game("muted");
    let mut s = speaker(&folder, quiet());
    s.world(2, World { volume: 0.0, ..WORLD });
    s.finish_loading();
    for _ in 0..10 {
        frame(&mut s, &[], &[]);
    }
    let behind = Heard { world: 2, ..chop(1, 0.0, 13) };
    assert_eq!(rms(&frame(&mut s, &[view(2, 0.0)], &[behind])[0]), 0.0);
    s.notice(Game::S2, Notice::Click, 0.5);
    let [x, _] = frame(&mut s, &[view(2, 0.0)], &[behind]);
    assert!(level_at(&x, RATE as f32, pitch(112)) > 0.1);
    s.mute(true);
    s.notice(Game::S2, Notice::Fold, 0.5);
    assert_eq!(rms(&frame(&mut s, &[], &[])[0]), 0.0);
}

#[test]
fn scrolling_away_makes_it_quieter() {
    let folder = game("scroll");
    let mut s = speaker(&folder, Settings::default());
    let sea = |x: f32, water: f32| {
        let nature = Nature { points: 1000, water, ..Nature::default() };
        [View { nature, ..view(1, x) }]
    };
    let level =
        |s: &mut Speaker, v: &[View]| (0..60).map(|_| rms(&frame(s, v, &[])[0])).last().unwrap();
    let all = level(&mut s, &sea(0.0, 1.0));
    let some = level(&mut s, &sea(0.0, 0.2));
    assert!(all > 0.2 && some < 0.5 * all && some > 0.2 * all, "{all} {some}");
    assert_eq!(level(&mut s, &sea(0.0, 0.05)), 0.0);
    // no waves while the game stands still
    assert!(level(&mut s, &sea(0.0, 1.0)) > 0.2);
    s.world(1, World { paused: true, ..WORLD });
    assert_eq!(level(&mut s, &sea(0.0, 1.0)), 0.0);
}

#[test]
fn birds_need_trees() {
    let folder = game("birds");
    let mut s = speaker(&folder, Settings::default());
    let mut count = |trees: u32| {
        let nature = Nature { points: 1000, trees, ..Nature::default() };
        let views = [View { nature, ..view(1, 0.0) }];
        let mut loud = false;
        let mut birds = 0;
        for _ in 0..50 * 60 {
            let now = rms(&frame(&mut s, &views, &[])[0]) > 0.01;
            birds += (now && !loud) as u32;
            loud = now;
        }
        birds
    };
    assert_eq!(count(0), 0);
    let (few, many) = (count(10), count(200));
    // on average every 1.5 s and every 0.6 s
    assert!((30..55).contains(&few) && (80..130).contains(&many), "{few} {many}");
}

#[test]
fn damaged_games_are_only_silent() {
    let folder = game("damaged");
    for f in std::fs::read_dir(folder.0.join("DATA/sound")).unwrap().flatten() {
        std::fs::write(f.path(), b"RIFF\x10\0\0\0WAVEfmt ").unwrap();
    }
    let mut s = speaker(&folder, Settings::default());
    s.open(Game::S3, &folder.0.join("nowhere"));
    s.world(3, World { sounds: Game::S3, ..WORLD });
    s.finish_loading();
    s.notice(Game::S1, Notice::Click, 0.5);
    s.notice(Game::S2, Notice::Click, 0.5);
    s.notice(Game::S3, Notice::Click, 0.5);
    s.music(Game::S2, None);
    s.music(Game::S3, None);
    let event = What::S3Event(s3::Event::TreeFalls);
    let fall = Heard { world: 3, who: 1, at: [0.0; 2], what: event, progress: 0.0 };
    for _ in 0..20 {
        let nature = Nature { points: 100, trees: 50, water: 0.5, ..Nature::default() };
        let v = [View { nature, ..view(1, 0.0) }, View { nature, ..view(3, 0.0) }];
        assert_eq!(rms(&frame(&mut s, &v, &[chop(1, 0.0, 13), fall])[0]), 0.0);
    }
    s.close_world(1);
    s.close_world(9);
    assert_eq!(s.title(), None);
}

#[test]
fn others_get_their_events() {
    let mut s = Speaker::without_device(RATE, 1, Settings::default());
    let sample = wusel_sound::mixer::Sample::new(RATE, 1, vec![0.5; 100]);
    let id = s.desk().play(77, sample.into(), 1.0, 0.5, false);
    s.render(200);
    s.update(&[], &[]);
    assert_eq!(s.others(), [Event::VoiceEnded(id)]);
    assert!(s.others().is_empty());
}
