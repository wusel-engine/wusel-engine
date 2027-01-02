//! Multiplayer: host-relayed lockstep on top of a datagram transport
//! (plain UDP for LAN and direct-address games, or a platform's link;
//! an in-memory loopback in tests).
//!
//! * The host is the only authority on *when* commands run: everybody sends
//!   commands to the host, the host puts them into the bundle of tick
//!   `now + delay` and broadcasts bundles reliably. Every peer runs tick T
//!   once it holds bundle T, so all peers apply identical input. How long
//!   the delay is: [`reaction`].
//! * Desync recovery instead of game over: guests report state hashes; on a
//!   mismatch the host streams a compressed snapshot and the guest resumes
//!   from it. Late joiners and reconnects use the same path.

pub mod again;
pub mod keys;
pub mod loading;
pub mod lobby;
pub mod lockstep;
pub mod msg;
pub mod reaction;
pub mod release;
pub mod secret;
pub mod show;
pub mod slow;
pub mod transport;
pub mod udp;
