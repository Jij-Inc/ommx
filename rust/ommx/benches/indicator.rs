//! Fixed regression case for rebuilding all variable bounds per indicator.
//! Each of 256 bodies needs one bound among 8,192 declared variables. A full
//! scan would copy over two million bounds per conversion. Keep this single
//! case in the regular benchmark suite and exclude fixture cloning and drop.

use criterion::{criterion_group, criterion_main, BatchSize, Criterion};
use ommx::{
    linear, ATol, DecisionVariable, Equality, Function, IndicatorConstraint, IndicatorTriggerValue,
    Instance, Sense,
};
use std::collections::BTreeMap;

fn sparse_indicators(c: &mut Criterion) {
    let instance = Instance::builder()
        .sense(Sense::Minimize)
        .objective(Function::Zero)
        .decision_variables(
            (0..8192u64)
                .map(|id| (id.into(), DecisionVariable::binary()))
                .collect(),
        )
        .active_constraints(BTreeMap::new())
        .active_indicator_constraints(
            (0..256u64)
                .map(|id| {
                    let indicator = IndicatorConstraint::new(
                        id.into(),
                        Equality::LessThanOrEqualToZero,
                        Function::from(linear!(id + 256)),
                        IndicatorTriggerValue::One,
                    );
                    (id.into(), indicator)
                })
                .collect(),
        )
        .build()
        .unwrap();
    let atol = ATol::default();
    c.bench_function("indicator/convert_all_sparse_256_of_8192", |b| {
        b.iter_batched_ref(
            || instance.clone(),
            |model| model.convert_all_indicators_to_constraints(atol).unwrap(),
            BatchSize::LargeInput,
        );
    });
}

criterion_group!(benches, sparse_indicators);
criterion_main!(benches);
