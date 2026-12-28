---
title: Installing
description: Sources, versions, and what bloat install writes to disk.
---

This page is the reference for `bloat install`, `update`, `uninstall`, `list`, and `info`: what a source is, how versions are chosen, and what ends up on disk. The commands and scopes are introduced on [bloat](/bloat).

## What `<name>` means

- A bare name (`shell`) or slash-separated registry path (`llm/shellm`) is looked up in the configured registry at its exact path (`shell/shell.scrippo`, `llm/shellm.scrippo`).
- Anything else is a source: a Git URL, a path to a Git checkout, or a plain directory. Use `./helpers` for a directory whose name is also a valid registry path.

With a source, every `.scrippo` file whose `@info` declares `--name` and `--version` is installed. The other files are support files. A registry path installs the exact entry at that path. Pass `--as <alias>` when installing a single entry to publish it under `<alias>.scrippo` instead of its `@info --name`.

## The registry

A bare name or exact registry path is installed from the configured registry. Layout, configuration, and versions are on [Registry](/registry).

## Git and directory sources

Git sources need Git and Bash. The default tag is the highest stable `MAJOR.MINOR.PATCH` tag, with or without a `v`. Untagged commits and prereleases are ignored; a repository with no stable tag is an error. `--tag` selects an exact tag. `update` moves to the highest tag.

A plain directory (no `.git`) skips Git. With `--tag` omitted, every selected entry must share one `@info` version, which is recorded as the tag. The commit is `local`. The directory is remembered by absolute path so `update` works from anywhere, and updates when the entries' `@info` version rises.

Each entry's version must match the chosen tag, ignoring a leading `v`. Each `@info --name` must match the file stem. Names are unique within a source. What one source installs is one install: its entries update together. Metadata options must be indented below `@info`. Hidden names (starting with `.`) are skipped.

## What is installed

Bloat stores compiled Bash, the original entry, and the files within the source that the compiler reaches through `@import`. This includes transitive imports, glob matches, and imports in install hooks. Bloat preserves the source layout and links each public `<name>.scrippo` into the bundle. On Windows, creating that symlink requires the usual symlink permission. Repository symlinks and Git submodules are rejected.

Use `@import` for files you want bundled. A filesystem import compiles Scrippo or inlines Bash. Files a script reads at runtime must be made available by the script or its caller.

A bare `@import <name>` looks in the entry's directory, source root, `packages/`, `.scrippo/lib/`, and the source directory named `<name>/`, in that order. It then searches the install scope's lib and the global directories. Imports outside the staged source remain external dependencies. Install only sources you trust. The compiler reads import targets during installation, and install hooks execute code.

## Where the bytes go

```
<destination>/                           # .scrippo/lib, or ~/.scrippo/lib with -g
└── greet.scrippo

<root>/.bloat/installs/<id>/content/
├── compiled/
│   └── <name>.bash
├── source/
└── install.json
```

`<root>` is the project's `.scrippo` directory, or `~/.scrippo` with `-g`.

Run the entry with `scrippo <name>` or run its stored Bash with `bash <path-to-compiled>/<name>.bash`. Both set the original source path for `here`.

`install.json` records the repository, registry (if any), tag, commit, and each entry's metadata. `<id>` is the entry name for registry installs and the source basename (without `.git`) otherwise.

Existing public files are never overwritten; `install` points you at `update` when the name is already installed. Publication takes a directory lock, `.scrippo-install.lock`. Validation finishes before anything is published, and a failed install deletes only what it created. A failed update restores the previous version. `uninstall` removes an entry's public file; when a source's last entry goes, its snapshot goes too. Files made with `bloat new` are not installs, so `uninstall` leaves them alone.

## Installs from earlier versions

`list`, `info`, `update`, and `uninstall` work with the previous install store, including older packages published as compiled `<name>.bash` files and scripts linked into `~/.scrippo/scripts` or the directory you installed from. Updating to a newer version creates a bundle in `.bloat/installs/` and publishes a `<name>.scrippo` link in the original destination. Reinstall files from the older `.scrippo-installed/` layout.

## Install hooks

An installable file can run its own logic while it is installed, with `@hook pre-install` and `@hook post-install`. See [Hooks](/hooks).

```scrippo
@info
  --name greet --version 1.0.0

@hook pre-install
  -> "preparing"

@hook post-install
  -> "finished"
```

`pre-install` runs before anything is published. `post-install` runs after the public files exist. For each selected entry, in sorted path order, `bloat` runs that file's hooks in the order written. Each hook runs as a small script made from the file's top-level `@import` lines plus the hook body, with the bundled source root as the working directory and `_SCRIPPO_FILE` set to the entry. Commands, variables, and functions in the file are not available to the hook. Hooks run on updates too.

A failing hook fails the install. A `pre-install` failure happens before publication. A `post-install` failure rolls the publication back. The hooks are not part of the compiled output.
