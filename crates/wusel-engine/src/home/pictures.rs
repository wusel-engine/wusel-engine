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

pub struct Pictures {
    ask: Sender<(Pic, PathBuf)>,
    made: Receiver<(Pic, Image)>,
}

impl Default for Pictures {
    fn default() -> Self {
        let (ask, asked) = channel::<(Pic, PathBuf)>();
        let (send, made) = channel();
        let thread = std::thread::Builder::new().name("pictures".into()).spawn(move || {
            let mut waiting: Vec<(Pic, PathBuf)> = Vec::new();
            while let Some(next) = waiting.pop().or_else(|| asked.recv().ok()) {
                waiting.push(next);
                // what somebody looks at now was asked for last
                waiting.extend(asked.try_iter());
                let Some((pic, path)) = waiting.pop() else { continue };
                if let Some(image) = map(&path)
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

fn map(path: &Path) -> Option<Image> {
    if path.extension().is_some_and(|e| e == wusel_map::file::EXTENSION) {
        return super::bench::picture(path);
    }
    match wusel_catalog::preview(path, MAP.0, MAP.1) {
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
            let _ = self.ask.send((pic, path.to_owned()));
        }
    }

    pub fn take(&self) -> impl Iterator<Item = (Pic, Image)> + '_ {
        self.made.try_iter()
    }
}
