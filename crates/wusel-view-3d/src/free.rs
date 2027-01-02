// SPDX-License-Identifier: GPL-3.0-or-later

//! Our own files, which are free for everybody: pictures of grounds, and models of what grows, lies and runs
//! about.

use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};

use anyhow::{Context, Result};
use wusel_model::{Clip, Model, Picture, glb};

use crate::set::{Body, Found, Move, On, Rig, Set, Thing};
use crate::terms::{Doing, Ware, Who};

type Read = dyn Fn(&str) -> Option<Vec<u8>> + Send + Sync;

/// Where they are: in a folder, or in a program itself.
#[derive(Clone)]
pub struct Files(Arc<Read>);

impl Files {
    /// `read` gets a name such as `things/oak.glb`.
    pub fn new(read: impl Fn(&str) -> Option<Vec<u8>> + Send + Sync + 'static) -> Files {
        Files(Arc::new(read))
    }

    pub fn folder(folder: impl AsRef<Path>) -> Files {
        let folder = folder.as_ref().to_owned();
        Files::new(move |name| std::fs::read(folder.join(name)).ok())
    }

    pub fn read(&self, name: &str) -> Option<Vec<u8>> {
        (self.0)(name)
    }

    /// `name` without what kind of file it is.
    pub fn picture(&self, name: &str) -> Result<Picture> {
        let file = ["webp", "png"].iter().find_map(|kind| self.read(&format!("{name}.{kind}")));
        Picture::read(&file.with_context(|| format!("no {name}"))?).with_context(|| name.to_owned())
    }
}

/// What the bone is called on which an animal carries something.
const LOAD: &str = "load";

type Animal = Arc<(Model, Vec<Clip>)>;

/// Trees, bushes, rocks, flowers, mushrooms …: whatever is called [`Thing::Named`]. Animals, each in a file
/// `beasts/<its name>.glb` with the movements `stand`, `walk` and `die`; machines in `machines/<its name>.glb`,
/// some of which `shoot`. What geologists put up who found sulfur or gems: `things/sign-gems-1.glb` to 3. And wares, `wares/<its name>.glb`, as they are carried; if one is another way on a pile, that
/// is `wares/<its name>-piled.glb`.
pub struct Free {
    files: Files,
    /// Those that were read, by their names
    animals: Mutex<HashMap<String, Animal>>,
}

/// The file of somebody, without its end.
fn file(who: Who) -> Option<String> {
    match who {
        Who::Beast(beast) => Some(format!("beasts/{}", beast.name())),
        Who::Machine(machine) => Some(format!("machines/{}", machine.name())),
        _ => None,
    }
}

impl Free {
    pub fn new(files: Files) -> Free {
        Free { files, animals: Mutex::default() }
    }

    /// `None` if there is no such file.
    fn animal(&self, name: &str) -> Result<Option<Animal>> {
        let mut animals = self.animals.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(animal) = animals.get(name) {
            return Ok(Some(animal.clone()));
        }
        let Some(file) = self.files.read(&format!("{name}.glb")) else { return Ok(None) };
        let animal = Arc::new(glb::moving(&file).with_context(|| name.to_owned())?);
        animals.insert(name.to_owned(), animal.clone());
        Ok(Some(animal))
    }

    fn known(&self, name: &str) -> Result<Animal> {
        self.animal(name)?.with_context(|| format!("no {name}"))
    }
}

impl Set for Free {
    fn name(&self) -> &str {
        "free models"
    }

    fn body(&self, who: Who) -> Option<Body> {
        let name = file(who)?;
        // (a file that is damaged is there, too: loading it tells what is wrong)
        let there = self.animal(&name).map_or(true, |animal| animal.is_some());
        there.then(|| Body { rig: name.clone(), model: name, suits: None })
    }

    fn moves(&self, who: Who, doing: Doing, _holds: Option<Ware>) -> Option<Move> {
        let clip = match doing {
            Doing::Stand => "stand",
            Doing::Walk => "walk",
            Doing::Die => "die",
            Doing::Shoot => "shoot",
            _ => return None,
        };
        let animal = self.animal(&file(who)?).ok()??;
        animal.1.iter().any(|c| c.name == clip).then(|| Move { clip: clip.into(), round: doing.round(), puffs: Vec::new() })
    }

