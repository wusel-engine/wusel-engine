//! Savegames of older versions: every layout the state of a game ever had is
//! kept as a schema (a JSON file, traced from the types with
//! serde-reflection). A save in an older layout is decoded with its schema
//! and encoded again in the current one, matching struct fields and enum
//! variants by name: fields that are new get their zero value (0, false,
//! empty, None, the first variant), fields that are gone are dropped. A number in
//! whose place there is a list of numbers now becomes the only one in it. What was
//! renamed is listed in [`History::renames`]; anything that needs more than
//! that is corrected afterwards by the crate with the rules.
//!
//! Savegames of every released version must keep loading in every later one:
//! never drop a layout, never use a format number twice.
//!
//! The state is bincode 1 (legacy options): little endian, fixed-width
//! integers, u64 lengths, u32 enum tags, u8 option tags, chars as UTF-8.

use serde_reflection::{ContainerFormat, Format, Named, Registry, VariantFormat};
use std::collections::BTreeMap;

pub mod check;

/// One stored layout.
pub struct Layout {
    /// The number savegames carry; 0 for layouts of releases that did not
    /// write one.
    pub format: u32,
    /// The releases that wrote it (for messages).
    pub versions: &'static str,
    pub json: &'static str,
}

/// A renamed field or variant: container, old name, new name.
pub type Rename = (&'static str, &'static str, &'static str);

/// Every layout one type ever had.
pub struct History {
    /// Name of the type.
    pub root: &'static str,
    /// The format this version writes.
    pub current: u32,
    /// Newest first.
    pub layouts: &'static [Layout],
    pub renames: &'static [Rename],
}

impl Layout {
    pub fn registry(&self) -> Registry {
        serde_json::from_str(self.json).expect("stored save layout")
    }
}

impl History {
    pub fn current(&self) -> &'static Layout {
        self.layouts.iter().find(|l| l.format == self.current).expect("the current format has a stored layout")
    }

    /// Decode an uncompressed state in layout `from` and encode it in layout
    /// `to`. The whole of it must be consumed.
    pub fn convert(&self, body: &[u8], from: &Registry, to: &Registry) -> Result<Vec<u8>, Error> {
        let root = Format::TypeName(self.root.into());
        let mut r = Reader { d: body, at: 0 };
        let v = decode(from, &root, &mut r)?;
        if r.at != body.len() {
            return Err(format!("{} bytes left over", body.len() - r.at));
        }
        let mut out = Vec::with_capacity(body.len() + body.len() / 8);
        encode(To { layout: to, renames: self.renames }, &root, Some(&v), &mut out, self.root)?;
        Ok(out)
    }

    /// Reads a state in layout `format`. The second value is the layout it was
    /// converted from, if it was not the current one.
    pub fn read<T: serde::de::DeserializeOwned>(&self, body: &[u8], format: u32) -> Result<(T, Option<&'static Layout>), Error> {
        let get = |b: &[u8]| bincode::deserialize(b).map_err(|e| format!("reading the state: {e}"));
        if format == self.current {
            return Ok((get(body)?, None));
        }
        if format > self.current {
            return Err(format!("made with a newer version (save format {format}, this one knows up to {})", self.current));
        }
        let (from, body) = self.migrate(body, format)?;
        Ok((get(&body)?, Some(from)))
    }

    /// A state in layout `format` (0 = unknown: written without a format, so
    /// any of the old layouts) encoded in the current layout. Returns the
    /// layout it was found to be in.
    pub fn migrate(&self, body: &[u8], format: u32) -> Result<(&'static Layout, Vec<u8>), Error> {
        let current = self.current().registry();
        let mut last = format!("unknown save layout {format}");
        for l in self.layouts.iter().filter(|l| format == 0 || l.format == format) {
            match self.convert(body, &l.registry(), &current) {
                Ok(b) => return Ok((l, b)),
                Err(e) => last = format!("layout of {}: {e}", l.versions),
            }
        }
        Err(last)
    }
}

/// What the encoder writes, and the names that have changed on the way.
#[derive(Clone, Copy)]
struct To<'a> {
    layout: &'a Registry,
    renames: &'a [Rename],
}

