// SPDX-License-Identifier: GPL-3.0-or-later

//! The machine and the settings, for a report: one thing in a line, nothing that names somebody.

use super::{crashed::Crash, private};
use std::sync::{Mutex, PoisonError};
use wusel_match::GameId;

/// `screen`: of the window, and the scale of the system.
pub fn text(((w, h), scale): ((u32, u32), f64), controllers: usize, crashed: Option<&Crash>) -> String {
    let (cores, memory) = (std::thread::available_parallelism().map_or(0, |n| n.get()), wusel_map::memory::here() * 2);
    let (now, most) = crate::memory::of_program();
    let mut out = String::new();
    let mut say = |name: &str, what: String| {
        if !what.is_empty() {
            out += &format!("{name}: {what}\n");
        }
    };
    let version = crashed.map_or(env!("CARGO_PKG_VERSION"), |c| c.version.as_str());
    say("version", version.into());
    if version != env!("CARGO_PKG_VERSION") {
        say("version now", env!("CARGO_PKG_VERSION").into());
    }
    say("system", format!("{} ({})", name(), crate::crash::platform()));
    say("processor", format!("{}, {cores} threads", processor()));
    say("memory", if memory > 0 { format!("{memory} MB") } else { String::new() });
    say("graphics", crate::crash::adapter());
    say("window", format!("{w}x{h}, scale {scale}"));
    say("language", crate::tr::language());
    say("controllers", controllers.to_string());
    if crate::touch::is_phone() {
        say("touch", "yes".into());
    }
    if crashed.is_none() && now > 0 {
        say("program", format!("{now} MB, at most {most} MB, runs for {} minutes", super::notes::minutes()));
    }
    private::clean(&out)
}

/// Where the maps, campaigns and graphics here come from, as the menu has found them.
static ADDONS: Mutex<Vec<String>> = Mutex::new(Vec::new());

pub fn set_addons(ids: Vec<String>) {
    *ADDONS.lock().unwrap_or_else(PoisonError::into_inner) = ids;
}

/// The preset with what is changed in it, and the games here.
pub fn setup() -> String {
    let addons = ADDONS.lock().unwrap_or_else(PoisonError::into_inner).clone();
    let mut out = crate::settings::report_summary() + "\n";
    let have: Vec<String> = [("s1", GameId::S1), ("s2", GameId::S2), ("s3", GameId::S3), ("s4", GameId::S4), ("wl", GameId::Wl)]
        .into_iter()
        .filter_map(|(tag, game)| {
            let folder = wusel_match::files::folder(game)?;
            let edition = crate::home::sources::edition(wusel_match::copies::look(game, folder).edition);
            Some(if edition.is_empty() { tag.into() } else { format!("{tag} ({edition})") })
        })
        .collect();
    out += &format!("games: {}\n", if have.is_empty() { "none".into() } else { have.join(", ") });
    if crate::hd::there().is_some() {
        out += &format!("HD graphics: {}\n", if crate::hd::on() { "on" } else { "off" });
    }
    if !addons.is_empty() {
        out += &format!("add-ons: {}\n", addons.join(", "));
    }
    private::clean(&out)
}

/// "Fedora Linux 43", "macOS 15.2", or nothing better than the kind of system.
fn name() -> String {
    let found = match std::env::consts::OS {
        "linux" => std::fs::read_to_string("/etc/os-release").ok().and_then(|t| os_release(&t)),
        "macos" => asked("sw_vers", &["-productVersion"]).map(|v| format!("macOS {v}")),
        _ => None,
    };
    found.unwrap_or_else(|| std::env::consts::OS.into())
}

fn os_release(text: &str) -> Option<String> {
    let name = text.lines().find_map(|l| l.strip_prefix("PRETTY_NAME="))?;
    Some(name.trim_matches('"').to_owned()).filter(|n| !n.is_empty())
}

fn processor() -> String {
    let found = match std::env::consts::OS {
        "linux" | "android" => std::fs::read_to_string("/proc/cpuinfo").ok().and_then(|t| cpuinfo(&t)),
        "windows" => std::env::var("PROCESSOR_IDENTIFIER").ok(),
        "macos" => asked("sysctl", &["-n", "machdep.cpu.brand_string"]),
        _ => None,
    };
    found.unwrap_or_else(|| std::env::consts::ARCH.into())
}

fn cpuinfo(text: &str) -> Option<String> {
    let of = |name: &str| text.lines().find_map(|l| Some(l.strip_prefix(name)?.trim_start().strip_prefix(':')?.trim().to_owned()));
    of("model name").or_else(|| of("Hardware")).filter(|n| !n.is_empty())
}

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn asked(program: &str, arguments: &[&str]) -> Option<String> {
    let out = std::process::Command::new(program).args(arguments).output().ok()?;
    Some(String::from_utf8_lossy(&out.stdout).trim().to_owned()).filter(|t| !t.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_linux_says() {
        assert_eq!(os_release("NAME=\"A Linux\"\nPRETTY_NAME=\"A Linux 12 (Tree)\"\n").as_deref(), Some("A Linux 12 (Tree)"));
        assert_eq!(cpuinfo("processor\t: 0\nmodel name\t: A Processor 4 @ 2 GHz\nmodel\t: 5\n").as_deref(), Some("A Processor 4 @ 2 GHz"));
        assert_eq!(cpuinfo("processor\t: 0\nBogoMIPS\t: 38.4\n"), None);
    }

    /// Every line of it says what it is, and none of them says who.
    #[test]
    fn the_machine_without_its_owner() {
        let t = text(((1920, 1080), 1.25), 2, None);
        assert!(["version: ", "system: ", "processor: ", "window: 1920x1080, scale 1.25", "language: ", "controllers: 2"].iter().all(|s| t.contains(s)), "{t}");
        assert!(t.lines().all(|l| l.contains(": ")), "{t}");
        for name in ["HOME", "HOSTNAME"].iter().filter_map(|k| std::env::var(k).ok()).filter(|n| n.len() > 3) {
            assert!(!t.contains(&name) && !setup().contains(&name));
        }
    }
}
