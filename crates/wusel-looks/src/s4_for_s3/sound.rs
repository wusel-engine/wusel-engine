// SPDX-License-Identifier: GPL-3.0-or-later

//! What is to be heard of somebody's work: Settlers IV says in one of its lists which sound goes
//! with which picture of an animation.

use super::settler::{rounds, work_of};
use super::{S4Look, direction, table};
use crate::s4::number;
use std::collections::BTreeMap;
use std::path::Path;
use wusel_formats::defines::SETTLER_JOB_PARTS_ANIMATIONS as ANIMATIONS;
use wusel_formats::gamedata::Names;
use wusel_formats::install;
use wusel_formats::sound::{JobSound, parse_job_sounds};
use wusel_view_s3::look::SettlerInfo;

/// The sounds of all animations, by their numbers.
#[derive(Default)]
pub(super) struct Sounds(BTreeMap<i32, JobSound>);

impl Sounds {
    /// Nothing is heard if the list is missing.
    pub(super) fn open(root: &Path) -> Self {
        let path = install::resolve(&root.join("GameData/jobSoundList.xml"));
        let Ok(text) = std::fs::read(path) else { return Self::default() };
        match parse_job_sounds(&String::from_utf8_lossy(&text), &Names::default()) {
            Ok(list) => Self(list.into_iter().map(|j| (j.job_part, j)).collect()),
            Err(error) => {
                log::warn!("sounds of Settlers IV: {error}");
                Self::default()
            }
        }
    }
}

impl S4Look {
    /// After which part of the action, and the number of the sound.
    pub(super) fn work_sound(&self, what: &SettlerInfo) -> Option<(f32, u16)> {
        let work = work_of(what.kind, what.action, what.good)?;
        let table::Found { name, tribe, .. } = table::settler(what.kind, self.tribe);
        let dir = direction(what.direction);
        let name = |n: &&str| format!("{name}_{n}");
        let (job, frames) = work.names.iter().map(name).find_map(|n| {
            Some((number(ANIMATIONS, &n)?, self.animation(tribe, &n, dir)?))
        })?;
        let sound = self.source.sounds.0.get(&(job as i32))?;
        let part = sound.frame.max(0) as f32 / frames.count as f32;
        Some(((part / rounds(&work, frames.count)).min(0.95), sound.sound as u16))
    }
}
