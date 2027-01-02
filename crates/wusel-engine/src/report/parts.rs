// SPDX-License-Identifier: GPL-3.0-or-later

//! What goes along with a report: taken in one moment where the match is ([`Raw`]), and made ready
//! beside it ([`Raw::parts`]), without anything that is nobody's business ([`super::private`]).

use super::{crashed::Crash, measured, notes, private, rings};
use crate::replay::matches::Closed;
use crate::replay::{self, Header, Recording};
use anyhow::{Context, Result};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;
use wusel_input::draw::Image;
use wusel_match::Match;
use wusel_net::show::{Film, Shelf};

/// The most a file may have so that it is taken.
pub const MOST: usize = 15 << 20;
/// A picture is not larger than this: everything can still be read in it.
const PICTURE: (u32, u32) = (1920, 1080);

/// The match that somebody plays or watches.
pub struct Playing {
    /// The match now: what is sent if there is nothing better.
    pub now: Arc<Match>,
    pub header: Header,
    /// Where it is being recorded.
    pub replay: Option<PathBuf>,
    /// The replay that is watched.
    pub film: Option<(Arc<Film>, Shelf)>,
    /// Who pressed, counted from 1.
    pub player: Option<u8>,
    /// Everybody's name, for taking them out.
    pub names: Vec<String>,
    /// It is a secret match that is not over ([`crate::session::Session::is_closed`]).
    pub secret: bool,
}

/// Everything as it was when somebody pressed.
#[derive(Default)]
pub struct Raw {
    /// The window without anything of the report.
    pub picture: Option<Image>,
    pub playing: Option<Playing>,
    /// It is about the last time, which ended by itself.
    pub crashed: Option<Crash>,
    /// Of the window, and how much larger than usual the system wants everything.
    pub screen: ((u32, u32), f64),
    pub controllers: usize,
}

/// One thing that can go along.
#[derive(Clone, Default)]
pub struct Part {
    /// `picture`, `match`, `log`, `system`, `setup`, `measured`.
    pub name: &'static str,
    /// What the file is called, and what is in it; none: it is only text.
    pub file: Option<(&'static str, Arc<Vec<u8>>)>,
    pub text: Arc<str>,
}

impl Part {
    fn text(name: &'static str, text: String) -> Part {
        Part { name, file: None, text: text.into() }
    }

    pub fn bytes(&self) -> u64 {
        self.file.as_ref().map_or(self.text.len(), |f| f.1.len()) as u64
    }
}

#[derive(Clone, Default)]
pub struct Parts {
    pub all: Vec<Part>,
    /// The picture as it is sent, to look at.
    pub picture: Option<Image>,
}

impl Parts {
    /// All of them, with these circles on the picture.
    pub fn circled(&self, all: &[rings::Ring]) -> Vec<Part> {
        let mut parts = self.all.clone();
        let file = parts.iter_mut().find(|p| p.name == "picture").and_then(|p| p.file.as_mut());
        if let (Some(file), Some(picture), false) = (file, &self.picture, all.is_empty()) {
            match png(&rings::on(picture, all)) {
                Ok(data) => file.1 = Arc::new(data),
                Err(e) => log::warn!("no circles on the picture of the report: {e:#}"),
            }
        }
        parts
    }
}

impl Raw {
    /// [`Raw::parts`] in a thread; they come out here.
    pub fn begin(self) -> Receiver<Parts> {
        let (to, from) = channel();
        // (if it does not start, nothing comes out, and only the words are sent)
        _ = std::thread::Builder::new().name("report".into()).spawn(move || to.send(self.parts()));
        from
    }

