use crate::Scalar;
use num::{BigRational, ToPrimitive};

#[cfg(feature = "f64")]
impl Scalar for f64 {
    #[inline]
    fn zero() -> Self {
        0.0
    }

    #[inline]
    fn one() -> Self {
        1.0
    }

    #[inline]
    fn is_zero(&self) -> bool {
        *self == 0.0
    }

    #[inline]
    fn is_finite(&self) -> bool {
        f64::is_finite(*self)
    }

    #[inline]
    fn neg_ref(&self) -> Self {
        -*self
    }

    #[inline]
    fn abs_ref(&self) -> Self {
        f64::abs(*self)
    }

    #[inline]
    fn add_ref(&self, rhs: &Self) -> Self {
        *self + *rhs
    }

    #[inline]
    fn sub_ref(&self, rhs: &Self) -> Self {
        *self - *rhs
    }

    #[inline]
    fn mul_ref(&self, rhs: &Self) -> Self {
        *self * *rhs
    }

    #[inline]
    fn eq_ref(&self, rhs: &Self) -> bool {
        *self == *rhs
    }

    #[inline]
    fn le_ref(&self, rhs: &Self) -> bool {
        *self <= *rhs
    }

    #[inline]
    fn lt_ref(&self, rhs: &Self) -> bool {
        *self < *rhs
    }

    #[inline]
    fn div_outward_upper(&self, denom_pos: &Self, floor_to_int: bool) -> Option<Self> {
        if !self.is_finite() || !denom_pos.is_finite() || *denom_pos <= 0.0 {
            return None;
        }
        if *self == 0.0 {
            return Some(0.0);
        }
        // Exact IEEE-754 fast path: when `|self| >= 1e-290` (> 2^-964) and `q = self / denom_pos`
        // is finite, `q * denom_pos` is within 1 ULP of `self`, so any nonzero real remainder
        // `self - q * denom_pos` has magnitude >= 2^-1071 > 2^-1074 (subnormal ULP) and cannot
        // underflow to 0.0 in fused multiply-add. Thus `rem == 0.0` iff `q == self / denom_pos`
        // exactly in R, and `rem > 0.0` iff `q < self / denom_pos` in R.
        let q = *self / *denom_pos;
        if q.is_finite() && self.abs() >= 1.0e-290 && q.abs() >= 1.0e-290 {
            let rem = (-q).mul_add(*denom_pos, *self);
            if rem == 0.0 {
                if floor_to_int {
                    let f = q.floor();
                    return Some(if f == 0.0 { 0.0 } else { f });
                }
                if *self > 0.0 && q <= 0.0 {
                    return None;
                }
                return Some(if q == 0.0 { 0.0 } else { q });
            } else if !floor_to_int && rem.is_finite() {
                if *self > 0.0 && q <= 0.0 {
                    return None;
                }
                let outward = if rem > 0.0 { q.next_up() } else { q };
                if !outward.is_finite() {
                    return None;
                }
                return Some(if outward == 0.0 { 0.0 } else { outward });
            }
        }
        let num = BigRational::from_float(*self)?;
        let den = BigRational::from_float(*denom_pos)?;
        let mut endpoint = num / den;
        if floor_to_int {
            endpoint = endpoint.floor();
        }
        let mut outward = endpoint.to_f64().filter(|value| value.is_finite())?;
        if !floor_to_int && *self > 0.0 && outward <= 0.0 {
            return None;
        }
        if BigRational::from_float(outward)? < endpoint {
            outward = outward.next_up();
            if !outward.is_finite() {
                return None;
            }
        }
        Some(if outward == 0.0 { 0.0 } else { outward })
    }

    #[inline]
    fn floor_ref(&self) -> Option<Self> {
        if !self.is_finite() {
            return None;
        }
        let f = self.floor();
        Some(if f == 0.0 { 0.0 } else { f })
    }

