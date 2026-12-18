use serde::{Deserialize, Serialize};

use crate::{assets::AssetId, compiler::formula::MathFunction};

#[derive(PartialEq, PartialOrd, Debug, Clone, Serialize, Deserialize)]
pub enum Value {
    Integer(i32),
    Float(f32),
    Bool(bool),
    Text(String),
    Image(Option<AssetId>),
    Point2d(f32, f32),
    List(Vec<Value>),
    MathFunction(MathFunction),
}

impl std::fmt::Display for Value {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Value::Integer(integer) => write!(f, "{}", integer),
            Value::Float(float) => write!(f, "{:?}", float), // This is to use the Debug methods instead, an maintain decimal points for whole numbers
            Value::Bool(boolean) => write!(f, "{}", boolean),
            Value::Image(Some(asset_id)) => write!(f, "{}", asset_id),
            Value::Image(None) => f.write_str("none"),
            Value::Point2d(x, y) => write!(f, "[{},{}]", x, y),
            Value::List(_) => f.write_str("list"),
            Value::Text(text) => f.write_str(text),
            Value::MathFunction(function) => {
                write!(
                    f,
                    "{}({} parameter(s))",
                    function.name, function.parameter_count
                )
            }
        }
    }
}

impl Value {
    pub fn type_string(&self) -> String {
        match self {
            Value::Integer(_) => "integer".to_string(),
            Value::Float(_) => "float".to_string(),
            Value::Bool(_) => "bool".to_string(),
            Value::Image(_) => "image".to_string(),
            Value::Point2d(_, _) => "point2d".to_string(),
            Value::List(_) => "list".to_string(),
            Value::Text(_) => "text".to_string(),
            Value::MathFunction(_) => "math_function".to_string(),
        }
    }

    pub fn from_type_string(type_string: &str) -> Option<Self> {
        match type_string {
            "integer" => Some(Value::Integer(0)),
            "float" => Some(Value::Float(0.0)),
            "bool" => Some(Value::Bool(false)),
            "image" => Some(Value::Image(None)),
            "point2d" => Some(Value::Point2d(0.0, 0.0)),
            "list" => Some(Value::List(Vec::new())),
            "math_function" => Some(Value::MathFunction(MathFunction::default())),
            _ => None,
        }
    }

    pub fn try_as_i32(&self) -> Option<i32> {
        match self {
            Value::Integer(int) => Some(*int),
            _ => None,
        }
    }

    pub fn try_as_f32(&self) -> Option<f32> {
        match self {
            Value::Float(float) => Some(*float),
            _ => None,
        }
    }

    pub fn try_as_bool(&self) -> Option<bool> {
        match self {
            Value::Bool(boolean) => Some(*boolean),
            _ => None,
        }
    }

    pub fn try_as_asset_id(&self) -> Option<Option<AssetId>> {
        match self {
            Value::Image(asset_id) => Some(*asset_id),
            _ => None,
        }
    }

    pub fn try_as_str(&self) -> Option<&str> {
        match self {
            Value::Text(text) => Some(text.as_str()),
            _ => None,
        }
    }

    pub fn as_i32(&self) -> i32 {
        match self {
            Value::Integer(int) => *int,
            _ => panic!("tried to convert impossible value to f32"),
        }
    }

    pub fn as_f32(&self) -> f32 {
        match self {
            Value::Float(float) => *float,
            _ => panic!("tried to convert impossible value to f32"),
        }
    }

    pub fn as_bool(&self) -> bool {
        match self {
            Value::Bool(boolean) => *boolean,
            _ => panic!("tried to convert impossible value to bool"),
        }
    }

    pub fn as_asset_id(&self) -> Option<AssetId> {
        match self {
            Value::Image(asset_id) => *asset_id,
            _ => panic!("tried to convert impossible value to asset_id"),
        }
    }

    pub fn as_list(&self) -> Vec<Value> {
        match self {
            Value::List(list) => list.clone(), // @TODO, this is potentially very expensive, consider a better way
            _ => panic!("tried to convert impossible value to list"),
        }
    }

    pub fn as_string(&self) -> String {
        match self {
            Value::Text(text) => text.clone(),
            _ => panic!("tried to convert impossible value to list"),
        }
    }
}
