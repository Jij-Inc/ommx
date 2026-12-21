//! Sparse affine (linear + constant) functions over [`VariableID`].

use crate::{Bound, Coefficient, DecisionVariable, IdKey, Scalar, SortedVecMap, VariableID};
use core::ops::{Add, Neg, Sub};

/// Error returned when constructing, combining, or evaluating a [`Linear`] function.
#[derive(Clone, Copy)]
#[cfg_attr(any(test, feature = "std-fmt"), derive(Debug, PartialEq, Eq))]
#[non_exhaustive]
pub enum LinearError {
    /// A constant term, state value, or intermediate arithmetic result was NaN
    /// or infinite.
    NonFinite,
    /// Evaluation referenced a [`VariableID`] not present in the provided state.
    MissingVariable(VariableID),
}

#[cfg(any(test, feature = "std-fmt"))]
impl core::fmt::Display for LinearError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            LinearError::NonFinite => f.write_str("linear expression produced a non-finite value"),
            LinearError::MissingVariable(id) => {
                write!(f, "decision variable {id} not found in state")
            }
        }
    }
}

#[cfg(any(test, feature = "std-fmt"))]
impl std::error::Error for LinearError {}

/// A sparse affine function `c + Σ_i a_i x_i` over [`VariableID`].
///
/// Separating the constant term from `terms` mirrors `OMMXProof.Affine` and
/// avoids a sentinel monomial key inside the term map.
///
/// # Invariants
/// - `constant.is_finite()` is always `true`.
/// - `terms` is a strictly ascending [`SortedVecMap`] of finite, non-zero
///   [`Coefficient`]s (terms that cancel to zero are removed).
///
/// Enforced by [`Linear::zero`], [`Linear::constant`], [`Linear::single_term`],
/// [`Linear::add_term`], and all algebraic operations.
#[derive(Clone)]
#[cfg_attr(any(test, feature = "std-fmt"), derive(Debug, PartialEq, Eq))]
pub struct Linear<N> {
    terms: SortedVecMap<VariableID, Coefficient<N>>,
    constant: N,
}

impl<N: Scalar> Default for Linear<N> {
    fn default() -> Self {
        Self::zero()
    }
}

impl<N: Scalar> Linear<N> {
    /// Construct the identically zero affine function (`0`).
    pub fn zero() -> Self {
        Self {
            terms: SortedVecMap::new(),
            constant: N::zero(),
        }
    }

    /// Construct a constant affine function (`c`), rejecting non-finite values.
    pub fn constant(c: N) -> Result<Self, LinearError> {
        if !c.is_finite() {
            return Err(LinearError::NonFinite);
        }
        Ok(Self {
            terms: SortedVecMap::new(),
            constant: c,
        })
    }

    /// Construct a single-variable linear term (`coeff * var`).
    pub fn single_term(var: VariableID, coeff: Coefficient<N>) -> Self {
        let mut terms = SortedVecMap::new();
        terms.insert(var, coeff);
        Self {
            terms,
            constant: N::zero(),
        }
    }

    /// Add `coeff * var` into `self` in place.
    ///
    /// If `var` is already present, merges the coefficients; exact cancellation
    /// removes the entry, and non-finite overflow returns `Err(LinearError::NonFinite)`
    /// without mutating `self`.
    pub fn add_term(&mut self, var: VariableID, coeff: Coefficient<N>) -> Result<(), LinearError> {
        let updated = match self.terms.get(var) {
            Some(existing) => match existing.add_ref(&coeff) {
                Ok(opt) => opt,
                Err(_) => return Err(LinearError::NonFinite),
            },
            None => Some(coeff),
        };
        match updated {
            Some(c) => {
                self.terms.insert(var, c);
            }
            None => {
                self.terms.remove(var);
            }
        }
        Ok(())
    }

    /// Borrow the strictly sorted map of non-zero variable terms.
    pub fn terms(&self) -> &SortedVecMap<VariableID, Coefficient<N>> {
        &self.terms
    }

    /// Borrow the constant term.
    pub fn constant_term(&self) -> &N {
        &self.constant
    }

