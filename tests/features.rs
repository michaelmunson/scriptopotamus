use scriptopotamus::{compile_file, compile_source, shell::completion_candidates_from_file};
use std::{
    io::Write,
    path::Path,
    process::{Command, Output},
};

fn run(source: &str, args: &[&str]) -> Output {
    let bash = compile_source(Path::new("features.scrippo"), source).unwrap();
    run_bash(&bash, args)
}
fn run_bash(bash: &str, args: &[&str]) -> Output {
    let mut child = Command::new("bash")
        .arg("-s")
        .arg("--")
        .args(args)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(bash.as_bytes())
        .unwrap();
    child.wait_with_output().unwrap()
}
fn stdout(out: &Output) -> String {
    String::from_utf8_lossy(&out.stdout).into_owned()
}
fn stderr(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).into_owned()
}

#[test]
fn aliases_are_distinct_from_exclusive_options() {
    let src = ".cmd([-ls/--list | -rm / --remove])\n  if $--list\n    -> list\n  if $-rm\n    -> remove\n";
    for flag in ["-ls", "--list"] {
        let out = run(src, &["cmd", flag]);
        assert!(out.status.success(), "{}", stderr(&out));
        assert_eq!(stdout(&out), "list\n");
    }
    assert_eq!(stdout(&run(src, &["cmd", "--remove"])), "remove\n");
    let out = run(src, &["cmd", "-ls", "-rm"]);
    assert!(!out.status.success());
    assert!(stderr(&out).contains("mutually exclusive"));
    assert!(compile_source(Path::new("bad"), ".cmd([--a /])\n").is_err());
}

#[test]
fn inherit_binds_params_and_options_at_each_depth() {
    let src =
        ".path(path [--loud])\n  .rel(@inherit)\n    .deep(@inherit)\n      -> $path $--loud\n";
    let out = run(src, &["path", "rel", "deep", "hello", "--loud"]);
    assert!(out.status.success(), "{}", stderr(&out));
    assert_eq!(stdout(&out), "hello true\n");
    assert!(compile_source(Path::new("bad"), ".cmd(@inherit)\n").is_err());
}

#[test]
fn usage_documents_scopes_and_inherited_params() {
    let src = "#? get a path\n.path(\n  #? input path\n  path\n  [--count<int=2>] #? number of paths\n)\n  #? relative path\n  .rel(@inherit)\n    -> $path\n";
    let out = run(src, &["--help"]);
    assert!(out.status.success());
    assert!(stdout(&out).contains("path # get a path"));
    let out = run(src, &["path", "rel", "--help"]);
    assert!(out.status.success(), "{}", stderr(&out));
    let text = stdout(&out);
    assert!(text.contains("path rel # relative path"), "{text}");
    assert!(text.contains("{path} # input path"), "{text}");
    assert!(text.contains("[--count]<int> # number of paths"), "{text}");
    assert!(!text.contains('\x1b'));
    let out = run(src, &[]);
    assert_eq!(out.status.code(), Some(1));
    assert!(stderr(&out).contains("Usage:"));
}

#[test]
fn usage_exit_and_explicit_help_override() {
    let out = run("f()\n  @usage 7\nf\n", &[]);
    assert_eq!(out.status.code(), Some(7));
    assert!(stdout(&out).contains("f"));
    let out = run("@usage --no-exit\n-> continued\n", &[]);
    assert!(out.status.success());
    assert!(stdout(&out).ends_with("continued\n"));
    let out = run(".cmd([--help])\n  -> custom $--help\n", &["cmd", "--help"]);
    assert!(out.status.success(), "{}", stderr(&out));
    assert_eq!(stdout(&out), "custom true\n");
}

