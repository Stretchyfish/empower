use serde::{Deserialize, Serialize};

use super::NodeKind;
use crate::{
    assets::Assets,
    compiler::{
        CompilePlan, CompilePlanStep, CompiledInput, Instruction, RegisterAddress,
        formula::{ParsedFormula, parse_formula_input},
    },
    node_graph::{
        node::{RichTextMode, SettingsKind},
        port::PortDefinition,
    },
    project::ProjectState,
    value::{BaseType, ValueType},
};

#[derive(Serialize, Deserialize, Clone)]
pub struct FormulaNode {
    pub expression: String,
    #[serde(skip)]
    cached_variables: Vec<String>,
    #[serde(skip)]
    cached_function_name: Option<String>,
}

impl FormulaNode {
    pub fn new() -> Self {
        Self::from_expression("a + b")
    }

    pub fn from_expression(expression: impl Into<String>) -> Self {
        let mut node = Self {
            expression: expression.into(),
            cached_variables: Vec::new(),
            cached_function_name: None,
        };
        node.sync_cached_signature();
        node
    }

    pub fn set_expression(&mut self, expression: impl Into<String>) {
        self.expression = expression.into();
        self.sync_cached_signature();
    }

    pub fn sync_cached_signature(&mut self) {
        if let Some((variables, function_name)) = parse_signature(&self.expression) {
            self.cached_variables = variables;
            self.cached_function_name = function_name;
        }
    }
}

fn parse_signature(expression: &str) -> Option<(Vec<String>, Option<String>)> {
    match parse_formula_input(expression).ok()? {
        ParsedFormula::Expression(compiled) => Some((compiled.variables, None)),
        ParsedFormula::Function(compiled) => {
            Some((compiled.captured_variables, Some(compiled.name)))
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
        self.sync_cached_signature();

        vec![SettingsKind::RichText {
            value: &mut self.expression,
            mode: RichTextMode::Math,
        }]
    }

    fn input_port_definitions(&self) -> Vec<PortDefinition> {
        let parsed = parse_signature(&self.expression);
        let variables: &[String] = match parsed.as_ref() {
            Some((variables, _)) => variables,
            None => &self.cached_variables,
        };

        variables
            .iter()
            .map(|name| {
                PortDefinition::new_input_data_port(
                    name.clone(),
                    vec![
                        ValueType::single(BaseType::Float),
                        ValueType::single(BaseType::Integer),
                    ],
                )
            })
            .collect()
    }

    fn output_port_definitions(&self) -> Vec<PortDefinition> {
        let parsed = parse_signature(&self.expression);
        let function_name: Option<&str> = match parsed.as_ref() {
            Some((_, function_name)) => function_name.as_deref(),
            None => self.cached_function_name.as_deref(),
        };

        match function_name {
            Some(name) => vec![PortDefinition::new_output_data_port(
                name.to_string(),
                vec![ValueType::single(BaseType::MathFunction)],
            )],
            None => vec![PortDefinition::new_output_data_port(
                "result".to_string(),
                vec![ValueType::single(BaseType::Float)],
            )],
        }
    }

    fn compile(
        &self,
        inputs: &[CompiledInput],
        output: &[RegisterAddress],
        _: &Assets,
        _: &ProjectState,
    ) -> Result<CompilePlan, String> {
        let output_register = *output
            .first()
            .ok_or_else(|| "Formula node is missing an output register".to_string())?;
        let input_registers: Vec<RegisterAddress> =
            inputs.iter().map(|input| input.register).collect();

        match parse_formula_input(&self.expression)? {
            ParsedFormula::Expression(compiled) => {
                if input_registers.len() != compiled.variables.len() {
                    return Err(format!(
                        "Formula '{}' expects {} input port(s), found {}",
                        self.expression,
                        compiled.variables.len(),
                        input_registers.len()
                    ));
                }

                Ok(CompilePlan {
                    steps: vec![CompilePlanStep::Emit(Instruction::EvaluateFormula {
                        operations: compiled.operations,
                        inputs: input_registers,
                        output: output_register,
                    })],
                })
            }
            ParsedFormula::Function(compiled) => {
                if input_registers.len() != compiled.captured_variables.len() {
                    return Err(format!(
                        "Math function '{}' expects {} captured input port(s), found {}",
                        self.expression,
                        compiled.captured_variables.len(),
                        input_registers.len()
                    ));
                }

                Ok(CompilePlan {
                    steps: vec![CompilePlanStep::Emit(Instruction::CreateMathFunction {
                        name: compiled.name,
                        parameter_count: compiled.parameters.len(),
                        operations: compiled.operations,
                        captured_inputs: input_registers,
                        output: output_register,
                    })],
                })
            }
        }
    }
}
