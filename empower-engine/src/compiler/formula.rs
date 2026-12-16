use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum FormulaFunction {
    Sin,
    Cos,
    Tan,
    Abs,
    Sqrt,
    Floor,
    Ceil,
    Round,
    Min,
    Max,
    Clamp,
}

impl FormulaFunction {
    pub fn is_builtin_name(name: &str) -> bool {
        Self::from_name(name).is_some()
    }

    fn from_name(name: &str) -> Option<Self> {
        match name {
            "sin" => Some(Self::Sin),
            "cos" => Some(Self::Cos),
            "tan" => Some(Self::Tan),
            "abs" => Some(Self::Abs),
            "sqrt" => Some(Self::Sqrt),
            "floor" => Some(Self::Floor),
            "ceil" => Some(Self::Ceil),
            "round" => Some(Self::Round),
            "min" => Some(Self::Min),
            "max" => Some(Self::Max),
            "clamp" => Some(Self::Clamp),
            _ => None,
        }
    }

    fn expected_argument_count(self) -> usize {
        match self {
            Self::Sin
            | Self::Cos
            | Self::Tan
            | Self::Abs
            | Self::Sqrt
            | Self::Floor
            | Self::Ceil
            | Self::Round => 1,
            Self::Min | Self::Max => 2,
            Self::Clamp => 3,
        }
    }
}