/// A decoded value; names borrow from the registry.
#[derive(Debug, Clone)]
enum V<'r> {
    Unit,
    Bool(bool),
    Int(i128),
    UInt(u128),
    F32(f32),
    F64(f64),
    Char(char),
    Str(String),
    Bytes(Vec<u8>),
    Opt(Option<Box<V<'r>>>),
    /// Seq, tuple, tuple struct, fixed array.
    List(Vec<V<'r>>),
    /// Seq of whole numbers of one type, as stored (the map's cells: a
    /// value each would take most of the time of loading an old save).
    Numbers(&'r Format, &'r [u8]),
    Map(Vec<(V<'r>, V<'r>)>),
    Struct(Vec<(&'r str, V<'r>)>),
    Variant(&'r str, Box<V<'r>>),
}

pub type Error = String;

/// `Serialize` and `Deserialize` for a struct with a type parameter: the same bytes as derived
/// ones, but described without a name. Layouts know types by their names, and `Store<Tree>` and
/// `Store<House>` have the same: only the first would be described, and the second converted as if
/// it had trees in it.
///
/// ```
/// struct Store<T> { items: Vec<T>, next: u32 }
/// wusel_layout::nameless!(Store { items, next });
/// ```
#[macro_export]
macro_rules! nameless {
    ($name:ident $(: $bound:path)? { $($field:ident),+ $(,)? }) => {
        impl<T: ::serde::Serialize> ::serde::Serialize for $name<T> {
            fn serialize<S: ::serde::Serializer>(&self, s: S) -> ::core::result::Result<S::Ok, S::Error> {
                ::serde::Serialize::serialize(&($(&self.$field,)+), s)
            }
        }
        impl<'de, T: ::serde::Deserialize<'de> $(+ $bound)?> ::serde::Deserialize<'de> for $name<T> {
            fn deserialize<D: ::serde::Deserializer<'de>>(d: D) -> ::core::result::Result<Self, D::Error> {
                let ($($field,)+) = ::serde::Deserialize::deserialize(d)?;
                Ok($name { $($field),+ })
            }
        }
    };
}

/// Bytes of a whole number of this type.
fn number_width(f: &Format) -> Option<usize> {
    Some(match f {
        Format::I8 | Format::U8 => 1,
        Format::I16 | Format::U16 => 2,
        Format::I32 | Format::U32 => 4,
        Format::I64 | Format::U64 => 8,
        _ => return None,
    })
}

struct Reader<'a> {
    d: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], Error> {
        let end = self.at.checked_add(n).filter(|&e| e <= self.d.len()).ok_or("save body ends early")?;
        let s = &self.d[self.at..end];
        self.at = end;
        Ok(s)
    }
    fn arr<const N: usize>(&mut self) -> Result<[u8; N], Error> {
        Ok(self.take(N)?.try_into().unwrap())
    }
    fn len(&mut self) -> Result<usize, Error> {
        let n = u64::from_le_bytes(self.arr()?);
        // every element takes at least... nothing (unit), but no real
        // state has more entries than bytes left times 8
        if n > (self.d.len() - self.at) as u64 * 8 + 64 {
            return Err(format!("implausible length {n}"));
        }
        Ok(n as usize)
    }
}

fn container<'r>(reg: &'r Registry, name: &str) -> Result<&'r ContainerFormat, Error> {
    reg.get(name).ok_or_else(|| format!("type {name} missing from the layout"))
}

