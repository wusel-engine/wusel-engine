//! Wusel Engine with the Warpzone layer.

// (as in the engine's own: no console)
#![cfg_attr(all(windows, not(test)), windows_subsystem = "windows")]

fn main() -> anyhow::Result<()> {
    wusel_engine::platform::install(Box::new(wusel_warpzone::Warpzone::new()));
    wusel_engine::run()
}
