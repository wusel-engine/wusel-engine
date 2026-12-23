// SPDX-License-Identifier: GPL-3.0-or-later

//! Values of any type by chance: a serde format that reads nothing but dice. Every order that
//! exists or will exist is tried with it, without a list to keep up to date. What a field is
//! called tells what is worth trying there; now and then it is nonsense all the same.

use serde::de::value::Error;
use serde::de::{DeserializeSeed, Deserializer, EnumAccess, Error as _, SeqAccess, VariantAccess, Visitor};
use serde::forward_to_deserialize_any;
use std::collections::BTreeMap;

/// splitmix64
#[derive(Clone)]
pub struct Rng(pub u64);

impl Rng {
    pub fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    /// 0 to `n` - 1; 0 for `n` = 0.
    pub fn below(&mut self, n: usize) -> usize {
        if n == 0 { 0 } else { (self.next() % n as u64) as usize }
    }

    pub fn percent(&mut self, p: usize) -> bool {
        self.below(100) < p
    }

    pub fn pick<'a, T>(&mut self, list: &'a [T]) -> Option<&'a T> {
        list.get(self.below(list.len()))
    }
}

/// What is there to be ordered about: numbers for the types and fields with these names.
#[derive(Default)]
pub struct Hints {
    /// Of a type (`MovableId`, `Pt`) or a field (`player`, `ids`): the numbers it is made of.
    pub known: BTreeMap<&'static str, Vec<Vec<i64>>>,
    /// Lists that must be this long to count, by field.
    pub lengths: Vec<(&'static str, usize)>,
}

pub struct Dice<'a> {
    pub rng: &'a mut Rng,
    pub hints: &'a Hints,
    field: &'static str,
}

/// A value by chance. An error only if the type refuses it.
pub fn random<T: serde::de::DeserializeOwned>(rng: &mut Rng, hints: &Hints) -> Result<T, Error> {
    T::deserialize(Dice { rng, hints, field: "" })
}

impl Dice<'_> {
    fn on(&mut self, field: &'static str) -> Dice<'_> {
        Dice { rng: self.rng, hints: self.hints, field }
    }

    fn known(&mut self, name: &str) -> Option<Vec<i64>> {
        let list = self.hints.known.get(name).filter(|l| !l.is_empty())?;
        if self.rng.percent(4) {
            return None;
        }
        self.rng.pick(list).cloned()
    }

    fn number(&mut self, least: i128, most: i128) -> i128 {
        if let Some(n) = self.known(self.field) {
            return i128::from(n[0]).clamp(least, most);
        }
        let n = match self.rng.below(20) {
            0..=9 => self.rng.below(10) as i128,
            10..=13 => self.rng.below(100) as i128,
            14 => -(self.rng.below(10) as i128),
            15 => most - self.rng.below(2) as i128,
            16 => least + self.rng.below(2) as i128,
            17 => self.rng.below(1000) as i128,
            _ => least + (i128::from(self.rng.next()) % (most - least + 1)),
        };
        n.clamp(least, most)
    }

    fn length(&mut self) -> usize {
        let right: Vec<usize> = self.hints.lengths.iter().filter(|l| l.0 == self.field).map(|l| l.1).collect();
        match self.rng.pick(&right) {
            Some(&n) if self.rng.percent(80) => n,
            _ => match self.rng.below(40) {
                0..=30 => 1 + self.rng.below(6),
                31 | 32 => 0,
                33..=38 => self.rng.below(40),
                _ => self.rng.below(3000),
            },
        }
    }
}

macro_rules! integers {
    ($($name:ident $visit:ident $t:ty),*) => {
        $(fn $name<V: Visitor<'de>>(mut self, v: V) -> Result<V::Value, Error> {
            let n = self.number(<$t>::MIN as i128, <$t>::MAX as i128);
            v.$visit(n as $t)
        })*
    };
}

