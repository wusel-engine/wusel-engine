// SPDX-License-Identifier: GPL-3.0-or-later

//! The start menu, for an AppImage: one file that nobody installs. The first start asks for it,
//! the options have it afterwards. Its value is not in the settings: it is what the menu has.

use crate::settings;
use std::path::PathBuf;
use std::sync::{Mutex, PoisonError};
use wusel_formats::home;

/// What was said at the first start, before it is over.
static SAID: Mutex<Option<bool>> = Mutex::new(None);

/// Whether there is something to choose: not if a program that looks after AppImages has made an
/// entry already, or a version that is installed has it.
pub fn offered() -> bool {
    file().is_some_and(|f| known(&f) != Some(false))
}

pub fn is_on() -> bool {
    let Some(file) = file() else { return false };
    let is = known(&file) == Some(true);
    if settings::first_launch_done() {
        return is;
    }
    // (who keeps everything beside the program wants nothing of it elsewhere)
    SAID.lock().unwrap_or_else(PoisonError::into_inner).unwrap_or(is || !home::is_portable())
}

pub fn set(on: bool) {
    if !settings::first_launch_done() {
        *SAID.lock().unwrap_or_else(PoisonError::into_inner) = Some(on);
    } else if on != is_on() {
        apply(on);
    }
}

/// The first start is almost over.
pub fn settle() {
    if offered() {
        apply(is_on());
    }
}

/// The AppImage that is running, unless it belongs to a launcher.
fn file() -> Option<PathBuf> {
    home::image().filter(|_| !crate::platform::get().manages_updates())
}

/// At every start: somebody may have moved the file.
#[cfg(target_os = "linux")]
pub fn refresh() {
    file().into_iter().for_each(|f| wusel_setup::image::refresh(&f));
}

#[cfg(target_os = "linux")]
fn apply(on: bool) {
    use wusel_setup::image;
    let Some(file) = file() else { return };
    let done = if on { image::put(&file) } else { image::take(&file) };
    match done {
        Ok(()) => log::info!("the start menu: {on}"),
        Err(e) => log::warn!("the start menu: {e}"),
    }
}

/// `None`: no entry; `Some(true)`: ours; `Some(false)`: somebody else's.
#[cfg(target_os = "linux")]
fn known(file: &std::path::Path) -> Option<bool> {
    use wusel_setup::image::Known;
    match wusel_setup::image::known(file) {
        Known::No => None,
        Known::Ours => Some(true),
        Known::Others => Some(false),
    }
}

#[cfg(not(target_os = "linux"))]
pub fn refresh() {}

#[cfg(not(target_os = "linux"))]
fn apply(_: bool) {}

#[cfg(not(target_os = "linux"))]
fn known(_: &std::path::Path) -> Option<bool> {
    None
}
