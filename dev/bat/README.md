# Scriptopotamus for bat

Syntax highlighting for `.scrippo` and `.scriptopotamus` files (and files with a `scrippo` / `scriptopotamus` shebang) in [`bat`](https://github.com/sharkdp/bat).

## Install

Symlink the syntax definition into `bat`'s config directory and rebuild the syntax cache:

```bash
make install-bat
```

This symlinks `dev/bat/syntaxes/Scriptopotamus.sublime-syntax` into `$(bat --config-dir)/syntaxes/` (typically `~/.config/bat/syntaxes/`) and runs `bat cache --build`.

To install manually:

```bash
mkdir -p "$(bat --config-dir)/syntaxes"
ln -sfn /path/to/scriptopotamus/dev/bat/syntaxes/Scriptopotamus.sublime-syntax \
  "$(bat --config-dir)/syntaxes/Scriptopotamus.sublime-syntax"
bat cache --build
```

Verify that `bat` recognizes the syntax:

```bash
bat --list-languages | grep -i scriptopotamus
```

## Usage

Files with `.scrippo` or `.scriptopotamus` extensions, or a `#!/usr/bin/env scrippo` / `#!/usr/bin/env scriptopotamus` shebang, are highlighted automatically:

```bash
bat docs/examples/tour.scrippo
```

You can also select the language explicitly when reading from stdin:

```bash
bat -l scrippo < script
```

## Syntax highlighting

`syntaxes/Scriptopotamus.sublime-syntax` mirrors the VS Code TextMate grammar and highlights:

- Shebangs, `#` comments, and `#?` documentation comments
- Strings (`"..."`, `'...'`, `$'...'`), escapes, `$var` / `${var}` / `$arr[key]` / `$--opt` references, and `$( )` / `$(( ))` substitutions
- Typed variable declarations (`const`, `ref`, primitive and collection types, literal sets, custom types, defaults)
- Command (`.cmd()`) and function headers, multi-line parameters, aliases (`-s / --style`), defaults, repeats (`...`), rest (`*rest`), groups (`[...]`), and exclusive sets (`|`)
- Built-in macros (`@import ... --as` / `--no-exec`, `@info`, `@define type`/`interface`, `@inherit`, `@hook`, `@usage`)
- Control flow (`if`/`elif`/`else`, `for ... in`, `while`, `case`, `->`) and illegal Bash block closers (`fi`, `done`, `then`, `do`, `esac`)

## Development

Run the isolated `bat` syntax test suite (uses a temporary `BAT_CONFIG_DIR` and `BAT_CACHE_PATH` so your personal `bat` cache is not modified):

```bash
make test-bat   # bash dev/bat/test/run.sh
```
