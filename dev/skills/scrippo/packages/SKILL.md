---
name: scrippo-packages
description: >-
  Scriptopotamus files, imports and distribution: @import resolution,
  .scrippo/lib layout, @info metadata, bloat (init/new/edit/delete/install/
  update/publish/registry), install hooks, and project vs global scope. Use when
  creating, running or importing a .scrippo file, structuring a project's
  .scrippo directory, or publishing and installing scrippo code.
---

# Scrippo files, imports, and bloat

Reference: [docs/pages/docs](../../../../docs/pages/docs/) (`files.md`, `imports.md`, `layout.md`, `metadata.md`, `bloat.md`, `installing.md`, `publishing.md`, `registry.md`).

There is **one kind of `.scrippo` file**. Do not call some "scripts" and others "packages": any file can be run, imported, installed and autoloaded.

## Layout

| Path | Import / run |
|------|--------------|
| `.scrippo/lib/<name>.scrippo` | `@import <name>`, `scrippo <name>` |
| `~/.scrippo/lib/<name>.scrippo` | same, from anywhere (project wins) |
| `~/.scrippo/scripts/<name>.scrippo` | older global directory, still searched after `lib` |
| `<name>.scrippo` anywhere | `scrippo <name>` from there or below; `@import ./<name>.scrippo` |
| `.scrippo/commands.scrippo` | `scrippo .scrippo/commands.scrippo <cmd>` or autoload alias |

* `SCRIPPO_HOME` replaces `~/.scrippo`; the global dir never counts as a project
* the project root is the nearest ancestor containing a `.scrippo` **directory** (`bloat init` creates it); a legacy `.scrippo` *file* is a command tree and blocks local installs until moved to `.scrippo/commands.scrippo`
* `scrippo <name>` order: `<name>.scrippo` in cwd/parents → project lib → global lib → `~/.scrippo/scripts`
* `@import <name>` order: project lib → global lib → `~/.scrippo/scripts` (it does **not** search cwd; use `./`); within a directory `.scrippo` beats `.bash`

## Imports

```scrippo
@import scrippo/*                 # built-in stdlib (see ../stdlib/SKILL.md)
@import mylib                     # by name
@import ./relative.scrippo        # relative to the importing file, not cwd
@import ~/scripts/utils.scrippo   # ~/ expands from HOME
@import ./*                       # sorted glob, files only, each once
@import tools.scrippo --as .tools # commands nested under `tools`
@import tools.scrippo --as helper # wrapped in a function `helper`
@import tools.scrippo --no-exec   # keep definitions/declarations; drop top-level execution
```

* `@import` is compile-time only; imported functions/commands are pasted into the program, no runtime loader
* path is one literal word; `$` and command substitution are rejected; zero glob matches is an error
* a bare word (no `/` or `.`) is a name; a missing one is a compile error naming the directories searched
* `.bash` / `.sh` imports are inserted raw (not supported with `--no-exec`)
* unscoped imports merge top-level commands (duplicates are a compile error) **and run the imported file's top-level statements** unless `--no-exec` is passed
* `--no-exec` keeps functions, commands, bound `.()`, `@define`, and top-level variable/const declarations while dropping top-level executable statements (`->`, bash calls, control flow, top-level `@hook`), transitively across nested `.scrippo` imports; can combine with `--as` in either order
* an unscoped import's root `.()` is bound as a bash function named after the file stem (falling back to `@info --name`), never hijacking the importer's root command or adding a CLI subcommand; invalid/colliding names require `--as`
* `--as .name` makes a command scope (imported `.()` becomes its body); `--as name` makes a function scope
* may appear at top level or inside a function/command; each file is included once per scope; cycles are skipped
* macros are built into the compiler; scrippo cannot define its own, so use a function to reuse code
* imports carry [`@define`](../../../../docs/pages/docs/define.md) types and interfaces from `.scrippo` source

## Creating things

```bash
bloat init                 # create .scrippo in the current directory
bloat new <name> [-g]      # .scrippo/lib/<name>.scrippo (-g: ~/.scrippo/lib), then open the editor
bloat edit <name> [-g]     # open a file you wrote
bloat delete <name> [-g]   # asks first
```

Prefer `new` over hand-rolling directories. Names: letter or `_`, then letters/digits/`_`/`-`. Existing files are never overwritten. `edit`/`delete` look in the project lib and cwd (`-g`: global lib and `~/.scrippo/scripts`) and refuse installed files.

Starter file:

```scrippo
#! /usr/bin/env scrippo
@info
  --name greet
  --version 0.1.0
  --description "What greet does"

.()
  -> "root command"
```

A file mostly meant for importing:

```scrippo
@info
  --name mylib
  --version 1.2.0
  --description "Small helpers"
  --autoload disable

is_even(value<int>)
  [[ $((value % 2)) == 0 ]]
```

