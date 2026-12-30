-- Lightweight, line-based scan of a scrippo buffer. It is intentionally
-- forgiving: completion has to work on half-typed code.
local M = {}

local KEYWORDS = { ['if'] = true, elif = true, ['else'] = true, ['for'] = true, ['while'] = true, case = true }

local function indent_of(line)
  return #line:match('^[ \t]*')
end

local function is_blank(line)
  return line:match('^%s*$') ~= nil
end

--- Remove a trailing `#` comment that is outside of quotes.
function M.strip_comment(line)
  local quote
  for i = 1, #line do
    local c = line:sub(i, i)
    if quote then
      if c == quote then
        quote = nil
      end
    elseif c == '"' or c == "'" then
      quote = c
    elseif c == '#' and (i == 1 or line:sub(i - 1, i - 1):match('[%s;]')) then
      return line:sub(1, i - 1)
    end
  end
  return line
end

local function var_name(flag_or_name)
  return (flag_or_name:gsub('^%-+', ''):gsub('%-', '_'))
end

--- Remove `<type>` annotations and `=default` values (including quoted ones)
--- so only parameter names, flags, and structure tokens remain.
local function strip_param_types_and_defaults(inner)
  local out = {}
  local i = 1
  local len = #inner
  local in_type = false
  local type_depth = 0
  local in_default = false
  local quote
  local escaped = false
  while i <= len do
    local c = inner:sub(i, i)
    if escaped then
      escaped = false
    elseif quote then
      if c == '\\' and quote ~= "'" then
        escaped = true
      elseif c == quote then
        quote = nil
      end
    elseif c == '\\' then
      escaped = true
    elseif c == '"' or c == "'" then
      quote = c
    elseif in_type then
      if c == '{' or c == '(' then
        type_depth = type_depth + 1
      elseif c == '}' or c == ')' then
        type_depth = type_depth - 1
      elseif c == '>' and type_depth == 0 then
        in_type = false
        out[#out + 1] = ' '
      end
    elseif in_default then
      if c:match('[%s%[%]]') or c == '|' or c == '/' then
        in_default = false
        out[#out + 1] = c
      end
    elseif c == '<' then
      in_type = true
      type_depth = 0
      out[#out + 1] = ' '
    elseif c == '=' then
      in_default = true
      out[#out + 1] = ' '
    else
      out[#out + 1] = c
    end
    i = i + 1
  end
  return table.concat(out)
end

--- Parse the text between a header's parentheses into parameter leaves.
function M.parse_params(inner)
  local text = strip_param_types_and_defaults(inner):gsub('%.%.%.', ' '):gsub('[%[%]|]', ' '):gsub('/', ' / ')
  local leaves = {}
  local alias = false
  local last_opt
  for tok in text:gmatch('%S+') do
    if tok == '/' then
      alias = true
    elseif tok:sub(1, 1) == '-' and tok:match('^%-%-?[%w_][%w_-]*$') then
      if alias and last_opt then
        table.insert(last_opt.flags, tok)
      else
        last_opt = { kind = 'opt', flags = { tok } }
        table.insert(leaves, last_opt)
      end
      alias = false
    elseif tok:match('^%*[%a_][%w_-]*$') then
      table.insert(leaves, { kind = 'arg', name = tok:sub(2), rest = true })
      alias = false
      last_opt = nil
    elseif tok:match('^[%a_][%w_-]*$') then
      table.insert(leaves, { kind = 'arg', name = tok })
      alias = false
      last_opt = nil
    else
      alias = false
    end
  end
  for _, leaf in ipairs(leaves) do
    if leaf.kind == 'opt' then
      local long
      for _, flag in ipairs(leaf.flags) do
        if flag:sub(1, 2) == '--' then
          long = long or flag
        end
      end
      leaf.var = var_name(long or leaf.flags[1])
    else
      leaf.var = leaf.name:gsub('%-', '_')
    end
  end
  return leaves
end

function M.describe_param(leaf)
  if leaf.kind == 'opt' then
    return table.concat(leaf.flags, ' / ')
  end
  return (leaf.rest and '*' or '') .. leaf.name
end

local function parse_type(text)
  local words = {}
  -- Words inside a literal set, and any default, are values rather than type words.
  for w in text:match('^[^{(=]*'):gmatch('[%w_]+') do
    words[#words + 1] = w
  end
  local is_const = false
  local base
  for _, w in ipairs(words) do
    if w == 'const' then
      is_const = true
    elseif not base then
      base = w
    end
  end
  -- A braced literal set with no kind is a string set: `{a b}` is `str {a b}`.
  if (not base or base == 'ref') and text:match('^[^(=]*{') then
    base = 'str'
  end
  return { is_const = is_const, base = base or (is_const and 'any' or nil), text = vim.trim((text:gsub('=.*$', ''))) }
end

local function collect_header(lines, start, rest)
  local depth = 0
  local quote
  local parts = {}
  local i = start
  local text = rest
  while true do
    local clean = M.strip_comment(text)
    local piece = {}
    local escaped = false
    for pos = 1, #clean do
      local c = clean:sub(pos, pos)
      if escaped then
        piece[#piece + 1] = c
        escaped = false
      elseif quote then
        piece[#piece + 1] = c
        if c == '\\' and quote ~= "'" then
          escaped = true
        elseif c == quote then
          quote = nil
        end
      elseif c == '"' or c == "'" then
        quote = c
        piece[#piece + 1] = c
      elseif c == '(' then
        depth = depth + 1
        if depth > 1 then
          piece[#piece + 1] = c
        end
      elseif c == ')' then
        depth = depth - 1
        if depth == 0 then
          parts[#parts + 1] = table.concat(piece)
          return table.concat(parts, ' '), i
        end
        piece[#piece + 1] = c
      elseif depth >= 1 then
        piece[#piece + 1] = c
      end
    end
    parts[#parts + 1] = table.concat(piece)
    i = i + 1
    if i > #lines then
      return table.concat(parts, ' '), #lines, true
    end
    text = lines[i]
  end
end

--- Apply `@define interface` members to the definitions that `@inherit` them:
--- parameters add up, and nested definitions merge by name.
local function apply_interfaces(result)
  for _, def in ipairs(result.defs) do
    def.members = {}
    def.template = def.kind == 'interface' or (def.parent and def.parent.template) or false
    if def.parent then
      table.insert(def.parent.members, def)
    end
  end

  local resolve
  resolve = function(def)
    -- false while in progress, so an interface that includes itself stops.
    if def.resolved ~= nil then
      return
    end
    def.resolved = false
    local bases = {}
    local interface = def.implements and result.interfaces[def.implements]
    if interface and interface.resolved ~= false then
      resolve(interface)
      bases[#bases + 1] = interface
    end
    vim.list_extend(bases, def.overrides or {})
    if #bases > 0 then
      local leaves = {}
      for _, base in ipairs(bases) do
        vim.list_extend(leaves, base.leaves)
      end
      def.leaves = vim.list_extend(leaves, def.leaves)
    end

    local own = vim.list_slice(def.members)
    local inherited = {}
    for _, base in ipairs(bases) do
      for _, member in ipairs(base.members) do
        local overridden = false
        for _, child in ipairs(own) do
          if child.name == member.name and child.kind == member.kind then
            child.overrides = child.overrides or {}
            table.insert(child.overrides, member)
            overridden = true
            break
          end
        end
        if not overridden then
          inherited[#inherited + 1] = member
        end
      end
    end
    for _, child in ipairs(own) do
      resolve(child)
    end
    vim.list_extend(def.members, inherited)
    def.resolved = true
  end

  for _, def in ipairs(result.defs) do
    if not def.parent then
      resolve(def)
    end
  end

  -- A function written in an interface exists once something implements it.
  for _, def in ipairs(result.defs) do
    if not def.template then
      for _, member in ipairs(def.members) do
        if member.kind == 'function' then
          member.implemented = true
        end
      end
    end
  end
end

--- Scan buffer lines (1-based rows). Returns the analysis table.
function M.analyze(lines)
  local result = {
    imports = {},
    defs = {},
    variables = {},
    types = {},
    interfaces = {},
  }

  local function add_var(name, line, typ)
    if not result.variables[name] then
      result.variables[name] = { name = name, line = line, type = typ }
    end
  end

  -- Set by an `@inherit name` line for the definition below it.
  local implements

  local i = 1
  while i <= #lines do
    local line = lines[i]
    local code = M.strip_comment(line)
    local ws, dot, name, rest = code:match('^([ \t]*)(%.?)([%a_][%w_-]*)(%(.*)$')
    if not ws then
      ws, dot, rest = code:match('^([ \t]*)(%.)(%(.*)$')
      name = ''
    end
    local macro_ws, macro_name, macro_rest = code:match('^([ \t]*)@([%a_][%w_]*)(%(.*)$')
    local interface_ws, interface_name = code:match('^([ \t]*)@define%s+interface%s+([%a_][%w_-]*)%(')
    local type_name, type_spec = code:match('^%s*@define%s+type%s+([%a_][%w_]*)%s*<(.*)>')
    local applied = code:match('^%s*@inherit%s+([%a_][%w_-]*)%s*$')

    if applied then
      implements = applied
    elseif type_name then
      result.types[type_name] = { name = type_name, line = i, text = type_spec }
    elseif interface_name then
      local inner, close = collect_header(lines, i, line:sub(line:find('(', 1, true)))
      local def = {
        name = interface_name,
        kind = 'interface',
        line = i,
        close = close,
        indent = #interface_ws,
        leaves = M.parse_params(inner),
        header = ('@define interface ' .. interface_name .. '(' .. vim.trim(inner) .. ')'),
      }
      table.insert(result.defs, def)
      result.interfaces[interface_name] = def
      i = close
    elseif macro_name then
      local _, close = collect_header(lines, i, line:sub(#macro_ws + #macro_name + 2))
      i = close
    elseif ws and not (dot == '' and KEYWORDS[name]) then
      local inner, close = collect_header(lines, i, line:sub(#ws + #dot + #name + 1))
      local def = {
        name = name,
        kind = dot == '.' and 'command' or 'function',
        line = i,
        close = close,
        indent = #ws,
        leaves = M.parse_params(inner),
        header = (dot .. name .. '(' .. vim.trim(inner) .. ')'),
        implements = implements,
      }
      implements = nil
      table.insert(result.defs, def)
      i = close
    else
      local import = code:match('^%s*@import%s+(.+)$')
      if import then
        table.insert(result.imports, import)
      end
      local decl, type_text = code:match('^%s*([%a_][%w_]*)<([^<>]*)>')
      if decl then
        add_var(decl, i, parse_type(type_text))
      else
        local assigned = code:match('^%s*([%a_][%w_]*)=')
        if assigned then
          add_var(assigned, i)
        end
      end
      local loop_var = code:match('^%s*for%s+([%a_][%w_]*)%s+in%f[%s%z]')
      if loop_var then
        add_var(loop_var, i)
      end
      for target in code:gmatch('%s%-%-?v%s+([%a_][%w_]*)') do
        add_var(target, i)
      end
    end
    i = i + 1
  end

  for _, def in ipairs(result.defs) do
    local last = def.close
    for k = def.close + 1, #lines do
      if not is_blank(lines[k]) then
        if indent_of(lines[k]) <= def.indent then
          break
        end
        last = k
      end
    end
    def.last = last
  end

  local stack = {}
  for _, def in ipairs(result.defs) do
    while #stack > 0 and stack[#stack].last < def.line do
      table.remove(stack)
    end
    def.parent = stack[#stack]
    stack[#stack + 1] = def
  end

  apply_interfaces(result)

  return result
end

--- Definitions whose header or body contains `row`, outermost first.
function M.chain_at(analysis, row)
  local chain = {}
  for _, def in ipairs(analysis.defs) do
    if def.line <= row and row <= def.last then
      chain[#chain + 1] = def
    end
  end
  return chain
end

--- Walk `words` through nested commands. Returns node and how many words matched.
function M.resolve_command_path(analysis, words)
  local siblings = {}
  for _, def in ipairs(analysis.defs) do
    if def.kind == 'command' and def.name ~= '' and not def.parent then
      siblings[#siblings + 1] = def
    end
  end
  local node
  local depth = 0
  for _, word in ipairs(words) do
    local found
    for _, candidate in ipairs(siblings) do
      if candidate.name == word then
        found = candidate
        break
      end
    end
    if not found then
      break
    end
    node = found
    depth = depth + 1
    siblings = M.children(analysis, node)
  end
  if node then
    return node, depth
  end
  return nil
end

function M.children(analysis, node)
  local out = {}
  for _, def in ipairs(node.members) do
    if def.kind == 'command' and def.name ~= '' then
      out[#out + 1] = def
    end
  end
  return out
end

return M
