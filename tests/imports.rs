use scriptopotamus::compile_source;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use tempfile::TempDir;

struct Fixture {
    temp: TempDir,
    home: PathBuf,
    project: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let temp = tempfile::tempdir().unwrap();
        let home = temp.path().join("home with spaces");
        let project = temp.path().join("project");
        fs::create_dir_all(&home).unwrap();
        fs::create_dir_all(&project).unwrap();
        Self {
            temp,
            home,
            project,
        }
    }

    fn command(&self, source: &str) -> Command {
        let script = self.project.join("main.scrippo");
        fs::write(&script, source).unwrap();
        let mut command = Command::new(env!("CARGO_BIN_EXE_scrippo-core"));
        command
            .current_dir(self.temp.path())
            .env("HOME", &self.home)
            .env("SCRIPPO_HOME", self.temp.path().join("scrippo-home"))
            .env("SCRIPPO_CONFIG", self.temp.path().join("config"))
            .arg(script);
        command
    }
}

fn stdout(output: &Output) -> String {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout.clone()).unwrap()
}

#[test]
fn home_imports_support_unquoted_and_quoted_paths_and_nested_relative_imports() {
    let f = Fixture::new();
    fs::create_dir(f.home.join("lib")).unwrap();
    fs::write(
        f.home.join("lib/greet.scrippo"),
        "@import ./message.scrippo\ngreet()\n  message\n",
    )
    .unwrap();
    fs::write(
        f.home.join("lib/message.scrippo"),
        "message() -> from-home\n",
    )
    .unwrap();
    fs::write(
        f.home.join("my helper.bash"),
        "raw_greet() { echo raw-home; }\n",
    )
    .unwrap();

    for path in [
        "~/lib/greet.scrippo",
        "\"~/lib/greet.scrippo\"",
        "'~/lib/greet.scrippo'",
        "~//lib/greet.scrippo",
    ] {
        let output = f
            .command(&format!("@import {path}\ngreet\n"))
            .output()
            .unwrap();
        assert_eq!(stdout(&output), "from-home\n");
    }
    let output = f
        .command("@import \"~/my helper.bash\"\nraw_greet\n")
        .output()
        .unwrap();
    assert_eq!(stdout(&output), "raw-home\n");
}

#[test]
fn home_globs_are_sorted_and_share_import_once_with_absolute_paths() {
    let f = Fixture::new();
    fs::create_dir_all(f.home.join("lib/skipped.scrippo")).unwrap();
    fs::write(f.home.join("lib/b.scrippo"), "-> second\n").unwrap();
    fs::write(f.home.join("lib/a.scrippo"), "-> first\n").unwrap();
    for pattern in [
        "~/lib/*.scrippo",
        "\"~/lib/*.scrippo\"",
        "'~/lib/*.scrippo'",
    ] {
        let source = format!(
            "@import {pattern}\n@import \"{}\"\n",
            f.home.join("lib/a.scrippo").display()
        );
        assert_eq!(
            stdout(&f.command(&source).output().unwrap()),
            "first\nsecond\n"
        );
    }
}

#[test]
fn home_imports_work_in_command_scopes() {
    let f = Fixture::new();
    fs::write(f.home.join("commands.scrippo"), ".hello() -> scoped-home\n").unwrap();
    let output = f
        .command("@import ~/commands.scrippo --as .tools\n")
        .args(["tools", "hello"])
        .output()
        .unwrap();
    assert_eq!(stdout(&output), "scoped-home\n");
}

#[test]
fn tilde_elsewhere_in_a_path_stays_literal() {
    let f = Fixture::new();
    fs::create_dir(f.project.join("~other")).unwrap();
    fs::write(f.project.join("~other/helper.scrippo"), "-> other\n").unwrap();
    fs::write(f.project.join("helper~.scrippo"), "-> literal\n").unwrap();
    let output = f
        .command("@import ~other/helper.scrippo\n@import ./helper~.scrippo\n")
        .output()
        .unwrap();
    assert_eq!(stdout(&output), "other\nliteral\n");
}

