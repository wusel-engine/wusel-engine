// SPDX-License-Identifier: GPL-3.0-or-later

//! Houses that the 10th Anniversary has not got: our own ones, for each of its three peoples and painted with
//! that people's pictures, so that they look as if they had always been there. Their files have shapes alone
//! (`art/folk` makes them); the pictures are read from the player's own copy.

use std::sync::Arc;

use anyhow::{Context, Result, ensure};
use serde_json::Value;
use wusel_formats_s2ng::houses::House as Known;
use wusel_formats_s2ng::{Data, frames};
use wusel_model::{Affine, Alpha, Bone, Clip, Hold, Map, Mesh, Model, glb};

use wusel_view_3d::free::Files;
use wusel_view_3d::set::{Burst, Home, Part, Pieces, Set, Thing};
use wusel_view_3d::terms::{Folk, House};

use crate::tenth::{FOLKS, HOLE, HOUSES, TURNED, find};

/// What stands about on a map and belongs to nobody: a camp, and what is left of old houses.
const NOBODYS: [(&str, &str); 4] =
    [("camp", "roman-tent"), ("hutruin", "roman-ruined-guardhouse"), ("towerruin", "roman-ruined-tower"), ("castleruin", "roman-ruined-castle")];

/// Poses in a second.
const RATE: f32 = 20.0;

/// `houses/<people>-<house>.glb` and `.json`, with the words of [`wusel_view_3d::terms`].
pub struct Painted {
    data: Arc<Data>,
    files: Files,
    known: Vec<Known>,
}

impl Painted {
    pub(crate) fn new(data: Arc<Data>, files: Files, known: Vec<Known>) -> Painted {
        Painted { data, files, known }
    }

    fn read(&self, folk: Folk, house: House) -> Result<Option<Home>> {
        let name = format!("houses/{}-{}", folk.name(), house.name());
        let (Some(model), Some(told)) = (self.files.read(&format!("{name}.glb")), self.files.read(&format!("{name}.json"))) else { return Ok(None) };
        let told = serde_json::from_slice(&told)?;
        let mut model = glb::read(&model)?;
        model.meshes.iter_mut().for_each(apart);
        let mut home = home(model, &told)?;
        self.paint(&mut home.model)?;
        home.frame = self.frame(folk, house, home.ends)?;
        Ok(Some(home))
    }

    /// Puts the game's pictures on what is called after them.
    fn paint(&self, model: &mut Model) -> Result<()> {
        for material in &mut model.materials {
            let Some(name) = material.name.strip_prefix("paint:") else { continue };
            let picture = self.data.picture(name)?;
            if picture.rgba.chunks_exact(4).any(|p| p[3] < HOLE) {
                material.alpha = Alpha::Cut(f32::from(HOLE) / 255.0);
            }
            let number = model.pictures.iter().position(|p| Arc::ptr_eq(p, &picture)).unwrap_or(model.pictures.len());
            if number == model.pictures.len() {
                model.pictures.push(picture);
            }
            material.colour_map = Some(Map { picture: number, second: false });
        }
        Ok(())
    }

    /// What stands there while the house is being built: that of the game's house which is most like it, made as
    /// large as this one.
    fn frame(&self, folk: Folk, house: House, ends: [[f32; 3]; 2]) -> Result<Option<Pieces>> {
        let known = |like| self.known.iter().find(|h| Some(h.tribe) == find(&FOLKS, folk) && Some(h.name.as_str()) == find(&HOUSES, like));
        let Some(file) = house.chain().find_map(|like| known(like)?.frame.as_ref()) else { return Ok(None) };
        let (mut model, clip) = frames::of_house(&self.data, file)?;
        let Some([low, high]) = model.bounds() else { return Ok(None) };
        let size = [0, 1, 2].map(|i| ((ends[1][i] - ends[0][i]) / (high[i] - low[i]).max(0.1)).clamp(0.4, 2.5));
        let middle = [0, 2].map(|i| (ends[0][i] + ends[1][i] - (low[i] + high[i]) * size[i]) / 2.0);
        for vertex in model.meshes.iter_mut().flat_map(|m| &mut m.vertices) {
            let [x, y, z] = vertex.place;
            vertex.place = [x * size[0] + middle[0], y * size[1], z * size[2] + middle[1]];
        }
        Ok(Some(Pieces { model, clip }))
    }
}

