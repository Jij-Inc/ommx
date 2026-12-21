//! Sparse affine (linear + constant) functions over [`VariableID`].

use crate::{Bound, Coefficient, DecisionVariable, OrderedMap, Scalar, VariableID};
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
/// - `terms` is an [`OrderedMap`] of finite, non-zero [`Coefficient`]s
///   (terms that cancel to zero are removed).
///
/// Enforced by [`Linear::zero`], [`Linear::constant`], [`Linear::single_term`],
/// [`Linear::add_term`], and all algebraic operations.
#[derive(Clone)]
#[cfg_attr(any(test, feature = "std-fmt"), derive(Debug, PartialEq, Eq))]
pub struct Linear<N> {
    terms: OrderedMap<VariableID, Coefficient<N>>,
    constant: N,
}

impl<N: Scalar> Default for Linear<N> {
    fn default() -> Self {
        Self::zero()
    }
}

/// Compute the updated coefficient when adding `coeff` into `terms[var]`.
///
/// Factored into a read-only `&OrderedMap` helper so callers can mutate `terms`
/// afterwards without mixing `&` and `&mut` borrows across a `match` in Aeneas.
fn merge_coeff<N: Scalar>(
    terms: &OrderedMap<VariableID, Coefficient<N>>,
    var: VariableID,
    coeff: &Coefficient<N>,
) -> Result<Option<Coefficient<N>>, LinearError> {
    match terms.get(var) {
        Some(existing) => match existing.add_ref(coeff) {
            Ok(opt) => Ok(opt),
            Err(_) => Err(LinearError::NonFinite),
        },
        None => Ok(Some(coeff.clone())),
    }
}

fn merge_terms<N: Scalar>(
    mut acc: OrderedMap<VariableID, Coefficient<N>>,
    rhs: &OrderedMap<VariableID, Coefficient<N>>,
) -> Result<OrderedMap<VariableID, Coefficient<N>>, LinearError> {
    let mut it = rhs.iter();
    while let Some((rk, rv)) = it.next() {
        let updated = merge_coeff(&acc, rk, rv)?;
        match updated {
            Some(c) => {
                acc.insert(rk, c);
            }
            None => {
                acc.remove(rk);
            }
        }
    }
    Ok(acc)
}

impl<N: Scalar> Linear<N> {
    /// Construct the identically zero affine function (`0`).
    #[inline]
    pub fn zero() -> Self {
        Self {
            terms: OrderedMap::new(),
            constant: N::zero(),
        }
    }

    /// Construct a constant affine function (`c`), rejecting non-finite values.
    #[inline]
    pub fn constant(c: N) -> Result<Self, LinearError> {
        if !c.is_finite() {
            return Err(LinearError::NonFinite);
        }
        Ok(Self {
            terms: OrderedMap::new(),
            constant: c,
        })
    }

    /// Construct an affine function from a pre-validated map of non-zero finite
    /// coefficients and a constant term.
    #[inline]
    pub fn from_terms_and_constant(
        terms: OrderedMap<VariableID, Coefficient<N>>,
        constant: N,
    ) -> Result<Self, LinearError> {
        if !constant.is_finite() {
            return Err(LinearError::NonFinite);
        }
        Ok(Self { terms, constant })
    }

