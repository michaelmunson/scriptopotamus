use super::define::Definitions;
use crate::ast::*;
use crate::error::{CompileError, Result};
use crate::parse;
use crate::paths;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

const STD_IO: &str = include_str!("../../stdlib/io.scrippo");
const STD_TYPES: &str = include_str!("../../stdlib/types.scrippo");
const STD_PATH: &str = include_str!("../../stdlib/path.scrippo");
const STD_CONFIG: &str = include_str!("../../stdlib/config.scrippo");

pub struct ImportContext {
    pub imported: BTreeSet<PathBuf>,
    active: BTreeSet<PathBuf>,
    pub prelude_bash: Vec<String>,
    pub(crate) definitions: Definitions,
    pub import_dir: PathBuf,
    pub source_path: PathBuf,
    pub(crate) sandbox_root: Option<PathBuf>,
}

impl ImportContext {
    pub fn new(source: &Path) -> Self {
        let import_dir = source
            .parent()
            .unwrap_or_else(|| Path::new("."))
            .to_path_buf();
        let mut imported = BTreeSet::new();
        if let Ok(canon) = source.canonicalize() {
            imported.insert(canon);
        } else {
            imported.insert(source.to_path_buf());
        }
        Self {
            active: imported.clone(),
            imported,
            prelude_bash: Vec::new(),
            definitions: Definitions::default(),
            import_dir,
            source_path: source.to_path_buf(),
            sandbox_root: None,
        }
    }

    pub(crate) fn check_path(&self, path: &Path, line: usize) -> Result<()> {
        if let Some(root) = &self.sandbox_root {
            let canonical = path.canonicalize().map_err(|e| {
                CompileError::at(
                    &self.source_path,
                    line,
                    format!("@import: {}: {e}", path.display()),
                )
            })?;
            if !canonical.starts_with(root) {
                return Err(CompileError::at(
                    &self.source_path,
                    line,
                    "@import: path is outside the package sandbox",
                ));
            }
        }
        Ok(())
    }
}

pub fn process_imports(program: &mut Program, ctx: &mut ImportContext) -> Result<()> {
    super::info::FileInfo::from_program(&ctx.source_path, program)?;
    let mut new_body = Vec::new();
    for stmt in std::mem::take(&mut program.body) {
        match stmt {
            Stmt::MacroCall { name, .. } if name == "info" => {}
            Stmt::MacroCall { name, args, line } if name == "import" => {
                if args.len() != 1 && !(args.len() == 3 && args[1] == "--as") {
                    return Err(CompileError::at(
                        &ctx.source_path,
                        line,
                        "@import: expected <path> [--as .command|function]",
                    ));
                }
                let pattern = &args[0];
                if !is_literal_path(pattern) {
                    return Err(CompileError::at(
                        &ctx.source_path,
                        line,
                        format!("@import: <path> must be a literal, received {pattern}"),
                    ));
                }
                if args.len() == 3 {
                    let alias = &args[2];
                    let name = alias.strip_prefix('.').unwrap_or(alias);
                    if !regex::Regex::new(r"^[A-Za-z_][A-Za-z0-9_-]*$")
                        .unwrap()
                        .is_match(name)
                    {
                        return Err(CompileError::at(
                            &ctx.source_path,
                            line,
                            "@import: invalid scope name",
                        ));
                    }
                    let mut scoped = Vec::new();
                    // Each scope has its own import-once set; retain ancestors for cycle prevention.
                    let saved = ctx.imported.clone();
                    ctx.imported = ctx.active.clone();
                    let prelude_start = ctx.prelude_bash.len();
                    let result = import_pattern(ctx, &mut scoped, pattern, line);
                    ctx.imported = saved;
                    result?;
                    let mut prelude: Vec<_> = ctx
                        .prelude_bash
                        .drain(prelude_start..)
                        .map(|raw| Stmt::Bash { raw, line })
                        .collect();
                    prelude.append(&mut scoped);
                    scoped = prelude;
                    let mut params = Vec::new();
                    let mut docs = Vec::new();
                    let mut body = Vec::new();
                    let mut has_root = false;
                    for stmt in scoped {
                        if let Stmt::Function {
                            name,
                            is_command: true,
                            params: root_params,
                            docs: root_docs,
                            body: root_body,
                            ..
                        } = &stmt
                        {
                            if name.is_empty() {
                                if has_root {
                                    return Err(CompileError::at(
                                        &ctx.source_path,
                                        line,
                                        "root command '.()' already defined in imported scope",
                                    ));
                                }
                                has_root = true;
                                params = root_params.clone();
                                docs = root_docs.clone();
                                body.extend(root_body.clone());
                                continue;
                            }
                        }
                        body.push(stmt);
                    }
                    merge_stmt(
                        ctx,
                        &mut new_body,
                        Stmt::Function {
                            name: name.to_string(),
                            is_command: alias.starts_with('.'),
                            docs,
                            params,
                            body,
                            line,
                            implements: None,
                        },
                        line,
                    )?;
                } else {
                    import_pattern(ctx, &mut new_body, pattern, line)?;
                }
            }
            Stmt::Function {
                name,
                is_command,
                docs,
                params,
                body,
                line,
                implements,
            } => {
                let mut nested = Program { body };
                process_imports(&mut nested, ctx)?;
                new_body.push(Stmt::Function {
                    name,
                    is_command,
                    docs,
                    params,
                    body: nested.body,
                    line,
                    implements,
                });
            }
            Stmt::Define {
                mut definition,
                line,
            } => {
                if let Definition::Interface { function, .. } = &mut definition {
                    // An interface is a template: imports in its body resolve from this
                    // file, and do not count as imported elsewhere.
                    let mut template = Program {
                        body: vec![(**function).clone()],
                    };
                    let saved = ctx.imported.clone();
                    ctx.imported = ctx.active.clone();
                    let result = process_imports(&mut template, ctx);
                    ctx.imported = saved;
                    result?;
                    if let Some(processed) = template.body.pop() {
                        **function = processed;
                    }
                }
                ctx.definitions.add(&ctx.source_path, line, definition)?;
            }
            other => new_body.push(other),
        }
    }
    program.body = new_body;
    Ok(())
}

