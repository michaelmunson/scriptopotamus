local M = {}

M.BUILTINS = {
  throw = {
    signature = 'throw(code<int> msg...)',
    description = 'Exits with `code`, printing `msg` as a red error message. From `@import scrippo/io`.',
    snippet = 'throw ${1:1} "${2:message}"',
    flags = {},
    pkg = 'io',
  },
  prt = {
    signature = 'prt(\n  msg...\n  [-s / --style<str>...]\n  [-j / --join<str>]\n  [-n]\n)',
    description = 'Echo with style. Each `-s` styles only the message that follows it. Messages are joined by a space, or by `-j`. From `@import scrippo/io`.',
    snippet = 'prt "${1:message}"',
    flags = { '-s', '--style', '-j', '--join', '-n' },
    pkg = 'io',
  },
  input = {
    signature = 'input(\n  prompt\n  -v<str>\n  [\n    --select<str>...\n    [--multi]\n  ] | [\n    --confirm\n  ]\n)',
    description = 'Styled prompt for text, an arrow-key selection (`--multi` for checkboxes), or a y/n confirmation. Stores the answer in `-v`. From `@import scrippo/io`.',
    snippet = 'input "${1:prompt}" -v ${2:answer}',
    flags = { '-v', '--select', '--multi', '--confirm' },
    pkg = 'io',
  },
  list = {
    signature = 'list(\n  array<list>\n  [--join<str>]\n  [--length]\n)',
    description = 'Prints a list, joins it with `--join`, or prints its length. From `@import scrippo/types`.',
    snippet = 'list $${1:array}',
    flags = { '--join', '--length' },
    pkg = 'types',
  },
  dict = {
    signature = 'dict(\n  dict<dict>\n  [--keys]\n  [--values]\n  [--length]\n)',
    description = 'Prints a dict, or its keys, values, or length. From `@import scrippo/types`.',
    snippet = 'dict $${1:dict}',
    flags = { '--keys', '--values', '--length' },
    pkg = 'types',
  },
  str = {
    signature = 'str(\n  string<str>\n  [--length]\n  [--split<str>]\n)',
    description = 'Prints a string, its length, or the parts from splitting on `--split`. From `@import scrippo/types`.',
    snippet = 'str "${1:text}"',
    flags = { '--length', '--split' },
    pkg = 'types',
  },
  here = {
    signature = 'here(\n  [--file]\n  [--rel]\n)',
    description = 'Script directory, or script path with `--file`. With `--rel`, the result is relative to the calling directory. From `@import scrippo/path`.',
    snippet = 'here',
    flags = { '--file', '--rel' },
    pkg = 'path',
  },
  config = {
    signature = 'config(\n  field...\n  [\n    --init<str>\n    [--force]\n    [-f / --default<str>...]\n  ]\n  [--interactive]\n  [\n    --assign<str>...\n  ]\n)',
    description = 'Reads and writes a JSON config file with `jq`. `config key` prints a value, `config key=value ...` sets values, `--init <id|path>` selects the file (an id writes `configs/<id>.config.json` in the `.scrippo` that belongs to the script, wherever it is run from; `-f key value` pairs after it set fields only when they are missing), `--interactive` edits the config through a menu, and `--assign key:VAR` stores a value in a variable. From `@import config`.',
    snippet = 'config ${1:key}',
    flags = { '--init', '--force', '-f', '--default', '--interactive', '--assign' },
    pkg = 'config',
  },
  inherit = {
    signature = '@inherit\n@inherit <interface>',
    description = 'Inside a parameter list, `@inherit` copies the parameters of the parent command or function. On its own line above a function or command, `@inherit <interface>` applies a `@define interface`: parameters add up, interface first; nested functions and commands merge by name; any other statement in the definition replaces the interface\'s statements.',
    macro = true,
    snippet = 'inherit',
  },
  define = {
    signature = '@define type name<type[=default]>\n@define interface name(params...)\n  body',
    description = 'Name a custom type, or an interface that functions and commands apply with `@inherit name`. Top level only. Definitions are visible in the whole file and in files that import its source; they emit no runtime code. Compiled bash exports none.',
    macro = true,
    snippet = 'define ${1|type,interface|} ${2:name}',
  },
  usage = {
    signature = '@usage [code<int=1>] [--no-exit]',
    description = 'Print usage for the current scope, including #? documentation. Exit with code unless --no-exit is given.',
    macro = true,
    snippet = 'usage ${1:0}',
  },
  import = {
    signature = '@import path [--as .command|function] [--no-exec]',
    description = 'Inlines another scrippo or bash file, or a standard library (`scrippo/*`, `scrippo/io`, `scrippo/types`, `scrippo/path`, `scrippo/config`). Relative paths and globs resolve from the importing file. Each file is imported once per scope. Bloat bundles source files reached through @import when it installs an entry. A bare name finds `<name>.scrippo` in the project `.scrippo/lib` (see `bloat init`), then `~/.scrippo/lib` and `~/.scrippo/scripts`. An unscoped import binds an imported root command `.()` as a function named after the file. Use `--as .command` or `--as function` to wrap the imported file, and `--no-exec` to skip top-level executable statements.',
    macro = true,
    snippet = 'import ${1:scrippo/*}',
    flags = { '--as', '--no-exec' },
  },
  info = {
    signature = '@info\n  --name <name>\n  --version <version>\n  --description <text>\n  --autoload enable|disable',
    description = 'File metadata at the top, after shebang and comments. All values are literals. Installable entries require a name matching the filename and a version matching the stable Git tag. Autoload defaults to enable; disable omits shell aliases. Options form an indented block; parentheses and inline arguments are rejected. Emits no runtime code.',
    macro = true,
    snippet = 'info\n  --name ${1:name}\n  --version ${2:1.0.0}\n  --description "${3:description}"',
    flags = { '--name', '--description', '--version', '--author', '--license', '--repository', '--autoload' },
  },
}

