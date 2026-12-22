// SPDX-License-Identifier: GPL-3.0-or-later

//! Lists, measures and writes to WAVE files what this crate can play.

use std::path::Path;
use wusel_sound::bank::Bank;
use wusel_sound::music::{Instruments, People, Piece, Source, pieces};
use wusel_sound::spectrum::{Meter, db};
use wusel_sound::{Error, Game, Result, wav::wav};

const USAGE: &str = "\
usage: wusel-sound <s1|s2|s3> <folder of the game> [command] [options]
  list                     pieces and sounds (the default)
  check                    the same with length and loudness of the pieces
  piece <n> <out.wav>      a piece, counted from 1
  sound <n> <out.wav>      a sound by its number; --variant <v>, counted from 1
options for music:
  --cd, --midi             Settlers II: only this source
  --card, --own            sound of an old card, or our own synthesizer
  --people <name>          Settlers III: roman, egyptian, asian, amazon; else the menu
  --start <s>, --seconds <s>";
const RATE: u32 = 44100;
/// No longer piece is written.
const LONGEST: f64 = 1200.0;

struct Options {
    game: Game,
    source: Source,
    instruments: Instruments,
    people: Option<People>,
    variant: usize,
    start: f64,
    seconds: f64,
    words: Vec<String>,
}

fn bad<T>(message: impl Into<String>) -> Result<T> {
    Err(Error::Invalid(message.into()))
}

fn number<T: std::str::FromStr>(text: Option<&String>) -> Result<T> {
    let text = text.map_or("", String::as_str);
    text.parse().or_else(|_| bad(format!("\"{text}\" is not a number")))
}

fn options(args: &[String]) -> Result<Options> {
    let mut o = Options {
        game: match args.first().map(String::as_str) {
            Some("s1") => Game::S1,
            Some("s2") => Game::S2,
            Some("s3") => Game::S3,
            _ => return bad(USAGE),
        },
        source: Source::Auto,
        instruments: Instruments::Auto,
        people: None,
        variant: 1,
        start: 0.0,
        seconds: LONGEST,
        words: Vec::new(),
    };
    let mut rest = args[1..].iter();
    while let Some(word) = rest.next() {
        match word.as_str() {
            "--cd" => o.source = Source::Cd,
            "--midi" => o.source = Source::Midi,
            "--card" => o.instruments = Instruments::Card,
            "--own" => o.instruments = Instruments::Own,
            "--variant" => o.variant = number(rest.next())?,
            "--start" => o.start = number(rest.next())?,
            "--seconds" => o.seconds = number(rest.next())?,
            "--people" => {
                o.people = Some(match rest.next().map(String::as_str) {
                    Some("roman") => People::Roman,
                    Some("egyptian") => People::Egyptian,
                    Some("asian") => People::Asian,
                    Some("amazon") => People::Amazon,
                    _ => return bad("which people?"),
                });
            }
            w if w.starts_with("--") => return bad(USAGE),
            w => o.words.push(w.to_owned()),
        }
    }
    Ok(o)
}

/// Stereo frames of a piece.
fn render(piece: &Piece, o: &Options, sink: &mut dyn FnMut(&[f32])) -> Result<()> {
    let mut left = (o.seconds.clamp(0.0, LONGEST) * RATE as f64) as usize * 2;
    piece.decode(o.start, RATE, &mut |x| {
        let n = x.len().min(left);
        sink(&x[..n]);
        left -= n;
        left > 0
    })
}

fn write(path: &str, data: &[u8]) -> Result<()> {
    let path = Path::new(path);
    std::fs::write(path, data).map_err(|source| Error::Io { path: path.to_owned(), source })
}

fn run(args: &[String]) -> Result<()> {
    let o = options(args)?;
    let mut words = o.words.iter();
    let Some(folder) = words.next().map(Path::new) else { return bad(USAGE) };
    let command = words.next().map_or("list", String::as_str);
    let mut music = pieces(o.game, folder, o.people, o.source, o.instruments);
    // once is enough here
    for piece in &mut music {
        if let Piece::Midi { endless, .. } = piece {
            *endless = false;
        }
    }
    match command {
        "list" | "check" => {
            for (i, piece) in music.iter().enumerate() {
                print!("piece {:2}  {:24}", i + 1, piece.name());
                if command == "check" {
                    let mut m = Meter::new(RATE);
                    render(piece, &o, &mut |x| m.add(x))?;
                    print!(
                        " {:6.1} s, mean {:5.1} dB, peak {:5.1} dB, clipped {}, gap {:.1} s",
                        m.seconds(),
                        db(m.rms()),
                        db(m.peak()),
                        m.clipped,
                        m.gap()
                    );
                }
                println!();
            }
            for (number, variants) in Bank::open(o.game, folder)?.sounds() {
                for (v, s) in variants.iter().enumerate() {
                    println!(
                        "sound {number:3}.{}  {:5} Hz, {} channel(s), {:5.2} s",
                        v + 1,
                        s.rate,
                        s.channels,
                        s.seconds()
                    );
                }
            }
            Ok(())
        }
        "piece" => {
            let n: usize = number(words.next())?;
            let Some(out) = words.next() else { return bad(USAGE) };
            let Some(piece) = music.get(n.wrapping_sub(1)) else { return bad("no such piece") };
            let mut all = Vec::new();
            render(piece, &o, &mut |x| all.extend_from_slice(x))?;
            write(out, &wav(RATE, 2, &all))
        }
        "sound" => {
            let n: u16 = number(words.next())?;
            let Some(out) = words.next() else { return bad(USAGE) };
            let bank = Bank::open(o.game, folder)?;
            let variants = bank.sounds().find(|s| s.0 == n).map(|s| s.1);
            let sample = variants.and_then(|v| v.get(o.variant.wrapping_sub(1)));
            let Some(s) = sample else { return bad("no such sound") };
            write(out, &wav(s.rate, s.channels as u16, &s.data))
        }
        _ => bad(USAGE),
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Err(e) = run(&args) {
        eprintln!("{e}");
        std::process::exit(1);
    }
}
