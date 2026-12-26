//! Crash reports: a crash (a panic, a program that falls over ([`crate::fallen`]), or a failure to start) is sent once,
//! fire-and-forget, so it can be fixed. Players can switch this off in the
//! settings (`crash_reports`); a build can leave it out entirely
//! (`WUSEL_CRASH_URL` empty at compile time), and a platform can take the
//! reports itself (`Platform::report_crash`). Only released versions report:
//! a build with the version of `Cargo.toml`, whose last number is 0, prints
//! the crash and that is all.
//!
//! What a report holds: the engine version, the operating system and
//! processor type, the graphics adapter's name, the settings preset and
//! the options changed from it, the panic message and where it happened,
//! and a backtrace with every file path cut down to the engine's or the
//! library's own part. Never the player's name, user or host name, home
//! folder, game folder, IP addresses or anything from the game files.
//!
//! The reports go to a public ntfy.sh topic (anybody can read it, so they
//! must be clean when they leave); a job of the project collects them into
//! issues.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::time::Duration;

/// Where reports go. The build can set another URL, or none (empty).
const URL: &str = match option_env!("WUSEL_CRASH_URL") {
    Some(u) => u,
    None => "https://ntfy.sh/wusel-engine-crashes-66ed31e244081bd1",
};
/// ntfy keeps messages up to 4096 bytes.
const MAX_BODY: usize = 3900;

/// The graphics adapter's name (set when the GPU is opened).
static ADAPTER: Mutex<String> = Mutex::new(String::new());

pub fn set_adapter(name: &str) {
    *ADAPTER.lock().unwrap() = name.to_string();
}

/// The graphics card with its interface and driver.
pub fn adapter() -> String {
    ADAPTER.lock().map_or(String::new(), |a| a.clone())
}

pub fn install() {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        previous(info);
        PANICKED.store(true, Relaxed);
        let msg = info
            .payload()
            .downcast_ref::<&str>()
            .map(|s| s.to_string())
            .or_else(|| info.payload().downcast_ref::<String>().cloned())
            .unwrap_or_else(|| "panic".into());
        let at = info.location().map(|l| format!("{}:{}", short_path(l.file()), l.line())).unwrap_or_default();
        let thread = std::thread::current().name().unwrap_or("?").to_string();
        let bt = std::backtrace::Backtrace::force_capture().to_string();
        let frames = frames(&bt);
        crate::report::crashed::write(&clean(&format!("panic in thread '{thread}' at {at}: {msg}\n{}", frames.join("\n"))));
        let signature = format!("{at} {}", frames.iter().take(3).cloned().collect::<Vec<_>>().join(" < "));
        send(
            &format!("crashed: {}", msg.lines().next().unwrap_or("")),
            &format!("panic in thread '{thread}' at {at}:\n{msg}\n\nbacktrace:\n{}", frames.join("\n")),
            &signature,
        );
    }));
    crate::fallen::watch(|what| {
        // (an abort is what a panic ends in, where nobody can catch it)
        if PANICKED.load(Relaxed) && what.starts_with("abort") {
            return;
        }
        crate::report::crashed::write(what);
        send(&format!("crashed: {what}"), what, what);
    });
}

/// There was a panic, and it is told.
static PANICKED: AtomicBool = AtomicBool::new(false);

/// Report a fault that is not a panic (the game could not start).
pub fn report(what: &str, detail: &str) {
    send(what, detail, what);
}

/// The release job counts the commits into the last number.
const RELEASED: bool = !matches!(env!("CARGO_PKG_VERSION_PATCH").as_bytes(), b"0");

fn send(what: &str, detail: &str, signature: &str) {
    if !RELEASED {
        return;
    }
    let version = env!("CARGO_PKG_VERSION");
    let report = crate::platform::CrashReport {
        title: clean(&format!("Wusel Engine {version} {what}")),
        body: clean(detail),
        signature: clean(signature),
    };
    if !is_ours(&report, crate::settings::crash_reports_on(), crate::platform::get()) || URL.is_empty() {
        return;
    }
    let body = serde_json::json!({
        "version": version,
        "platform": platform(),
        "gpu": clean(&adapter()),
        "settings": crate::settings::report_summary(),
        "signature": report.signature,
        "title": report.title,
        "detail": report.body,
    });
    let mut text = body.to_string();
    if text.len() > MAX_BODY {
        // the backtrace's tail goes first
        let mut b = body;
        let d = b["detail"].as_str().unwrap_or("").to_string();
        let cut = d.len().saturating_sub(text.len() - MAX_BODY + 20);
        let mut end = cut.min(d.len());
        while !d.is_char_boundary(end) {
            end -= 1;
        }
        b["detail"] = format!("{}…", &d[..end]).into();
        text = b.to_string();
    }
    let title = report.title.chars().take(200).collect::<String>();
    // never keep the player waiting long: two seconds at most
    let t = std::thread::spawn(move || {
        let agent: ureq::Agent = ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(2))).build().into();
        let _ = agent.post(URL).header("Title", &title).header("Tags", "crash").send(text);
    });
    let deadline = std::time::Instant::now() + Duration::from_secs(2);
    while !t.is_finished() && std::time::Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// Whether the engine sends it itself. Nobody does if the player wants none (`allowed`), and the
