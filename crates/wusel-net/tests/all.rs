// SPDX-License-Identifier: GPL-3.0-or-later

//! The test files of this crate as one program: building it once takes much less than one program for
//! each. A new file needs a line here. `cargo test -p wusel-net --test all crowd::` runs one of them.

mod crowd;
mod loading;
mod loopback;
mod mixed;
mod numbers;
mod other_games;
mod past;
mod random;
mod releases;
mod show;
mod starts;
mod state;
mod udp;
mod wl_on_s2;
