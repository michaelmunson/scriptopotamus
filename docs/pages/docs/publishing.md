---
title: Publishing
description: Lay out a repository so scrippolib can install it, or add it to a registry.
---

Publishing is a Git tag on a repository of `.scrippo` files. There is no build hook on the Git host. [`scrippolib`](/scrippolib) clones the tag and reads `@info`. To make an entry installable by bare name, add it to a [registry](/registry) as well.

## Layout

Put installable files anywhere. Nested directories are fine. Names must be unique within the repository.

```
helpers/
├── is-even.scrippo
├── greet.scrippo
└── support/common.scrippo
```

`support/common.scrippo` has no `@info`, so it is a support file. Importers inside the repository can still `@import` it by relative path. Hidden files and directories (names starting with `.`) are not selected as entries. An entry can run its own `@hook pre-install` and `@hook post-install` blocks. See [Installing](/installing#install-hooks).

## Mark each entry

The first statement is `@info` with a name and a version. The name matches the file stem. The version matches the Git tag you are about to push, without a leading `v`.

```scrippo
@info
  --name is-even
  --version 1.2.0
  --description "Checks whether an integer is even"
  --author "Ada Lovelace"
  --license MIT
  --repository "https://github.com/example/helpers"

is_even(value<int>)
  [[ $((value % 2)) == 0 ]]
```

Full field rules are on [Metadata](/metadata). Add `--autoload disable` to a file that is only meant to be imported.

## Tag and push

```bash
git tag v1.2.0
git push origin HEAD --tags
```

The installer selects the highest stable `MAJOR.MINOR.PATCH` tag, with or without a `v` prefix. Tags that are not exactly that shape, including prereleases, are ignored. Callers can pin a tag with `scrippolib install --tag v1.2.0`.

Every selected entry's `@info --version` must equal that tag. One repository tag is one version for every entry installed from it.

## What callers run

```bash
scrippolib install https://github.com/example/helpers.git
scrippolib install -g https://github.com/example/helpers.git
scrippolib update
```

After an install, `@import is-even` and `scrippo greet` work from the project or from anywhere, depending on `-g`. A `greet.scrippo` in or above the current directory is closer than the installed one.

Entries that import each other should use relative paths, or sit where an installed file looks first (see [Installing](/installing#what-is-installed)). Do not commit symlinks, submodules, or Git worktrees: the installer rejects a repository that has them.

## Publish to a registry

A bare name such as `scrippolib install is-even` comes from a registry, which is not tagged: commit the file with `@info` to the registry's default branch and raise `--version` to ship a change. See [Registry](/registry).
