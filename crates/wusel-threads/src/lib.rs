// SPDX-License-Identifier: GPL-3.0-or-later

//! Several cores for one match: [`pool`], and lists that cost little to copy for another thread:
//! [`pieces`].

pub mod pieces;
pub mod pool;
