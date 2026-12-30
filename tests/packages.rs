use scriptopotamus::{compile_file, paths};
use std::path::PathBuf;
use std::process::Command;
use std::sync::Mutex;

static ENV_LOCK: Mutex<()> = Mutex::new(());

fn bin() -> PathBuf {
    let mut path = std::env::current_exe().unwrap();
    path.pop();
    if path.ends_with("deps") {
        path.pop();
    }
    path.push("scrippo-core");
    path
}

fn tempfile_dir() -> PathBuf {
    let path = std::env::temp_dir().join(format!(
        "scrippo-pkg-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    ));
    std::fs::create_dir_all(&path).unwrap();
    path
}

#[test]
fn import_local_package_from_project_lib() {
    let dir = tempfile_dir();
    let lib = dir.join(".scrippo").join("lib");
    std::fs::create_dir_all(&lib).unwrap();
    std::fs::write(lib.join("greet.scrippo"), ".hi()\n  -> \"hello\"\n").unwrap();
    let script = dir.join("app.scrippo");
    std::fs::write(&script, "@import greet\nhi\n").unwrap();

    let bash = compile_file(&script).unwrap();
    assert!(bash.contains("hello"), "{bash}");
}

#[test]
fn import_global_package() {
    let _guard = ENV_LOCK.lock().unwrap();
    let home = tempfile_dir();
    let project = tempfile_dir();
    let lib = home.join("lib");
    std::fs::create_dir_all(&lib).unwrap();
    std::fs::write(lib.join("util.scrippo"), ".ping()\n  -> \"pong\"\n").unwrap();
    let script = project.join("app.scrippo");
    std::fs::write(&script, "@import util\nping\n").unwrap();

    unsafe {
        std::env::set_var("SCRIPPO_HOME", &home);
    }
    let bash = compile_file(&script).unwrap();
    unsafe {
        std::env::remove_var("SCRIPPO_HOME");
    }
    assert!(bash.contains("pong"), "{bash}");
}

#[test]
fn local_package_shadows_global() {
    let _guard = ENV_LOCK.lock().unwrap();
    let home = tempfile_dir();
    let project = tempfile_dir();
    std::fs::create_dir_all(home.join("lib")).unwrap();
    std::fs::create_dir_all(project.join(".scrippo").join("lib")).unwrap();
    std::fs::write(
        home.join("lib").join("msg.scrippo"),
        ".say()\n  -> \"global\"\n",
    )
    .unwrap();
    std::fs::write(
        project.join(".scrippo").join("lib").join("msg.scrippo"),
        ".say()\n  -> \"local\"\n",
    )
    .unwrap();
    let script = project.join("app.scrippo");
    std::fs::write(&script, "@import msg\nsay\n").unwrap();

    unsafe {
        std::env::set_var("SCRIPPO_HOME", &home);
    }
    let bash = compile_file(&script).unwrap();
    unsafe {
        std::env::remove_var("SCRIPPO_HOME");
    }
    assert!(bash.contains("local"), "{bash}");
    assert!(!bash.contains("global"), "{bash}");
}

#[test]
fn resolve_global_script_with_and_without_extension() {
    let _guard = ENV_LOCK.lock().unwrap();
    let home = tempfile_dir();
    let scripts = home.join("scripts");
    std::fs::create_dir_all(&scripts).unwrap();
    std::fs::write(
        scripts.join("hello.scrippo"),
        "#! /usr/bin/env scrippo\n-> \"hi\"\n",
    )
    .unwrap();

    unsafe {
        std::env::set_var("SCRIPPO_HOME", &home);
    }
    let a = paths::resolve_script_arg(std::path::Path::new("hello")).unwrap();
    let b = paths::resolve_script_arg(std::path::Path::new("hello.scrippo")).unwrap();
    unsafe {
        std::env::remove_var("SCRIPPO_HOME");
    }
    assert!(a.ends_with("hello.scrippo"));
    assert_eq!(a, b);
}

#[test]
fn run_global_script_by_name() {
    let home = tempfile_dir();
    let scripts = home.join("scripts");
    std::fs::create_dir_all(&scripts).unwrap();
    std::fs::write(
        scripts.join("hello.scrippo"),
        "#! /usr/bin/env scrippo\n-> \"from-global\"\n",
    )
    .unwrap();

    let output = Command::new(bin())
        .env("SCRIPPO_HOME", &home)
        .arg("hello")
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("from-global"), "{stdout}");
}

#[test]
fn env_aliases_global_scripts() {
    let home = tempfile_dir();
    let project = tempfile_dir();
    let scripts = home.join("scripts");
    std::fs::create_dir_all(&scripts).unwrap();
    std::fs::write(
        scripts.join("hello.scrippo"),
        "#! /usr/bin/env scrippo\n.greet()\n  -> \"hi\"\n",
    )
    .unwrap();
    let cfg = project.join("config");
    std::fs::write(&cfg, "autoload=true\nautocomplete=false\n").unwrap();

    let output = Command::new(bin())
        .env("SCRIPPO_CONFIG", &cfg)
        .env("SCRIPPO_HOME", &home)
        .env("BASH_VERSION", "5.2")
        .env_remove("ZSH_VERSION")
        .current_dir(&project)
        .arg("--env")
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("alias hello="), "{stdout}");
}