fn decode<'r>(reg: &'r Registry, f: &'r Format, r: &mut Reader<'r>) -> Result<V<'r>, Error> {
    Ok(match f {
        Format::Variable(_) => return Err("unresolved format".into()),
        Format::TypeName(n) => match container(reg, n)? {
            ContainerFormat::UnitStruct => V::Unit,
            ContainerFormat::NewTypeStruct(f) => decode(reg, f, r)?,
            ContainerFormat::TupleStruct(fs) => {
                V::List(fs.iter().map(|f| decode(reg, f, r)).collect::<Result<_, _>>()?)
            }
            ContainerFormat::Struct(fs) => decode_struct(reg, fs, r)?,
            ContainerFormat::Enum(vs) => {
                let tag = u32::from_le_bytes(r.arr()?);
                let v = vs.get(&tag).ok_or_else(|| format!("{n}: no variant {tag}"))?;
                let payload = match &v.value {
                    VariantFormat::Variable(_) => return Err("unresolved variant".into()),
                    VariantFormat::Unit => V::Unit,
                    VariantFormat::NewType(f) => decode(reg, f, r)?,
                    VariantFormat::Tuple(fs) => {
                        V::List(fs.iter().map(|f| decode(reg, f, r)).collect::<Result<_, _>>()?)
                    }
                    VariantFormat::Struct(fs) => decode_struct(reg, fs, r)?,
                };
                V::Variant(&v.name, Box::new(payload))
            }
        },
        Format::Unit => V::Unit,
        Format::Bool => match r.take(1)?[0] {
            0 => V::Bool(false),
            1 => V::Bool(true),
            b => return Err(format!("bool {b}")),
        },
        Format::I8 => V::Int(i8::from_le_bytes(r.arr()?) as i128),
        Format::I16 => V::Int(i16::from_le_bytes(r.arr()?) as i128),
        Format::I32 => V::Int(i32::from_le_bytes(r.arr()?) as i128),
        Format::I64 => V::Int(i64::from_le_bytes(r.arr()?) as i128),
        Format::I128 => V::Int(i128::from_le_bytes(r.arr()?)),
        Format::U8 => V::UInt(r.take(1)?[0] as u128),
        Format::U16 => V::UInt(u16::from_le_bytes(r.arr()?) as u128),
        Format::U32 => V::UInt(u32::from_le_bytes(r.arr()?) as u128),
        Format::U64 => V::UInt(u64::from_le_bytes(r.arr()?) as u128),
        Format::U128 => V::UInt(u128::from_le_bytes(r.arr()?)),
        Format::F32 => V::F32(f32::from_le_bytes(r.arr()?)),
        Format::F64 => V::F64(f64::from_le_bytes(r.arr()?)),
        Format::Char => {
            let b0 = r.take(1)?[0];
            let n = match b0 {
                0x00..=0x7f => 1,
                0xc0..=0xdf => 2,
                0xe0..=0xef => 3,
                0xf0..=0xf7 => 4,
                _ => return Err("char".into()),
            };
            let mut buf = vec![b0];
            buf.extend_from_slice(r.take(n - 1)?);
            V::Char(std::str::from_utf8(&buf).ok().and_then(|s| s.chars().next()).ok_or("char")?)
        }
        Format::Str => {
            let n = r.len()?;
            V::Str(String::from_utf8(r.take(n)?.to_vec()).map_err(|_| "string is not UTF-8")?)
        }
        Format::Bytes => {
            let n = r.len()?;
            V::Bytes(r.take(n)?.to_vec())
        }
        Format::Option(f) => match r.take(1)?[0] {
            0 => V::Opt(None),
            1 => V::Opt(Some(Box::new(decode(reg, f, r)?))),
            b => return Err(format!("option tag {b}")),
        },
        Format::Seq(f) => {
            let n = r.len()?;
            if let Some(w) = number_width(f) {
                return Ok(V::Numbers(f, r.take(n.checked_mul(w).ok_or("implausible length")?)?));
            }
            let mut v = Vec::with_capacity(n.min(1 << 16));
            for _ in 0..n {
                v.push(decode(reg, f, r)?);
            }
            V::List(v)
        }
        Format::Map { key, value } => {
            let n = r.len()?;
            let mut v = Vec::with_capacity(n.min(1 << 16));
            for _ in 0..n {
                let k = decode(reg, key, r)?;
                v.push((k, decode(reg, value, r)?));
            }
            V::Map(v)
        }
        Format::Tuple(fs) => V::List(fs.iter().map(|f| decode(reg, f, r)).collect::<Result<_, _>>()?),
        Format::TupleArray { content, size } => {
            V::List((0..*size).map(|_| decode(reg, content, r)).collect::<Result<_, _>>()?)
        }
    })
}

fn decode_struct<'r>(reg: &'r Registry, fs: &'r [Named<Format>], r: &mut Reader<'r>) -> Result<V<'r>, Error> {
    let mut v = Vec::with_capacity(fs.len());
    for f in fs {
        v.push((f.name.as_str(), decode(reg, &f.value, r)?));
    }
    Ok(V::Struct(v))
}

/// The name under which `has` knows the field or variant of `ty` that is now
/// called `name`: its old one if there is one, else the same.
fn stored_name<'a>(renames: &[Rename], ty: &str, name: &'a str, has: impl Fn(&str) -> bool) -> &'a str {
    let old = renames.iter().filter(|r| r.0 == ty && r.2 == name).map(|r| r.1);
    old.into_iter().find(|n| has(n)).unwrap_or(name)
}

