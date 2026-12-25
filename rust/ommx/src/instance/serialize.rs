use super::*;
use crate::{message_io, v1, v2, ConstraintType, Message, Parse};
use anyhow::Result;

impl Instance {
    /// Serialize this instance using the v1 wire format.
    ///
    /// # Errors
    ///
    /// `ommx.v1.Instance` cannot represent the presence of an
    /// [`Instance::output_objective`], even when it currently matches the
    /// active objective. It also cannot represent `skip_feasibility_check=true`
    /// on any inactive constraint; use v2 to preserve that policy.
    ///
    /// ```
    /// use ommx::{linear, DecisionVariable, Function, Instance, Sense, VariableID};
    /// use std::collections::BTreeMap;
    ///
    /// let mut instance = Instance::builder()
    ///     .sense(Sense::Maximize)
    ///     .objective(Function::from(linear!(1)))
    ///     .decision_variables(BTreeMap::from([(
    ///         VariableID::from(1),
    ///         DecisionVariable::binary(),
    ///     )]))
    ///     .active_constraints(BTreeMap::new())
    ///     .build()
    ///     .unwrap();
    /// assert!(instance.convert_active_objective(Sense::Minimize));
    /// assert!(instance.convert_active_objective(Sense::Maximize));
    /// assert_eq!(instance.output_objective().unwrap().function(), instance.objective());
    ///
    /// assert!(instance.to_v1_bytes().is_err());
    /// ```
    pub fn to_v1_bytes(&self) -> Result<Vec<u8>> {
        let v1_instance = v1::Instance::try_from(self.clone())?;
        Ok(v1_instance.encode_to_vec())
    }

    /// Serialize this instance using the v2 wire format.
    ///
    /// # Postconditions
    ///
    /// v2 serialization round-trips the output objective.
    ///
    /// ```
    /// use ommx::{linear, DecisionVariable, Function, Instance, Sense, VariableID};
    /// use std::collections::BTreeMap;
    ///
    /// let mut instance = Instance::builder()
    ///     .sense(Sense::Maximize)
    ///     .objective(Function::from(linear!(1)))
    ///     .decision_variables(BTreeMap::from([(
    ///         VariableID::from(1),
    ///         DecisionVariable::binary(),
    ///     )]))
    ///     .active_constraints(BTreeMap::new())
    ///     .build()
    ///     .unwrap();
    /// assert!(instance.convert_active_objective(Sense::Minimize));
    ///
    /// let restored = Instance::from_v2_bytes(&instance.to_v2_bytes()).unwrap();
    /// assert_eq!(restored.sense(), Sense::Minimize);
    /// assert_eq!(restored.output_objective().unwrap().sense(), Sense::Maximize);
    /// assert_eq!(restored, instance);
    /// ```
    pub fn to_v2_bytes(&self) -> Vec<u8> {
        // Emit fields in prost's tag order. Keep the variable table and
        // regular rows out of each other's peak working set.
        let mut bytes = v2::Instance {
            required_features: self.v2_required_features(),
            description: self.description.clone(),
            decision_variables: Some(self.decision_variables.clone().into()),
            objective: Some(self.objective.clone().into()),
            ..Default::default()
        }
        .encode_to_vec();

        let regular = self.constraint_collection.to_v2_bytes();
        let tail = v2::Instance {
            sense: self.sense.into(),
            parameters: self.parameters.clone(),
            indicator_constraints: Some(self.indicator_constraint_collection.clone().into()),
            one_hot_constraints: Some(self.one_hot_constraint_collection.clone().into()),
            sos1_constraints: Some(self.sos1_constraint_collection.clone().into()),
            decision_variable_dependency: decision_variable_dependency_to_v2_map(
                self.decision_variable_dependency.clone(),
            ),
            named_functions: Some(self.named_functions.clone().into()),
            annotations: crate::v2_io::extension_annotations_to_v2_map(self.annotations.clone()),
            output_objective: self.output_objective.clone().map(Into::into),
            ..Default::default()
        };

        // A nested message uses the same length-delimited framing as bytes.
        // Include field 5 even for an empty collection. Reserve the tail too,
        // so writing the final fields won't double the output allocation.
        const REGULAR_CONSTRAINTS: u32 = 5;
        bytes.reserve_exact(
            prost::encoding::bytes::encoded_len(REGULAR_CONSTRAINTS, &regular) + tail.encoded_len(),
        );
        prost::encoding::bytes::encode(REGULAR_CONSTRAINTS, &regular, &mut bytes);
        tail.encode_raw(&mut bytes);
        bytes
    }

    /// Deserialize an instance from the v1 wire format.
    ///
    /// Legacy [`v1::ConstraintHints`] are advisory and are ignored by this
    /// ordinary loader. Use [`Instance::from_v1_bytes_with_promotion`] to
    /// retain a structured outcome for every hint and promote the compatible
    /// verified formulations.
    pub fn from_v1_bytes(bytes: &[u8]) -> Result<Self> {
        let inner = message_io::decode::<v1::Instance>(bytes, "ommx.v1.Instance")?;
        Ok(Parse::parse(inner, &())?)
    }

    pub fn from_v2_bytes(bytes: &[u8]) -> Result<Self> {
        let inner = message_io::decode::<v2::Instance>(bytes, "ommx.v2.Instance")?;
        Ok(Parse::parse(inner, &())?)
    }
}