#[test]
fn env_aliases_commands_from_scrippo_dir() {
    let dir = tempfile_dir();
    std::fs::create_dir_all(dir.join(".scrippo").join("lib")).unwrap();
    std::fs::write(
        dir.join(".scrippo").join("commands.scrippo"),
        ".hello()\n  -> \"hi\"\n",
    )
    .unwrap();
    let cfg = dir.join("config");
    std::fs::write(&cfg, "autoload=true\nautocomplete=false\n").unwrap();

    let output = Command::new(bin())
        .env("SCRIPPO_CONFIG", &cfg)
        .env("BASH_VERSION", "5.2")
        .env_remove("ZSH_VERSION")
        .current_dir(&dir)
        .arg("--env")
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("alias hello="), "{stdout}");
    assert!(stdout.contains("commands.scrippo"), "{stdout}");
}

fn run_script(home: &PathBuf, cwd: &PathBuf, args: &[&str]) -> std::process::Output {
    Command::new(bin())
        .env("SCRIPPO_HOME", home)
        .current_dir(cwd)
        .args(args)
        .output()
        .unwrap()
}

#[test]
fn run_local_script_by_name_from_subdirectory_overriding_global() {
    let home = tempfile_dir();
    let project = tempfile_dir();
    std::fs::create_dir_all(home.join("scripts")).unwrap();
    std::fs::write(home.join("scripts/build.scrippo"), "-> \"from-global\"\n").unwrap();
    std::fs::write(project.join("build.scrippo"), "-> \"from-local\"\n").unwrap();
    // A directory named like the script must not shadow it.
    std::fs::create_dir_all(project.join("build")).unwrap();
    let sub = project.join("build");

    for cwd in [&project, &sub] {
        let output = run_script(&home, cwd, &["build"]);
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert_eq!(String::from_utf8_lossy(&output.stdout).trim(), "from-local");
    }

    // Nearest script wins over one further up.
    std::fs::write(sub.join("build.scrippo"), "-> \"from-sub\"\n").unwrap();
    let output = run_script(&home, &sub, &["build.scrippo"]);
    assert_eq!(String::from_utf8_lossy(&output.stdout).trim(), "from-sub");

    // Without a local script, the global one is used.
    let other = tempfile_dir();
    let output = run_script(&home, &other, &["build"]);
    assert_eq!(
        String::from_utf8_lossy(&output.stdout).trim(),
        "from-global"
    );
}

#[test]
fn complete_local_script_commands_from_subdirectory() {
    let project = tempfile_dir();
    std::fs::write(project.join("build.scrippo"), ".compile()\n  -> \"c\"\n").unwrap();
    let sub = project.join("deep");
    std::fs::create_dir_all(&sub).unwrap();

    let _guard = ENV_LOCK.lock().unwrap();
    let old = std::env::current_dir().unwrap();
    std::env::set_current_dir(&sub).unwrap();
    let got = scriptopotamus::shell::completion_candidates_from_file(
        std::path::Path::new(scriptopotamus::shell::CLI_SELF),
        &["build".to_string()],
    );
    std::env::set_current_dir(old).unwrap();
    assert!(got.contains(&"compile".to_string()), "{got:?}");
}

