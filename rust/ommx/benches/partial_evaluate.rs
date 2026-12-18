//! Persistent scaling guardrails for partial evaluation.
//!
//! Expression families vary total term count while assignment density is one,
//! half, or all required IDs; each should traverse terms linearly. Instance
//! families originate from issue #1027. Inactive-only and active families scale
//! state or semantic work with the constraint count C and should remain O(C).
//! The mixed-regular family holds state and active work fixed while C inactive
//! rows grow, so its Plan/Commit path should avoid O(C) inactive-row traversal;
//! O(C) growth would indicate that whole-Instance cloning returned.

use criterion::{
    criterion_group, criterion_main, AxisScale, BenchmarkId, Criterion, PlotConfiguration,
};
use ommx::{
    linear,
    random::{arbitrary_state, random_deterministic, sample_deterministic},
    Constraint, ConstraintID, DecisionVariable, Evaluate, Function, InactiveConstraintMetadata,
    Instance, Linear, LinearParameters, NamedFunction, NamedFunctionID, Polynomial,
    PolynomialParameters, Quadratic, QuadraticParameters, Sense, VariableID, VariableIDSet,
};
use proptest::prelude::Arbitrary;
use std::collections::BTreeMap;

// A 10x span separates linear from quadratic growth without making every
// instrumented expression benchmark pay for a 10,000-term profile.
const EXPRESSION_SCALE: [usize; 3] = [100, 320, 1_000];

fn inactive_constraint_instance(num_constraints: usize) -> (Instance, ommx::v1::State) {
    let decision_variables = (0..num_constraints as u64)
        .map(|id| (VariableID::from(id), DecisionVariable::continuous()))
        .collect();
    let inactive_metadata = InactiveConstraintMetadata {
        skip_feasibility_check: false,
        reason: "ommx.bench.partial_evaluate.inactive_regular_constraints".to_string(),
        parameters: Default::default(),
    };
    let inactive_constraints = (0..num_constraints as u64)
        .map(|id| {
            (
                ConstraintID::from(id),
                (
                    Constraint::equal_to_zero(Function::from(linear!(id))),
                    inactive_metadata.clone(),
                ),
            )
        })
        .collect();
    let state = (0..num_constraints as u64).map(|id| (id, 0.0)).collect();
    let instance = Instance::builder()
        .sense(Sense::Minimize)
        .objective(Function::Zero)
        .decision_variables(decision_variables)
        .active_constraints(BTreeMap::new())
        .inactive_constraints(inactive_constraints)
        .build()
        .unwrap();

    (instance, state)
}

fn active_constraint_instance(num_constraints: usize) -> (Instance, ommx::v1::State) {
    let decision_variables = (0..num_constraints as u64)
        .map(|id| (VariableID::from(id), DecisionVariable::continuous()))
        .collect();
    let constraints = (0..num_constraints as u64)
        .map(|id| {
            (
                ConstraintID::from(id),
                Constraint::equal_to_zero(Function::from(linear!(id))),
            )
        })
        .collect();
    let state = (0..num_constraints as u64).map(|id| (id, 0.0)).collect();
    let instance = Instance::builder()
        .sense(Sense::Minimize)
        .objective(Function::Zero)
        .decision_variables(decision_variables)
        .active_constraints(constraints)
        .build()
        .unwrap();

    (instance, state)
}

