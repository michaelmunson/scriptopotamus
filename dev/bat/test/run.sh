#!/usr/bin/env bash
set -euo pipefail

script_dir=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
bat_root=$(CDPATH= cd -- "$script_dir/.." && pwd)
repo_root=$(CDPATH= cd -- "$bat_root/../.." && pwd)
syntax_file="$bat_root/syntaxes/Scriptopotamus.sublime-syntax"

bat_bin=${BAT_BIN:-}
if [[ -z $bat_bin ]]; then
  if command -v bat >/dev/null 2>&1; then
    bat_bin=bat
  elif command -v batcat >/dev/null 2>&1; then
    bat_bin=batcat
  else
    printf 'FAIL: neither bat nor batcat was found in PATH\n' >&2
    exit 1
  fi
fi

tmp_dir=$(mktemp -d "${TMPDIR:-/tmp}/scrippo-bat-test.XXXXXXXX")
trap 'rm -rf -- "$tmp_dir"' EXIT

export BAT_CONFIG_DIR="$tmp_dir/config"
export BAT_CACHE_PATH="$tmp_dir/cache"
mkdir -p "$BAT_CONFIG_DIR/syntaxes" "$BAT_CACHE_PATH"
ln -sfn "$syntax_file" "$BAT_CONFIG_DIR/syntaxes/Scriptopotamus.sublime-syntax"

total=0
failures=0

check() {
  local name=$1
  shift
  total=$((total + 1))
  if ! "$@"; then
    failures=$((failures + 1))
    printf 'FAIL %s\n' "$name" >&2
  fi
}

has_ansi() {
  local text=$1
  [[ $text == *$'\x1b['* ]]
}

# Build the isolated syntax cache.
cache_out=$("$bat_bin" cache --build 2>&1) || {
  printf 'FAIL cache build:\n%s\n' "$cache_out" >&2
  exit 1
}

# 1. Language registration.
langs=$("$bat_bin" --list-languages)
check "registers Scriptopotamus language and extensions" grep -q '^Scriptopotamus:scrippo,scriptopotamus$' <<< "$langs"

