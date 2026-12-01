//! `@define`: custom types, and interfaces for functions and commands.

use crate::ast::*;
use crate::error::{CompileError, Result};
use crate::parse::{check_literal_default, parse_value, unquote};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

struct Defined<T> {
    value: T,
    path: PathBuf,
    line: usize,
}

/// Every definition in a program and its imports. Names are visible everywhere,
/// whatever the order or import scope.
#[derive(Default)]
pub struct Definitions {
    types: BTreeMap<String, Defined<(Type, Option<String>)>>,
    interfaces: BTreeMap<String, Defined<Stmt>>,
}

impl Definitions {
    pub fn add(&mut self, path: &Path, line: usize, definition: Definition) -> Result<()> {
        // A file reached by two routes must not count as two definitions.
        let path = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
        match definition {
            Definition::Type { name, ty, default } => {
                insert(&mut self.types, "type", name, (ty, default), path, line)
            }
            Definition::Interface { name, function } => insert(
                &mut self.interfaces,
                "interface",
                name,
                *function,
                path,
                line,
            ),
        }
    }

    /// Reject a broken type definition even if nothing uses it.
    pub fn check_types(&self) -> Result<()> {
        for (name, defined) in &self.types {
            let mut ty = Type::plain(TypeKind::Any);
            ty.custom = Some(Reference {
                name: name.clone(),
                path: defined.path.clone(),
                line: defined.line,
            });
            let (ty, default) = self.resolve(&ty, &mut Vec::new())?;
            let default = default.map(|d| unquote(&d));
            check_literal_default(&defined.path, defined.line, name, &ty, default.as_deref())?;
        }
        Ok(())
    }

    /// The built-in type behind `ty`, and the default its definition brings.
    fn resolve(&self, ty: &Type, seen: &mut Vec<String>) -> Result<(Type, Option<String>)> {
        let Some(reference) = &ty.custom else {
            return Ok((ty.clone(), None));
        };
        let name = &reference.name;
        let fail = |message| CompileError::at(&reference.path, reference.line, message);
        let defined = self
            .types
            .get(name)
            .ok_or_else(|| fail(format!("unknown type '{name}'")))?;
        if seen.contains(name) {
            return Err(fail(format!("type '{name}' is defined in terms of itself")));
        }
        seen.push(name.clone());
        let (base, default) = &defined.value;
        let (mut resolved, inherited) = self.resolve(base, seen)?;
        seen.pop();
        if ty.literals.is_some() {
            if resolved.literals.is_some() {
                return Err(fail(format!("type '{name}' already has a literal set")));
            }
            resolved.literals = ty.literals.clone();
        }
        resolved.is_const |= ty.is_const;
        resolved.is_ref |= ty.is_ref;
        Ok((resolved, default.clone().or(inherited)))
    }

    /// Replace every `@inherit name` line with the members of that interface.
    pub fn apply_interfaces(&self, body: &mut [Stmt]) -> Result<()> {
        for stmt in body {
            self.apply(stmt, &mut Vec::new())?;
        }
        Ok(())
    }

    fn apply(&self, stmt: &mut Stmt, stack: &mut Vec<String>) -> Result<()> {
        if let Stmt::Function { implements, .. } = stmt
            && let Some(reference) = implements.take()
        {
            let interface = self.interface(&reference, stack)?;
            implement(interface, stmt, &reference)?;
        }
        for block in blocks_mut(stmt) {
            for stmt in block {
                self.apply(stmt, stack)?;
            }
        }
        Ok(())
    }

    /// An interface with the `@inherit` lines in its own body already applied.
    fn interface(&self, reference: &Reference, stack: &mut Vec<String>) -> Result<Stmt> {
        let name = &reference.name;
        let fail = |message| CompileError::at(&reference.path, reference.line, message);
        let defined = self
            .interfaces
            .get(name)
            .ok_or_else(|| fail(format!("@inherit: unknown interface '{name}'")))?;
        if stack.contains(name) {
            return Err(fail(format!(
                "@inherit: interface '{name}' includes itself"
            )));
        }
        let mut function = defined.value.clone();
        stack.push(name.clone());
        self.apply(&mut function, stack)?;
        stack.pop();
        Ok(function)
    }

    /// Turn every custom type into a built-in one and apply its default.
    pub fn resolve_types(&self, body: &mut [Stmt]) -> Result<()> {
        for stmt in body {
            match stmt {
                Stmt::Declaration { name, ty, line } if ty.custom.is_some() => {
                    let (resolved, default) = self.resolve(ty, &mut Vec::new())?;
                    // A `ref` holds a variable name, so a value default cannot apply.
                    match default.filter(|_| !resolved.is_ref) {
                        Some(default) => {
                            *stmt = Stmt::Assignment {
                                name: std::mem::take(name),
                                ty: Some(resolved),
                                value: parse_value(&default),
                                line: *line,
                            }
                        }
                        None => *ty = resolved,
                    }
                }
                Stmt::Assignment { ty: Some(ty), .. } => {
                    *ty = self.resolve(ty, &mut Vec::new())?.0;
                }
                Stmt::Function { params, .. } => self.resolve_params(params)?,
                _ => {}
            }
            for block in blocks_mut(stmt) {
                self.resolve_types(block)?;
            }
        }
        Ok(())
    }

    fn resolve_params(&self, params: &mut [Param]) -> Result<()> {
        for param in params {
            match param {
                Param::Arg {
                    name,
                    ty,
                    default,
                    repeat,
                    ..
                } => self.resolve_param(name, ty, default, *repeat, false)?,
                Param::Opt {
                    flags,
                    ty,
                    default,
                    repeat,
                    ..
                } => self.resolve_param(&flags[0], ty, default, *repeat, true)?,
                Param::Rest { ty, .. } => *ty = self.resolve(ty, &mut Vec::new())?.0,
                Param::Group { params, .. } => self.resolve_params(params)?,
                Param::Exclusive { options } => self.resolve_params(options)?,
            }
        }
        Ok(())
    }

