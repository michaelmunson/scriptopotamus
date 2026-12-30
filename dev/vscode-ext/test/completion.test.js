'use strict';

const assert = require('node:assert/strict');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const test = require('node:test');
const { analyze } = require('../src/analyzer');
const { complete } = require('../src/completion');

const SOURCE = [
  'PI<const float>=3.14',
  'name<str>="x"',
  'circumference(',
  '  --diameter<float> | --radius<float>',
  '  [--verbose]',
  ')',
  '  for part in 1 2',
  '    echo $part',
  '  -> $PI',
  '.build(target)',
  '  echo $target',
];

const NESTED = [
  '.version()',
  '  .get()',
  '    -> 1',
  '  .bump(version [--dry])',
  '    -> $version',
  '  .demo()',
  '    version get',
];

function at(lines, text, after = [], options = {}) {
  const source = [...lines, text, ...after];
  return complete(analyze(source.join('\n')), text, lines.length, text.length, options);
}

function labels(lines, text, after, options) {
  const found = at(lines, text, after, options);
  return found ? found.items.map((item) => item.label) : null;
}

test('macros complete after @', () => {
  const found = at(SOURCE, '  @im');
  assert.equal(found.from, 3);
  assert.deepEqual(found.items.map((i) => i.label), ['inherit', 'usage', 'hook', 'import', 'info', 'define']);
  assert.equal(found.items.find((item) => item.label === 'import').insertText, 'import ${1:scrippo/*}');
  const defined = ['@say()', '  -> "hi"', '@'];
  assert.deepEqual(labels(defined.slice(0, 2), defined[2]), ['inherit', 'usage', 'hook', 'import', 'info', 'define']);
  assert.notDeepEqual(labels(SOURCE, 'user@ho'), ['import']);
});

test('variables and params complete after $', () => {
  const inside = SOURCE.slice(0, 9);
  const found = at(inside, '  echo ${di');
  assert.equal(found.from, '  echo ${'.length);
  const items = labels(inside, '  echo $');
  assert.deepEqual(items.slice(0, 3), ['diameter', 'radius', 'verbose']);
  assert.ok(items.includes('PI') && items.includes('name') && items.includes('part'));
  assert.ok(!labels(SOURCE.slice(0, 2), 'echo $').includes('diameter'));
  assert.equal(at(inside, '  echo $').items.find((i) => i.label === 'PI').kind, 'constant');
});

test('option references complete after $-', () => {
  const inside = SOURCE.slice(0, 9);
  const found = at(inside, '  echo $--ra');
  assert.equal(found.from, '  echo $'.length);
  assert.deepEqual(found.items.map((i) => i.label), ['--diameter', '--radius', '--verbose']);
});

test('types complete inside annotations', () => {
  assert.deepEqual(labels([], 'x<'), ['const', 'ref', 'int', 'float', 'str', 'bool', 'list', 'dict', 'any']);
  assert.ok(!labels([], 'x<const ').includes('const'));
  assert.deepEqual(labels([], 'x<const '), ['ref', 'int', 'float', 'str', 'bool', 'list', 'dict', 'any']);
  assert.deepEqual(labels([], 'x<ref '), ['int', 'float', 'str', 'bool', 'list', 'dict', 'any']);
  assert.deepEqual(labels([], 'x<list '), []);
  assert.deepEqual(labels(['f('], '  --opt<', [')', '  echo']), labels([], 'x<'));
  assert.deepEqual(labels(['f(', '  [--opt<str>]', ')'], '  echo a<'), null);
  assert.equal(at([], 'x<str {a b'), null);
  assert.equal(at([], 'x<int=4'), null);
});

