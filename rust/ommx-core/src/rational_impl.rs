use crate::Scalar;
use num::{BigRational, One, Signed, Zero};

impl Scalar for BigRational {
    #[inline]
    fn zero() -> Self {
        <BigRational as Zero>::zero()
    }

    #[inline]
    fn one() -> Self {
        <BigRational as One>::one()
    }

    #[inline]
    fn is_zero(&self) -> bool {
        <BigRational as Zero>::is_zero(self)
    }

    #[inline]
    fn is_finite(&self) -> bool {
        true
    }

    #[inline]
    fn neg_ref(&self) -> Self {
        -self
    }

    #[inline]
    fn abs_ref(&self) -> Self {
        self.abs()
    }

    #[inline]
    fn add_ref(&self, rhs: &Self) -> Self {
        self + rhs
    }

    #[inline]
    fn sub_ref(&self, rhs: &Self) -> Self {
        self - rhs
    }

    #[inline]
    fn mul_ref(&self, rhs: &Self) -> Self {
        self * rhs
    }

    #[inline]
    fn eq_ref(&self, rhs: &Self) -> bool {
        self == rhs
    }

    #[inline]
    fn le_ref(&self, rhs: &Self) -> bool {
        self <= rhs
    }

    #[inline]
    fn lt_ref(&self, rhs: &Self) -> bool {
        self < rhs
    }

    #[inline]
    fn div_outward_upper(&self, denom_pos: &Self, floor_to_int: bool) -> Option<Self> {
        if !denom_pos.is_positive() {
            return None;
        }
        let q = self / denom_pos;
        Some(if floor_to_int { q.floor() } else { q })
    }

    #[inline]
    fn floor_ref(&self) -> Option<Self> {
        Some(self.floor())
    }

    #[inline]
    fn product_le(&self, rhs: &Self, bound: &Self) -> bool {
        (self * rhs) <= *bound
    }
}