#[test]
fn scoped_imports_dispatch_and_complete_without_leaking_commands() {
    let dir = std::env::temp_dir().join(format!("scrippo-scopes-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("child.scrippo"),
        ".version([--short])\n  -> version $--short\n",
    )
    .unwrap();
    let main = dir.join("main.scrippo");
    std::fs::write(&main, "@import child.scrippo --as .one\n@import child.scrippo --as .two\n@import child.scrippo --as helper\n").unwrap();
    let bash = compile_file(&main).unwrap();
    for scope in ["one", "two"] {
        let out = run_bash(&bash, &[scope, "version", "--short"]);
        assert!(out.status.success(), "{}", stderr(&out));
        assert_eq!(stdout(&out), "version true\n");
    }
    assert!(!run_bash(&bash, &["version"]).status.success());
    assert_eq!(
        completion_candidates_from_file(&main, &[]),
        vec!["one", "two"]
    );
    assert_eq!(
        completion_candidates_from_file(&main, &["one".into()]),
        vec!["version"]
    );
    assert_eq!(
        completion_candidates_from_file(&main, &["one".into(), "version".into()]),
        vec!["--short"]
    );
    let out = run_bash(&(bash + "\nhelper version --short\n"), &["one", "version"]);
    assert!(out.status.success(), "{}", stderr(&out));
    assert!(stdout(&out).ends_with("version true\n"));
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn parent_body_runs_when_no_subcommand_is_chosen() {
    let src = ".build([--install])\n  -> parent $install\n  .extension()\n    -> extension\n";
    assert_eq!(stdout(&run(src, &["build"])), "parent false\n");
    assert_eq!(stdout(&run(src, &["build", "--install"])), "parent true\n");
    assert_eq!(stdout(&run(src, &["build", "extension"])), "extension\n");

    let src = ".build()\n  -> parent\n  .extension()\n    -> extension\n";
    assert_eq!(stdout(&run(src, &["build"])), "parent\n");
    let out = run(src, &["build", "nope"]);
    assert!(!out.status.success());
    assert!(stderr(&out).contains("unknown command"));

    let src = ".math()\n  .add()\n    -> add\n";
    let out = run(src, &["math"]);
    assert_eq!(out.status.code(), Some(1));
    assert!(stderr(&out).contains("Usage:"));
}

#[test]
fn help_after_arguments_skips_validation_and_unknown_subcommands_fail() {
    let out = run(
        ".cmd(value<int>)\n  -> $value\n",
        &["cmd", "oops", "--help"],
    );
    assert!(out.status.success(), "{}", stderr(&out));
    assert!(stdout(&out).contains("<int>"));
    let out = run(
        ".parent()\n  .child()\n    -> child\n",
        &["parent", "missing"],
    );
    assert!(!out.status.success());
    assert!(stderr(&out).contains("unknown command"));
    assert!(stderr(&out).contains("Usage:"));
}

#[test]
fn root_help_includes_params_and_explicit_help_still_wins() {
    let src = "#? Root documentation\n.(value<int>)\n  -> $value\n";
    let out = run(src, &["--help"]);
    assert!(out.status.success());
    assert!(stdout(&out).contains("Root documentation"));
    assert!(stdout(&out).contains("{value}<int>"));
    let out = run(".([--help])\n  -> custom $--help\n", &["--help"]);
    assert_eq!(stdout(&out), "custom true\n");
}

#[test]
fn scoped_import_promotes_an_imported_root_command() {
    let dir = std::env::temp_dir().join(format!("scrippo-root-scope-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("child.scrippo"),
        "#? Imported root\n.(value<int>)\n  -> $value\n",
    )
    .unwrap();
    let main = dir.join("main.scrippo");
    std::fs::write(&main, "@import child.scrippo --as .child\n").unwrap();
    let bash = compile_file(&main).unwrap();
    let out = run_bash(&bash, &["child", "42"]);
    assert!(out.status.success(), "{}", stderr(&out));
    assert_eq!(stdout(&out), "42\n");
    let out = run_bash(&bash, &["child", "--help"]);
    assert!(stdout(&out).contains("Imported root"));
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn nested_exclusive_sets_are_each_checked() {
    let src = ".cmd([[-a | -b] | [-c]])\n  -> ok\n";
    let out = run(src, &["cmd", "-a", "-b"]);
    assert!(!out.status.success());
    assert!(
        stderr(&out).contains("-a and -b are mutually exclusive"),
        "{}",
        stderr(&out)
    );
    assert!(!run(src, &["cmd", "-a", "-c"]).status.success());
    assert!(run(src, &["cmd", "-b"]).status.success());
}

#[test]
fn rest_takes_everything_after_the_last_positional_verbatim() {
    let src = ".cmd(file [-v] *rest)\n  -> \"$v|$file|${rest[*]}\"\n";
    assert_eq!(
        stdout(&run(src, &["cmd", "-v", "a", "-v", "--x", "--", "b"])),
        "true|a|-v --x -- b\n"
    );
    assert_eq!(
        stdout(&run(src, &["cmd", "--other", "a", "b"])),
        "false|a|--other b\n"
    );
}

#[test]
fn type_helpers_follow_refs() {
    let src = r#"
@import scrippo/types
mylist<list>=(a b c)
list --length mylist
list --join "." mylist
mydict<dict>=(a=1 b=2 c=3)
dict --length mydict
dict --keys mydict
dict --values mydict
mystr<str>="a.b.c"
str --length mystr
str --split mystr "."
str mystr
"#;
    let out = run(src, &[]);
    assert!(out.status.success(), "{}", stderr(&out));
    let lines: Vec<_> = stdout(&out).lines().map(str::to_string).collect();
    assert_eq!(lines[0], "3");
    assert_eq!(lines[1], "a.b.c");
    assert_eq!(lines[2], "3");
    let mut keys: Vec<_> = lines[3].split_whitespace().collect();
    keys.sort();
    assert_eq!(keys, ["a", "b", "c"]);
    let mut values: Vec<_> = lines[4].split_whitespace().collect();
    values.sort();
    assert_eq!(values, ["1", "2", "3"]);
    assert_eq!(lines[5], "5");
    assert_eq!(lines[6], "a b c");
    assert_eq!(lines[7], "a.b.c");
}

#[test]
fn type_helpers_reverse_and_contain() {
    let src = r#"
@import scrippo/types
mylist<list>=(a b c)
list --reverse mylist
list mylist --contains b
list --contains mylist z
list --contains mylist "b*"
words<list>=("a b" c)
list --contains words "a b"
list --contains words "a"
empty<list>=()
list --reverse empty
list --contains empty ""
mystr<str>="a.b.c"
str --reverse mystr
str mystr --contains "b."
str --contains mystr z
str --contains mystr "*"
spaced<str>="ab c"
str --reverse spaced
str --contains spaced ""
blank<str>=""
str --reverse blank
mydict<dict>=(a=1 b=2 "c d"=3)
dict --contains mydict a
dict mydict --contains z
dict --contains mydict 1
dict --contains mydict "c d"
blankdict<dict>=(empty=)
dict --contains blankdict empty
stars<dict>=("*"=1)
dict --contains stars "*"
"#;
    let out = run(src, &[]);
    assert!(out.status.success(), "{}", stderr(&out));
    assert_eq!(
        stdout(&out),
        "c b a\ntrue\nfalse\nfalse\ntrue\nfalse\n\nfalse\nc.b.a\ntrue\nfalse\nfalse\nc ba\ntrue\n\ntrue\nfalse\nfalse\ntrue\ntrue\ntrue\n"
    );
}

#[test]
fn ref_binds_empty_lists_and_the_parameter_name() {
    let src = r#"
@import scrippo/types
empty<list>=()
list --length empty
array<list>=(a b c)
len(array<ref list>)
  -> ${#array[@]}
len array
"#;
    let out = run(src, &[]);
    assert!(out.status.success(), "{}", stderr(&out));
    assert_eq!(stdout(&out), "0\n3\n");
}

#[test]
fn ref_declaration_follows_its_target() {
    let src = "items<list>=(a b c)\nview<ref list>=items\n-> ${#view[@]}\nview=z\n-> ${items[0]}\n";
    let out = run(src, &[]);
    assert!(out.status.success(), "{}", stderr(&out));
    assert_eq!(stdout(&out), "3\nz\n");
}

#[test]
fn repeatable_ref_is_rejected() {
    let err = compile_source(Path::new("bad"), "f(items<ref list>...)\n  -> x\n").unwrap_err();
    assert!(err.to_string().contains("cannot be repeatable"), "{err}");
    let err = compile_source(Path::new("bad"), "alias<ref list>=(a b)\n").unwrap_err();
    assert!(err.to_string().contains("expects a variable name"), "{err}");
}

#[test]
fn usage_nests_groups_and_bullets_alternatives() {
    let src = ".cmd(\n  [--sel<str>...\n    [--multi]\n  ] | [\n    --confirm\n  ]\n)\n  -> ok\n";
    let out = run(src, &["cmd", "--help"]);
    let text = stdout(&out);
    assert!(
        text.contains(
            "    one of:\n      - [--sel]...<str>\n          [--multi]\n      - [--confirm]\n"
        ),
        "{text}"
    );
}

#[test]
fn multiline_collections_allow_comments_quotes_and_nested_blocks() {
    let src = r###"
user<dict>=(name="Ada Lovelace"
  # Dictionary entries are whitespace-separated.
  year=1815
  punctuation="(#); literal"
)
items<list>=(
  one "two words"
  "literal # hash" # inline comment
  "(parentheses)"
)
show()
  local_items<list>=(
    a
    b
  )
  -> "$local_items[1]"
  -> "$user[name]"
  -> "$user[punctuation]"
  for item in $items
    -> "$item"
show
-> "after"
"###;
    let out = run(src, &[]);
    assert!(out.status.success(), "{}", stderr(&out));
    assert_eq!(
        stdout(&out),
        "b\nAda Lovelace\n(#); literal\none\ntwo words\nliteral # hash\n(parentheses)\nafter\n"
    );
}

#[test]
fn multiline_collection_errors_keep_source_locations() {
    for (src, expected) in [
        ("# heading\nx<list>=(\n a\n", "unterminated collection"),
        (
            "# heading\nx<str>=\"first\nlast\n",
            "unterminated string literal",
        ),
        (
            "# heading\nx<list>=(\n a\n) bad\n",
            "unexpected text after collection",
        ),
    ] {
        let error = compile_source(Path::new("multi.scrippo"), src)
            .unwrap_err()
            .to_string();
        assert!(error.contains(expected), "{error}");
        if expected.starts_with("unterminated") {
            assert!(error.contains("multi.scrippo:2:"), "{error}");
        }
    }
    let error = compile_source(
        Path::new("multi.scrippo"),
        "# comment\n\nx<list>=(\na\n)\nfi\n",
    )
    .unwrap_err()
    .to_string();
    assert!(error.contains("multi.scrippo:6:"), "{error}");
}

#[test]
fn multiline_collections_preserve_quoted_lines_and_escaped_quotes() {
    let src = r####"items<list>=(
  "say \"hello\" (#)"
  "first
###
last"
)
-> "$items[0]"
-> "$items[1]"
"####;
    let out = run(src, &[]);
    assert!(out.status.success(), "{}", stderr(&out));
    assert_eq!(stdout(&out), "say \"hello\" (#)\nfirst\n###\nlast\n");
}

#[test]
fn multiline_strings_preserve_newlines_whitespace_and_shell_quoting() {
    let src = r###"name<str>=Ada
message<str>="Hello $name
  indented

# literal text; (not code)
last line"
raw<str>='literal $name
and "quotes"'
-> "$message"
-> "$raw"
-> "first output line
second output line"
-> "after"
"###;
    let out = run(src, &[]);
    assert!(out.status.success(), "{}", stderr(&out));
    assert_eq!(
        stdout(&out),
        "Hello Ada\n  indented\n\n# literal text; (not code)\nlast line\nliteral $name\nand \"quotes\"\nfirst output line\nsecond output line\nafter\n"
    );
}

const HOOKED: &str = "@hook exec
  echo script-before
@hook exit -a code=CODE
  echo \"script-after $CODE\"

.cmd()
  @hook exec
    echo cmd-before
  @hook exit code
    echo \"cmd-after $code\"
  -> body

  .sub()
    @hook exec
      echo sub-before
    @hook exit code=status
      echo \"sub-after $status\"
    -> sub-body

  .fail()
    bash -c 'exit 3'
";

#[test]
fn exec_hooks_run_around_commands_outermost_first_and_unwind_inside_out() {
    let out = run(HOOKED, &["cmd"]);
    assert_eq!(
        stdout(&out),
        "script-before\ncmd-before\nbody\ncmd-after 0\nscript-after 0\n"
    );
    assert!(out.status.success());

    let out = run(HOOKED, &["cmd", "sub"]);
    assert_eq!(
        stdout(&out),
        "script-before\ncmd-before\nsub-before\nsub-body\nsub-after 0\ncmd-after 0\nscript-after 0\n"
    );
}

#[test]
fn exit_hooks_receive_the_exit_status_and_keep_it() {
    let out = run(HOOKED, &["cmd", "fail"]);
    assert_eq!(out.status.code(), Some(3));
    assert!(stdout(&out).contains("cmd-after 3\nscript-after 3\n"), "{}", stdout(&out));
}

#[test]
fn hooks_do_not_run_for_help() {
    let out = run(HOOKED, &["--help"]);
    assert!(out.status.success());
    assert!(!stdout(&out).contains("script-before"));

    let out = run(HOOKED, &["cmd", "--help"]);
    assert!(out.status.success());
    let text = stdout(&out);
    assert!(text.starts_with("script-before\nUsage:"), "{text}");
    assert!(!text.contains("cmd-before") && !text.contains("cmd-after"), "{text}");
    assert!(text.ends_with("script-after 0\n"), "{text}");
}

#[test]
fn hook_errors_are_reported() {
    for (source, message) in [
        ("@hook\n", "expected a hook name"),
        ("@hook nope\n  echo x\n.a() -> a\n", "unknown hook 'nope'; expected exec, exit, pre-install, or post-install"),
        (".a()\n  @hook pre-install\n    echo x\n", "only allowed at the top level of a file"),
        ("@hook post-install code\n  echo x\n", "unknown argument 'code' (available: none)"),
        ("@hook exec --finally\n  echo x\n.a() -> a\n", "unknown option '--finally'"),
        ("@hook exec\n", "expected an indented body"),
        ("@hook exec --bogus\n  echo x\n", "unknown option '--bogus'"),
        ("@hook exec code\n  echo x\n.a() -> a\n", "unknown argument 'code' (available: none)"),
        ("@hook exit nope\n  echo x\n.a() -> a\n", "unknown argument 'nope' (available: code)"),
        ("@hook exit code=A code=A\n  echo x\n.a() -> a\n", "duplicate argument 'A'"),
        ("@hook exec\n  echo x\n", "needs at least one command"),
        ("f()\n  @hook exec\n    echo x\n.a() -> a\n", "directly inside a command"),
        (".a()\n  if true\n    @hook exec\n      echo x\n", "only allowed at the top level"),
    ] {
        let error = compile_source(Path::new("hooks.scrippo"), source)
            .unwrap_err()
            .to_string();
        assert!(error.contains(message), "{source:?}: {error}");
    }
}

#[test]
fn install_hooks_are_not_compiled_into_scripts() {
    let out = run(
        "@hook pre-install\n  echo pre\n@hook post-install\n  echo post\n.a() -> a\n",
        &["a"],
    );
    assert_eq!(stdout(&out), "a\n");
}

#[test]
fn indented_lines_after_a_command_are_its_arguments() {
    let out = run(
        "show(*rest)\n  for i in $rest\n    echo $i\n\nshow\n  one\n  \"two words\" # note\n  three\n\nshow \\\n  four \\\n  five\n\ncat <<EOF\n  kept\nEOF\n",
        &[],
    );
    assert_eq!(
        stdout(&out),
        "one\ntwo words\nthree\nfour\nfive\n  kept\n"
    );
}

#[test]
fn config_module_reads_and_writes_json_config() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("c.json");
    let source = format!(
        "@import config\nconfig --init {f}\nconfig\n  hello=world\n  n=5\n  a.b=true\nconfig hello\nconfig a.b\nconfig --assign hello:H n:N\n-> \"$H $N\"\nconfig missing || echo none\nconfig --init {f}\nconfig n\nconfig --init {f} --force\nconfig n || echo reset\n",
        f = file.display()
    );
    let out = run(&source, &[]);
    assert!(out.status.success(), "{}", stderr(&out));
    assert_eq!(stdout(&out), "world\ntrue\nworld 5\nnone\n5\nreset\n");
    assert_eq!(std::fs::read_to_string(&file).unwrap().trim(), "{}");
}

#[test]
fn config_id_file_lives_with_the_script_not_the_current_directory() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    let home = root.join("home");
    let custom_global = root.join("custom-global");
    let elsewhere = root.join("elsewhere");
    // Run from inside an unrelated project, which must be ignored.
    std::fs::create_dir_all(elsewhere.join(".scrippo")).unwrap();

    let build = |script: &Path, id: &str| {
        let source = format!("@import config\nconfig --init {id}\n");
        let bash = compile_source(Path::new("features.scrippo"), &source).unwrap();
        std::fs::create_dir_all(script.parent().unwrap()).unwrap();
        std::fs::write(script, bash).unwrap();
    };
    // The way bloat installs: the real file in the owner's store, plus a link.
    let install = |owner: &Path, public: &Path, id: &str, store: &str| {
        let stored = owner.join(format!(
            "{store}/content/source/scripts/{id}/{id}"
        ));
        build(&stored, id);
        // A `.scrippo` shipped inside the source must not capture the config.
        std::fs::create_dir_all(stored.parent().unwrap().join(".scrippo")).unwrap();
        std::fs::create_dir_all(public).unwrap();
        let link = public.join(id);
        std::os::unix::fs::symlink(&stored, &link).unwrap();
        [link, stored]
    };
    let check = |script: &Path, id: &str, owner: &Path, global: Option<&Path>| {
        let mut command = Command::new("bash");
        command
            .arg(script)
            .current_dir(&elsewhere)
            .env("HOME", &home)
            .env_remove("SCRIPPO_HOME")
            .env_remove("_SCRIPPO_FILE");
        if let Some(global) = global {
            command.env("SCRIPPO_HOME", global);
        }
        let out = command.output().unwrap();
        assert!(out.status.success(), "{}", stderr(&out));
        let file = owner.join(format!("configs/{id}.config.json"));
        assert!(file.is_file(), "{} not created", file.display());
        std::fs::remove_file(file).unwrap();
    };

    let global = home.join(".scrippo");
    for script in install(
        &global,
        &global.join("lib"),
        "installed",
        ".bloat/installs/installed",
    ) {
        check(&script, "installed", &global, None);
    }
    let project = root.join("project");
    let local = project.join(".scrippo");
    for script in install(
        &local,
        &project.join("tools"),
        "local",
        ".scrippolib/scripts/local",
    ) {
        check(&script, "local", &local, None);
    }
    for (script, id) in [
        (global.join("scripts/authored"), "authored"),
        (custom_global.join("scripts/custom"), "custom"),
        (local.join("commands"), "commands"),
        (project.join("deep/er/nested"), "nested"),
    ] {
        build(&script, id);
    }
    check(&global.join("scripts/authored"), "authored", &global, None);
    check(
        &custom_global.join("scripts/custom"),
        "custom",
        &custom_global,
        Some(&custom_global),
    );
    check(&local.join("commands"), "commands", &local, None);
    check(&project.join("deep/er/nested"), "nested", &local, None);

    // Outside any project, the file goes next to the script.
    let loose = root.join("loose");
    build(&loose.join("plain"), "plain");
    check(&loose.join("plain"), "plain", &loose.join(".scrippo"), None);
    build(&home.join("bin/tool"), "tool");
    check(&home.join("bin/tool"), "tool", &home.join("bin/.scrippo"), None);

    assert_eq!(
        std::fs::read_dir(elsewhere.join(".scrippo")).unwrap().count(),
        0
    );
}

#[test]
fn config_rejects_mixed_and_unselected_use() {
    let out = run("@import config\nconfig a=1\n", &[]);
    assert!(!out.status.success());
    assert!(stderr(&out).contains("no config file selected"));
    let dir = tempfile::tempdir().unwrap();
    let source = format!(
        "@import config\nconfig --init {}/c.json\nconfig a=1 b\n",
        dir.path().display()
    );
    let out = run(&source, &[]);
    assert!(stderr(&out).contains("cannot get and set"));
}

fn compact(file: &Path) -> String {
    std::fs::read_to_string(file)
        .unwrap()
        .split_whitespace()
        .collect()
}

#[test]
fn config_init_sets_fields_only_when_missing() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("c.json");
    let source = format!(
        "@import config\nconfig --init {f}\n  -f ai.enabled false\n  -f ai.provider \"claude\"\n  -f ai.retries 3\nconfig ai.enabled\nconfig ai.provider\nconfig ai.retries\nconfig ai.provider=other\nconfig --init {f} -f ai.provider claude -f extra yes\nconfig ai.provider\nconfig extra\nconfig --init {f} --force -f only 1\nconfig only\nconfig ai.provider || echo gone\n",
        f = file.display()
    );
    let out = run(&source, &[]);
    assert!(out.status.success(), "{}", stderr(&out));
    assert_eq!(stdout(&out), "false\nclaude\n3\nother\nyes\n1\ngone\n");
    assert_eq!(compact(&file), "{\"only\":1}");
}

#[test]
fn config_init_defaults_reject_bad_use() {
    let dir = tempfile::tempdir().unwrap();
    let odd = format!(
        "@import config\nconfig --init {}/c.json -f a\n",
        dir.path().display()
    );
    assert!(stderr(&run(&odd, &[])).contains("-f expects a field and a value"));
    let without_init = format!(
        "@import config\nconfig --init {}/d.json\nconfig -f a 1\n",
        dir.path().display()
    );
    assert!(stderr(&run(&without_init, &[])).contains("-f only works together with --init"));
}

fn run_with_stdin(source: &str, input: &str) -> Output {
    let bash = compile_source(Path::new("features.scrippo"), source).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let script = dir.path().join("script.bash");
    std::fs::write(&script, bash).unwrap();
    let mut child = Command::new("bash")
        .arg(&script)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();
    child.wait_with_output().unwrap()
}

#[test]
fn config_interactive_edits_bools_strings_and_numbers() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("c.json");
    let source = format!(
        "@import config\nconfig --init {f}\n  -f ai.enabled false\n  -f ai.provider claude\n  -f ai.retries 3\nconfig --interactive\n",
        f = file.display()
    );
    // enabled -> true, provider -> gpt, retries -> 5, then Done.
    let out = run_with_stdin(&source, "1\n1\n2\ngpt\n3\n5\n4\n");
    assert!(out.status.success(), "{}", stderr(&out));
    assert_eq!(
        compact(&file),
        "{\"ai\":{\"enabled\":true,\"provider\":\"gpt\",\"retries\":5}}"
    );
    // The menu lists current values, including booleans that are false.
    assert!(stderr(&out).contains("ai.enabled = false"), "{}", stderr(&out));
}

