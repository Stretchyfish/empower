use std::fmt;

use crate::{assets::AssetId, compiler::InstructionAddress};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RuntimeErrorKind {
    Math(String),
    InvalidInput(String),
    FileIo(String),
    MissingAsset(String),
    TypeMismatch {
        expected: &'static str,
        actual: String,
    },
    Internal(String),
}

impl fmt::Display for RuntimeErrorKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RuntimeErrorKind::Math(reason)
            | RuntimeErrorKind::InvalidInput(reason)
            | RuntimeErrorKind::FileIo(reason)
            | RuntimeErrorKind::MissingAsset(reason)
            | RuntimeErrorKind::Internal(reason) => f.write_str(reason),
            RuntimeErrorKind::TypeMismatch { expected, actual } => {
                write!(f, "Expected value of type '{}', got '{}'", expected, actual)
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RuntimeError {
    pub graph_id: AssetId,
    pub instruction_address: InstructionAddress,
    pub kind: RuntimeErrorKind,
    pub message: String,
}

impl RuntimeError {
    pub fn new(
        graph_id: AssetId,
        instruction_address: InstructionAddress,
        kind: RuntimeErrorKind,
    ) -> Self {
        let message = kind.to_string();
        Self {
            graph_id,
            instruction_address,
            kind,
            message,
        }
    }
}

impl fmt::Display for RuntimeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for RuntimeError {}