impl Set for Painted {
    fn name(&self) -> &str {
        "our own houses for the 10th Anniversary"
    }

    fn house(&self, folk: Folk, house: House) -> Result<Option<Home>> {
        if find(&FOLKS, folk).is_none() {
            return Ok(None);
        }
        // A file that is damaged costs one house, for which another one stands in, and not the whole view
        Ok(self.read(folk, house).unwrap_or_else(|e| {
            log::warn!("our own {} {}: {e:#}", folk.name(), house.name());
            None
        }))
    }

    fn thing(&self, thing: Thing) -> Result<Option<Model>> {
        let Thing::Named(name) = thing else { return Ok(None) };
        let Some(file) = find(&NOBODYS, name).and_then(|file| self.files.read(&format!("houses/{file}.glb"))) else { return Ok(None) };
        let mut model = glb::read(&file).with_context(|| format!("our own {name}"))?;
        model.meshes.iter_mut().for_each(apart);
        self.paint(&mut model)?;
        Ok(Some(model))
    }
}

/// Where two walls meet, the end of one may lie exactly in the face of the other, each with its own stones: with every
/// turn of the camera another one of them would be seen. The later one is moved a little in front.
fn apart(mesh: &mut Mesh) {
    /// Faces closer than this lie in each other
    const CLOSE: f32 = 0.004;
    /// So far apart they are from then on. From far away the card cannot tell less.
    const STEP: f32 = 0.012;
    /// Corners that only touch the other one are not in it
    const EDGE: f32 = 0.01;
    struct Face {
        first: usize,
        corners: [[f32; 3]; 3],
        out: [f32; 3],
        /// So far from the middle of the house it lies
        off: f32,
        /// How many steps it is moved
        up: u32,
    }
    let dot = |a: [f32; 3], b: [f32; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let sub = |a: [f32; 3], b: [f32; 3]| [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    let cross = |a: [f32; 3], b: [f32; 3]| [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
    let mut faces: Vec<Face> = Vec::with_capacity(mesh.indices.len() / 3);
    for (n, three) in mesh.indices.chunks_exact(3).enumerate() {
        let corners = [0, 1, 2].map(|i| mesh.vertices[three[i] as usize].place);
        let out = cross(sub(corners[1], corners[0]), sub(corners[2], corners[0]));
        let long = dot(out, out).sqrt();
        if long > 1e-5 {
            let out = out.map(|x| x / long);
            faces.push(Face { first: n * 3, corners, out, off: dot(out, corners[0]), up: 0 });
        }
    }
    faces.sort_by(|a, b| a.off.total_cmp(&b.off).then(a.first.cmp(&b.first)));
    // Do they share more than an edge? Seen from in front of both no side of one has all of the other outside of it.
    let shares = |a: &Face, b: &Face| {
        let outside = |of: &Face, other: &Face| {
            (0..3).any(|i| {
                let side = sub(of.corners[(i + 1) % 3], of.corners[i]);
                let inwards = cross(of.out, side);
                let long = dot(inwards, inwards).sqrt().max(1e-6);
                other.corners.iter().all(|corner| dot(sub(*corner, of.corners[i]), inwards) < EDGE * long)
            })
        };
        !outside(a, b) && !outside(b, a)
    };
    let mut near: Vec<(usize, usize)> = Vec::new();
    for i in 0..faces.len() {
        for j in i + 1..faces.len() {
            let (a, b) = (&faces[i], &faces[j]);
            if b.off - a.off > CLOSE {
                break;
            }
            if dot(a.out, b.out) > 0.9999 && shares(a, b) {
                near.push(if a.first < b.first { (i, j) } else { (j, i) });
            }
        }
    }
    // (each after all that lie below it)
    near.sort_by_key(|(below, _)| faces[*below].first);
    for (below, above) in near {
        faces[above].up = faces[above].up.max(faces[below].up + 1);
    }
    for face in faces.iter().filter(|face| face.up > 0) {
        for index in &mut mesh.indices[face.first..face.first + 3] {
            let old = *index as usize;
            let mut vertex = mesh.vertices[old];
            vertex.place = std::array::from_fn(|i| vertex.place[i] + face.out[i] * STEP * face.up as f32);
            *index = mesh.vertices.len() as u32;
            mesh.vertices.push(vertex);
            if let Some(hold) = mesh.skin.get(old).copied() {
                mesh.skin.push(hold);
            }
        }
    }
}

/// How something moves, as `art/folk/kit.py` tells it.
struct Move {
    kind: String,
    at: [f32; 3],
    axis: [f32; 3],
    /// Degrees or units
    far: f32,
    /// Until it has done it once
    seconds: f32,
}

impl Move {
    fn read(told: &Value) -> Result<Move> {
        let seconds = number(&told["seconds"])?;
        ensure!((0.05..=60.0).contains(&seconds), "a movement of {seconds} seconds");
        let axis = place(&told["axis"])?;
        let long = axis.iter().map(|a| a * a).sum::<f32>().sqrt();
        ensure!(long > 0.01, "an axis into no direction");
        let kind = told["kind"].as_str().unwrap_or_default().to_owned();
        Ok(Move { kind, at: place(&told["at"])?, axis: axis.map(|a| a / long), far: number(&told["far"])?, seconds })
    }

    /// So far on its way, from 0 to 1.
    fn on(&self, part: f32) -> Affine {
        let far = self.far * part;
        if self.kind == "slide" {
            return Affine::place(self.axis.map(|a| a * far));
        }
        let (sin, cos) = (far.to_radians() / 2.0).sin_cos();
        let turn = Affine::turn([self.axis[0] * sin, self.axis[1] * sin, self.axis[2] * sin, cos]);
        Affine::place(self.at).of(&turn).of(&Affine::place(self.at.map(|x| -x)))
    }

    /// While the house works: round and round, or to and fro.
    fn at(&self, time: f32) -> Affine {
        let turns = time / self.seconds;
        self.on(if self.kind == "spin" { turns.fract() } else { (turns * std::f32::consts::TAU).sin() })
    }
}

fn number(told: &Value) -> Result<f32> {
    let number = told.as_f64().context("no number")? as f32;
    ensure!(number.abs() < 1000.0, "{number} is too far");
    Ok(number)
}

fn place(told: &Value) -> Result<[f32; 3]> {
    let list = told.as_array().filter(|l| l.len() == 3).context("no place")?;
    Ok([number(&list[0])?, number(&list[1])?, number(&list[2])?])
}

/// A part whose meshes hang on a bone each. What it does begins and ends as it lies there.
fn part(mesh: usize, names: &[&String], clips: Vec<(f32, Box<dyn Fn(usize, f32) -> Affine + '_>)>) -> Part {
    let bones: Vec<Bone> = names.iter().map(|name| Bone { name: (*name).clone(), ..Bone::default() }).collect();
    let still = Clip { name: "still".into(), ..Clip::rest(&bones) };
    let clips = clips.into_iter().map(|(seconds, at)| Clip::new("moves", &bones, seconds, RATE, at));
    Part { mesh, clips: [still].into_iter().chain(clips).collect(), bones }
}

/// A house from the meshes of its file: `still` is what never moves, `door` the door, and all others move while
/// somebody works there.
fn home(mut model: Model, told: &Value) -> Result<Home> {
    let whole = Model { materials: model.materials.clone(), meshes: model.meshes.clone(), ..Model::default() };
    let joined = |some: &dyn Fn(&str) -> bool| {
        let mut part = Model { meshes: whole.meshes.iter().filter(|m| some(&m.name)).cloned().collect(), ..whole.clone() };
        for (bone, mesh) in part.meshes.iter_mut().enumerate() {
            mesh.skin = vec![Hold { bones: [bone as u8, 0, 0, 0], parts: [255, 0, 0, 0] }; mesh.vertices.len()];
        }
        part.join();
        part.meshes.pop().unwrap_or_default()
    };
    let stiff = |mesh: Mesh| Mesh { skin: Vec::new(), ..mesh };
    model.meshes = vec![stiff(joined(&|name| name == "still")), stiff(joined(&|_| true))];
    ensure!(!model.meshes[0].indices.is_empty(), "a house of nothing");
    let has = |name: &str| whole.meshes.iter().any(|m| m.name == name);
    let moves = told["moves"].as_object().map(|all| all.iter()).into_iter().flatten().filter(|(name, _)| has(name) && *name != "still");
    let moves: Vec<(&String, Move)> = moves.map(|(name, of)| anyhow::Ok((name, Move::read(of)?))).collect::<Result<_>>()?;
    let (doors, works): (Vec<_>, Vec<_>) = moves.iter().partition(|(name, _)| name.as_str() == "door");
    ensure!(works.len() < 64, "{} things that move", works.len());

    let door = doors.first().map(|(name, door)| {
        let swing = |part: f32| door.on(part * part * (3.0 - 2.0 * part));
        model.meshes.push(joined(&|n| n == "door"));
        let open = Box::new(move |_, time: f32| swing(time / door.seconds));
        let close = Box::new(move |_, time: f32| swing(1.0 - time / door.seconds));
        part(model.meshes.len() - 1, &[name], vec![(door.seconds, open), (door.seconds, close)])
    });
    let work = (!works.is_empty()).then(|| {
        // Each as often as it fits into the time of the slowest one
        let long = works.iter().map(|(_, m)| m.seconds).fold(0.0, f32::max);
        let fits = |m: &Move| long / (long / m.seconds).round().max(1.0);
        let order: Vec<&&(&String, Move)> = whole.meshes.iter().filter_map(|mesh| works.iter().find(|(name, _)| **name == mesh.name)).collect();
        model.meshes.push(joined(&|n| works.iter().any(|(name, _)| name.as_str() == n)));
        let names: Vec<&String> = order.iter().map(|(name, _)| *name).collect();
        let at = Box::new(|bone: usize, time: f32| {
            let of = &order[bone].1;
            of.at(time * of.seconds / fits(of))
        });
        part(model.meshes.len() - 1, &names, vec![(long, at)])
    });
    let burst = |told: &Value| {
        let effect = told["effect"].as_str().context("smoke of nothing")?.to_owned();
        anyhow::Ok(Burst { effect, from: place(&told["from"])?, begins: told["begins"].as_f64().unwrap_or(0.0) as f32, ends: told["ends"].as_f64().map(|t| t as f32) })
    };
    let flag = |told: &Value| anyhow::Ok((place(&told["at"])?, number(&told["size"])?));
    Ok(Home {
        bursts: told["bursts"].as_array().into_iter().flatten().map(burst).collect::<Result<_>>()?,
        ends: [place(&told["ends"][0])?, place(&told["ends"][1])?],
        entry: place(&told["entry"])?,
        flags: told["flags"].as_array().into_iter().flatten().map(flag).collect::<Result<_>>()?,
        turn: TURNED,
        yard: None,
        frame: None,
        model,
        door,
        work,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use wusel_model::{Material, Vertex};

    /// A triangle that begins at x.
    fn mesh(name: &str, x: f32) -> Mesh {
        let vertices = [[x, 0.0, 0.0], [x + 1.0, 0.0, 0.0], [x, 1.0, 0.0]].map(|place| Vertex { place, ..Vertex::default() });
        let parts = vec![wusel_model::Part { indices: 0..3, material: 0 }];
        Mesh { name: name.into(), vertices: vertices.to_vec(), indices: vec![0, 1, 2], parts, ..Mesh::default() }
    }

    fn mill() -> Home {
        let model = Model {
            meshes: vec![mesh("still", 0.0), mesh("door", 5.0), mesh("stone", 10.0), mesh("bucket", 20.0)],
            materials: vec![Material::default()],
            ..Model::default()
        };
        // (in the file's order of letters the bucket comes first)
        let told = serde_json::json!({
            "ends": [[-1, 0, -1], [2, 3, 4]], "entry": [0, 0, 1],
            "moves": {
                "bucket": {"kind": "slide", "at": [0, 0, 0], "axis": [0, 2, 0], "far": 3, "seconds": 2},
                "door": {"kind": "swing", "at": [5, 0, 0], "axis": [0, 1, 0], "far": 90, "seconds": 0.5},
                "stone": {"kind": "spin", "at": [10, 0, 0], "axis": [0, 0, 1], "far": 360, "seconds": 4},
            },
            "bursts": [{"effect": "smoke", "from": [0, 5, 0], "begins": 0, "ends": null}],
        });
        home(model, &told).unwrap()
    }

    fn near(a: [f32; 3], b: [f32; 3]) {
        assert!((0..3).all(|i| (a[i] - b[i]).abs() < 0.01), "{a:?} instead of {b:?}");
    }

    #[test]
    fn what_moves_is_apart_and_all_of_it_is_there_at_rest() {
        let home = mill();
        let corners: Vec<usize> = home.model.meshes.iter().map(|m| m.vertices.len()).collect();
        assert_eq!(corners, [3, 12, 3, 6]);
        assert!(home.model.meshes[..2].iter().all(|m| m.skin.is_empty()));
        assert_eq!((home.door.as_ref().unwrap().mesh, home.work.as_ref().unwrap().mesh), (2, 3));
        assert_eq!((home.bursts[0].effect.as_str(), home.bursts[0].ends), ("smoke", None));
    }

    /// Two squares in one plane that cover each other in part, and one beside them that only touches the first.
    #[test]
    fn no_two_faces_lie_in_each_other() {
        let square = |x: f32| [[x, 0.0, 0.0], [x + 1.0, 0.0, 0.0], [x + 1.0, 1.0, 0.0], [x, 0.0, 0.0], [x + 1.0, 1.0, 0.0], [x, 1.0, 0.0]];
        let places: Vec<[f32; 3]> = [0.0, 0.5, -1.0].into_iter().flat_map(square).collect();
        let vertices: Vec<Vertex> = places.iter().map(|place| Vertex { place: *place, ..Vertex::default() }).collect();
        let parts = vec![wusel_model::Part { indices: 0..18, material: 0 }];
        let mut mesh = Mesh { indices: (0..18).collect(), vertices, parts, ..Mesh::default() };
        apart(&mut mesh);
        let high: Vec<f32> = mesh.indices.iter().map(|i| mesh.vertices[*i as usize].place[2]).collect();
        assert!(high[..6].iter().chain(&high[12..]).all(|z| *z == 0.0), "{high:?}");
        assert!(high[6..12].iter().all(|z| *z > 0.005), "{high:?}");
        assert_eq!(mesh.indices.len(), 18);
        // Once is enough
        let before = mesh.vertices.len();
        apart(&mut mesh);
        assert_eq!(mesh.vertices.len(), before);
    }

    #[test]
    fn a_door_opens_and_closes() {
        let home = mill();
        let door = home.door.unwrap();
        let [still, open, close] = &door.clips[..] else { panic!("{} clips", door.clips.len()) };
        let edge = |clip: &Clip, time| clip.at(0, time).point([6.0, 0.0, 0.0]);
        near(edge(still, 0.0), [6.0, 0.0, 0.0]);
        near(edge(open, 0.0), [6.0, 0.0, 0.0]);
        near(edge(open, 0.5), [5.0, 0.0, -1.0]);
        near(edge(close, 0.0), [5.0, 0.0, -1.0]);
        near(edge(close, 0.5), [6.0, 0.0, 0.0]);
    }

    #[test]
    fn each_thing_moves_in_its_own_way_and_comes_back() {
        let home = mill();
        let work = home.work.unwrap();
        assert_eq!((work.clips.len(), work.clips[1].seconds, work.clips[1].bones), (2, 4.0, 2));
        let places = |time: f32| {
            let pose: Vec<Affine> = (0..2).map(|bone| work.clips[1].at(bone, time)).collect();
            let model = Model { bones: work.bones.clone(), ..home.model.clone() };
            let all = model.posed(3, &pose);
            [all[1], all[3]]
        };
        // A quarter of the stone's way round is half of the bucket's way up and down
        let [stone, bucket] = places(1.0);
        near(stone, [10.0, 1.0, 0.0]);
        near(bucket, [20.0, 0.0, 0.0]);
        near(places(0.5)[1], [20.0, 3.0, 0.0]);
        for time in [0.0, 4.0] {
            let [stone, bucket] = places(time);
            near(stone, [11.0, 0.0, 0.0]);
            near(bucket, [20.0, 0.0, 0.0]);
        }
    }

    #[test]
    fn nonsense_is_no_house() {
        let one = || Model { meshes: vec![mesh("still", 0.0)], materials: vec![Material::default()], ..Model::default() };
        let good = serde_json::json!({"ends": [[0, 0, 0], [1, 1, 1]], "entry": [0, 0, 0]});
        assert!(home(one(), &good).is_ok());
        assert!(home(Model::default(), &good).is_err());
        assert!(home(one(), &Value::Null).is_err());
        let mut far = good.clone();
        far["entry"] = serde_json::json!([0, 1e30, 0]);
        assert!(home(one(), &far).is_err());
        let two = Model { meshes: vec![mesh("still", 0.0), mesh("wheel", 0.0)], ..one() };
        let mut never = good;
        never["moves"] = serde_json::json!({"wheel": {"kind": "spin", "at": [0, 0, 0], "axis": [0, 1, 0], "far": 360, "seconds": 0}});
        assert!(home(two, &never).is_err());
    }
}