#[derive(Clone, Debug, PartialEq, PartialOrd, Serialize, Deserialize)]
pub enum FormulaOperation {
    PushConstant(f32),
    PushVariable(usize),
    Negate,
    Add,
    Subtract,
    Multiply,
    Divide,
    Modulo,
    Power,
    Call(FormulaFunction),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CompiledFormula {
    pub variables: Vec<String>,
    pub operations: Vec<FormulaOperation>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CompiledMathFunction {
    pub name: String,
    pub parameters: Vec<String>,
    pub captured_variables: Vec<String>,
    pub operations: Vec<FormulaOperation>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum ParsedFormula {
    Expression(CompiledFormula),
    Function(CompiledMathFunction),
}

#[derive(Clone, Debug, PartialEq, PartialOrd, Serialize, Deserialize)]
pub struct MathFunction {
    pub name: String,
    pub parameter_count: usize,
    pub operations: Vec<FormulaOperation>,
    pub captured_values: Vec<f32>,
}

impl MathFunction {
    pub fn evaluate(&self, arguments: &[f32]) -> Result<f32, String> {
        let mut input_buffer = Vec::with_capacity(arguments.len() + self.captured_values.len());
        let mut stack_buffer = Vec::with_capacity(8);
        self.evaluate_with_buffers(arguments, &mut input_buffer, &mut stack_buffer)
    }

    pub fn evaluate_with_buffers(
        &self,
        arguments: &[f32],
        input_buffer: &mut Vec<f32>,
        stack_buffer: &mut Vec<f32>,
    ) -> Result<f32, String> {
        if arguments.len() != self.parameter_count {
            return Err(format!(
                "Math function '{}' expects {} argument(s), got {}",
                self.name,
                self.parameter_count,
                arguments.len()
            ));
        }

        input_buffer.clear();
        input_buffer.extend_from_slice(arguments);
        input_buffer.extend_from_slice(&self.captured_values);
        evaluate_formula_with_stack(&self.operations, input_buffer, stack_buffer)
    }
}

impl Default for MathFunction {
    fn default() -> Self {
        Self {
            name: "f".to_string(),
            parameter_count: 1,
            operations: vec![FormulaOperation::PushVariable(0)],
            captured_values: Vec::new(),
        }
    }
}

pub fn builtin_constant_value(name: &str) -> Option<f32> {
    match name {
        "pi" => Some(std::f32::consts::PI),
        "e" => Some(std::f32::consts::E),
        _ => None,
    }
}

pub fn is_builtin_constant_name(name: &str) -> bool {
    builtin_constant_value(name).is_some()
}

pub fn parse_formula_input(input: &str) -> Result<ParsedFormula, String> {
    if let Some((signature_part, body_part)) = input.split_once('=') {
        if body_part.contains('=') {
            return Err("Formula cannot contain more than one '='".to_string());
        }
        let (name, parameters) = parse_function_signature(signature_part)?;
        let parameter_count = parameters.len();
        let compiled_body = parse_expression_with_initial_variables(body_part, parameters.clone())?;
        let captured_variables = compiled_body.variables[parameter_count..].to_vec();

        Ok(ParsedFormula::Function(CompiledMathFunction {
            name,
            parameters,
            captured_variables,
            operations: compiled_body.operations,
        }))
    } else {
        Ok(ParsedFormula::Expression(parse_formula(input)?))
    }
}

pub fn parse_formula(input: &str) -> Result<CompiledFormula, String> {
    parse_expression_with_initial_variables(input, Vec::new())
}

fn parse_expression_with_initial_variables(
    input: &str,
    initial_variables: Vec<String>,
) -> Result<CompiledFormula, String> {
    let tokens = tokenize(input)?;
    if tokens.is_empty() {
        return Err("Formula cannot be empty".to_string());
    }

    let mut parser = Parser {
        tokens,
        position: 0,
        variables: initial_variables,
        operations: Vec::new(),
    };

    parser.parse_expression()?;

    if let Some(token) = parser.peek() {
        return Err(format!("Unexpected token '{:?}' in formula", token));
    }

    Ok(CompiledFormula {
        variables: parser.variables,
        operations: parser.operations,
    })
}

fn parse_function_signature(signature: &str) -> Result<(String, Vec<String>), String> {
    let tokens = tokenize(signature)?;
    let mut position = 0;

    let name = match tokens.get(position) {
        Some(Token::Identifier(identifier)) => {
            position += 1;
            identifier.clone()
        }
        _ => {
            return Err(
                "Function signature before '=' must start with a name, e.g. f(x)".to_string(),
            );
        }
    };

    if is_builtin_constant_name(&name) {
        return Err(format!(
            "Function name '{}' conflicts with a built-in constant",
            name
        ));
    }

    if !matches!(tokens.get(position), Some(Token::LeftParenthesis)) {
        return Err(format!(
            "Expected '(' after function name '{}', e.g. {}(x)",
            name, name
        ));
    }
    position += 1;

    let mut parameters = Vec::new();
    while !matches!(tokens.get(position), Some(Token::RightParenthesis)) {
        let parameter_name = match tokens.get(position) {
            Some(Token::Identifier(identifier)) => {
                position += 1;
                identifier.clone()
            }
            _ => {
                return Err(
                    "Expected parameter name inside function signature, e.g. f(x)".to_string(),
                );
            }
        };

        if is_builtin_constant_name(&parameter_name) {
            return Err(format!(
                "Parameter '{}' conflicts with a built-in constant",
                parameter_name
            ));
        }

        if parameters.contains(&parameter_name) {
            return Err(format!(
                "Duplicate parameter '{}' in function signature",
                parameter_name
            ));
        }

        parameters.push(parameter_name);

        match tokens.get(position) {
            Some(Token::Comma) => {
                position += 1;
                if matches!(tokens.get(position), Some(Token::RightParenthesis)) {
                    return Err("Unexpected trailing ',' in function signature".to_string());
                }
            }
            Some(Token::RightParenthesis) => break,
            _ => {
                return Err("Expected ',' or ')' in function signature".to_string());
            }
        }
    }

    if !matches!(tokens.get(position), Some(Token::RightParenthesis)) {
        return Err("Expected closing ')' in function signature".to_string());
    }
    position += 1;

    if position != tokens.len() {
        return Err("Unexpected tokens after function signature".to_string());
    }

    if parameters.is_empty() {
        return Err("Math function must declare at least one parameter, e.g. f(x)".to_string());
    }

    Ok((name, parameters))
}

pub fn evaluate_formula(operations: &[FormulaOperation], inputs: &[f32]) -> Result<f32, String> {
    let mut stack: Vec<f32> = Vec::with_capacity(8);
    evaluate_formula_with_stack(operations, inputs, &mut stack)
}

fn evaluate_formula_with_stack(
    operations: &[FormulaOperation],
    inputs: &[f32],
    stack: &mut Vec<f32>,
) -> Result<f32, String> {
    stack.clear();

    for operation in operations {
        match *operation {
            FormulaOperation::PushConstant(value) => stack.push(value),
            FormulaOperation::PushVariable(index) => {
                let value = *inputs
                    .get(index)
                    .ok_or_else(|| format!("Formula input index {} is out of bounds", index))?;
                if !value.is_finite() {
                    return Err("Formula input value is not finite".to_string());
                }
                stack.push(value);
            }
            FormulaOperation::Negate => {
                let value = pop_one(stack)?;
                stack.push(-value);
            }
            FormulaOperation::Add => {
                let (left, right) = pop_two(stack)?;
                stack.push(left + right);
            }
            FormulaOperation::Subtract => {
                let (left, right) = pop_two(stack)?;
                stack.push(left - right);
            }
            FormulaOperation::Multiply => {
                let (left, right) = pop_two(stack)?;
                stack.push(left * right);
            }
            FormulaOperation::Divide => {
                let (left, right) = pop_two(stack)?;
                if right == 0.0 {
                    return Err("Division by zero in formula".to_string());
                }
                stack.push(left / right);
            }
            FormulaOperation::Modulo => {
                let (left, right) = pop_two(stack)?;
                if right == 0.0 {
                    return Err("Modulo by zero in formula".to_string());
                }
                stack.push(left % right);
            }
            FormulaOperation::Power => {
                let (left, right) = pop_two(stack)?;
                let value = left.powf(right);
                if !value.is_finite() {
                    return Err("Power operation produced a non-finite result".to_string());
                }
                stack.push(value);
            }
            FormulaOperation::Call(function) => {
                let result = evaluate_function(function, stack)?;
                stack.push(result);
            }
        }
    }

    if stack.len() != 1 {
        return Err(format!(
            "Invalid formula evaluation state: expected 1 value on stack, found {}",
            stack.len()
        ));
    }

    let result = stack[0];
    if !result.is_finite() {
        return Err("Formula evaluation produced a non-finite result".to_string());
    }

    Ok(result)
}

fn evaluate_function(function: FormulaFunction, stack: &mut Vec<f32>) -> Result<f32, String> {
    match function {
        FormulaFunction::Sin => Ok(pop_one(stack)?.sin()),
        FormulaFunction::Cos => Ok(pop_one(stack)?.cos()),
        FormulaFunction::Tan => Ok(pop_one(stack)?.tan()),
        FormulaFunction::Abs => Ok(pop_one(stack)?.abs()),
        FormulaFunction::Sqrt => {
            let value = pop_one(stack)?;
            if value < 0.0 {
                return Err("Square root of negative number in formula".to_string());
            }
            Ok(value.sqrt())
        }
        FormulaFunction::Floor => Ok(pop_one(stack)?.floor()),
        FormulaFunction::Ceil => Ok(pop_one(stack)?.ceil()),
        FormulaFunction::Round => Ok(pop_one(stack)?.round()),
        FormulaFunction::Min => {
            let (first, second) = pop_two(stack)?;
            Ok(first.min(second))
        }
        FormulaFunction::Max => {
            let (first, second) = pop_two(stack)?;
            Ok(first.max(second))
        }
        FormulaFunction::Clamp => {
            let maximum = pop_one(stack)?;
            let minimum = pop_one(stack)?;
            let value = pop_one(stack)?;
            if !minimum.is_finite() || !maximum.is_finite() || minimum > maximum {
                return Err(
                    "Invalid clamp bounds in formula: minimum must be finite and <= maximum"
                        .to_string(),
                );
            }
            Ok(value.clamp(minimum, maximum))
        }
    }
}

fn pop_one(stack: &mut Vec<f32>) -> Result<f32, String> {
    stack
        .pop()
        .ok_or_else(|| "Formula stack underflow".to_string())
}

fn pop_two(stack: &mut Vec<f32>) -> Result<(f32, f32), String> {
    let right = pop_one(stack)?;
    let left = pop_one(stack)?;
    Ok((left, right))
}

#[derive(Debug, PartialEq)]
enum Token {
    Number(f32),
    Identifier(String),
    Plus,
    Minus,
    Star,
    Slash,
    Percent,
    Caret,
    LeftParenthesis,
    RightParenthesis,
    Comma,
}

fn tokenize(input: &str) -> Result<Vec<Token>, String> {
    let mut tokens = Vec::new();
    let mut characters = input.chars().peekable();

    while let Some(&character) = characters.peek() {
        if character.is_whitespace() {
            characters.next();
            continue;
        }

        match character {
            '+' => {
                characters.next();
                tokens.push(Token::Plus);
            }
            '-' => {
                characters.next();
                tokens.push(Token::Minus);
            }
            '*' => {
                characters.next();
                tokens.push(Token::Star);
            }
            '/' => {
                characters.next();
                tokens.push(Token::Slash);
            }
            '%' => {
                characters.next();
                tokens.push(Token::Percent);
            }
            '^' => {
                characters.next();
                tokens.push(Token::Caret);
            }
            '(' => {
                characters.next();
                tokens.push(Token::LeftParenthesis);
            }
            ')' => {
                characters.next();
                tokens.push(Token::RightParenthesis);
            }
            ',' => {
                characters.next();
                tokens.push(Token::Comma);
            }
            '0'..='9' | '.' => {
                let mut number_text = String::new();
                let mut seen_decimal_point = false;
                while let Some(&current) = characters.peek() {
                    if current.is_ascii_digit() {
                        number_text.push(current);
                        characters.next();
                    } else if current == '.' && !seen_decimal_point {
                        seen_decimal_point = true;
                        number_text.push(current);
                        characters.next();
                    } else {
                        break;
                    }
                }
                let value = number_text
                    .parse::<f32>()
                    .map_err(|_| format!("Invalid number '{}' in formula", number_text))?;
                if !value.is_finite() {
                    return Err(format!(
                        "Number '{}' is out of range in formula",
                        number_text
                    ));
                }
                tokens.push(Token::Number(value));
            }
            current if current.is_ascii_alphabetic() || current == '_' => {
                let mut identifier = String::new();
                while let Some(&next_character) = characters.peek() {
                    if next_character.is_ascii_alphanumeric() || next_character == '_' {
                        identifier.push(next_character);
                        characters.next();
                    } else {
                        break;
                    }
                }
                tokens.push(Token::Identifier(identifier));
            }
            other => {
                return Err(format!("Unexpected character '{}' in formula", other));
            }
        }
    }

    Ok(tokens)
}

struct Parser {
    tokens: Vec<Token>,
    position: usize,
    variables: Vec<String>,
    operations: Vec<FormulaOperation>,
}

impl Parser {
    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.position)
    }

    fn next(&mut self) -> Option<&Token> {
        let token = self.tokens.get(self.position);
        if token.is_some() {
            self.position += 1;
        }
        token
    }

    fn variable_index(&mut self, name: &str) -> usize {
        if let Some(index) = self.variables.iter().position(|existing| existing == name) {
            return index;
        }
        let index = self.variables.len();
        self.variables.push(name.to_string());
        index
    }

    fn parse_expression(&mut self) -> Result<(), String> {
        self.parse_term()?;
        while let Some(token) = self.peek() {
            let operation = match token {
                Token::Plus => FormulaOperation::Add,
                Token::Minus => FormulaOperation::Subtract,
                _ => break,
            };
            self.next();
            self.parse_term()?;
            self.operations.push(operation);
        }
        Ok(())
    }

    fn parse_term(&mut self) -> Result<(), String> {
        self.parse_unary()?;
        while let Some(token) = self.peek() {
            let operation = match token {
                Token::Star => FormulaOperation::Multiply,
                Token::Slash => FormulaOperation::Divide,
                Token::Percent => FormulaOperation::Modulo,
                _ => break,
            };
            self.next();
            self.parse_unary()?;
            self.operations.push(operation);
        }
        Ok(())
    }

    // Unary binds looser than power so `-x^2` parses as `-(x^2)` while `2^-3` parses as `2^(-3)`.
    fn parse_unary(&mut self) -> Result<(), String> {
        match self.peek() {
            Some(Token::Minus) => {
                self.next();
                self.parse_unary()?;
                self.operations.push(FormulaOperation::Negate);
                Ok(())
            }
            Some(Token::Plus) => {
                self.next();
                self.parse_unary()
            }
            _ => self.parse_power(),
        }
    }

    fn parse_power(&mut self) -> Result<(), String> {
        self.parse_primary()?;
        if matches!(self.peek(), Some(Token::Caret)) {
            self.next();
            self.parse_unary()?;
            self.operations.push(FormulaOperation::Power);
        }
        Ok(())
    }

    fn parse_primary(&mut self) -> Result<(), String> {
        match self.peek() {
            Some(Token::Number(value)) => {
                let value = *value;
                self.next();
                self.operations.push(FormulaOperation::PushConstant(value));
                Ok(())
            }
            Some(Token::LeftParenthesis) => {
                self.next();
                self.parse_expression()?;
                if !matches!(self.next(), Some(Token::RightParenthesis)) {
                    return Err("Expected closing ')' in formula".to_string());
                }
                Ok(())
            }
            Some(Token::Identifier(_)) => {
                let name = match self.next() {
                    Some(Token::Identifier(name)) => name.clone(),
                    _ => unreachable!(),
                };

                if matches!(self.peek(), Some(Token::LeftParenthesis)) {
                    self.parse_function_call(&name)
                } else {
                    if let Some(constant) = builtin_constant_value(&name) {
                        self.operations
                            .push(FormulaOperation::PushConstant(constant));
                    } else {
                        let index = self.variable_index(&name);
                        self.operations.push(FormulaOperation::PushVariable(index));
                    }
                    Ok(())
                }
            }
            Some(token) => Err(format!("Unexpected token '{:?}' in formula", token)),
            None => Err("Unexpected end of formula".to_string()),
        }
    }

    fn parse_function_call(&mut self, name: &str) -> Result<(), String> {
        let function = FormulaFunction::from_name(name)
            .ok_or_else(|| format!("Unknown function '{}' in formula", name))?;

        self.next(); // consume '('

        let mut argument_count = 0;
        if !matches!(self.peek(), Some(Token::RightParenthesis)) {
            loop {
                self.parse_expression()?;
                argument_count += 1;
                if matches!(self.peek(), Some(Token::Comma)) {
                    self.next();
                } else {
                    break;
                }
            }
        }

        if !matches!(self.next(), Some(Token::RightParenthesis)) {
            return Err(format!(
                "Expected closing ')' after arguments to '{}'",
                name
            ));
        }

        let expected = function.expected_argument_count();
        if argument_count != expected {
            return Err(format!(
                "Function '{}' expects {} argument(s), got {}",
                name, expected, argument_count
            ));
        }

        self.operations.push(FormulaOperation::Call(function));
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn evaluate(expression: &str, inputs: &[f32]) -> Result<f32, String> {
        let compiled = parse_formula(expression)?;
        evaluate_formula(&compiled.operations, inputs)
    }

    #[test]
    fn precedence_and_parentheses() {
        assert_eq!(evaluate("2 + 3 * 4", &[]).unwrap(), 14.0);
        assert_eq!(evaluate("(2 + 3) * 4", &[]).unwrap(), 20.0);
        assert_eq!(evaluate("10 - 3 - 2", &[]).unwrap(), 5.0);
        assert_eq!(evaluate("20 / 4 / 2", &[]).unwrap(), 2.5);
        assert_eq!(evaluate("10 % 3", &[]).unwrap(), 1.0);
    }

    #[test]
    fn power_associativity_and_unary_minus() {
        assert_eq!(evaluate("2 ^ 3 ^ 2", &[]).unwrap(), 512.0);
        assert_eq!(evaluate("-2 ^ 2", &[]).unwrap(), -4.0);
        assert_eq!(evaluate("(-2) ^ 2", &[]).unwrap(), 4.0);
        assert_eq!(evaluate("2 ^ -2", &[]).unwrap(), 0.25);
        assert_eq!(evaluate("--5", &[]).unwrap(), 5.0);
    }

    #[test]
    fn variables_deduplicated_in_order_of_appearance() {
        let compiled = parse_formula("a * x^2 + b * x + c").unwrap();
        assert_eq!(compiled.variables, vec!["a", "x", "b", "c"]);
        let result = evaluate_formula(&compiled.operations, &[2.0, 3.0, 4.0, 1.0]).unwrap();
        assert_eq!(result, 31.0);
    }

    #[test]
    fn constants_do_not_spawn_variables() {
        let compiled = parse_formula("sin(pi / 2) + e").unwrap();
        assert!(compiled.variables.is_empty());
        let result = evaluate_formula(&compiled.operations, &[]).unwrap();
        assert!((result - (1.0 + std::f32::consts::E)).abs() < 1e-5);
    }

    #[test]
    fn builtin_functions() {
        assert!((evaluate("cos(0)", &[]).unwrap() - 1.0).abs() < 1e-6);
        assert!((evaluate("tan(0)", &[]).unwrap()).abs() < 1e-6);
        assert_eq!(evaluate("abs(-7.5)", &[]).unwrap(), 7.5);
        assert_eq!(evaluate("sqrt(9)", &[]).unwrap(), 3.0);
        assert_eq!(evaluate("floor(2.9)", &[]).unwrap(), 2.0);
        assert_eq!(evaluate("ceil(2.1)", &[]).unwrap(), 3.0);
        assert_eq!(evaluate("round(2.6)", &[]).unwrap(), 3.0);
        assert_eq!(evaluate("min(4, 2)", &[]).unwrap(), 2.0);
        assert_eq!(evaluate("max(4, 2)", &[]).unwrap(), 4.0);
        assert_eq!(evaluate("clamp(15, 0, 10)", &[]).unwrap(), 10.0);
    }

    #[test]
    fn syntax_and_arity_errors() {
        assert!(parse_formula("").is_err());
        assert!(parse_formula("   ").is_err());
        assert!(parse_formula("1 +").is_err());
        assert!(parse_formula("(1 + 2").is_err());
        assert!(parse_formula("1 + 2)").is_err());
        assert!(parse_formula("foo(1)").is_err());
        assert!(parse_formula("sin(1, 2)").is_err());
        assert!(parse_formula("clamp(1, 2)").is_err());
        assert!(parse_formula("1 @ 2").is_err());
    }

    #[test]
    fn runtime_math_errors() {
        assert!(evaluate("1 / 0", &[]).is_err());
        assert!(evaluate("5 % 0", &[]).is_err());
        assert!(evaluate("sqrt(-1)", &[]).is_err());
        assert!(evaluate("clamp(5, 10, 0)", &[]).is_err());
        assert!(evaluate("clamp(1, (-1)^0.5, 2)", &[]).is_err());
        assert!(evaluate("min((-1)^0.5, 5)", &[]).is_err());
        assert!(evaluate("(-2) ^ 0.5", &[]).is_err());
        assert!(evaluate("10 ^ 40", &[]).is_err());
        assert!(parse_formula("9999999999999999999999999999999999999999").is_err());
    }

    #[test]
    fn unary_plus_and_leading_dot_literals() {
        assert_eq!(evaluate("+5 + .5", &[]).unwrap(), 5.5);
        assert_eq!(evaluate("2 ^ +3", &[]).unwrap(), 8.0);
    }

    #[test]
    fn parses_single_and_multi_parameter_math_functions() {
        let parsed = parse_formula_input("wave(x) = sin(x * freq) * amp").unwrap();
        let ParsedFormula::Function(compiled) = parsed else {
            panic!("expected function");
        };
        assert_eq!(compiled.name, "wave");
        assert_eq!(compiled.parameters, vec!["x"]);
        assert_eq!(compiled.captured_variables, vec!["freq", "amp"]);

        let function = MathFunction {
            name: compiled.name,
            parameter_count: compiled.parameters.len(),
            operations: compiled.operations,
            captured_values: vec![2.0, 3.0],
        };
        let value = function.evaluate(&[std::f32::consts::FRAC_PI_4]).unwrap();
        assert!((value - 3.0).abs() < 1e-5);

        let multi = parse_formula_input("f(x, y) = x * scale + y").unwrap();
        let ParsedFormula::Function(multi_compiled) = multi else {
            panic!("expected multi-parameter function");
        };
        assert_eq!(multi_compiled.parameters, vec!["x", "y"]);
        assert_eq!(multi_compiled.captured_variables, vec!["scale"]);

        let multi_function = MathFunction {
            name: multi_compiled.name,
            parameter_count: multi_compiled.parameters.len(),
            operations: multi_compiled.operations,
            captured_values: vec![10.0],
        };
        assert_eq!(multi_function.evaluate(&[2.0, 5.0]).unwrap(), 25.0);
        assert!(multi_function.evaluate(&[2.0]).is_err());
    }

    #[test]
    fn rejects_invalid_function_signatures() {
        assert!(parse_formula_input("f() = 1").is_err());
        assert!(parse_formula_input("y = sin(x)").is_err());
        assert!(parse_formula_input("f(x, x) = x").is_err());
        assert!(parse_formula_input("f(pi) = pi").is_err());
        assert!(parse_formula_input("pi(x) = x").is_err());
        assert!(parse_formula_input("f(x) = g(y) = x").is_err());
        assert!(parse_formula_input("f(x,) = x").is_err());
        assert!(parse_formula_input("f(x) extra = x").is_err());
    }
}