    fn rig(&self, name: &str) -> Result<Rig> {
        let bones = self.known(name)?.0.bones.clone();
        let grip = bones.iter().position(|bone| bone.name == LOAD);
        Ok(Rig { bones, grip })
    }

    fn model(&self, body: &Body) -> Result<Model> {
        Ok(self.known(&body.model)?.0.clone())
    }

    fn clip(&self, rig: &str, name: &str, _round: bool) -> Result<Clip> {
        let animal = self.known(rig)?;
        animal.1.iter().find(|clip| clip.name == name).cloned().with_context(|| format!("no {name} for {rig}"))
    }

    fn thing(&self, thing: Thing) -> Result<Option<Model>> {
        let name = &match thing {
            Thing::Named(name) => name.to_owned(),
            Thing::Sign(Found::Sulfur, much) => format!("sign-sulfur-{}", much + 1),
            Thing::Sign(Found::Gems, much) => format!("sign-gems-{}", much + 1),
            _ => return Ok(None),
        };
        let Some(file) = self.files.read(&format!("things/{name}.glb")) else { return Ok(None) };
        let mut model = glb::read(&file).with_context(|| name.to_owned())?;
        model.trim();
        Ok(Some(model))
    }

    fn ware(&self, ware: Ware, on: On) -> Result<Option<Model>> {
        let piled = (on == On::Ground).then(|| self.files.read(&format!("wares/{}-piled.glb", ware.name()))).flatten();
        let Some(file) = piled.or_else(|| self.files.read(&format!("wares/{}.glb", ware.name()))) else { return Ok(None) };
        glb::read(&file).with_context(|| ware.name()).map(Some)
    }

    fn rest(&self) {
        self.animals.lock().unwrap_or_else(PoisonError::into_inner).clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::terms::Beast;

    /// An animal of a single bone that goes one unit up in a second.
    fn animal() -> Vec<u8> {
        let numbers: [f32; 8] = [0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0];
        let mut json = r#"{"scenes":[{"nodes":[0]}],"nodes":[{"name":"all"}],
            "animations":[{"name":"walk","samplers":[{"input":0,"output":1}],
                "channels":[{"sampler":0,"target":{"node":0,"path":"translation"}}]}],
            "bufferViews":[{"buffer":0,"byteLength":8},{"buffer":0,"byteOffset":8,"byteLength":24}],
            "accessors":[{"bufferView":0,"componentType":5126,"count":2,"type":"SCALAR"},
                {"bufferView":1,"componentType":5126,"count":2,"type":"VEC3"}]}"#.to_owned();
        json.extend(std::iter::repeat_n(' ', json.len().next_multiple_of(4) - json.len()));
        let word = |n: usize| (n as u32).to_le_bytes();
        let data: Vec<u8> = numbers.iter().flat_map(|n| n.to_le_bytes()).collect();
        let parts: [&[u8]; 9] = [
            b"glTF", &word(2), &word(28 + json.len() + data.len()), &word(json.len()), b"JSON", json.as_bytes(), &word(data.len()), b"BIN\0", &data,
        ];
        parts.concat()
    }

    #[test]
    fn animals_there_are_and_what_they_do() {
        let free = Free::new(Files::new(|name| match name {
            "beasts/fox.glb" => Some(animal()),
            "beasts/bear.glb" => Some(b"no animal".to_vec()),
            _ => None,
        }));
        let fox = Who::Beast(Beast::Fox);
        let body = free.body(fox).expect("there is one");
        assert_eq!(free.rig(&body.rig).unwrap().bones[0].name, "all");
        let walk = free.moves(fox, Doing::Walk, None).expect("it walks");
        assert!(walk.round);
        assert_eq!(free.clip(&body.rig, &walk.clip, true).unwrap().at(0, 0.5).point([0.0; 3]), [0.0, 0.5, 0.0]);
        // Others are asked for what is not there
        assert!(free.moves(fox, Doing::Die, None).is_none());
        assert!(free.body(Who::Beast(Beast::Sheep)).is_none() && free.body(Who::Donkey).is_none());
        // A file that is damaged is no file that is not there
        let bear = free.body(Who::Beast(Beast::Bear)).expect("there is a file");
        assert!(free.model(&bear).is_err());
        free.rest();
        assert!(free.model(&body).is_ok());
    }
}