M.KEYWORDS = {
  ['if'] = 'Runs the indented block when the condition holds. Blocks are closed by indentation, so there is no `then` or `fi`.',
  elif = 'Alternative branch of an `if`, at the same indentation as the `if`.',
  ['else'] = 'Fallback branch of an `if`. Must be alone on its line.',
  ['for'] = '`for <name> in <items>` runs the indented block once per item. A single `$list` item iterates over the whole list.',
  ['while'] = 'Runs the indented block while the condition holds.',
  case = '`case <value>` matches the value against the indented `pattern)` arms. `in` and `;;` are optional. There is no `esac`.',
}

M.KEYWORD_ORDER = { 'if', 'elif', 'else', 'for', 'while', 'case' }

M.KEYWORD_SNIPPETS = {
  ['if'] = 'if ${1:condition}\n\t$0',
  elif = 'elif ${1:condition}\n\t$0',
  ['else'] = 'else\n\t$0',
  ['for'] = 'for ${1:item} in ${2:items}\n\t$0',
  ['while'] = 'while ${1:condition}\n\t$0',
  case = 'case ${1:value}\n\t${2:pattern})\n\t\t$0',
}

M.TYPES = {
  int = 'Integer. Assignments are checked against `^-?[0-9]+$`. `integer` is an alias. Literals: `<int {1 2 3}>`.',
  float = 'Floating point number. Assignments are checked against `^-?[0-9]*\\.?[0-9]+$`. Arithmetic uses `bc`.',
  str = 'String. The default type for function arguments. `string` is an alias. Literals: `<str {a b c}>`, or `<{a b c}>` for short.',
  bool = '`true` or `false`. The default type for function options. `boolean` is an alias.',
  list = 'Indexed array, e.g. `nums<list>=(1 2 3)`. `array` is an alias.',
  dict = 'Associative array, e.g. `ages<dict>=(a=1 b=2)`.',
  any = 'Any value. `<const>` with no other type is `<const any>`.',
  const = '`<const T>` is read-only. Reassigning it is a compile error. `<const>` alone means `<const any>`.',
}

M.TYPE_NAMES = { 'int', 'float', 'str', 'bool', 'list', 'dict', 'any' }

M.PACKAGES = {
  { path = 'scrippo/*', detail = 'io, types, path, config', description = 'All built-in standard library modules (io, types, path, and config).' },
  { path = 'scrippo/io', detail = 'throw, prt, input', description = 'Styled printing, prompts, and throw.' },
  { path = 'scrippo/types', detail = 'list, dict, str', description = 'List, dict, and string helpers.' },
  { path = 'scrippo/path', detail = 'here', description = 'The running script directory or file.' },
  { path = 'config', detail = 'config', description = 'Read and write a JSON config file.' },
}

M.PACKAGE_MODULES = {
  ['scrippo/*'] = { 'io', 'types', 'path', 'config' },
  ['scrippo/io'] = { 'io' },
  ['scrippo/types'] = { 'types' },
  ['scrippo/path'] = { 'path' },
  ['config'] = { 'config' },
  ['scrippo/config'] = { 'config' },
}

--- Path argument of an `@import` line (first word, quotes removed).
function M.import_path(raw)
  local word = raw:gsub('#.*$', ''):match('^%s*(%S+)') or ''
  local quoted = word:match('^"(.*)"$') or word:match("^'(.*)'$")
  if quoted then
    return quoted
  end
  return (word:gsub('^["\']', ''):gsub('["\']$', ''))
end

function M.modules_for_import(raw)
  return M.PACKAGE_MODULES[M.import_path(raw)] or {}
end

return M