test('function flags complete after a call', () => {
  assert.deepEqual(labels(SOURCE, 'circumference --'), ['--diameter', '--radius', '--verbose']);
  assert.deepEqual(labels(SOURCE, 'x=$(circumference --verbose -'), ['--diameter', '--radius']);
  assert.deepEqual(labels(SOURCE, 'input "Pick" --'), []);
  assert.deepEqual(labels(['@import scrippo/io'], 'input "Pick" --'), ['-v', '--select', '--multi', '--confirm']);
  assert.deepEqual(labels(['@import scrippo/io'], 'prt -'), ['-s', '--style', '-j', '--join', '-n']);
  assert.deepEqual(labels(['@import scrippo/types'], 'list --'), ['--join', '--length', '--reverse', '--contains']);
  assert.deepEqual(labels(['@import scrippo/types'], 'dict --'), ['--keys', '--values', '--length', '--contains']);
  assert.deepEqual(labels(['@import scrippo/types'], 'str --'), ['--length', '--split', '--reverse', '--contains']);
  assert.deepEqual(labels(SOURCE, 'unknown --'), []);
  assert.equal(at(SOURCE, 'circumference 3'), null);
});

test('statements complete keywords, functions, and variables', () => {
  const items = labels(SOURCE, 'ci');
  assert.ok(items.includes('circumference') && items.includes('build') && items.includes('@import'));
  assert.ok(items.includes('if') && items.includes('for') && items.includes('PI'));
  assert.ok(!items.includes('prt') && !items.includes('list') && !items.includes('here'));
  const nested = labels(SOURCE, 'if ci');
  assert.ok(nested.includes('circumference') && !nested.includes('if') && !nested.includes('PI'));
  assert.ok(labels(SOURCE, 'echo a | ').includes('circumference'));
  assert.equal(at(SOURCE, 'if').items.find((i) => i.label === 'if').insertText, 'if ${1:condition}\n\t$0');
});

test('stdlib functions complete only after their package is imported', () => {
  assert.ok(!labels(SOURCE, 'pr').includes('prt'));
  const all = labels(['@import scrippo/*'], 'pr');
  assert.ok(all.includes('prt') && all.includes('throw') && all.includes('input'));
  assert.ok(all.includes('list') && all.includes('dict') && all.includes('str') && all.includes('here') && all.includes('config'));
  assert.deepEqual(labels(['@import scrippo/*'], 'config --'), ['--init', '--force', '-f', '--default', '--interactive', '--assign']);
  const io = labels(['@import scrippo/io'], 't');
  assert.ok(io.includes('throw') && io.includes('prt') && !io.includes('list') && !io.includes('here'));
  const types = labels(['@import "scrippo/types" # types only'], 'l');
  assert.ok(types.includes('list') && !types.includes('prt') && !types.includes('here'));
  assert.ok(!labels(['@import scrippo/std'], 'pr').includes('prt'));
  const nested = labels(['f()', '  @import scrippo/*'], '  pr');
  assert.ok(!nested.includes('prt'));
});

test('packages complete after @import', () => {
  const found = at(SOURCE, '@import ');
  assert.equal(found.from, '@import '.length);
  assert.deepEqual(
    found.items.filter((item) => item.detail !== 'local file').map((item) => item.label),
    [
      'shell',
      'scrippo/*',
      'scrippo/io',
      'scrippo/types',
      'scrippo/path',
      'config',
    ],
  );
  assert.equal(at(SOURCE, '@import scrippo/').from, '@import '.length);
  assert.equal(at(SOURCE, '@import "scrippo/io').items.find((item) => item.label === 'scrippo/io').insertText, 'scrippo/io"');
});

test('config completes its options after @import config', () => {
  assert.deepEqual(labels(['@import config'], 'config --'), ['--init', '--force', '-f', '--default', '--interactive', '--assign']);
  assert.ok(!labels(['x=1'], 'c').includes('config'));
});

test('nested commands complete after their parent', () => {
  assert.deepEqual(labels(NESTED, 'version '), ['get', 'bump', 'demo']);
  const partial = at(NESTED, 'version g');
  assert.equal(partial.from, 'version '.length);
  assert.deepEqual(partial.items.map((i) => i.label), ['get', 'bump', 'demo']);
  assert.ok(!labels(NESTED, 'ver').includes('get'));
  assert.deepEqual(labels(NESTED, 'version bump --'), ['--dry']);
  assert.equal(at(NESTED, 'version get '), null);
});

