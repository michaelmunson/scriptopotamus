'use strict';

const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const test = require('node:test');
const { analyze } = require('../src/analyzer');

const REPO = path.join(__dirname, '..', '..', '..');

function lint(lines) {
  return analyze(lines.join('\n')).diagnostics.map((d) => ({
    line: d.range.start.line + 1,
    col: d.range.start.character + 1,
    severity: d.severity,
    code: d.code,
    message: d.message,
  }));
}

function codes(lines) {
  return lint(lines).map((d) => `${d.line}:${d.code}`);
}

test('multiline info is metadata and preserves following command analysis', () => {
  const source = '@info\n  --name hello\n  --description "A greeting (with punctuation); # hi" # comment\n  --version 1.2.3\n  --script\n.hello() -> hello\n';
  const analysis = analyze(source);
  assert.deepEqual(analysis.diagnostics, []);
  assert.ok(analysis.symbols.some((symbol) => symbol.name === '.hello'));
  for (const obsolete of ['@info()', '@info(--name hello)', '@info hello 1.2.3', '@info --script']) {
    assert.ok(analyze(obsolete).diagnostics.some((item) => item.code === 'info-syntax'), obsolete);
  }
  assert.ok(analyze('@info\n  --name hello\n    --script').diagnostics.some((item) => item.code === 'info-indent'));
  assert.ok(analyze('@info\n  --description "unterminated').diagnostics.some((item) => item.code === 'info-literal'));
});

test('examples and fixtures have no errors', () => {
  const files = [
    'docs/examples/simple.scrippo',
    'docs/examples/commands.scrippo',
    'docs/examples/imports.scrippo',
    'tests/fixtures/simple.scrippo',
    'tests/fixtures/commands.scrippo',
    'tests/fixtures/control.scrippo',
    'tests/fixtures/imports.scrippo',
    'tests/fixtures/params.scrippo',
    'stdlib/io.scrippo',
    'stdlib/types.scrippo',
    'stdlib/path.scrippo',
  ];
  for (const file of files) {
    const source = fs.readFileSync(path.join(REPO, file), 'utf8');
    const errors = analyze(source).diagnostics.filter((d) => d.severity === 'error');
    assert.deepEqual(errors, [], file);
  }
});

test('simple example is clean', () => {
  const source = fs.readFileSync(path.join(REPO, 'docs', 'examples', 'simple.scrippo'), 'utf8');
  assert.deepEqual(analyze(source).diagnostics, []);
});

test('block closers are errors', () => {
  assert.deepEqual(codes(['if $x', '  echo a', 'fi']), ['3:block-closer']);
  assert.deepEqual(codes(['for i in 1 2', '  echo $i', 'done']), ['3:block-closer']);
});

test('elif and else must line up with their if', () => {
  assert.deepEqual(codes(['if $x', '  echo a', '  else', '  echo b']), ['3:orphan-branch']);
  assert.deepEqual(codes(['else', '  echo b']), ['1:orphan-branch']);
});

test('else must be alone on its line', () => {
  const [d] = lint(['if $x', '  echo a', 'else # note', '  echo b']);
  assert.equal(d.code, 'else-trailing');
  assert.match(d.message, /not even a comment/);
  assert.equal(lint(['if $x', '  echo a', 'else $y', '  echo b'])[0].code, 'else-trailing');
});

test('comments after conditions are flagged', () => {
  assert.deepEqual(codes(['if $x # why', '  echo a']), ['1:trailing-comment']);
  assert.deepEqual(codes(['for i in 1 2 # why', '  echo $i']), ['1:trailing-comment']);
});

test('conditions are required', () => {
  assert.deepEqual(codes(['if', '  echo a']), ['1:missing-condition']);
  assert.deepEqual(codes(['for i', '  echo a']), ['1:bad-for']);
});

