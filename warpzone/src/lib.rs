//! The Warpzone layer of Wusel Engine (https://warpzone.gg): the engine's `Platform`
//! filled with Warpzone — rooms over the Warpzone server, accounts, friends,
//! achievements, cloud saves, warp mode and the warp menu, seamless game
//! switching, the launcher's arguments and players, the kit's replays and
//! spectators, crash reports to Warpzone's feedback API.

#[macro_use]
extern crate wusel_engine;

/// Text of the Warpzone kit's own catalogs (`wz-…`), in the engine's language.
macro_rules! ktr {
    ($key:expr) => {{
        warpzone_kit::i18n::set_language(&wusel_engine::tr::language());
        warpzone_kit::i18n::text($key)
    }};
    ($key:expr, $($name:ident = $value:expr),+ $(,)?) => {{
        warpzone_kit::i18n::set_language(&wusel_engine::tr::language());
        warpzone_kit::i18n::format($key, &[$((stringify!($name), warpzone_kit::i18n::Arg::from($value))),+])
    }};
}

#[cfg(target_os = "android")]
pub mod android;
pub mod account_row;
pub mod accounts;
pub mod achievements;
pub mod cloud;
pub mod friends;
pub mod crash;
pub mod i18n;
pub mod settings_common;
pub mod intent;
pub mod launcher_players;
pub mod net;
pub mod online_warp;
pub mod platform;
pub mod relaunch;
pub mod replay_kit;
pub mod warp;
pub mod warpmenu;
pub mod wz;
pub mod wzlib;

pub use platform::Warpzone;
