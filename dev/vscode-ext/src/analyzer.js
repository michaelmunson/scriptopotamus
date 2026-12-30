'use strict';

const TYPE_ALIASES = { string: 'str', integer: 'int', boolean: 'bool', array: 'list' };
const SCALARS = ['int', 'float', 'str', 'bool'];
const COLLECTIONS = ['list', 'dict'];
const TYPE_NAMES = [...SCALARS, ...COLLECTIONS, 'any'];
const TYPE_WORDS = new Set([...TYPE_NAMES, ...Object.keys(TYPE_ALIASES), 'const', 'ref']);
const PATTERNS = {
  int: /^-?[0-9]+$/,
  float: /^-?[0-9]*\.?[0-9]+$/,
  bool: /^(true|false)$/,
};
const FLAG_NAME = /^--?[A-Za-z_][A-Za-z0-9_-]*$/;
const PARAM_NAME = /^[A-Za-z_][A-Za-z0-9_-]*$/;
const PARAM_PUNCTUATION = new Set(['[', ']', '|', '/']);
const NAME = '[A-Za-z_][A-Za-z0-9_]*';
const FUNCTION_NAME = '[A-Za-z_][A-Za-z0-9_-]*';

const RE = {
  if: /^if\s+(.+)$/d,
  elif: /^elif\s+(.+)$/d,
  orphan: /^(elif|else)(?=\s|$)/,
  for: new RegExp(`^for\\s+(${NAME})\\s+in\\s+(.+)$`, 'd'),
  while: /^while\s+(.+)$/d,
  case: /^case\s+(.+?)(?:\s+in)?$/d,
  terminated: /^(.*[^;])?(;;&|;;|;&)$/,
  terminator: /^(;;&|;;|;&)$/,
  echo: /^->\s*(.*)$/d,
  function: new RegExp(`^(?:\\.|\\.?${FUNCTION_NAME})\\(`),
  declaration: new RegExp(`^(${NAME})(<([^>]*)>)$`, 'd'),
  typedAssignment: new RegExp(`^(${NAME})(<([^>]*)>)\\s*=\\s*(.*)$`, 'd'),
  assignment: new RegExp(`^(${NAME})=(.*)$`, 'd'),
  macro: /^@([A-Za-z_][A-Za-z0-9_]*)(?:\(([^)]*)\))?(\s+.*)?$/,
  define: /^@define(?=\s|$)/,
  defineType: /^@define\s+type\s+([A-Za-z_]\w*)\s*<(.*)>(?:\s*=\s*(.*))?$/d,
  defineInterface: /^@define\s+interface\s+([A-Za-z_][A-Za-z0-9_-]*)(?=\()/d,
  literals: /^([^({]*)[({](.*)[)}]$/,
  list: /^\((.*)\)$/s,
  math: /^[^"'()]+\s[-+*/%]\s[^"'()]+$/,
  closer: /^(fi|done|then|do|esac)(?=[\s;]|$)/,
  bareCondition: /^(if|while|case)$/,
  badFor: /^for(?=\s|$)/,
  spacedAssignment: new RegExp(`^(${NAME})(<[^>]*>)?\\s+=(?!=)`),
  optionRef: /\$(--?)([A-Za-z_][A-Za-z0-9_-]*)/g,
  comment: /(^|\s)#.*$/,
  heredoc: /<<(?!<)/,
};

function position(line, character) {
  return { line, character };
}

function span(line, start, end, endLine = line) {
  return { start: position(line, start), end: position(endLine, end) };
}

function tokenRange(token) {
  return span(token.line, token.col, token.end, token.endLine);
}

function words(input) {
  const out = [];
  let word = '';
  let start = -1;
  let quote = '';
  let escaped = false;
  for (let i = 0; i < input.length; i++) {
    const c = input[i];
    if (escaped) {
      word += c;
      escaped = false;
    } else if (c === '\\' && quote !== "'") {
      if (start < 0) start = i;
      word += c;
      escaped = true;
    } else if (quote) {
      word += c;
      if (c === quote) quote = '';
    } else if (c === '"' || c === "'") {
      if (start < 0) start = i;
      word += c;
      quote = c;
    } else if (/\s/.test(c)) {
      if (word) out.push({ text: word, index: start });
      word = '';
      start = -1;
    } else {
      if (start < 0) start = i;
      word += c;
    }
  }
  if (word) out.push({ text: word, index: start });
  return out;
}

function splitWords(input) {
  return words(input).map((w) => w.text);
}

function scanShell(text) {
  const mask = text.split('');
  const stack = [];
  const comments = [];
  const blank = (k) => {
    if (k < mask.length && mask[k] !== '\n') mask[k] = ' ';
  };
  let i = 0;
  while (i < text.length) {
    const c = text[i];
    const top = stack.length ? stack[stack.length - 1].kind : null;
    if (top === 'sq') {
      blank(i);
      if (c === "'") stack.pop();
      i++;
      continue;
    }
    if (top === 'dq') {
      if (c === '\\') {
        blank(i);
        blank(i + 1);
        i += 2;
      } else if (c === '"') {
        blank(i);
        stack.pop();
        i++;
      } else if (c === '$' && text[i + 1] === '(') {
        stack.push({ kind: 'sub', index: i });
        i += 2;
      } else if (c === '`') {
        stack.push({ kind: 'bt', index: i });
        i++;
      } else {
        blank(i);
        i++;
      }
      continue;
    }
    if (c === '\\') {
      i += 2;
    } else if (c === '#' && (i === 0 || /\s/.test(text[i - 1]))) {
      let end = text.indexOf('\n', i);
      if (end < 0) end = text.length;
      for (let k = i; k < end; k++) blank(k);
      comments.push([i, end]);
      i = end;
    } else if (c === "'" || c === '"') {
      blank(i);
      stack.push({ kind: c === "'" ? 'sq' : 'dq', index: i });
      i++;
    } else if (c === '`') {
      if (top === 'bt') stack.pop();
      else stack.push({ kind: 'bt', index: i });
      i++;
    } else if (c === '$' && text[i + 1] === '(') {
      stack.push({ kind: 'sub', index: i });
      i += 2;
    } else if (c === '(' && (top === 'sub' || top === 'paren')) {
      stack.push({ kind: 'paren', index: i });
      i++;
    } else if (c === ')' && (top === 'sub' || top === 'paren')) {
      stack.pop();
      i++;
    } else {
      i++;
    }
  }
  const open = stack.find((s) => s.kind === 'sq' || s.kind === 'dq');
  return { mask: mask.join(''), comments, unterminated: open || null };
}

function canonicalType(word) {
  return TYPE_ALIASES[word] || word;
}

function flagVar(flag) {
  return flag.replace(/^-+/, '').replace(/-/g, '_');
}

function paramNames(leaf) {
  return leaf.names && leaf.names.length ? leaf.names : [leaf.name];
}

function splitTypeDefault(text) {
  let depth = 0;
  let quote = '';
  let escaped = false;
  for (let i = 0; i < text.length; i++) {
    const c = text[i];
    if (escaped) {
      escaped = false;
      continue;
    }
    if (quote) {
      if (c === '\\' && quote !== "'") escaped = true;
      else if (c === quote) quote = '';
      continue;
    }
    if (c === '\\') escaped = true;
    else if (c === '"' || c === "'") quote = c;
    else if (c === '{' || c === '(') depth++;
    else if (c === '}' || c === ')') depth--;
    else if (c === '=' && depth === 0) return [text.slice(0, i), text.slice(i + 1)];
  }
  return null;
}

function findTypeBounds(text) {
  let start = -1;
  for (let i = 0; i < text.length; i++) {
    if (text[i] === '<') {
      start = i;
      break;
    }
    if (text[i] === '=') return null;
  }
  if (start < 0) return null;
  let depth = 0;
  let quote = '';
  let escaped = false;
  for (let i = start + 1; i < text.length; i++) {
    const c = text[i];
    if (escaped) {
      escaped = false;
      continue;
    }
    if (quote) {
      if (c === '\\' && quote !== "'") escaped = true;
      else if (c === quote) quote = '';
      continue;
    }
    if (c === '\\') escaped = true;
    else if (c === '"' || c === "'") quote = c;
    else if (c === '{' || c === '(') depth++;
    else if (c === '}' || c === ')') depth--;
    else if (c === '>' && depth === 0) return [start, i];
  }
  return [start, -1];
}

function parseType(raw) {
  let typePart = raw.trim();
  let literals = null;
  let literalText = '';
  const m = RE.literals.exec(typePart);
  if (m) {
    typePart = m[1].trim();
    literals = splitWords(m[2]);
    literalText = raw.includes('{') ? ` {${literals.join(' ')}}` : ` (${literals.join(' ')})`;
  }
  const datatype = typePart.split(/\s+/).filter(Boolean).map(canonicalType);
  const isConst = datatype.includes('const');
  const isRef = datatype.includes('ref');
  // A braced literal set with no kind is a string set: `{a b}` is `str {a b}`.
  if (literals && raw.includes('{') && datatype.every((w) => w === 'const' || w === 'ref')) datatype.push('str');
  const base = datatype.find((w) => w !== 'const' && w !== 'ref') || (isConst || isRef ? 'any' : '');
  const description = `${isConst ? 'const ' : ''}${isRef ? 'ref ' : ''}${base}${literalText}`.trim();
  return {
    raw,
    datatype,
    literals,
    base,
    isConst,
    isRef,
    description,
  };
}

/** The `@define type` name a type refers to, if that is all it names besides const and ref. */
function customName(info) {
  const named = info.datatype.filter((w) => w !== 'const' && w !== 'ref');
  return named.length === 1 && !TYPE_WORDS.has(named[0]) && /^[A-Za-z_]\w*$/.test(named[0]) ? named[0] : null;
}

/** Copies of an interface's parameters. Their problems are reported on the interface. */
function inheritedParams(params) {
  return params.map((p) => {
    if (p.kind === 'group') return { ...p, params: inheritedParams(p.params) };
    if (p.kind === 'exclusive') return { ...p, options: inheritedParams(p.options) };
    return { ...p, inherited: true };
  });
}

function isDefinition(node) {
  return node.kind === 'function' || node.kind === 'command' || node.kind === 'interface';
}

function classifyValue(raw) {
  const m = RE.list.exec(raw);
  if (m) {
    const items = splitWords(m[1]);
    if (items.length && items.every((w) => /^[^=]+=/.test(w))) return { kind: 'dict', items };
    return { kind: 'list', items };
  }
  if (RE.math.test(raw)) return { kind: 'math' };
  return { kind: 'scalar' };
}

function literalValue(raw) {
  const m = /^"([^"$`\\]*)"$/.exec(raw) || /^'([^']*)'$/.exec(raw);
  if (m) return m[1];
  if (/^[a-zA-Z0-9_.+-]+$/.test(raw)) return raw;
  return null;
}

function hasTypeTest(info) {
  return Boolean(info.literals || PATTERNS[info.base]);
}

function accepts(value, info) {
  // Like the compiler, compare against each literal without its double quotes.
  if (info.literals) return info.literals.some((literal) => literal.replace(/^"+|"+$/g, '') === value);
  const pattern = PATTERNS[info.base];
  return !pattern || pattern.test(value);
}

function leavesOf(params, groupRepeat = false, groupOptional = false, out = []) {
  for (const p of params) {
    if (p.kind === 'group') {
      leavesOf(p.params, groupRepeat || p.repeat, groupOptional || p.optional, out);
    } else if (p.kind === 'exclusive') {
      leavesOf(p.options, groupRepeat, groupOptional, out);
    } else if (p.kind === 'arg' || p.kind === 'opt' || p.kind === 'rest') {
      const isBool = p.datatype.base === 'bool' && !p.datatype.isRef;
      p.array = p.kind === 'rest' || ((p.repeat || groupRepeat) && !isBool);
      p.effectiveOptional = p.optional || groupOptional;
      out.push(p);
    }
  }
  return out;
}

class Analyzer {
  constructor(source) {
    this.lines = source.split(/\r?\n/).map((raw) => {
      const text = raw.trim();
      return { raw, text, indent: raw.length - raw.trimStart().length };
    });
    this.idx = 0;
    this.diagnostics = [];
    this.functions = [];
    this.callable = new Map();
    this.variables = new Map();
    this.types = new Map();
    this.definedFunctions = new Map();
    this.callSegments = [];
    this.typeDefs = new Map();
    this.interfaces = new Map();
    // The analyzer reads one file, so with an import an unknown name may be defined there.
    this.hasImports = this.lines.some((line) => /^@import(?=\s|$)/.test(line.text));
  }

  run() {
    this.body = this.parseBlock(-1);
    this.imports = this.body
      .filter((node) => node.kind === 'macro-call' && node.name === 'import')
      .map((node) => node.args);
    this.collectDefinitions(this.body);
    this.collectFunctions(this.body, []);
    this.checkWhitespace();
    this.check(this.body, { fnChain: [], inBlock: false });
    this.diagnostics.sort(
      (a, b) => a.range.start.line - b.range.start.line || a.range.start.character - b.range.start.character,
    );
    return this;
  }

  report(severity, range, message, code) {
    this.diagnostics.push({ severity, range, message, code });
  }

  lineRange(i) {
    const line = this.lines[i];
    return span(i, line.indent, line.indent + line.text.length);
  }

  keywordRange(i, keyword) {
    const line = this.lines[i];
    return span(i, line.indent, line.indent + keyword.length);
  }

  peek() {
    while (this.idx < this.lines.length) {
      const line = this.lines[this.idx];
      if (line.text && !line.text.startsWith('#')) return line;
      this.idx++;
    }
    return null;
  }

  parseBlock(parentIndent) {
    const nodes = [];
    let blockIndent = null;
    let line;
    while ((line = this.peek()) && line.indent > parentIndent) {
      if (blockIndent === null) {
        blockIndent = line.indent;
      } else if (line.indent !== blockIndent) {
        const message =
          line.indent > blockIndent
            ? 'Unexpected indentation: the statement above does not open a block'
            : `Inconsistent indentation: expected ${blockIndent} columns to match the rest of this block`;
        this.report('warning', this.lineRange(this.idx), message, 'indentation');
      }
      nodes.push(this.parseStatement(nodes[nodes.length - 1]));
    }
    return nodes;
  }

  parseStatement(prev) {
    const i = this.idx;
    const line = this.lines[i];
    const t = line.text;
    let m;
    if ((m = RE.if.exec(t))) return this.parseIf(m);
    if ((m = RE.orphan.exec(t))) return this.parseOrphan(m[1], prev);
    if ((m = RE.for.exec(t))) return this.parseLoop('for', m);
    if ((m = RE.while.exec(t))) return this.parseLoop('while', m);
    if ((m = RE.case.exec(t))) return this.parseCase(m);
    if ((m = RE.echo.exec(t))) {
      this.idx++;
      return { kind: 'echo', line: i, value: this.readValue(m[1], i), closeLine: this.idx - 1, col: line.indent + m.indices[1][0] };
    }
    if (t.startsWith('@')) {
      const macro = this.parseMacro();
      if (macro) return macro;
    }
    if (RE.function.test(t)) return this.parseFunction();
    if ((m = RE.declaration.exec(t))) {
      this.idx++;
      // `name<{a b}=a>` means `name<{a b}>=a`.
      const inside = splitTypeDefault(m[3]);
      if (inside && (/[{(]/.test(inside[0]) || customName(parseType(inside[0])))) {
        return {
          kind: 'assignment',
          line: i,
          name: m[1],
          nameRange: span(i, line.indent, line.indent + m[1].length),
          datatype: parseType(inside[0]),
          typeRange: span(i, line.indent + m.indices[2][0], line.indent + m.indices[2][1]),
          value: inside[1].trim(),
          closeLine: i,
          valueCol: line.indent + m.indices[3][0] + inside[0].length + 1 + (inside[1].length - inside[1].trimStart().length),
        };
      }
      return {
        kind: 'declaration',
        line: i,
        name: m[1],
        nameRange: span(i, line.indent, line.indent + m[1].length),
        datatype: parseType(m[3]),
        typeRange: span(i, line.indent + m.indices[2][0], line.indent + m.indices[2][1]),
      };
    }
    if ((m = RE.typedAssignment.exec(t))) {
      this.idx++;
      return {
        kind: 'assignment',
        line: i,
        name: m[1],
        nameRange: span(i, line.indent, line.indent + m[1].length),
        datatype: parseType(m[3]),
        typeRange: span(i, line.indent + m.indices[2][0], line.indent + m.indices[2][1]),
        value: this.readValue(m[4], i),
        closeLine: this.idx - 1,
        valueCol: line.indent + m.indices[4][0],
      };
    }
    if ((m = RE.assignment.exec(t))) {
      this.idx++;
      return {
        kind: 'assignment',
        line: i,
        name: m[1],
        nameRange: span(i, line.indent, line.indent + m[1].length),
        datatype: null,
        value: this.readValue(m[2], i),
        closeLine: this.idx - 1,
        valueCol: line.indent + m.indices[2][0],
      };
    }
    return this.parseBash();
  }

  readValue(first, start) {
    const collection = first.trimStart().startsWith('(');
    if (!collection && !/^["']/.test(first.trimStart())) return first;
    let value = first;
    const depthOf = (text) => {
      let depth = 0;
      for (const c of scanShell(text).mask) {
        if (c === '(') depth++;
        else if (c === ')') depth--;
      }
      return depth;
    };
    const continues = (text) => collection ? depthOf(text) > 0 : Boolean(scanShell(text).unterminated);
    if (!continues(first)) return first;
    while (continues(value) && this.idx < this.lines.length) {
      value += '\n' + this.lines[this.idx++].raw;
    }
    if (continues(value)) {
      this.report('error', this.lineRange(start), collection ? "Unterminated collection literal (expected ')')" : 'Unterminated string literal (expected closing quote)', collection ? 'collection' : 'string');
    }
    const scanned = scanShell(value);
    const chars = value.split('');
    for (const [begin, end] of scanned.comments) {
      for (let k = begin; k < end; k++) if (chars[k] !== '\n') chars[k] = ' ';
    }
    return chars.join('').trimEnd();
  }

  valueSegments(node, col) {
    return node.value.split('\n').map((text, offset) => ({ line: node.line + offset, col: offset ? 0 : col, text }));
  }

  parseIf(match) {
    const start = this.idx;
    const indent = this.lines[start].indent;
    const branches = [];
    const addBranch = (keyword, m) => {
      const lineIdx = this.idx;
      const col = this.lines[lineIdx].indent + m.indices[1][0];
      this.idx++;
      branches.push({ keyword, condition: m[1], line: lineIdx, col, body: this.parseBlock(indent) });
    };
    addBranch('if', match);
    let line;
    let m;
    while ((line = this.peek()) && line.indent === indent && (m = RE.elif.exec(line.text))) addBranch('elif', m);
    let elseBranch = null;
    if ((line = this.peek()) && line.indent === indent && line.text === 'else') {
      const lineIdx = this.idx;
      this.idx++;
      elseBranch = { keyword: 'else', line: lineIdx, body: this.parseBlock(indent) };
    }
    return { kind: 'if', line: start, indent, branches, else: elseBranch };
  }

  parseOrphan(keyword, prev) {
    const i = this.idx;
    const line = this.lines[i];
    const followsIf = prev && prev.kind === 'if' && prev.indent === line.indent && !prev.else;
    let message = `'${keyword}' without matching 'if': it must be indented to the same level as its 'if'`;
    let code = 'orphan-branch';
    if (followsIf && line.text === 'elif') {
      message = "'elif' needs a condition";
    } else if (followsIf && keyword === 'else' && /^else\s+#/.test(line.text)) {
      message = "Nothing may follow 'else' on its line, not even a comment";
      code = 'else-trailing';
    } else if (followsIf && keyword === 'else') {
      message = "'else' takes no condition: did you mean 'elif'?";
      code = 'else-trailing';
    }
    this.report('error', this.lineRange(i), message, code);
    this.idx++;
    return { kind: 'orphan', line: i, indent: line.indent, body: this.parseBlock(line.indent) };
  }

  parseLoop(kind, m) {
    const i = this.idx;
    const line = this.lines[i];
    this.idx++;
    const node = { kind, line: i, indent: line.indent };
    if (kind === 'for') {
      node.var = m[1];
      node.varRange = span(i, line.indent + m.indices[1][0], line.indent + m.indices[1][1]);
      node.items = m[2];
      node.col = line.indent + m.indices[2][0];
    } else {
      node.condition = m[1];
      node.col = line.indent + m.indices[1][0];
    }
    node.body = this.parseBlock(line.indent);
    return node;
  }

  parseCase(m) {
    const i = this.idx;
    const line = this.lines[i];
    this.idx++;
    const node = { kind: 'case', line: i, indent: line.indent, subject: m[1], col: line.indent + m.indices[1][0], arms: [] };
    let arm;
    while ((arm = this.peek()) && arm.indent > line.indent) node.arms.push(this.parseCaseArm());
    return node;
  }

  parseCaseArm() {
    const i = this.idx;
    const line = this.lines[i];
    const t = line.text;
    let quote = '';
    let depth = 0;
    let close = -1;
    for (let k = 0; k < t.length && close < 0; k++) {
      const c = t[k];
      if (quote) {
        if (c === quote) quote = '';
      } else if (c === '"' || c === "'") {
        quote = c;
      } else if (c === '(') {
        depth++;
      } else if (c === ')' && depth) {
        depth--;
      } else if (c === ')') {
        close = k;
      }
    }
    if (close <= 0) {
      const message = RE.terminator.test(t)
        ? `Unexpected '${t}': end the arm's line with it or indent it under the arm`
        : "Expected 'pattern)' to start a case arm";
      this.report('error', this.lineRange(i), message, 'case-arm');
      this.idx++;
      return { line: i, pattern: null, body: this.parseBlock(line.indent) };
    }

    const arm = { line: i, pattern: t.slice(0, close), body: [] };
    const after = t.slice(close + 1);
    const col = line.indent + close + 1 + after.length - after.trimStart().length;
    let rest = after.trim();
    const terminated = RE.terminated.exec(rest);
    if (terminated) rest = (terminated[1] || '').trimEnd();
    if (rest) {
      this.lines[i] = { raw: line.raw, text: rest, indent: col };
      arm.body.push(this.parseStatement());
    } else {
      this.idx++;
    }
    arm.body.push(...this.parseBlock(line.indent));
    const last = arm.body[arm.body.length - 1];
    if (last && last.kind === 'bash' && last.lines.length === 1 && RE.terminator.test(last.text)) arm.body.pop();
    return arm;
  }

  parseBash() {
    const i = this.idx;
    const indent = this.lines[i].indent;
    const lines = [i];
    this.idx++;
    let line;
    while ((line = this.peek()) && line.indent > indent) {
      lines.push(this.idx);
      this.idx++;
    }
    return { kind: 'bash', line: i, indent, lines, text: this.lines[i].text };
  }

  /** `nameStart` skips what precedes the name, as in `@define interface name(`. */
  parseFunction(nameStart = 0) {
    const start = this.idx;
    const line = this.lines[start];
    const indent = line.indent;
    const paren = line.text.indexOf('(', nameStart);
    let name = line.text.slice(nameStart, paren);
    let kind = 'function';
    let nameCol = indent + nameStart;
    if (name.startsWith('.')) {
      kind = 'command';
      name = name.slice(1);
      nameCol++;
    }
    const nameRange = name ? span(start, nameCol, nameCol + name.length) : span(start, indent, nameCol);

    const chars = [];
    let depth = 1;
    let lineIdx = start;
    let segCol = indent + paren + 1;
    let seg = line.text.slice(paren + 1);
    let tail = '';
    let tailCol = 0;
    let closed = false;
    for (;;) {
      const comment = scanShell(seg).comments[0];
      if (comment) seg = seg.slice(0, comment[0]);
      let quote = '';
      let escaped = false;
      for (let k = 0; k < seg.length; k++) {
        const ch = seg[k];
        if (escaped) {
          escaped = false;
          chars.push({ ch, line: lineIdx, col: segCol + k });
          continue;
        }
        if (quote) {
          if (ch === '\\' && quote !== "'") escaped = true;
          else if (ch === quote) quote = '';
          chars.push({ ch, line: lineIdx, col: segCol + k });
          continue;
        }
        if (ch === '\\') {
          escaped = true;
          chars.push({ ch, line: lineIdx, col: segCol + k });
          continue;
        }
        if (ch === '"' || ch === "'") {
          quote = ch;
          chars.push({ ch, line: lineIdx, col: segCol + k });
          continue;
        }
        if (ch === '(') depth++;
        if (ch === ')') depth--;
        if (depth === 0) {
          tail = seg.slice(k + 1);
          tailCol = segCol + k + 1;
          closed = true;
          break;
        }
        chars.push({ ch, line: lineIdx, col: segCol + k });
      }
      if (closed || lineIdx + 1 >= this.lines.length) break;
      chars.push({ ch: ' ', line: lineIdx, col: segCol + seg.length });
      lineIdx++;
      segCol = 0;
      seg = this.lines[lineIdx].raw;
    }

    let params = [];
    let inline = null;
    if (!closed) {
      this.report('error', span(start, indent + paren, indent + paren + 1), `Unclosed '(' in ${name}(...)`, 'unclosed-paren');
      lineIdx = start;
    } else {
      const lead = tail.length - tail.trimStart().length;
      tail = tail.trim();
      tailCol += lead;
      const echo = RE.echo.exec(tail);
      if (echo) {
        inline = { kind: 'echo', line: lineIdx, value: echo[1], col: tailCol + echo.indices[1][0] };
      } else if (tail) {
        const message = tail.startsWith('{')
          ? `Unexpected '{' after ${name}(...): function bodies are defined by indentation, not braces`
          : `Unexpected '${tail}' after ${name}(...): only '-> <value>' may follow the parameters`;
        this.report('error', span(lineIdx, tailCol, tailCol + tail.length), message, 'function-tail');
      }
      const tokens = this.mergeFlagAliases(this.tokenizeParams(chars));
      const state = { pos: 0 };
      params = this.parseParamSequence(tokens, state);
      if (state.pos < tokens.length) {
        const token = tokens[state.pos];
        this.report('error', tokenRange(token), `Unexpected '${token.text}' in parameters`, 'param');
      }
    }

    this.idx = lineIdx + 1;
    const body = this.parseBlock(indent);
    if (inline) body.unshift(inline);
    const header = this.lines
      .slice(start, lineIdx + 1)
      .map((l) => l.raw.slice(Math.min(indent, l.indent)).trimEnd())
      .join('\n');
    return { kind, name, line: start, indent, closeLine: lineIdx, nameRange, params, leaves: leavesOf(params), body, header };
  }

  parseMacro() {
    const i = this.idx;
    const line = this.lines[i];
    if (/^@info(?:$|[\s(])/.test(line.text)) return this.parseInfo();
    if (RE.define.test(line.text)) return this.parseDefine();
    const m = RE.macro.exec(line.text);
    if (!m) return null;
    const name = m[1];
    const trailing = m[3];
    const nameRange = span(i, line.indent + 1, line.indent + 1 + name.length);
    const header = line.raw.trimEnd();
    if (name === 'hook') return this.parseHook(i, line, m, nameRange, header);
    if (name === 'inherit') return this.parseImplementation(i, line, m[2] ?? trailing ?? '', nameRange);
    const defines = !trailing && name !== 'import' && name !== 'info' && this.followingIndented(i, line.indent);
    this.idx++;
    if (defines) {
      this.report('error', nameRange, `@${name}: macros cannot be defined in scrippo; they are built into the compiler`, 'macro-definition');
      this.parseBlock(line.indent);
    }
    return { kind: 'macro-call', name, line: i, indent: line.indent, nameRange, args: (trailing || '').trim(), header };
  }

  parseDefine() {
    const i = this.idx;
    const line = this.lines[i];
    const nameRange = span(i, line.indent + 1, line.indent + '@define'.length);
    const report = (message) => this.report('error', nameRange, message, 'define');
    if (line.indent !== 0) report('@define is only allowed at the top level of a file');
    const columns = ([from, to]) => span(i, line.indent + from, line.indent + to);

    const iface = RE.defineInterface.exec(line.text);
    if (iface) {
      const node = this.parseFunction(iface.indices[1][0]);
      return { ...node, kind: 'interface' };
    }

    this.idx++;
    const comment = scanShell(line.text).comments[0];
    const text = comment ? line.text.slice(0, comment[0]).trimEnd() : line.text;
    const type = RE.defineType.exec(text);
    if (!type) {
      report(
        /^@define\s+interface(?=\s|$)/.test(text)
          ? "@define interface: expected 'name(...)', without a leading '.'"
          : "@define: expected 'type name<...>' or 'interface name(...)'",
      );
      return { kind: 'invalid', line: i };
    }
    const name = type[1];
    if (TYPE_WORDS.has(name)) report(`@define type: cannot redefine the built-in '${name}'`);
    const inside = splitTypeDefault(type[2]);
    if (inside && type[3] !== undefined) report(`@define type ${name}: two defaults`);
    const value = inside ? inside[1] : type[3];
    return {
      kind: 'define-type',
      name,
      line: i,
      nameRange: columns(type.indices[1]),
      datatype: parseType(inside ? inside[0] : type[2]),
      typeRange: columns(type.indices[2]),
      default: value === undefined ? null : value.trim(),
    };
  }

  /** `@inherit name` on its own line applies an interface to the definition below it. */
  parseImplementation(i, line, args, nameRange) {
    const all = splitWords(args);
    const comment = all.findIndex((word) => word.startsWith('#'));
    const names = comment < 0 ? all : all.slice(0, comment);
    this.idx++;
    const fail = (message) => {
      this.report('error', nameRange, message, 'interface');
      return { kind: 'invalid', line: i };
    };
    if (names.length !== 1) return fail('@inherit: expected one interface name');
    const name = names[0];
    const next = this.peek();
    if (!(next && next.indent === line.indent && RE.function.test(next.text))) {
      return fail(`@inherit ${name}: expected a function or command on the next line`);
    }
    const node = this.parseFunction();
    const col = line.indent + Math.max(0, line.text.indexOf(name, '@inherit'.length));
    node.implements = { name, range: span(i, col, col + name.length) };
    return node;
  }

  parseHook(i, line, match, nameRange, header) {
    this.idx++;
    const words = (match[3] || '').trim().split(/\s+/).filter(Boolean);
    const hook = validateHook(words, (message, code) => this.report('error', nameRange, message, code));
    let body = [];
    if (this.followingIndented(i, line.indent)) {
      body = this.parseBlock(line.indent);
    } else {
      this.report('error', nameRange, `@hook ${hook.name || ''}: expected an indented body`.replace('  ', ' '), 'hook-body');
    }
    return { kind: 'hook', name: 'hook', hook, line: i, indent: line.indent, closeLine: i, nameRange, body, header };
  }

  parseInfo() {
    const start = this.idx;
    const line = this.lines[start];
    const nameRange = span(start, line.indent + 1, line.indent + 5);
    const tail = line.text.slice(5).trim();
    if (tail && !tail.startsWith('#')) {
      this.report('error', nameRange, '@info: use an indented metadata block without parentheses or inline arguments', 'info-syntax');
    }
    if (line.indent !== 0) {
      this.report('error', nameRange, '@info must be at the top of the file', 'info-placement');
    }
    const args = [];
    let blockIndent = null;
    let end = start;
    this.idx++;
    while (this.idx < this.lines.length) {
      const item = this.lines[this.idx];
      if (!item.text || item.text.startsWith('#')) {
        this.idx++;
        continue;
      }
      if (item.indent <= line.indent) break;
      if (blockIndent === null) blockIndent = item.indent;
      if (item.indent !== blockIndent) {
        this.report('error', span(this.idx, 0, item.indent), '@info: metadata options must have the same indentation', 'info-indent');
      }
      let quote = null;
      for (const ch of item.text) {
        if (quote) {
          args.push(ch);
          if (ch === quote) quote = null;
        } else if (ch === '"' || ch === "'") {
          quote = ch;
          args.push(ch);
        } else if (ch === '#') {
          break;
        } else {
          if (ch === '(' || ch === ')') {
            this.report('error', span(this.idx, item.indent, item.raw.length), '@info: metadata blocks do not use parentheses', 'info-syntax');
          }
          args.push(ch);
        }
      }
      if (quote) {
        this.report('error', span(this.idx, item.indent, item.raw.length), '@info: unterminated literal', 'info-literal');
      }
      args.push(' ');
      end = this.idx++;
    }
    const header = this.lines.slice(start, end + 1).map((item) => item.raw).join('\n');
    return { kind: 'macro-call', name: 'info', line: start, indent: line.indent, closeLine: end, nameRange, args: args.join('').trim(), header };
  }

  followingIndented(index, indent) {
    for (let i = index + 1; i < this.lines.length; i++) {
      const line = this.lines[i];
      if (!line.text || line.text.startsWith('#')) continue;
      return line.indent > indent;
    }
    return false;
  }

  mergeFlagAliases(tokens) {
    const out = [];
    const isFlag = (token) => token && token.text.startsWith('-');
    let i = 0;
    while (i < tokens.length) {
      if (isFlag(tokens[i]) && tokens[i + 1] && tokens[i + 1].text === '/' && isFlag(tokens[i + 2])) {
        const aliases = [tokens[i]];
        i += 2;
        while (isFlag(tokens[i])) {
          aliases.push(tokens[i]);
          if (tokens[i + 1] && tokens[i + 1].text === '/' && isFlag(tokens[i + 2])) {
            i += 2;
            continue;
          }
          break;
        }
        const names = [];
        let suffix = '';
        aliases.forEach((alias, idx) => {
          const typeAt = alias.text.indexOf('<');
          const eq = alias.text.indexOf('=');
          if (typeAt >= 0 && (eq < 0 || typeAt < eq)) {
            names.push(alias.text.slice(0, typeAt));
            if (idx === aliases.length - 1) suffix = alias.text.slice(typeAt);
          } else {
            const dots = alias.text.endsWith('...');
            const bare = alias.text.replace(/\.\.\.$/, '');
            if (eq >= 0) {
              names.push(bare.slice(0, eq));
              if (idx === aliases.length - 1) suffix = bare.slice(eq) + (dots ? '...' : '');
            } else {
              names.push(bare);
              if (dots && idx === aliases.length - 1) suffix = '...';
            }
          }
        });
        const first = aliases[0];
        const last = aliases[aliases.length - 1];
        out.push({ text: names.join('|') + suffix, line: first.line, col: first.col, end: last.end, endLine: last.endLine });
        i += 1;
        continue;
      }
      out.push(tokens[i]);
      i += 1;
    }
    return out;
  }

  tokenizeParams(chars) {
    const tokens = [];
    let word = null;
    let inType = null;
    let braceDepth = 0;
    let quote = null;
    let escaped = false;
    const extend = (c) => {
      word.text += c.ch;
      word.end = c.col + 1;
      word.endLine = c.line;
    };
    const begin = (c) => ({ text: '', line: c.line, col: c.col, end: c.col, endLine: c.line });
    const flush = () => {
      if (word) tokens.push(word);
      word = null;
    };
    for (const c of chars) {
      if (escaped) {
        if (!word) word = begin(c);
        extend(c);
        escaped = false;
      } else if (quote) {
        if (!word) word = begin(c);
        extend(c);
        if (c.ch === '\\' && quote.ch !== "'") escaped = true;
        else if (c.ch === quote.ch) quote = null;
      } else if (c.ch === '\\') {
        if (!word) word = begin(c);
        extend(c);
        escaped = true;
      } else if (c.ch === '"' || c.ch === "'") {
        if (!word) word = begin(c);
        extend(c);
        quote = c;
      } else if (inType) {
        extend(c);
        if (c.ch === '{' || c.ch === '(') braceDepth++;
        else if (c.ch === '}' || c.ch === ')') braceDepth--;
        else if (c.ch === '>' && braceDepth === 0) inType = null;
      } else if (c.ch === '<') {
        if (!word && tokens.length && !PARAM_PUNCTUATION.has(tokens[tokens.length - 1].text)) word = tokens.pop();
        if (!word) word = begin(c);
        extend(c);
        inType = c;
        braceDepth = 0;
      } else if (PARAM_PUNCTUATION.has(c.ch)) {
        flush();
        word = begin(c);
        extend(c);
        flush();
      } else if (/\s/.test(c.ch)) {
        flush();
      } else {
        if (!word) word = begin(c);
        extend(c);
      }
    }
    if (quote) this.report('error', span(quote.line, quote.col, quote.col + 1), `Unclosed ${quote.ch} in parameter default`, 'param');
    if (inType) this.report('error', span(inType.line, inType.col, inType.col + 1), "Unclosed '<' in parameter type", 'param');
    flush();
    return tokens;
  }

  parseParamSequence(tokens, state) {
    const items = [];
    while (state.pos < tokens.length && tokens[state.pos].text !== ']') items.push(this.parseParamAlternatives(tokens, state));
    return items;
  }

  parseParamAlternatives(tokens, state) {
    const options = [this.parseParamItem(tokens, state)];
    while (state.pos < tokens.length && tokens[state.pos].text === '|') {
      state.pos++;
      options.push(this.parseParamItem(tokens, state));
    }
    return options.length > 1 ? { kind: 'exclusive', options } : options[0];
  }

  parseParamItem(tokens, state) {
    const token = tokens[state.pos];
    if (!token) {
      const last = tokens[tokens.length - 1];
      this.report('error', tokenRange(last), `Expected a parameter after '${last.text}'`, 'param');
      return { kind: 'invalid' };
    }
    state.pos++;
    if (token.text !== '[') return this.parseParam(token);
    const params = this.parseParamSequence(tokens, state);
    if (state.pos < tokens.length && tokens[state.pos].text === ']') {
      state.pos++;
    } else {
      this.report('error', tokenRange(token), "Missing ']' for this '['", 'param');
    }
    let repeat = false;
    if (state.pos < tokens.length && tokens[state.pos].text === '...') {
      repeat = true;
      state.pos++;
    }
    if (params.length === 1 && (params[0].kind === 'arg' || params[0].kind === 'opt' || params[0].kind === 'rest')) {
      return { ...params[0], optional: true, repeat: params[0].repeat || repeat };
    }
    return { kind: 'group', optional: true, repeat, params, token };
  }

  parseParam(token) {
    let text = token.text;
    if (text === '@inherit') return { kind: 'inherit', token };
    const repeat = text.endsWith('...');
    if (repeat) text = text.slice(0, -3);
    let typeText = '';
    const bounds = findTypeBounds(text);
    if (bounds && bounds[1] > bounds[0]) {
      typeText = text.slice(bounds[0] + 1, bounds[1]);
      text = text.slice(0, bounds[0]) + text.slice(bounds[1] + 1);
    }
    let defaultValue = null;
    const typedDefault = splitTypeDefault(typeText);
    if (typedDefault) {
      typeText = typedDefault[0];
      defaultValue = typedDefault[1];
    }
    const eq = text.indexOf('=');
    if (eq >= 0) {
      defaultValue = text.slice(eq + 1);
      text = text.slice(0, eq);
    }
    const isRest = text.startsWith('*');
    if (isRest) text = text.slice(1);
    const flags = text.split('|').filter(Boolean);
    const isOpt = Boolean(flags.length) && flags[0].startsWith('-');
    const valid = isRest
      ? flags.length === 1 && PARAM_NAME.test(text)
      : isOpt
        ? flags.every((flag) => FLAG_NAME.test(flag))
        : flags.length === 1 && PARAM_NAME.test(text);
    if (!valid) {
      const message =
        token.text === '|' || token.text === ']'
          ? `Expected a parameter before '${token.text}'`
          : `Invalid parameter '${token.text}': expected name, -f, --flag, -s/--long, or *name, optionally followed by <type> and ...`;
      this.report('error', tokenRange(token), message, 'param');
      return { kind: 'invalid', token };
    }
    const name = (isOpt ? flags[0] : text).replace(/^-+/, '').replace(/-/g, '_');
    return {
      kind: isRest ? 'rest' : isOpt ? 'opt' : 'arg',
      name,
      names: isOpt ? flags.map(flagVar) : [name],
      flag: isOpt ? flags[0] : null,
      flags: isOpt ? flags : [],
      optional: false,
      repeat,
      datatype: parseType(typeText.trim() ? typeText : isRest ? 'any' : isOpt ? (defaultValue === null ? 'bool' : 'any') : 'str'),
      default: defaultValue,
      token,
    };
  }

  collectDefinitions(nodes) {
    for (const node of nodes) {
      if (node.kind !== 'define-type' && node.kind !== 'interface') continue;
      const what = node.kind === 'interface' ? 'interface' : 'type';
      const defined = node.kind === 'interface' ? this.interfaces : this.typeDefs;
      const prior = defined.get(node.name);
      if (prior) {
        this.report('error', node.nameRange, `@define: ${what} '${node.name}' is already defined on line ${prior.line + 1}`, 'define');
      } else {
        defined.set(node.name, node);
      }
    }
  }

  /**
   * The built-in type behind `info`, with the default its definitions bring.
   * `info.external` marks a name an import may define; nothing about it is checked.
   */
  resolveType(info, seen = []) {
    const name = customName(info);
    if (!name) return { info, default: null };
    const unchecked = (extra) => ({ info: { ...info, base: '', ...extra }, default: null });
    const definition = this.typeDefs.get(name);
    if (!definition) return this.hasImports ? unchecked({ external: true }) : { info, default: null };
    if (seen.includes(name)) return unchecked({ problem: `Type '${name}' is defined in terms of itself` });
    const inner = this.resolveType(definition.datatype, [...seen, name]);
    if (inner.info.problem) return unchecked({ problem: inner.info.problem });
    // A broken definition is reported where it is written.
    if (customName(inner.info)) return unchecked({ external: true });
    if (info.literals && inner.info.literals) return unchecked({ problem: `Type '${name}' already has a literal set` });

    const literals = inner.info.literals || info.literals;
    const literalSource = inner.info.literals ? inner.info : info;
    const isConst = info.isConst || inner.info.isConst;
    const isRef = info.isRef || inner.info.isRef;
    const modifiers = [...(isConst ? ['const'] : []), ...(isRef ? ['ref'] : [])];
    const base = inner.info.base;
    let description = [...modifiers, base].join(' ');
    if (literals) {
      const [open, close] = literalSource.raw.includes('{') ? ['{', '}'] : ['(', ')'];
      description += ` ${open}${literals.join(' ')}${close}`;
    }
    return {
      info: { raw: info.raw, datatype: [...modifiers, base], literals, base, isConst, isRef, description, custom: name },
      default: definition.default ?? inner.default,
    };
  }

  resolveParams(params) {
    for (const p of params) {
      if (p.kind === 'group') this.resolveParams(p.params);
      else if (p.kind === 'exclusive') this.resolveParams(p.options);
      else if (p.datatype && !p.inherited) {
        const resolved = this.resolveType(p.datatype);
        if (resolved.info === p.datatype) continue;
        p.datatype = resolved.info;
        if (p.default === null && resolved.default !== null && !p.repeat && !resolved.info.isRef) {
          p.default = resolved.default;
          p.defaultFromType = true;
        }
      }
    }
  }

  /** The interface an `@inherit` line names, with its own members collected. */
  interfaceNamed({ name, range }) {
    const found = this.interfaces.get(name);
    if (!found) {
      if (!this.hasImports) this.report('error', range, `@inherit: unknown interface '${name}'`, 'interface');
      return null;
    }
    if (found.collecting) {
      this.report('error', range, `@inherit: interface '${name}' includes itself`, 'interface');
      return null;
    }
    if (!found.children) this.collectFunction(found, []);
    return found;
  }

  collectFunctions(nodes, chain) {
    for (const node of nodes) {
      if (isDefinition(node)) {
        // An interface may have been collected early by the first `@inherit` of it.
        if (!node.children) this.collectFunction(node, chain);
      } else {
        for (const child of childBlocks(node)) this.collectFunctions(child, chain);
      }
    }
  }

  collectFunction(node, chain) {
    node.parent = chain[chain.length - 1] || null;
    node.children = [];
    node.collecting = true;
    const applied = node.implements ? this.interfaceNamed(node.implements) : null;
    // With an unknown interface, parameters from an import may exist.
    node.open = Boolean((node.parent && node.parent.open) || (node.implements && !applied && this.hasImports));
    // What this definition implements: a named interface, and any member it overrides.
    const bases = [...(applied ? [applied] : []), ...(node.overrides || [])];

    const own = node.params.flatMap((param) => {
      if (param.kind !== 'inherit') return [param];
      if (node.parent) return node.parent.params;
      this.report('error', tokenRange(param.token), '@inherit requires a parent command or function', 'param');
      return [];
    });
    this.resolveParams(own);
    node.params = [...bases.flatMap((base) => inheritedParams(base.params)), ...own];
    node.leaves = leavesOf(node.params);
    if (node.parent) node.parent.children.push(node);
    this.functions.push(node);
    const template = node.kind === 'interface' || chain.some((outer) => outer.kind === 'interface');
    if (!template && (node.kind === 'function' || !chain.length)) this.callable.set(node.name, node);

    const inherited = new Map();
    for (const base of bases) {
      for (const member of base.children) {
        const override = node.body.find((child) => child.kind === member.kind && child.name === member.name);
        if (override) (override.overrides = override.overrides || []).push(member);
        else inherited.set(`${member.kind} ${member.name}`, member);
      }
    }
    this.collectFunctions(node.body, [...chain, node]);
    for (const member of inherited.values()) {
      node.children.push(member);
      if (!template && member.kind === 'function' && !this.callable.has(member.name)) this.callable.set(member.name, member);
    }
    node.collecting = false;
  }

  commandChild(parent, name) {
    return (parent.children || []).find((child) => child.kind === 'command' && child.name === name) || null;
  }

  resolveCommandPath(segments) {
    if (!segments.length) return null;
    let node = this.callable.get(segments[0]);
    if (!node) return null;
    let depth = 1;
    while (depth < segments.length) {
      const child = this.commandChild(node, segments[depth]);
      if (!child) break;
      node = child;
      depth++;
    }
    return { node, depth };
  }

  checkWhitespace() {
    let style = null;
    this.lines.forEach((line, i) => {
      if (!line.text || line.text.startsWith('#')) return;
      const lead = line.raw.slice(0, line.raw.length - line.raw.trimStart().length);
      if (lead.includes('\t') && lead.includes(' ')) {
        this.report('warning', span(i, 0, lead.length), 'Mixed tabs and spaces: the compiler counts a tab as a single column', 'indent-style');
      } else if (lead) {
        const current = lead[0] === '\t' ? 'tabs' : 'spaces';
        if (!style) {
          style = { kind: current, line: i };
        } else if (current !== style.kind) {
          this.report(
            'warning',
            span(i, 0, lead.length),
            `Indented with ${current}, but line ${style.line + 1} uses ${style.kind}: the compiler counts a tab as a single column`,
            'indent-style',
          );
        }
      }
      const trimmed = line.raw.trimEnd().length;
      if (trimmed < line.raw.length) {
        this.report(
          'warning',
          span(i, trimmed, line.raw.length),
          'Trailing whitespace: the compiler counts it as indentation, which can break block nesting',
          'trailing-whitespace',
        );
      }
    });
  }

  check(nodes, scope) {
    for (const node of nodes) this.checkNode(node, scope);
  }

  checkNode(node, scope) {
    switch (node.kind) {
      case 'if':
        for (const branch of node.branches) {
          this.checkCondition(branch.line, branch.col, branch.condition, scope, branch.keyword);
          this.checkBody(branch, branch.keyword, scope);
        }
        if (node.else) this.checkBody(node.else, 'else', scope);
        break;
      case 'for':
        this.checkCondition(node.line, node.col, node.items, scope, 'for');
        this.defineVariable({ name: node.var, line: node.line, nameRange: node.varRange });
        this.checkBody(node, 'for', scope);
        break;
      case 'while':
        this.checkCondition(node.line, node.col, node.condition, scope, 'while');
        this.checkBody(node, 'while', scope);
        break;
      case 'case':
        this.checkCondition(node.line, node.col, node.subject, scope, 'case');
        if (!node.arms.length) {
          this.report('warning', this.keywordRange(node.line, 'case'), "Empty 'case' block: indent the 'pattern)' arms that belong to it", 'empty-block');
        }
        for (const arm of node.arms) this.check(arm.body, { ...scope, inBlock: true });
        break;
      case 'echo':
        this.checkText(this.valueSegments(node, node.col), scope, { calls: 'substitution' });
        break;
      case 'declaration':
        node.datatype = this.resolveType(node.datatype).info;
        this.validateType(node.datatype, node.typeRange);
        this.types.set(node.name, node.datatype);
        this.defineVariable(node);
        break;
      case 'assignment':
        this.checkAssignment(node, scope);
        break;
      case 'function':
      case 'command':
      case 'interface':
        this.checkFunction(node, scope);
        break;
      case 'define-type':
        this.checkDefinedType(node);
        break;
      case 'hook':
        this.checkHook(node, scope);
        break;
      case 'bash':
        this.checkBash(node, scope);
        break;
      case 'orphan':
        this.check(node.body, scope);
        break;
    }
  }

  checkHook(node, scope) {
    const owner = scope.fnChain[scope.fnChain.length - 1];
    if (HOOKS[node.hook.name] && HOOKS[node.hook.name].install) {
      if (scope.inBlock || owner) {
        this.report('error', node.nameRange, `@hook ${node.hook.name} is only allowed at the top level of a file`, 'hook-placement');
      }
    } else if (scope.inBlock || (owner && owner.kind !== 'command' && owner.kind !== 'interface')) {
      const where = scope.inBlock ? 'only allowed at the top level of a file or directly inside a command' : 'only allowed directly inside a command';
      this.report('error', node.nameRange, `@hook is ${where}`, 'hook-placement');
    }
    this.check(node.body, { ...scope, inBlock: true });
  }

  checkBody(owner, keyword, scope) {
    if (!owner.body.length) {
      this.report('warning', this.keywordRange(owner.line, keyword), `Empty '${keyword}' block: indent the lines that belong to it`, 'empty-block');
    }
    this.check(owner.body, { ...scope, inBlock: true });
  }

  checkCondition(line, col, text, scope, keyword) {
    const target = { for: 'item list', case: 'value' }[keyword] || 'condition';
    this.checkText([{ line, col, text }], scope, {
      calls: 'substitution',
      comment: `Comments after '${keyword}' are compiled into the ${target} and break it: move the comment to its own line`,
    });
  }

  checkDefinedType(node) {
    const resolved = this.resolveType(node.datatype, [node.name]);
    this.validateType(resolved.info, node.typeRange);
    const value = node.default ?? resolved.default;
    const literal = value === null ? null : literalValue(value);
    if (node.default !== null && literal !== null && literal !== '' && hasTypeTest(resolved.info) && !accepts(literal, resolved.info)) {
      this.report('error', node.typeRange, `Default ${value} is not a valid ${resolved.info.description}`, 'param-default');
    }
  }

  checkAssignment(node, scope) {
    let info = node.datatype && this.resolveType(node.datatype).info;
    if (info) {
      node.datatype = info;
      this.validateType(info, node.typeRange);
      this.types.set(node.name, info);
    } else {
      info = this.types.get(node.name) || null;
      if (info && info.isConst) {
        const declared = this.variables.get(node.name);
        const where = declared ? ` (declared on line ${declared.line + 1})` : '';
        this.report('error', node.nameRange, `Cannot reassign const '${node.name}'${where}`, 'const-reassign');
      }
      if (/^\s/.test(node.value)) {
        this.report(
          'warning',
          span(node.line, node.valueCol - 1, node.valueCol + node.value.length - node.value.trimStart().length),
          `Space after '=': this runs '${node.value.trim().split(/\s+/)[0]}' as a command with ${node.name} set to an empty string`,
          'spaced-assignment',
        );
      }
    }
    this.defineVariable(node);

    const valueRange = span(node.line, node.valueCol, node.valueCol + node.value.length);
    if (info) {
      const value = classifyValue(node.value);
      if (info.isRef && (value.kind === 'list' || value.kind === 'dict')) {
        this.report('warning', valueRange, `ref expects a variable name, not a ${value.kind}`, 'type-mismatch');
      } else if (!info.isRef && (value.kind === 'list' || value.kind === 'dict') && SCALARS.includes(info.base)) {
        this.report('warning', valueRange, `A ${value.kind} is assigned to '${node.name}', which is declared as <${info.description}>`, 'type-mismatch');
      } else if (!info.isRef && info.base === 'list' && value.kind === 'dict') {
        this.report('warning', valueRange, `Key=value pairs are assigned to '${node.name}', which is declared as a list`, 'type-mismatch');
      } else if (!info.isRef && info.base === 'dict' && value.kind === 'list' && value.items.length) {
        this.report('warning', valueRange, `Dict values must be key=value pairs, e.g. (a=1 b=2)`, 'type-mismatch');
      } else if (!info.isRef && value.kind === 'scalar' && hasTypeTest(info)) {
        const literal = literalValue(node.value);
        if (literal !== null && !accepts(literal, info)) {
          this.report('error', valueRange, `${node.name}: expected ${info.description}, received ${node.value}`, 'type-mismatch');
        }
      }
    }
    this.checkText(this.valueSegments(node, node.valueCol), scope, { calls: 'substitution' });
  }

  checkFunction(node, scope) {
    const label = functionLabel(node);
    if (node.kind === 'command' && scope.inBlock) {
      this.report(
        'warning',
        node.nameRange,
        `Command '${label}' is inside an if/for/while/case block and will be ignored by the compiler: define commands at the top level or directly inside another function`,
        'nested-command',
      );
    }
    const keyOf = (fn, name) => (fn.kind === 'interface' ? `@${fn.name}` : name);
    const key = [...scope.fnChain.map((f) => keyOf(f, f.name)), keyOf(node, label)].join(' ');
    // Duplicate interfaces are reported with the other definitions.
    const prior = node.kind !== 'interface' && this.definedFunctions.get(key);
    if (prior) {
      this.report('warning', node.nameRange, `'${label}' is already defined on line ${prior.line + 1}`, 'duplicate-function');
    } else {
      this.definedFunctions.set(key, node);
    }
    this.checkParams(node);
    // An interface may declare only parameters, and an implementation may add nothing.
    const filled = node.kind === 'interface' || node.implements || node.overrides || (node.parent && node.parent.open);
    if (!node.body.length && !filled) {
      this.report('warning', node.nameRange, `'${label}' has an empty body: indent the lines that belong to it`, 'empty-block');
    }
    this.check(node.body, { fnChain: [...scope.fnChain, node], inBlock: false });
  }

  checkParams(node) {
    const seen = new Map();
    let rest = null;
    for (const leaf of node.leaves) {
      const range = tokenRange(leaf.token);
      const prior = seen.get(leaf.name);
      if (prior) {
        this.report('error', range, `Duplicate parameter '${leaf.name}' (already declared on line ${prior.token.line + 1})`, 'duplicate-param');
      } else {
        seen.set(leaf.name, leaf);
      }
      if (leaf.inherited) {
        if (leaf.kind === 'arg' && !rest && leaf.array) rest = leaf;
        if (!(leaf.kind === 'opt' && leaf.datatype.base === 'bool' && !leaf.datatype.isRef) && !leaf.array) {
          this.types.set(leaf.name, leaf.datatype);
        }
        continue;
      }
      this.validateType(leaf.datatype, range);
      if (leaf.datatype.isRef && (leaf.array || leaf.kind === 'rest')) {
        this.report('error', range, 'ref parameters cannot be repeatable', 'param');
      }
      // A default from a type definition is checked there, except against a bool option.
      if (leaf.default !== null && !leaf.defaultFromType) {
        if (leaf.array) {
          this.report('warning', range, 'Defaults are ignored for repeatable parameters', 'param-default');
        } else {
          const literal = literalValue(leaf.default);
          // An empty default means no value, which is never checked.
          if (literal !== null && literal !== '' && !leaf.datatype.isRef && hasTypeTest(leaf.datatype) && !accepts(literal, leaf.datatype)) {
            this.report('error', range, `Default ${leaf.default} is not a valid ${leaf.datatype.description}`, 'param-default');
          }
        }
      }
      if (leaf.kind === 'arg') {
        if (rest) {
          this.report(
            'warning',
            range,
            `'${leaf.name}' comes after the repeatable argument '${rest.name}...' and will never receive its own value`,
            'param-order',
          );
        } else if (leaf.array) {
          rest = leaf;
        }
      }
      if (!(leaf.kind === 'opt' && leaf.datatype.base === 'bool' && !leaf.datatype.isRef) && !leaf.array) {
        this.types.set(leaf.name, leaf.datatype);
      }
    }
    const walk = (params) => {
      for (const p of params) {
        if (p.kind === 'group') {
          if (!p.params.length) this.report('warning', tokenRange(p.token), 'Empty optional group', 'param');
          walk(p.params);
        } else if (p.kind === 'exclusive') {
          walk(p.options);
        }
      }
    };
    walk(node.params);
    const stars = node.leaves.filter((leaf) => leaf.kind === 'rest');
    if (stars.length > 1) {
      for (const leaf of stars.slice(1)) {
        this.report('error', tokenRange(leaf.token), 'Only one *param is allowed', 'param');
      }
    } else if (stars.length === 1 && node.leaves[node.leaves.length - 1] !== stars[0]) {
      this.report('error', tokenRange(stars[0].token), `'*${stars[0].name}' must be the last parameter`, 'param-order');
    }
  }

  checkBash(node, scope) {
    const i = node.line;
    const t = node.text;
    let m;
    if ((m = RE.closer.exec(t))) {
      this.report('error', this.keywordRange(i, m[1]), `Unexpected '${m[1]}': blocks are closed by indentation, so remove this line`, 'block-closer');
    } else if ((m = RE.bareCondition.exec(t))) {
      this.report('error', this.lineRange(i), `'${m[1]}' needs a ${m[1] === 'case' ? 'value to match' : 'condition'}`, 'missing-condition');
    } else if (RE.badFor.test(t)) {
      this.report('error', this.lineRange(i), "Expected 'for <name> in <items>'", 'bad-for');
    } else if ((m = RE.spacedAssignment.exec(t))) {
      this.report(
        'warning',
        this.lineRange(i),
        `Spaces around '=' make this run '${m[1]}' as a command: write ${m[1]}${m[2] || ''}=value`,
        'spaced-assignment',
      );
    }
    const segments = node.lines.map((idx) => ({ line: idx, col: this.lines[idx].indent, text: this.lines[idx].text }));
    const joined = segments.map((s) => s.text).join('\n');
    this.checkText(segments, scope, { calls: 'command', quotes: !RE.heredoc.test(joined) });
  }

  checkText(segments, scope, opts) {
    const text = segments.map((s) => s.text).join('\n');
    const at = (offset) => {
      let o = offset;
      for (const s of segments) {
        if (o <= s.text.length) return position(s.line, s.col + o);
        o -= s.text.length + 1;
      }
      const last = segments[segments.length - 1];
      return position(last.line, last.col + last.text.length);
    };
    const rangeAt = (a, b) => ({ start: at(a), end: at(b) });
    const scanned = scanShell(text);

    if (opts.quotes !== false && scanned.unterminated) {
      const { kind, index } = scanned.unterminated;
      this.report('warning', rangeAt(index, index + 1), `Unterminated ${kind === 'sq' ? 'single' : 'double'} quote`, 'unterminated-quote');
    }
    if (opts.comment && scanned.comments.length) {
      const [start, end] = scanned.comments[0];
      this.report('warning', rangeAt(start, end), opts.comment, 'trailing-comment');
    }
    const inComment = (index) => scanned.comments.some(([a, b]) => index >= a && index < b);

    for (const m of text.matchAll(RE.optionRef)) {
      if (inComment(m.index)) continue;
      const [full, dashes, rawName] = m;
      const name = rawName.replace(/-/g, '_');
      const range = rangeAt(m.index, m.index + full.length);
      if (!scope.fnChain.length) {
        if (dashes === '--') this.report('warning', range, `'${full}' refers to an option, but is used outside of a function`, 'unknown-option-ref');
        continue;
      }
      const known = scope.fnChain.some((fn) => fn.open || fn.leaves.some((leaf) => paramNames(leaf).includes(name)));
      if (!known) {
        const fn = scope.fnChain[scope.fnChain.length - 1];
        this.report('warning', range, `'${full}' does not match any parameter of '${fn.name}'`, 'unknown-option-ref');
      }
    }

    this.checkCalls(text, scanned.mask, rangeAt, opts.calls === 'command');
  }

  checkCalls(text, mask, rangeAt, allowStart) {
    for (const m of mask.matchAll(new RegExp(FUNCTION_NAME, 'g'))) {
      const root = this.callable.get(m[0]);
      if (!root) continue;
      const before = mask[m.index - 1];
      if (before !== undefined && /[\w$.\-{/]/.test(before)) continue;
      const after = mask[m.index + m[0].length];
      if (after !== undefined && !/[\s;&|)`]/.test(after)) continue;
      const prev = mask.slice(0, m.index).replace(/[ \t]+$/, '');
      const prevChar = prev[prev.length - 1];
      const commandPosition = prevChar === undefined ? allowStart : /[;&|(`\n]/.test(prevChar);
      if (!commandPosition) continue;

      const start = m.index;
      const term = mask.slice(start).search(/[;&|)`\n]/);
      const end = term < 0 ? mask.length : start + term;
      const callText = text.slice(start, end);
      const callMask = mask.slice(start, end);
      const parts = words(callMask);
      if (!parts.length || parts[0].text !== m[0]) continue;

      let fn = root;
      let depth = 1;
      const segments = [{ name: root.name, index: start + parts[0].index, length: parts[0].text.length }];
      while (depth < parts.length) {
        const part = parts[depth];
        if (part.text.startsWith('-')) break;
        const child = this.commandChild(fn, part.text);
        if (!child) break;
        segments.push({ name: child.name, index: start + part.index, length: part.text.length });
        fn = child;
        depth++;
      }

      for (const segment of segments) {
        const range = rangeAt(segment.index, segment.index + segment.length);
        this.callSegments.push({
          name: segment.name,
          range,
          line: range.start.line,
          start: range.start.character,
          length: segment.length,
        });
      }

      if (!fn.leaves.length || fn.open) continue;
      const argsStart = start + parts[depth - 1].index + parts[depth - 1].text.length;
      this.checkCallArgs(fn, text, argsStart, end, rangeAt);
    }
  }

  checkCallArgs(fn, text, start, end, rangeAt) {
    const flags = new Map();
    for (const leaf of fn.leaves) {
      if (leaf.kind !== 'opt') continue;
      for (const flag of leaf.flags.length ? leaf.flags : [leaf.flag]) flags.set(flag, leaf);
    }
    const args = words(text.slice(start, end)).map((w) => ({ text: w.text, index: start + w.index }));
    for (let k = 0; k < args.length; k++) {
      const arg = args[k];
      if (arg.text === '--') break;
      if (!/^-./.test(arg.text) || /[$`"']/.test(arg.text)) continue;
      const range = rangeAt(arg.index, arg.index + arg.text.length);
      const eq = /^(--?[A-Za-z_][A-Za-z0-9_-]*)=/.exec(arg.text);
      if (eq && flags.has(eq[1])) {
        this.report('warning', range, `Write '${eq[1]} <value>' instead of '${arg.text}': '=' is not supported`, 'unknown-option');
        continue;
      }
      const leaf = flags.get(arg.text);
      if (!leaf) {
        if (fn.leaves.some((item) => item.kind === 'rest')) continue;
        this.report('warning', range, `Unknown option '${arg.text}' for '${fn.name}'`, 'unknown-option');
        continue;
      }
      if (leaf.datatype.base === 'bool' && !leaf.datatype.isRef && !leaf.array) continue;
      if (leaf.repeat) {
        while (k + 1 < args.length && !/^-./.test(args[k + 1].text)) k++;
      } else {
        k++;
      }
    }
  }

  validateType(info, range) {
    if (info.problem) return this.report('error', range, info.problem, 'type');
    if (info.external) return;
    const words = info.datatype;
    if (!words.length) return this.report('error', range, 'Missing type', 'type');
    const unknown = words.find((w) => !TYPE_WORDS.has(canonicalType(w)) && !TYPE_NAMES.includes(w));
    if (unknown && this.typeDefs.has(unknown)) {
      return this.report('error', range, `Custom type '${unknown}' cannot be combined with a built-in type`, 'type');
    }
    if (unknown) {
      return this.report(
        'error',
        range,
        `Unknown type '${unknown}': expected ${TYPE_NAMES.join(', ')}, optionally prefixed with const or ref`,
        'type',
      );
    }
    let rest = words[0] === 'const' ? words.slice(1) : words;
    if (rest.includes('const')) return this.report('error', range, "'const' must come first, e.g. <const int>", 'type');
    rest = rest[0] === 'ref' ? rest.slice(1) : rest;
    if (rest.includes('ref')) return this.report('error', range, "'ref' must come before the type, e.g. <ref list>", 'type');
    const [base, ...args] = rest;
    if (args.length) return this.report('error', range, `'${base}' does not take type arguments, e.g. <${base}>`, 'type');
    if (!info.literals) return;
    if (!SCALARS.includes(info.base)) return this.report('error', range, 'Allowed values can only be listed for str, int, float, and bool', 'type');
    if (!info.literals.length) return this.report('warning', range, 'Empty list of allowed values', 'type');
    const pattern = PATTERNS[info.base];
    if (!pattern) return;
    for (const literal of info.literals) {
      const value = literalValue(literal) ?? literal;
      if (!pattern.test(value)) this.report('error', range, `Allowed value '${literal}' is not a valid ${info.base}`, 'type');
    }
  }

  defineVariable(node) {
    if (this.variables.has(node.name)) return;
    this.variables.set(node.name, {
      name: node.name,
      line: node.line,
      range: node.nameRange,
      datatype: node.datatype || null,
    });
  }
}

const HOOKS = { exec: { variables: [] }, exit: { variables: ['code'] }, 'pre-install': { variables: [], install: true }, 'post-install': { variables: [], install: true } };

/** Validate the words after `@hook`; `fail(message, code)` reports a problem. */
function validateHook(words, fail) {
  const [name, ...rest] = words;
  const hook = { name: name || '', args: [] };
  if (!name) {
    fail('@hook: expected a hook name (exec, exit, pre-install, post-install)', 'hook-name');
    return hook;
  }
  if (!HOOKS[name]) {
    fail(`@hook: unknown hook '${name}'; expected exec, exit, pre-install, or post-install`, 'hook-name');
    return hook;
  }
  const raw = [];
  for (const word of rest) {
    if (word === '-a' || word === '--args') continue;
    else if (word.startsWith('-')) fail(`@hook ${name}: unknown option '${word}'`, 'hook-option');
    else raw.push(word);
  }
  const available = HOOKS[name].variables;
  for (const word of raw) {
    const [variable, alias = variable] = word.split('=', 2);
    if (!/^[A-Za-z_]\w*$/.test(variable) || !/^[A-Za-z_]\w*$/.test(alias)) {
      fail(`@hook ${name}: invalid argument '${word}'`, 'hook-arg');
    } else if (!available.includes(variable)) {
      fail(`@hook ${name}: unknown argument '${variable}' (available: ${available.join(', ') || 'none'})`, 'hook-arg');
    } else if (hook.args.some((arg) => arg.alias === alias)) {
      fail(`@hook ${name}: duplicate argument '${alias}'`, 'hook-arg');
    } else {
      hook.args.push({ variable, alias });
    }
  }
  return hook;
}

function childBlocks(node) {
  if (node.kind === 'if') return [...node.branches.map((b) => b.body), ...(node.else ? [node.else.body] : [])];
  if (node.kind === 'for' || node.kind === 'while' || node.kind === 'orphan' || node.kind === 'hook') return [node.body];
  if (node.kind === 'case') return node.arms.map((arm) => arm.body);
  return [];
}

function endLine(node) {
  let last = node.kind === 'bash' ? node.lines[node.lines.length - 1] : node.closeLine ?? node.line;
  if (node.kind === 'case') for (const arm of node.arms) last = Math.max(last, arm.line);
  const blocks = isDefinition(node) ? [node.body] : childBlocks(node);
  for (const block of blocks) {
    if (block.length) last = Math.max(last, endLine(block[block.length - 1]));
  }
  return last;
}

function functionLabel(node) {
  if (node.kind !== 'command') return node.name;
  return node.name ? `.${node.name}` : '.()';
}

function describeParam(leaf) {
  let text = leaf.kind === 'rest' ? `*${leaf.name}` : leaf.flags && leaf.flags.length ? leaf.flags.join('|') : leaf.flag || leaf.name;
  const bare = leaf.kind === 'opt' ? 'bool' : leaf.kind === 'rest' ? 'any' : 'str';
  if (leaf.datatype.description !== bare) text += `<${leaf.datatype.description}>`;
  if (leaf.repeat) text += '...';
  return leaf.optional ? `[${text}]` : text;
}

function buildSymbols(analyzer, nodes) {
  const symbols = [];
  const seen = new Set();
  const fullRange = (node) => {
    const last = endLine(node);
    return span(node.line, 0, analyzer.lines[last].raw.length, last);
  };
  const visit = (list) => {
    for (const node of list) {
      if (isDefinition(node)) {
        // Inherited parameters are written in the interface, outside this symbol.
        const params = node.leaves.filter((leaf) => !leaf.inherited).map((leaf) => ({
          name: leaf.kind === 'rest' ? `*${leaf.name}` : leaf.flags && leaf.flags.length > 1 ? leaf.flags.join('|') : leaf.flag || leaf.name,
          detail: leaf.datatype.description,
          kind: leaf.kind,
          range: tokenRange(leaf.token),
          selectionRange: tokenRange(leaf.token),
          children: [],
        }));
        symbols.push({
          name: functionLabel(node),
          detail: node.leaves.map(describeParam).join(' '),
          kind: node.kind,
          range: fullRange(node),
          selectionRange: node.nameRange,
          children: [...params, ...buildSymbols(analyzer, node.body)],
        });
      } else if (node.kind === 'define-type') {
        symbols.push({
          name: node.name,
          detail: `<${node.datatype.description}>`,
          kind: 'type',
          range: fullRange(node),
          selectionRange: node.nameRange,
          children: [],
        });
      } else if ((node.kind === 'declaration' || node.kind === 'assignment') && !seen.has(node.name)) {
        seen.add(node.name);
        symbols.push({
          name: node.name,
          detail: node.datatype ? `<${node.datatype.description}>` : '',
          kind: node.datatype && node.datatype.isConst ? 'constant' : 'variable',
          range: fullRange(node),
          selectionRange: node.nameRange,
          children: [],
        });
      } else {
        for (const block of childBlocks(node)) visit(block);
      }
    }
  };
  visit(nodes);
  return symbols;
}

function analyze(source) {
  const analyzer = new Analyzer(source).run();
  const functions = analyzer.functions.map((fn) => ({ fn, start: fn.line, end: endLine(fn) }));
  return {
    diagnostics: analyzer.diagnostics,
    symbols: buildSymbols(analyzer, analyzer.body),
    functions: analyzer.functions,
    imports: analyzer.imports,
    callable: [...analyzer.callable.values()].filter((fn) => fn.name),
    variables: analyzer.variables,
    callSegments: analyzer.callSegments,
    typeDefs: analyzer.typeDefs,
    interfaces: analyzer.interfaces,
    findFunction(name) {
      return analyzer.callable.get(name) || analyzer.functions.find((fn) => fn.name === name && fn.kind !== 'interface') || null;
    },
    resolveCommandPath(segments) {
      return analyzer.resolveCommandPath(segments);
    },
    commandChild(parent, name) {
      return analyzer.commandChild(parent, name);
    },
    functionChainAt(line) {
      return functions
        .filter((f) => f.start <= line && line <= f.end)
        .sort((a, b) => b.start - a.start)
        .map((f) => f.fn);
    },
  };
}

module.exports = { analyze, describeParam, scanShell, splitWords, paramNames, SCALARS, COLLECTIONS, TYPE_NAMES };
