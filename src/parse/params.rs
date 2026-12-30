use super::types::parse_type;
use crate::ast::{Param, Type, TypeKind};
use crate::error::{CompileError, Result};
use std::path::Path;

fn tokenize_params(path: &Path, line: usize, input: &str) -> Result<Vec<String>> {
    let mut tokens = Vec::new();
    let mut word = String::new();
    let mut in_type = false;
    let mut brace_depth = 0i32;
    let mut quote = None::<char>;
    let mut escaped = false;
    for c in input.chars() {
        if escaped {
            word.push(c);
            escaped = false;
            continue;
        }
        if let Some(q) = quote {
            word.push(c);
            if c == '\\' && q != '\'' {
                escaped = true;
            } else if c == q {
                quote = None;
            }
            continue;
        }
        if c == '\\' {
            word.push(c);
            escaped = true;
            continue;
        }
        if c == '"' || c == '\'' {
            word.push(c);
            quote = Some(c);
            continue;
        }
        if in_type {
            word.push(c);
            if c == '{' || c == '(' {
                brace_depth += 1;
            } else if c == '}' || c == ')' {
                brace_depth -= 1;
            } else if c == '>' && brace_depth == 0 {
                in_type = false;
            }
            continue;
        }
        match c {
            '<' => {
                word.push(c);
                in_type = true;
                brace_depth = 0;
            }
            '[' => {
                if !word.is_empty() {
                    tokens.push(std::mem::take(&mut word));
                }
                tokens.push("[".to_string());
            }
            ']' => {
                if !word.is_empty() {
                    tokens.push(std::mem::take(&mut word));
                }
                tokens.push("]".to_string());
            }
            '|' | '/' => {
                if !word.is_empty() {
                    tokens.push(std::mem::take(&mut word));
                }
                tokens.push(c.to_string());
            }
            c if c.is_whitespace() => {
                if !word.is_empty() {
                    tokens.push(std::mem::take(&mut word));
                }
            }
            '#' => break,
            _ => word.push(c),
        }
    }
    if let Some(q) = quote {
        return Err(CompileError::at(
            path,
            line,
            format!("unclosed {q} in parameters"),
        ));
    }
    if !word.is_empty() {
        tokens.push(word);
    }
    Ok(tokens)
}

fn parse_one(
    path: &Path,
    line: usize,
    tokens: &[String],
    i: usize,
    optional_context: bool,
) -> Result<(Param, usize)> {
    if tokens[i] == "[" {
        return parse_group(path, line, tokens, i, true);
    }
    parse_leaf(path, line, &tokens[i], optional_context).map(|p| (p, i + 1))
}

fn parse_group(
    path: &Path,
    line: usize,
    tokens: &[String],
    start: usize,
    optional: bool,
) -> Result<(Param, usize)> {
    let mut i = start + 1;
    let mut inner = Vec::new();
    let mut depth = 1;
    while i < tokens.len() {
        if tokens[i] == "[" {
            depth += 1;
            inner.push(tokens[i].clone());
            i += 1;
        } else if tokens[i] == "]" {
            depth -= 1;
            if depth == 0 {
                i += 1;
                break;
            }
            inner.push(tokens[i].clone());
            i += 1;
        } else {
            inner.push(tokens[i].clone());
            i += 1;
        }
    }
    if depth != 0 {
        return Err(CompileError::at(path, line, "unclosed '[' in parameters"));
    }

    // Check exclusive inside group
    let params = parse_param_list_with_exclusive(path, line, &inner, true)?;
    if params.len() == 1 {
        let mut p = params.into_iter().next().unwrap();
        match &mut p {
            Param::Arg { optional: o, .. } | Param::Opt { optional: o, .. } => *o = true,
            Param::Group { optional: o, .. } => *o = true,
            _ => {}
        }
        return Ok((p, i));
    }
    Ok((Param::Group { optional, params }, i))
}

