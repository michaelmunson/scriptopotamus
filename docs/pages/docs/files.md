---
title: Files
description: Create, run, and import scrippo files, and where they are found by name.
---

There is one kind of `.scrippo` file. Any of them can be run, imported, installed, and autoloaded. What a file is good for depends on what you put in it: top-level statements and a root command `.()` make it useful to run, functions and named commands make it useful to import, and many files are both.

## Create one

```bash
bloat init
bloat new greet
bloat new -g greet
```

Without `-g`, the file is `.scrippo/lib/greet.scrippo` in the nearest initialized project. Run `bloat init` to create the project environment first; the global directory never counts as a project. `-g` writes `~/.scrippo/lib/greet.scrippo`.

```scrippo
#! /usr/bin/env scrippo
@info
  --name greet
  --version 0.1.0
  --description "What greet does"

.()
  -> "root command"
```

You can also write a file yourself, anywhere. `bloat new` only writes the starter text. [bloat](/bloat) also edits, deletes, installs, and lists files.

`@info` is optional for a file you only use locally. Installing a file with `bloat` requires `--name` and `--version`, and the name must match the filename without `.scrippo`. See [Metadata](/metadata) and [Publishing](/publishing).

## Run one

```bash
scrippo greet.scrippo
scrippo greet
scrippo greet.scrippo world
./greet.scrippo world
```

Resolution for a single path component (`greet` or `greet.scrippo`):

1. `<name>.scrippo` in the current directory, then in each parent directory.
2. The project's `.scrippo/lib`.
3. `~/.scrippo/lib` (or `$SCRIPPO_HOME/lib`).
4. `~/.scrippo/scripts`.

In steps 2 to 4, a file called exactly `<name>` is used when there is no `<name>.scrippo`.

A path that already points at a file is used as given. A directory is used only when `<dir>/commands.scrippo` exists; otherwise the argument is an error. Tab completion for `scrippo <name>` uses the same search.

Arguments after the file name are the file's arguments. `scrippo greet --loud` passes `--loud` to `greet`. Flags that belong to `scrippo` itself (`-c`, `--noexec`, `--configure`, and the rest) go before the file name.

`~/.scrippo/scripts` is where global files lived before `lib`. It is still searched, so nothing has to move.

## Import one

```scrippo
@import greet

if is_even 4
  -> "even"
```

A bare name finds the file in the project's lib or a global directory. Any file can also be imported by path (`@import ./greet.scrippo`). Lookup order and `--as` scopes are in [Imports](/imports).

An import pastes the file into the importer:

- Its functions and named commands become the importer's.
- Its top-level statements run as part of the importer unless `--no-exec` is passed (which keeps definitions and variable declarations while skipping top-level executable code).
- Its root command `.()` becomes a bash function named after the file stem (never taking over the importer's root command). With `--as`, it becomes the command or function of that scope.

Function names are not namespaced unless the file is imported with `--as`, so keep a file that others import to one concern.

## Autoload

With [autoload](/configuration) on, files in the project lib and the global directories become shell commands, as do the `.scrippo` files in the current directory and its parents. A file that is only meant to be imported can opt out:

```scrippo
@info
  --autoload disable
```

It still runs with `scrippo <name>` and can still be imported.

## Project commands

`.scrippo/commands.scrippo` holds the commands for a repository: `.build()`, `.test()`, and so on. Run them explicitly:

```bash
scrippo .scrippo/commands.scrippo build
```

With autoload, each top-level command is an alias, so `build` runs `scrippo .scrippo/commands.scrippo build`. A file named `.scrippo` (not a directory) is the legacy place for those commands and is still discovered.

## Installed files

`bloat install` keeps compiled Bash and bundles the entry with the files it imports. The `<name>.scrippo` link in the lib points to the bundled source, so relative imports, `here`, name lookup, and command completion use that layout. See [Installing](/installing#where-the-bytes-go). Creating the link on Windows requires permission to create symlinks.
