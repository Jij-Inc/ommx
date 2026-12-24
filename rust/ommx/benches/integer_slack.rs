//! After Indicator lowering (#1487), each inequality in this batch needs
//! two bounds. Rebuilding all bounds and kinds per row would visit over
//! four million variable entries. Exclude model cloning and drop.

use criterion::{criterion_group, criterion_main, BatchSize, Criterion};
use ommx::{coeff, linear, ATol, Constraint, DecisionVariable, Function, Instance, Sense};

fn sparse_integer_slack(c: &mut Criterion) {
    const ROWS: u64 = 256;
    let instance = Instance::new(
        Sense::Minimize,
        Function::Zero,
        (0..8192u64)
            .map(|id| (id.into(), DecisionVariable::binary()))
            .collect(),
        (0..ROWS)
            .map(|id| {
                let f = ((linear!(id) + linear!(id + ROWS)).unwrap() + coeff!(-1.0)).unwrap();
                (
                    id.into(),
                    Constraint::less_than_or_equal_to_zero(Function::from(f)),
                )
            })
            .collect(),
    )
    .unwrap();
    let atol = ATol::default();
    c.bench_function("integer_slack/exact_sparse_256_of_8192", |b| {
        b.iter_batched_ref(
            || instance.clone(),
            |model| {
                for id in 0..ROWS {
                    model
                        .convert_inequality_to_equality_with_integer_slack(id, 31, atol)
                        .unwrap();
                }
            },
            BatchSize::LargeInput,
        );
    });
}

criterion_group!(benches, sparse_integer_slack);
criterion_main!(benches);