/// platform does not even hear of it then.
fn is_ours(report: &crate::platform::CrashReport, allowed: bool, platform: &dyn crate::platform::Platform) -> bool {
    allowed && !platform.report_crash(report)
}

/// OS and processor; on Android also the Android version.
pub fn platform() -> String {
    let base = format!("{}-{}", std::env::consts::OS, std::env::consts::ARCH);
    if cfg!(target_os = "android") {
        let prop = |k: &str| {
            std::process::Command::new("getprop")
                .arg(k)
                .output()
                .ok()
                .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
                .unwrap_or_default()
        };
        return format!("{base}, Android {}", prop("ro.build.version.release"));
    }
    base
}

/// A source path cut to its own part: `crates/…` of the engine, the
/// library's `name-1.2.3/src/…` or the standard library's `library/…`;
/// anything else to its file name.
pub fn short_path(p: &str) -> String {
    let p = p.replace('\\', "/");
    if let Some(i) = p.find("crates/wusel-") {
        return p[i..].to_string();
    }
    if let Some(i) = p.find("/library/") {
        return p[i + 1..].to_string();
    }
    for marker in ["/registry/src/", "/git/checkouts/"] {
        if let Some(i) = p.find(marker) {
            let rest = &p[i + marker.len()..];
            // skip the index directory (`index.crates.io-…/`)
            return rest.split_once('/').map_or(rest, |(_, r)| r).to_string();
        }
    }
    if !p.starts_with('/') && !p.contains(":/") {
        return p;
    }
    p.rsplit('/').next().unwrap_or("").to_string()
}

/// The backtrace's frames as `function (file:line)`, paths shortened,
/// without the panic machinery's own frames.
fn frames(bt: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for line in bt.lines() {
        let l = line.trim();
        if let Some(at) = l.strip_prefix("at ") {
            let (file, pos) = at.rsplit_once(':').and_then(|(f, c)| f.rsplit_once(':').map(|(f, l)| (f, format!("{l}:{c}")))).unwrap_or((at, String::new()));
            if let Some(last) = out.last_mut() {
                last.push_str(&format!(" ({}:{pos})", short_path(file)));
            }
        } else if let Some((_, f)) = l.split_once(": ") {
            if l.split_once(':').is_some_and(|(n, _)| n.trim().parse::<u32>().is_ok()) {
                out.push(f.to_string());
            }
        }
    }
    let skip = ["std::panicking", "core::panicking", "std::backtrace", "std::panic", "crash::install", "rust_begin_unwind", "__rust"];
    out.into_iter().filter(|f| !skip.iter().any(|s| f.contains(s))).take(40).collect()
}

/// Text without anything that could name the player or their machine:
/// the home folder, user and host name, the game folder, IP addresses.
pub fn clean(s: &str) -> String {
    // any other absolute path: only its file name
    let out: String = without_own(s)
        .split_inclusive(|c: char| c.is_whitespace() || c == '\'' || c == '"' || c == '(' || c == ')')
        .map(|w| {
            let t = w.trim_end_matches(|c: char| c.is_whitespace() || c == '\'' || c == '"' || c == '(' || c == ')');
            let tail = &w[t.len()..];
            let abs = t.starts_with('/') && t[1..].contains('/') || t.get(1..3) == Some(":/");
            if abs { format!("{}{tail}", short_path(t)) } else { w.to_string() }
        })
        .collect();
    scrub_ips(&out)
}

