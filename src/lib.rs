pub mod ast;
pub mod check;
pub mod config;
pub mod emit;
pub mod error;
pub mod macros;
pub mod parse;
pub mod paths;
pub mod shell;

use crate::error::Result;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

pub fn compile_file(path: &Path) -> Result<String> {
    let canonical = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
    let path = canonical.as_path();
    let program = parse::parse_file(path)?;
    compile_program(path, program)
}

pub fn compile_source(path: &Path, source: &str) -> Result<String> {
    let canonical = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
    let path = canonical.as_path();
    let program = parse::parse_source(path, source)?;
    compile_program(path, program)
}

pub fn compile_program(path: &Path, program: ast::Program) -> Result<String> {
    let expanded = macros::expand_program(path, program)?;
    compile_expanded(path, &expanded)
}

pub struct BundledProgram {
    pub bash: String,
    /// Paths of imported files relative to the staged source root.
    pub imports: BTreeSet<PathBuf>,
}

/// Compile a staged program with the same name lookup it will have after installation.
/// `source_root` is canonical and `install_root` is the directory holding the store and lib.
pub fn compile_for_install(
    path: &Path,
    program: ast::Program,
    source_root: &Path,
    install_root: &Path,
) -> Result<BundledProgram> {
    let mut ctx = macros::ImportContext::new(path);
    ctx.bundle = Some(macros::BundleImports {
        root: source_root.to_path_buf(),
        install_root: install_root.to_path_buf(),
        files: BTreeSet::new(),
    });
    let expanded = macros::expand_with_context(path, program, ctx)?;
    let bash = compile_expanded(path, &expanded)?;
    Ok(BundledProgram {
        bash,
        imports: expanded.bundled_imports,
    })
}

fn compile_expanded(path: &Path, expanded: &macros::ExpandResult) -> Result<String> {
    check::check_program(path, &expanded.program)?;
    let name = path
        .file_stem()
        .and_then(|s| s.to_str())
        .filter(|s| {
            !s.is_empty()
                && s.chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.'))
        })
        .unwrap_or("script");
    let mut bash = emit::emit_program_named(&expanded.program, name)?;

    let needs_helpers = program_needs_helpers(&expanded.program);
    if needs_helpers || !expanded.prelude_bash.is_empty() {
        let helpers = include_str!("../stdlib/helpers.bash");
        let mut parts = Vec::new();
        parts.push("#!/usr/bin/env bash".to_string());
        if needs_helpers {
            parts.push(helpers.trim_end().to_string());
            parts.push(String::new());
        }
        for prelude in &expanded.prelude_bash {
            parts.push(prelude.trim_end().to_string());
            parts.push(String::new());
        }
        // Strip existing shebang from emitted bash
        let body = bash.strip_prefix("#!/usr/bin/env bash\n").unwrap_or(&bash);
        parts.push(body.trim_end().to_string());
        bash = parts.join("\n") + "\n";
    }

    Ok(bash)
}

fn program_needs_helpers(program: &ast::Program) -> bool {
    fn walk(stmts: &[ast::Stmt]) -> bool {
        for stmt in stmts {
            match stmt {
                ast::Stmt::Function { name, body, .. } => {
                    if matches!(name.as_str(), "prt" | "input" | "throw" | "config") {
                        return true;
                    }
                    if walk(body) {
                        return true;
                    }
                }
                ast::Stmt::If {
                    branches,
                    else_body,
                    ..
                } => {
                    for b in branches {
                        if walk(&b.body) {
                            return true;
                        }
                    }
                    if let Some(body) = else_body {
                        if walk(body) {
                            return true;
                        }
                    }
                }
                ast::Stmt::For { body, .. } | ast::Stmt::While { body, .. } => {
                    if walk(body) {
                        return true;
                    }
                }
                ast::Stmt::Case { arms, .. } => {
                    for arm in arms {
                        if walk(&arm.body) {
                            return true;
                        }
                    }
                }
                ast::Stmt::Bash { raw, .. } => {
                    if raw.contains("_scrippo_") {
                        return true;
                    }
                }
                _ => {}
            }
        }
        false
    }
    walk(&program.body)
}