#[test]
fn missing_or_empty_home_reports_an_import_error() {
    let f = Fixture::new();
    for empty in [false, true] {
        let mut command = f.command("@import ~/helper.scrippo\n");
        if empty {
            command.env("HOME", "");
        } else {
            command.env_remove("HOME");
        }
        let output = command.output().unwrap();
        assert!(!output.status.success());
        let error = String::from_utf8_lossy(&output.stderr);
        assert!(error.contains("main.scrippo:1:"), "{error}");
        assert!(
            error.contains("@import: cannot expand '~': HOME is not set or is empty"),
            "{error}"
        );
    }
}

#[test]
fn missing_home_files_and_globs_report_the_expanded_path() {
    let f = Fixture::new();
    for (pattern, message, expanded) in [
        (
            "~/missing.scrippo",
            "file not found",
            f.home.join("missing.scrippo"),
        ),
        ("~/*.scrippo", "no matches", f.home.join("*.scrippo")),
        ("~", "file not found", f.home.clone()),
    ] {
        let output = f.command(&format!("@import {pattern}\n")).output().unwrap();
        assert!(!output.status.success());
        let error = String::from_utf8_lossy(&output.stderr);
        assert!(error.contains(message), "{error}");
        assert!(error.contains(&expanded.display().to_string()), "{error}");
    }
}

#[test]
fn builtin_modules_import_by_package_name_or_star() {
    for path in [
        "scrippo/*",
        "scrippo/io",
        "scrippo/types",
        "scrippo/path",
        "scrippo/config",
        "config",
    ] {
        let source = format!("@import {path}\n");
        assert!(
            compile_source(Path::new("builtin.scrippo"), &source).is_ok(),
            "{path}"
        );
    }

    let star = compile_source(Path::new("star.scrippo"), "@import scrippo/*\n").unwrap();
    assert!(star.contains("function config {"), "{star}");

    let combined = compile_source(
        Path::new("combined.scrippo"),
        "@import scrippo/*\n@import scrippo/config\n@import config\n",
    )
    .unwrap();
    assert_eq!(combined.matches("function config {").count(), 1, "{combined}");
}

#[test]
fn removed_std_paths_name_their_replacement() {
    for path in [
        "scrippo/std",
        "scrippo/std.scrippo",
        "scrippo/std/*",
        "scrippo/std/io",
        "scrippo/std/types.scrippo",
        "\"scrippo/std/config\"",
    ] {
        let source = format!("@import {path}\n");
        let error = compile_source(Path::new("removed.scrippo"), &source)
            .expect_err(path)
            .to_string();
        assert!(error.contains("was removed"), "{path}: {error}");
        assert!(error.contains("scrippo/*"), "{path}: {error}");
    }
}

#[test]
fn unscoped_import_binds_root_command_as_a_function() {
    let f = Fixture::new();
    fs::create_dir_all(f.project.join(".scrippo/lib")).unwrap();
    fs::write(
        f.project.join(".scrippo/lib/greeter.scrippo"),
        "@info\n  --name greeter\n  --version 1.0.0\nhelper(who<str>) -> \"hi $who\"\n.([--loud] name<str>)\n  if $loud\n    -> \"HELLO $name\"\n  else\n    helper \"$name\"\n",
    )
    .unwrap();

    // Importer with its own root command calls greeter directly and does not expose `greeter` as a subcommand.
    let output = f
        .command("@import greeter\n.([who<str=\"ada\">])\n  greeter --loud \"$who\"\n  greeter \"$who\"\n")
        .output()
        .unwrap();
    assert_eq!(stdout(&output), "HELLO ada\nhi ada\n");

    let help = f
        .command("@import greeter\n.([who<str=\"ada\">])\n  greeter \"$who\"\n")
        .arg("--help")
        .output()
        .unwrap();
    let help_text = stdout(&help);
    assert!(!help_text.contains("greeter"), "{help_text}");

    // Importer with only subcommands still calls greeter and keeps its own command dispatch.
    let sub = f
        .command("@import greeter\n.say(who<str>)\n  greeter \"$who\"\n")
        .args(["say", "grace"])
        .output()
        .unwrap();
    assert_eq!(stdout(&sub), "hi grace\n");

    // Plain script without commands calls greeter without running greeter's root a second time.
    let plain = f
        .command("@import greeter\nmsg=$(greeter \"lin\")\n-> \"got: $msg\"\n")
        .output()
        .unwrap();
    assert_eq!(stdout(&plain), "got: hi lin\n");
}

