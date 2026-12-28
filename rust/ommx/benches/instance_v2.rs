//! Guard against cloning the entire sparse model before v2 encoding.
//! Measure the borrowed API including its wire buffers. Exclude model setup
//! and destruction of the returned bytes.

mod sparse_binary;

use criterion::{criterion_group, criterion_main, BatchSize, Criterion};
use ommx::Instance;

fn to_v2_bytes(c: &mut Criterion) {
    let instance = sparse_binary::instance();
    let mut group = c.benchmark_group("sparse_instance/10000_rows");
    group.bench_function("to_v2_bytes", |b| {
        b.iter_batched(|| &instance, Instance::to_v2_bytes, BatchSize::PerIteration);
    });
}

criterion_group!(benches, to_v2_bytes);
criterion_main!(benches);
