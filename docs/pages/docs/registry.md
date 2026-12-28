---
title: Registry
description: How bare names resolve, how to point bloat at another registry, and how to add to one.
---

A registry is what `bloat install shell` searches. It is a Git repository, or a plain directory, of `.scrippo` files that declare [`@info`](/metadata). The default registry is <https://github.com/michaelmunson/bloat-registry>.

## Use a registry

A bare name (letters, digits, `_`, `-`) or slash-separated relative path (`llm/shellm`) is looked up in the configured registry at its exact path:

```bash
bloat install shell              # installs shell/shell.scrippo
bloat install llm/shellm         # installs llm/shellm.scrippo
bloat install tropolab --as tropo
bloat info llm/shellm            # what the registry has, before installing
bloat install -g llm
```

If a directory with the same name exists in the current directory, `bloat` asks you to write `./name` when you mean the directory.

## Change the registry

```bash
bloat configure                                   # print settings
bloat configure registry=https://example.com/my-registry.git
bloat configure registry=/path/to/a/directory
```

Settings live in `~/.scrippo/bloat.config` (`$SCRIPPO_HOME/bloat.config`), or at `BLOAT_CONFIG`. If neither is set up, bloat reads the previous settings and carries them over the next time you save with `bloat configure`. The registry an entry was installed from is recorded in its manifest, so `update` keeps using it even after you change the setting.

## Layout

Entries are resolved by exact path; `bloat` does not recursively search the registry:

- `bloat install <name>` looks for top-level directory `<name>/` and installs `<name>/<name>.scrippo`.
- To install another script in that directory, specify its path, e.g. `bloat install llm/shellm` for `llm/shellm.scrippo`.
- Directories may be nested (`a/b` resolves `a/b.scrippo` or `a/b/b.scrippo`; `a/b/c` resolves `a/b/c.scrippo` or `a/b/c/c.scrippo`), but the exact path must be specified.

A file is an entry only if it has `@info` with `--name` and `--version`. A registry file without `@info` cannot be installed, and the `--name` must match the file stem. Hidden files and directories are skipped.

Bloat includes the registry files reached through `@import` in the entry's bundle. Use a path relative to the importing file for entries in arbitrary directories. For example, `@import ../llm/llm.scrippo` reaches a sibling directory. A bare `@import llm` can also find `llm/llm.scrippo` under the registry root.

## Versions

Registries are not tagged. An entry's version is its `@info --version` on the default branch, and `bloat update` installs it when that version is higher than the installed one. A local registry that is a Git repository serves only committed content.

## Add your own entry

1. Write the file with `@info`:

   ```scrippo
   @info
     --name is-even
     --version 1.0.0
     --description "Checks whether an integer is even"
   ```

2. Place it in the registry, for example `is-even/is-even.scrippo`.
3. Commit and push to the default branch.
4. Others run `bloat install is-even`.

To ship a change, raise `--version` in the same commit.

A Git repository of your own, with tags, works without any registry: `bloat install https://github.com/you/helpers.git`. See [Publishing](/publishing).
