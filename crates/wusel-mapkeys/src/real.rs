// SPDX-License-Identifier: GPL-3.0-or-later

//! Numbers with 24 binary digits, cut toward zero after every operation.
//!
//! The original calculates like this, and a point of a map can move by one if
//! a single digit is different. Whole numbers do the work, so that every
//! machine gets the same.

use std::cmp::Ordering;
use std::ops::{Add, Div, Mul, Sub};

const DIGITS: u32 = 24;

/// `m · 2^e`; `m` has exactly 24 digits, or is 0.
#[derive(Debug, Clone, Copy)]
pub struct Real {
    m: i64,
    e: i32,
}

impl Real {
    /// 0.15, the nearest one there is (a little more than that).
    pub const PART: Real = Real { m: 0x99_999A, e: -26 };
    pub const HALF: Real = Real { m: 1 << 23, e: -24 };

    fn new(m: i128, e: i32) -> Real {
        if m == 0 {
            return Real { m: 0, e: 0 };
        }
        let size = m.unsigned_abs();
        let digits = 128 - size.leading_zeros();
        let (size, e) = match digits.checked_sub(DIGITS) {
            Some(more) => (size >> more, e + more as i32),
            None => (size << (DIGITS - digits), e - (DIGITS - digits) as i32),
        };
        let size = size as i64;
        Real { m: if m < 0 { -size } else { size }, e }
    }

    pub fn abs(self) -> Real {
        Real { m: self.m.abs(), ..self }
    }

    /// The whole part.
    pub fn cut(self) -> i32 {
        let size = self.m.unsigned_abs();
        let whole = match self.e {
            0.. => size.checked_shl(self.e as u32).filter(|_| self.e < 32).unwrap_or(u64::MAX),
            _ => size.checked_shr(self.e.unsigned_abs()).unwrap_or(0),
        };
        let whole = whole.min(i32::MAX as u64) as i32;
        if self.m < 0 { -whole } else { whole }
    }
}

impl From<i32> for Real {
    fn from(n: i32) -> Real {
        Real::new(n.into(), 0)
    }
}

impl Add for Real {
    type Output = Real;
    fn add(self, other: Real) -> Real {
        let (a, b) = if self.m != 0 && (other.m == 0 || self.e >= other.e) { (self, other) } else { (other, self) };
        if b.m == 0 {
            return a;
        }
        match a.e - b.e {
            d @ 0..=64 => Real::new((i128::from(a.m) << d) + i128::from(b.m), b.e),
            // too small to be seen, but not nothing
            _ => Real::new((i128::from(a.m) << 64) + i128::from(b.m.signum()), a.e - 64),
        }
    }
}

impl Sub for Real {
    type Output = Real;
    fn sub(self, other: Real) -> Real {
        self + Real { m: -other.m, ..other }
    }
}

impl Mul for Real {
    type Output = Real;
    fn mul(self, other: Real) -> Real {
        Real::new(i128::from(self.m) * i128::from(other.m), self.e + other.e)
    }
}

impl Div for Real {
    type Output = Real;
    /// (Nothing here ever divides by 0; it would give 0.)
    fn div(self, other: Real) -> Real {
        if other.m == 0 {
            return other;
        }
        Real::new((i128::from(self.m) << 40) / i128::from(other.m), self.e - other.e - 40)
    }
}

macro_rules! with_whole_numbers {
    ($($op:ident $f:ident),*) => {$(
        impl $op<i32> for Real {
            type Output = Real;
            fn $f(self, other: i32) -> Real {
                $op::$f(self, Real::from(other))
            }
        }
    )*};
}
with_whole_numbers!(Add add, Sub sub, Mul mul, Div div);

impl PartialEq for Real {
    fn eq(&self, other: &Real) -> bool {
        self.cmp_to(*other) == Ordering::Equal
    }
}

impl PartialOrd for Real {
    fn partial_cmp(&self, other: &Real) -> Option<Ordering> {
        Some(self.cmp_to(*other))
    }
}

impl Real {
    fn cmp_to(self, other: Real) -> Ordering {
        (self - other).m.cmp(&0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seen(r: Real) -> f64 {
        r.m as f64 * f64::from(r.e).exp2()
    }

    /// The largest number with 24 digits that is not beyond `x`.
    fn cut(x: f64) -> f64 {
        f64::from_bits(x.to_bits() & !((1 << 29) - 1))
    }

    #[test]
    fn every_operation_is_cut() {
        let mut s = 7u32;
        let mut next = |n: u32| {
            s = s.wrapping_mul(1_812_433_253).wrapping_add(1);
            ((s >> 12) % n) as i32
        };
        for _ in 0..50_000 {
            let (a, b, c) = (Real::from(next(2048) - 1024), Real::from(next(1024) + 1), Real::from(next(300) - 150));
            let q = a / b;
            // (a quotient with 53 digits can only be wrong here if it is a hair below one with 24)
            assert_eq!(seen(q), cut(seen(a) / seen(b)));
            // sums and products of such numbers fit into 53 digits
            assert_eq!(seen(q * c), cut(seen(q) * seen(c)));
            if seen(q).abs() > 0.001 {
                assert_eq!(seen(q + c), cut(seen(q) + seen(c)));
                assert_eq!(seen(c - q), cut(seen(c) - seen(q)));
            }
            assert_eq!((q * c).cut(), seen(q * c) as i32);
            assert_eq!(q < c, seen(q) < seen(c));
        }
        assert_eq!(seen(Real::PART), f64::from(0.15f32));
        assert_eq!(seen(Real::HALF), 0.5);
        assert_eq!(Real::from(16_777_217).cut(), 16_777_216);
        assert_eq!(Real::from(i32::MIN).cut(), -i32::MAX);
    }

    #[test]
    fn a_size_that_does_not_divide() {
        // 476 / 12 is 39.66666…, three times that is less than 119
        let s = Real::from(476) / 12;
        assert_eq!((s * 3 + 50).cut(), 168);
        assert_eq!((Real::from(9) / 10 * 100).cut(), 89);
        let tiny = Real::from(1) / 1_000_000 / 1_000_000 / 1_000_000 / 1_000_000;
        assert_eq!((Real::from(5) - tiny).cut(), 4);
        assert_eq!((Real::from(5) + tiny).cut(), 5);
        assert_eq!((Real::from(-5) + tiny).cut(), -4);
    }
}