test('case arms parse like the compiler', () => {
  assert.deepEqual(codes(['case $str', '\thello) -> "Hi" ;;', '\tworld) -> "Bye" ;;']), []);
  assert.deepEqual(codes(['f(--name<str>)', '  case $--name in', '    a | "b c") echo "$name"', '    @(x|y)z)', '      -> "x"', '      ;;', '    *) ;&']), []);
  assert.deepEqual(codes(['case $x', '  a) echo a', 'esac']), ['3:block-closer']);
  assert.deepEqual(codes(['case $x', '  echo a']), ['2:case-arm']);
  assert.deepEqual(codes(['case $x', '  a)', '    echo a', '  ;;']), ['4:case-arm']);
  assert.deepEqual(codes(['case $x # why', '  a) echo a']), ['1:trailing-comment']);
  assert.deepEqual(codes(['case', '  a) echo a']), ['1:missing-condition']);
  assert.deepEqual(codes(['case $x']), ['1:empty-block']);
  const [d] = lint(['f(--a)', '  case $1', '    x) echo $--b ;;']);
  assert.deepEqual([d.line, d.col, d.code], [3, 13, 'unknown-option-ref']);
});

test('trailing whitespace is flagged because the compiler counts it as indentation', () => {
  const [d] = lint(['if $x   ', '  echo a']);
  assert.equal(d.code, 'trailing-whitespace');
  assert.equal(d.col, 6);
});

test('indentation style and consistency', () => {
  assert.deepEqual(codes(['if $x', '  echo a', 'if $y', '\techo b']), ['4:indent-style']);
  assert.deepEqual(codes(['x=1', '  y=2']), ['2:indentation']);
  assert.deepEqual(codes(['if $x', '    echo a', '  echo b']), ['3:indentation']);
});

test('empty blocks are flagged', () => {
  assert.deepEqual(codes(['if $x', 'echo a']), ['1:empty-block']);
  assert.deepEqual(codes(['f(a)', 'echo a']), ['1:empty-block']);
  assert.deepEqual(codes(['f(a) -> $a']), []);
});

test('unknown and malformed types', () => {
  assert.deepEqual(codes(['x<integer>=1', 'y<string>=a', 'z<array>=(1)', 'w<const>=1', 'v<any>=1', 'r<ref>=n', 's<ref list>=n', 't<const ref str>=n']), []);
  assert.deepEqual(codes(['x<list ref>=n']), ['1:type']);
  assert.deepEqual(codes(['f(items<ref list>...)', '  echo']), ['1:param']);
  assert.deepEqual(codes(['n<ref int>=count']), []);
  assert.deepEqual(codes(['n<ref list>=(a b)']), ['1:type-mismatch']);
  assert.deepEqual(codes(['x<int const>=1']), ['1:type']);
  assert.deepEqual(codes(['x<int str>=1']), ['1:type']);
  assert.deepEqual(codes(['x<list list>']), ['1:type']);
  assert.deepEqual(codes(['x<list int>']), ['1:type']);
  assert.deepEqual(codes(['x<dict int str>=(a=1)']), ['1:type']);
  assert.deepEqual(codes(['x<int (1 2 x)>']), ['1:type']);
  assert.deepEqual(codes(['x<upper>=HI']), ['1:type']);
  assert.deepEqual(codes(['x<dict>=(a=1)', 'y<list>=(1 2)', 'z<const str>=HI', 'n<int {1 2 3}>=2']), []);
});

test('a braced literal set without a kind is a str set', () => {
  assert.deepEqual(codes(['a<{x y}>', 'b<{x y}>=y', 'c<const {x y}>=x', 'f(v<{x y}> [-l<{lo hi}>])', '  -> $v $l']), []);
  assert.deepEqual(codes(['a<{x y}>=z']), ['1:type-mismatch']);
  assert.equal(lint(['a<{x y}>=z'])[0].message, 'a: expected str {x y}, received z');
  assert.deepEqual(codes(['a<(x y)>']), ['1:type']);
});

test('a literal type may hold its default', () => {
  assert.deepEqual(codes(['a<{x y}="x">', 'b<const {x y}=y>', 'c<int {1 2}=2>', 'd<str (x y)=x>']), []);
  assert.deepEqual(codes(['a<{x y}=z>']), ['1:type-mismatch']);
  assert.deepEqual(codes(['b<const {x y}=y>', 'b=x']), ['2:const-reassign']);
  const [d] = lint(['a<{x y}= z>']);
  assert.equal(d.col, 10);
});

test('literal defaults are compared like the compiler does', () => {
  const quoted = '{"two words" x}';
  assert.deepEqual(codes([`f(v<${quoted}="two words">)`, '  echo']), []);
  assert.deepEqual(codes([`a<${quoted}>="two words"`]), []);
  assert.deepEqual(codes(['f([--m<{x y}="">])', '  echo']), []);
  assert.deepEqual(codes(['f(v<{x y}=z>)', '  echo']), ['1:param-default']);
});

