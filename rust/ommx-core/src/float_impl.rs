use crate::Scalar;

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
}
