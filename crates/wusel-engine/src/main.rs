//! The game client's executable.

// (Windows opens a console for every program that does not say this: `console.rs`)
#![cfg_attr(all(windows, not(test)), windows_subsystem = "windows")]

fn main() -> anyhow::Result<()> {
    wusel_engine::run()
}