fn encode(to: To, f: &Format, v: Option<&V>, out: &mut Vec<u8>, path: &str) -> Result<(), Error> {
    let bad = |what: &str| Err(format!("{path}: {what} (found {v:?})", v = v.map(short)));
    match f {
        Format::Variable(_) => return Err("unresolved format".into()),
        Format::TypeName(n) => match container(to.layout, n)? {
            ContainerFormat::UnitStruct => {}
            ContainerFormat::NewTypeStruct(f) => encode(to, f, v, out, path)?,
            ContainerFormat::TupleStruct(fs) => encode_list(to, fs, v, out, path)?,
            ContainerFormat::Struct(fs) => encode_struct(to, n, fs, v, out, path)?,
            ContainerFormat::Enum(vs) => {
                let (tag, var, payload) = match v {
                    None => {
                        let (t, var) = vs.iter().next().ok_or("empty enum")?;
                        (*t, var, None)
                    }
                    Some(V::Variant(name, p)) => {
                        let Some((t, var)) = vs.iter().find(|(_, x)| stored_name(to.renames, n, &x.name, |o| o == *name) == *name) else {
                            return Err(format!("{path}: {n}::{name} no longer exists"));
                        };
                        (*t, var, Some(&**p))
                    }
                    _ => return bad("expected an enum"),
                };
                out.extend_from_slice(&tag.to_le_bytes());
                let path = format!("{path}::{}", var.name);
                match &var.value {
                    VariantFormat::Variable(_) => return Err("unresolved variant".into()),
                    VariantFormat::Unit => {}
                    VariantFormat::NewType(f) => encode(to, f, payload, out, &path)?,
                    VariantFormat::Tuple(fs) => encode_list(to, fs, payload, out, &path)?,
                    VariantFormat::Struct(fs) => encode_struct(to, n, fs, payload, out, &path)?,
                }
            }
        },
        Format::Unit => {}
        Format::Bool => match v {
            None => out.push(0),
            Some(V::Bool(b)) => out.push(*b as u8),
            Some(V::Int(i)) => out.push((*i != 0) as u8),
            Some(V::UInt(i)) => out.push((*i != 0) as u8),
            _ => return bad("expected a bool"),
        },
        Format::I8 | Format::I16 | Format::I32 | Format::I64 | Format::I128 | Format::U8
        | Format::U16 | Format::U32 | Format::U64 | Format::U128 => {
            let x: i128 = match v {
                None => 0,
                Some(V::Int(i)) => *i,
                Some(V::UInt(u)) => i128::try_from(*u).map_err(|_| format!("{path}: out of range"))?,
                Some(V::Bool(b)) => *b as i128,
                // (and back: tests write states in older layouts)
                Some(V::Numbers(Format::U64, b)) if b.len() <= 8 => b.iter().rev().fold(0, |x, b| x << 8 | i128::from(*b)),
                _ => return bad("expected an integer"),
            };
            let fits = |lo: i128, hi: i128| {
                if (lo..=hi).contains(&x) { Ok(()) } else { Err(format!("{path}: {x} does not fit")) }
            };
            match f {
                Format::I8 => { fits(i8::MIN as i128, i8::MAX as i128)?; out.push(x as i8 as u8) }
                Format::I16 => { fits(i16::MIN as i128, i16::MAX as i128)?; out.extend_from_slice(&(x as i16).to_le_bytes()) }
                Format::I32 => { fits(i32::MIN as i128, i32::MAX as i128)?; out.extend_from_slice(&(x as i32).to_le_bytes()) }
                Format::I64 => { fits(i64::MIN as i128, i64::MAX as i128)?; out.extend_from_slice(&(x as i64).to_le_bytes()) }
                Format::I128 => out.extend_from_slice(&x.to_le_bytes()),
                Format::U8 => { fits(0, u8::MAX as i128)?; out.push(x as u8) }
                Format::U16 => { fits(0, u16::MAX as i128)?; out.extend_from_slice(&(x as u16).to_le_bytes()) }
                Format::U32 => { fits(0, u32::MAX as i128)?; out.extend_from_slice(&(x as u32).to_le_bytes()) }
                Format::U64 => { fits(0, u64::MAX as i128)?; out.extend_from_slice(&(x as u64).to_le_bytes()) }
                _ => { fits(0, i128::MAX)?; out.extend_from_slice(&(x as u128).to_le_bytes()) }
            }
        }
        Format::F32 | Format::F64 => {
            let x = match v {
                None => 0.0,
                Some(V::F32(x)) => *x as f64,
                Some(V::F64(x)) => *x,
                _ => return bad("expected a float"),
            };
            if matches!(f, Format::F32) {
                out.extend_from_slice(&(x as f32).to_le_bytes());
            } else {
                out.extend_from_slice(&x.to_le_bytes());
            }
        }
        Format::Char => {
            let c = match v {
                None => '\0',
                Some(V::Char(c)) => *c,
                _ => return bad("expected a char"),
            };
            out.extend_from_slice(c.encode_utf8(&mut [0; 4]).as_bytes());
        }
        Format::Str | Format::Bytes => {
            let b: &[u8] = match v {
                None => &[],
                Some(V::Str(s)) => s.as_bytes(),
                Some(V::Bytes(b)) => b,
                _ => return bad("expected a string"),
            };
            out.extend_from_slice(&(b.len() as u64).to_le_bytes());
            out.extend_from_slice(b);
        }
        Format::Option(inner) => match v {
            None | Some(V::Opt(None)) => out.push(0),
            Some(V::Opt(Some(x))) => {
                out.push(1);
                encode(to, inner, Some(x), out, path)?;
            }
            Some(x) => {
                out.push(1);
                encode(to, inner, Some(x), out, path)?;
            }
        },
        Format::Seq(inner) => match v {
            Some(V::Numbers(from, b)) if **inner == **from => {
                let n = b.len() / number_width(from).unwrap_or(1);
                out.extend_from_slice(&(n as u64).to_le_bytes());
                out.extend_from_slice(b);
            }
            Some(V::Numbers(from, b)) => encode(to, f, Some(&spread(to.layout, from, b)?), out, path)?,
            None => out.extend_from_slice(&0u64.to_le_bytes()),
            Some(V::List(xs)) => {
                out.extend_from_slice(&(xs.len() as u64).to_le_bytes());
                for (i, x) in xs.iter().enumerate() {
                    encode(to, inner, Some(x), out, &format!("{path}[{i}]"))?;
                }
            }
            Some(V::Bytes(b)) if **inner == Format::U8 => {
                out.extend_from_slice(&(b.len() as u64).to_le_bytes());
                out.extend_from_slice(b);
            }
            // a set of players that had a bit for each of 32: the first word of one of any size
            Some(V::UInt(bits)) if number_width(inner).is_some() => {
                out.extend_from_slice(&1u64.to_le_bytes());
                encode(to, inner, Some(&V::UInt(*bits)), out, path)?;
            }
            _ => return bad("expected a list"),
        },
        Format::Map { key, value } => match v {
            None => out.extend_from_slice(&0u64.to_le_bytes()),
            Some(V::Map(xs)) => {
                out.extend_from_slice(&(xs.len() as u64).to_le_bytes());
                for (k, x) in xs {
                    encode(to, key, Some(k), out, path)?;
                    encode(to, value, Some(x), out, &format!("{path}{{}}"))?;
                }
            }
            _ => return bad("expected a map"),
        },
        Format::Tuple(fs) => encode_list(to, fs, v, out, path)?,
        Format::TupleArray { content, size } => {
            if let Some(V::Numbers(from, b)) = v {
                return encode(to, f, Some(&spread(to.layout, from, b)?), out, path);
            }
            let xs: &[V] = match v {
                None => &[],
                // a shorter array: only what holds nothing may go
                Some(V::List(xs)) if xs.len() <= *size || xs[*size..].iter().all(is_zero) => xs,
                _ => return bad("expected an array"),
            };
            for i in 0..*size {
                encode(to, content, xs.get(i), out, &format!("{path}[{i}]"))?;
            }
        }
    }
    Ok(())
}