#[test]
fn config_interactive_keeps_values_on_empty_input_and_needs_a_config() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("c.json");
    let source = format!(
        "@import config\nconfig --init {f} -f name ada\nconfig --interactive\n",
        f = file.display()
    );
    let out = run_with_stdin(&source, "1\n\n2\n");
    assert!(out.status.success(), "{}", stderr(&out));
    assert!(std::fs::read_to_string(&file).unwrap().contains("\"ada\""));
    let out = run_with_stdin("@import config\nconfig --interactive\n", "");
    assert!(stderr(&out).contains("no config file selected"));
    let mixed = format!(
        "@import config\nconfig --init {}/m.json\nconfig --interactive a\n",
        dir.path().display()
    );
    assert!(stderr(&run_with_stdin(&mixed, "")).contains("cannot be combined"));
}

#[test]
fn a_command_named_set_does_not_shadow_the_builtin() {
    let out = run(".set(x)\n  -> $x\n", &["set", "ok"]);
    assert_eq!(stdout(&out), "ok\n");
}

#[test]
fn braced_literal_set_without_a_kind_is_a_str_set() {
    let src =
        ".cmd(mode<{go stop}> [-l<{lo hi}>] [--words<{a b}>...])\n  -> $mode $l ${words[@]}\n";
    let out = run(src, &["cmd", "go", "-l", "hi", "--words", "a", "b"]);
    assert!(out.status.success(), "{}", stderr(&out));
    assert_eq!(stdout(&out), "go hi a b\n");
    for args in [
        &["cmd", "nope"][..],
        &["cmd", "go", "-l", "nope"],
        &["cmd", "go", "--words", "a", "nope"],
    ] {
        let out = run(src, args);
        assert!(!out.status.success(), "{args:?}");
        assert!(stderr(&out).contains("expected str {"), "{}", stderr(&out));
    }

    // Identical output to the long form, for parameters and variables.
    let long = |s: &str| compile_source(Path::new("t"), s).unwrap();
    for (short, full) in [
        (src.to_string(), src.replace("<{", "<str {")),
        (
            "a<{x y}>\na=x\nb<{x y}>=y\nc<const {x y}>=x\nf(v<ref {x y}>)\n  -> $v\n".to_string(),
            "a<str {x y}>\na=x\nb<str {x y}>=y\nc<const str {x y}>=x\nf(v<ref str {x y}>)\n  -> $v\n"
                .to_string(),
        ),
    ] {
        assert_eq!(long(&short), long(&full));
    }

    // Only braces get the short form.
    assert!(compile_source(Path::new("bad"), "m<(a b)>\n").is_err());
}