/// Without the folders, names and machine that are known here; every "\" is a "/".
pub(crate) fn without_own(s: &str) -> String {
    let mut out = s.replace('\\', "/");
    let mut secrets: Vec<String> = Vec::new();
    for k in ["HOME", "USERPROFILE", "APPDATA", "LOCALAPPDATA", "XDG_DATA_HOME", "TMPDIR", "TEMP"] {
        if let Some(v) = std::env::var_os(k) {
            secrets.push(v.to_string_lossy().replace('\\', "/"));
        }
    }
    if let Some(d) = wusel_formats::install::find() {
        secrets.push(d.to_string_lossy().replace('\\', "/"));
    }
    secrets.push(crate::paths::user_dir().to_string_lossy().replace('\\', "/"));
    secrets.sort_by_key(|s| std::cmp::Reverse(s.len()));
    for s in secrets.iter().filter(|s| s.len() > 3) {
        out = out.replace(s.as_str(), "<dir>");
    }
    for k in ["USER", "USERNAME", "LOGNAME", "HOSTNAME", "COMPUTERNAME", "WUSEL_NAME"] {
        if let Ok(v) = std::env::var(k) {
            if v.len() >= 3 {
                out = out.replace(&v, "<name>");
            }
        }
    }
    let name = crate::settings::player_name();
    if name.len() >= 3 {
        out = out.replace(&name, "<name>");
    }
    out
}

/// IPv4 addresses (`a.b.c.d`) become `<ip>`.
fn scrub_ips(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = String::with_capacity(s.len());
    let mut i = 0;
    while i < b.len() {
        let start_ok = i == 0 || !(b[i - 1].is_ascii_alphanumeric() || b[i - 1] == b'.');
        if start_ok && b[i].is_ascii_digit() {
            // four groups of 1–3 digits separated by dots
            let mut j = i;
            let mut groups = 0;
            loop {
                let g = j;
                while j < b.len() && b[j].is_ascii_digit() && j - g < 3 {
                    j += 1;
                }
                if j == g {
                    break;
                }
                groups += 1;
                if groups == 4 || j >= b.len() || b[j] != b'.' {
                    break;
                }
                j += 1;
            }
            let end_ok = j >= b.len() || !(b[j].is_ascii_alphanumeric());
            if groups == 4 && end_ok {
                out.push_str("<ip>");
                i = j;
                continue;
            }
        }
        let ch = s[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_are_cut() {
        assert_eq!(short_path("/home/someone/src/wusel/crates/wusel-game/src/x.rs"), "crates/wusel-game/src/x.rs");
        assert_eq!(short_path("C:\\Users\\someone\\.cargo\\registry\\src\\index.crates.io-abc\\wgpu-30.0.1\\src\\lib.rs"), "wgpu-30.0.1/src/lib.rs");
        assert_eq!(short_path("/rustc/abcdef/library/core/src/panicking.rs"), "library/core/src/panicking.rs");
        assert_eq!(short_path("/opt/thing/secret/x.rs"), "x.rs");
        assert_eq!(short_path("src/main.rs"), "src/main.rs");
    }

    #[test]
    fn text_is_cleaned() {
        let c = clean("could not open /mnt/games/Settlers/Map/x.map from 192.168.1.20:47625, not 1.2.3");
        assert!(!c.contains("/mnt/games"), "{c}");
        assert!(c.contains("x.map"), "{c}");
        assert!(c.contains("<ip>:47625"), "{c}");
        assert!(c.contains("1.2.3"), "{c}");
        if let Ok(h) = std::env::var("HOME") {
            assert!(!clean(&format!("{h}/a/b.txt")).contains(&h));
        }
    }

    /// With the option off no report leaves, whoever would send it.
    #[test]
    fn who_sends_it() {
        use crate::platform::{CrashReport, Platform};
        use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
        struct Counts(AtomicU32, bool);
        impl Platform for Counts {
            fn report_crash(&self, _: &CrashReport) -> bool {
                self.0.fetch_add(1, Relaxed);
                self.1
            }
        }
        let report = CrashReport { title: String::new(), body: String::new(), signature: String::new() };
        let (takes, leaves) = (Counts(AtomicU32::new(0), true), Counts(AtomicU32::new(0), false));
        for p in [&takes, &leaves] {
            assert!(!is_ours(&report, false, p));
            assert_eq!(p.0.load(Relaxed), 0, "nobody hears of it");
        }
        assert!(!is_ours(&report, true, &takes) && is_ours(&report, true, &leaves));
        assert_eq!((takes.0.load(Relaxed), leaves.0.load(Relaxed)), (1, 1));
    }

    #[test]
    fn frames_from_a_backtrace() {
        let bt = "   0: std::backtrace::Backtrace::create\n             at /rustc/x/library/std/src/backtrace.rs:331:13\n   1: wusel_game::path::step\n             at /home/x/w/crates/wusel-game/src/path.rs:10:5\n";
        assert_eq!(frames(bt), vec!["wusel_game::path::step (crates/wusel-game/src/path.rs:10:5)"]);
    }
}