test('local .scrippo files complete after @import', () => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'scrippo-import-'));
  try {
    fs.writeFileSync(path.join(dir, 'util.scrippo'), '-> 1\n');
    fs.mkdirSync(path.join(dir, 'lib'));
    fs.writeFileSync(path.join(dir, 'lib', 'helper.scrippo'), '-> 2\n');
    const found = at([], '@import ./', [], { importDir: dir });
    assert.deepEqual(
      found.items.map((item) => item.label),
      ['./lib/helper.scrippo', './util.scrippo'],
    );
    assert.deepEqual(labels([], '@import util', [], { importDir: dir }), ['./util.scrippo']);
    assert.ok(labels([], '@import ', [], { importDir: dir }).includes('./util.scrippo'));
    assert.ok(labels([], '@import ', [], { importDir: dir }).includes('scrippo/*'));
  } finally {
    fs.rmSync(dir, { recursive: true, force: true });
  }
});

test('nothing completes in comments or single quotes', () => {
  assert.equal(at(SOURCE, 'echo hi # $'), null);
  assert.equal(at(SOURCE, "echo '$"), null);
  assert.ok(at(SOURCE, 'echo "$').items.length);
});

test('scoped imports and usage macros complete', () => {
  assert.deepEqual(labels([], '@import tools.scrippo '), ['--as', '--no-exec']);
  assert.deepEqual(labels([], '@import "my tools.scrippo" --a'), ['--as', '--no-exec']);
  assert.deepEqual(labels([], '@import "my tools.scrippo" --no'), ['--as', '--no-exec']);
  assert.deepEqual(labels([], '@import tools.scrippo --no-exec '), ['--as']);
  assert.deepEqual(labels([], '@import tools.scrippo --as .tools '), ['--no-exec']);
  assert.deepEqual(labels([], '@import tools.scrippo --as '), ['.command', 'function']);
  assert.deepEqual(labels([], '@import tools.scrippo --no-exec --as '), ['.command', 'function']);
  assert.ok(labels([], '@').includes('usage'));
  assert.ok(labels([], '.child(@').includes('inherit'));
});

test('shell helper completes only with its package imported', () => {
  assert.ok(!labels([], 'sh').includes('shell'));
  assert.ok(labels(['@import shell'], 'sh').includes('shell'));
  const item = at(['@import shell'], 'sh').items.find((i) => i.label === 'shell');
  assert.match(item.documentation, /calling shell prompt/);
});

test('info completion inserts an indented metadata block', () => {
  const item = at([], '@in').items.find((entry) => entry.label === 'info');
  assert.equal(item.insertText, 'info\n  --name ${1:name}\n  --version ${2:1.0.0}\n  --description "${3:description}"');
  assert.match(item.documentation, /indented block/);
  assert.doesNotMatch(item.documentation, /@info\(/);
});

test('hook macro completes with a body snippet', () => {
  const found = at(SOURCE, '  @ho');
  const hook = found.items.find((item) => item.label === 'hook');
  assert.ok(hook);
  assert.match(hook.insertText, /^hook \$\{1\|exec,exit,pre-install,post-install\|\}/);
});

test('defined types and interfaces complete', () => {
  const defined = [
    '@define type opts<{go stop}>',
    '@define interface thing(name)',
    '  .speak([--loud])',
    '    -> "..."',
    '@inherit thing',
    '.dog([--breed<str>])',
    '  -> $breed',
  ];
  assert.ok(labels(defined, 'x<').includes('opts'));
  assert.ok(labels(defined, '@define type other<').includes('opts'));
  assert.deepEqual(labels(defined, '@inherit '), ['thing']);
  assert.deepEqual(labels(defined, '@define '), ['type', 'interface']);
  // Inherited commands and options complete on the implementation.
  assert.deepEqual(labels(defined, 'dog '), ['speak']);
  assert.deepEqual(labels(defined, 'dog speak --'), ['--loud']);
});

test('@info help has no file kinds', () => {
  const { BUILTINS } = require('../src/docs');
  const { flags, signature } = BUILTINS.info;
  assert.ok(flags.includes('--autoload'));
  assert.ok(!flags.includes('--script') && !flags.includes('--package'));
  assert.ok(!/--(script|package)\b/.test(signature));
});