test('literal assignments are type checked like the compiler does', () => {
  const [d] = lint(['my_num<int>="asd"']);
  assert.equal(d.code, 'type-mismatch');
  assert.equal(d.message, 'my_num: expected int, received "asd"');
  assert.deepEqual(codes(['n<int>=5', 'n=abc']), ['2:type-mismatch']);
  assert.deepEqual(codes(['c<str (a b c)>=d']), ['1:type-mismatch']);
  assert.deepEqual(codes(['f<float>=$1', 'b<bool>=true', 'n<int>=$a + 1']), []);
});

test('collection values must match collection types', () => {
  assert.deepEqual(codes(['n<int>=(1 2)']), ['1:type-mismatch']);
  assert.deepEqual(codes(['l<list>=(1 two 3)']), []);
  assert.deepEqual(codes(['d<dict>=(1 2)']), ['1:type-mismatch']);
});

test('const variables cannot be reassigned', () => {
  const [d] = lint(['PI<const float>=3.14', 'PI=3']);
  assert.equal(d.code, 'const-reassign');
  assert.match(d.message, /line 1/);
});

test('spaces around = are flagged', () => {
  assert.deepEqual(codes(['x = 5']), ['1:spaced-assignment']);
  assert.deepEqual(codes(['x= 5']), ['1:spaced-assignment']);
  assert.deepEqual(codes(['if $x == 5', '  echo a']), []);
});

test('function parameter syntax errors', () => {
  assert.deepEqual(codes(['f(a [b)', '  echo']), ['1:param']);
  assert.deepEqual(codes(['f(a ])', '  echo']), ['1:param']);
  assert.deepEqual(codes(['f(a | )', '  echo']), ['1:param']);
  assert.deepEqual(codes(['f(9a)', '  echo']), ['1:param']);
  assert.deepEqual(codes(['f(a', '  echo']), ['1:unclosed-paren']);
  assert.deepEqual(codes(['f(a) {', '  echo']), ['1:function-tail']);
  assert.deepEqual(codes(['f(--n<int="x">)', '  echo']), ['1:param-default']);
  assert.deepEqual(codes(['f(a a)', '  echo']), ['1:duplicate-param']);
  assert.deepEqual(codes(['f(rest... last)', '  echo']), ['1:param-order']);
  assert.deepEqual(codes(['f(*rest path)', '  echo']), ['1:param-order']);
  assert.deepEqual(codes(['f(*a *b)', '  echo']), ['1:param']);
  assert.deepEqual(codes(['f([])', '  echo']), ['1:param']);
});

test('multi-line parameters with comments parse like the compiler', () => {
  const source = [
    'f(',
    '  path # the path',
    '  [-s / --style<str>...]...',
    '  [--name<str="mike">]',
    '  [--mode<str {a b}>]',
    ')',
    '  echo $path $--style $--name',
  ];
  assert.deepEqual(codes(source), []);
  const fn = analyze(source.join('\n')).functions[0];
  assert.deepEqual(
    fn.leaves.map((l) => [l.kind, l.name, l.flag, l.datatype.description, l.effectiveOptional, l.repeat, l.array, l.default]),
    [
      ['arg', 'path', null, 'str', false, false, false, null],
      ['opt', 's', '-s', 'str', true, true, true, null],
      ['opt', 'name', '--name', 'str', true, false, false, '"mike"'],
      ['opt', 'mode', '--mode', 'str {a b}', true, false, false, null],
    ],
  );
  assert.deepEqual(fn.leaves[1].flags, ['-s', '--style']);
});

test('option references must match a parameter', () => {
  assert.deepEqual(codes(['f(--a)', '  echo $--b']), ['2:unknown-option-ref']);
  assert.deepEqual(codes(['echo $--a']), ['1:unknown-option-ref']);
  assert.deepEqual(codes(['f(--some-flag)', '  echo $--some-flag', '  g(x)', '    echo $--some-flag']), []);
});

