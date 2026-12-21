use crate::{error::OmmxPyResult, Instance};
use pyo3::prelude::*;
use std::collections::BTreeSet;

#[pyo3_stub_gen::derive::gen_stub_pymethods]
#[pymethods]
impl Instance {
    /// Validate and promote one active regular equality to OneHot in place.
    ///
    /// The current row must be an exact nonzero scalar multiple of
    /// ``sum(binary variables) - 1 = 0``. Membership is inferred from that row.
    /// Returns the allocated OneHot constraint ID. On success, the source row
    /// moves to removed constraints and its context is copied to the target.
    ///
    /// Raises {class}`RuntimeError` for an absent or incompatible source,
    /// leaving the instance unchanged. A repeated request for a successfully
    /// promoted source is rejected because that source is no longer active.
    /// Exact binary feasibility is preserved; approximate feasibility under a
    /// nonzero tolerance can differ from the original scaled residual check.
    pub fn promote_one_hot(&mut self, constraint_id: u64) -> OmmxPyResult<u64> {
        let source = ommx::ConstraintID::from(constraint_id);
        let mut results = self.inner.promote_one_hot(&BTreeSet::from([source]));
        let target = results
            .remove(&source)
            .expect("OneHot promotion returns exactly the requested source IDs")?;
        Ok(target.into_inner())
    }
}
