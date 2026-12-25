//! Crash reports of the Warpzone build: posted to the Warpzone server's
//! feedback API (`POST /api/v1/feedback`, kind `crash`, no account needed),
//! where the game's maintainers read them (`wz feedback wusel-engine`).
//! The engine asks only when the player left crash reports on.
//!
//! What people write themselves (`wusel_engine::report`) goes the same way, with their account if
//! the server knows it, so that an answer finds them.

use std::time::Duration;
use warpzone_core::accounts::Accounts;
use warpzone_core::api::Api;
use wusel_engine::platform::CrashReport;
use wusel_engine::report::post::post;
use wusel_engine::report::{Letter, Receipt, Refused};

/// Post `r` (true: taken, the engine sends nothing itself).
pub fn report(r: &CrashReport) -> bool {
    let version = env!("CARGO_PKG_VERSION");
    // the server keeps one line of title and 16 KiB of detail
    let title: String = r.title.lines().next().unwrap_or("crash").chars().take(150).collect();
    let mut detail = format!("{}\n\nsignature: {}", r.body, r.signature);
    if detail.len() > 16000 {
        let mut cut = 16000;
        while !detail.is_char_boundary(cut) {
            cut -= 1;
        }
        detail.truncate(cut);
    }
    let body = serde_json::json!({
        "game": crate::wz::GAME_ID,
        "kind": "crash",
        "title": title,
        "detail": detail,
        "version": version,
        "client": format!("wusel-engine-wz {version} ({})", platform()),
    })
    .to_string();
    let url = format!("{}{}/feedback", warpzone_core::server_url(), warpzone_protocol::API_PREFIX);
    // never block the player for long: two seconds at most
    let t = std::thread::spawn(move || {
        let agent: ureq::Agent = ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(2))).build().into();
        let _ = agent.post(&url).header("content-type", "application/json").send(body);
    });
    let deadline = std::time::Instant::now() + Duration::from_secs(2);
    while !t.is_finished() && std::time::Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(20));
    }
    true
}

/// Post what somebody wrote, and wait for the answer.
pub fn send(letter: &Letter) -> Result<Receipt, Refused> {
    let server = warpzone_core::server_url();
    // (nobody has to have an account: without one it goes without a name)
    let token = Accounts::open().identity(&crate::accounts::current()).ok().and_then(|who| Api::new(&server, who).login().ok()).map(|l| l.token);
    post(&format!("{server}{}", warpzone_protocol::API_PREFIX), token.as_deref(), letter)
}

/// OS and CPU; on Android also the device model and Android version.
fn platform() -> String {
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
        return format!(
            "{base}, {} {}, Android {}",
            prop("ro.product.manufacturer"),
            prop("ro.product.model"),
            prop("ro.build.version.release")
        );
    }
    base
}
