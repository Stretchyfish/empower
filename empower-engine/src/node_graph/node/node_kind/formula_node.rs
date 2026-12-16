use serde::{Deserialize, Serialize};

use super::NodeKind;
use crate::{
    assets::Assets,
    compiler::{
        CompilePlan, CompilePlanStep, Instruction, RegisterAddress, formula::parse_formula,
    },
    node_graph::{node::SettingsKind, port::PortDefinition},
    project::ProjectState,
    value::Value,
};

#[derive(Serialize, Deserialize, Clone)]
pub struct FormulaNode {
    pub expression: String,
    #[serde(default)]
    cached_variables: Vec<String>,
}

impl FormulaNode {
    pub fn new() -> Self {
        Self::from_expression("a + b")
    }

    pub fn from_expression(expression: impl Into<String>) -> Self {
        let expression = expression.into();
        let cached_variables = parse_formula(&expression)
            .map(|compiled| compiled.variables)
            .unwrap_or_default();

        Self {
            expression,
            cached_variables,
        }
    }
}

impl Default for FormulaNode {
    fn default() -> Self {
        Self::new()
    }
}

#[typetag::serde]
impl NodeKind for FormulaNode {
    fn name(&self) -> &str {
        "formula"
    }

    fn settings(&mut self) -> Vec<SettingsKind<'_>> {
        // Keep the last valid variable list so mid-keystroke syntax errors do not drop wires.
        if let Ok(compiled) = parse_formula(&self.expression) {
            self.cached_variables = compiled.variables;
        }

        vec![SettingsKind::Text {
            label: "formula",
            value: &mut self.expression,
        }]
    }

    fn input_port_definitions(&self) -> Vec<PortDefinition> {
        let parsed = parse_formula(&self.expression).ok();
        let variables: &[String] = match parsed.as_ref() {
            Some(compiled) => &compiled.variables,
            None => &self.cached_variables,
        };

        variables
            .iter()
            .map(|name| {
                PortDefinition::new_input_data_port(
                    name.clone(),
                    vec![Value::Float(0.0), Value::Integer(0)],
                )
            })
            .collect()
    }

    fn output_port_definitions(&self) -> Vec<PortDefinition> {
        vec![PortDefinition::new_output_data_port(
            "result".to_string(),
            vec![Value::Float(0.0)],
        )]
    }

    fn compile(
        &self,
        input: &[RegisterAddress],
        output: &[RegisterAddress],
        _: &Assets,
        _: &ProjectState,
    ) -> Result<CompilePlan, String> {
        let compiled = parse_formula(&self.expression)?;

        if input.len() != compiled.variables.len() {
            return Err(format!(
                "Formula '{}' expects {} input port(s), found {}",
                self.expression,
                compiled.variables.len(),
                input.len()
            ));
        }

        Ok(CompilePlan {
            steps: vec![CompilePlanStep::Emit(Instruction::EvaluateFormula {
                operations: compiled.operations,
                inputs: input.to_vec(),
                output: output[0],
            })],
        })
    }
}