test('*param is an optional catch-all array and accepts unknown options', () => {
  const source = ['f(path [--verbose] [*rest])', '  echo $path'];
  assert.deepEqual(codes(source), []);
  const fn = analyze(source.join('\n')).functions[0];
  assert.deepEqual(
    fn.leaves.map((l) => [l.kind, l.name, l.effectiveOptional, l.array]),
    [
      ['arg', 'path', false, false],
      ['opt', 'verbose', true, false],
      ['rest', 'rest', true, true],
    ],
  );
  assert.deepEqual(codes([...source, 'f file --verbose --other x']), []);
});

test('calls to user functions are checked for unknown options', () => {
  const fn = ['f(--a<int> [--flag])', '  echo $a'];
  assert.deepEqual(codes([...fn, 'f --a 1 --flag']), []);
  assert.deepEqual(codes([...fn, 'f --b 1']), ['3:unknown-option']);
  assert.deepEqual(codes([...fn, 'x=$(f --a 1 --nope)']), ['3:unknown-option']);
  assert.deepEqual(codes([...fn, 'f --a=1']), ['3:unknown-option']);
  assert.deepEqual(codes([...fn, 'echo "f --nope" \'f --nope\'']), []);
  assert.deepEqual(codes([...fn, 'f -- --nope']), []);
  assert.deepEqual(codes(['g()', '  echo', 'g --anything']), []);
});

test('function and command names may contain dashes', () => {
  const source = ['my-fn(--a)', '  echo $a', '.bump-version(v)', '  my-fn --a', '  my-fn --b'];
  assert.deepEqual(codes(source), ['5:unknown-option']);
  assert.deepEqual(analyze(source.join('\n')).functions.map((f) => f.name), ['my-fn', 'bump-version']);
});

test('commands nested in blocks are ignored by the compiler', () => {
  assert.deepEqual(codes(['if $x', '  .sub(a)', '    echo $a']), ['2:nested-command']);
  assert.deepEqual(codes(['.cmd(a)', '  .sub(b)', '    echo $b']), []);
});

test('duplicate functions are flagged', () => {
  assert.deepEqual(codes(['f(a) -> $a', 'f(a) -> $a']), ['2:duplicate-function']);
});

test('unterminated quotes are flagged', () => {
  assert.deepEqual(codes(['echo "hello']), ['1:unterminated-quote']);
  assert.deepEqual(codes(["echo don't"]), ['1:unterminated-quote']);
  assert.deepEqual(codes(["echo don't # it's balanced"]), []);
  assert.deepEqual(codes(['echo "a $(echo "b")"', 'echo hi # don\'t']), []);
  assert.deepEqual(codes(['echo "multi', '  line"']), []);
});

test('symbols outline functions, commands, params, and variables', () => {
  const commands = fs.readFileSync(path.join(REPO, 'docs/examples/commands.scrippo'), 'utf8');
  const { symbols } = analyze(commands);
  const greet = symbols.find((s) => s.name === '.greet');
  assert.equal(greet.kind, 'command');
  assert.deepEqual(greet.children.map((c) => c.name), ['name', '--loud']);
  const math = symbols.find((s) => s.name === '.math');
  assert.deepEqual(math.children.map((c) => c.name), ['.add', '.mul']);
  const simple = analyze(fs.readFileSync(path.join(REPO, 'docs/examples/simple.scrippo'), 'utf8'));
  const pi = simple.symbols.find((s) => s.name === 'PI');
  assert.equal(pi.kind, 'constant');
  assert.equal(pi.detail, '<const float>');
});

test('functionChainAt finds enclosing functions', () => {
  const analysis = analyze(['.a(x)', '  .b(y)', '    echo $y', '  echo $x', 'echo top'].join('\n'));
  assert.deepEqual(analysis.functionChainAt(2).map((f) => f.name), ['b', 'a']);
  assert.deepEqual(analysis.functionChainAt(3).map((f) => f.name), ['a']);
  assert.deepEqual(analysis.functionChainAt(4), []);
});

test('nested command calls resolve paths and highlight segments', () => {
  const source = ['.version()', '  .get()', '    -> 1', '  .bump(v [--dry])', '    -> $v', 'version get', 'version bump --nope x'].join('\n');
  const analysis = analyze(source);
  assert.deepEqual(
    analysis.callSegments.filter((s) => s.line === 5 || s.line === 6).map((s) => [s.line, s.name]),
    [
      [5, 'version'],
      [5, 'get'],
      [6, 'version'],
      [6, 'bump'],
    ],
  );
  assert.equal(analysis.resolveCommandPath(['version', 'get']).node.name, 'get');
  assert.deepEqual(codes(['.version()', '  .bump(v [--dry])', '    -> $v', 'version bump --nope']), ['4:unknown-option']);
});

