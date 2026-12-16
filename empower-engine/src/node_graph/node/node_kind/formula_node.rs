use serde::{Deserialize, Serialize};

use super::NodeKind;
use crate::{
    assets::Assets,
    compiler::{
        CompilePlan, CompilePlanStep, Instruction, RegisterAddress,
        formula::{MathFunction, ParsedFormula, parse_formula_input},
    },
    node_graph::{
        node::{RichTextMode, SettingsKind},
        port::PortDefinition,
    },
    project::ProjectState,
    value::Value,
};

#[derive(Serialize, Deserialize, Clone)]
pub struct FormulaNode {
    pub expression: String,
    #[serde(default)]
    cached_variables: Vec<String>,
    #[serde(default)]
    cached_function_name: Option<String>,
}

impl FormulaNode {
    pub fn new() -> Self {
        Self::from_expression("a + b")
    }

    pub fn from_expression(expression: impl Into<String>) -> Self {
        let expression = expression.into();
        let (cached_variables, cached_function_name) = match parse_formula_input(&expression) {
            Ok(ParsedFormula::Expression(compiled)) => (compiled.variables, None),
            Ok(ParsedFormula::Function(compiled)) => {
                (compiled.captured_variables, Some(compiled.name))
            }
            Err(_) => (Vec::new(), None),
        };

        Self {
            expression,
            cached_variables,
            cached_function_name,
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
        // Keep the last valid signature so mid-keystroke syntax errors do not drop wires.
        match parse_formula_input(&self.expression) {
            Ok(ParsedFormula::Expression(compiled)) => {
                self.cached_variables = compiled.variables;
                self.cached_function_name = None;
            }
            Ok(ParsedFormula::Function(compiled)) => {
                self.cached_variables = compiled.captured_variables;
                self.cached_function_name = Some(compiled.name);
            }
            Err(_) => {}
        }

        vec![SettingsKind::RichText {
            value: &mut self.expression,
            mode: RichTextMode::Math,
        }]
    }

    fn input_port_definitions(&self) -> Vec<PortDefinition> {
        let parsed = parse_formula_input(&self.expression).ok();
        let variables: &[String] = match parsed.as_ref() {
            Some(ParsedFormula::Expression(compiled)) => &compiled.variables,
            Some(ParsedFormula::Function(compiled)) => &compiled.captured_variables,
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
        let parsed = parse_formula_input(&self.expression).ok();
        let function_name: Option<&str> = match parsed.as_ref() {
            Some(ParsedFormula::Expression(_)) => None,
            Some(ParsedFormula::Function(compiled)) => Some(compiled.name.as_str()),
            None => self.cached_function_name.as_deref(),
        };

        match function_name {
            Some(name) => vec![PortDefinition::new_output_data_port(
                name.to_string(),
                vec![Value::MathFunction(MathFunction::default())],
            )],
            None => vec![PortDefinition::new_output_data_port(
                "result".to_string(),
                vec![Value::Float(0.0)],
            )],
        }
    }

    fn compile(
        &self,
        input: &[RegisterAddress],
        output: &[RegisterAddress],
        _: &Assets,
        _: &ProjectState,
    ) -> Result<CompilePlan, String> {
        match parse_formula_input(&self.expression)? {
            ParsedFormula::Expression(compiled) => {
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
            ParsedFormula::Function(compiled) => {
                if input.len() != compiled.captured_variables.len() {
                    return Err(format!(
                        "Math function '{}' expects {} captured input port(s), found {}",
                        self.expression,
                        compiled.captured_variables.len(),
                        input.len()
                    ));
                }

                Ok(CompilePlan {
                    steps: vec![CompilePlanStep::Emit(Instruction::CreateMathFunction {
                        name: compiled.name,
                        parameter_count: compiled.parameters.len(),
                        operations: compiled.operations,
                        captured_inputs: input.to_vec(),
                        output: output[0],
                    })],
                })
            }
        }
    }
}