fn is_literal_path(s: &str) -> bool {
    let re = regex::Regex::new(r"^[A-Za-z0-9_./+*?\[\]~-]+$").unwrap();
    re.is_match(s)
        || ((s.starts_with('"') && s.ends_with('"')) || (s.starts_with('\'') && s.ends_with('\'')))
}

fn unquote(s: &str) -> String {
    let s = s.trim();
    if (s.starts_with('"') && s.ends_with('"')) || (s.starts_with('\'') && s.ends_with('\'')) {
        s[1..s.len() - 1].to_string()
    } else {
        s.to_string()
    }
}

fn import_pattern(
    ctx: &mut ImportContext,
    body: &mut Vec<Stmt>,
    pattern: &str,
    line: usize,
) -> Result<()> {
    let pattern = unquote(pattern);

    if is_removed_std_path(&pattern) {
        return Err(CompileError::at(
            &ctx.source_path,
            line,
            format!(
                "@import: {pattern} was removed; import scrippo/io, scrippo/types, scrippo/path, \
                 or scrippo/config, or use scrippo/* for io, types, and path"
            ),
        ));
    }

    if let Some(stmts) = resolve_stdlib(&pattern)? {
        for stmt in stmts {
            merge_stmt(ctx, body, stmt, line)?;
        }
        return Ok(());
    }

    if paths::is_package_name(&pattern) {
        let package = match &ctx.sandbox_root {
            // Package builds must not depend on the installer's project or home.
            Some(root) => [
                ctx.import_dir.clone(),
                root.clone(),
                root.join("packages"),
                root.join(".scrippo/lib"),
            ]
            .into_iter()
            .flat_map(|dir| {
                [
                    dir.join(format!("{pattern}.scrippo")),
                    dir.join(format!("{pattern}.bash")),
                ]
            })
            .find(|path| path.is_file()),
            None => paths::resolve_package(&pattern, &ctx.source_path),
        };
        if let Some(pkg) = package {
            import_file(ctx, body, &pkg, line)?;
            return Ok(());
        }
        return Err(CompileError::at(
            &ctx.source_path,
            line,
            format!(
                "@import: package not found: {pattern} (looked in .scrippo/lib and ~/.scrippo/lib)"
            ),
        ));
    }

    let path = if pattern == "~" || pattern.starts_with("~/") {
        let home = std::env::var_os("HOME")
            .filter(|home| !home.is_empty())
            .ok_or_else(|| {
                CompileError::at(
                    &ctx.source_path,
                    line,
                    "@import: cannot expand '~': HOME is not set or is empty",
                )
            })?;
        let home = PathBuf::from(home);
        match pattern.strip_prefix("~/") {
            Some(relative) => home.join(relative.trim_start_matches('/')),
            None => home,
        }
    } else if Path::new(&pattern).is_absolute() {
        PathBuf::from(&pattern)
    } else {
        ctx.import_dir.join(&pattern)
    };

    if pattern.contains('*') || pattern.contains('?') || pattern.contains('[') {
        import_glob(ctx, body, &path, line)?;
    } else {
        import_file(ctx, body, &path, line)?;
    }
    Ok(())
}

fn is_removed_std_path(pattern: &str) -> bool {
    matches!(pattern, "scrippo/std" | "scrippo/std.scrippo") || pattern.starts_with("scrippo/std/")
}