#[test]
fn literal_types_accept_a_default_inside_the_type() {
    let out = run("v<{lit1 lit2}=\"lit1\">\n-> $v\n", &[]);
    assert!(out.status.success(), "{}", stderr(&out));
    assert_eq!(stdout(&out), "lit1\n");

    // Identical output to the form with the default outside the type.
    let long = |s: &str| compile_source(Path::new("t"), s).unwrap();
    for (inside, outside) in [
        ("v<{a b}=a>\n", "v<{a b}>=a\n"),
        ("v<const str {a b}=\"b\">\n", "v<const str {a b}>=\"b\"\n"),
        ("v<int {1 2}=2>\n", "v<int {1 2}>=2\n"),
        ("v<str (a b)=a>\n", "v<str (a b)>=a\n"),
    ] {
        assert_eq!(long(inside), long(outside), "{inside}");
    }

    for bad in ["v<{a b} junk>\n", "v<{a b}=a>=b\n", "v<(a b)=a>\n"] {
        assert!(compile_source(Path::new("bad"), bad).is_err(), "{bad}");
    }
}

#[test]
fn literal_parameter_defaults_must_be_in_the_set() {
    for bad in [
        ".c(v<{a b}=z>)\n  -> $v\n",
        ".c(v<{a b}>=z)\n  -> $v\n",
        ".c([--m<{a b}=\"z\">])\n  -> $m\n",
        "f([-s / --sel<int {1 2}=3>])\n  -> $sel\n",
    ] {
        let error = compile_source(Path::new("bad"), bad).unwrap_err();
        assert!(error.to_string().contains("is not in"), "{bad}: {error}");
    }

    // Defaults the compiler cannot judge, or that never fail, still compile.
    for ok in [
        ".c([--m<{a b}=$D>])\n  -> $m\n",
        ".c([--m<{a b}=\"\">])\n  -> $m\n",
        ".c(r<ref {a b}=name>)\n  -> $r\n",
        ".c([--m<{a b}=z>...])\n  -> ${m[@]}\n",
    ] {
        assert!(compile_source(Path::new("ok"), ok).is_ok(), "{ok}");
    }
}