fn mixed_regular_instance(num_inactive_constraints: usize) -> (Instance, ommx::v1::State) {
    let active_var = VariableID::from(num_inactive_constraints as u64);
    let objective_var = VariableID::from(num_inactive_constraints as u64 + 1);
    let named_var = VariableID::from(num_inactive_constraints as u64 + 2);

    let mut decision_variables: BTreeMap<_, _> = (0..num_inactive_constraints as u64)
        .map(|id| (VariableID::from(id), DecisionVariable::continuous()))
        .collect();
    decision_variables.insert(active_var, DecisionVariable::continuous());
    decision_variables.insert(objective_var, DecisionVariable::continuous());
    decision_variables.insert(named_var, DecisionVariable::continuous());

    let inactive_metadata = InactiveConstraintMetadata {
        skip_feasibility_check: false,
        reason: "ommx.bench.partial_evaluate.mixed_regular_inactive_constraints".to_string(),
        parameters: Default::default(),
    };
    let inactive_constraints = (0..num_inactive_constraints as u64)
        .map(|id| {
            (
                ConstraintID::from(id),
                (
                    Constraint::equal_to_zero(Function::from(linear!(id))),
                    inactive_metadata.clone(),
                ),
            )
        })
        .collect();
    let active_constraint_id = ConstraintID::from(num_inactive_constraints as u64);
    let constraints = BTreeMap::from([(
        active_constraint_id,
        Constraint::equal_to_zero(Function::from(linear!(active_var.into_inner()))),
    )]);
    let named_functions = BTreeMap::from([(
        NamedFunctionID::from(0),
        NamedFunction {
            function: Function::from(linear!(named_var.into_inner())),
        },
    )]);
    let state = [active_var, objective_var, named_var]
        .into_iter()
        .map(|id| (id.into_inner(), 0.0))
        .collect();
    let instance = Instance::builder()
        .sense(Sense::Minimize)
        .objective(Function::from(linear!(objective_var.into_inner())))
        .decision_variables(decision_variables)
        .active_constraints(constraints)
        .inactive_constraints(inactive_constraints)
        .named_functions(named_functions)
        .build()
        .unwrap();

    (instance, state)
}

/// Model staged presolve: fix variables before deactivation, then fix one
/// more variable while rows are inactive. Only half the rows reference it.
/// Rebuilding the whole fixed-value state per activation costs 128 × 4096
/// entries even though each row needs at most one.
fn activate_sparse_constraints(c: &mut Criterion) {
    let variables = (0..=4096)
        .map(|id| (VariableID::from(id), DecisionVariable::continuous()))
        .collect();
    let constraints = (0..128)
        .map(|id| {
            let function = (linear!(0) + linear!(id + 2)).unwrap();
            let function = if id % 2 == 0 {
                (function + linear!(1)).unwrap()
            } else {
                function
            };
            (
                ConstraintID::from(id),
                Constraint::equal_to_zero(function.into()),
            )
        })
        .collect();
    let mut instance =
        Instance::new(Sense::Minimize, Function::Zero, variables, constraints).unwrap();
    let fixed = (2..=4096).map(|id| (id, 1.0)).collect();
    instance
        .partial_evaluate(&fixed, ommx::ATol::default())
        .unwrap();
    for id in 0..128 {
        instance
            .deactivate_constraint(id.into(), "presolve".into(), [], false)
            .unwrap();
    }
    instance
        .partial_evaluate(
            &ommx::v1::State::from_iter([(1, 2.0)]),
            ommx::ATol::default(),
        )
        .unwrap();

    c.bench_function("activate-128-sparse-constraints-4096-fixed", |b| {
        b.iter_batched_ref(
            || instance.clone(),
            |instance| {
                for id in 0..128 {
                    instance.activate_constraint(id.into()).unwrap();
                }
            },
            criterion::BatchSize::LargeInput,
        )
    });
}

/// Substitute all decision variables in an Instance that has many regular
/// constraints already moved into inactive_constraints.
fn partial_evaluate_instance_inactive_constraints(c: &mut Criterion) {
    let plot_config = PlotConfiguration::default().summary_scale(AxisScale::Logarithmic);
    let mut group = c.benchmark_group("partial-evaluate-instance-inactive-constraints");
    group.plot_config(plot_config);

    for num_constraints in [1_000, 8_000, 32_000] {
        let (instance, state) = inactive_constraint_instance(num_constraints);
        group.bench_with_input(
            BenchmarkId::new(
                "partial-evaluate-instance-inactive-constraints",
                num_constraints.to_string(),
            ),
            &(instance, state),
            |b, (instance, state)| {
                b.iter_batched_ref(
                    || instance.clone(),
                    |instance| {
                        instance
                            .partial_evaluate(state, ommx::ATol::default())
                            .unwrap();
                    },
                    criterion::BatchSize::LargeInput,
                )
            },
        );
    }

    group.finish();
}

