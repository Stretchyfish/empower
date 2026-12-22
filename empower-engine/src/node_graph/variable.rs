use serde::{Deserialize, Serialize};

use crate::value::{Value, ValueType};

pub type VariableId = u64;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum VariableScope {
    Local,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct VariableReference {
    pub scope: VariableScope,
    pub variable_id: VariableId,
}

impl VariableReference {
    pub const fn local(variable_id: VariableId) -> Self {
        Self {
            scope: VariableScope::Local,
            variable_id,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct VariableDefinition {
    pub id: VariableId,
    pub name: String,
    pub value_type: ValueType,
    pub default_value: Value,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct VariableTable {
    #[serde(default = "default_next_variable_id")]
    next_id: VariableId,
    #[serde(default)]
    variables: Vec<VariableDefinition>,
}

fn default_next_variable_id() -> VariableId {
    1
}

impl Default for VariableTable {
    fn default() -> Self {
        Self::new()
    }
}

impl VariableTable {
    pub fn new() -> Self {
        Self {
            next_id: 1,
            variables: Vec::new(),
        }
    }

    pub fn variables(&self) -> &[VariableDefinition] {
        &self.variables
    }

    pub fn len(&self) -> usize {
        self.variables.len()
    }

    pub fn is_empty(&self) -> bool {
        self.variables.is_empty()
    }

    pub fn get(&self, variable_id: VariableId) -> Option<&VariableDefinition> {
        self.variables
            .iter()
            .find(|variable| variable.id == variable_id)
    }

    fn get_mut(&mut self, variable_id: VariableId) -> Option<&mut VariableDefinition> {
        self.variables
            .iter_mut()
            .find(|variable| variable.id == variable_id)
    }

    pub fn next_default_name(&self) -> String {
        let mut index = 1usize;
        loop {
            let candidate = format!("variable_{}", index);
            if !self
                .variables
                .iter()
                .any(|variable| variable.name == candidate)
            {
                return candidate;
            }
            index += 1;
        }
    }

    pub fn add(
        &mut self,
        name: impl Into<String>,
        value_type: ValueType,
        default_value: Option<Value>,
    ) -> VariableId {
        let max_existing_id = self
            .variables
            .iter()
            .map(|variable| variable.id)
            .max()
            .unwrap_or(0);
        if self.next_id <= max_existing_id {
            self.next_id = max_existing_id + 1;
        }

        let id = self.next_id;
        self.next_id += 1;

        let resolved_default = default_value
            .filter(|value| value.matches_type(value_type))
            .unwrap_or_else(|| value_type.default_value());

        self.variables.push(VariableDefinition {
            id,
            name: name.into(),
            value_type,
            default_value: resolved_default,
        });

        id
    }

    pub fn rename(&mut self, variable_id: VariableId, name: impl Into<String>) -> bool {
        let Some(variable) = self.get_mut(variable_id) else {
            return false;
        };
        variable.name = name.into();
        true
    }

    pub fn set_type(&mut self, variable_id: VariableId, value_type: ValueType) -> bool {
        let Some(variable) = self.get_mut(variable_id) else {
            return false;
        };
        if variable.value_type == value_type {
            return false;
        }
        variable.value_type = value_type;
        if !variable.default_value.matches_type(value_type) {
            variable.default_value = value_type.default_value();
        }
        true
    }

    pub fn set_default_value(
        &mut self,
        variable_id: VariableId,
        value: Value,
    ) -> Result<(), String> {
        let Some(variable) = self.get_mut(variable_id) else {
            return Err(format!("Variable {} does not exist", variable_id));
        };
        if !value.matches_type(variable.value_type) {
            return Err(format!(
                "Default value for variable '{}' does not match type {}",
                variable.name, variable.value_type
            ));
        }
        variable.default_value = value;
        Ok(())
    }

    pub fn remove(&mut self, variable_id: VariableId) -> Option<VariableDefinition> {
        let position = self
            .variables
            .iter()
            .position(|variable| variable.id == variable_id)?;
        Some(self.variables.remove(position))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::value::BaseType;

    #[test]
    fn variable_table_manages_ids_defaults_and_mutations() {
        let mut table = VariableTable::new();
        assert_eq!(table.next_default_name(), "variable_1");

        // Mismatched default value falls back to the type's default.
        let id1 = table.add(
            "variable_1",
            ValueType::single(BaseType::Integer),
            Some(Value::Bool(true)),
        );
        assert_eq!(table.get(id1).unwrap().default_value, Value::Integer(0));
        assert_eq!(table.next_default_name(), "variable_2");

        // Removing an entry keeps IDs strictly monotonic while allowing name reuse.
        let id2 = table.add("variable_2", ValueType::single(BaseType::Float), None);
        assert!(id2 > id1);
        assert!(table.remove(id1).is_some());
        assert_eq!(table.next_default_name(), "variable_1");
        let id3 = table.add("variable_1", ValueType::single(BaseType::Bool), None);
        assert!(id3 > id2);

        // Rename & missing rename.
        assert!(table.rename(id3, "flag"));
        assert_eq!(table.get(id3).unwrap().name, "flag");
        assert!(!table.rename(999, "missing"));

        // set_type resets incompatible default; no-op returns false.
        assert!(table.set_default_value(id3, Value::Bool(true)).is_ok());
        assert!(table.set_default_value(id3, Value::Integer(1)).is_err());
        assert!(!table.set_type(id3, ValueType::single(BaseType::Bool)));
        assert!(table.set_type(id3, ValueType::single(BaseType::Text)));
        assert_eq!(
            table.get(id3).unwrap().default_value,
            Value::Text(String::new())
        );

        // Deserializing with stale next_id recovers cleanly.
        let json = r#"{"next_id":1,"variables":[{"id":10,"name":"x","value_type":{"base":"Integer","container":"Single"},"default_value":{"Integer":7}}]}"#;
        let mut restored: VariableTable = serde_json::from_str(json).unwrap();
        let next_id = restored.add("y", ValueType::single(BaseType::Integer), None);
        assert_eq!(next_id, 11);
    }
}