#[test]
fn literal_defaults_with_spaces_stay_one_value() {
    let src = ".c([--m<{\"two words\" x}=\"two words\">] v<{\"a;b\" x}=\"a;b\">)\n  -> \"$m|$v\"\n";
    let out = run(src, &["c"]);
    assert!(out.status.success(), "{}", stderr(&out));
    assert_eq!(stdout(&out), "two words|a;b\n");
}

#[test]
fn parameter_defaults_with_spaces_and_quotes_compile_and_run() {
    let src = r#"
BASE="root"
@define type spaced<str>="from type"
.c(
  [--dir<str>="x y"]
  [--inside<str="a b">]
  [--single<str>='p q']
  [--untyped="u v"]
  [-d / --alias<str>="m n"]
  [--expanded<str>="$BASE dir"]
  [--literal<str>='$BASE dir']
  [--punct<str>="a (b) [c] | d / e > f < g # h"]
  [--custom<spaced>]
  [arg<str>="arg val"]
)
  -> "$dir|$inside|$single|$untyped|$alias|$expanded|$literal|$punct|$custom|$arg"
"#;
    let out = run(src, &["c"]);
    assert!(out.status.success(), "{}", stderr(&out));
    assert_eq!(
        stdout(&out),
        "x y|a b|p q|u v|m n|root dir|$BASE dir|a (b) [c] | d / e > f < g # h|from type|arg val\n"
    );

    let overridden = run(src, &["c", "--dir", "new dir", "custom arg"]);
    assert!(overridden.status.success(), "{}", stderr(&overridden));
    assert_eq!(
        stdout(&overridden),
        "new dir|a b|p q|u v|m n|root dir|$BASE dir|a (b) [c] | d / e > f < g # h|from type|custom arg\n"
    );

    // Unquoted space inside <...> stays one value too.
    let unquoted = ".c([--dir<str=x y>])\n  -> \"$dir\"\n";
    let out = run(unquoted, &["c"]);
    assert!(out.status.success(), "{}", stderr(&out));
    assert_eq!(stdout(&out), "x y\n");

    // Unclosed quotes in parameter defaults fail at compile time.
    assert!(compile_source(Path::new("bad"), ".c([--dir<str>=\"x y])\n  -> \"$dir\"\n").is_err());
}

