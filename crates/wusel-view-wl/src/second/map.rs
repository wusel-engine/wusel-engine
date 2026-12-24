// SPDX-License-Identifier: GPL-3.0-or-later

//! Widelands' tribes on a map of Settlers II: its rules know the map as one of their own
//! ([`wusel_wl::from_s2`]). With the pictures of Settlers II the land looks as its maker saw it.

use std::collections::HashMap;
use wusel_formats_s2::content::MapPicture;
use wusel_formats_s2::map::{Layer, Map, Object};
use wusel_formats_s2::terrain::Landscape;
use wusel_formats_wl::model::{Data, ImmovableId, TerrainId};
use wusel_view_s2::look::NatureInfo;
use wusel_wl::from_s2;

/// What a map of Settlers II says about its looks.
#[derive(Clone, Debug)]
pub struct MapLook {
    pub landscape: Landscape,
    /// The ground below and to the right of each node, row by row.
    pub triangles: Vec<[u8; 2]>,
    /// What stood there at the beginning: number of the node, type and index in the file.
    pub objects: Vec<(usize, u8, u8)>,
}

impl MapLook {
    pub fn of(map: &Map) -> wusel_formats_s2::Result<Self> {
        let (width, height) = (map.header.width, map.header.height);
        let nodes = || (0..height).flat_map(|y| (0..width).map(move |x| (x, y)));
        let objects = nodes().enumerate().map(|(i, (x, y))| (i, map.at(Layer::ObjectType, x, y), map.at(Layer::ObjectIndex, x, y)));
        Ok(Self {
            landscape: map.landscape()?,
            triangles: nodes().map(|(x, y)| map.terrains(x, y).into()).collect(),
            objects: objects.filter(|(_, kind, _)| *kind != 0).collect(),
        })
    }
}

/// The same, made ready for the rules' data.
pub(super) struct Known {
    pub landscape: Landscape,
    triangles: Vec<[u8; 2]>,
    /// What the rules have for each number of a triangle.
    grounds: Vec<Option<TerrainId>>,
    objects: HashMap<usize, (Object, Option<ImmovableId>)>,
}

impl Known {
    pub fn new(map: MapLook, data: &Data) -> Self {
        let objects = map.objects.iter().filter_map(|(i, kind, index)| {
            let object = Object::read(*kind, *index)?;
            let ornament = matches!(object, Object::Decoration { .. }).then(|| from_s2::ornament(map.landscape, *index)).flatten();
            Some((*i, (object, ornament.and_then(|name| data.immovable(name)))))
        });
        Self {
            objects: objects.collect(),
            grounds: (0..=255).map(|id| data.terrain(from_s2::terrain(map.landscape, id))).collect(),
            landscape: map.landscape,
            triangles: map.triangles,
        }
    }

    /// The number of a triangle on the map, unless the rules have another ground there by now.
    /// `t`: 0 is the one on the right, 1 the one below, as in the rules.
    pub fn ground(&self, node: usize, t: usize, now: u16) -> Option<u8> {
        let id = self.triangles.get(node)?[1 - t];
        (self.grounds[usize::from(id)] == Some(TerrainId(now))).then_some(id)
    }

    /// The very stone, palm or ruin of the map. `nature` is what its kind looks like elsewhere.
    pub fn as_on_map(&self, node: usize, kind: ImmovableId, nature: Option<NatureInfo>) -> Option<NatureInfo> {
        let Some((object, ornament)) = self.objects.get(&node) else { return nature };
        match (object, nature) {
            (Object::Granite { kind, .. }, Some(NatureInfo::Granite { size, .. })) => Some(NatureInfo::Granite { kind: *kind, size }),
            // (the rules know one kind for both)
            (Object::Tree { kind: 5, .. }, Some(NatureInfo::Tree { kind: 4, phase })) => Some(NatureInfo::Tree { kind: 5, phase }),
            (Object::Decoration { picture, .. }, _) if *ornament == Some(kind) => Some(NatureInfo::Decoration(*picture)),
            _ => nature,
        }
    }

    /// Something that Widelands has nothing like: nothing stands there for its rules.
    pub fn only_there(&self, node: usize) -> Option<MapPicture> {
        match self.objects.get(&node)? {
            (Object::Decoration { picture, .. }, None) => Some(*picture),
            _ => None,
        }
    }
}