test('slash aliases and pipe alternatives have separate semantics', () => {
  const result = analyze('.cmd([-ls / --list | -rm/--remove])\n  -> $--list\n');
  assert.deepEqual(result.diagnostics.filter((d) => d.severity === 'error'), []);
  assert.equal(result.functions[0].params[0].params[0].kind, 'exclusive');
  assert.deepEqual(result.functions[0].leaves.map((leaf) => leaf.flags), [['-ls', '--list'], ['-rm', '--remove']]);
});

test('inherit resolves parent params for checking and completion', () => {
  const result = analyze('.path(path [--absolute])\n  .child(@inherit)\n    -> $path $--absolute\n');
  assert.deepEqual(result.diagnostics.filter((d) => d.severity === 'error'), []);
  assert.deepEqual(result.functions[1].leaves.map((leaf) => leaf.name), ['path', 'absolute']);
  assert.ok(analyze('.root(@inherit)\n').diagnostics.some((d) => d.message.includes('requires a parent')));
});

test('multiline values preserve analysis and line numbers', () => {
  const source = 'user<dict>=(name="Ada"\n  year=1815 # note\n)\nitems<list>=(\n  one\n  "two words"\n)\n-> "$user[name]"\n';
  const result = analyze(source);
  assert.deepEqual(result.diagnostics, []);
  assert.deepEqual([...result.variables.keys()], ['user', 'items']);
  assert.ok(analyze('x<list>=(\n a').diagnostics.some((d) => d.code === 'collection' && d.range.start.line === 0));
  assert.deepEqual(analyze('message<str>="Hello\n  world\n# literal text"\n-> "$message"').diagnostics, []);
  assert.ok(analyze('text<str>="first\nlast').diagnostics.some((d) => d.code === 'string' && d.range.start.line === 0));
  assert.ok(analyze('x<dict>=(\n a\n)').diagnostics.some((d) => d.code === 'type-mismatch'));
  const following = analyze('x<list>=(\n a\n)\nfi');
  assert.ok(following.diagnostics.some((d) => d.code === 'block-closer' && d.range.start.line === 3));
});

test('macro definitions are errors and built-in macros still parse', () => {
  for (const source of ['@say_hi()\n  -> "hi"\n', '@say_hi\n  -> "hi"\n']) {
    const diagnostics = analyze(source).diagnostics;
    assert.ok(diagnostics.some((item) => item.code === 'macro-definition' && item.severity === 'error'), source);
  }
  assert.deepEqual(analyze('@import scrippo/*\n').diagnostics, []);
});

test('hooks parse, take a body, and are placed correctly', () => {
  const codes = (source) => analyze(source).diagnostics.filter((d) => d.severity === 'error').map((d) => d.code);
  assert.deepEqual(codes('@hook exec\n  echo hi\n.a() -> a\n'), []);
  assert.deepEqual(codes('.a()\n  @hook exit code=CODE\n    echo $CODE\n  -> a\n'), []);
  assert.deepEqual(codes('.a()\n  @hook exit -a code\n    echo $code\n  -> a\n'), []);
  assert.deepEqual(codes('@hook exec\n'), ['hook-body']);
  assert.deepEqual(codes('@hook nope\n  echo x\n'), ['hook-name']);
  assert.deepEqual(codes('@hook exec --bogus\n  echo x\n'), ['hook-option']);
  assert.deepEqual(codes('@hook exec --finally\n  echo x\n'), ['hook-option']);
  assert.deepEqual(codes('@hook exec code\n  echo x\n'), ['hook-arg']);
  assert.deepEqual(codes('@hook exit code=A code=A\n  echo x\n'), ['hook-arg']);
  assert.deepEqual(codes('@hook pre-install\n  echo x\n@hook post-install\n  echo y\n'), []);
  assert.deepEqual(codes('.a()\n  @hook pre-install\n    echo x\n  -> a\n'), ['hook-placement']);
  assert.deepEqual(codes('@hook post-install code\n  echo x\n'), ['hook-arg']);
  assert.deepEqual(codes('f()\n  @hook exec\n    echo x\n'), ['hook-placement']);
  assert.deepEqual(codes('.a()\n  if true\n    @hook exec\n      echo x\n'), ['hook-placement']);
  assert.ok(!codes('@hook exec\n  echo hi\n').includes('macro-definition'));
});

