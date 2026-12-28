---
title: bloat
description: The package manager for scrippo. Create, edit, install, update, list, and remove files.
---

`scrippo` compiles and runs scripts. `bloat` is the separate command that manages [files](/files): it creates, edits, and deletes your own, and installs, updates, lists, and removes shared ones. It replaces the old `scrippo -n`, `-i`, `-ls`, and `-rm`, which no longer exist.

```bash
bloat init                       # create .scrippo in this directory
bloat new greet                  # start a file
bloat edit greet                 # open it again
bloat delete greet               # remove it, after asking
bloat install shell              # from the registry (shell/shell.scrippo)
bloat install llm/shellm         # another script inside the llm/ directory
bloat install tropolab --as tropo # install under a different local name
bloat install -g llm             # into ~/.scrippo
bloat install https://github.com/owner/helpers.git
bloat install ./helpers          # a plain directory
bloat update                     # everything installed here
bloat list
bloat info shell
bloat uninstall shell
bloat configure registry=<url>
bloat --help
bloat --version
```

## Get it

```bash
curl -fsSL https://raw.githubusercontent.com/michaelmunson/bloat/main/install.sh | bash
```

The installer needs Git, Make, and a Rust toolchain with a native linker. It builds the Scriptopotamus compiler for use during the build, then installs `bloat` and `bloat-core` in `~/.local/bin`. Pass `INSTALL_DIR` to Bash to choose another destination. Add that directory to `PATH` if needed.

`bloat` is built the same way as `scrippo`. The build compiles `cli/bloat.scrippo` to a Bash wrapper. The wrapper checks arguments, prints usage, and execs `bloat-core`, the Rust binary that does the work. The two sit side by side.

From a clone of [`bloat`](https://github.com/michaelmunson/bloat), next to a clone of `scriptopotamus` (the wrapper is compiled by `scrippo-core`, and the core links the compiler as a library):

```bash
make build         # cargo build, then compile the wrapper to target/debug/bloat
make test
make install       # bloat and bloat-core into ~/.local/bin (override with INSTALL_DIR)
```

Set `BLOAT_CORE` to run a different core binary. `bloat install` needs Bash to validate the compiled entry. Git sources also need Git.

## Commands

| Command | Result |
| --- | --- |
| `init` | Create `.scrippo` in the current directory. Safe to repeat. It creates an environment here even if a parent already has one. |
| `new <name> [-g]` | Create `.scrippo/lib/<name>.scrippo` (`-g`: `~/.scrippo/lib`) and open it. |
| `edit <name> [-g]` | Open a file you wrote. |
| `delete <name> [-g]` | Delete a file you wrote, after asking. |
| `install <name>... [-g] [--tag VERSION] [--as ALIAS]` | Install files from registry paths, repositories, or directories (`--as` renames a single install). |
| `update [<name>...] [-g]` | Upgrade one or more installs, `scrippo`, or everything in the scope. |
| `uninstall <name>... [-g]` | Remove one or more installed files. |
| `list [-g]` | List what is installed, with versions and origins. |
| `info <name> [-g]` | Show an installed entry's metadata, or the registry's entry when it is not installed. |
| `configure [<key>=<value>]` | Print settings, or set them: `registry`, `editor`. |
| `-V` / `--version` | Print the version. |

Every command takes `--help`.

## Scopes

`-g` / `--global` works on `~/.scrippo` (or `SCRIPPO_HOME`), where files are in `lib/`. Without it the scope is the project: `new` and `install` write to the nearest initialized project's `.scrippo/lib`. The global directory never counts as a project, so run `bloat init` in the project root first. Running `install`, `update`, or `uninstall` directly from your home directory (`$HOME`) is automatically treated as global.

`update`, `uninstall`, `list`, and `info` look only in the scope you name. See [Project layout](/layout) for how `scrippo` finds files afterwards.

## Your own files

`new` writes a starter file and opens it in your editor. It starts with an `@info` block, so it can be installed as it is: the name is the file name and the version is `0.1.0`. See [Files](/files#create-one) for its contents. Edit the description, and raise the version when you publish a change.

Names start with a letter or `_` and then use letters, digits, `_`, or `-`. An existing file is never overwritten or opened. With `-g`, a file of that name in the older `~/.scrippo/scripts` also counts as existing. If the editor cannot launch or exits with an error, you get an error and the new file is kept.

`edit` and `delete` work on `<name>.scrippo`: without `-g`, in the project's `.scrippo/lib` and the current directory; with it, in `~/.scrippo/lib` and `~/.scrippo/scripts`. When two files share the name, `edit` asks which one and `delete` asks about each. `delete` only removes a file you answer `y` or `yes` to. Installed files are refused; use `update` and `uninstall` for those.

### Editor

`new` and `edit` use the first of:

1. `bloat configure editor=<command>`, for example `editor=nvim` or `editor='code --wait'` (`editor=` unsets it).
2. The [`editor` setting of `scrippo`](/configuration#editor).
3. `nvim`, then `$VISUAL`, `$EDITOR`, `vim`, `vi`, and `nano`.

The file path is appended to the command. An editor found in step 3 is only opened from an interactive terminal; otherwise `new` just creates the file.

To share a file, [publish it](/publishing); the `@info` block is described on [Metadata](/metadata).

## A typical workflow

Write a helper library and use it from a project:

```bash
cd myproject
bloat init
bloat new strings                # edit .scrippo/lib/strings.scrippo
```

```scrippo
@import strings
```

Use something somebody else published:

```bash
bloat install shell              # a registry name
bloat install -g llm             # available as `scrippo llm` everywhere
bloat update                     # later, pick up new versions
```

Share your own: put the files in a Git repository with `@info`, tag a version, and others run `bloat install <url>`; or add them to a [registry](/registry) so a bare name works. See [Publishing](/publishing).

## Environment

| Variable | Effect |
| --- | --- |
| `SCRIPPO_HOME` | Replaces `~/.scrippo` for the global scope and the config path. |
| `BLOAT_CONFIG` | Exact path of the `bloat` config file. |
| `BLOAT_CORE` | Core binary the wrapper execs. |
| `SCRIPPO_CONFIG` | `scrippo`'s config file, whose `editor` is the fallback for `new` and `edit`. |

## Next

- [Installing](/installing): sources, versions, and exactly what is written to disk.
- [Registry](/registry): bare names, and how to run or publish to one.
- [Publishing](/publishing): lay out a repository so it can be installed.