fn resolve_stdlib(pattern: &str) -> Result<Option<Vec<Stmt>>> {
    let virtual_path = Path::new("<stdlib>");
    match pattern {
        "scrippo/*" => {
            let mut all = Vec::new();
            let io = parse::parse_source(virtual_path, STD_IO)?;
            let types = parse::parse_source(virtual_path, STD_TYPES)?;
            let path = parse::parse_source(virtual_path, STD_PATH)?;
            all.extend(io.body);
            all.extend(types.body);
            all.extend(path.body);
            Ok(Some(all))
        }
        "scrippo/io" => {
            Ok(Some(parse::parse_source(virtual_path, STD_IO)?.body))
        }
        "scrippo/types" => {
            Ok(Some(parse::parse_source(virtual_path, STD_TYPES)?.body))
        }
        "scrippo/path" => {
            Ok(Some(parse::parse_source(virtual_path, STD_PATH)?.body))
        }
        "config" | "scrippo/config" => {
            Ok(Some(parse::parse_source(virtual_path, STD_CONFIG)?.body))
        }
        _ => Ok(None),
    }
}

fn import_glob(
    ctx: &mut ImportContext,
    body: &mut Vec<Stmt>,
    pattern: &Path,
    line: usize,
) -> Result<()> {
    let pattern_str = pattern.to_string_lossy().to_string();
    let mut matches: Vec<PathBuf> = Vec::new();
    // Simple glob: use walk of parent + filter
    let parent = pattern.parent().unwrap_or(Path::new("."));
    ctx.check_path(parent, line)?;
    let file_pat = pattern
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default();
    if let Ok(entries) = std::fs::read_dir(parent) {
        let mut files: Vec<PathBuf> = entries
            .filter_map(|e| e.ok())
            .map(|e| e.path())
            .filter(|p| p.is_file())
            .filter(|p| glob_match(&file_pat, &p.file_name().unwrap().to_string_lossy()))
            .collect();
        files.sort();
        matches = files;
    }
    if matches.is_empty() {
        return Err(CompileError::at(
            &ctx.source_path,
            line,
            format!("@import: no matches: {pattern_str}"),
        ));
    }
    for file in matches {
        import_file(ctx, body, &file, line)?;
    }
    Ok(())
}

fn glob_match(pat: &str, name: &str) -> bool {
    let re = glob_to_regex(pat);
    regex::Regex::new(&re)
        .map(|r| r.is_match(name))
        .unwrap_or(false)
}

fn glob_to_regex(pat: &str) -> String {
    let mut out = String::from("^");
    for c in pat.chars() {
        match c {
            '*' => out.push_str(".*"),
            '?' => out.push('.'),
            '.' | '+' | '(' | ')' | '|' | '^' | '$' | '{' | '}' => {
                out.push('\\');
                out.push(c);
            }
            _ => out.push(c),
        }
    }
    out.push('$');
    out
}

fn import_file(
    ctx: &mut ImportContext,
    body: &mut Vec<Stmt>,
    path: &Path,
    line: usize,
) -> Result<()> {
    ctx.check_path(path, line)?;
    let canon = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
    if !ctx.imported.insert(canon.clone()) {
        return Ok(());
    }
    if !path.is_file() {
        return Err(CompileError::at(
            &ctx.source_path,
            line,
            format!("@import: file not found: {}", path.display()),
        ));
    }

    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
    if ext == "bash" || ext == "sh" {
        let text = std::fs::read_to_string(path)
            .map_err(|e| CompileError::at(&ctx.source_path, line, format!("@import: {}", e)))?;
        ctx.prelude_bash.push(text);
        return Ok(());
    }

    let saved_dir = ctx.import_dir.clone();
    let saved_source = ctx.source_path.clone();
    ctx.import_dir = path.parent().unwrap_or(Path::new(".")).to_path_buf();
    ctx.source_path = path.to_path_buf();

    ctx.active.insert(canon.clone());
    let mut prog = parse::parse_file(path)?;
    process_imports(&mut prog, ctx)?;

    ctx.active.remove(&canon);
    ctx.import_dir = saved_dir;
    ctx.source_path = saved_source;

    for stmt in prog.body {
        merge_stmt(ctx, body, stmt, line)?;
    }
    Ok(())
}

fn merge_stmt(
    ctx: &mut ImportContext,
    body: &mut Vec<Stmt>,
    stmt: Stmt,
    line: usize,
) -> Result<()> {
    if let Stmt::Function {
        name,
        is_command: true,
        ..
    } = &stmt
    {
        if !name.is_empty()
            && body.iter().any(|s| {
                matches!(
                    s,
                    Stmt::Function {
                        name: n,
                        is_command: true,
                        ..
                    } if n == name
                )
            })
        {
            return Err(CompileError::at(
                &ctx.source_path,
                line,
                format!("command '{name}' already defined"),
            ));
        }
    }
    body.push(stmt);
    Ok(())
}

#[allow(dead_code)]
pub fn collect_commands(body: &[Stmt]) -> BTreeMap<String, usize> {
    let mut map = BTreeMap::new();
    for stmt in body {
        if let Stmt::Function {
            name,
            is_command: true,
            line,
            ..
        } = stmt
        {
            if !name.is_empty() {
                map.insert(name.clone(), *line);
            }
        }
    }
    map
}
