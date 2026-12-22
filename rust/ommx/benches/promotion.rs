//! Fixed-input regression guardrails for One-Hot and SOS1 Big-M promotion and
//! substitution-aware reification via `ommx-core` (`OmmxPromotionView`).
//!
//! Purpose/regression: detect regressions that introduce whole-instance or
//! fixed-table copying, repeated `DecisionVariableUsage` construction, or
//! per-term linear conversion overhead in `promote_one_hot_allowing_fixed_variables` and
//! `promote_sos1_big_m_allowing_fixed_variables`.
//! Boundary: Rust SDK `Instance` promotion and reification public APIs. Fixtures
//! are built once outside the timed loop (`iter_batched` clones the instance per
//! iteration for consuming `promote_*_allowing_fixed_variables` methods; planning benchmarks
//! borrow `&mut Instance` without cloning).
//! Input: deterministic fixed instances with 20,000 decision variables, 15,000
//! fixed variables, and 100 One-Hot or SOS1 Big-M formulations (`Fresh`
//! untouched, touched with derived-fix propagation, and read-only planning).
//! Cost model: O(|request|) for untouched/touched One-Hot and empty-pending SOS1
//! (no `DecisionVariableUsage` scan); at most one `DecisionVariableUsage` build
//! per SOS1 promotion batch; O(nnz(queried rows)) linear conversion.
//! Lifecycle/run policy: persistent guardrail under `.github/workflows/bench.yml`
//! (`--no-default-features` compatible). Five fixed cases; millisecond-scale.

use criterion::{black_box, criterion_group, criterion_main, BatchSize, Criterion};
use ommx::{
    coeff, v1::State, ATol, Bound, Constraint, ConstraintID, DecisionVariable, Evaluate, Function,
    Instance, Kind, Linear, LinearMonomial, Sense, Sos1BigMPromotionRequest, Sos1BigMSelectorClaim,
    VariableID, VariableIDSet,
};
use std::collections::BTreeMap;

const TOTAL_VARS: u64 = 20_000;
const FIXED_BG_VARS: u64 = 15_000;
const ONE_HOT_GROUPS: u64 = 100;
const ONE_HOT_WIDTH: u64 = 4;
const SOS1_GROUPS: u64 = 100;
const SOS1_WIDTH: u64 = 3;

fn build_one_hot_fixture(
    touch_every_other: bool,
) -> (Instance, BTreeMap<ConstraintID, VariableIDSet>) {
    let atol = ATol::default();
    let mut dvs = BTreeMap::new();
    for id in 0..TOTAL_VARS {
        dvs.insert(VariableID::from(id), DecisionVariable::binary());
    }

    let mut rows = BTreeMap::new();
    let mut req = BTreeMap::new();
    let mut fix_entries = Vec::with_capacity(FIXED_BG_VARS as usize + ONE_HOT_GROUPS as usize);

    for id in 0..FIXED_BG_VARS {
        fix_entries.push((id, 0.0));
    }

    let base_var = FIXED_BG_VARS;
    for g in 0..ONE_HOT_GROUPS {
        let mut expr = Linear::from(coeff!(-1.0));
        let mut members = VariableIDSet::new();
        for k in 0..ONE_HOT_WIDTH {
            let vid = VariableID::from(base_var + g * ONE_HOT_WIDTH + k);
            expr =
                (expr + Linear::single_term(LinearMonomial::Variable(vid), coeff!(1.0))).unwrap();
            members.insert(vid);
        }
        let cid = ConstraintID::from(g);
        rows.insert(cid, Constraint::equal_to_zero(Function::from(expr)));
        req.insert(cid, members);
        if touch_every_other && g % 2 == 0 {
            let chosen = base_var + g * ONE_HOT_WIDTH;
            fix_entries.push((chosen, 1.0));
        }
    }

    let mut inst = Instance::builder()
        .sense(Sense::Minimize)
        .objective(Function::Zero)
        .decision_variables(dvs)
        .active_constraints(rows)
        .build()
        .unwrap();
    inst.partial_evaluate(&State::from_iter(fix_entries), atol)
        .unwrap();
    (inst, req)
}