fn parse_param_list_with_exclusive(
    path: &Path,
    line: usize,
    tokens: &[String],
    optional_context: bool,
) -> Result<Vec<Param>> {
    let tokens = merge_flag_aliases(tokens);
    let mut params = Vec::new();
    let mut i = 0;
    while i < tokens.len() {
        if tokens[i] == "|" {
            return Err(CompileError::at(path, line, "unexpected '|' in parameters"));
        }
        let (param, next) = parse_one(path, line, tokens.as_slice(), i, optional_context)?;
        i = next;
        if i < tokens.len() && tokens[i] == "|" {
            let mut options = vec![param];
            while i < tokens.len() && tokens[i] == "|" {
                i += 1;
                if i >= tokens.len() || tokens[i] == "|" {
                    return Err(CompileError::at(
                        path,
                        line,
                        "expected a parameter after '|'",
                    ));
                }
                let (next_param, next_i) =
                    parse_one(path, line, tokens.as_slice(), i, optional_context)?;
                options.push(next_param);
                i = next_i;
            }
            params.push(Param::Exclusive { options });
        } else {
            params.push(param);
        }
    }
    Ok(params)
}

/// Merge `-s / --select` into a single token `-s|--select` when both sides are flags.
fn merge_flag_aliases(tokens: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < tokens.len() {
        if i + 2 < tokens.len()
            && tokens[i + 1] == "/"
            && tokens[i].starts_with('-')
            && !tokens[i].starts_with("[")
            && tokens[i + 2].starts_with('-')
            && tokens[i + 2] != "/"
        {
            let mut aliases = vec![tokens[i].clone()];
            i += 2;
            while i < tokens.len() && tokens[i].starts_with('-') {
                // strip type/default from first, keep on last? keep raw tokens joined
                let part = tokens[i].clone();
                // If this token has <type>, attach to combined
                aliases.push(part);
                if i + 1 < tokens.len()
                    && tokens[i + 1] == "/"
                    && i + 2 < tokens.len()
                    && tokens[i + 2].starts_with('-')
                {
                    i += 2;
                    continue;
                }
                break;
            }
            // Combine: first flag names without types + type from last if any
            let mut names = Vec::new();
            let mut suffix = String::new();
            for a in &aliases {
                if let Some(pos) = a.find(['<', '=']) {
                    names.push(a[..pos].to_string());
                    suffix = a[pos..].to_string();
                } else {
                    names.push(a.clone());
                }
            }
            out.push(format!("{}{}", names.join("|"), suffix));
            i += 1;
            continue;
        }
        out.push(tokens[i].clone());
        i += 1;
    }
    out
}

fn parse_leaf(path: &Path, line: usize, token: &str, optional_context: bool) -> Result<Param> {
    let token = token.trim();
    if matches!(token, "/" | "|" | "]") {
        return Err(CompileError::at(
            path,
            line,
            format!("unexpected '{token}' in parameters"),
        ));
    }
    if token.is_empty() {
        return Err(CompileError::at(path, line, "empty parameter"));
    }

    // Rest: *name
    if let Some(name) = token.strip_prefix('*') {
        let (name, ty, _, _) = parse_name_type_default(path, line, name, false)?;
        return Ok(Param::Rest { name, ty });
    }

    let (token, repeat) = if let Some(base) = token.strip_suffix("...") {
        (base, true)
    } else {
        (token, false)
    };

    let is_flag = token.starts_with('-');
    let (name, ty, default, has_type) = parse_name_type_default(path, line, token, is_flag)?;

    if is_flag {
        let flags = split_flag_aliases(&name);
        let var_name = flag_to_name(&flags[0]);
        let ty = if !has_type && default.is_none() {
            Type::plain(TypeKind::Bool)
        } else {
            ty
        };
        // Bool options are never checked, so their defaults are left alone.
        if ty.kind != TypeKind::Bool && !repeat {
            check_literal_default(path, line, &flags[0], &ty, default.as_deref())?;
        }
        Ok(Param::Opt {
            name: var_name,
            flags,
            ty,
            optional: optional_context,
            default,
            repeat,
        })
    } else {
        let ty = if !has_type {
            Type::plain(TypeKind::Str)
        } else {
            ty
        };
        if !repeat {
            check_literal_default(path, line, &name, &ty, default.as_deref())?;
        }
        Ok(Param::Arg {
            name,
            ty,
            optional: optional_context || repeat,
            default,
            repeat,
        })
    }
}