#[test]
fn defined_types_work_for_parameters_and_variables() {
    let src = "@define type opts<{go stop}>\n.mycmd(choice<opts>)\n  -> $choice\n";
    assert_eq!(stdout(&run(src, &["mycmd", "go"])), "go\n");
    for (args, message) in [
        (&["mycmd", "nope"][..], "expected str {go stop}"),
        (&["mycmd"], "<choice> is required"),
    ] {
        let out = run(src, args);
        assert!(!out.status.success(), "{args:?}");
        assert!(stderr(&out).contains(message), "{}", stderr(&out));
    }

    // The definition's default applies wherever the use does not give one.
    // Order does not matter, and one type may build on another.
    let src = ".mycmd(choice<opts> [--mode<opts=go>] [--n<twice>])\n  x<opts>\n  y<opts=go>\n  z<opts>=go\n  -> $choice $mode $n $x $y $z\n@define type twice<num=7>\n@define type num<int {7 8}>\n@define type opts<{go stop}=stop>  # a comment\n";
    let out = run(src, &["mycmd"]);
    assert!(out.status.success(), "{}", stderr(&out));
    assert_eq!(stdout(&out), "stop go 7 stop go go\n");
    let out = run(src, &["mycmd", "go", "--mode", "stop", "--n", "8"]);
    assert_eq!(stdout(&out), "go stop 8 stop go go\n");

    let compiled = |s: &str| compile_source(Path::new("t"), s).unwrap();
    assert_eq!(
        compiled("@define type s<{a b}=\"b\">\nv<const s>\n-> $v\n"),
        compiled("v<const str {a b}>=\"b\"\n-> $v\n")
    );
    assert_eq!(
        compiled("@define type t<{\"two words\" x}>=\"two words\"\n.c([--m<t>])\n  -> \"$m\"\n"),
        compiled(".c([--m<{\"two words\" x}=\"two words\">])\n  -> \"$m\"\n")
    );
}