test('defined types resolve in parameters and variables', () => {
  assert.deepEqual(lint([
    '@define type opts<{go stop}=stop>  # shared',
    '@define type twice<num=7>',
    '@define type num<int {7 8}>',
    '.cmd(choice<opts> [--n<twice>] [--flag<on>])',
    '  x<opts>',
    '  y<opts=go>',
    '  z<opts>=go',
    '  -> $choice $n $x $y $z $flag',
    '@define type on<bool=true>',
  ]), []);

  const found = lint([
    '@define type opts<{go stop}>',
    '.cmd(a<opts=no> b<nope>)',
    '  x<opts>=no',
    '  -> $a $b $x',
    '@define type bad<{p q}=r>',
    '@define type one<two>',
    '@define type two<one>',
    '@define type str<int>',
    '@define type opts<int>',
  ]);
  const at = (line, pattern) => assert.ok(found.some((d) => d.line === line && pattern.test(d.message)), `${line} ${pattern}: ${JSON.stringify(found)}`);
  at(2, /Default no is not a valid str \{go stop\}/);
  at(2, /Unknown type 'nope'/);
  at(3, /expected str \{go stop\}, received no/);
  at(5, /Default r is not a valid/);
  at(6, /defined in terms of itself/);
  at(8, /cannot redefine the built-in 'str'/);
  at(9, /already defined on line 1/);
});

test('an interface adds its parameters and members to the implementation', () => {
  const source = [
    '@define interface thing(',
    '  name<str>',
    '  --age<int>',
    ')',
    '  .speak([--loud])',
    '    -> "..."',
    '',
    '@inherit thing',
    '.person()',
    '',
    '@inherit thing',
    '.dog([--breed<str>])',
    '  .speak()',
    '    -> "$--loud"',
    '',
    '.use()',
    '  person speak --loud',
    '  dog speak --loud',
  ];
  assert.deepEqual(lint(source), []);
  const analysis = analyze(source.join('\n'));
  const dog = analysis.resolveCommandPath(['dog']).node;
  assert.deepEqual(dog.leaves.map((leaf) => leaf.name), ['name', 'age', 'breed']);
  assert.deepEqual(analysis.resolveCommandPath(['person', 'speak']).node.leaves.map((leaf) => leaf.name), ['loud']);
  // Symbols keep to what each definition writes.
  const symbol = analysis.symbols.find((s) => s.name === '.dog');
  assert.deepEqual(symbol.children.map((child) => child.name), ['--breed', '.speak']);
});

test('interface misuse is reported', () => {
  assert.deepEqual(codes(['@inherit nope', '.c()', '  -> a']), ['1:interface']);
  assert.deepEqual(codes(['@inherit nope', '-> a']), ['1:interface']);
  assert.deepEqual(codes(['@define interface i(n)', '@inherit i', '.c(n)', '  -> $n']), ['3:duplicate-param']);
  assert.deepEqual(codes(['@define interface i()', '  @inherit i', '  .x()', '    -> a']), ['2:interface']);
  assert.deepEqual(codes(['.c()', '  @define type t<int>', '  -> a']), ['2:define']);
  assert.deepEqual(codes(['@define thing']), ['1:define']);
});

test('names that an import may define are not reported', () => {
  assert.deepEqual(lint([
    '@import defs.scrippo',
    '.c(v<color> [--s<size=3>])',
    '  x<color>',
    '  -> $v $s',
    '@inherit paints',
    '.wall()',
    '  .paint()',
    '    -> $--c',
    '.use()',
    '  wall paint --c red',
  ]), []);
});

test('quoted parameter defaults with spaces and punctuation lint cleanly', () => {
  assert.deepEqual(lint([
    '.c([--dir<str>="x y"] [-o / --out="a (b) [c] > d # e"] [arg<str>=\'p q\'])',
    '  -> "$dir $out $arg"',
  ]), []);
  assert.deepEqual(codes(['.c([--dir<str>="x y])', '  -> "$dir"']), ['1:unclosed-paren']);
});