    #[inline]
    fn product_le(&self, rhs: &Self, bound: &Self) -> bool {
        if !self.is_finite() || !rhs.is_finite() || !bound.is_finite() {
            return false;
        }
        if *self == 0.0 || *rhs == 0.0 {
            return 0.0 <= *bound;
        }
        // Exact IEEE-754 fast path by monotonicity of round-to-nearest-even `RN`:
        // for any finite `p = RN(a * b)` and finite `c`, `p < c` implies `a * b < c`
        // (else `RN(a * b) >= RN(c) = c > p`) and `p > c` implies `a * b > c`.
        // When `p == c` and `|p| >= 1e-290`, `err = fma(a, b, -p)` is exact in R
        // (cannot underflow a nonzero residual), so `a * b <= p` iff `err <= 0.0`.
        let p = *self * *rhs;
        if p.is_finite() {
            if p < *bound {
                return true;
            }
            if p > *bound {
                return false;
            }
            if p.abs() >= 1.0e-290 {
                return self.mul_add(*rhs, -p) <= 0.0;
            }
        }
        let (Some(a), Some(b), Some(c)) = (
            BigRational::from_float(*self),
            BigRational::from_float(*rhs),
            BigRational::from_float(*bound),
        ) else {
            return false;
        };
        a * b <= c
    }
}

#[cfg(feature = "f32")]
impl Scalar for f32 {
    #[inline]
    fn zero() -> Self {
        0.0
    }

    #[inline]
    fn one() -> Self {
        1.0
    }

    #[inline]
    fn is_zero(&self) -> bool {
        *self == 0.0
    }

    #[inline]
    fn is_finite(&self) -> bool {
        f32::is_finite(*self)
    }

    #[inline]
    fn neg_ref(&self) -> Self {
        -*self
    }

    #[inline]
    fn abs_ref(&self) -> Self {
        f32::abs(*self)
    }

    #[inline]
    fn add_ref(&self, rhs: &Self) -> Self {
        *self + *rhs
    }

    #[inline]
    fn sub_ref(&self, rhs: &Self) -> Self {
        *self - *rhs
    }

    #[inline]
    fn mul_ref(&self, rhs: &Self) -> Self {
        *self * *rhs
    }

    #[inline]
    fn eq_ref(&self, rhs: &Self) -> bool {
        *self == *rhs
    }

    #[inline]
    fn le_ref(&self, rhs: &Self) -> bool {
        *self <= *rhs
    }

    #[inline]
    fn lt_ref(&self, rhs: &Self) -> bool {
        *self < *rhs
    }

    fn div_outward_upper(&self, denom_pos: &Self, floor_to_int: bool) -> Option<Self> {
        if !self.is_finite() || !denom_pos.is_finite() || *denom_pos <= 0.0 {
            return None;
        }
        if *self == 0.0 {
            return Some(0.0);
        }
        let num = BigRational::from_float(*self)?;
        let den = BigRational::from_float(*denom_pos)?;
        let mut endpoint = num / den;
        if floor_to_int {
            endpoint = endpoint.floor();
        }
        let mut outward = endpoint.to_f32().filter(|value| value.is_finite())?;
        if !floor_to_int && *self > 0.0 && outward <= 0.0 {
            return None;
        }
        if BigRational::from_float(outward)? < endpoint {
            outward = outward.next_up();
            if !outward.is_finite() {
                return None;
            }
        }
        Some(if outward == 0.0 { 0.0 } else { outward })
    }

    #[inline]
    fn floor_ref(&self) -> Option<Self> {
        if !self.is_finite() {
            return None;
        }
        let f = self.floor();
        Some(if f == 0.0 { 0.0 } else { f })
    }

    fn product_le(&self, rhs: &Self, bound: &Self) -> bool {
        if !self.is_finite() || !rhs.is_finite() || !bound.is_finite() {
            return false;
        }
        let (Some(a), Some(b), Some(c)) = (
            BigRational::from_float(*self),
            BigRational::from_float(*rhs),
            BigRational::from_float(*bound),
        ) else {
            return false;
        };
        a * b <= c
    }
}
