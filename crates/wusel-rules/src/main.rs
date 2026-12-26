// SPDX-License-Identifier: GPL-3.0-or-later

//! Shows the numbers of the rules, and which change made them new ones.
//!
//! ```text
//! wusel-rules                    the numbers of this program
//! wusel-rules --json             the same for other programs
//! wusel-rules --stamps <oldest>  one per line, for services that are told what a release can play;
//!                                `oldest`: the oldest protocol it understands
//! wusel-rules <sources>          of another source tree
//! wusel-rules <old> <new>        what differs, and because of which files
//! ```

use std::path::Path;
use std::process::ExitCode;
use wusel_rules::read::{Part, read};
use wusel_rules::{NUMBERS, short, stamps};

fn title(tag: &str) -> &str {
    match tag {
        "s2" => "Settlers I and II",
        "s3" => "Settlers III",
        "s4" => "Settlers IV",
        "wl" => "Widelands",
        "mixed" => "several games in one match",
        "script" => "scripts of maps and modes",
        tag => tag,
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let done = match args[..] {
        [] => {
            NUMBERS.iter().for_each(|(tag, n)| println!("{tag} {n:016x}"));
            Ok(())
        }
        ["--json"] => {
            let all: Vec<String> = NUMBERS.iter().map(|(tag, n)| format!("\"{tag}\":\"{n:016x}\"")).collect();
            println!("{{{}}}", all.join(","));
            Ok(())
        }
        ["--stamps", oldest] => match oldest.parse() {
            Ok(n) if n > 0 => {
                stamps(n).iter().for_each(|s| println!("{s}"));
                Ok(())
            }
            _ => Err(format!("{oldest:?} is no protocol")),
        },
        [folder] => read(Path::new(folder)).map(|all| all.iter().for_each(|p| println!("{} {:016x}", p.tag, p.number()))),
        [old, new] => compare(old, new),
        _ => Err("usage: wusel-rules [--json | --stamps <oldest> | <sources> | <old sources> <new sources>]".into()),
    };
    match done {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}

/// As a text for people (Markdown).
fn compare(old: &str, new: &str) -> Result<(), String> {
    let (old, new) = (read(Path::new(old))?, read(Path::new(new))?);
    let mut any = false;
    for n in &new {
        let o = old.iter().find(|o| o.tag == n.tag);
        if o.is_some_and(|o| o.number() == n.number()) {
            continue;
        }
        any = true;
        let was = o.map_or("-".into(), |o| short(o.number()));
        println!("**The rules of {} changed** (`{}`: {was} → {}).", title(n.tag), n.tag, short(n.number()));
        println!("Whoever has an older release cannot play this together with the new one.\n");
        let files = o.map(|o| changed(o, n)).unwrap_or_default();
        files.iter().take(20).for_each(|f| println!("- `{f}`"));
        if files.len() > 20 {
            println!("- and {} more", files.len() - 20);
        }
        println!();
    }
    if !any {
        println!("The rules are the same as before: old and new releases can play together.");
    }
    Ok(())
}

fn changed<'a>(old: &'a Part, new: &'a Part) -> Vec<&'a str> {
    let there = |a: &'a Part, b: &'a Part| a.files.iter().filter(|(f, h)| b.files.get(*f) != Some(h)).map(|(f, _)| f.as_str());
    let mut all: Vec<&str> = there(new, old).chain(there(old, new)).collect();
    all.sort_unstable();
    all.dedup();
    all
}