/// Substitute all decision variables in an Instance that still has many active
/// regular constraints. This compares borrowed atomic partial_evaluate with
/// consuming into_partial_evaluated on the same regular-only shape.
fn partial_evaluate_instance_active_constraints(c: &mut Criterion) {
    let plot_config = PlotConfiguration::default().summary_scale(AxisScale::Logarithmic);
    let mut group = c.benchmark_group("partial-evaluate-instance-active-constraints");
    group.plot_config(plot_config);

    for num_constraints in [1_000, 8_000, 32_000] {
        let (instance, state) = active_constraint_instance(num_constraints);
        group.bench_with_input(
            BenchmarkId::new(
                "partial-evaluate-instance-active-constraints-atomic",
                num_constraints.to_string(),
            ),
            &(instance.clone(), state.clone()),
            |b, (instance, state)| {
                b.iter_batched_ref(
                    || instance.clone(),
                    |instance| {
                        instance
                            .partial_evaluate(state, ommx::ATol::default())
                            .unwrap();
                    },
                    criterion::BatchSize::LargeInput,
                )
            },
        );
        group.bench_with_input(
            BenchmarkId::new(
                "into-partial-evaluated-instance-active-constraints-in-place",
                num_constraints.to_string(),
            ),
            &(instance, state),
            |b, (instance, state)| {
                b.iter_batched(
                    || instance.clone(),
                    |instance| {
                        instance
                            .into_partial_evaluated(state, ommx::ATol::default())
                            .unwrap()
                    },
                    criterion::BatchSize::LargeInput,
                )
            },
        );
    }

    group.finish();
}

/// Persistent scaling guardrail for issue #1027 and PR #1048.
///
/// The inactive regular-constraint count is the only growing dimension. The
/// state, objective, active regular constraints, and named functions stay fixed,
/// so private Plan/Commit should avoid O(C) inactive-table work; clone-backed
/// fallback would add it. The measured boundary is borrowed atomic
/// `Instance::partial_evaluate`; `iter_batched_ref` keeps fixture cloning outside
/// that boundary. The existing three Instance scale points bound runner cost.
fn partial_evaluate_instance_mixed_regular(c: &mut Criterion) {
    let plot_config = PlotConfiguration::default().summary_scale(AxisScale::Logarithmic);
    let mut group = c.benchmark_group("partial-evaluate-instance-mixed-regular");
    group.plot_config(plot_config);

    for num_inactive_constraints in [1_000, 8_000, 32_000] {
        let (instance, state) = mixed_regular_instance(num_inactive_constraints);
        group.bench_with_input(
            BenchmarkId::new(
                "partial-evaluate-instance-mixed-regular-atomic",
                num_inactive_constraints.to_string(),
            ),
            &(instance, state),
            |b, (instance, state)| {
                b.iter_batched_ref(
                    || instance.clone(),
                    |instance| {
                        instance
                            .partial_evaluate(state, ommx::ATol::default())
                            .unwrap();
                    },
                    criterion::BatchSize::LargeInput,
                )
            },
        );
    }

    group.finish();
}

fn bench_partial_evaluate<T, Parameters>(
    c: &mut Criterion,
    group_name: &str,
    id_selector: impl Fn(VariableIDSet) -> VariableIDSet,
    parameter_generator: impl Fn(usize) -> Parameters,
) where
    T: Evaluate + Clone + Arbitrary<Parameters = Parameters>,
{
    let plot_config = PlotConfiguration::default().summary_scale(AxisScale::Logarithmic);
    let mut group = c.benchmark_group(group_name);
    group.plot_config(plot_config.clone());
    for num_terms in EXPRESSION_SCALE {
        let lin: T = random_deterministic(parameter_generator(num_terms));
        let ids = id_selector(lin.required_ids());
        let state = sample_deterministic(arbitrary_state(ids));
        group.bench_with_input(
            BenchmarkId::new(group_name, num_terms.to_string()),
            &(lin, state),
            |b, (lin, state)| {
                b.iter_batched_ref(
                    || lin.clone(),
                    |f| {
                        f.partial_evaluate(state, ommx::ATol::default()).unwrap();
                    },
                    criterion::BatchSize::SmallInput,
                )
            },
        );
    }
    group.finish();
}

fn all_ids(ids: VariableIDSet) -> VariableIDSet {
    ids
}

fn half_ids(ids: VariableIDSet) -> VariableIDSet {
    let n = ids.len() / 2;
    ids.into_iter().take(n).collect()
}