    /// Returns `true` iff this function has no variable terms and `constant == 0`.
    pub fn is_zero(&self) -> bool {
        self.terms.is_empty() && self.constant.is_zero()
    }

    /// Negate every term and the constant (`-self`).
    pub fn neg_ref(&self) -> Self {
        let slice = self.terms.as_slice();
        let mut next_terms = SortedVecMap::new();
        let mut i: usize = 0;
        while i < slice.len() {
            let (var_id, coeff) = &slice[i];
            next_terms.try_push_ascending(*var_id, coeff.neg_ref());
            i += 1;
        }
        Self {
            terms: next_terms,
            constant: self.constant.neg_ref(),
        }
    }

    /// Add two affine functions (`self + rhs`) via a single-pass sorted merge.
    ///
    /// Cancelled terms are omitted; non-finite overflow returns
    /// `Err(LinearError::NonFinite)`.
    pub fn add_ref(&self, rhs: &Self) -> Result<Self, LinearError> {
        let constant = self.constant.add_ref(&rhs.constant);
        if !constant.is_finite() {
            return Err(LinearError::NonFinite);
        }

        let lhs_slice = self.terms.as_slice();
        let rhs_slice = rhs.terms.as_slice();
        let mut merged = SortedVecMap::new();
        let mut i: usize = 0;
        let mut j: usize = 0;

        while i < lhs_slice.len() && j < rhs_slice.len() {
            let (lk, lv) = &lhs_slice[i];
            let (rk, rv) = &rhs_slice[j];
            let lid = lk.raw_id();
            let rid = rk.raw_id();
            if lid < rid {
                merged.try_push_ascending(*lk, lv.clone());
                i += 1;
            } else if rid < lid {
                merged.try_push_ascending(*rk, rv.clone());
                j += 1;
            } else {
                match lv.add_ref(rv) {
                    Ok(Some(sum)) => {
                        merged.try_push_ascending(*lk, sum);
                    }
                    Ok(None) => {}
                    Err(_) => return Err(LinearError::NonFinite),
                }
                i += 1;
                j += 1;
            }
        }

        while i < lhs_slice.len() {
            let (lk, lv) = &lhs_slice[i];
            merged.try_push_ascending(*lk, lv.clone());
            i += 1;
        }

        while j < rhs_slice.len() {
            let (rk, rv) = &rhs_slice[j];
            merged.try_push_ascending(*rk, rv.clone());
            j += 1;
        }

        Ok(Self {
            terms: merged,
            constant,
        })
    }

    /// Subtract two affine functions (`self - rhs`).
    pub fn sub_ref(&self, rhs: &Self) -> Result<Self, LinearError> {
        let neg_rhs = rhs.neg_ref();
        self.add_ref(&neg_rhs)
    }

    /// Scale this affine function by `factor` (`factor * self`).
    ///
    /// Rejects non-finite `factor` or overflowing products; returns
    /// [`Linear::zero`] when `factor.is_zero()`.
    pub fn scale_ref(&self, factor: &N) -> Result<Self, LinearError> {
        if !factor.is_finite() {
            return Err(LinearError::NonFinite);
        }
        if factor.is_zero() {
            return Ok(Self::zero());
        }
        let factor_coeff = match Coefficient::try_new(factor.clone()) {
            Ok(c) => c,
            Err(_) => return Err(LinearError::NonFinite),
        };
        let constant = self.constant.mul_ref(factor);
        if !constant.is_finite() {
            return Err(LinearError::NonFinite);
        }

        let slice = self.terms.as_slice();
        let mut scaled = SortedVecMap::new();
        let mut i: usize = 0;
        while i < slice.len() {
            let (var_id, coeff) = &slice[i];
            match coeff.mul_ref(&factor_coeff) {
                Ok(Some(prod)) => {
                    scaled.try_push_ascending(*var_id, prod);
                }
                Ok(None) => {}
                Err(_) => return Err(LinearError::NonFinite),
            }
            i += 1;
        }

        Ok(Self {
            terms: scaled,
            constant,
        })
    }