impl ParametricInstance {
    /// Serialize this parametric instance using the v1 wire format.
    ///
    /// # Errors
    ///
    /// `ommx.v1.ParametricInstance` cannot represent the presence of a
    /// [`ParametricInstance::output_objective`], even when it currently matches
    /// the active objective. It also cannot represent `skip_feasibility_check=true`
    /// on any inactive constraint; use v2 to preserve that policy.
    ///
    /// ```
    /// use ommx::{linear, DecisionVariable, Function, Instance, ParametricInstance, Sense, VariableID};
    /// use std::collections::BTreeMap;
    ///
    /// let mut source = Instance::builder()
    ///     .sense(Sense::Maximize)
    ///     .objective(Function::from(linear!(1)))
    ///     .decision_variables(BTreeMap::from([(
    ///         VariableID::from(1),
    ///         DecisionVariable::binary(),
    ///     )]))
    ///     .active_constraints(BTreeMap::new())
    ///     .build()
    ///     .unwrap();
    /// assert!(source.convert_active_objective(Sense::Minimize));
    /// assert!(source.convert_active_objective(Sense::Maximize));
    /// let instance = ParametricInstance::from(source);
    /// assert_eq!(instance.output_objective().unwrap().function(), instance.objective());
    ///
    /// assert!(instance.to_v1_bytes().is_err());
    /// ```
    pub fn to_v1_bytes(&self) -> Result<Vec<u8>> {
        let v1_instance = v1::ParametricInstance::try_from(self.clone())?;
        Ok(v1_instance.encode_to_vec())
    }

    /// Serialize this parametric instance using the v2 wire format.
    ///
    /// # Postconditions
    ///
    /// v2 serialization round-trips the parametric output objective.
    ///
    /// ```
    /// use ommx::{linear, DecisionVariable, Function, Instance, ParametricInstance, Sense, VariableID};
    /// use std::collections::BTreeMap;
    ///
    /// let mut source = Instance::builder()
    ///     .sense(Sense::Maximize)
    ///     .objective(Function::from(linear!(1)))
    ///     .decision_variables(BTreeMap::from([(
    ///         VariableID::from(1),
    ///         DecisionVariable::binary(),
    ///     )]))
    ///     .active_constraints(BTreeMap::new())
    ///     .build()
    ///     .unwrap();
    /// assert!(source.convert_active_objective(Sense::Minimize));
    /// let instance = ParametricInstance::from(source);
    ///
    /// let restored = ParametricInstance::from_v2_bytes(&instance.to_v2_bytes()).unwrap();
    /// assert_eq!(restored.output_objective().unwrap().sense(), Sense::Maximize);
    /// assert_eq!(restored, instance);
    /// ```
    pub fn to_v2_bytes(&self) -> Vec<u8> {
        let v2_instance = v2::ParametricInstance::from(self.clone());
        v2_instance.encode_to_vec()
    }

    pub fn from_v1_bytes(bytes: &[u8]) -> Result<Self> {
        let inner =
            message_io::decode::<v1::ParametricInstance>(bytes, "ommx.v1.ParametricInstance")?;
        Ok(Parse::parse(inner, &())?)
    }

    pub fn from_v2_bytes(bytes: &[u8]) -> Result<Self> {
        let inner =
            message_io::decode::<v2::ParametricInstance>(bytes, "ommx.v2.ParametricInstance")?;
        Ok(Parse::parse(inner, &())?)
    }
}

impl Instance {
    fn v2_required_features(&self) -> Vec<i32> {
        let mut has_skipped_constraints = false;
        for_each_constraint_collection!(created, self, |_, collection| {
            has_skipped_constraints = has_skipped_constraints
                || collection
                    .inactive()
                    .values()
                    .map(|(_, metadata)| metadata)
                    .any(|metadata| metadata.skip_feasibility_check);
        });
        let mut required_features = crate::v2_io::required_features(
            created_collection_has_payload(&self.indicator_constraint_collection),
            self.indicator_constraint_collection
                .values()
                .any(|c| c.trigger_value == crate::IndicatorTriggerValue::Zero),
            created_collection_has_payload(&self.one_hot_constraint_collection),
            created_collection_has_payload(&self.sos1_constraint_collection),
            self.decision_variables
                .values()
                .any(|variable| variable.kind() == crate::Kind::FiniteDomain),
            has_skipped_constraints,
        );
        if self.output_objective.is_some() {
            required_features.push(v2::Feature::OutputObjective as i32);
        }

        required_features
    }
}

impl From<Instance> for v2::Instance {
    fn from(value: Instance) -> Self {
        let required_features = value.v2_required_features();
        let Instance {
            sense,
            objective,
            output_objective,
            decision_variables,
            constraint_collection,
            indicator_constraint_collection,
            one_hot_constraint_collection,
            sos1_constraint_collection,
            decision_variable_dependency,
            named_functions,
            parameters,
            description,
            annotations,
        } = value;

        Self {
            required_features,
            description,
            decision_variables: Some(decision_variables.into()),
            objective: Some(objective.into()),
            regular_constraints: Some(constraint_collection.into()),
            sense: sense.into(),
            parameters,
            indicator_constraints: Some(indicator_constraint_collection.into()),
            one_hot_constraints: Some(one_hot_constraint_collection.into()),
            sos1_constraints: Some(sos1_constraint_collection.into()),
            decision_variable_dependency: decision_variable_dependency_to_v2_map(
                decision_variable_dependency,
            ),
            named_functions: Some(named_functions.into()),
            annotations: crate::v2_io::extension_annotations_to_v2_map(annotations),
            output_objective: output_objective.map(Into::into),
        }
    }
}

impl From<OutputObjective> for v2::OutputObjective {
    fn from(value: OutputObjective) -> Self {
        Self {
            sense: value.sense.into(),
            function: Some(value.function.into()),
            preserves_optimality: value.preserves_optimality,
        }
    }
}

