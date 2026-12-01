use super::expr::{Condition, Value};
use super::param::Param;
use super::types::{Reference, Type};

pub type Block = Vec<Stmt>;

#[derive(Debug, Clone)]
pub enum Stmt {
    Declaration {
        name: String,
        ty: Type,
        line: usize,
    },
    Assignment {
        name: String,
        ty: Option<Type>,
        value: Value,
        line: usize,
    },
    If {
        branches: Vec<IfBranch>,
        else_body: Option<Block>,
        line: usize,
    },
    For {
        var: String,
        items: Vec<String>,
        body: Block,
        line: usize,
    },
    While {
        condition: Condition,
        body: Block,
        line: usize,
    },
    Case {
        subject: String,
        arms: Vec<CaseArm>,
        line: usize,
    },
    Echo {
        value: Value,
        line: usize,
    },
    Function {
        name: String,
        is_command: bool,
        docs: Vec<(String, String)>,
        params: Vec<Param>,
        body: Block,
        line: usize,
        /// The interface named by an `@inherit` line above the definition.
        implements: Option<Reference>,
    },
    /// `@define`: a compile-time name, removed during expansion.
    Define {
        definition: Definition,
        line: usize,
    },
    MacroCall {
        name: String,
        args: Vec<String>,
        line: usize,
    },
    /// `@hook exec` and `@hook exit`: user logic run before and after command execution.
    Hook {
        name: String,
        /// `(hook variable, name used in the body)`
        args: Vec<(String, String)>,
        body: Block,
        line: usize,
    },
    Bash {
        raw: String,
        line: usize,
    },
}

#[derive(Debug, Clone)]
pub enum Definition {
    Type {
        name: String,
        ty: Type,
        /// As written, so quotes survive for variable assignments.
        default: Option<String>,
    },
    Interface {
        name: String,
        /// Always a `Stmt::Function`.
        function: Box<Stmt>,
    },
}

#[derive(Debug, Clone)]
pub struct IfBranch {
    pub condition: Condition,
    pub body: Block,
}

#[derive(Debug, Clone)]
pub struct CaseArm {
    pub pattern: String,
    pub body: Block,
    pub terminator: CaseTerminator,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CaseTerminator {
    Break,
    Continue,
    Fallthrough,
}

impl CaseTerminator {
    pub fn as_bash(&self) -> &'static str {
        match self {
            CaseTerminator::Break => ";;",
            CaseTerminator::Continue => ";&",
            CaseTerminator::Fallthrough => ";;&",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            ";;" => Some(CaseTerminator::Break),
            ";&" => Some(CaseTerminator::Continue),
            ";;&" => Some(CaseTerminator::Fallthrough),
            _ => None,
        }
    }
}
