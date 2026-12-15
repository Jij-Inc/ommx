//! Decode bridge representations through the Rust SDK's domain parsers.

use ommx::Parse as _;

fn decode<M: ommx::Message + Default>(bytes: &[u8], root: &'static str) -> ommx::Result<M> {
    Ok(
        M::decode(bytes)
            .map_err(|error| ommx::RawParseError::from(error).context(root, "bytes"))?,
    )
}

pub fn function(bytes: &[u8]) -> ommx::Result<ommx::Function> {
    ommx::Function::from_bytes(bytes)
}

pub fn constraint_v2(
    constraint: &[u8],
    context: &[u8],
) -> ommx::Result<(ommx::Constraint, ommx::ConstraintContext)> {
    Ok((
        decode::<ommx::v2::RegularConstraint>(constraint, "ommx.v2.RegularConstraint")?
            .parse(&())?,
        decode::<ommx::v2::ConstraintContext>(context, "ommx.v2.ConstraintContext")?.parse(&())?,
    ))
}

pub fn indicator_constraint_v2(
    constraint: &[u8],
    context: &[u8],
) -> ommx::Result<(ommx::IndicatorConstraint, ommx::ConstraintContext)> {
    Ok((
        decode::<ommx::v2::IndicatorConstraint>(constraint, "ommx.v2.IndicatorConstraint")?
            .parse(&())?,
        decode::<ommx::v2::ConstraintContext>(context, "ommx.v2.ConstraintContext")?.parse(&())?,
    ))
}

pub fn inactive_metadata_v2(bytes: &[u8]) -> ommx::Result<ommx::InactiveConstraintMetadata> {
    Ok(
        decode::<ommx::v2::InactiveConstraintMetadata>(
            bytes,
            "ommx.v2.InactiveConstraintMetadata",
        )?
        .into(),
    )
}

pub fn constraint_v1(bytes: &[u8]) -> ommx::Result<(ommx::Constraint, ommx::ConstraintContext)> {
    let (_, constraint, context) =
        decode::<ommx::v1::Constraint>(bytes, "ommx.v1.Constraint")?.parse(&())?;
    Ok((constraint, context))
}

pub fn decision_variable_v2(
    id: u64,
    variable: &[u8],
    label: &[u8],
) -> ommx::Result<(
    ommx::VariableID,
    ommx::DecisionVariable,
    ommx::ModelingLabel,
)> {
    let id = ommx::VariableID::from(id);
    Ok((
        id,
        decode::<ommx::v2::DecisionVariable>(variable, "ommx.v2.DecisionVariable")?.parse(&id)?,
        decode::<ommx::v2::ModelingLabel>(label, "ommx.v2.ModelingLabel")?.into(),
    ))
}

pub fn decision_variable_v1(
    bytes: &[u8],
) -> ommx::Result<(
    ommx::VariableID,
    ommx::DecisionVariable,
    ommx::ModelingLabel,
)> {
    let parsed =
        decode::<ommx::v1::DecisionVariable>(bytes, "ommx.v1.DecisionVariable")?.parse(&())?;
    if parsed.fixed_value.is_some() {
        return Err(ommx::Error::msg(
            "a detached DecisionVariable cannot own a fixed value; transfer its Instance instead",
        ));
    }
    Ok((parsed.id, parsed.variable, parsed.label))
}

#[cfg(test)]
mod tests {
    use super::*;
    use ommx::Message as _;

    #[test]
    fn constraint_receiver_accepts_deep_flat_expression() {
        let function = (0..4096).fold(ommx::Function::from(ommx::linear!(1)), |function, level| {
            if level % 2 == 0 {
                function.abs()
            } else {
                function.signum()
            }
        });
        let expected = ommx::Constraint::equal_to_zero(function);
        let constraint = ommx::v2::RegularConstraint::from(expected.clone()).encode_to_vec();
        let context = ommx::v2::ConstraintContext::default().encode_to_vec();
        let (actual, _) = constraint_v2(&constraint, &context).unwrap();
        assert_eq!(actual, expected);
    }

    #[test]
    fn indicator_receiver_preserves_body_and_context() {
        let context = ommx::ConstraintContext {
            label: ommx::ModelingLabel {
                name: Some("capacity".into()),
                subscripts: vec![2, -3],
                parameters: [("location".into(), "north".into())].into_iter().collect(),
                description: Some("Conditional capacity".into()),
            },
            provenance: vec![
                ommx::Provenance::IndicatorConstraint(7.into()),
                ommx::Provenance::OneHotConstraint(8.into()),
                ommx::Provenance::Sos1Constraint(9.into()),
            ],
        };
        let context_bytes = ommx::v2::ConstraintContext::from(context.clone()).encode_to_vec();
        for trigger in [
            ommx::IndicatorTriggerValue::Zero,
            ommx::IndicatorTriggerValue::One,
        ] {
            let expected = ommx::IndicatorConstraint::new(
                4.into(),
                ommx::Equality::LessThanOrEqualToZero,
                (ommx::Function::from(ommx::linear!(1)) - ommx::coeff!(3.0)).unwrap(),
                trigger,
            );
            let bytes = ommx::v2::IndicatorConstraint::from(expected.clone()).encode_to_vec();
            assert_eq!(
                indicator_constraint_v2(&bytes, &context_bytes).unwrap(),
                (expected, context.clone()),
            );
        }
    }

    #[test]
    fn indicator_receiver_rejects_invalid_body_and_context() {
        let valid = ommx::IndicatorConstraint::new(
            4.into(),
            ommx::Equality::EqualToZero,
            ommx::Function::from(ommx::linear!(1)),
            ommx::IndicatorTriggerValue::One,
        );
        let valid = ommx::v2::IndicatorConstraint::from(valid);
        let mut invalid_trigger = valid.clone();
        invalid_trigger.trigger_value = Some(2);
        let mut invalid_equality = valid.clone();
        invalid_equality.equality = i32::MAX;
        let mut missing_function = valid.clone();
        missing_function.function = None;
        for bytes in [
            vec![0xff],
            invalid_trigger.encode_to_vec(),
            invalid_equality.encode_to_vec(),
            missing_function.encode_to_vec(),
        ] {
            assert!(indicator_constraint_v2(&bytes, &[]).is_err());
        }
        let mut missing_source = ommx::v2::ConstraintContext::default();
        missing_source
            .provenance
            .push(ommx::v2::Provenance::default());
        for bytes in [vec![0xff], missing_source.encode_to_vec()] {
            assert!(indicator_constraint_v2(&valid.encode_to_vec(), &bytes).is_err());
        }
    }

    #[test]
    fn inactive_metadata_receiver_preserves_both_feasibility_roles() {
        for skip_feasibility_check in [false, true] {
            let expected = ommx::InactiveConstraintMetadata {
                reason: "example.preprocess".into(),
                parameters: [("weight".into(), "2.5".into())].into_iter().collect(),
                skip_feasibility_check,
            };
            let bytes =
                ommx::v2::InactiveConstraintMetadata::from(expected.clone()).encode_to_vec();
            assert_eq!(inactive_metadata_v2(&bytes).unwrap(), expected);
        }
        assert!(inactive_metadata_v2(&[0xff]).is_err());
    }
}
