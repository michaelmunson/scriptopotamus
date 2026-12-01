---
title: Project layout
description: Where files, commands, and config live on disk.
---

Scrippo looks in the project directory and in a home directory. `SCRIPPO_HOME` replaces `~/.scrippo` everywhere that home directory is used.

## A project

```
project/
├── app.scrippo
├── .scrippo/
│   ├── commands.scrippo
│   ├── lib/
│   │   └── mylib.scrippo
│   └── .scrippolib/
```

| Path | Role |
| --- | --- |
| `.scrippo/lib/<name>.scrippo` | A project file. `@import <name>` finds it first, and `scrippo <name>` runs it. |
| `.scrippo/lib/<name>.bash` | Plain bash that `@import <name>` can include. |
| `.scrippo/commands.scrippo` | Project command tree. Autoload aliases each top-level command. |
| `.scrippo` as a file | Legacy command tree. Same role as `commands.scrippo`. |
| `<name>.scrippo` | A file outside lib. `scrippo <name>` finds the nearest one walking upward. |
| `.scrippo/.scrippolib/` | Snapshots and manifests from `scrippolib`. Created when you install. |

The project root is the nearest ancestor of the current file or directory that contains a `.scrippo` directory. The global directory (`~/.scrippo` or `SCRIPPO_HOME`) never counts as a project. Run `scrippolib init` in your project root to create `.scrippo`. `scrippolib new` and local installs require this environment and create `lib` inside it as needed.

If `.scrippo` is a file, those commands stop and ask you to move that file to `.scrippo/commands.scrippo`. The file form still works as the command entry for autoload and for `scrippo` invoked on that directory.

## The home directory

```
~/.scrippo/
├── config
├── .scrippolib/
├── lib/
│   └── <name>.scrippo
└── scripts/              # older, still searched
    └── <name>.scrippo
```

| Path | Role |
| --- | --- |
| `config` | `autoload`, `autocomplete`, and `alias`. Override the file with `SCRIPPO_CONFIG`. |
| `lib/` | Global files. Used when nothing closer has that name. |
| `scripts/` | Where global files lived before `lib`. Searched after it. |

An older config at `~/.config/scrippo/config` is still read when `SCRIPPO_CONFIG` is unset and `~/.scrippo/config` does not exist yet. New writes go to `~/.scrippo/config`.

## Who wins

- By name, the project lib wins over `~/.scrippo/lib`, which wins over `~/.scrippo/scripts`.
- A `.scrippo` file wins over a `.bash` file with the same stem in the same directory.
- For `scrippo <name>`, a file in the current directory or a parent wins over every lib.
- Autoload aliases: the nearest directory wins when two files or commands share a name. The project lib and then the global directories are added after those, so they fill in names that are still free.

## Installed snapshots

`scrippolib install` stores the source contents under the `.scrippo` directory (`~/.scrippo` for global installs):

```
<.scrippo>/.scrippolib/installs/<id>/content/
├── source/
└── install.json
```

Each public `<name>.scrippo` in `.scrippo/lib` is a relative symlink back into that snapshot. See [Installing](/installing).
