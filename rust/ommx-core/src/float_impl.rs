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
