---
title: Installing
description: Sources, versions, and what scrippolib install writes to disk.
---

This page is the reference for `scrippolib install`, `update`, `uninstall`, `list`, and `info`: what a source is, how versions are chosen, and what ends up on disk. The commands and scopes are introduced on [scrippolib](/scrippolib).

## What `<name>` means

- A bare name such as `shell` is looked up in the configured registry.
- Anything else is a source: a Git URL, a path to a Git checkout, or a plain directory. Use `./helpers` for a directory whose name is also a valid registry name.

With a source, every `.scrippo` file whose `@info` declares `--name` and `--version` is installed. The other files are support files. A registry name installs the entry with that name.

## The registry

A bare name is installed from the configured registry. Layout, configuration, and versions are on [Registry](/registry).

## Git and directory sources

Git sources need Git and Bash. The default tag is the highest stable `MAJOR.MINOR.PATCH` tag, with or without a `v`. Untagged commits and prereleases are ignored; a repository with no stable tag is an error. `--tag` selects an exact tag. `update` moves to the highest tag.

A plain directory (no `.git`) skips Git. With `--tag` omitted, every selected entry must share one `@info` version, which is recorded as the tag. The commit is `local`. The directory is remembered by absolute path so `update` works from anywhere, and updates when the entries' `@info` version rises.

Each entry's version must match the chosen tag, ignoring a leading `v`. Each `@info --name` must match the file stem. Names are unique within a source. What one source installs is one install: its entries update together. Metadata options must be indented below `@info`. Hidden names (starting with `.`) are skipped.

## What is installed

The full source tree is kept, and each entry's `<name>.scrippo` is a relative symlink into it, so relative imports and `here` keep working. On Windows, creating that symlink requires the usual symlink permission. Repository symlinks and Git submodules are rejected.

Installing parses each entry but does not compile or run it. Its imports are resolved when it is run or imported. A bare `@import <name>` in an installed file looks first at what came with it (its own directory, then the source's root, `packages/`, and `.scrippo/lib/`), then in the lib it was installed into, then in the global directories. Install only sources you trust: compiling an installed file can read any file its imports name, and running it runs its code.

## Where the bytes go

```
<destination>/                           # .scrippo/lib, or ~/.scrippo/lib with -g
└── greet.scrippo

<root>/.scrippolib/installs/<id>/content/
├── source/
└── install.json
```

`<root>` is the project's `.scrippo` directory, or `~/.scrippo` with `-g`.

`install.json` records the repository, registry (if any), tag, commit, and each entry's metadata. `<id>` is the entry name for registry installs and the source basename (without `.git`) otherwise.

Existing public files are never overwritten; `install` points you at `update` when the name is already installed. Publication takes a directory lock, `.scrippo-install.lock`. Validation finishes before anything is published, and a failed install deletes only what it created. A failed update restores the previous version. `uninstall` removes an entry's public file; when a source's last entry goes, its snapshot goes too. Files made with `scrippolib new` are not installs, so `uninstall` leaves them alone.

## Installs from earlier versions

Earlier versions installed "packages" and "scripts" separately, under `.scrippolib/packages/` (as compiled `<name>.bash` files) and `.scrippolib/scripts/` (linked into `~/.scrippo/scripts` or the directory you installed from). `list`, `info`, `update`, and `uninstall` still handle them. Updating one moves it to `installs/` and leaves its files where they are, so a compiled `<name>.bash` is replaced by a `<name>.scrippo` link. Installs made with the still older `.scrippo-installed/` layout are not picked up; reinstall them.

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

`pre-install` runs before anything is published. `post-install` runs after the public files exist. For each selected entry, in sorted path order, `scrippolib` runs that file's hooks in the order written. Each hook runs as a small script made from the file's `@import` lines plus the hook body, with the source snapshot as the working directory and `_SCRIPPO_FILE` set to the entry. Commands, variables, and functions in the file are not available to the hook. Hooks run on updates too.

A failing hook fails the install. A `pre-install` failure happens before publication. A `post-install` failure rolls the publication back. The hooks are not part of the compiled output.
