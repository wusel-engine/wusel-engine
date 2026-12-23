// SPDX-License-Identifier: GPL-3.0-or-later

//! The pictures the pages ask for, made on a thread of their own: people
//! scroll through hundreds of maps.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};
use wusel_catalog::Campaign;
use wusel_input::draw::Image;
use wusel_menu::world::Picture;
use wusel_ui::draw::Pic;

/// Pixels of a map's preview, at most.
const MAP: (u32, u32) = (640, 480);

/// Pixels of a land to point at.
const LAND: u32 = 1024;

#[derive(Clone, Copy)]
enum What {
    Preview,
    /// All of it and no more, to point at.
    Whole,
}

pub struct Pictures {
    ask: Sender<(Pic, PathBuf, What)>,
    made: Receiver<(Pic, Image)>,
}

impl Default for Pictures {
    fn default() -> Self {
        let (ask, asked) = channel::<(Pic, PathBuf, What)>();
        let (send, made) = channel();
        let thread = std::thread::Builder::new().name("pictures".into()).spawn(move || {
            let mut waiting: Vec<(Pic, PathBuf, What)> = Vec::new();
            while let Some(next) = waiting.pop().or_else(|| asked.recv().ok()) {
                waiting.push(next);
                // what somebody looks at now was asked for last
                waiting.extend(asked.try_iter());
                let Some((pic, path, what)) = waiting.pop() else { continue };
                if let Some(image) = map(&path, what)
                    && send.send((pic, image)).is_err()
                {
                    return;
                }
            }
        });
        if let Err(e) = thread {
            log::error!("no thread for pictures: {e}");
        }
        Self { ask, made }
    }
}

fn map(path: &Path, what: What) -> Option<Image> {
    let own = path.extension().is_some_and(|e| e == wusel_map::file::EXTENSION);
    if own && matches!(what, What::Preview) {
        return super::bench::picture(path);
    }
    let made = match what {
        What::Preview => wusel_catalog::preview(path, MAP.0, MAP.1),
        What::Whole => wusel_catalog::whole(path, LAND),
    };
    match made {
        Ok(p) => Some(Image { w: p.width, h: p.height, rgba: p.rgba }),
        Err(e) => {
            log::info!("no picture of {}: {e}", path.display());
            None
        }
    }
}

impl Pictures {
    /// Ask for a picture. What cannot be drawn stays the skin's empty frame.
    pub fn want(&self, pic: Pic, what: &Picture, campaigns: &[Campaign]) {
        let mission = |campaign: &str, mission: Option<&str>| {
            let c = campaigns.iter().find(|c| c.id == campaign)?;
            match mission {
                Some(id) => c.mission(id)?.path(),
                None => c.missions.iter().find_map(|m| m.path()),
            }
        };
        let path = match what {
            Picture::Map(path) => Some(path.as_path()),
            Picture::Campaign(c) => mission(c, None),
            Picture::Mission(c, m) => mission(c, Some(m)),
            _ => None,
        };
        if let Some(path) = path {
            let _ = self.ask.send((pic, path.to_owned(), What::Preview));
        }
    }

    /// The land of a map as it is pointed at.
    pub fn want_land(&self, pic: Pic, path: &Path) {
        let _ = self.ask.send((pic, path.to_owned(), What::Whole));
    }

    pub fn take(&self) -> impl Iterator<Item = (Pic, Image)> + '_ {
        self.made.try_iter()
    }
}
