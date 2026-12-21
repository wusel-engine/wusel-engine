//! Wusel Engine with the Warpzone layer.

fn main() -> anyhow::Result<()> {
    wusel_engine::platform::install(Box::new(wusel_warpzone::Warpzone::new()));
    wusel_engine::run()
}