fn write(path: PathBuf, text: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

#[test]
fn files_in_the_old_global_scripts_dir_can_be_imported() {
    let home = tempfile_dir();
    let project = tempfile_dir();
    write(
        home.join("scripts/tool.scrippo"),
        "@info\n  --name tool --version 1.0.0 --script\ngreet() -> \"from-tool\"\n",
    );
    write(project.join("app.scrippo"), "@import tool\ngreet\n");

    let output = run_script(&home, &project, &["app.scrippo"]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(String::from_utf8_lossy(&output.stdout).trim(), "from-tool");
}

#[test]
fn one_lib_file_can_be_run_and_imported_by_name() {
    let home = tempfile_dir();
    let project = tempfile_dir();
    write(
        project.join(".scrippo/lib/hello.scrippo"),
        ".wave()\n  -> \"hi\"\n",
    );
    write(project.join("app.scrippo"), "@import hello --as .hello\n");
    let nested = project.join("deep");
    std::fs::create_dir_all(&nested).unwrap();

    for (cwd, args) in [
        (&nested, &["hello", "wave"][..]),
        (&project, &["app.scrippo", "hello", "wave"][..]),
    ] {
        let output = run_script(&home, cwd, args);
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert_eq!(String::from_utf8_lossy(&output.stdout).trim(), "hi");
    }
}

#[test]
fn name_lookup_prefers_project_lib_then_global_lib_then_old_scripts() {
    let home = tempfile_dir();
    let project = tempfile_dir();
    let places = [
        (project.join(".scrippo/lib/who.scrippo"), "project"),
        (home.join("lib/who.scrippo"), "global-lib"),
        (home.join("scripts/who.scrippo"), "old-scripts"),
    ];
    for (path, answer) in &places {
        write(path.clone(), &format!("who() -> \"{answer}\"\nwho\n"));
    }
    write(project.join("app.scrippo"), "@import who\n");

    for (path, answer) in &places {
        for args in [&["who"][..], &["app.scrippo"][..]] {
            let output = run_script(&home, &project, args);
            assert_eq!(
                String::from_utf8_lossy(&output.stdout).trim(),
                *answer,
                "{args:?}: {}",
                String::from_utf8_lossy(&output.stderr)
            );
        }
        std::fs::remove_file(path).unwrap();
    }
}

#[test]
fn an_installed_link_imports_what_came_with_it() {
    let home = tempfile_dir();
    let project = tempfile_dir();
    let store = project.join(".scrippo");
    let source = store.join(".bloat/installs/kit/content/source");
    write(
        source.join("kit/kit.scrippo"),
        "@import ./beside.scrippo\n@import shared\n@import mine\nrun_kit()\n  beside\n  shared_fn\n  mine_fn\n",
    );
    write(
        source.join("kit/beside.scrippo"),
        "beside() -> \"beside\"\n",
    );
    write(
        source.join("packages/shared.scrippo"),
        "shared_fn() -> \"bundled\"\n",
    );
    // A snapshot with its own `.scrippo` must not hide the project's installs.
    std::fs::create_dir_all(source.join(".scrippo")).unwrap();
    write(
        store.join("lib/mine.scrippo"),
        "mine_fn() -> \"installed-beside\"\n",
    );
    write(
        source.join("mine/mine.scrippo"),
        "mine_fn() -> \"unused-registry-entry\"\n",
    );
    // A same-named file of the user's does not replace the bundled one.
    write(
        store.join("lib/shared.scrippo"),
        "shared_fn() -> \"users\"\n",
    );
    std::os::unix::fs::symlink(
        source.join("kit/kit.scrippo"),
        store.join("lib/kit.scrippo"),
    )
    .unwrap();
    write(project.join("app.scrippo"), "@import kit\nrun_kit\n");

    let output = run_script(&home, &project, &["app.scrippo"]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        "beside\nbundled\ninstalled-beside\n"
    );
}

#[test]
fn env_aliases_every_lib_unless_info_disables_it() {
    let home = tempfile_dir();
    let project = tempfile_dir();
    write(project.join(".scrippo/lib/inproject.scrippo"), "-> \"a\"\n");
    write(home.join("lib/inglobal.scrippo"), "-> \"b\"\n");
    write(home.join("scripts/inold.scrippo"), "-> \"c\"\n");
    write(home.join("lib/compiled.bash"), "#!/usr/bin/env bash\n");
    write(
        home.join("lib/quiet.scrippo"),
        "@info\n  --autoload disable\nquiet_fn() -> \"q\"\n",
    );
    let cfg = project.join("config");
    std::fs::write(&cfg, "autoload=true\nautocomplete=false\n").unwrap();

    let output = Command::new(bin())
        .env("SCRIPPO_CONFIG", &cfg)
        .env("SCRIPPO_HOME", &home)
        .env("BASH_VERSION", "5.2")
        .env_remove("ZSH_VERSION")
        .current_dir(&project)
        .arg("--env")
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);
    for name in ["inproject", "inglobal", "inold"] {
        assert!(
            stdout.contains(&format!("alias {name}=")),
            "{name}: {stdout}"
        );
    }
    for name in ["quiet", "compiled"] {
        assert!(
            !stdout.contains(&format!("alias {name}=")),
            "{name}: {stdout}"
        );
    }
}

#[test]
fn imported_root_command_binds_as_a_function_and_never_hijacks_the_importer() {
    let home = tempfile_dir();
    let project = tempfile_dir();
    write(
        project.join("tool.scrippo"),
        ".([who<str=\"world\">])\n  -> \"imported root: $who\"\nhelper() -> \"helper\"\n",
    );
    write(
        project.join("app.scrippo"),
        "@import ./tool.scrippo\n.()\n  -> \"own root\"\n  tool ada\n  helper\n",
    );
    // Without a root of its own, the importer still gets `tool` as a function
    // and never runs tool's root automatically as its own entrypoint.
    write(project.join("caller.scrippo"), "@import ./tool.scrippo\ntool\n");
    write(project.join("quiet.scrippo"), "@import ./tool.scrippo\n");

    for (file, expected) in [
        ("app.scrippo", "own root\nimported root: ada\nhelper\n"),
        ("caller.scrippo", "imported root: world\n"),
        ("quiet.scrippo", ""),
    ] {
        let output = run_script(&home, &project, &[file]);
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert_eq!(String::from_utf8_lossy(&output.stdout), expected, "{file}");
    }
}
