---
title: Imports
description: Compile-time @import of the standard library, files by name or path, and globs.
---

`@import` copies another program into the file being compiled. There is no runtime loader. By the time bash runs, every imported function and command is already in the script.

```scrippo
@import scrippo/*
@import mylib
@import ./relative.scrippo
@import ~/scripts/utils.scrippo
@import ./* --as .tools
```

The path is one literal word. Quotes are allowed. `$` and command substitution in the path are rejected. An optional scope is exactly `--as` and a name:

```scrippo
@import projects/project-one.scrippo --as .project-one
@import projects/project-one.scrippo --as project-one-helper
```

A scope name starts with a letter or `_` and may contain digits, `_`, and `-`. A leading `.` makes the scope a command. Without the dot, the scope is a bash function.

## Standard library

These paths are built into the compiler:

| Path | Provides |
| --- | --- |
| `scrippo/io` | `throw`, `prt`, `input` |
| `scrippo/types` | `list`, `dict`, `str` |
| `scrippo/path` | `here` |
| `scrippo/config` or `config` | `config` |
| `scrippo/*` | `scrippo/io`, `scrippo/types`, and `scrippo/path`, in that order |

`scrippo/*` does not include `config`; import it by name. `config` always refers to the built-in module, so a file called `config.scrippo` cannot be imported by that name. The helpers are documented in [Standard library](/standard-library).

The `scrippo/std` paths (`scrippo/std`, `scrippo/std/io`, `scrippo/std/*`, and the rest of that prefix) were removed. Importing one is a compile error that names the replacements: use `scrippo/*` in place of `scrippo/std`, and drop `std/` from a module path, so `scrippo/std/io` becomes `scrippo/io`.

## By name

A path with no `/` and no `.` is a name. Lookup order:

1. `<project>/.scrippo/lib/`
2. `~/.scrippo/lib/` (or `$SCRIPPO_HOME/lib`)
3. `~/.scrippo/scripts/`, where global files lived before `lib`

In each directory, `<name>.scrippo` wins over a plain bash `<name>.bash`.

The project is the nearest ancestor directory that contains a `.scrippo` directory, starting from the file that contains the import, excluding the global directory (`~/.scrippo` or `SCRIPPO_HOME`). `bloat init` creates a project environment in the current directory. Global imports still work without a project environment. The current directory is not searched by name; import a file there by path.

A missing name is a compile error that lists these directories.

A file [installed](/installing) by `bloat` looks first at what came with it. It searches its own directory, the source root, `packages/`, `.scrippo/lib/`, and the source directory named after the import. After those it searches the install scope's lib and the global directories. Bloat includes files reached through `@import` from the staged source in the bundle.

## Files and globs

Anything that is not a standard-library path or a name is a filesystem path.

- `~/...` expands from `HOME`.
- An absolute path is used as given.
- A relative path is relative to the file that contains the `@import`, not the process's current directory.
- `*`, `?`, and `[...]` in the final path component are a glob. The match is that one directory, files only, sorted by name. Directories are skipped. Zero matches is an error.

`.bash` and `.sh` files are inserted as raw bash ahead of the script. Other files are parsed as scrippo and imported recursively. Each file is included once per scope. Importing a file that is already on the stack is skipped, so a cycle does not loop.

## Scopes

`--as .name` wraps the imported statements in a command called `name`. `--as name` wraps them in a function called `name`. Top-level commands from the imported file become subcommands of a command scope, and completion follows that tree:

```bash
scrippo app.scrippo project-one version --short
```

A root command `.()` in the imported file becomes the body and parameters of the scope itself. Two root commands in one scope are an error.

Without `--as`, imported top-level commands join the importer's command list. A repeated command name is a compile error. An imported root command `.()` is left out when the importer defines its own; otherwise it becomes the importer's. The same file may be imported once into each scope; each scope has its own inclusion set.

## When imports run

`@import` may appear at the top level or inside a function or command. Nested imports are processed while that body is compiled. `@info` in an imported file is metadata for that file and emits no code.

Prefer scoped imports once a file grows a command tree. An unscoped import of a file that has top-level statements will run those statements as part of the importer, because they are pasted into the program.
