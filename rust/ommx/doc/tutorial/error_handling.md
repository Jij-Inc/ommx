# Error Handling

Most public fallible APIs return [`Result<T>`](crate::Result) (alias for
`std::result::Result<T, Error>`). [`Error`](crate::Error) is a re-export of
`anyhow::Error`, so downstream crates can propagate with `?` without
taking an `anyhow` dependency themselves. Diagnostic context is emitted
via the [`tracing`](https://docs.rs/tracing) crate at each failure site rather than carried in
typed enum variants — subscribers pick it up via span context and
structured fields.

A small number of APIs return a typed error directly rather than
`ommx::Result<T>` — specifically [`DecisionVariable::with_bound`](crate::DecisionVariable::with_bound),
the [`SampleSet::best_feasible`](crate::SampleSet::best_feasible) family,
and a few builders — because their
single failure mode is already a
**signal type** and the typed return surfaces that at the call site.
Every such typed error implements [`std::error::Error`], so `?` still
lifts it into `ommx::Result<T>` at a domain boundary; the distinction
only matters when a caller wants to `match` on the failure without
first going through `err.downcast_ref::<T>()`.

A curated set of **signal types** remain `pub` for callers that need to
recover a particular failure — either by downcast (when the failure
arrived as `ommx::Error`) or by direct pattern matching (when an API
returns the typed error directly):

- [`InfeasibleDetected`](crate::InfeasibleDetected) — during partial evaluation,
  SOS1 and OneHot propagation can detect contradictory fixings. An active
  regular constraint can also reduce to a violating constant. The signal
  applies after all supplied and propagated fixings, including exact zeros
  from SOS1. Direct evaluation can accept a candidate whose small nonzero
  values differ from those zeros. A constant violation is always
  [`ConstantConstraint`](crate::InfeasibleDetected::ConstantConstraint),
  whether the caller supplied the values or propagation derived them.
  Expressions with no remaining variables, including `signum` and negative
  integer powers, are evaluated at the supplied tolerance. In the final
  check of constant rows, a violation takes precedence over an undefined
  residual in another row, regardless of row order. If no row violates its
  constraint, an undefined residual returns
  [`FunctionEvaluationError`](crate::FunctionEvaluationError). Errors during
  substitution stop the operation before this check.
  A propagated fixing outside a variable's domain gives
  [`VariableDomain`](crate::InfeasibleDetected::VariableDomain) with the
  variable ID, value, variable definition, and tolerance. This includes
  zero propagated into the finite set `{-1, 1}`. Supplying the same invalid
  value directly fails input validation with [`DecisionVariableError`](crate::DecisionVariableError).
  When partial evaluation reports the infeasibility, downcast the same error
  to [`InfeasibilityLocation`](crate::InfeasibilityLocation) for the ID of the
  constraint or variable in conflict.
  If propagation fixed additional variables, downcast the same error to
  [`InfeasibilityDerivation`](crate::InfeasibilityDerivation) and inspect
  the `trace` on its `Propagation` variant. Each entry in
  [`trace.history()`](crate::PropagationTrace::history) represents one rule
  application. Both entry points record the constraint ID, the previously
  known values (including members removed in earlier rounds), and the
  variables fixed together. For an all-zero OneHot conflict,
  [`OneHotAllZero::members`](crate::InfeasibleDetected::OneHotAllZero)
  identifies every member at the start of the call, including zeros removed
  in earlier rounds. The history can include steps unrelated
  to the final contradiction. For more than ten steps, the display shows
  the first three and last five. Each side of a step and a finite domain
  show up to five values. Long rows in the trace show the first 160 characters.
  [`trace.explain()`](crate::PropagationTrace::explain) renders all steps and
  the final conflict on demand, even after the original instance is dropped.
  Successful partial evaluation leaves feasibility open.
  [`promote_one_hot_allowing_fixed_variables`](crate::Instance::promote_one_hot_allowing_fixed_variables)
  and [`promote_sos1_big_m_allowing_fixed_variables`](crate::Instance::promote_sos1_big_m_allowing_fixed_variables)
  report a contradiction in a single request as
  [`PromotionOutcome::Infeasible`](crate::PromotionOutcome::Infeasible), and
  return this signal if fixing further variables fails. The trace of that error
  starts with the values that the requested constraints imply, if any. Both
  apply to the constraints as promoted so far, so a point that satisfies the
  original constraints only within the tolerance may still exist. The reason enum and its payloads are
  non-exhaustive: match known reasons with `..` and retain a fallback arm, or
  downcast to the signal type to handle every infeasibility reason together.
- [`InfeasibleOrUnboundedDetected`](crate::InfeasibleOrUnboundedDetected) — a
  shared analysis/presolve/solver signal for the unresolved conclusion that a
  model is infeasible or unbounded. Callers can retain that conclusion or
  explicitly select further analysis. It is distinct from definite
  infeasibility, a mere failure to find a solution, and a validated certificate.
- [`CoefficientError`](crate::CoefficientError), [`BoundError`](crate::BoundError), [`AtolError`](crate::AtolError),
  [`InvalidPenaltyWeight`](crate::InvalidPenaltyWeight) — numeric-domain validation failures.
- [`FunctionEvaluationError`](crate::FunctionEvaluationError) — identifies
  undefined division, a zero-classified value raised to a negative integer
  power, and non-finite function results. At evaluation time, the caller's
  [`ATol`](crate::ATol) classifies a value as zero when `abs(value) <= atol`,
  including the boundary. A caller can change the state, expression, or
  evaluation tolerance before retrying.
- [`FixedPenaltyWeightIDMismatch`](crate::FixedPenaltyWeightIDMismatch) —
  identifies the missing and unexpected active constraint IDs in a caller-owned
  fixed-penalty weight map, so the caller can correct the keys and retry the
  atomic operation on the unchanged [`Instance`](crate::Instance).
- [`Sos1BigMPromotionBatchRejected`](crate::Sos1BigMPromotionBatchRejected) —
  owns every rejected cardinality constraint ID and its error chain when a caller
  requests fully-valid SOS1 Big-M batch application. The caller can repair or
  remove those requests and retry against the unchanged
  [`Instance`](crate::Instance).
- [`OneHotPromotionBatchRejected`](crate::OneHotPromotionBatchRejected) —
  retains rejected source IDs and errors for strict OneHot application or
  fully-valid plan-to-hint export. The caller can repair or remove rejected
  requests and retry against the unchanged instance. Fully-valid SOS1
  plan-to-hint export likewise preserves `Sos1BigMPromotionBatchRejected` when
  a batch contains rejections.
- [`DecisionVariableError`](crate::DecisionVariableError), [`SubstitutionError`](crate::SubstitutionError), [`SolutionError`](crate::SolutionError),
  [`SampleSetError`](crate::SampleSetError) — domain-specific structured errors consumed by
  in-crate tests and downstream code that wants to react programmatically.
- [`DuplicatedSampleIDError`](crate::DuplicatedSampleIDError) — identifies a
  sample ID already present in a [`Sampled`](crate::Sampled) collection or
  repeated in constructor or append input, so the caller can choose another
  ID and retry. `Sampled::constants`, `Sampled::new_no_dedup`, and
  `Sampled::new_dedup` return `ommx::Result` and preserve this signal, including
  when repeated IDs have equal values. Append validates the IDs before mutation.
- [`EmptySampleIDs`](crate::EmptySampleIDs) — identifies an appended value
  without any sample IDs, so the caller can supply at least one ID and retry.
  [`Sampled::append`](crate::Sampled::append) returns `ommx::Result` and preserves
  both empty-ID and duplicate-ID signals for downcasting.
- [`SamplesParametersError`](crate::random::SamplesParametersError) —
  identifies invalid relations among random-sample counts and the inclusive ID
  range, so the caller can correct the requested parameters before retrying.
- [`ParameterIDCollision`](crate::ParameterIDCollision) — identifies a
  decision-variable ID already owned by a parameter, so the caller can choose
  another ID before retrying construction or insertion.
- [`VariableReferenceError`](crate::VariableReferenceError) — identifies
  undefined, fixed, or dependent variable references in caller-supplied
  objectives and constraints, and parameters used in structural positions
  requiring decision variables. Each variant exposes the complete set of
  offending IDs for the checked reference set through `ids()`. Callers can
  declare missing variables, correct the references, or substitute fixed
  values and dependency expressions before retrying. Named functions allow
  fixed and dependent references but still require declared IDs. Python maps
  these failures to `ValueError`.
- [`ContentFactorError`](crate::ContentFactorError) — identifies coefficients
  that cannot be converted to a bounded rational multiplier, so the caller can
  change the coefficients or choose another normalization operation.
- [`OneHotConstraintError`](crate::OneHotConstraintError) and
  [`Sos1ConstraintError`](crate::Sos1ConstraintError) — identify empty
  structural constraints, so the caller can supply a non-empty variable set.
- [`MissingStateEntries`](crate::MissingStateEntries) and
  [`UnknownStateEntries`](crate::UnknownStateEntries) — state-shape signals for
  callers that add or remove entries before retrying evaluation.
- [`NamedStateError`](crate::NamedStateError) — identifies an unknown or
  ambiguous name/subscript key when constructing a state against an Instance.
  Callers can correct or remove an unknown key, or use an ID-based state to
  distinguish variables with the same name and subscripts.
- [`InconsistentDependentValue`](crate::InconsistentDependentValue) and
  [`UnverifiableDependentAssertion`](crate::UnverifiableDependentAssertion) —
  dependent-variable assertion signals for callers that correct, defer, or
  complete an assertion before retrying partial evaluation.
- [`ImageRefParseError`](crate::artifact::ImageRefParseError) and
  [`InvalidLocalRegistryImageRef`](crate::artifact::local_registry::InvalidLocalRegistryImageRef) —
  distinguish invalid image-reference input from an invalid name/reference pair
  already persisted in the Local Registry.
- [`AttachmentNotFound`](crate::experiment::AttachmentNotFound) — identifies
  an absent Attachment name in an Experiment or Run namespace.
- [`LogEncodingUnavailable`](crate::LogEncodingUnavailable) and
  [`ExactIntegerSlackUnavailable`](crate::ExactIntegerSlackUnavailable) — identify
  the narrow cases where an exact encoding operation is unavailable and a
  caller may explicitly choose another mathematical operation or postcondition.
  Contract, allocation, substitution, and arithmetic failures are not folded
  into these signals.
- [`PreparationTargetNotReached`](crate::PreparationTargetNotReached) — reports
  that all configured Preparation phases completed without establishing the
  target [`InstanceClass`](crate::InstanceClass) membership. Callers can inspect
  its typed membership report before adding phases, revising the target class,
  or reporting the remaining mismatches.

Evaluation does not define an operation-wide umbrella error type.
Caller-provided decision-variable validation reuses
[`DecisionVariableError`](crate::DecisionVariableError), while
[`FunctionEvaluationError`](crate::FunctionEvaluationError) covers the
function-owned undefined-domain and non-finite-result conditions above.
Failures without a stable caller recovery path remain ordinary
[`Error`](crate::Error) values.

Direct function and polynomial partial evaluation retain
[`CoefficientError`](crate::CoefficientError), because the caller can change
the supplied state and retry. If the same arithmetic fails while an
[`Instance`](crate::Instance) normalizes an Instance-owned dependency or an
inactive constraint against stored dependencies and fixed values, that signal
no longer describes caller input and is converted to an ordinary
[`Error`](crate::Error) with structured tracing context.

The same ownership transition applies to
[`FunctionEvaluationError`](crate::FunctionEvaluationError): direct function
evaluation and evaluation of caller-owned
[`AcyclicAssignments`](crate::AcyclicAssignments) retain the signal, while an
internally derived, Instance-owned dependent-variable value converts it to
ordinary owner-contextualized [`Error`](crate::Error).

Recover them with [`Error::downcast_ref`](crate::Error::downcast_ref) / [`Error::is`](crate::Error::is):

```ignore
match instance.propagate(&state, atol) {
    Err(e) if e.is::<ommx::InfeasibleDetected>() => { /* handle */ }
    Err(e) => return Err(e),
    Ok(outcome) => { /* ... */ }
}
```

For example, a caller that does not require the inequality to become an
equality can explicitly select the inequality-preserving Integer slack
operation after the exact-operation signal, while continuing to propagate
unrelated failures:

```ignore
match instance.convert_inequality_to_equality_with_integer_slack(id, 32, atol) {
    Err(e) if e.is::<ommx::ExactIntegerSlackUnavailable>() => {
        // This operation keeps the relation as an inequality. It is not an
        // approximate representation of the original feasible set.
        instance.add_integer_slack_to_inequality(id, 32, atol)?;
    }
    Err(e) => return Err(e),
    Ok(()) => {}
}
```

If exact integer-slack conversion cannot normalize the coefficients, the same
error chain retains both the outer
[`ExactIntegerSlackUnavailable`](crate::ExactIntegerSlackUnavailable) signal
and its inner [`ContentFactorError`](crate::ContentFactorError). Callers can
therefore choose an inequality-preserving transformation from the outer
operation signal or change the coefficients based on the narrower cause.

Protobuf wire decoding and the [`Parse`](crate::Parse) trait share the
[`ParseError`](crate::ParseError) signal. Public byte decoders preserve wire
failures as `ParseError` in their [`Result<T>`](crate::Result) error chain,
while semantic parsing adds structured
[`Vec<ParseContext>`](crate::parse::ParseContext) breadcrumbs with useful
proto-tree metadata. [`ParseError`](crate::ParseError) implements
[`std::error::Error`], so callers can downcast the SDK error or propagate it
with `?`.

Semantic parsing keeps `ParseError` as the outer owner while retaining a
narrower validation signal in its standard source chain. This includes
[`ParameterIDCollision`](crate::ParameterIDCollision) for v1 and v2
ParametricInstance namespace collisions, and
[`OneHotConstraintError`](crate::OneHotConstraintError) or
[`Sos1ConstraintError`](crate::Sos1ConstraintError) for v2 special-constraint
validation. This preserves the validation cause without changing the
Python-visible parse contract.

[`ParseError`](crate::ParseError) exposes its immediate cause through
[`std::error::Error::source`]. Recoverable semantic failures can therefore be
downcast directly from that source to their domain signal without matching a
`RawParseError` wrapper. [`RawParseError`](crate::RawParseError) is
reserved for generic protobuf-boundary failures such as missing fields,
unknown enums, reserved annotation keys, and decode errors. Dedicated
message-specific parse signals such as
[`QuadraticParseError`](crate::QuadraticParseError) are also exposed directly.
Semantic failures without a caller recovery path remain ordinary errors and
still retain the `ParseError` breadcrumbs.

```ignore
let parse_error = error.downcast_ref::<ommx::ParseError>().unwrap();
let cause = std::error::Error::source(parse_error).unwrap();

if let Some(solution_error) = cause.downcast_ref::<ommx::SolutionError>() {
    // Inspect the Solution-owned signal and recover if appropriate.
}
```

## Fail-site macros

[`bail!`](crate::bail), [`error!`](crate::error!), and [`ensure!`](crate::ensure) fuse a `tracing::error!` event
with an [`Error`](crate::Error) built from the same format string:

```ignore
// Plain message
ommx::bail!("invalid OBJSENSE: {s}");

// Structured tracing fields via `{ field = value, … }`
ommx::bail!(
    { section, size },
    "invalid field size ({size}) in MPS section '{section}'",
);

// Signal expression — no tracing event, since callers recover it
ommx::bail!(InfeasibleDetected::inequality_constraint_bound(id, bound));
```