#[test]
fn bad_type_definitions_and_uses_are_rejected() {
    for (source, message) in [
        (".c(x<nope>)\n  -> $x\n", "unknown type 'nope'"),
        ("v<nope>=1\n", "unknown type 'nope'"),
        (
            "@define type a<b>\n@define type b<a>\n",
            "in terms of itself",
        ),
        ("@define type a<{x y}=z>\n", "default 'z' for 'a' is not in"),
        (
            "@define type a<{x y}>\n.c(v<a=z>)\n  -> $v\n",
            "default 'z' for 'v' is not in",
        ),
        (
            "@define type a<{x y}>\n.c(v<a {q}>)\n  -> $v\n",
            "already has a literal set",
        ),
        (
            "@define type a<int>\n.c(v<str a>)\n  -> $v\n",
            "cannot be combined",
        ),
        ("@define type str<int>\n", "cannot redefine"),
        (
            "@define type a<int>\n@define type a<str>\n",
            "already defined",
        ),
        ("@define type a<{x y}=x>=y\n", "two defaults"),
        ("@define thing\n", "expected 'type name<...>'"),
        ("@define interface .x()\n", "without a leading '.'"),
        (".c()\n  @define type a<int>\n  -> a\n", "top level"),
        ("if true; @define type a<int>\n", "on its own line"),
    ] {
        let error = compile_source(Path::new("bad"), source).unwrap_err();
        assert!(error.to_string().contains(message), "{source}: {error}");
    }
}

const THING: &str = r#"@define interface thing(
  name<str>
  --age<int>
  --nationality<str>
)
    .speak([--loud])
        -> "..."

@inherit thing # trailing comments are allowed
.person()
    .think()
        -> "hmmm"

@inherit thing
.dog(--breed<str>)
    .speak()
        if $loud
            -> "BARK"
"#;