fn is_zero(v: &V) -> bool {
    match v {
        V::Int(n) => *n == 0,
        V::UInt(n) => *n == 0,
        _ => false,
    }
}

/// Packed numbers as single values (their type has changed since).
fn spread<'r>(reg: &'r Registry, f: &'r Format, b: &'r [u8]) -> Result<V<'r>, Error> {
    let mut r = Reader { d: b, at: 0 };
    let mut v = Vec::new();
    while r.at < b.len() {
        v.push(decode(reg, f, &mut r)?);
    }
    Ok(V::List(v))
}

fn encode_list(to: To, fs: &[Format], v: Option<&V>, out: &mut Vec<u8>, path: &str) -> Result<(), Error> {
    if let Some(V::Numbers(from, b)) = v {
        return encode_list(to, fs, Some(&spread(to.layout, from, b)?), out, path);
    }
    let xs: &[V] = match v {
        None => &[],
        Some(V::List(xs)) if xs.len() <= fs.len() => xs,
        Some(x) => return Err(format!("{path}: expected a tuple of {} (found {})", fs.len(), short(x))),
    };
    for (i, f) in fs.iter().enumerate() {
        encode(to, f, xs.get(i), out, &format!("{path}.{i}"))?;
    }
    Ok(())
}

fn encode_struct(
    to: To,
    ty: &str,
    fs: &[Named<Format>],
    v: Option<&V>,
    out: &mut Vec<u8>,
    path: &str,
) -> Result<(), Error> {
    let old: &[(&str, V)] = match v {
        None => &[],
        Some(V::Struct(xs)) => xs,
        Some(x) => return Err(format!("{path}: expected a struct (found {})", short(x))),
    };
    for f in fs {
        let name = stored_name(to.renames, ty, &f.name, |o| old.iter().any(|(n, _)| *n == o));
        let x = old.iter().find(|(n, _)| *n == name).map(|(_, x)| x);
        encode(to, &f.value, x, out, &format!("{path}.{}", f.name))?;
    }
    Ok(())
}