    fn resolve_param(
        &self,
        label: &str,
        ty: &mut Type,
        default: &mut Option<String>,
        repeat: bool,
        is_option: bool,
    ) -> Result<()> {
        let Some(reference) = ty.custom.clone() else {
            return Ok(());
        };
        let (resolved, inherited) = self.resolve(ty, &mut Vec::new())?;
        // Repeatable parameters have no defaults.
        if !repeat {
            if default.is_none() && !resolved.is_ref {
                *default = inherited.map(|d| unquote(&d));
            }
            // The parser could not check this without knowing the type.
            if !(is_option && resolved.kind == TypeKind::Bool) {
                check_literal_default(
                    &reference.path,
                    reference.line,
                    label,
                    &resolved,
                    default.as_deref(),
                )?;
            }
        }
        *ty = resolved;
        Ok(())
    }
}

fn insert<T>(
    map: &mut BTreeMap<String, Defined<T>>,
    what: &str,
    name: String,
    value: T,
    path: PathBuf,
    line: usize,
) -> Result<()> {
    if let Some(first) = map.get(&name) {
        if first.path == path && first.line == line {
            return Ok(());
        }
        return Err(CompileError::at(
            &path,
            line,
            format!(
                "@define: {what} '{name}' is already defined at {}:{}",
                first.path.display(),
                first.line
            ),
        ));
    }
    map.insert(name, Defined { value, path, line });
    Ok(())
}

/// Give `target` everything in `interface`. Parameters add up, interface first.
/// Bodies merge as described on `merge_bodies`.
fn implement(interface: Stmt, target: &mut Stmt, at: &Reference) -> Result<()> {
    let Stmt::Function {
        params: mut merged_params,
        docs: mut merged_docs,
        body: base,
        ..
    } = interface
    else {
        unreachable!("an interface is parsed as a function");
    };
    let Stmt::Function {
        params, docs, body, ..
    } = target
    else {
        unreachable!("only functions implement interfaces");
    };

    let declared = variable_names(&merged_params);
    if let Some(name) = variable_names(params)
        .into_iter()
        .find(|name| declared.contains(name))
    {
        return Err(CompileError::at(
            &at.path,
            at.line,
            format!(
                "@inherit {}: parameter '{name}' is already declared by the interface",
                at.name
            ),
        ));
    }
    merged_params.append(params);
    *params = merged_params;

    // The implementation's own description replaces the interface's.
    if docs.iter().any(|(key, _)| key.is_empty()) {
        merged_docs.retain(|(key, _)| !key.is_empty());
    }
    merged_docs.append(docs);
    *docs = merged_docs;

    *body = merge_bodies(base, std::mem::take(body), at)?;
    Ok(())
}

/// A nested function or command with the same name implements the interface's one.
/// Any other statement in `own` replaces all of the interface's statements.
/// Hooks from both run, the interface's first.
fn merge_bodies(base: Block, own: Block, at: &Reference) -> Result<Block> {
    let replaces_statements = own.iter().any(is_statement);
    let mut own: Vec<Option<Stmt>> = own.into_iter().map(Some).collect();
    let mut merged = Vec::new();
    for stmt in base {
        if let Some(key) = member_key(&stmt) {
            let found = own
                .iter_mut()
                .find(|other| other.as_ref().and_then(member_key).as_ref() == Some(&key));
            match found.and_then(Option::take) {
                Some(mut target) => {
                    implement(stmt, &mut target, at)?;
                    merged.push(target);
                }
                None => merged.push(stmt),
            }
        } else if !(replaces_statements && is_statement(&stmt)) {
            merged.push(stmt);
        }
    }
    merged.extend(own.into_iter().flatten());
    Ok(merged)
}

fn member_key(stmt: &Stmt) -> Option<(String, bool)> {
    match stmt {
        Stmt::Function {
            name, is_command, ..
        } => Some((name.clone(), *is_command)),
        _ => None,
    }
}

fn is_statement(stmt: &Stmt) -> bool {
    !matches!(stmt, Stmt::Function { .. } | Stmt::Hook { .. })
}

/// The variables a parameter list binds, flag aliases included.
fn variable_names(params: &[Param]) -> Vec<String> {
    let mut names = Vec::new();
    for param in params {
        match param {
            // `@inherit` among the parameters is a marker, not a variable.
            Param::Arg { name, .. } if name == "@inherit" => {}
            Param::Arg { name, .. } | Param::Rest { name, .. } => names.push(name.clone()),
            Param::Opt { name, flags, .. } => {
                names.push(name.clone());
                names.extend(
                    flags
                        .iter()
                        .skip(1)
                        .map(|flag| flag.trim_start_matches('-').replace('-', "_")),
                );
            }
            Param::Group { params, .. } => names.extend(variable_names(params)),
            Param::Exclusive { options } => names.extend(variable_names(options)),
        }
    }
    names
}

fn blocks_mut(stmt: &mut Stmt) -> Vec<&mut Block> {
    match stmt {
        Stmt::Function { body, .. }
        | Stmt::Hook { body, .. }
        | Stmt::For { body, .. }
        | Stmt::While { body, .. } => vec![body],
        Stmt::If {
            branches,
            else_body,
            ..
        } => branches
            .iter_mut()
            .map(|branch| &mut branch.body)
            .chain(else_body.as_mut())
            .collect(),
        Stmt::Case { arms, .. } => arms.iter_mut().map(|arm| &mut arm.body).collect(),
        _ => Vec::new(),
    }
}