impl From<ParametricInstance> for v2::ParametricInstance {
    fn from(value: ParametricInstance) -> Self {
        let mut has_skipped_constraints = false;
        for_each_constraint_collection!(created, value, |_, collection| {
            has_skipped_constraints = has_skipped_constraints
                || collection
                    .inactive()
                    .values()
                    .map(|(_, metadata)| metadata)
                    .any(|metadata| metadata.skip_feasibility_check);
        });
        let mut required_features = crate::v2_io::required_features(
            created_collection_has_payload(&value.indicator_constraint_collection),
            value
                .indicator_constraint_collection
                .values()
                .any(|c| c.trigger_value == crate::IndicatorTriggerValue::Zero),
            created_collection_has_payload(&value.one_hot_constraint_collection),
            created_collection_has_payload(&value.sos1_constraint_collection),
            value
                .decision_variables
                .values()
                .any(|variable| variable.kind() == crate::Kind::FiniteDomain),
            has_skipped_constraints,
        );
        if value.output_objective.is_some() {
            required_features.push(v2::Feature::OutputObjective as i32);
        }

        let ParametricInstance {
            sense,
            objective,
            output_objective,
            decision_variables,
            parameters,
            constraint_collection,
            indicator_constraint_collection,
            one_hot_constraint_collection,
            sos1_constraint_collection,
            decision_variable_dependency,
            named_functions,
            description,
            annotations,
        } = value;

        Self {
            required_features,
            description,
            decision_variables: Some(decision_variables.into()),
            parameters: Some(parameters.into()),
            objective: Some(objective.into()),
            regular_constraints: Some(constraint_collection.into()),
            sense: sense.into(),
            indicator_constraints: Some(indicator_constraint_collection.into()),
            one_hot_constraints: Some(one_hot_constraint_collection.into()),
            sos1_constraints: Some(sos1_constraint_collection.into()),
            decision_variable_dependency: decision_variable_dependency_to_v2_map(
                decision_variable_dependency,
            ),
            named_functions: Some(named_functions.into()),
            annotations: crate::v2_io::extension_annotations_to_v2_map(annotations),
            output_objective: output_objective.map(Into::into),
        }
    }
}

fn created_collection_has_payload<T: ConstraintType>(collection: &ConstraintCollection<T>) -> bool {
    !collection.active().is_empty() || !collection.inactive().is_empty()
}

