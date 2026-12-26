// SPDX-License-Identifier: GPL-3.0-or-later

//! Several cores for one match: [`pool`], and lists that cost little to copy for another thread:
//! [`pieces`]. The hash that tells whether two machines have the same match: [`fnv`].

pub mod fnv;
pub mod pieces;
pub mod pool;