# 2. Extension detection (.scrippo and .scriptopotamus).
cat > "$tmp_dir/sample.scrippo" <<'EOF'
#!/usr/bin/env scrippo
@import scrippo/*
@import "./x.scrippo" --as .demo
@info
  --name sample
  --description "Demo (script)"
@define type mode<{fast slow}="fast">
@define interface thing(
  name<str>
)
  .speak([--loud])
    -> "..."
@inherit thing
.greet(
  [--dir<str>="x y"] #? Output dir
  [-s / --style<mode>]
  *rest
)
  PI<const float>=3.14
  if $loud && -f $dir
    -> "HELLO $name ${HOME} $(whoami) $--loud"
  else
    -> 'plain'
  for i in $rest
    echo $i
  case $style in
    fast | "super fast") -> 1 ;;
    *) -> 2 ;;
  @hook exit
    echo hi
  fi
EOF

cp "$tmp_dir/sample.scrippo" "$tmp_dir/sample.scriptopotamus"

out_scrippo=$("$bat_bin" --color=always --style=plain --theme=ansi "$tmp_dir/sample.scrippo")
out_scriptopotamus=$("$bat_bin" --color=always --style=plain --theme=ansi "$tmp_dir/sample.scriptopotamus")
check "highlights .scrippo files" has_ansi "$out_scrippo"
check "highlights .scriptopotamus files" has_ansi "$out_scriptopotamus"
check ".scrippo and .scriptopotamus highlight identically" test "$out_scrippo" = "$out_scriptopotamus"

# 3. Shebang detection on extensionless files.
printf '#!/usr/bin/env scrippo\nPI<const float>=3.14\n.run() -> "ok"\n' > "$tmp_dir/shebang_scrippo"
printf '#! /usr/bin/env scriptopotamus\nPI<const float>=3.14\n.run() -> "ok"\n' > "$tmp_dir/shebang_full"
out_sb1=$("$bat_bin" --color=always --style=plain --theme=ansi "$tmp_dir/shebang_scrippo")
out_sb2=$("$bat_bin" --color=always --style=plain --theme=ansi "$tmp_dir/shebang_full")
check "detects #!/usr/bin/env scrippo shebang" has_ansi "$out_sb1"
check "detects #! /usr/bin/env scriptopotamus shebang" has_ansi "$out_sb2"

# 4. Explicit -l language flag on stdin.
out_stdin=$(printf '.hello([--dir<str>="x y"])\n  -> "$dir"\n' | "$bat_bin" --color=always --style=plain --theme=ansi -l scrippo)
check "supports -l scrippo on stdin" has_ansi "$out_stdin"

# 5. Distinct token highlighting checks (compared against plain text).
highlight_line() {
  printf '%s\n' "$1" | "$bat_bin" --color=always --style=plain --theme="Monokai Extended" -l scrippo
}

check_colored() {
  local name=$1
  local line=$2
  local rendered
  rendered=$(highlight_line "$line")
  check "$name" has_ansi "$rendered"
}

check_colored "highlights #? doc comments" '#? command documentation'
check_colored "highlights @import --as" '@import "./tools.scrippo" --as .tools'
check_colored "highlights @import --no-exec" '@import "./tools.scrippo" --no-exec'
check_colored "highlights @define type" '@define type opts<{go stop}=stop>'
check_colored "highlights @define interface" '@define interface thing(name<str>)'
check_colored "highlights @inherit" '@inherit thing'
check_colored "highlights @hook exit" '@hook exit'
check_colored "highlights command and quoted spaced default" '.c([--dir<str>="x y"])'
check_colored "highlights typed declaration" 'PI<const float>=3.14'
check_colored "highlights echo arrow and interpolation" '  -> "hi $USER $(whoami) $--opt"'
check_colored "highlights case arm" '  hello | "a b") -> 1 ;;'
check_colored "highlights extglob case arm" '  @(x|y)*)'
check_colored "highlights illegal block closer" 'fi'

# Verify quoted default string gets string color rather than parameter color.
spaced_rendered=$(highlight_line '.c([--dir<str>="x y"])')
plain_rendered=$(highlight_line 'echo "x y"')
# Extract the ANSI color prefix immediately before `x y` in both lines.
ansi_before() {
  printf '%s' "$1" | sed -n 's/.*\(\x1b\[[0-9;]*m\)x y.*/\1/p'
}
color_default=$(ansi_before "$spaced_rendered")
color_string=$(ansi_before "$plain_rendered")
check "parameter default string uses string highlight color" test -n "$color_default" -a "$color_default" = "$color_string"

# Verify @hook exit does NOT highlight `exit` as a flow keyword.
hook_rendered=$(highlight_line '@hook exit')
flow_rendered=$(highlight_line 'exit')
color_hook_exit=$(printf '%s' "$hook_rendered" | sed -n 's/.*\(\x1b\[[0-9;]*m\)exit.*/\1/p')
color_flow_exit=$(printf '%s' "$flow_rendered" | sed -n 's/.*\(\x1b\[[0-9;]*m\)exit.*/\1/p')
check "@hook exit highlights exit distinctly from flow keyword" test -n "$color_hook_exit" -a "$color_hook_exit" != "$color_flow_exit"

# 6. Highlight the full language tour example cleanly.
tour_file="$repo_root/docs/examples/tour.scrippo"
if [[ -f $tour_file ]]; then
  tour_out=$("$bat_bin" --color=always --style=plain --theme="Monokai Extended" "$tour_file")
  check "highlights docs/examples/tour.scrippo" has_ansi "$tour_out"
fi

printf '%d checks, %d failed\n' "$total" "$failures" >&2
[[ $failures -eq 0 ]]