fn build_sos1_fixture(touch_every_other: bool) -> (Instance, Sos1BigMPromotionRequest) {
    let atol = ATol::default();
    let mut dvs = BTreeMap::new();
    for id in 0..FIXED_BG_VARS {
        dvs.insert(VariableID::from(id), DecisionVariable::binary());
    }

    let mut rows = BTreeMap::new();
    let mut req: Sos1BigMPromotionRequest = BTreeMap::new();
    let mut fix_entries = Vec::with_capacity(FIXED_BG_VARS as usize + SOS1_GROUPS as usize);
    for id in 0..FIXED_BG_VARS {
        fix_entries.push((id, 0.0));
    }

    let mut next_vid = FIXED_BG_VARS;
    let mut next_cid = 0u64;
    for g in 0..SOS1_GROUPS {
        let mut card_expr = Linear::from(coeff!(-1.0));
        let mut claims = BTreeMap::new();
        for k in 0..SOS1_WIDTH {
            let x_id = VariableID::from(next_vid);
            let y_id = VariableID::from(next_vid + 1);
            next_vid += 2;
            dvs.insert(
                x_id,
                DecisionVariable::new(Kind::Integer, Bound::new(-4.0, 4.0).unwrap(), atol).unwrap(),
            );
            dvs.insert(y_id, DecisionVariable::binary());

            let u_cid = ConstraintID::from(next_cid);
            let l_cid = ConstraintID::from(next_cid + 1);
            next_cid += 2;
            let u_lin = (Linear::single_term(LinearMonomial::Variable(x_id), coeff!(1.0))
                + Linear::single_term(LinearMonomial::Variable(y_id), coeff!(-4.0)))
            .unwrap();
            let l_lin = (Linear::single_term(LinearMonomial::Variable(x_id), coeff!(-1.0))
                + Linear::single_term(LinearMonomial::Variable(y_id), coeff!(-4.0)))
            .unwrap();
            rows.insert(
                u_cid,
                Constraint::less_than_or_equal_to_zero(Function::from(u_lin)),
            );
            rows.insert(
                l_cid,
                Constraint::less_than_or_equal_to_zero(Function::from(l_lin)),
            );
            card_expr = (card_expr
                + Linear::single_term(LinearMonomial::Variable(y_id), coeff!(1.0)))
            .unwrap();

            claims.insert(
                x_id,
                Sos1BigMSelectorClaim::Fresh {
                    selector: y_id,
                    upper_link: Some(u_cid),
                    lower_link: Some(l_cid),
                },
            );
            if touch_every_other && g % 2 == 0 && k == 0 {
                fix_entries.push((y_id.into_inner(), 0.0));
            }
        }
        let card_cid = ConstraintID::from(next_cid);
        next_cid += 1;
        rows.insert(
            card_cid,
            Constraint::less_than_or_equal_to_zero(Function::from(card_expr)),
        );
        req.insert(card_cid, claims);
    }

    // Fill remaining variables up to TOTAL_VARS as background binaries.
    while next_vid < TOTAL_VARS {
        dvs.insert(VariableID::from(next_vid), DecisionVariable::binary());
        next_vid += 1;
    }

    let mut inst = Instance::builder()
        .sense(Sense::Minimize)
        .objective(Function::Zero)
        .decision_variables(dvs)
        .active_constraints(rows)
        .build()
        .unwrap();
    inst.partial_evaluate(&State::from_iter(fix_entries), atol)
        .unwrap();
    (inst, req)
}

fn promotion_benchmarks(c: &mut Criterion) {
    let atol = ATol::default();
    let (oh_untouched, oh_untouched_req) = build_one_hot_fixture(false);
    let (oh_touched, oh_touched_req) = build_one_hot_fixture(true);
    let (mut sos1_plan_inst, sos1_plan_req) = build_sos1_fixture(false);
    let (sos1_untouched, sos1_untouched_req) = build_sos1_fixture(false);
    let (sos1_touched, sos1_touched_req) = build_sos1_fixture(true);

    let mut group = c.benchmark_group("promotion/vars_20k_fixed_15k_groups_100");

    group.bench_function("one_hot_reify_untouched", |b| {
        b.iter_batched(
            || oh_untouched.clone(),
            |inst| {
                let res = inst
                    .promote_one_hot_allowing_fixed_variables(
                        black_box(&oh_untouched_req),
                        black_box(atol),
                    )
                    .unwrap();
                black_box(res.1.outcomes.len())
            },
            BatchSize::SmallInput,
        );
    });

    group.bench_function("one_hot_reify_touched_propagate", |b| {
        b.iter_batched(
            || oh_touched.clone(),
            |inst| {
                let res = inst
                    .promote_one_hot_allowing_fixed_variables(
                        black_box(&oh_touched_req),
                        black_box(atol),
                    )
                    .unwrap();
                black_box(res.1.outcomes.len())
            },
            BatchSize::SmallInput,
        );
    });

    group.bench_function("sos1_plan_fresh_if_isolated", |b| {
        b.iter(|| {
            let plan = sos1_plan_inst.plan_promote_sos1_big_m(black_box(&sos1_plan_req));
            black_box(plan.is_fully_valid())
        });
    });

    group.bench_function("sos1_reify_untouched_fresh_if_isolated", |b| {
        b.iter_batched(
            || sos1_untouched.clone(),
            |inst| {
                let res = inst
                    .promote_sos1_big_m_allowing_fixed_variables(
                        black_box(&sos1_untouched_req),
                        black_box(atol),
                    )
                    .unwrap();
                black_box(res.1.outcomes.len())
            },
            BatchSize::SmallInput,
        );
    });

    group.bench_function("sos1_reify_touched_propagate", |b| {
        b.iter_batched(
            || sos1_touched.clone(),
            |inst| {
                let res = inst
                    .promote_sos1_big_m_allowing_fixed_variables(
                        black_box(&sos1_touched_req),
                        black_box(atol),
                    )
                    .unwrap();
                black_box(res.1.outcomes.len())
            },
            BatchSize::SmallInput,
        );
    });

    group.finish();
}

criterion_group!(benches, promotion_benchmarks);
criterion_main!(benches);
