'use strict';

const BUILTINS = {
  shell: {
    signature: 'shell(text)',
    description: 'Queue text at the calling shell prompt for editing and execution in that shell, with history. Requires scrippo-core --init shell integration. From @import shell.',
    snippet: 'shell "${1:text}"',
    flags: [],
    pkg: 'shell',
  },
  throw: {
    signature: 'throw(code<int> msg...)',
    description: 'Exits with `code`, printing `msg` as a red error message. From `@import scrippo/io`.',
    snippet: 'throw ${1:1} "${2:message}"',
    flags: [],
    pkg: 'io',
  },
  prt: {
    signature: 'prt(\n  msg...\n  [-s / --style<str>...]\n  [-j / --join<str>]\n  [-n]\n)',
    description: 'Echo with style. Each `-s` styles only the message that follows it. Messages are joined by a space, or by `-j`. From `@import scrippo/io`.',
    snippet: 'prt "${1:message}"',
    flags: ['-s', '--style', '-j', '--join', '-n'],
    pkg: 'io',
  },
  input: {
    signature: 'input(\n  prompt\n  -v<str>\n  [\n    --select<str>...\n    [--multi]\n  ] | [\n    --confirm\n  ]\n)',
    description: 'Styled prompt for text, an arrow-key selection (`--multi` for checkboxes), or a y/n confirmation. Stores the answer in `-v`. From `@import scrippo/io`.',
    snippet: 'input "${1:prompt}" -v ${2:answer}',
    flags: ['-v', '--select', '--multi', '--confirm'],
    pkg: 'io',
  },
  list: {
    signature: 'list(\n  array<ref list>\n  [item]\n  [--join<str>]\n  [--length]\n  [--reverse]\n  [--contains]\n)',
    description: 'Prints the list named by the argument, joins it with `--join`, prints its length, prints it reversed, or prints `true` when `[item]` equals an element. Pass the variable name. From `@import scrippo/types`.',
    snippet: 'list ${1:array}',
    flags: ['--join', '--length', '--reverse', '--contains'],
    pkg: 'types',
  },
  dict: {
    signature: 'dict(\n  dict<ref dict>\n  [key]\n  [--keys]\n  [--values]\n  [--length]\n  [--contains]\n)',
    description: 'Prints the dict named by the argument, or its keys, values, or length, or `true` when `[key]` is a key. Pass the variable name. From `@import scrippo/types`.',
    snippet: 'dict ${1:dict}',
    flags: ['--keys', '--values', '--length', '--contains'],
    pkg: 'types',
  },
  str: {
    signature: 'str(\n  string<ref str>\n  [text]\n  [--length]\n  [--split]\n  [--reverse]\n  [--contains]\n)',
    description: 'Prints the string named by the argument, its length, its reverse, `true` when `[text]` occurs in it, or the parts from `--split` on `[text]`. Pass the variable name. From `@import scrippo/types`.',
    snippet: 'str ${1:text}',
    flags: ['--length', '--split', '--reverse', '--contains'],
    pkg: 'types',
  },
  here: {
    signature: 'here(\n  [--file]\n  [--rel]\n)',
    description: 'Script directory, or script path with `--file`. With `--rel`, the result is relative to the calling directory. From `@import scrippo/path`.',
    snippet: 'here',
    flags: ['--file', '--rel'],
    pkg: 'path',
  },
  config: {
    signature: 'config(\n  field...\n  [\n    --init<str>\n    [--force]\n    [-f / --default<str>...]\n  ]\n  [--interactive]\n  [\n    --assign<str>...\n  ]\n)',
    description: 'Reads and writes a JSON config file with `jq`. `config key` prints a value, `config key=value ...` sets values (dotted keys nest), `--init <id|path>` selects the file (an id writes `configs/<id>.config.json` in the `.scrippo` that belongs to the script, wherever it is run from; `--force` resets it; `-f key value` pairs after it set fields only when they are missing), `--interactive` edits the config through a menu, and `--assign key:VAR` stores a value in a variable. From `@import config`.',
    snippet: 'config ${1:key}',
    flags: ['--init', '--force', '-f', '--default', '--interactive', '--assign'],
    pkg: 'config',
  },
  inherit: { signature: '@inherit\n@inherit <interface>', description: 'Inside a parameter list, `@inherit` copies the parameters of the parent command or function. On its own line above a function or command, `@inherit <interface>` applies a `@define interface`: parameters add up, interface first; nested functions and commands merge by name; any other statement in the definition replaces the interface\'s statements.', macro: true, snippet: 'inherit' },
  usage: { signature: '@usage [code<int=1>] [--no-exit]', description: 'Print usage for the current scope, including #? documentation. Exit with code unless --no-exit is given.', macro: true, snippet: 'usage ${1:0}' },
  hook: {
    signature: '@hook exec|exit|pre-install|post-install [-a code[=name]]\n  body',
    description: 'Run your logic around command execution. `@hook exec` runs before a command (or, at the top level, before any command). `@hook exit` runs after it, with `code` (the exit status) available through `-a code` or `-a code=name`. Allowed at the top level or directly inside a command. Before hooks run outermost first; exit hooks run innermost first. `@hook pre-install` and `@hook post-install` run while the file is installed with `bloat`, before and after publication; they are top-level only and take no arguments.',
    macro: true,
    snippet: 'hook ${1|exec,exit,pre-install,post-install|}\n  ${2:echo "hook"}',
    flags: ['-a', '--args'],
  },
  import: {
    signature: '@import path [--as .command|function] [--no-exec]',
    description: 'Inlines another scrippo or bash file, or a standard library (`scrippo/*`, `scrippo/io`, `scrippo/types`, `scrippo/path`, or `config`). Relative paths and globs resolve from the importing file. Each file is imported once per scope. Bloat bundles source files reached through @import when it installs an entry. A bare name finds `<name>.scrippo` in the project `.scrippo/lib` (see `bloat init`), then `~/.scrippo/lib` and `~/.scrippo/scripts`. An unscoped import binds an imported root command `.()` as a function named after the file. Use `--as .command` or `--as function` to wrap the imported file, and `--no-exec` to skip top-level executable statements.',
    macro: true,
    snippet: 'import ${1:scrippo/*}',
    flags: [],
  },
  info: {
    signature: '@info\n  --name <name>\n  --version <version>\n  --description <text>\n  --autoload enable|disable',
    description: 'File metadata at the top, after shebang and comments. All values are literals. Installable files require a name matching the filename and a version matching the stable Git tag. Autoload defaults to enable; disable omits shell aliases. Options form an indented block; parentheses and inline arguments are rejected. Emits no runtime code.',
    macro: true,
    snippet: 'info\n  --name ${1:name}\n  --version ${2:1.0.0}\n  --description "${3:description}"',
    flags: ['--name', '--description', '--version', '--author', '--license', '--repository', '--autoload'],
  },
  define: {
    signature: '@define type name<type[=default]>\n@define interface name(params...)\n  body',
    description: 'Name a custom type, or an interface that functions and commands apply with `@inherit name`. Top level only. Definitions are visible in the whole file and in files that import its source; they emit no runtime code. Compiled bash exports none.',
    macro: true,
    snippet: 'define ${1|type,interface|} ${2:name}',
    flags: [],
  },
};

