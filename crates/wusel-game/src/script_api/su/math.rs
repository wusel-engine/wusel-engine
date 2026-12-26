// SPDX-License-Identifier: GPL-3.0-or-later
// Names, arguments and answers: the script library of the Settlers United plugin, MIT,
// Copyright (c) 2021 Settlers United.

//! `SU.Math`. Every machine has to come to the very same number, so none of it comes from the
//! system.

use super::*;

fn x(v: f64) -> Vec<Value> {
    vec![Value::Num(v)]
}

macro_rules! of_one {
    ($($name:ident: $f:path),* $(,)?) => {
        $(pub(super) fn $name(_: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
            x($f(a.num(0)))
        })*
    };
}

of_one! {
    abs: libm::fabs,
    acos: libm::acos,
    acosh: libm::acosh,
    asin: libm::asin,
    asinh: libm::asinh,
    atan: libm::atan,
    atanh: libm::atanh,
    ceil: libm::ceil,
    cos: libm::cos,
    cosh: libm::cosh,
    exp: libm::exp,
    floor: libm::floor,
    log10: libm::log10,
    round: libm::round,
    sin: libm::sin,
    sinh: libm::sinh,
    sqrt: libm::sqrt,
    tan: libm::tan,
    tanh: libm::tanh,
    deg: degrees,
    rad: radians,
}

fn degrees(v: f64) -> f64 {
    v * 180.0 / std::f64::consts::PI
}

fn radians(v: f64) -> f64 {
    v * std::f64::consts::PI / 180.0
}

pub(super) fn atan2(_: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    x(libm::atan2(a.num(0), a.num(1)))
}

pub(super) fn fmod(_: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    x(libm::fmod(a.num(0), a.num(1)))
}

pub(super) fn pow(_: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    x(libm::pow(a.num(0), a.num(1)))
}

/// `log(x, base = e)`
pub(super) fn log(_: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    x(match a.len() {
        0 | 1 => libm::log(a.num(0)),
        _ if a.num(1) == 10.0 => libm::log10(a.num(0)),
        _ => libm::log(a.num(0)) / libm::log(a.num(1)),
    })
}

/// `clamp(value, least, most)`
pub(super) fn clamp(_: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    let (mut v, least, most) = (a.num(0), a.num(1), a.num(2));
    if v < least {
        v = least;
    }
    if v > most {
        v = most;
    }
    x(v)
}

fn best(a: &A, is_better: fn(f64, f64) -> bool) -> Vec<Value> {
    let all = (0..a.len()).map(|k| a.num(k));
    all.reduce(|best, v| if is_better(v, best) { v } else { best }).map_or_else(none, x)
}

pub(super) fn max(_: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    best(a, |v, best| v > best)
}

pub(super) fn min(_: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    best(a, |v, best| v < best)
}

/// The rest of whole numbers.
pub(super) fn modulo(_: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    n(a.i(0).checked_rem(a.i(1)).unwrap_or(0))
}

pub(super) fn sign(_: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    let v = a.num(0);
    n(i32::from(v > 0.0) - i32::from(v < 0.0))
}

pub(super) fn is_inf(_: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    b(a.num(0).is_infinite())
}

pub(super) fn is_nan(_: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    b(a.num(0).is_nan())
}