fn one_id(ids: VariableIDSet) -> VariableIDSet {
    ids.into_iter().take(1).collect()
}

/// Substitute all decision variables in a linear function
fn partial_evaluate_linear_all(c: &mut Criterion) {
    bench_partial_evaluate::<Linear, _>(c, "partial-evaluate-linear-all", all_ids, |num_terms| {
        LinearParameters::new(num_terms, VariableID::from(10 * num_terms as u64)).unwrap()
    });
}

/// Substitute half of the decision variables in a linear function
fn partial_evaluate_linear_half(c: &mut Criterion) {
    bench_partial_evaluate::<Linear, _>(c, "partial-evaluate-linear-half", half_ids, |num_terms| {
        LinearParameters::new(num_terms, VariableID::from(10 * num_terms as u64)).unwrap()
    });
}

/// Substitute one decision variable in a linear function
fn partial_evaluate_linear_one(c: &mut Criterion) {
    bench_partial_evaluate::<Linear, _>(c, "partial-evaluate-linear-one", one_id, |num_terms| {
        LinearParameters::new(num_terms, VariableID::from(10 * num_terms as u64)).unwrap()
    });
}

/// Substitute all decision variables in a quadratic function
fn partial_evaluate_quadratic_all(c: &mut Criterion) {
    bench_partial_evaluate::<Quadratic, _>(
        c,
        "partial-evaluate-quadratic-all",
        all_ids,
        |num_terms| {
            QuadraticParameters::new(num_terms, VariableID::from(10 * num_terms as u64)).unwrap()
        },
    );
}

/// Substitute half of the decision variables in a quadratic function
fn partial_evaluate_quadratic_half(c: &mut Criterion) {
    bench_partial_evaluate::<Quadratic, _>(
        c,
        "partial-evaluate-quadratic-half",
        half_ids,
        |num_terms| {
            QuadraticParameters::new(num_terms, VariableID::from(10 * num_terms as u64)).unwrap()
        },
    );
}

/// Substitute one decision variable in a quadratic function
fn partial_evaluate_quadratic_one(c: &mut Criterion) {
    bench_partial_evaluate::<Quadratic, _>(
        c,
        "partial-evaluate-quadratic-one",
        one_id,
        |num_terms| {
            QuadraticParameters::new(num_terms, VariableID::from(10 * num_terms as u64)).unwrap()
        },
    );
}

/// Substitute all decision variables in a polynomial function
fn partial_evaluate_polynomial_all(c: &mut Criterion) {
    bench_partial_evaluate::<Polynomial, _>(
        c,
        "partial-evaluate-polynomial-all",
        all_ids,
        |num_terms| {
            PolynomialParameters::new(num_terms, 5.into(), VariableID::from(10 * num_terms as u64))
                .unwrap()
        },
    );
}

/// Substitute half of the decision variables in a polynomial function
fn partial_evaluate_polynomial_half(c: &mut Criterion) {
    bench_partial_evaluate::<Polynomial, _>(
        c,
        "partial-evaluate-polynomial-half",
        half_ids,
        |num_terms| {
            PolynomialParameters::new(num_terms, 5.into(), VariableID::from(10 * num_terms as u64))
                .unwrap()
        },
    );
}

/// Substitute one decision variable in a polynomial function
fn partial_evaluate_polynomial_one(c: &mut Criterion) {
    bench_partial_evaluate::<Polynomial, _>(
        c,
        "partial-evaluate-polynomial-one",
        one_id,
        |num_terms| {
            PolynomialParameters::new(num_terms, 5.into(), VariableID::from(10 * num_terms as u64))
                .unwrap()
        },
    );
}

criterion_group!(
    benches,
    partial_evaluate_linear_all,
    partial_evaluate_linear_half,
    partial_evaluate_linear_one,
    partial_evaluate_quadratic_all,
    partial_evaluate_quadratic_half,
    partial_evaluate_quadratic_one,
    partial_evaluate_polynomial_all,
    partial_evaluate_polynomial_half,
    partial_evaluate_polynomial_one,
    partial_evaluate_instance_inactive_constraints,
    partial_evaluate_instance_active_constraints,
    partial_evaluate_instance_mixed_regular,
    activate_sparse_constraints,
);
criterion_main!(benches);
