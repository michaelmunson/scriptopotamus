use anyhow::{Context, Result, bail};
use std::ffi::OsStr;
use std::path::{Path, PathBuf};

pub const INSTALL_STORE: &str = ".bloat";
pub const LEGACY_INSTALL_STORE: &str = ".scrippolib";

pub fn is_install_store(name: &OsStr) -> bool {
    name == INSTALL_STORE || name == LEGACY_INSTALL_STORE
}

/// Override with `SCRIPPO_HOME`. Default: `$HOME/.scrippo`.
pub fn scrippo_home() -> Result<PathBuf> {
    if let Some(path) = std::env::var_os("SCRIPPO_HOME") {
        return Ok(PathBuf::from(path));
    }
    let home = std::env::var_os("HOME").context("HOME is not set")?;
    Ok(PathBuf::from(home).join(".scrippo"))
}

pub fn global_lib_dir() -> Result<PathBuf> {
    Ok(scrippo_home()?.join("lib"))
}

/// Where global files lived before they shared `lib`. Still searched, never required.
pub fn legacy_scripts_dir() -> Result<PathBuf> {
    Ok(scrippo_home()?.join("scripts"))
}

/// Global storage is never a project environment, including symlink aliases.
fn is_global_scrippo_dir(candidate: &Path) -> bool {
    let normalize = |path: &Path| {
        path.canonicalize().unwrap_or_else(|_| {
            if path.is_absolute() {
                path.to_path_buf()
            } else {
                std::env::current_dir().unwrap_or_default().join(path)
            }
        })
    };
    scrippo_home().is_ok_and(|global| normalize(candidate) == normalize(&global))
}

/// Walk upward from `start` looking for a project `.scrippo`, excluding global storage.
pub fn find_project_scrippo_dir(start: &Path) -> Option<PathBuf> {
    let mut dir = if start.is_file() {
        start.parent()?.to_path_buf()
    } else {
        start.to_path_buf()
    };
    loop {
        let candidate = dir.join(".scrippo");
        if candidate.is_dir() && !is_global_scrippo_dir(&candidate) {
            return Some(candidate);
        }
        if !dir.pop() {
            return None;
        }
    }
}

/// Keeping files in a project requires an explicitly initialized environment.
pub fn require_project_scrippo_dir(start: &Path) -> Result<PathBuf> {
    if let Some(directory) = find_project_scrippo_dir(start) {
        return Ok(directory);
    }
    let file = start.join(".scrippo");
    if file.is_file() {
        bail!(
            "{} is a file; move it to .scrippo/commands.scrippo to keep files in this project",
            file.display()
        );
    }
    bail!("run `bloat init` to initialize your environment");
}

/// Initialize this directory, even when a parent already has an environment.
pub fn initialize_environment(directory: &Path) -> Result<PathBuf> {
    let path = directory.join(".scrippo");
    if is_global_scrippo_dir(&path) {
        bail!(
            "cannot initialize a project in the global scrippo directory; choose a project directory"
        );
    }
    if path.is_file() {
        bail!(
            "{} is a file; move it to .scrippo/commands.scrippo before initializing",
            path.display()
        );
    }
    std::fs::create_dir_all(&path)
        .with_context(|| format!("failed to create {}", path.display()))?;
    Ok(path)
}

pub fn local_lib_dir(start: &Path) -> Option<PathBuf> {
    find_project_scrippo_dir(start).map(|d| d.join("lib"))
}

/// Project command entry: `.scrippo` file (legacy) or `.scrippo/commands.scrippo`.
pub fn project_commands_file(dir: &Path) -> Option<PathBuf> {
    let dot = dir.join(".scrippo");
    if dot.is_file() {
        return Some(dot);
    }
    if dot.is_dir() {
        let commands = dot.join("commands.scrippo");
        if commands.is_file() {
            return Some(commands);
        }
    }
    None
}

pub fn scrippo_file_name(name: &str) -> String {
    let stem = strip_scrippo_ext(name);
    format!("{stem}.scrippo")
}

pub fn strip_scrippo_ext(name: &str) -> &str {
    name.strip_suffix(".scrippo").unwrap_or(name)
}