const KEYWORDS = {
  '->': 'Echo the value that follows. `name(args) -> value` defines a one-line function.',
  if: 'Runs the indented block when the condition holds. Blocks are closed by indentation, so there is no `then` or `fi`.',
  elif: 'Alternative branch of an `if`, at the same indentation as the `if`.',
  else: 'Fallback branch of an `if`. Must be alone on its line.',
  for: '`for <name> in <items>` runs the indented block once per item. A single `$list` item iterates over the whole list.',
  while: 'Runs the indented block while the condition holds.',
  case: '`case <value>` matches the value against the indented `pattern)` arms. `in` and `;;` are optional. There is no `esac`.',
};

const TYPES = {
  int: 'Integer. Assignments are checked against `^-?[0-9]+$`. `integer` is an alias. Literals: `<int {1 2 3}>`.',
  integer: 'Alias of `int`.',
  float: 'Floating point number. Assignments are checked against `^-?[0-9]*\\.?[0-9]+$`. Arithmetic uses `bc`.',
  str: 'String. Quoted strings may span lines, preserving newlines and indentation; double quotes interpolate variables and single quotes preserve literal text. The default type for function arguments. `string` is an alias. Literals: `<str {a b c}>`, or `<{a b c}>` for short.',
  string: 'Alias of `str`.',
  bool: '`true` or `false`. The default type for function options. `boolean` is an alias.',
  boolean: 'Alias of `bool`.',
  list: 'Indexed array, e.g. `nums<list>=(1 2 3)`. `array` is an alias. Parenthesized literals may span lines, with whitespace-separated entries and # comments.',
  array: 'Alias of `list`.',
  dict: 'Associative array, e.g. `ages<dict>=(a=1 b=2)`. Parenthesized literals may span lines, with whitespace-separated key=value entries and # comments.',
  any: 'Any value. `<const>` with no other type is `<const any>`. `<ref>` with no other type is `<ref any>`.',
  const: '`<const T>` is read-only. Reassigning it is a compile error. `<const>` alone means `<const any>`.',
  ref: 'Nameref. The value is another variable\'s name, and reads and writes follow that variable. `<ref list>` on a parameter takes the variable name from the caller. `<ref>` alone means `<ref any>`.',
};

const PACKAGES = [
  { path: 'shell', detail: 'shell(text)', description: 'Editable input in the calling shell; requires shell integration.' },
  { path: 'scrippo/*', detail: 'io, types, path, config', description: 'All built-in standard library modules (io, types, path, and config).' },
  { path: 'scrippo/io', detail: 'throw, prt, input', description: 'Styled printing, prompts, and throw.' },
  { path: 'scrippo/types', detail: 'list, dict, str', description: 'List, dict, and string helpers.' },
  { path: 'scrippo/path', detail: 'here', description: 'The running script directory or file.' },
  { path: 'config', detail: 'config', description: 'Read and write a JSON config file.' },
];

const PACKAGE_MODULES = {
  'shell': ['shell'],
  'shell.scrippo': ['shell'],
  'scrippo/*': ['io', 'types', 'path', 'config'],
  'scrippo/io': ['io'],
  'scrippo/types': ['types'],
  'scrippo/path': ['path'],
  'config': ['config'],
  'scrippo/config': ['config'],
};

function importPath(raw) {
  let quote = '';
  let text = '';
  for (const c of raw) {
    if (quote) {
      text += c;
      if (c === quote) quote = '';
    } else if (c === '"' || c === "'") {
      text += c;
      quote = c;
    } else if (c === '#') {
      break;
    } else {
      text += c;
    }
  }
  const word = text.trim().split(/\s+/)[0] || '';
  if ((word.startsWith('"') && word.endsWith('"')) || (word.startsWith("'") && word.endsWith("'"))) return word.slice(1, -1);
  return word;
}

function modulesForImport(raw) {
  return PACKAGE_MODULES[importPath(raw)] || [];
}

module.exports = { BUILTINS, KEYWORDS, TYPES, PACKAGES, importPath, modulesForImport };