    /// This takes a moment: not where somebody waits for the next picture.
    pub fn parts(self) -> Parts {
        let mut parts = Parts::default();
        if let Some(image) = self.picture {
            let small = shrunk(image, PICTURE);
            match png(&small) {
                Ok(data) => {
                    parts.all.push(Part { name: "picture", file: Some(("picture.png", Arc::new(data))), text: "".into() });
                    parts.picture = Some(small);
                }
                Err(e) => log::warn!("no picture for the report: {e:#}"),
            }
        }
        let names = self.playing.as_ref().map(|p| p.names.clone()).unwrap_or_default();
        let of_match = match (&self.crashed, self.playing) {
            (Some(c), _) => c.playing(),
            (None, Some(p)) => Some(p.part()),
            _ => None,
        };
        match of_match {
            Some(Ok(p)) => parts.all.push(p),
            Some(Err(e)) => log::warn!("no match for the report: {e:#}"),
            None => {}
        }
        let log = match &self.crashed {
            Some(c) => without(format!("{}\n{}\n", c.notes, c.what), &c.names()),
            None => without(notes::tail(), &names),
        };
        parts.all.push(Part { name: "log", file: Some(("log.txt", Arc::new(log.clone().into_bytes()))), text: log.into() });
        parts.all.push(Part::text("system", super::system::text(self.screen, self.controllers, self.crashed.as_ref())));
        parts.all.push(Part::text("setup", super::system::setup()));
        if let Some(m) = measured::text().filter(|_| self.crashed.is_none()) {
            parts.all.push(Part::text("measured", m));
        }
        parts
    }
}

/// Text without these names of players: the first one is Player 1. (Only whole
/// words, and no single letters: the rest would be unreadable.)
fn without(text: String, names: &[String]) -> String {
    let mut all: Vec<(usize, &String)> = names.iter().enumerate().filter(|(_, n)| n.chars().count() >= 2).collect();
    // (the longest first, for a name in another one)
    all.sort_by_key(|(_, n)| std::cmp::Reverse(n.len()));
    all.into_iter().fold(text, |t, (n, name)| private::replace_word(&t, name, &format!("Player {}", n + 1)))
}

impl Playing {
    fn part(self) -> Result<Part> {
        let facts = facts(&self.header, &self.now, self.player);
        if self.secret {
            // (whoever reads the report may be one of the others in it)
            return Ok(Part::text("match", facts));
        }
        // (what was ordered last is only just being written down)
        if self.replay.is_some() {
            std::thread::sleep(Duration::from_millis(300));
        }
        let recorded = self.replay.as_ref().map(|p| replay::open(p));
        if let Some(Err(e)) = &recorded
            && e.is::<Closed>()
        {
            return Ok(Part::text("match", facts));
        }
        let recording = match (recorded, self.film) {
            (Some(Ok(r)), _) => r,
            (_, Some((film, shelf))) => Recording { header: self.header.clone(), id: None, film, shelf },
            (none, None) => {
                if let Some(Err(e)) = none {
                    log::warn!("the match is not recorded: {e:#}");
                }
                only_now(&self.header, &self.now)
            }
        };
        let data = packed(&recording, &self.names)?;
        Ok(Part { name: "match", file: Some(("match.replay", Arc::new(data))), text: facts.into() })
    }
}

/// A replay of nothing but this moment: it can be looked at and played on from.
pub(super) fn only_now(header: &Header, m: &Match) -> Recording {
    let film = Film { start: m.tick(), end: m.tick(), first: wusel_net::msg::compress(&m.to_bytes()), ..Film::default() };
    Recording { header: header.clone(), id: None, film: Arc::new(film), shelf: Shelf::default() }
}

/// The file for the report, small enough to be taken.
pub(super) fn packed(r: &Recording, names: &[String]) -> Result<Vec<u8>> {
    let whole = replay::nameless(r, names, true)?;
    if whole.len() <= MOST {
        return Ok(whole);
    }
    // (without the state at the end it only takes longer to get there)
    let less = replay::nameless(r, names, false)?;
    (less.len() <= MOST).then_some(less).context("the match is too large to be sent")
}

/// What a match is, one thing in a line, for programs, too.
pub(super) fn facts(h: &Header, m: &Match, player: Option<u8>) -> String {
    let games: Vec<&str> = m.games().into_iter().map(wusel_menu::world::tag).collect();
    let mut out = format!(
        "map: {}\ngames: {}\ntick: {}\nticks a second: {}\nplayers: {}\nnetwork: {}\nrules: {}\n",
        private::clean(&h.map),
        games.join(" "),
        m.tick(),
        m.beat().per_second(),
        m.players(),
        if h.multiplayer { "yes" } else { "no" },
        h.rules,
    );
    if let Some(p) = player.filter(|p| (1..=m.players()).contains(p)) {
        out += &format!("pressed by: player {p}\n");
    }
    for p in (1..=m.players()).filter(|p| m.plays(*p)) {
        let who = match m.computer(p) {
            Some(c) => format!("computer {} {}", c.ai, c.level),
            None => "a person".into(),
        };
        let lost = if m.defeated(p) { ", defeated" } else { "" };
        out += &format!("player {p}: {:?}, {who}{lost}\n", m.tribe(p));
    }
    out
}

/// No larger than `most`, with every pixel in it.
fn shrunk(i: Image, most: (u32, u32)) -> Image {
    let k = (f64::from(i.w) / f64::from(most.0)).max(f64::from(i.h) / f64::from(most.1));
    if k <= 1.0 {
        return i;
    }
    let of = |n: u32| ((f64::from(n) / k).round() as u32).max(1);
    let (w, h) = (of(i.w), of(i.h));
    // the pixels of the large one that one of the small one stands for
    let span = |n: u32, small: u32, large: u32| {
        let from = (u64::from(n) * u64::from(large) / u64::from(small)) as u32;
        let to = (u64::from(n + 1) * u64::from(large)).div_ceil(u64::from(small)) as u32;
        from..to.clamp(from + 1, large)
    };
    let mut rgba = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        let rows = span(y, h, i.h);
        for x in 0..w {
            let (mut sum, mut n) = ([0u32; 3], 0);
            for row in rows.clone() {
                for at in span(x, w, i.w) {
                    let p = ((row * i.w + at) * 4) as usize;
                    (0..3).for_each(|c| sum[c] += u32::from(i.rgba[p + c]));
                    n += 1;
                }
            }
            rgba.extend(sum.map(|c| (c / n) as u8));
            rgba.push(255);
        }
    }
    Image { w, h, rgba }
}

