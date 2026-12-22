// SPDX-License-Identifier: GPL-3.0-or-later

//! Shows what the catalog finds:
//! `catalog campaigns [language]`, `catalog missions <campaign> [language]`,
//! `catalog maps [text] [cache folder]`, `catalog picture <map> <png> [width] [height]`.

use std::time::Instant;
use wusel_catalog::{Filter, Language, MapList, Progress, Request, SortBy, campaigns, find, preview};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let arg = |i: usize| args.get(i).map(String::as_str);
    let language = |i: usize| arg(i).and_then(Language::from_tag).unwrap_or_default();
    match arg(0) {
        Some("campaigns") => list_campaigns(language(1)),
        Some("missions") => list_missions(arg(1).unwrap_or("s2:roman"), language(2)),
        Some("maps") => list_maps(arg(1).unwrap_or(""), arg(2)),
        Some("picture") if args.len() > 2 => {
            let number = |i: usize, or| arg(i).and_then(|v| v.parse().ok()).unwrap_or(or);
            picture(&args[1], &args[2], number(3, 480), number(4, 320));
        }
        _ => eprintln!("campaigns | missions | maps | picture, see the source"),
    }
}

fn list_campaigns(language: Language) {
    let begin = Instant::now();
    let list = campaigns::all(language);
    let time = begin.elapsed();
    for c in &list {
        let pack = c.pack.as_ref().map(|p| format!(" [{}]", p.show(language))).unwrap_or_default();
        println!(
            "{:18} {:2} {:9} {}{pack}  tribe {} missing {}",
            c.id,
            c.missions.len(),
            format!("{:?}", c.kind),
            c.title.show(language),
            c.tribe.as_deref().unwrap_or("-"),
            c.missing.len()
        );
        println!("    {}", c.story.as_ref().map(|s| s.show(language)).unwrap_or_default());
    }
    let missions: usize = list.iter().map(|c| c.missions.len()).sum();
    println!("{} campaigns, {missions} missions, {time:?}", list.len());
}

fn list_missions(id: &str, language: Language) {
    let list = campaigns::all(language);
    let Some(c) = list.iter().find(|c| c.id == id) else { return eprintln!("no campaign {id}") };
    let open = Progress::default().open_missions(c);
    let short = |t: &Option<wusel_catalog::Text>| {
        let text = t.as_ref().map(|t| t.show(language).replace('\n', "|")).unwrap_or("-".into());
        text.chars().take(110).collect::<String>()
    };
    for (m, open) in c.missions.iter().zip(open) {
        println!("{:9} {} ({}) open {open}", m.id, m.title.show(language), m.tribe.as_deref().unwrap_or("-"));
        println!("    map   {:?}\n    task  {}", m.map, short(&m.task));
        println!("    story {}\n    tips  {}", short(&m.story), short(&m.tips));
    }
}

fn list_maps(text: &str, cache: Option<&str>) {
    let mut list = MapList::start(Request { cache: cache.map(Into::into), ..Request::new(Language::English) });
    list.wait();
    let filter = Filter { text: text.into(), ..Filter::default() };
    for i in find(&list.maps, &filter, SortBy::Name, false) {
        let m = &list.maps[i];
        println!(
            "{} {:32} {:4}x{:<4} {:2} players {:?} {:?}{}{} {} {}",
            m.source,
            m.name.show(Language::English),
            m.width,
            m.height,
            m.players,
            m.size_class(),
            m.land,
            if m.single_player { " single" } else { "" },
            if m.coop { " coop" } else { "" },
            m.needs.as_deref().unwrap_or(""),
            m.author.as_deref().unwrap_or(""),
        );
    }
    for (path, why) in &list.broken {
        println!("cannot read {}: {why}", path.display());
    }
    println!("{:?}", list.stats);
}

fn picture(map: &str, png: &str, width: u32, height: u32) {
    let begin = Instant::now();
    let p = match preview(map.as_ref(), width, height) {
        Ok(p) => p,
        Err(e) => return eprintln!("{map}: {e}"),
    };
    println!("{map}: {:?}, starts {:?}", begin.elapsed(), p.starts);
    let file = std::fs::File::create(png).expect("the picture's file");
    let mut encoder = png::Encoder::new(std::io::BufWriter::new(file), p.width, p.height);
    encoder.set_color(png::ColorType::Rgba);
    let written = encoder.write_header().and_then(|mut w| w.write_image_data(&p.rgba));
    written.expect("writing the picture");
}
