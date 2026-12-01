use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TypeKind {
    Str,
    Int,
    Float,
    Bool,
    List,
    Dict,
    Any,
}

/// A use of a name introduced by `@define`, kept with its location for errors.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reference {
    pub name: String,
    pub path: PathBuf,
    pub line: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Type {
    pub kind: TypeKind,
    pub is_const: bool,
    pub is_ref: bool,
    pub literals: Option<Vec<String>>,
    /// A `@define type` name that is not resolved yet. Until then `kind` is `Any`.
    pub custom: Option<Reference>,
}

impl Type {
    pub fn plain(kind: TypeKind) -> Self {
        Self {
            kind,
            is_const: false,
            is_ref: false,
            literals: None,
            custom: None,
        }
    }

    pub fn description(&self) -> String {
        let base = match self.kind {
            TypeKind::Str => "str",
            TypeKind::Int => "int",
            TypeKind::Float => "float",
            TypeKind::Bool => "bool",
            TypeKind::List => "list",
            TypeKind::Dict => "dict",
            TypeKind::Any => "any",
        };
        let mut parts = Vec::new();
        if self.is_const {
            parts.push("const".to_string());
        }
        if self.is_ref {
            parts.push("ref".to_string());
        }
        parts.push(base.to_string());
        if let Some(lits) = &self.literals {
            parts.push(format!("{{{}}}", lits.join(" ")));
        }
        parts.join(" ")
    }
}