#[test]
fn commands_implement_an_interface() {
    for (args, expected) in [
        (&["dog", "speak", "--loud"][..], "BARK\n"),
        (&["dog", "speak"], ""),
        (&["person", "speak"], "...\n"),
        (&["person", "think"], "hmmm\n"),
        (
            &["person", "mike", "--age", "26", "--nationality", "italy"],
            "",
        ),
        (
            &[
                "dog",
                "rex",
                "--age",
                "5",
                "--nationality",
                "german",
                "--breed",
                "german shepard",
            ],
            "",
        ),
    ] {
        let out = run(THING, args);
        assert!(out.status.success(), "{args:?}: {}", stderr(&out));
        assert_eq!(stdout(&out), expected, "{args:?}");
    }
    for (args, message) in [
        (&["person", "mike"][..], "--age is required"),
        (
            &["dog", "rex", "--age", "5", "--nationality", "german"],
            "--breed is required",
        ),
        (
            &["person", "mike", "--age", "x", "--nationality", "italy"],
            "expected int",
        ),
    ] {
        let out = run(THING, args);
        assert!(!out.status.success(), "{args:?}");
        assert!(stderr(&out).contains(message), "{}", stderr(&out));
    }
}

#[test]
fn interface_members_merge_with_the_implementation() {
    let src = r#"@define type level<int {1 2}=2>
#? from the interface
@define interface base(name=anon)
  greeting()
    -> hello
  @hook exec
    -> base-hook
  -> "$(greeting) $name"
  .speak([--n<level>])
    -> "n=$n"
  .sit()
    -> sits

@inherit base
.plain()

#? my own text
@inherit base
.custom([--x])
  @hook exec
    -> own-hook
  -> "custom $name $x"
  .speak()
    -> "custom n=$n"

@inherit base
.helper()
  greeting()
    -> howdy

@define interface wrap()
  @inherit base
  .inner()

@inherit wrap
.outer()
"#;
    for (args, expected) in [
        // Nothing overridden: the interface's statements, helpers and hooks apply.
        (&["plain", "bob"][..], "base-hook\nhello bob\n"),
        // Own statements replace the interface's; hooks from both run.
        (
            &["custom", "z", "--x"],
            "base-hook\nown-hook\ncustom z true\n",
        ),
        // An override keeps the interface's parameters.
        (
            &["custom", "speak", "--n", "1"],
            "base-hook\nown-hook\ncustom n=1\n",
        ),
        (&["custom", "sit"], "base-hook\nown-hook\nsits\n"),
        // A replaced helper is the one the interface's statements call.
        (&["helper", "bob"], "base-hook\nhowdy bob\n"),
        (&["outer", "inner", "speak"], "base-hook\nn=2\n"),
    ] {
        let out = run(src, args);
        assert!(out.status.success(), "{args:?}: {}", stderr(&out));
        assert_eq!(stdout(&out), expected, "{args:?}");
    }

    // A plain function may implement an interface too.
    let function = "@define interface named(name)\n  hi()\n    -> hi\n@inherit named\nshout(punct)\n  -> \"$name$punct\"\n.use()\n  shout bob \"!\"\n";
    assert_eq!(stdout(&run(function, &["use"])), "bob!\n");

    let docs = "#? from the interface\n@define interface base()\n@inherit base\n.plain()\n#? my own text\n@inherit base\n.custom()\n";
    let help = stdout(&run(docs, &["--help"]));
    assert_eq!(help.matches("from the interface").count(), 1, "{help}");
    assert!(help.contains("my own text"), "{help}");
}

#[test]
fn bad_interface_uses_are_rejected() {
    for (source, message) in [
        ("@inherit nope\n.c()\n  -> a\n", "unknown interface 'nope'"),
        ("@inherit nope\n-> a\n", "expected a function or command"),
        ("@inherit\n.c()\n  -> a\n", "expected one interface name"),
        (
            "@define interface i(n)\n@inherit i\n.c(n<int>)\n  -> a\n",
            "'n' is already declared",
        ),
        (
            "@define interface i()\n  @inherit i\n  .x()\n    -> a\n@inherit i\n.c()\n",
            "includes itself",
        ),
        (
            "@define interface i()\n@define interface i()\n",
            "already defined",
        ),
    ] {
        let error = compile_source(Path::new("bad"), source).unwrap_err();
        assert!(error.to_string().contains(message), "{source}: {error}");
    }
}

#[test]
fn definitions_reach_importers_and_completion() {
    let dir = tempfile::tempdir().unwrap();
    let write = |name: &str, text: &str| std::fs::write(dir.path().join(name), text).unwrap();
    write("types.scrippo", "@define type color<{red green}=green>\n");
    write(
        "shapes.scrippo",
        "@import types.scrippo\n@define interface paints()\n  .paint([--c<color>])\n    -> $c\n",
    );
    // The same file by two routes and in a scope is still one definition.
    write(
        "main.scrippo",
        "@import shapes.scrippo\n@import ./types.scrippo --as .extra\n.pick(c<color>)\n  -> $c\n@inherit paints\n.wall()\n",
    );
    let main = dir.path().join("main.scrippo");
    let bash = compile_file(&main).unwrap();
    assert_eq!(stdout(&run_bash(&bash, &["wall", "paint"])), "green\n");
    assert_eq!(stdout(&run_bash(&bash, &["pick"])), "green\n");

    let words = |w: &[&str]| w.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    assert!(
        completion_candidates_from_file(&main, &words(&["wall", ""]))
            .contains(&"paint".to_string())
    );
    assert_eq!(
        completion_candidates_from_file(&main, &words(&["pick", ""])),
        words(&["green", "red"])
    );
}
