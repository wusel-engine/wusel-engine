//! The Warpzone common settings ("for all games", set in the launcher:
//! display mode, resolution, vsync, volumes, language).

/// The common settings (defaults when the launcher never wrote them).
pub fn common() -> &'static warpzone_kit::settings::CommonSettings {
    static W: std::sync::OnceLock<warpzone_kit::settings::CommonSettings> = std::sync::OnceLock::new();
    W.get_or_init(warpzone_kit::settings::common)
}

/// The launcher wrote them (its volumes and language then count).
pub fn written() -> bool {
    static E: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *E.get_or_init(|| warpzone_kit::settings::path().is_file())
}