Keep an imported file to one concern. Function names are pasted into the caller unnamespaced, so use distinctive names or tell callers to `--as`.

## @info

First statement in the file (a shebang and `#` comments may precede it), indent 0, options indented below it, one `@info` per file. Parentheses and inline forms are rejected. Emits no bash and is not available at runtime.

| Option | Value |
|--------|-------|
| `--name` | install name; must equal the file stem; letter/`_` then letters/digits/`_`/`-` |
| `--version` | `MAJOR.MINOR.PATCH`, no leading zeros |
| `--description` `--author` `--license` `--repository` | text |
| `--autoload` | `enable` (default) or `disable` (no shell alias/completion for this file) |

`--package` and `--script` are obsolete: still accepted, ignored, and not to be written in new files.

Text values: bare word of `[A-Za-z0-9_.-+/:@]`, or quoted; double-quoted values cannot contain `"`, `$`, `` ` ``, `\`. Repeating or unknown options is an error. `@info` is optional for local files; installable files need name and version.

## bloat

```bash
bloat install <name>... [-g] [--tag vX.Y.Z] [--as <alias>] # registry path, git URL, or ./directory
bloat update [<name>...] [-g]
bloat uninstall <name>... [-g]
bloat list [-g]
bloat info <name> [-g]
bloat configure [registry=<url>] [editor=<command>]
```

* `-g` targets `~/.scrippo`; without it, installs go to the project's `.scrippo/lib` (needs `bloat init`). Running `install`, `update`, or `uninstall` directly from `$HOME` automatically uses the global scope
* a bare name (`shell`) or exact relative path (`llm/shellm`, nested `a/b/c`) is a registry lookup without recursive search: `<name>` installs `<name>/<name>.scrippo`; `<dir>/<script>` installs `<dir>/<script>.scrippo` (or `<dir>/<script>/<script>.scrippo`). For a local directory with that name write `./name`
* `--as <alias>` installs a single entry under `<alias>.scrippo` (rejecting reserved names `scrippo`/`bloat`) and preserves the alias across `update`, `info`, `list`, and `uninstall`
* a Git URL or directory installs **every** `.scrippo` file whose top `@info` has `--name` and `--version`; the others are support files and skipped. Names must be unique within a source
* one source is one install: its entries share a version and update together
* Git sources use the highest stable `MAJOR.MINOR.PATCH` tag (with or without `v`), `--tag` pins one; every entry's `@info --version` must equal the tag; registries/directories use `@info --version`
* install keeps compiled Bash, the original entry, and files reached within the staged source through `@import`, including nested imports, globs, and install hook imports. The lib's `<name>.scrippo` symlink points into that bundle
* use `@import` for files to include in the bundle. Scripts or their callers supply files opened at runtime. Bare imports look in the file's directory, source root, `packages/`, `.scrippo/lib/`, and a source directory named after the import, then the install scope's lib and global directories
* symlinks and submodules in a source are rejected; existing files are never overwritten (`install` points to `update`); failed installs roll back
* files you create with `new` are not installs; remove them with `bloat delete`
* installs in the previous store, including the separate package and script layouts, still work and move to `.bloat/installs` on update

### Install hooks

```scrippo
@hook pre-install      # before publication; failure aborts
  -> "preparing"

@hook post-install     # after publication; failure rolls back
  -> "finished"
```

Top level of an installable file only, no arguments. Each runs as a small script made of the file's top-level `@import` lines plus the hook body, with the bundled source root as cwd and `_SCRIPPO_FILE` set. The file's own functions, commands, and variables are not available. Left out of the entry's compiled output.

### Publishing

1. put `.scrippo` files with `@info` in a Git repo (any directory structure; hidden paths skipped)
2. set each entry's `--version`, then `git tag vX.Y.Z && git push origin HEAD --tags`
3. consumers run `bloat install <git-url>`

For registry installs, commit the file at `<name>/<name>.scrippo` (or `<dir>/<script>.scrippo` for extra scripts in a directory) on the registry's default branch and raise `--version` to ship changes; registries are not tagged. Inside a registry, import siblings with paths relative to the entry (`@import ../llm/llm.scrippo`). A file without `--name` and `--version` cannot be installed. Never commit symlinks, submodules or Git worktrees into an installable repo.

## Workflows

**New project commands**

1. `bloat new <name>` if sharing helpers
2. put dispatchable commands in `.scrippo/commands.scrippo` (`.build()`, `.test()`, …)
3. `@import` helpers from the commands file or other files
4. verify per [tooling](../tooling/SKILL.md)

**New file**

1. `bloat new <name>` (or `-g`)
2. add `.commands` or `.()` to run it (see [commands](../commands/SKILL.md)), functions to import it, or both
3. verify, then `scrippo <name> [cmd] [args]` or `@import <name>`