#[test]
fn unscoped_import_root_binding_errors_on_invalid_or_colliding_names() {
    let f = Fixture::new();
    fs::write(f.project.join("123.scrippo"), ".() -> bad\n").unwrap();
    let invalid = f.command("@import ./123.scrippo\n").output().unwrap();
    assert!(!invalid.status.success());
    let invalid_err = String::from_utf8_lossy(&invalid.stderr);
    assert!(invalid_err.contains("invalid function name"), "{invalid_err}");
    assert!(invalid_err.contains("--as"), "{invalid_err}");

    // Valid `@info --name` acts as fallback when the filename stem is not a valid function name.
    fs::write(
        f.project.join("456.scrippo"),
        "@info\n  --name named_tool\n.() -> from-info\n",
    )
    .unwrap();
    let fallback = f
        .command("@import ./456.scrippo\nnamed_tool\n")
        .output()
        .unwrap();
    assert_eq!(stdout(&fallback), "from-info\n");

    // Collision with an existing function of the same name in the imported file.
    fs::write(
        f.project.join("clash.scrippo"),
        "clash() -> fn\n.() -> root\n",
    )
    .unwrap();
    let clash = f.command("@import ./clash.scrippo\n").output().unwrap();
    assert!(!clash.status.success());
    let clash_err = String::from_utf8_lossy(&clash.stderr);
    assert!(clash_err.contains("already defined"), "{clash_err}");
    assert!(clash_err.contains("--as"), "{clash_err}");
}

#[test]
fn no_exec_keeps_definitions_and_declarations_but_skips_top_level_execution() {
    let f = Fixture::new();
    fs::write(
        f.project.join("nested.scrippo"),
        "-> \"nested-side-effect\"\nNESTED<const str>=\"ok\"\nnested_fn() -> \"$NESTED\"\n",
    )
    .unwrap();
    fs::write(
        f.project.join("lib.scrippo"),
        "@import ./nested.scrippo\n\
         @define type tag<{a b}>\n\
         PREFIX<const str>=\"val\"\n\
         -> \"echo-side-effect\"\n\
         echo bash-side-effect\n\
         if true\n  -> \"if-side-effect\"\n\
         @hook exec\n  -> \"hook-side-effect\"\n\
         helper(t<tag>) -> \"$PREFIX:$t:$(nested_fn)\"\n\
         .([x<str=\"def\">])\n  -> \"root:$PREFIX:$x\"\n",
    )
    .unwrap();

    // Unscoped --no-exec skips all top-level executable statements (including transitive ones),
    // while keeping constants, @define types, helper functions, and the bound root function.
    let out = f
        .command("@import ./lib.scrippo --no-exec\n.()\n  helper a\n  lib hi\n")
        .output()
        .unwrap();
    assert_eq!(stdout(&out), "val:a:ok\nroot:val:hi\n");

    // Combined with --as in either order: top-level executable statements are dropped,
    // while the root command body inside the scope still runs when invoked.
    for import_line in [
        "@import ./lib.scrippo --as scoped --no-exec",
        "@import ./lib.scrippo --no-exec --as scoped",
    ] {
        let out = f
            .command(&format!("{import_line}\nscoped yo\n"))
            .output()
            .unwrap();
        assert_eq!(stdout(&out), "root:val:yo\n", "{import_line}");
    }
}

#[test]
fn no_exec_rejects_raw_bash_and_duplicate_flags() {
    let f = Fixture::new();
    fs::write(f.project.join("raw.bash"), "echo ran\n").unwrap();
    let bash_err = f
        .command("@import ./raw.bash --no-exec\n")
        .output()
        .unwrap();
    assert!(!bash_err.status.success());
    assert!(
        String::from_utf8_lossy(&bash_err.stderr)
            .contains("--no-exec is not supported for .bash/.sh files")
    );

    fs::write(f.project.join("a.scrippo"), "f() -> ok\n").unwrap();
    let dup = f
        .command("@import ./a.scrippo --no-exec --no-exec\n")
        .output()
        .unwrap();
    assert!(!dup.status.success());
    assert!(String::from_utf8_lossy(&dup.stderr).contains("duplicate option --no-exec"));
}