    /// Evaluate `(Σ_i coeff_i * state[var_i]) + constant`.
    ///
    /// Returns [`LinearError::MissingVariable`] if any referenced variable is
    /// absent from `state`, or [`LinearError::NonFinite`] if any state value,
    /// product, or partial sum is non-finite.
    pub fn evaluate(&self, state: &SortedVecMap<VariableID, N>) -> Result<N, LinearError> {
        let slice = self.terms.as_slice();
        let mut acc = N::zero();
        let mut i: usize = 0;
        while i < slice.len() {
            let (var_id, coeff) = &slice[i];
            let val = match state.get(*var_id) {
                Some(v) => v,
                None => return Err(LinearError::MissingVariable(*var_id)),
            };
            if !val.is_finite() {
                return Err(LinearError::NonFinite);
            }
            let prod = coeff.value().mul_ref(val);
            if !prod.is_finite() {
                return Err(LinearError::NonFinite);
            }
            let next_acc = acc.add_ref(&prod);
            if !next_acc.is_finite() {
                return Err(LinearError::NonFinite);
            }
            acc = next_acc;
            i += 1;
        }
        let total = acc.add_ref(&self.constant);
        if !total.is_finite() {
            return Err(LinearError::NonFinite);
        }
        Ok(total)
    }

    /// Compute a sound interval bound on this affine function over `variables`.
    ///
    /// Starts from `[constant, constant]` and accumulates `coeff * bound(var)`
    /// for each term in ascending `VariableID` order (treating any variable not
    /// present in `variables` as [`Bound::unbounded`], matching
    /// `ommx::Function::evaluate_bound` and `OMMXProof.Affine.evaluateBound`).
    pub fn evaluate_bound(
        &self,
        variables: &SortedVecMap<VariableID, DecisionVariable<N>>,
    ) -> Result<Bound<N>, LinearError> {
        let init = match Bound::point(self.constant.clone()) {
            Ok(b) => b,
            Err(_) => return Err(LinearError::NonFinite),
        };
        evaluate_bound_terms(self.terms.as_slice(), variables, init)
    }
}

fn scale_term_bound<N: Scalar>(
    variables: &SortedVecMap<VariableID, DecisionVariable<N>>,
    var_id: VariableID,
    coeff: &Coefficient<N>,
) -> Result<Bound<N>, LinearError> {
    if let Some(dv) = variables.get(var_id) {
        match dv.bound().scale_ref(coeff.value()) {
            Ok(b) => return Ok(b),
            Err(_) => return Err(LinearError::NonFinite),
        }
    }
    let unbounded: Bound<N> = Bound::unbounded();
    match unbounded.scale_ref(coeff.value()) {
        Ok(b) => Ok(b),
        Err(_) => Err(LinearError::NonFinite),
    }
}

fn evaluate_bound_terms<N: Scalar>(
    terms: &[(VariableID, Coefficient<N>)],
    variables: &SortedVecMap<VariableID, DecisionVariable<N>>,
    mut acc: Bound<N>,
) -> Result<Bound<N>, LinearError> {
    let mut i: usize = 0;
    while i < terms.len() {
        let (var_id, coeff) = &terms[i];
        let scaled = scale_term_bound(variables, *var_id, coeff)?;
        acc = match acc.add_ref(&scaled) {
            Ok(b) => b,
            Err(_) => return Err(LinearError::NonFinite),
        };
        i += 1;
    }
    Ok(acc)
}

impl<N: Scalar> Neg for Linear<N> {
    type Output = Self;

    fn neg(self) -> Self::Output {
        self.neg_ref()
    }
}

impl<N: Scalar> Add for Linear<N> {
    type Output = Result<Self, LinearError>;

    fn add(self, rhs: Self) -> Self::Output {
        self.add_ref(&rhs)
    }
}

impl<N: Scalar> Sub for Linear<N> {
    type Output = Result<Self, LinearError>;

    fn sub(self, rhs: Self) -> Self::Output {
        self.sub_ref(&rhs)
    }
}
