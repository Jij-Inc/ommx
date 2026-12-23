//! Typed numeric identifiers for decision variables and constraints.

/// Lightweight key trait backed by a primitive `u64` identifier.
///
/// Using `raw_id()` / `from_raw()` for key ordering keeps [`crate::OrderedMap`]
/// and [`crate::OrderedSet`] backed directly by `std::collections::BTreeMap<u64, V>`
/// and `BTreeSet<u64>` without layered `PartialEq`/`Ord` trait dictionaries in
/// Aeneas extraction.
pub trait IdKey: Copy {
    /// Underlying numeric identifier.
    fn raw_id(self) -> u64;
    /// Reconstruct a typed key from its underlying raw `u64`.
    fn from_raw(raw: u64) -> Self;
}

/// Unique numeric identifier of a decision variable within an instance.
#[derive(Clone, Copy, PartialEq, Eq)]
#[cfg_attr(any(test, feature = "std-fmt"), derive(Debug, PartialOrd, Ord, Hash))]
pub struct VariableID(u64);

impl VariableID {
    /// Construct a `VariableID` from a raw `u64`.
    #[inline]
    pub fn new(raw: u64) -> Self {
        Self(raw)
    }

    /// Return the underlying raw `u64`.
    #[inline]
    pub fn into_inner(self) -> u64 {
        self.0
    }
}

impl From<u64> for VariableID {
    #[inline]
    fn from(raw: u64) -> Self {
        Self(raw)
    }
}

impl From<VariableID> for u64 {
    #[inline]
    fn from(value: VariableID) -> Self {
        value.0
    }
}

impl IdKey for VariableID {
    #[inline]
    fn raw_id(self) -> u64 {
        self.0
    }

    #[inline]
    fn from_raw(raw: u64) -> Self {
        Self(raw)
    }
}

#[cfg(any(test, feature = "std-fmt"))]
impl core::fmt::Display for VariableID {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "VariableID({})", self.0)
    }
}

/// Unique numeric identifier of a regular constraint within an instance.
#[derive(Clone, Copy, PartialEq, Eq)]
#[cfg_attr(any(test, feature = "std-fmt"), derive(Debug, PartialOrd, Ord, Hash))]
pub struct ConstraintID(u64);

impl ConstraintID {
    /// Construct a `ConstraintID` from a raw `u64`.
    #[inline]
    pub fn new(raw: u64) -> Self {
        Self(raw)
    }

    /// Return the underlying raw `u64`.
    #[inline]
    pub fn into_inner(self) -> u64 {
        self.0
    }
}

impl From<u64> for ConstraintID {
    #[inline]
    fn from(raw: u64) -> Self {
        Self(raw)
    }
}

impl From<ConstraintID> for u64 {
    #[inline]
    fn from(value: ConstraintID) -> Self {
        value.0
    }
}

impl IdKey for ConstraintID {
    #[inline]
    fn raw_id(self) -> u64 {
        self.0
    }

    #[inline]
    fn from_raw(raw: u64) -> Self {
        Self(raw)
    }
}

#[cfg(any(test, feature = "std-fmt"))]
impl core::fmt::Display for ConstraintID {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "ConstraintID({})", self.0)
    }
}

/// Unique numeric identifier of an indicator constraint within an instance.
#[derive(Clone, Copy, PartialEq, Eq)]
#[cfg_attr(any(test, feature = "std-fmt"), derive(Debug, PartialOrd, Ord, Hash))]
pub struct IndicatorConstraintID(u64);

impl IndicatorConstraintID {
    /// Construct an `IndicatorConstraintID` from a raw `u64`.
    pub fn new(raw: u64) -> Self {
        Self(raw)
    }

    /// Return the underlying raw `u64`.
    pub fn into_inner(self) -> u64 {
        self.0
    }
}

impl From<u64> for IndicatorConstraintID {
    fn from(raw: u64) -> Self {
        Self(raw)
    }
}

impl From<IndicatorConstraintID> for u64 {
    fn from(value: IndicatorConstraintID) -> Self {
        value.0
    }
}

impl IdKey for IndicatorConstraintID {
    fn raw_id(self) -> u64 {
        self.0
    }

    fn from_raw(raw: u64) -> Self {
        Self(raw)
    }
}

#[cfg(any(test, feature = "std-fmt"))]
impl core::fmt::Display for IndicatorConstraintID {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "IndicatorConstraintID({})", self.0)
    }
}

/// Unique numeric identifier of a one-hot constraint within an instance.
#[derive(Clone, Copy, PartialEq, Eq)]
#[cfg_attr(any(test, feature = "std-fmt"), derive(Debug, PartialOrd, Ord, Hash))]
pub struct OneHotConstraintID(u64);

impl OneHotConstraintID {
    /// Construct a `OneHotConstraintID` from a raw `u64`.
    pub fn new(raw: u64) -> Self {
        Self(raw)
    }

    /// Return the underlying raw `u64`.
    pub fn into_inner(self) -> u64 {
        self.0
    }
}

impl From<u64> for OneHotConstraintID {
    fn from(raw: u64) -> Self {
        Self(raw)
    }
}

impl From<OneHotConstraintID> for u64 {
    fn from(value: OneHotConstraintID) -> Self {
        value.0
    }
}

impl IdKey for OneHotConstraintID {
    fn raw_id(self) -> u64 {
        self.0
    }

    fn from_raw(raw: u64) -> Self {
        Self(raw)
    }
}

#[cfg(any(test, feature = "std-fmt"))]
impl core::fmt::Display for OneHotConstraintID {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "OneHotConstraintID({})", self.0)
    }
}

/// Unique numeric identifier of an SOS1 constraint within an instance.
#[derive(Clone, Copy, PartialEq, Eq)]
#[cfg_attr(any(test, feature = "std-fmt"), derive(Debug, PartialOrd, Ord, Hash))]
pub struct Sos1ConstraintID(u64);

impl Sos1ConstraintID {
    /// Construct a `Sos1ConstraintID` from a raw `u64`.
    pub fn new(raw: u64) -> Self {
        Self(raw)
    }

    /// Return the underlying raw `u64`.
    pub fn into_inner(self) -> u64 {
        self.0
    }
}

impl From<u64> for Sos1ConstraintID {
    fn from(raw: u64) -> Self {
        Self(raw)
    }
}

impl From<Sos1ConstraintID> for u64 {
    fn from(value: Sos1ConstraintID) -> Self {
        value.0
    }
}

impl IdKey for Sos1ConstraintID {
    fn raw_id(self) -> u64 {
        self.0
    }

    fn from_raw(raw: u64) -> Self {
        Self(raw)
    }
}

#[cfg(any(test, feature = "std-fmt"))]
impl core::fmt::Display for Sos1ConstraintID {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "Sos1ConstraintID({})", self.0)
    }
}