fn png(i: &Image) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    // (nobody needs to see through it, and it is a third smaller without)
    let rgb: Vec<u8> = i.rgba.chunks_exact(4).flat_map(|p| [p[0], p[1], p[2]]).collect();
    let mut enc = png::Encoder::new(&mut out, i.w, i.h);
    enc.set_color(png::ColorType::Rgb);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header()?.write_image_data(&rgb)?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_large_picture_becomes_smaller_and_stays_the_same() {
        let (w, h) = (3840, 2160);
        let rgba = (0..w * h).flat_map(|n| if n % w < w / 2 { [200, 10, 0, 255] } else { [0, 10, 90, 255] }).collect();
        let s = shrunk(Image { w, h, rgba }, PICTURE);
        assert_eq!((s.w, s.h, s.rgba.len()), (1920, 1080, 1920 * 1080 * 4));
        let at = |x: usize, y: usize| s.rgba[(y * 1920 + x) * 4..][..4].to_vec();
        assert_eq!((at(0, 0), at(959, 1079), at(960, 0), at(1919, 1079)), (vec![200, 10, 0, 255], vec![200, 10, 0, 255], vec![0, 10, 90, 255], vec![0, 10, 90, 255]));
        // a high one of a phone, and one that is small enough
        let of = |w: u32, h: u32| {
            let s = shrunk(Image { w, h, rgba: vec![7; (w * h * 4) as usize] }, PICTURE);
            (s.w, s.h)
        };
        assert_eq!((of(1080, 2400), of(1280, 720), of(2401, 1081)), ((486, 1080), (1280, 720), (1920, 864)));
    }

    #[test]
    fn circles_are_on_the_picture_that_is_sent() {
        let picture = Image { w: 200, h: 100, rgba: vec![90; 200 * 100 * 4] };
        let file = Some(("picture.png", Arc::new(png(&picture).unwrap())));
        let parts = Parts { all: vec![Part { name: "picture", file, text: "".into() }], picture: Some(picture) };
        let sent = |rings: &[rings::Ring]| parts.circled(rings)[0].file.clone().unwrap().1;
        assert_eq!(sent(&[]), parts.all[0].file.clone().unwrap().1);
        assert_ne!(sent(&[vec![(0.1, 0.1), (0.9, 0.9)]]), sent(&[]));
    }

    #[test]
    fn players_are_numbers() {
        let names = ["Anna".into(), "Anna Bee".into(), "o".into(), "".into()];
        assert_eq!(without("Anna Bee and Anna left the room of Annals".into(), &names), "Player 2 and Player 1 left the room of Annals");
    }
}