impl<'de> Deserializer<'de> for Dice<'_> {
    type Error = Error;

    fn deserialize_any<V: Visitor<'de>>(self, _: V) -> Result<V::Value, Error> {
        Err(Error::custom("a type that does not say what it is"))
    }

    integers!(
        deserialize_i8 visit_i8 i8, deserialize_i16 visit_i16 i16, deserialize_i32 visit_i32 i32, deserialize_i64 visit_i64 i64,
        deserialize_u8 visit_u8 u8, deserialize_u16 visit_u16 u16, deserialize_u32 visit_u32 u32, deserialize_u64 visit_u64 u64
    );

    fn deserialize_bool<V: Visitor<'de>>(self, v: V) -> Result<V::Value, Error> {
        v.visit_bool(self.rng.percent(50))
    }

    fn deserialize_string<V: Visitor<'de>>(self, v: V) -> Result<V::Value, Error> {
        const WORDS: [&str; 8] = ["", "s4", "aijh", "jsettlers", "wl-steward", "nobody", "\u{0}\u{202e}ä", "../../x"];
        v.visit_str(WORDS[self.rng.below(WORDS.len())])
    }

    fn deserialize_option<V: Visitor<'de>>(self, v: V) -> Result<V::Value, Error> {
        if self.rng.percent(60) { v.visit_some(self) } else { v.visit_none() }
    }

    fn deserialize_unit<V: Visitor<'de>>(self, v: V) -> Result<V::Value, Error> {
        v.visit_unit()
    }

    fn deserialize_newtype_struct<V: Visitor<'de>>(mut self, name: &'static str, v: V) -> Result<V::Value, Error> {
        match self.known(name) {
            Some(n) => v.visit_newtype_struct(Number(n[0])),
            None => v.visit_newtype_struct(self),
        }
    }

    fn deserialize_seq<V: Visitor<'de>>(mut self, v: V) -> Result<V::Value, Error> {
        let left = self.length();
        v.visit_seq(Items { field: self.field, dice: self, left, names: &[] })
    }

    fn deserialize_tuple<V: Visitor<'de>>(self, len: usize, v: V) -> Result<V::Value, Error> {
        v.visit_seq(Items { field: self.field, dice: self, left: len, names: &[] })
    }

    fn deserialize_tuple_struct<V: Visitor<'de>>(self, _: &'static str, len: usize, v: V) -> Result<V::Value, Error> {
        self.deserialize_tuple(len, v)
    }

    fn deserialize_struct<V: Visitor<'de>>(mut self, name: &'static str, names: &'static [&'static str], v: V) -> Result<V::Value, Error> {
        match self.known(name) {
            Some(n) => v.visit_seq(Known(n.into_iter())),
            None => v.visit_seq(Items { field: "", dice: self, left: names.len(), names }),
        }
    }

    fn deserialize_enum<V: Visitor<'de>>(self, _: &'static str, variants: &'static [&'static str], v: V) -> Result<V::Value, Error> {
        let n = self.rng.below(variants.len()) as u32;
        v.visit_enum(Variant { dice: self, n })
    }

    forward_to_deserialize_any! { f32 f64 char str bytes byte_buf unit_struct map identifier ignored_any }

    fn is_human_readable(&self) -> bool {
        false
    }
}

struct Items<'a> {
    dice: Dice<'a>,
    left: usize,
    /// Of a struct; else `field` for all.
    names: &'static [&'static str],
    field: &'static str,
}

impl<'de> SeqAccess<'de> for Items<'_> {
    type Error = Error;

    fn next_element_seed<T: DeserializeSeed<'de>>(&mut self, seed: T) -> Result<Option<T::Value>, Error> {
        if self.left == 0 {
            return Ok(None);
        }
        let field = self.names.len().checked_sub(self.left).map_or(self.field, |i| self.names[i]);
        self.left -= 1;
        seed.deserialize(self.dice.on(field)).map(Some)
    }
}

/// The numbers of something that exists.
struct Known(std::vec::IntoIter<i64>);

impl<'de> SeqAccess<'de> for Known {
    type Error = Error;

    fn next_element_seed<T: DeserializeSeed<'de>>(&mut self, seed: T) -> Result<Option<T::Value>, Error> {
        self.0.next().map(|n| seed.deserialize(Number(n))).transpose()
    }
}

struct Number(i64);

impl<'de> Deserializer<'de> for Number {
    type Error = Error;

    fn deserialize_any<V: Visitor<'de>>(self, v: V) -> Result<V::Value, Error> {
        v.visit_i64(self.0)
    }

    forward_to_deserialize_any! {
        bool i8 i16 i32 i64 u8 u16 u32 u64 f32 f64 char str string bytes byte_buf option unit unit_struct
        newtype_struct seq tuple tuple_struct map struct enum identifier ignored_any
    }
}

struct Variant<'a> {
    dice: Dice<'a>,
    n: u32,
}

impl<'de, 'a> EnumAccess<'de> for Variant<'a> {
    type Error = Error;
    type Variant = Dice<'a>;

    fn variant_seed<V: DeserializeSeed<'de>>(self, seed: V) -> Result<(V::Value, Dice<'a>), Error> {
        let which: serde::de::value::U32Deserializer<Error> = serde::de::IntoDeserializer::into_deserializer(self.n);
        Ok((seed.deserialize(which)?, self.dice))
    }
}

impl<'de> VariantAccess<'de> for Dice<'_> {
    type Error = Error;

    fn unit_variant(self) -> Result<(), Error> {
        Ok(())
    }

    fn newtype_variant_seed<T: DeserializeSeed<'de>>(self, seed: T) -> Result<T::Value, Error> {
        seed.deserialize(self)
    }

    fn tuple_variant<V: Visitor<'de>>(self, len: usize, v: V) -> Result<V::Value, Error> {
        self.deserialize_tuple(len, v)
    }

    fn struct_variant<V: Visitor<'de>>(self, names: &'static [&'static str], v: V) -> Result<V::Value, Error> {
        v.visit_seq(Items { field: "", dice: self, left: names.len(), names })
    }
}