fn short(v: &V) -> String {
    let s = match v {
        V::List(x) => format!("list of {}", x.len()),
        V::Numbers(f, b) => format!("list of {f:?}, {} bytes", b.len()),
        V::Map(x) => format!("map of {}", x.len()),
        V::Struct(x) => format!("struct {{{}}}", x.iter().map(|f| f.0).collect::<Vec<_>>().join(", ")),
        V::Variant(n, _) => format!("variant {n}"),
        v => format!("{v:?}"),
    };
    s.chars().take(80).collect()
}

/// The names of the containers that differ between two layouts.
pub fn diff(a: &Registry, b: &Registry) -> Vec<String> {
    let mut names: BTreeMap<&str, ()> = BTreeMap::new();
    for k in a.keys().chain(b.keys()) {
        if a.get(k) != b.get(k) {
            names.insert(k, ());
        }
    }
    names.into_keys().map(String::from).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    static WORLD: History = History { root: "Game", current: 1, layouts: &[], renames: &[("World", "size", "w")] };

    fn game(fields: &[(&str, Format)]) -> Registry {
        let fs = fields.iter().map(|(n, f)| Named { name: (*n).into(), value: f.clone() }).collect();
        Registry::from([("Game".to_string(), ContainerFormat::Struct(fs))])
    }

    /// Lists of numbers are copied whole when their type is the same and
    /// widened one by one when it is not.
    #[test]
    fn lists_of_numbers() {
        let list = |f: Format| Format::Seq(Box::new(f));
        let old = game(&[("a", list(Format::U8)), ("b", list(Format::I32)), ("c", list(Format::U8))]);
        let array = Format::TupleArray { content: Box::new(Format::U16), size: 3 };
        let new = game(&[("a", list(Format::U16)), ("b", list(Format::I32)), ("c", array), ("d", list(Format::U8))]);
        let body = bincode::serialize(&(vec![1u8, 255], vec![-7i32, 70_000], vec![9u8, 8])).unwrap();
        let want = bincode::serialize(&(vec![1u16, 255], vec![-7i32, 70_000], [9u16, 8, 0], Vec::<u8>::new())).unwrap();
        assert_eq!(WORLD.convert(&body, &old, &new).unwrap(), want);
        assert_eq!(WORLD.convert(&body, &old, &old).unwrap(), body);
        for cut in 0..body.len() {
            assert!(WORLD.convert(&body[..cut], &old, &new).is_err(), "cut at {cut}");
        }
        // a set of up to 32 players is the first word of one of any number
        let (old, new) = (game(&[("a", Format::U32)]), game(&[("a", list(Format::U64))]));
        let body = 0x8000_0001u32.to_le_bytes();
        let set = bincode::serialize(&vec![0x8000_0001u64]).unwrap();
        assert_eq!(WORLD.convert(&body, &old, &new).unwrap(), set);
        assert_eq!(WORLD.convert(&set, &new, &old).unwrap(), body);
        assert_eq!(WORLD.convert(&bincode::serialize(&Vec::<u64>::new()).unwrap(), &new, &old).unwrap(), [0; 4]);
    }

    /// A renamed field is found under its old name in old states and under
    /// its new one in current ones.
    #[test]
    fn renamed_fields() {
        let world = |n: &str| {
            let mut r = game(&[("world", Format::TypeName("World".into()))]);
            let f = Named { name: n.into(), value: Format::I32 };
            r.insert("World".into(), ContainerFormat::Struct(vec![f]));
            r
        };
        let body = 640i32.to_le_bytes();
        assert_eq!(WORLD.convert(&body, &world("size"), &world("w")).unwrap(), body);
        assert_eq!(WORLD.convert(&body, &world("w"), &world("w")).unwrap(), body);
    }
}
