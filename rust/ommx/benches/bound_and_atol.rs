//! Fixed-input regression guardrails for `Bound::as_integer_bound`,
//! `DecisionVariable::new(Kind::Integer, ...)`, and `ATol::default()`.
//!
//! Purpose/regression: detect regressions that reintroduce full-range 64-bit
//! IEEE-754 binary search on common finite or half-infinite bounds in
//! `Bound::as_integer_bound`, or reintroduce global lock/RMW overhead on
//! `ATol::default()`.
//! Boundary: Rust SDK scalar domain validation and tolerance access. Fixture
//! slices are built once outside the timed loop; each iteration runs a fixed
//! batch of 10,000 operations.
//! Input: deterministic batches of representative finite bounds, half-infinite
//! bounds, and repeated `ATol::default()` reads.
//! Cost model: O(1) transition check per bound on common finite inputs (versus
//! ~128 binary-search iterations over finite `f64`), and a single lock-free
//! atomic load per `ATol::default()` call (versus a global `RwLock` read lock).
//! Lifecycle/run policy: persistent guardrail under the existing benchmark
//! workflow. Four fixed cases; sub-millisecond runtime after optimization.

use criterion::{black_box, criterion_group, criterion_main, Criterion};
use ommx::{ATol, Bound, DecisionVariable, Kind};

const BATCH_SIZE: usize = 10_000;

fn finite_bounds() -> Vec<Bound> {
    let patterns = [
        Bound::new(0.0, 10.0).unwrap(),
        Bound::new(-5.0, 5.0).unwrap(),
        Bound::new(1.0 + 1.0e-9, 9.0 - 1.0e-9).unwrap(),
        Bound::new(1.1, 9.9).unwrap(),
        Bound::new(1.1, 1.9).unwrap(),
        Bound::new(-10.5, -0.1).unwrap(),
        Bound::new(0.0, 1_000_000.0).unwrap(),
        Bound::new(-0.1, 0.1).unwrap(),
    ];
    (0..BATCH_SIZE)
        .map(|i| patterns[i % patterns.len()])
        .collect()
}

fn half_infinite_bounds() -> Vec<Bound> {
    let patterns = [
        Bound::new(0.0, f64::INFINITY).unwrap(),
        Bound::new(f64::NEG_INFINITY, 10.0).unwrap(),
        Bound::new(1.1, f64::INFINITY).unwrap(),
        Bound::new(f64::NEG_INFINITY, -0.1).unwrap(),
    ];
    (0..BATCH_SIZE)
        .map(|i| patterns[i % patterns.len()])
        .collect()
}

fn bound_and_atol_benchmarks(c: &mut Criterion) {
    let finite = finite_bounds();
    let half_infinite = half_infinite_bounds();
    let atol = ATol::default();

    let mut group = c.benchmark_group("bound_and_atol/batch_10000");

    group.bench_function("as_integer_bound_finite", |b| {
        b.iter(|| {
            let mut count = 0usize;
            for bound in black_box(&finite) {
                if black_box(bound.as_integer_bound(black_box(atol))).is_some() {
                    count += 1;
                }
            }
            black_box(count)
        });
    });

    group.bench_function("as_integer_bound_half_infinite", |b| {
        b.iter(|| {
            let mut count = 0usize;
            for bound in black_box(&half_infinite) {
                if black_box(bound.as_integer_bound(black_box(atol))).is_some() {
                    count += 1;
                }
            }
            black_box(count)
        });
    });

    group.bench_function("decision_variable_integer_new", |b| {
        b.iter(|| {
            let mut ok_count = 0usize;
            for &bound in black_box(&finite) {
                if black_box(DecisionVariable::new(Kind::Integer, bound, ATol::default())).is_ok() {
                    ok_count += 1;
                }
            }
            black_box(ok_count)
        });
    });

    group.bench_function("atol_default", |b| {
        b.iter(|| {
            let mut acc = 0.0_f64;
            for _ in 0..BATCH_SIZE {
                acc += black_box(ATol::default()).into_inner();
            }
            black_box(acc)
        });
    });

    group.finish();
}

criterion_group!(benches, bound_and_atol_benchmarks);
criterion_main!(benches);