/// A default outside the literal set would only fail once a caller omitted the
/// value, so reject it now. An empty default means no value, a `ref` default is
/// a variable name, and a default the shell expands is checked at runtime.
pub(crate) fn check_literal_default(
    path: &Path,
    line: usize,
    name: &str,
    ty: &Type,
    default: Option<&str>,
) -> Result<()> {
    let (Some(literals), Some(default)) = (&ty.literals, default) else {
        return Ok(());
    };
    let default = default.trim();
    let single_quoted = default.starts_with('\'') && default.ends_with('\'') && default.len() >= 2;
    let inner = unquote(default);
    let expands =
        !single_quoted && (inner.starts_with('~') || inner.contains(['$', '`', '\\', '"', '\'']));
    if ty.is_ref
        || inner.is_empty()
        || expands
        || literals.iter().any(|l| l.trim_matches('"') == inner)
    {
        return Ok(());
    }
    Err(CompileError::at(
        path,
        line,
        format!(
            "default '{inner}' for '{name}' is not in {}",
            ty.description()
        ),
    ))
}

/// Locate the `<...>` type annotation in a parameter token, ignoring `<` inside
/// a default value and `>` inside quoted defaults or nested braces.
fn find_type_bounds(token: &str) -> Option<(usize, Option<usize>)> {
    let start = token.char_indices().find_map(|(i, c)| match c {
        '<' => Some(Some(i)),
        '=' => Some(None),
        _ => None,
    })??;

    let mut depth = 0i32;
    let mut quote = None::<char>;
    let mut escaped = false;
    for (offset, c) in token[start + 1..].char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        if let Some(q) = quote {
            if c == '\\' && q != '\'' {
                escaped = true;
            } else if c == q {
                quote = None;
            }
            continue;
        }
        match c {
            '\\' => escaped = true,
            '"' | '\'' => quote = Some(c),
            '{' | '(' => depth += 1,
            '}' | ')' => depth -= 1,
            '>' if depth == 0 => return Some((start, Some(start + 1 + offset))),
            _ => {}
        }
    }
    Some((start, None))
}

fn parse_name_type_default(
    path: &Path,
    line: usize,
    token: &str,
    _is_flag: bool,
) -> Result<(String, Type, Option<String>, bool)> {
    let mut name = token.to_string();
    let mut ty = Type::plain(TypeKind::Any);
    let mut default = None;
    let mut has_type = false;

    if let Some((start, end)) = find_type_bounds(&name) {
        let end =
            end.ok_or_else(|| CompileError::at(path, line, format!("unclosed '<' in '{token}'")))?;
        let type_str = name[start + 1..end].to_string();
        let after = name[end + 1..].to_string();
        name = name[..start].to_string();
        has_type = true;

        if let Some((t, d)) = split_type_default(&type_str) {
            ty = parse_type(path, line, t)?;
            default = Some(d.trim().to_string());
        } else {
            ty = parse_type(path, line, &type_str)?;
        }
        if let Some(d) = after.strip_prefix('=') {
            default = Some(d.trim().to_string());
        }
    } else if let Some((n, d)) = name.split_once('=') {
        let d = d.trim().to_string();
        name = n.to_string();
        default = Some(d);
    }

    // Handle --flag... repeat
    let mut repeat = false;
    if name.ends_with("...") {
        name = name.trim_end_matches("...").to_string();
        repeat = true;
    }
    let _ = repeat;

    Ok((name, ty, default, has_type))
}

pub(super) fn split_type_default(s: &str) -> Option<(&str, &str)> {
    // Find = outside braces and quotes
    let mut depth = 0i32;
    let mut quote = None::<char>;
    let mut escaped = false;
    for (i, c) in s.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        if let Some(q) = quote {
            if c == '\\' && q != '\'' {
                escaped = true;
            } else if c == q {
                quote = None;
            }
            continue;
        }
        match c {
            '\\' => escaped = true,
            '"' | '\'' => quote = Some(c),
            '{' | '(' => depth += 1,
            '}' | ')' => depth -= 1,
            '=' if depth == 0 => return Some((&s[..i], &s[i + 1..])),
            _ => {}
        }
    }
    None
}

pub(crate) fn unquote(s: &str) -> String {
    let s = s.trim();
    if s.len() >= 2
        && ((s.starts_with('"') && s.ends_with('"'))
            || (s.starts_with('\'') && s.ends_with('\'')))
    {
        s[1..s.len() - 1].to_string()
    } else {
        s.to_string()
    }
}

fn split_flag_aliases(name: &str) -> Vec<String> {
    name.split('|')
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect()
}

fn flag_to_name(flag: &str) -> String {
    flag.trim_start_matches('-').replace('-', "_")
}

pub fn parse_params_v2(path: &Path, line: usize, input: &str) -> Result<Vec<Param>> {
    let tokens = tokenize_params(path, line, input)?;
    parse_param_list_with_exclusive(path, line, &tokens, false)
}
