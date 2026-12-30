---
title: Installation
description: Build scrippo and install the compiler and its wrapper.
---

`scrippo` is two programs that sit side by side. `scrippo` is a bash wrapper compiled from [`cli/scrippo.scrippo`](https://github.com/michaelmunson/scriptopotamus/blob/main/cli/scrippo.scrippo). It checks arguments, prints usage, and completes itself. `scrippo-core` is the Rust binary that parses, compiles, and emits shell hooks and completions. The wrapper execs the core binary next to it.

## Install with curl

```bash
curl -fsSL https://raw.githubusercontent.com/michaelmunson/scriptopotamus/main/install.sh | bash
```

The installer builds from `main` using Git, Make, and a Rust toolchain with a native linker. It installs `scrippo`, `scrippo-core`, and the `scriptopotamus` symlink in `~/.local/bin`. To choose another destination, pass `INSTALL_DIR` to Bash. Add that directory to `PATH` if your shell does not already search it.

## Build

From a clone of the repository:

```bash
make build
cargo test
```

`make build` runs `cargo build`, then compiles `cli/scrippo.scrippo` to `target/debug/scrippo`. A release build is:

```bash
make build-release
```

That writes `target/release/scrippo` and `target/release/scrippo-core`.

## Install onto PATH

```bash
make install
```

This copies both binaries to `~/.local/bin` and links `scriptopotamus` to `scrippo` (override with `INSTALL_DIR`). To install system-wide into `/usr/local/bin`:

```bash
make sudo-install
```

After that, `scrippo`, `scriptopotamus`, and `scrippo-core` are the same installation. The wrapper looks for `scrippo-core` in its own directory. Set `SCRIPPO_CORE` to point at a different core binary.

## Check the install

```bash
scrippo --help
scrippo -V
```

`--help` prints the wrapper usage and exits 0. `-V` / `--version` asks the core binary for its version.

Editor and terminal tooling is optional and documented on [Editors](/editors): `make build-extension` for VS Code, `make install-nvim` for Neovim, and `make install-bat` for `bat`.

## Install bloat

Creating, installing, and updating files is done by `bloat`, which is built and installed separately. See [bloat](/bloat#get-it).

Next: [Getting started](/getting-started).
