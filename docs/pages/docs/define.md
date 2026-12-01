---
title: Define
description: "The @define macro: custom types, and interfaces for functions and commands."
---

`@define` is a built-in macro that names something you can reuse: a **type**, or an **interface** for functions and commands. It only affects compilation and emits no code. See [Macros](/macros).

## Custom types

`@define type name<...>` names a type. What goes between `<` and `>` is any [type](/variables#types): a kind, a literal set, `const`, `ref`, or another custom type.

```scrippo
@define type opts<{go stop}>
@define type port<int>

.mycmd(choice<opts> [--port<port=8080>])
  -> "$choice $port"
```

Use the name wherever a type goes: on a parameter, or on a variable such as `next<opts>=go`. The compiler checks values exactly as if you had written the type out. A custom type cannot be combined with a built-in kind (`<str opts>` is an error). `const` and `ref` can be added: `<const opts>`.

### Defaults

A type may carry a default, written inside or after the brackets:

```scrippo
@define type opts<{go stop}=stop>   # or: @define type opts<{go stop}>=stop

.mycmd(choice<opts>)
  mode<opts>
  -> "$choice $mode"
```

```bash
scrippo app.scrippo mycmd      # stop stop
scrippo app.scrippo mycmd go   # go stop
```

The default applies wherever a use gives none: `choice<opts>` is now optional, and `mode<opts>` is assigned `stop`. A default at the use wins (`choice<opts=go>`). Repeatable parameters and `ref` uses take no default.

A default outside the literal set or of the wrong kind is a compile error, including on a type that nothing uses.

### Building on other types

A type may name another one. It keeps that type's default unless it gives its own. Only one of them may supply a literal set.

```scrippo
@define type digit<num=7>
@define type num<int {7 8 9}>
```

## Interfaces

`@define interface name(...)` describes the parameters, nested commands, and statements that functions and commands can share. The header takes the usual [parameter list](/parameters), without a leading `.` on the name. The indented body may be empty. To apply an interface, put `@inherit name` on its own line directly above a function or command.

```scrippo
@define interface thing(
  name<str>
  --age<int>
  --nationality<str>
)
  .speak([--loud])
    -> "..."

@inherit thing
.person()
  .think()
    -> "hmmm"

@inherit thing
.dog(--breed<str>)
  .speak()
    if $loud
      -> "BARK"
```

```bash
scrippo app.scrippo person speak          # ...
scrippo app.scrippo person think          # hmmm
scrippo app.scrippo dog speak --loud      # BARK
scrippo app.scrippo person mike --age 26 --nationality italy
scrippo app.scrippo dog rex --age 5 --nationality german --breed "german shepherd"
```

`--breed<str>` takes a value. A bare `--breed` would be a `bool` flag, as it is [anywhere else](/parameters).

### What the definition receives

**Parameters add up.** The definition gets the interface's parameters first, followed by its own. `.dog` above accepts `name`, `--age`, `--nationality`, and `--breed`. Declaring a parameter that the interface already has is a compile error, even with the same type.

**Nested functions and commands merge by name.** One that only the interface has is added as it is. If both have one, the definition's version *implements* the interface's, by these same rules. So `.dog`'s `.speak()` still accepts `--loud`, which is why its body can read `$loud`. A command and a function with the same name are separate members.

**Bodies replace.** Statements in the interface run when the definition has no statements of its own. If it has any, they replace all of the interface's statements; there is no way to call the replaced ones. Nested definitions and hooks do not count as statements.

**Hooks from both run,** the interface's first.

**Documentation.** `#?` comments come with the interface. A `#?` description on the definition replaces the interface's description. It may go above or below the `@inherit` line.

As with any command, a nested command does not receive its parent's parameters: `dog speak` takes only `--loud`. Write [`.speak(@inherit)`](/inherit) to repeat them on a subcommand.

### Reusing interfaces

A member of an interface may apply another interface:

```scrippo
@define interface named(name)
  -> "I am $name"

@define interface zoo()
  @inherit named
  .animal()

@inherit zoo
.park()
```

An interface cannot include itself. Each definition takes one `@inherit` line. Functions can apply interfaces too.

`@inherit name` above a definition is different from [`@inherit` inside a parameter list](/inherit), which copies the parent's parameters.

## Where definitions apply

- `@define` must be at the top level, with no indentation.
- A definition is visible in the whole program, including above the line that defines it.
- [Imports](/imports) bring definitions with them. `--as` does not scope them: their names stay global.
- Defining a name twice is a compile error. A file that is imported more than once counts once.
- Types and interfaces have separate names. Built-in type names cannot be redefined.

:::note
Installing a package [compiles it to bash](/packages#compiled-packages), which keeps no definitions. To share them, import the `.scrippo` source: a file path, or a `.scrippo` package in a library directory.
:::
