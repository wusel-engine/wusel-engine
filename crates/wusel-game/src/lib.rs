//! The game simulation: deterministic, integer-only, no rendering.
//! The rules of the original game.

pub mod agreed;
pub mod ai;
pub mod animals;
pub mod axe;
pub mod barracks;
pub mod beat;
pub mod build;
pub mod combat;
pub mod crops;
pub mod dark;
pub mod eco;
pub mod entity;
pub mod ferry;
pub mod expected;
mod flight;
pub mod fog;
pub mod folk;
pub mod forbidden;
pub mod foundation;
pub mod game;
pub mod gift;
pub mod grid;
mod ground;
pub mod guests;
pub mod habits;
pub mod happened;
pub mod haul;
pub mod granite;
pub mod idle;
pub mod ids;
pub mod job;
pub mod magic;
mod mended;
pub mod military;
pub mod nature;
pub mod notices;
pub mod numbers;
pub mod orders;
pub mod path;
pub mod production;
pub mod rest;
pub mod rng;
pub mod randmap;
pub mod rules;
pub mod sandbox;
pub mod sched;
pub mod save_layout;
pub mod script;
pub mod script_api;
pub mod screen;
pub mod scripted;
pub mod shore;
pub mod specialists;
pub mod spells;
pub mod squad;
pub mod start_goods;
pub mod starts;
pub mod storage;
pub mod strongest;
pub mod tally;
pub mod targets;
pub mod territory;
pub mod tiling;
pub mod tower;
pub mod trade;
pub mod vehicle;
pub mod walk;
pub mod wall;
pub mod workshop;
pub mod world;

/// The most players (tribes, not people) a match can have: as many as a byte
/// can tell apart, there is no limit of the rules. The original has eight; its
/// maps and interface still do.
pub const MAX_PLAYERS: usize = wusel_players::MOST;

/// Version of the serialized game state (savegames, network snapshots).
/// The state is stored with bincode, which has no field names, so every
/// layout is kept as a schema (`layouts/`, `save_layout.rs`) and older
/// saves are converted on loading. Raise this with every change to a
/// serialized type (`tests/save_format.rs` fails until you do). A savegame
/// of any released version must load in every later one.
/// 0 = written without a version (up to 0.2.22), 2 = from 0.2.17.
pub const SAVE_FORMAT: u32 = 21;
