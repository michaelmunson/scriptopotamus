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
    pub(crate) bundle: Option<BundleImports>,
    no_exec: bool,
}

pub(crate) struct BundleImports {
    pub root: PathBuf,
    pub install_root: PathBuf,
    pub files: BTreeSet<PathBuf>,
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
            bundle: None,
            no_exec: false,
        }
    }
}

struct ImportSpec<'a> {
    pattern: &'a str,
    alias: Option<&'a str>,
    no_exec: bool,
}

fn parse_import_args<'a>(
    source_path: &Path,
    line: usize,
    args: &'a [String],
) -> Result<ImportSpec<'a>> {
    const USAGE: &str = "@import: expected <path> [--as .command|function] [--no-exec]";
    let Some(pattern) = args.first() else {
        return Err(CompileError::at(source_path, line, USAGE));
    };
    if !is_literal_path(pattern) {
        return Err(CompileError::at(
            source_path,
            line,
            format!("@import: <path> must be a literal, received {pattern}"),
        ));
    }
    let mut alias = None;
    let mut no_exec = false;
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--as" => {
                if alias.is_some() {
                    return Err(CompileError::at(
                        source_path,
                        line,
                        "@import: duplicate option --as",
                    ));
                }
                let Some(raw) = args.get(i + 1) else {
                    return Err(CompileError::at(source_path, line, USAGE));
                };
                let name = raw.strip_prefix('.').unwrap_or(raw);
                if !is_valid_scope_name(name) {
                    return Err(CompileError::at(
                        source_path,
                        line,
                        "@import: invalid scope name",
                    ));
                }
                alias = Some(raw.as_str());
                i += 2;
            }
            "--no-exec" => {
                if no_exec {
                    return Err(CompileError::at(
                        source_path,
                        line,
                        "@import: duplicate option --no-exec",
                    ));
                }
                no_exec = true;
                i += 1;
            }
            _ => return Err(CompileError::at(source_path, line, USAGE)),
        }
    }
    Ok(ImportSpec {
        pattern: pattern.as_str(),
        alias,
        no_exec,
    })
}

