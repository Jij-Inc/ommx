//! Guard against rebuilding diagnostic maps on successful membership.
//! One clause accepts the entire sparse ring. Expect a scan of the declared
//! kinds and active rows. Exclude construction and report destruction.

mod sparse_binary;

use criterion::{criterion_group, criterion_main, BatchSize, Criterion};
use ommx::{Equality, InstanceClass, InstanceClassClause, Kind, PolynomialRequirement, Sense};

fn check_membership(c: &mut Criterion) {
    let instance = sparse_binary::instance();
    let linear = PolynomialRequirement::at_most(1);
    let class = InstanceClass::from(
        InstanceClassClause::new(
            "linear",
            [Kind::Binary].into(),
            linear,
            [Sense::Minimize].into(),
        )
        .with_regular_constraint(Equality::LessThanOrEqualToZero, linear),
    );
    assert!(class.check_membership(&instance).is_member());

    let mut group = c.benchmark_group("sparse_instance/10000_rows");
    group.bench_function("check_membership", |b| {
        b.iter_batched(
            || &instance,
            |m| class.check_membership(m),
            BatchSize::SmallInput,
        );
    });
}

criterion_group!(benches, check_membership);
criterion_main!(benches);