/// A bare name: `mylib` (not `./x`, `a/b`, or `file.scrippo`).
pub fn is_bare_name(pattern: &str) -> bool {
    if pattern.is_empty() || pattern.contains('/') || pattern.contains('.') {
        return false;
    }
    pattern
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

/// The global directories searched by name, in order.
pub fn global_search_dirs() -> Vec<PathBuf> {
    [global_lib_dir(), legacy_scripts_dir()]
        .into_iter()
        .flatten()
        .collect()
}

/// The directories an `@import <name>` in the file `from` searches, in order.
///
/// A file installed by `bloat` is a link into a snapshot of its source,
/// `<.scrippo>/.bloat/.../content/source/`. It first sees what came with it in that
/// snapshot, then the lib of the `.scrippo` directory it was installed into.
pub fn import_search_dirs(from: &Path) -> Vec<PathBuf> {
    import_search_dirs_with_source(from, None, None)
}

fn import_search_dirs_with_source(
    from: &Path,
    staged: Option<(&Path, &Path)>,
    name: Option<&str>,
) -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    let staged = staged.filter(|(root, _)| from.starts_with(root));
    let source = staged.or_else(|| installed_source(from));
    match source {
        Some((snapshot, owner)) => {
            dirs.extend(from.parent().map(Path::to_path_buf));
            dirs.push(snapshot.to_path_buf());
            dirs.push(snapshot.join("packages"));
            dirs.push(snapshot.join(".scrippo/lib"));
            // Older snapshots used the lib for names such as `shell`, even if the
            // registry snapshot happened to contain `shell/shell.scrippo`.
            if staged.is_some() || is_bundle(snapshot) {
                dirs.extend(name.map(|name| snapshot.join(name)));
            }
            dirs.push(owner.join("lib"));
        }
        None => dirs.extend(local_lib_dir(from)),
    }
    dirs.extend(global_search_dirs());
    dirs
}

fn is_bundle(source: &Path) -> bool {
    source.parent().is_some_and(|content| {
        content
            .ancestors()
            .nth(2)
            .is_some_and(|dir| dir.ends_with("installs"))
            && content.join("compiled").is_dir()
    })
}

fn installed_source(from: &Path) -> Option<(&Path, &Path)> {
    from.ancestors()
        .filter(|dir| dir.ends_with("content/source"))
        .find_map(|dir| {
            let store = dir
                .ancestors()
                .find(|ancestor| ancestor.file_name().is_some_and(is_install_store))?;
            Some((dir, store.parent()?))
        })
}

/// Resolve `@import <name>`: source before compiled `.bash` within each directory.
pub fn resolve_import(name: &str, from: &Path) -> Option<PathBuf> {
    resolve_import_with_source(name, from, None)
}

pub(crate) fn resolve_import_with_source(
    name: &str,
    from: &Path,
    staged: Option<(&Path, &Path)>,
) -> Option<PathBuf> {
    if !is_bare_name(name) {
        return None;
    }
    import_search_dirs_with_source(from, staged, Some(name))
        .into_iter()
        .flat_map(|dir| {
            [
                dir.join(scrippo_file_name(name)),
                dir.join(format!("{name}.bash")),
            ]
        })
        .find(|path| path.is_file())
}

/// Find `<name>.scrippo` in `start` or the nearest ancestor directory containing it.
pub fn find_local_script(name: &str, start: &Path) -> Option<PathBuf> {
    let stem = strip_scrippo_ext(name);
    if !is_bare_name(stem) {
        return None;
    }
    let file = scrippo_file_name(stem);
    start
        .ancestors()
        .map(|dir| dir.join(&file))
        .find(|candidate| candidate.is_file())
}

/// Resolve a script argument to a path.
///
/// An existing path is used as given. A bare name (`build`, `build.scrippo`) resolves
/// to the nearest `<name>.scrippo` in the current directory or a parent directory, then
/// in the project's `.scrippo/lib`, then globally in `~/.scrippo/lib` (and the older
/// `~/.scrippo/scripts`), so local files override global ones.
pub fn resolve_script_arg(arg: &Path) -> Result<PathBuf> {
    let bare_name = if arg.components().count() == 1 {
        arg.file_name()
            .and_then(|s| s.to_str())
            .filter(|s| !s.is_empty())
    } else {
        None
    };

    let Some(name) = bare_name else {
        if arg.is_file() {
            return Ok(arg.to_path_buf());
        }
        if arg.is_dir() {
            return dir_commands(arg);
        }
        bail!("script not found: {}", arg.display());
    };

    let cwd = std::env::current_dir().ok();
    if let Some(path) = cwd.as_deref().and_then(|cwd| find_local_script(name, cwd)) {
        return Ok(path);
    }
    if arg.is_file() {
        return Ok(arg.to_path_buf());
    }

    let stem = strip_scrippo_ext(name);
    let project = cwd.as_deref().and_then(local_lib_dir);
    for dir in project.into_iter().chain(global_search_dirs()) {
        for candidate in [dir.join(scrippo_file_name(name)), dir.join(stem)] {
            if candidate.is_file() {
                return Ok(candidate);
            }
        }
    }

    // A bare directory name (e.g. `build/`) only counts once no script matched it.
    if arg.is_dir() {
        return dir_commands(arg);
    }
    bail!("script not found: {}", arg.display());
}

fn dir_commands(dir: &Path) -> Result<PathBuf> {
    let commands = dir.join("commands.scrippo");
    if commands.is_file() {
        return Ok(commands);
    }
    bail!("not a scrippo script: {}", dir.display());
}

pub fn validate_name(name: &str) -> Result<String> {
    let stem = strip_scrippo_ext(name);
    if stem.is_empty() {
        bail!("name must not be empty");
    }
    if !stem
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
        || !(stem.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_'))
    {
        bail!("invalid name '{stem}' (use letters, digits, _ or -; start with a letter or _)");
    }
    Ok(stem.to_string())
}