fn is_valid_scope_name(name: &str) -> bool {
    let mut chars = name.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    (first.is_ascii_alphabetic() || first == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

fn is_kept_by_no_exec(stmt: &Stmt) -> bool {
    matches!(
        stmt,
        Stmt::Function { .. }
            | Stmt::Declaration { .. }
            | Stmt::Assignment { .. }
            | Stmt::Define { .. }
    )
}

pub fn process_imports(program: &mut Program, ctx: &mut ImportContext) -> Result<()> {
    process_imports_with_info(program, ctx)?;
    Ok(())
}

fn process_imports_with_info(
    program: &mut Program,
    ctx: &mut ImportContext,
) -> Result<Option<super::info::FileInfo>> {
    let file_info = super::info::FileInfo::from_program(&ctx.source_path, program)?;
    let mut new_body = Vec::new();
    for stmt in std::mem::take(&mut program.body) {
        match stmt {
            Stmt::MacroCall { name, .. } if name == "info" => {}
            Stmt::Hook { name, .. } if parse::is_install_hook(&name) => {}
            Stmt::MacroCall { name, args, line } if name == "import" => {
                let spec = parse_import_args(&ctx.source_path, line, &args)?;
                let prev_no_exec = ctx.no_exec;
                ctx.no_exec = prev_no_exec || spec.no_exec;
                let import_result = if let Some(alias) = spec.alias {
                    let name = alias.strip_prefix('.').unwrap_or(alias);
                    let mut scoped = Vec::new();
                    // Each scope has its own import-once set; retain ancestors for cycle prevention.
                    let saved = ctx.imported.clone();
                    ctx.imported = ctx.active.clone();
                    let prelude_start = ctx.prelude_bash.len();
                    let result = import_pattern(ctx, &mut scoped, spec.pattern, line, false);
                    ctx.imported = saved;
                    result.and_then(|()| {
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
                        )
                    })
                } else {
                    import_pattern(ctx, &mut new_body, spec.pattern, line, true)
                };
                ctx.no_exec = prev_no_exec;
                import_result?;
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
    Ok(file_info)
}

/// Whether `stmt` declares the root command, `.()`.
fn is_root(stmt: &Stmt) -> bool {
    matches!(stmt, Stmt::Function { name, is_command: true, .. } if name.is_empty())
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
    bind_root: bool,
) -> Result<()> {
    let pattern = unquote(pattern);

    if is_removed_std_path(&pattern) {
        return Err(CompileError::at(
            &ctx.source_path,
            line,
            format!(
                "@import: {pattern} was removed; import scrippo/io, scrippo/types, scrippo/path, \
                 or scrippo/config, or use scrippo/* for all of them"
            ),
        ));
    }

    if let Some(modules) = resolve_stdlib_modules(&pattern) {
        let virtual_path = Path::new("<stdlib>");
        for (module_name, source) in modules {
            if !ctx
                .imported
                .insert(PathBuf::from(format!("<stdlib>/{module_name}")))
            {
                continue;
            }
            for stmt in parse::parse_source(virtual_path, source)?.body {
                if !ctx.no_exec || is_kept_by_no_exec(&stmt) {
                    merge_stmt(ctx, body, stmt, line)?;
                }
            }
        }
        return Ok(());
    }

    if paths::is_bare_name(&pattern) {
        let staged = ctx
            .bundle
            .as_ref()
            .map(|bundle| (bundle.root.as_path(), bundle.install_root.as_path()));
        if let Some(found) = paths::resolve_import_with_source(&pattern, &ctx.source_path, staged) {
            import_file(ctx, body, &found, line, bind_root)?;
            return Ok(());
        }
        return Err(CompileError::at(
            &ctx.source_path,
            line,
            format!(
                "@import: not found: {pattern} (looked for {pattern}.scrippo in .scrippo/lib, ~/.scrippo/lib and ~/.scrippo/scripts)"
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
        import_glob(ctx, body, &path, line, bind_root)?;
    } else {
        import_file(ctx, body, &path, line, bind_root)?;
    }
    Ok(())
}

fn is_removed_std_path(pattern: &str) -> bool {
    matches!(pattern, "scrippo/std" | "scrippo/std.scrippo") || pattern.starts_with("scrippo/std/")
}

fn resolve_stdlib_modules(pattern: &str) -> Option<Vec<(&'static str, &'static str)>> {
    match pattern {
        "scrippo/*" => Some(vec![
            ("io", STD_IO),
            ("types", STD_TYPES),
            ("path", STD_PATH),
            ("config", STD_CONFIG),
        ]),
        "scrippo/io" => Some(vec![("io", STD_IO)]),
        "scrippo/types" => Some(vec![("types", STD_TYPES)]),
        "scrippo/path" => Some(vec![("path", STD_PATH)]),
        "config" | "scrippo/config" => Some(vec![("config", STD_CONFIG)]),
        _ => None,
    }
}

fn import_glob(
    ctx: &mut ImportContext,
    body: &mut Vec<Stmt>,
    pattern: &Path,
    line: usize,
    bind_root: bool,
) -> Result<()> {
    let pattern_str = pattern.to_string_lossy().to_string();
    let mut matches: Vec<PathBuf> = Vec::new();
    // Simple glob: use walk of parent + filter
    let parent = pattern.parent().unwrap_or(Path::new("."));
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
        import_file(ctx, body, &file, line, bind_root)?;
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
    bind_root: bool,
) -> Result<()> {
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

    if let Some(bundle) = &mut ctx.bundle
        && let Ok(relative) = canon.strip_prefix(&bundle.root)
    {
        bundle.files.insert(relative.to_path_buf());
    }

    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
    if ext == "bash" || ext == "sh" {
        if ctx.no_exec {
            return Err(CompileError::at(
                &ctx.source_path,
                line,
                "@import: --no-exec is not supported for .bash/.sh files",
            ));
        }
        let text = std::fs::read_to_string(path)
            .map_err(|e| CompileError::at(&ctx.source_path, line, format!("@import: {}", e)))?;
        ctx.prelude_bash.push(text);
        return Ok(());
    }

    let saved_dir = ctx.import_dir.clone();
    let saved_source = ctx.source_path.clone();
    // Through a link (an installed file), relative imports resolve beside the real file.
    ctx.import_dir = canon.parent().unwrap_or(Path::new(".")).to_path_buf();
    ctx.source_path = canon.clone();

    ctx.active.insert(canon.clone());
    let mut prog = parse::parse_file(&canon)?;
    let file_info = process_imports_with_info(&mut prog, ctx)?;

    ctx.active.remove(&canon);
    ctx.import_dir = saved_dir;
    ctx.source_path = saved_source;

    if bind_root && prog.body.iter().any(is_root) {
        let stem = path.file_stem().and_then(|s| s.to_str());
        let info_name = file_info.as_ref().and_then(|info| info.name.as_deref());
        let bound_name = stem
            .filter(|name| is_valid_scope_name(name))
            .or_else(|| info_name.filter(|name| is_valid_scope_name(name)))
            .ok_or_else(|| {
                let display_name = stem.unwrap_or_default();
                CompileError::at(
                    &ctx.source_path,
                    line,
                    format!(
                        "@import: cannot bind root command '.()' from '{}': invalid function name '{display_name}'; use --as <name>",
                        path.display()
                    ),
                )
            })?
            .to_string();

        if prog
            .body
            .iter()
            .any(|stmt| matches!(stmt, Stmt::Function { name, .. } if name == &bound_name))
        {
            return Err(CompileError::at(
                &ctx.source_path,
                line,
                format!(
                    "@import: cannot bind root command '.()' to '{bound_name}': '{bound_name}' is already defined in '{}'; use --as <name>",
                    path.display()
                ),
            ));
        }

        for stmt in &mut prog.body {
            if let Stmt::Function {
                name, is_command, ..
            } = stmt
                && *is_command
                && name.is_empty()
            {
                *name = bound_name.clone();
                *is_command = false;
            }
        }
    }

    for stmt in prog.body {
        if !ctx.no_exec || is_kept_by_no_exec(&stmt) {
            merge_stmt(ctx, body, stmt, line)?;
        }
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
