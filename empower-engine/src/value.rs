use serde::{Deserialize, Serialize};

use crate::{assets::AssetId, compiler::formula::MathFunction};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum BaseType {
    Integer,
    Float,
    Bool,
    Text,
    Image,
    Point2d,
    MathFunction,
}

impl BaseType {
    pub const ALL: &'static [BaseType] = &[
        BaseType::Integer,
        BaseType::Float,
        BaseType::Bool,
        BaseType::Text,
        BaseType::Image,
        BaseType::Point2d,
        BaseType::MathFunction,
    ];

    pub fn type_name(self) -> &'static str {
        match self {
            BaseType::Integer => "integer",
            BaseType::Float => "float",
            BaseType::Bool => "bool",
            BaseType::Text => "text",
            BaseType::Image => "image",
            BaseType::Point2d => "point2d",
            BaseType::MathFunction => "math_function",
        }
    }

    pub fn from_type_name(type_name: &str) -> Option<Self> {
        match type_name {
            "integer" => Some(BaseType::Integer),
            "float" => Some(BaseType::Float),
            "bool" => Some(BaseType::Bool),
            "text" => Some(BaseType::Text),
            "image" => Some(BaseType::Image),
            "point2d" => Some(BaseType::Point2d),
            "math_function" => Some(BaseType::MathFunction),
            _ => None,
        }
    }

    pub fn default_value(self) -> Value {
        match self {
            BaseType::Integer => Value::Integer(0),
            BaseType::Float => Value::Float(0.0),
            BaseType::Bool => Value::Bool(false),
            BaseType::Text => Value::Text(String::new()),
            BaseType::Image => Value::Image(None),
            BaseType::Point2d => Value::Point2d(0.0, 0.0),
            BaseType::MathFunction => Value::MathFunction(MathFunction::default()),
        }
    }
}

impl std::fmt::Display for BaseType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.type_name())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ContainerKind {
    Single,
    List,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ValueType {
    pub base: BaseType,
    pub container: ContainerKind,
}

impl ValueType {
    pub const fn single(base: BaseType) -> Self {
        Self {
            base,
            container: ContainerKind::Single,
        }
    }

    pub const fn list(base: BaseType) -> Self {
        Self {
            base,
            container: ContainerKind::List,
        }
    }

    pub fn default_value(self) -> Value {
        match self.container {
            ContainerKind::Single => self.base.default_value(),
            ContainerKind::List => Value::List(Vec::new()),
        }
    }

    pub fn type_string(self) -> String {
        self.to_string()
    }
}

impl std::fmt::Display for ValueType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.container {
            ContainerKind::Single => f.write_str(self.base.type_name()),
            ContainerKind::List => write!(f, "list<{}>", self.base.type_name()),
        }
    }
}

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
    pub fn single_base_type(&self) -> Option<BaseType> {
        match self {
            Value::Integer(_) => Some(BaseType::Integer),
            Value::Float(_) => Some(BaseType::Float),
            Value::Bool(_) => Some(BaseType::Bool),
            Value::Text(_) => Some(BaseType::Text),
            Value::Image(_) => Some(BaseType::Image),
            Value::Point2d(_, _) => Some(BaseType::Point2d),
            Value::MathFunction(_) => Some(BaseType::MathFunction),
            Value::List(_) => None,
        }
    }

    pub fn matches_type(&self, value_type: ValueType) -> bool {
        match value_type.container {
            ContainerKind::Single => self.single_base_type() == Some(value_type.base),
            ContainerKind::List => match self {
                Value::List(elements) => elements
                    .iter()
                    .all(|element| element.single_base_type() == Some(value_type.base)),
                _ => false,
            },
        }
    }

    pub fn type_string(&self) -> String {
        match self.single_base_type() {
            Some(base_type) => base_type.type_name().to_string(),
            None => "list".to_string(),
        }
    }

    pub fn from_type_string(type_string: &str) -> Option<Self> {
        if type_string == "list" {
            return Some(Value::List(Vec::new()));
        }

        BaseType::from_type_name(type_string).map(BaseType::default_value)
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base_type_roundtrips_type_name_and_default_value() {
        let all_base_types = [
            BaseType::Integer,
            BaseType::Float,
            BaseType::Bool,
            BaseType::Text,
            BaseType::Image,
            BaseType::Point2d,
            BaseType::MathFunction,
        ];

        for base_type in all_base_types {
            let parsed = BaseType::from_type_name(base_type.type_name());
            assert_eq!(parsed, Some(base_type));

            let default_value = base_type.default_value();
            assert_eq!(default_value.single_base_type(), Some(base_type));
            assert_eq!(default_value.type_string(), base_type.type_name());
            assert!(default_value.matches_type(ValueType::single(base_type)));
            assert!(!default_value.matches_type(ValueType::list(base_type)));
        }

        assert_eq!(BaseType::from_type_name("unknown"), None);
    }

    #[test]
    fn value_type_formats_and_matches_typed_lists() {
        let point_list_type = ValueType::list(BaseType::Point2d);
        let integer_list_type = ValueType::list(BaseType::Integer);

        assert_eq!(point_list_type.to_string(), "list<point2d>");
        assert_eq!(ValueType::single(BaseType::Image).to_string(), "image");
        assert_eq!(point_list_type.default_value(), Value::List(Vec::new()));

        let points = Value::List(vec![Value::Point2d(1.0, 2.0), Value::Point2d(3.0, 4.0)]);
        assert!(points.matches_type(point_list_type));
        assert!(!points.matches_type(integer_list_type));
        assert!(!points.matches_type(ValueType::single(BaseType::Point2d)));

        let empty_list = Value::List(Vec::new());
        assert!(empty_list.matches_type(point_list_type));
        assert!(empty_list.matches_type(integer_list_type));

        let mixed_list = Value::List(vec![Value::Point2d(1.0, 2.0), Value::Integer(3)]);
        assert!(!mixed_list.matches_type(point_list_type));
        let nested_list = Value::List(vec![Value::List(Vec::new())]);
        assert!(!nested_list.matches_type(point_list_type));

        assert_eq!(
            Value::from_type_string("text"),
            Some(Value::Text(String::new()))
        );
        assert_eq!(
            Value::from_type_string("list"),
            Some(Value::List(Vec::new()))
        );
    }

    #[test]
    fn value_type_roundtrips_json() {
        let types = vec![
            ValueType::single(BaseType::Image),
            ValueType::list(BaseType::Point2d),
        ];
        let json = serde_json::to_string(&types).unwrap();
        let restored: Vec<ValueType> = serde_json::from_str(&json).unwrap();
        assert_eq!(restored, types);
    }
}