fn decision_variable_dependency_to_v2_map(
    dependency: AcyclicAssignments,
) -> std::collections::BTreeMap<u64, v1::Function> {
    dependency
        .into_iter()
        .map(|(id, function)| (id.into_inner(), function.into()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        linear, v2, ATol, DecisionVariable, Equality, Evaluate, Function, IndicatorConstraint,
        IndicatorConstraintID, OneHotConstraint, OneHotConstraintID, ParameterLabelStore,
        ParameterTable, Sampled, Sos1Constraint, Sos1ConstraintID, VariableID,
    };
    use proptest::prelude::*;
    use std::{
        collections::{BTreeMap, BTreeSet, HashMap},
        error::Error as _,
    };

    fn deeply_composed_function(depth: usize) -> Function {
        (0..depth).fold(Function::from(linear!(1)), |function, level| {
            if level % 2 == 0 {
                function.abs()
            } else {
                function.signum()
            }
        })
    }

    #[test]
    fn deeply_composed_function_roundtrips_in_instance_roots() {
        let instance = Instance::builder()
            .sense(Sense::Minimize)
            .objective(deeply_composed_function(4096))
            .decision_variables(BTreeMap::from([(
                VariableID::from(1),
                DecisionVariable::continuous(),
            )]))
            .active_constraints(BTreeMap::new())
            .build()
            .unwrap();

        let v1_bytes = instance.to_v1_bytes().unwrap();
        assert_eq!(Instance::from_v1_bytes(&v1_bytes).unwrap(), instance);
        let v2_bytes = instance.to_v2_bytes();
        assert_eq!(Instance::from_v2_bytes(&v2_bytes).unwrap(), instance);

        let parametric: ParametricInstance = instance.into();
        let v1_bytes = parametric.to_v1_bytes().unwrap();
        assert_eq!(
            ParametricInstance::from_v1_bytes(&v1_bytes).unwrap(),
            parametric
        );
        let v2_bytes = parametric.to_v2_bytes();
        assert_eq!(
            ParametricInstance::from_v2_bytes(&v2_bytes).unwrap(),
            parametric
        );
    }

    fn instance_with_special_constraints() -> Instance {
        let variable_1 = VariableID::from(1);
        let variable_2 = VariableID::from(2);

        let indicator_id = IndicatorConstraintID::from(10);
        let one_hot_id = OneHotConstraintID::from(20);
        let sos1_id = Sos1ConstraintID::from(30);

        let mut indicator_context = ConstraintContextStore::default();
        indicator_context.set_name(indicator_id, "indicator");
        let mut one_hot_context = ConstraintContextStore::default();
        one_hot_context.set_name(one_hot_id, "one_hot");
        let mut sos1_context = ConstraintContextStore::default();
        sos1_context.set_name(sos1_id, "sos1");

        Instance::builder()
            .sense(Sense::Minimize)
            .objective(Function::Zero)
            .decision_variables(BTreeMap::from([
                (variable_1, DecisionVariable::binary()),
                (variable_2, DecisionVariable::binary()),
            ]))
            .active_constraints(BTreeMap::new())
            .active_indicator_constraints(BTreeMap::from([(
                indicator_id,
                IndicatorConstraint::new(
                    variable_1,
                    Equality::LessThanOrEqualToZero,
                    Function::Zero,
                    crate::IndicatorTriggerValue::One,
                ),
            )]))
            .indicator_constraint_context(indicator_context)
            .active_one_hot_constraints(BTreeMap::from([(
                one_hot_id,
                OneHotConstraint::new(BTreeSet::from([variable_1, variable_2])).unwrap(),
            )]))
            .one_hot_constraint_context(one_hot_context)
            .active_sos1_constraints(BTreeMap::from([(
                sos1_id,
                Sos1Constraint::new(BTreeSet::from([variable_1, variable_2])).unwrap(),
            )]))
            .sos1_constraint_context(sos1_context)
            .build()
            .unwrap()
    }

    fn expected_special_features() -> Vec<i32> {
        vec![
            v2::Feature::ConstraintIndicator as i32,
            v2::Feature::ConstraintOneHot as i32,
            v2::Feature::ConstraintSos1 as i32,
        ]
    }

    fn instance_with_finite_domain() -> Instance {
        Instance::builder()
            .sense(Sense::Minimize)
            .objective(Function::Zero)
            .decision_variables(BTreeMap::from([(
                VariableID::from(1),
                DecisionVariable::new_finite_domain(vec![0.1, 0.5, 1.0]).unwrap(),
            )]))
            .active_constraints(BTreeMap::new())
            .build()
            .unwrap()
    }

    fn instance_with_output_objective() -> Instance {
        let mut instance = Instance::builder()
            .sense(Sense::Maximize)
            .objective(Function::from(linear!(1)))
            .decision_variables(BTreeMap::from([
                (VariableID::from(1), DecisionVariable::binary()),
                (VariableID::from(2), DecisionVariable::binary()),
            ]))
            .active_constraints(BTreeMap::new())
            .build()
            .unwrap();
        assert!(instance.convert_active_objective(Sense::Minimize));
        instance
    }

    fn parametric_instance_with_output_objective() -> ParametricInstance {
        let parameter_id = VariableID::from(100);
        let output_function =
            Function::from((linear!(1) + linear!(parameter_id.into_inner())).unwrap());
        let mut instance = ParametricInstance::builder()
            .sense(Sense::Minimize)
            .objective(output_function.clone())
            .decision_variables(BTreeMap::from([(
                VariableID::from(1),
                DecisionVariable::binary(),
            )]))
            .parameters(ParameterTable::from_ids(BTreeSet::from([parameter_id])))
            .active_constraints(BTreeMap::new())
            .build()
            .unwrap();
        instance.output_objective = Some(OutputObjective::new(
            Sense::Maximize,
            output_function,
            false,
        ));
        instance
    }

    fn assert_btree_map<K: Ord, V>(_: &BTreeMap<K, V>) {}

    #[test]
    fn v1_instance_serialization_rejects_special_constraints() {
        let err = instance_with_special_constraints()
            .to_v1_bytes()
            .unwrap_err();

        assert!(
            err.to_string().contains("to_v2_bytes"),
            "unexpected error: {err}"
        );
    }

    #[test]
    fn v1_parametric_instance_serialization_rejects_special_constraints() {
        let instance: ParametricInstance = instance_with_special_constraints().into();
        let err = instance.to_v1_bytes().unwrap_err();

        assert!(
            err.to_string().contains("to_v2_bytes"),
            "unexpected error: {err}"
        );
    }

    #[test]
    fn v2_instance_serializes_special_constraint_collections() {
        let proto = v2::Instance::from(instance_with_special_constraints());

        assert_eq!(proto.required_features, expected_special_features());
        let indicator_constraints = proto.indicator_constraints.unwrap();
        assert!(indicator_constraints.active.contains_key(&10));
        assert_eq!(
            indicator_constraints
                .contexts
                .get(&10)
                .and_then(|context| context.label.as_ref())
                .and_then(|label| label.name.as_deref()),
            Some("indicator")
        );

        let one_hot_constraints = proto.one_hot_constraints.unwrap();
        assert_eq!(
            one_hot_constraints.active.get(&20).unwrap().variables,
            vec![1, 2]
        );

        let sos1_constraints = proto.sos1_constraints.unwrap();
        assert_eq!(
            sos1_constraints.active.get(&30).unwrap().variables,
            vec![1, 2]
        );
    }

    #[test]
    fn v2_instance_deserializes_special_constraint_collections() {
        let instance = instance_with_special_constraints();
        let restored = Instance::from_v2_bytes(&instance.to_v2_bytes()).unwrap();

        assert_eq!(restored, instance);
        assert_eq!(
            restored
                .indicator_constraint_context()
                .name(IndicatorConstraintID::from(10)),
            Some("indicator")
        );
        assert_eq!(
            restored
                .one_hot_constraint_context()
                .name(OneHotConstraintID::from(20)),
            Some("one_hot")
        );
        assert_eq!(
            restored
                .sos1_constraint_context()
                .name(Sos1ConstraintID::from(30)),
            Some("sos1")
        );
    }

    #[test]
    fn v2_instance_parse_preserves_explicit_output_objective() {
        let mut expected = Instance::default();
        let mut proto = v2::Instance::from(expected.clone());
        proto
            .required_features
            .push(v2::Feature::OutputObjective as i32);
        proto.output_objective = Some(v2::OutputObjective {
            sense: proto.sense,
            function: proto.objective.clone(),
            preserves_optimality: true,
        });
        expected.output_objective = Some(OutputObjective::new(
            expected.sense(),
            expected.objective().clone(),
            true,
        ));

        let restored = Instance::try_from(proto).unwrap();

        assert_eq!(restored, expected);
        assert!(restored.to_v1_bytes().is_err());
    }

    #[test]
    fn v2_instance_reader_accepts_output_objective_without_feature_declaration() {
        let instance = instance_with_output_objective();
        let mut proto = v2::Instance::from(instance.clone());
        assert!(proto
            .required_features
            .contains(&(v2::Feature::OutputObjective as i32)));
        proto.required_features.clear();

        let restored = Instance::try_from(proto).unwrap();
        assert_eq!(restored, instance);
    }

    #[test]
    fn v2_instance_rejects_undefined_output_objective_variable() {
        let mut proto = v2::Instance::from(instance_with_output_objective());
        proto.output_objective.as_mut().unwrap().function =
            Some(Function::from(linear!(999)).into());

        let err = Instance::try_from(proto).unwrap_err();

        assert!(
            err.to_string().contains("output_objective.function")
                && err.to_string().contains("Undefined variable ID"),
            "unexpected error: {err}",
        );
    }

    #[test]
    fn v2_parametric_instance_round_trip_preserves_parameterized_output_objective() {
        let instance = parametric_instance_with_output_objective();
        let proto = v2::ParametricInstance::from(instance.clone());

        assert!(proto
            .required_features
            .contains(&(v2::Feature::OutputObjective as i32)));
        let output = proto.output_objective.as_ref().unwrap();
        assert_eq!(
            output.sense,
            i32::from(crate::v1::instance::Sense::Maximize)
        );
        assert!(!output.preserves_optimality);
        let output_function: Function = output
            .function
            .as_ref()
            .unwrap()
            .clone()
            .parse(&())
            .unwrap();
        assert!(output_function
            .required_ids()
            .contains(&VariableID::from(100)));

        let restored = ParametricInstance::try_from(proto).unwrap();
        assert_eq!(restored, instance);
    }

    #[test]
    fn v2_parametric_parse_preserves_explicit_output_objective() {
        let mut expected = ParametricInstance::default();
        let mut proto = v2::ParametricInstance::from(expected.clone());
        proto
            .required_features
            .push(v2::Feature::OutputObjective as i32);
        proto.output_objective = Some(v2::OutputObjective {
            sense: proto.sense,
            function: proto.objective.clone(),
            preserves_optimality: true,
        });
        expected.output_objective = Some(OutputObjective::new(
            *expected.sense(),
            expected.objective().clone(),
            true,
        ));

        let restored = ParametricInstance::try_from(proto).unwrap();

        assert_eq!(restored, expected);
        assert!(restored.to_v1_bytes().is_err());
    }

    #[test]
    fn v2_parametric_instance_rejects_undefined_output_objective_id() {
        let mut proto = v2::ParametricInstance::from(parametric_instance_with_output_objective());
        proto.output_objective.as_mut().unwrap().function =
            Some(Function::from(linear!(999)).into());

        let err = ParametricInstance::try_from(proto).unwrap_err();
        assert!(
            err.to_string().contains("output_objective.function")
                && err.to_string().contains("Undefined variable ID"),
            "unexpected error: {err}",
        );
    }

    #[test]
    fn v2_instance_roundtrips_finite_domain_with_required_feature() {
        let instance = instance_with_finite_domain();
        let proto = v2::Instance::from(instance.clone());

        assert_eq!(
            proto.required_features,
            vec![v2::Feature::DecisionVariableFiniteDomain as i32]
        );
        let row = &proto.decision_variables.as_ref().unwrap().entries[&1];
        assert!(row.bound.is_none());
        assert_eq!(
            row.finite_domain.as_ref().unwrap().values,
            vec![0.1, 0.5, 1.0]
        );
        assert_eq!(Instance::try_from(proto).unwrap(), instance);
    }

    #[test]
    fn v2_instance_preserves_finite_domain_without_required_feature() {
        let instance = instance_with_finite_domain();
        let mut proto = v2::Instance::from(instance.clone());
        proto.required_features.clear();

        // Known payloads are decoded independently of the feature declaration,
        // matching the v2 read contract for all supported features.
        assert_eq!(Instance::try_from(proto).unwrap(), instance);
    }

    #[test]
    fn v2_solution_serializes_evaluated_special_constraint_collections() {
        let instance = instance_with_special_constraints();
        let solution = instance
            .evaluate(
                &v1::State {
                    entries: HashMap::from([(1, 1.0), (2, 0.0)]),
                },
                ATol::default(),
            )
            .unwrap();

        let proto = v2::Solution::from(solution);

        assert_eq!(proto.required_features, expected_special_features());
        assert!(proto
            .evaluated_indicator_constraints
            .unwrap()
            .entries
            .contains_key(&10));
        assert!(proto
            .evaluated_one_hot_constraints
            .unwrap()
            .entries
            .contains_key(&20));
        assert!(proto
            .evaluated_sos1_constraints
            .unwrap()
            .entries
            .contains_key(&30));
    }

    #[test]
    fn v2_solution_deserializes_evaluated_special_constraint_collections() {
        let instance = instance_with_special_constraints();
        let solution = instance
            .evaluate(
                &v1::State {
                    entries: HashMap::from([(1, 1.0), (2, 0.0)]),
                },
                ATol::default(),
            )
            .unwrap();

        let restored = crate::Solution::from_v2_bytes(&solution.to_v2_bytes()).unwrap();

        assert_eq!(restored, solution);
        assert_eq!(
            restored
                .evaluated_indicator_constraints()
                .context()
                .name(IndicatorConstraintID::from(10)),
            Some("indicator")
        );
        assert!(restored
            .evaluated_one_hot_constraints()
            .contains_key(&OneHotConstraintID::from(20)));
        assert!(restored
            .evaluated_sos1_constraints()
            .contains_key(&Sos1ConstraintID::from(30)));
    }

    #[test]
    fn v2_solution_deserialization_rejects_unknown_structural_special_variable() {
        let instance = instance_with_special_constraints();
        let solution = instance
            .evaluate(
                &v1::State {
                    entries: HashMap::from([(1, 1.0), (2, 0.0)]),
                },
                ATol::default(),
            )
            .unwrap();
        let mut proto = v2::Solution::from(solution);
        let one_hot = proto
            .evaluated_one_hot_constraints
            .as_mut()
            .unwrap()
            .entries
            .get_mut(&20)
            .unwrap();
        one_hot.variables = vec![999];
        one_hot.selected_variable = Some(999);
        one_hot.used_decision_variable_ids.clear();

        let err = crate::Solution::try_from(proto).unwrap_err();

        assert!(matches!(
            err.source()
                .and_then(|error| error.downcast_ref::<crate::SolutionError>()),
            Some(crate::SolutionError::InvalidConstraintStructure {
                    constraint_family: "one-hot",
                    constraint_id,
                    message,
                }) if constraint_id == "OneHotConstraintID(20)"
                && message == "variable VariableID(999) is not in decision_variables"
        ));
    }

    #[test]
    fn v2_sample_set_serializes_sampled_special_constraint_collections() {
        let instance = instance_with_special_constraints();
        let samples = Sampled::from(v1::State {
            entries: HashMap::from([(1, 1.0), (2, 0.0)]),
        });
        let sample_set = instance
            .evaluate_samples(&samples, ATol::default())
            .unwrap();

        let proto = v2::SampleSet::from(sample_set);

        assert_eq!(proto.required_features, expected_special_features());
        assert!(proto
            .sampled_indicator_constraints
            .unwrap()
            .entries
            .contains_key(&10));
        assert!(proto
            .sampled_one_hot_constraints
            .unwrap()
            .entries
            .contains_key(&20));
        assert!(proto
            .sampled_sos1_constraints
            .unwrap()
            .entries
            .contains_key(&30));
    }

    #[test]
    fn v2_sample_set_deserializes_sampled_special_constraint_collections() {
        let instance = instance_with_special_constraints();
        let samples = Sampled::from(v1::State {
            entries: HashMap::from([(1, 1.0), (2, 0.0)]),
        });
        let sample_set = instance
            .evaluate_samples(&samples, ATol::default())
            .unwrap();

        let restored = crate::SampleSet::from_v2_bytes(&sample_set.to_v2_bytes()).unwrap();

        assert_eq!(restored.feasible(), sample_set.feasible());
        assert_eq!(restored.feasible_relaxed(), sample_set.feasible_relaxed());
        assert_eq!(restored.indicator_constraints().len(), 1);
        assert_eq!(restored.one_hot_constraints().len(), 1);
        assert_eq!(restored.sos1_constraints().len(), 1);
        assert_eq!(
            restored
                .indicator_constraints()
                .context()
                .name(IndicatorConstraintID::from(10)),
            Some("indicator")
        );
    }

    #[test]
    fn v2_sample_set_deserialization_rejects_missing_feasible_sample_id() {
        let instance = instance_with_special_constraints();
        let samples = Sampled::from(v1::State {
            entries: HashMap::from([(1, 1.0), (2, 0.0)]),
        });
        let sample_set = instance
            .evaluate_samples(&samples, ATol::default())
            .unwrap();
        let mut proto = v2::SampleSet::from(sample_set);
        let sample_id = *proto.feasible.keys().next().unwrap();
        proto.feasible.remove(&sample_id);

        let err = crate::SampleSet::try_from(proto).unwrap_err();

        assert!(
            err.to_string().contains("feasible")
                && err.to_string().contains("Inconsistent sample IDs"),
            "unexpected error: {err}",
        );
    }

    #[test]
    fn to_v2_bytes_encodes_v2_instance() {
        let bytes = instance_with_special_constraints().to_v2_bytes();
        let proto = v2::Instance::decode(bytes.as_slice()).unwrap();

        assert_eq!(proto.required_features, expected_special_features());
    }

    #[test]
    fn v2_generated_maps_are_ordered_for_deterministic_encoding() {
        let proto = v2::Instance::from(instance_with_special_constraints());

        assert_btree_map(&proto.annotations);
        let decision_variables = proto.decision_variables.as_ref().unwrap();
        assert_btree_map(&decision_variables.entries);
        assert_btree_map(&decision_variables.labels);
        let indicator_constraints = proto.indicator_constraints.as_ref().unwrap();
        assert_btree_map(&indicator_constraints.active);
        assert_btree_map(&indicator_constraints.contexts);
    }

    #[test]
    fn v2_parametric_instance_serializes_parameter_table() {
        let decision_variable_id = VariableID::from(1);
        let parameter_id = VariableID::from(100);
        let mut parameter_labels = ParameterLabelStore::default();
        parameter_labels.set_name(parameter_id, "p");

        let instance = ParametricInstance::builder()
            .sense(Sense::Minimize)
            .objective(Function::Zero)
            .decision_variables(BTreeMap::from([(
                decision_variable_id,
                DecisionVariable::binary(),
            )]))
            .parameters(
                ParameterTable::new(BTreeSet::from([parameter_id]), parameter_labels).unwrap(),
            )
            .active_constraints(BTreeMap::new())
            .build()
            .unwrap();

        let proto = v2::ParametricInstance::from(instance);
        let parameters = proto.parameters.unwrap();

        assert_eq!(parameters.ids, vec![100]);
        assert_eq!(
            parameters
                .labels
                .get(&100)
                .and_then(|label| label.name.as_deref()),
            Some("p")
        );
    }

    #[test]
    fn v2_parametric_instance_deserializes_parameter_table() {
        let decision_variable_id = VariableID::from(1);
        let parameter_id = VariableID::from(100);
        let mut parameter_labels = ParameterLabelStore::default();
        parameter_labels.set_name(parameter_id, "p");

        let instance = ParametricInstance::builder()
            .sense(Sense::Minimize)
            .objective(Function::Zero)
            .decision_variables(BTreeMap::from([(
                decision_variable_id,
                DecisionVariable::binary(),
            )]))
            .parameters(
                ParameterTable::new(BTreeSet::from([parameter_id]), parameter_labels).unwrap(),
            )
            .active_constraints(BTreeMap::new())
            .build()
            .unwrap();

        let restored = ParametricInstance::from_v2_bytes(&instance.to_v2_bytes()).unwrap();

        assert_eq!(restored, instance);
        assert_eq!(restored.parameters().labels().name(parameter_id), Some("p"));
    }

    proptest! {
        #[test]
        fn v2_round_trip_preserves_both_activation_conditions(
            instance in Instance::arbitrary_with(crate::InstanceParameters::full_v3()),
            active_zero in any::<bool>(),
            inactive_zero in any::<bool>(),
        ) {
            // Sample the activation dimension independently for active and inactive rows.
            // The existing full_v3 generator supplies the other root invariants.
            let mut proto: v2::Instance = instance.into();
            let rows = proto.indicator_constraints.as_mut().unwrap();
            for row in rows.active.values_mut() { row.trigger_value = Some(u32::from(!active_zero)); }
            for row in rows.inactive.values_mut() { row.trigger_value = Some(u32::from(!inactive_zero)); }
            if active_zero || inactive_zero {
                proto.required_features.push(v2::Feature::IndicatorTriggerValue as i32);
            }
            let source: Instance = proto.parse(&()).unwrap();
            let restored = Instance::from_v2_bytes(&source.to_v2_bytes()).unwrap();
            prop_assert_eq!(&restored, &source);
            let parameterized: ParametricInstance = source.into();
            prop_assert_eq!(ParametricInstance::from_v2_bytes(&parameterized.to_v2_bytes()).unwrap(), parameterized);
        }
    }

    proptest! {
        #[test]
        fn v2_instance_round_trip_preserves_full_v3_semantics(
            instance in Instance::arbitrary_with(crate::InstanceParameters::full_v3())
        ) {
            let expected = v2::Instance::from(instance.clone()).encode_to_vec();
            let bytes = instance.to_v2_bytes();
            prop_assert_eq!(&bytes, &expected);
            let restored = Instance::from_v2_bytes(&bytes).unwrap();
            prop_assert_eq!(restored, instance);
        }
    }
}

#[cfg(test)]
mod role_wire_tests {
    use super::*;
    use crate::{
        ConstraintCollection, ConstraintRole as R, EvaluatedCollection, SampleID, SampleSet,
        Sampled, Solution,
    };
    use std::collections::BTreeMap;

    fn inactive_fixture(family: usize, skip: bool) -> Instance {
        let instance = Instance::builder()
            .sense(Sense::Minimize)
            .objective(Function::Zero)
            .decision_variables(BTreeMap::from([
                (0.into(), DecisionVariable::binary()),
                (1.into(), DecisionVariable::binary()),
            ]))
            .active_constraints(BTreeMap::new())
            .build()
            .unwrap();
        let mut wire = v2::Instance::from(instance);
        let metadata = BTreeMap::from([(
            10,
            v2::InactiveConstraintMetadata {
                reason: "model.static_condition".into(),
                parameters: BTreeMap::from([("condition".into(), "false".into())]),
                skip_feasibility_check: skip,
            },
        )]);
        let contexts = BTreeMap::from([(
            10,
            v2::ConstraintContext {
                label: Some(v2::ModelingLabel {
                    name: Some("retained_condition".into()),
                    ..Default::default()
                }),
                ..Default::default()
            },
        )]);
        let positive = Function::from(crate::Coefficient::try_from(1.0).unwrap());
        match family {
            0 => {
                wire.regular_constraints = Some(v2::RegularConstraintCollection {
                    inactive: BTreeMap::from([(
                        10,
                        Constraint::less_than_or_equal_to_zero(positive).into(),
                    )]),
                    inactive_metadata: metadata,
                    contexts,
                    ..Default::default()
                });
            }
            1 => {
                wire.required_features
                    .push(v2::Feature::ConstraintIndicator as i32);
                wire.indicator_constraints = Some(v2::IndicatorConstraintCollection {
                    inactive: BTreeMap::from([(
                        10,
                        crate::IndicatorConstraint::new(
                            0.into(),
                            crate::Equality::LessThanOrEqualToZero,
                            positive,
                            crate::IndicatorTriggerValue::One,
                        )
                        .into(),
                    )]),
                    inactive_metadata: metadata,
                    contexts,
                    ..Default::default()
                });
            }
            2 => {
                wire.required_features
                    .push(v2::Feature::ConstraintOneHot as i32);
                wire.one_hot_constraints = Some(v2::OneHotConstraintCollection {
                    inactive: BTreeMap::from([(
                        10,
                        crate::OneHotConstraint::new([0.into(), 1.into()].into())
                            .unwrap()
                            .into(),
                    )]),
                    inactive_metadata: metadata,
                    contexts,
                    ..Default::default()
                });
            }
            3 => {
                wire.required_features
                    .push(v2::Feature::ConstraintSos1 as i32);
                wire.sos1_constraints = Some(v2::Sos1ConstraintCollection {
                    inactive: BTreeMap::from([(
                        10,
                        crate::Sos1Constraint::new([0.into(), 1.into()].into())
                            .unwrap()
                            .into(),
                    )]),
                    inactive_metadata: metadata,
                    contexts,
                    ..Default::default()
                });
            }
            _ => unreachable!(),
        }
        if skip {
            wire.required_features
                .push(v2::Feature::ConstraintSkipFeasibilityCheck as i32);
        }
        wire.parse(&()).unwrap()
    }

    fn assert_skip_feature(features: &[i32], skip: bool) {
        assert_eq!(
            features.contains(&(v2::Feature::ConstraintSkipFeasibilityCheck as i32)),
            skip
        );
    }

    #[test]
    fn inactive_policy_survives_every_root_and_family() {
        for family in 0..4 {
            for skip in [false, true] {
                let instance = inactive_fixture(family, skip);
                let parametric = ParametricInstance::from(instance.clone());
                let state = v1::State::from_iter([(0, 1.0), (1, 1.0)]);
                let solution = instance.evaluate(&state, crate::ATol::default()).unwrap();
                let samples = instance
                    .evaluate_samples(
                        &Sampled::from((SampleID::from(7), state.clone())),
                        crate::ATol::default(),
                    )
                    .unwrap();
                assert_eq!(solution.feasible(), skip);
                assert!(solution.total_violation(R::EvaluationOnly) > 0.0);
                assert!(solution.feasible_relaxed());
                assert_eq!(samples.feasible()[&7.into()], skip);
                assert!(samples.feasible_relaxed()[&7.into()]);
                assert!(
                    samples
                        .get(7.into())
                        .unwrap()
                        .total_violation(R::EvaluationOnly)
                        > 0.0
                );

                let instance_wire = v2::Instance::from(instance.clone());
                let bytes = instance.to_v2_bytes();
                assert_eq!(bytes, instance_wire.encode_to_vec());
                let restored = Instance::from_v2_bytes(&bytes).unwrap();
                assert_eq!(
                    instance.evaluate(&state, crate::ATol::default()).unwrap(),
                    solution
                );
                assert_eq!(
                    restored.evaluate(&state, crate::ATol::default()).unwrap(),
                    solution
                );
                let parametric_wire = v2::ParametricInstance::from(parametric.clone());
                let solution_wire = v2::Solution::from(solution.clone());
                let samples_wire = v2::SampleSet::from(samples.clone());
                for features in [
                    &instance_wire.required_features,
                    &parametric_wire.required_features,
                    &solution_wire.required_features,
                    &samples_wire.required_features,
                ] {
                    assert_skip_feature(features, skip);
                }
                // Explicit all-state queries above must not alter canonical wire judgments.
                assert_eq!(solution_wire.feasible, skip);
                assert_eq!(samples_wire.feasible[&7], skip);
                assert_eq!(restored, instance);
                assert_eq!(
                    ParametricInstance::from_v2_bytes(&parametric.to_v2_bytes()).unwrap(),
                    parametric
                );
                assert_eq!(
                    Solution::from_v2_bytes(&solution.to_v2_bytes()).unwrap(),
                    solution
                );
                let restored_samples = SampleSet::from_v2_bytes(&samples.to_v2_bytes()).unwrap();
                assert_eq!(restored_samples.to_v2_bytes(), samples.to_v2_bytes());
                assert_eq!(restored_samples.get(7.into()).unwrap(), solution);

                if skip {
                    for result in [
                        instance.to_v1_bytes(),
                        parametric.to_v1_bytes(),
                        solution.to_v1_bytes(),
                        samples.to_v1_bytes(),
                    ] {
                        let error = result.unwrap_err();
                        assert!(
                            error.to_string().contains("skip_feasibility_check=True"),
                            "{error:#}"
                        );
                    }
                } else if family == 0 {
                    let legacy = Instance::from_v1_bytes(&instance.to_v1_bytes().unwrap()).unwrap();
                    assert!(
                        !legacy.inactive_constraints()[&10.into()]
                            .1
                            .skip_feasibility_check
                    );
                    assert!(parametric.to_v1_bytes().is_ok());
                    assert!(solution.to_v1_bytes().is_ok());
                    assert!(samples.to_v1_bytes().is_ok());
                }
            }
        }
    }

    #[test]
    fn direct_v1_collection_conversions_reject_skipped_rows() {
        let instance = inactive_fixture(0, true);
        let collection: ConstraintCollection<Constraint> = instance.constraint_collection().clone();
        let result: crate::Result<(Vec<v1::Constraint>, Vec<v1::RemovedConstraint>)> =
            collection.try_into();
        assert!(result.is_err());
        let state = v1::State::from_iter([(0, 1.0), (1, 1.0)]);
        let solution = instance.evaluate(&state, crate::ATol::default()).unwrap();
        let evaluated: EvaluatedCollection<Constraint> = solution.evaluated_constraints().clone();
        let result: crate::Result<Vec<v1::EvaluatedConstraint>> = evaluated.try_into();
        assert!(result.is_err());
        let samples = instance
            .evaluate_samples(
                &Sampled::from((SampleID::from(7), state)),
                crate::ATol::default(),
            )
            .unwrap();
        assert!(samples
            .constraints()
            .clone()
            .into_v1(crate::ATol::default())
            .is_err());
    }

    #[test]
    fn legacy_metadata_encoding_defaults_to_checked_inactive() {
        // The old message carried only fields 1 and 2. Verify those exact bytes
        // remain readable after the source-level message/field renames.
        #[derive(Clone, PartialEq, prost::Message)]
        struct LegacyInactiveReason {
            #[prost(string, tag = "1")]
            reason: String,
            #[prost(btree_map = "string, string", tag = "2")]
            parameters: BTreeMap<String, String>,
        }
        let legacy = LegacyInactiveReason {
            reason: "preprocess".into(),
            parameters: BTreeMap::from([("rule".into(), "redundant".into())]),
        };
        let metadata =
            v2::InactiveConstraintMetadata::decode(legacy.encode_to_vec().as_slice()).unwrap();
        assert_eq!(metadata.reason, legacy.reason);
        assert_eq!(metadata.parameters, legacy.parameters);
        assert!(!metadata.skip_feasibility_check);

        #[derive(Clone, PartialEq, prost::Message)]
        struct LegacyRegularConstraintCollection {
            #[prost(btree_map = "uint64, message", tag = "1")]
            active: BTreeMap<u64, v2::RegularConstraint>,
            #[prost(btree_map = "uint64, message", tag = "2")]
            inactive: BTreeMap<u64, v2::RegularConstraint>,
            #[prost(btree_map = "uint64, message", tag = "3")]
            inactive_metadatas: BTreeMap<u64, LegacyInactiveReason>,
            #[prost(btree_map = "uint64, message", tag = "4")]
            contexts: BTreeMap<u64, v2::ConstraintContext>,
        }
        let old_collection = LegacyRegularConstraintCollection {
            active: BTreeMap::new(),
            inactive: BTreeMap::from([(
                10,
                v2::RegularConstraint {
                    equality: v1::Equality::LessThanOrEqualToZero as i32,
                    function: Some(
                        Function::from(crate::Coefficient::try_from(1.0).unwrap()).into(),
                    ),
                },
            )]),
            inactive_metadatas: BTreeMap::from([(10, legacy)]),
            contexts: BTreeMap::from([(
                10,
                v2::ConstraintContext {
                    label: Some(v2::ModelingLabel {
                        name: Some("legacy_constraint".into()),
                        ..Default::default()
                    }),
                    ..Default::default()
                },
            )]),
        };
        let collection =
            v2::RegularConstraintCollection::decode(old_collection.encode_to_vec().as_slice())
                .unwrap()
                .parse(&())
                .unwrap();
        assert!(collection.active().is_empty());
        let (_, metadata) = &collection.inactive()[&10.into()];
        assert_eq!(metadata.reason, "preprocess");
        assert_eq!(metadata.parameters["rule"], "redundant");
        assert_eq!(metadata.role(), R::FeasibilityCheck);
        assert_eq!(
            collection.context().name(10.into()),
            Some("legacy_constraint")
        );
    }
}