    /// Construct a single-variable linear term (`coeff * var`).
    pub fn single_term(var: VariableID, coeff: Coefficient<N>) -> Self {
        let mut terms = OrderedMap::new();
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
        let updated = merge_coeff(&self.terms, var, &coeff)?;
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

    /// Borrow the ordered map of non-zero variable terms.
    #[inline]
    pub fn terms(&self) -> &OrderedMap<VariableID, Coefficient<N>> {
        &self.terms
    }

    /// Borrow the constant term.
    #[inline]
    pub fn constant_term(&self) -> &N {
        &self.constant
    }

    /// Returns `true` iff this function has no variable terms and `constant == 0`.
    pub fn is_zero(&self) -> bool {
        self.terms.is_empty() && self.constant.is_zero()
    }

    /// Negate every term and the constant (`-self`).
    pub fn neg_ref(&self) -> Self {
        let mut it = self.terms.iter();
        let mut next_terms = OrderedMap::new();
        while let Some((var_id, coeff)) = it.next() {
            next_terms.insert(var_id, coeff.neg_ref());
        }
        Self {
            terms: next_terms,
            constant: self.constant.neg_ref(),
        }
    }

    /// Add two affine functions (`self + rhs`).
    ///
    /// Cancelled terms are omitted; non-finite overflow returns
    /// `Err(LinearError::NonFinite)`.
    pub fn add_ref(&self, rhs: &Self) -> Result<Self, LinearError> {
        let constant = self.constant.add_ref(&rhs.constant);
        if !constant.is_finite() {
            return Err(LinearError::NonFinite);
        }
        let merged = merge_terms(self.terms.clone(), &rhs.terms)?;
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

        let mut it = self.terms.iter();
        let mut scaled = OrderedMap::new();
        while let Some((var_id, coeff)) = it.next() {
            match coeff.mul_ref(&factor_coeff) {
                Ok(Some(prod)) => {
                    scaled.insert(var_id, prod);
                }
                Ok(None) => {}
                Err(_) => return Err(LinearError::NonFinite),
            }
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
    pub fn evaluate(&self, state: &OrderedMap<VariableID, N>) -> Result<N, LinearError> {
        let mut it = self.terms.iter();
        let mut acc = N::zero();
        while let Some((var_id, coeff)) = it.next() {
            let val = match state.get(var_id) {
                Some(v) => v,
                None => return Err(LinearError::MissingVariable(var_id)),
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
        }
        let total = acc.add_ref(&self.constant);
        if !total.is_finite() {
            return Err(LinearError::NonFinite);
        }
        Ok(total)
    }

    /// Substitute fixed variable values from `fixed` into this affine function.
    ///
    /// Variables present in `fixed` are folded into the constant term; remaining
    /// variables keep their coefficients unchanged. Returns
    /// [`LinearError::NonFinite`] if any substituted value, product, or updated
    /// constant is non-finite.
    pub fn partial_evaluate(&self, fixed: &OrderedMap<VariableID, N>) -> Result<Self, LinearError> {
        partial_evaluate_terms(&self.terms, fixed, self.constant.clone())
    }

    /// Compute a sound interval bound on this affine function over `variables`.
    ///
    /// Starts from `[constant, constant]` and accumulates `coeff * bound(var)`
    /// for each term in ascending `VariableID` order (treating any variable not
    /// present in `variables` as [`Bound::unbounded`], matching
    /// `ommx::Function::evaluate_bound` and `OMMXProof.Affine.evaluateBound`).
    pub fn evaluate_bound(
        &self,
        variables: &OrderedMap<VariableID, DecisionVariable<N>>,
    ) -> Result<Bound<N>, LinearError> {
        let init = match Bound::point(self.constant.clone()) {
            Ok(b) => b,
            Err(_) => return Err(LinearError::NonFinite),
        };
        evaluate_bound_terms(&self.terms, variables, init)
    }
}

fn partial_evaluate_terms<N: Scalar>(
    terms: &OrderedMap<VariableID, Coefficient<N>>,
    fixed: &OrderedMap<VariableID, N>,
    mut constant: N,
) -> Result<Linear<N>, LinearError> {
    let mut it = terms.iter();
    let mut remaining = OrderedMap::new();
    while let Some((var_id, coeff)) = it.next() {
        match fixed.get(var_id) {
            Some(val) => {
                if !val.is_finite() {
                    return Err(LinearError::NonFinite);
                }
                let prod = coeff.value().mul_ref(val);
                if !prod.is_finite() {
                    return Err(LinearError::NonFinite);
                }
                let next_c = constant.add_ref(&prod);
                if !next_c.is_finite() {
                    return Err(LinearError::NonFinite);
                }
                constant = next_c;
            }
            None => {
                remaining.insert(var_id, coeff.clone());
            }
        }
    }
    Ok(Linear {
        terms: remaining,
        constant,
    })
}

fn scale_term_bound<N: Scalar>(
    variables: &OrderedMap<VariableID, DecisionVariable<N>>,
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
    terms: &OrderedMap<VariableID, Coefficient<N>>,
    variables: &OrderedMap<VariableID, DecisionVariable<N>>,
    mut acc: Bound<N>,
) -> Result<Bound<N>, LinearError> {
    let mut it = terms.iter();
    while let Some((var_id, coeff)) = it.next() {
        let scaled = scale_term_bound(variables, var_id, coeff)?;
        acc = match acc.add_ref(&scaled) {
            Ok(b) => b,
            Err(_) => return Err(LinearError::NonFinite),
        };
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
